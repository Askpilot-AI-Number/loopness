//! `loopness review start|run|wait-gate|status|stop`: the mode of a review, and parts mode
//! (`docs/scenarios/reviewers.md`).
//!
//! In parts mode, 4 AI agent sessions review 1 change, each with 1 focus: correctness, scenarios,
//! tests and security. The lead runs `review start`. The runner, a job of the tmux server, then:
//!
//! 1. runs the gate of each service, and at the same time starts the scenarios, tests and security
//!    parts, each in a hidden window. The correctness part starts after the gate: the gate report
//!    is part of its input. No more than `part_limit` parts work in the session at the same time.
//! 2. On a red gate, or a gate that cannot run, it closes the parts that run and tells the lead
//!    (GATE RED, GATE ERROR). When the tests of the gate did not pass, the tests part stops: a
//!    mutant needs a suite that passes.
//! 3. Each part writes `part-<name>.md` in the review folder. Its last line `Findings: <n>.` tells
//!    that it is complete. When each part is complete or at its time limit, the runner tells the
//!    lead 1 time (PARTS DONE).
//!
//! The lead uses no context while it waits: it gets 1 message. The part panes stay open until
//! `reviewer close`, so the lead can send a part a fix to check again (RE-CHECK).

use crate::access::{ENV_PROGRAM, MARK};
use crate::agentcli::start::start_command;
use crate::agentcli::{AGENT, STATE, TITLE};
use crate::catalog;
use crate::config::{ReviewMode, Reviewers};
use crate::lockfile::LockFile;
use crate::messaging::log;
use crate::mux::{Mux, PaneId, PaneSpec, Tmux};
use crate::output::result;
use crate::project::agent_folder;
use crate::review::gate;
use crate::review::numbers::{self, Event};
use crate::say;
use crate::session::panes::{self, pane_of};
use crate::session::reviewer::{self, CAUSE, FOLDER, LEAD, MODE, PART};
use crate::session::{self, Project, named_panes, set_agent_options};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The parts, in the order of the box.
pub const PARTS: [&str; 4] = crate::config::REVIEW_PARTS;
/// The part that starts only after the gate: the gate report is part of its input.
const AFTER_GATE: &str = "correctness";
/// The time between 2 reads of the runner, in seconds. A test gives a smaller time.
const ENV_POLL: &str = "LOOPNESS_REVIEW_POLL";
const POLL: f64 = 10.0;
/// The exit code of `wait-gate` while the gate runs.
pub const GATE_RUNS: u8 = 5;
/// The exit code of `wait-gate` for a red gate, or a gate that cannot run.
pub const GATE_STOPS: u8 = 3;
/// The file whose presence stops the runner (`review stop`, `reviewer close`).
const STOP_FILE: &str = "stop";
/// The most sends of 1 message to the lead: 20 tries 30 seconds apart are 10 minutes.
const MESSAGE_TRIES: usize = 20;
/// The variable that gives the gate the stop file of the review (`src/review/gate.rs`).
pub const ENV_GATE_STOP: &str = "LOOPNESS_GATE_STOP";
/// The lock of the start of a part and of a stop, in the review folder.
const PARTS_LOCK: &str = ".parts.lock";
/// The sender of the messages of the runner, in the loop log.
const RUNNER: &str = "loopness";
const TESTS_FAILED: &str = "the tests of the gate did not pass";

/// The facts of a review, for the runner, the parts and the box.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Review {
    pub folder: String,
    pub lead: String,
    pub base: String,
    pub services: Vec<ReviewService>,
    pub bundle: String,
    pub scenarios: String,
    pub plans: Vec<String>,
    pub skip: Vec<String>,
    pub codereview: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReviewService {
    pub name: String,
    pub folder: String,
    pub lines: usize,
}

/// The state of 1 step: the gate, a part, or the runner. A time is in seconds since 1970.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Step {
    pub status: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub findings: Option<usize>,
    #[serde(default)]
    pub started: u64,
    #[serde(default)]
    pub ended: u64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub services: BTreeMap<String, GateOf>,
}

/// The gate of 1 service.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GateOf {
    pub verdict: String,
    pub tests: String,
    pub detail: String,
}

/// `state.json` of a review folder.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct State {
    pub review: Review,
    pub mode: String,
    pub cause: String,
    #[serde(default)]
    pub steps: BTreeMap<String, Step>,
    /// The last time that the runner was alive.
    #[serde(default)]
    pub alive: u64,
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

fn poll() -> f64 {
    std::env::var(ENV_POLL)
        .ok()
        .and_then(|text| text.parse::<f64>().ok())
        .filter(|seconds| *seconds > 0.0)
        .unwrap_or(POLL)
}

/// The review folder: a path, or a name under `tasks/` of the folder of `codereview`.
fn folder_of(project: &Project, text: &str) -> Result<PathBuf> {
    let path = Path::new(text);
    if path.is_absolute() {
        return Ok(path.to_path_buf());
    }
    let codereview = agent_folder(&project.root, &project.config, "codereview")
        .context("the project has the agent codereview")?;
    Ok(codereview.join("tasks").join(text))
}

pub fn load_state(folder: &Path) -> Option<State> {
    let text = std::fs::read_to_string(folder.join("state.json")).ok()?;
    serde_json::from_str(&text).ok()
}

/// Write `state.json` in 1 step: a reader never sees a part of the file.
fn save_state(folder: &Path, state: &State) -> Result<()> {
    let temporary = folder.join(format!(".state.json.{}", std::process::id()));
    std::fs::write(&temporary, serde_json::to_string_pretty(state)? + "\n")
        .with_context(|| format!("cannot write {}", temporary.display()))?;
    std::fs::rename(&temporary, folder.join("state.json"))
        .with_context(|| format!("cannot write the state of {}", folder.display()))
}

/// Change 1 step of `state.json`.
fn set_step(folder: &Path, step: &str, change: impl FnOnce(&mut Step)) -> Result<()> {
    let mut state = load_state(folder).context("the review folder has no state.json")?;
    change(state.steps.entry(step.to_string()).or_default());
    save_state(folder, &state)
}

/// The number of findings of a complete part file: its last line is `Findings: <n>.`
pub fn part_findings(path: &Path) -> Option<usize> {
    let text = std::fs::read_to_string(path).ok()?;
    let last = text
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())?
        .trim();
    last.strip_prefix("Findings: ")?
        .strip_suffix('.')?
        .parse()
        .ok()
}

/// `loopness review start SERVICE… --folder DIR …`. The lead runs it in its pane.
#[allow(clippy::too_many_arguments)]
pub fn start(
    cwd: &Path,
    services: &[String],
    folder: &str,
    bundle: Option<&Path>,
    plans: &[PathBuf],
    skip: Option<&str>,
    base: &str,
    force: Option<ReviewMode>,
) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let lead = crate::messaging::log::sender();
    let panes = named_panes(&tmux, project.session())?;
    let Some(lead_pane) = pane_of(&panes, &lead).filter(|pane| reviewer::is_reviewer(&tmux, pane))
    else {
        bail!(
            "`{lead}` is not a reviewer. Run `loopness review start` in the pane of the lead reviewer (`loopness reviewer open`)."
        );
    };
    let skip = skip_list(skip)?;
    let (review_services, no_checks) = changed_services(&project, services, base)?;
    let total: usize = review_services.iter().map(|service| service.lines).sum();
    let (parts, cause) = mode_of(force, &project.config.reviewers, &no_checks, total);
    let mut event = Event::new("mode", &lead);
    event.mode = if parts { "parts" } else { "solo" }.to_string();
    event.cause.clone_from(&cause);
    event.folder = folder_of(&project, folder)?.to_string_lossy().into_owned();
    numbers::record(&project, &event);
    if !parts {
        tmux.set_pane_option(&lead_pane.id, MODE, "solo")?;
        tmux.set_pane_option(&lead_pane.id, CAUSE, &cause)?;
        tmux.set_pane_option(&lead_pane.id, FOLDER, "")?;
        say!(
            "mode: solo — {cause}. Run the gate and do the 4 parts yourself (lead.md, \"Solo mode\")."
        );
        return Ok(());
    }

    let folder = folder_of(&project, folder)?;
    if let Some(state) = load_state(&folder) {
        let runs = state
            .steps
            .get("runner")
            .is_some_and(|step| step.status == "running");
        if runs && now().saturating_sub(state.alive) < (3.0 * poll()) as u64 + 30 {
            bail!(
                "a runner works for {} already. Wait for its message, or stop it: loopness review stop {}",
                folder.display(),
                folder.display()
            );
        }
    }
    if !part_panes(&tmux, project.session(), &lead)?.is_empty() {
        bail!(
            "the parts of your review are open already. Send a RE-CHECK to a part pane (lead.md, \"Re-review in parts mode\"), or close them first with: loopness review stop {}",
            folder.display()
        );
    }
    std::fs::create_dir_all(&folder)
        .with_context(|| format!("cannot make the folder {}", folder.display()))?;
    let mut old = vec![
        "state.json".to_string(),
        "runner.log".to_string(),
        "context.md".to_string(),
        STOP_FILE.to_string(),
    ];
    old.extend(PARTS.iter().map(|part| format!("part-{part}.md")));
    for name in old {
        let _ = std::fs::remove_file(folder.join(name));
    }
    let scenarios = bundle
        .map(|bundle| bundle.join("scenarios.md"))
        .filter(|path| path.is_file());
    let codereview = agent_folder(&project.root, &project.config, "codereview")
        .context("the project has the agent codereview")?;
    let review = Review {
        folder: folder.to_string_lossy().into_owned(),
        lead: lead.clone(),
        base: base.to_string(),
        services: review_services,
        bundle: bundle.map_or(String::new(), |bundle| {
            bundle.to_string_lossy().into_owned()
        }),
        scenarios: scenarios.map_or(String::new(), |path| path.to_string_lossy().into_owned()),
        plans: plans
            .iter()
            .map(|plan| plan.to_string_lossy().into_owned())
            .collect(),
        skip,
        codereview: codereview.to_string_lossy().into_owned(),
    };
    std::fs::write(folder.join("context.md"), context(&review))
        .with_context(|| format!("cannot write the context of {}", folder.display()))?;
    let mut state = State {
        review,
        mode: "parts".to_string(),
        cause: cause.clone(),
        steps: BTreeMap::new(),
        alive: now(),
    };
    state.steps.insert(
        "runner".to_string(),
        Step {
            status: "running".to_string(),
            started: now(),
            ..Step::default()
        },
    );
    save_state(&folder, &state)?;
    tmux.set_pane_option(&lead_pane.id, MODE, "parts")?;
    tmux.set_pane_option(&lead_pane.id, CAUSE, &cause)?;
    tmux.set_pane_option(&lead_pane.id, FOLDER, &folder.to_string_lossy())?;
    let folder_text = folder.to_string_lossy().into_owned();
    reviewer::job(
        &project,
        &tmux,
        &["review", "run", &folder_text],
        &[ENV_POLL],
        Some(&folder.join("runner.log")),
    )?;
    log::write(
        &project.state(),
        &format!(
            "review parts: {lead} started the runner for {} ({cause})",
            services.join(", ")
        ),
    );
    say!("mode: parts — {cause}. The runner runs the gate, then the 4 parts.");
    say!(
        "You get 1 message: GATE RED, GATE ERROR or PARTS DONE. End your turn now, and wait for it."
    );
    say!("State: loopness review status {folder_text}");
    Ok(())
}

/// The parts of `--skip`, from a list with `,`. An error names a part that does not exist.
fn skip_list(skip: Option<&str>) -> Result<Vec<String>> {
    let skip: Vec<String> = skip
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect();
    if let Some(unknown) = skip.iter().find(|part| !PARTS.contains(&part.as_str())) {
        bail!("`{unknown}` is not a part. The parts: {}", PARTS.join(", "));
    }
    Ok(skip)
}

/// The services of the review, each 1 time with its changed lines, and the names of the services
/// with no check command.
fn changed_services(
    project: &Project,
    services: &[String],
    base: &str,
) -> Result<(Vec<ReviewService>, Vec<String>)> {
    let mut review_services = Vec::new();
    let mut no_checks = Vec::new();
    for name in services {
        let Some(service) = project.config.service(name) else {
            let names: Vec<&str> = project
                .config
                .services
                .iter()
                .map(|service| service.name.as_str())
                .collect();
            bail!(
                "`{name}` is not a service of the project. The services: {}",
                names.join(", ")
            );
        };
        if review_services
            .iter()
            .any(|known: &ReviewService| known.name == *name)
        {
            continue;
        }
        let service_folder = project.service_folder(service)?;
        let lines = gate::changed_line_count(
            &service_folder,
            base,
            service.checks.coverage_report.as_deref(),
        )?;
        if !service
            .checks
            .set()
            .iter()
            .any(|(check, _)| gate::CHECKS.contains(check))
        {
            no_checks.push(name.clone());
        }
        review_services.push(ReviewService {
            name: name.clone(),
            folder: service_folder.to_string_lossy().into_owned(),
            lines,
        });
    }
    Ok((review_services, no_checks))
}

/// The mode of the review and its cause.
fn mode_of(
    force: Option<ReviewMode>,
    settings: &Reviewers,
    no_checks: &[String],
    total: usize,
) -> (bool, String) {
    match force {
        Some(ReviewMode::Solo) => (false, "--solo".to_string()),
        None if settings.mode == ReviewMode::Solo => {
            (false, "the mode of loopness.toml is solo".to_string())
        }
        _ if !no_checks.is_empty() => (
            false,
            format!("no check command for {}", no_checks.join(", ")),
        ),
        _ if total < settings.small_diff_lines => (
            false,
            format!(
                "{total} changed lines, below the small-diff limit of {}",
                settings.small_diff_lines
            ),
        ),
        _ => (
            true,
            format!(
                "{total} changed lines{}",
                if force.is_some() { " (--parts)" } else { "" }
            ),
        ),
    }
}

/// `context.md`: the input of each part.
fn context(review: &Review) -> String {
    let names: Vec<&str> = review
        .services
        .iter()
        .map(|service| service.name.as_str())
        .collect();
    let or_none = |text: &str| {
        if text.is_empty() {
            "none".to_string()
        } else {
            format!("`{text}`")
        }
    };
    let plans = if review.plans.is_empty() {
        "none".to_string()
    } else {
        review
            .plans
            .iter()
            .map(|plan| format!("`{plan}`"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut lines = vec![
        format!("# Review context: {}", names.join(", ")),
        String::new(),
        format!("- Review folder: `{}`", review.folder),
        format!(
            "- Lead: `{}`. Send the answer of a RE-CHECK to this name with `loopness send`.",
            review.lead
        ),
        format!("- Base of the diff: `{}`", review.base),
        format!("- Bundle: {}", or_none(&review.bundle)),
        format!("- Scenarios: {}", or_none(&review.scenarios)),
        format!("- Plans: {plans}"),
        String::new(),
        "## Services".to_string(),
    ];
    for service in &review.services {
        lines.extend([
            String::new(),
            format!("### {}", service.name),
            String::new(),
            format!("- Folder: `{}`", service.folder),
            format!(
                "- Diff: `git -C {} diff {}` and the new files of `git -C {} ls-files --others --exclude-standard`",
                service.folder, review.base, service.folder
            ),
            format!(
                "- Gate report: `{}/gate-{}/gate.md`. The gate runs at the same time as the scenarios, tests and security parts: run `loopness review wait-gate {}` before you use a test result. The correctness part starts after the gate: read the report first.",
                review.folder, service.name, review.folder
            ),
            format!("- Changed lines: {}", service.lines),
        ]);
    }
    lines.extend([
        String::new(),
        "## Your output".to_string(),
        String::new(),
        "Write your findings to `part-<name>.md` in the review folder, in the form of `finding-format.md`.".to_string(),
        "The last line is `Findings: <n>.` The runner reads that line: write it last, 1 time.".to_string(),
    ]);
    lines.join("\n") + "\n"
}

/// The lock of the start of a part and of a stop of the review in `folder`.
fn parts_lock(folder: &Path) -> Result<LockFile> {
    LockFile::take(
        &folder.join(PARTS_LOCK),
        Duration::from_secs(30),
        Duration::from_secs(60),
        "the start of a part",
    )
}

/// The part panes of the lead `lead`: (part, pane).
fn part_panes(tmux: &Tmux, session: &str, lead: &str) -> Result<Vec<(String, PaneId)>> {
    Ok(tmux
        .panes(session, &[PART, LEAD])?
        .into_iter()
        .filter(|pane| !pane.options[0].is_empty() && pane.options[1] == lead)
        .map(|pane| (pane.options[0].clone(), pane.id))
        .collect())
}

/// Stop the runner of the lead `lead` and close its part windows (`review stop`, `reviewer
/// close`). The result is what it did.
pub fn stop(
    project: &Project,
    tmux: &Tmux,
    lead: &str,
    folder: Option<&Path>,
) -> Result<Vec<String>> {
    let mut did = Vec::new();
    let folder = folder.filter(|folder| folder.is_dir());
    // The runner makes no part window while this lock is taken (`Runner::start_part`).
    let _lock = folder.map(parts_lock).transpose()?;
    if let Some(folder) = folder {
        let runs = load_state(folder)
            .and_then(|state| state.steps.get("runner").map(|step| step.status.clone()))
            .is_some_and(|status| status == "running");
        if runs {
            std::fs::write(folder.join(STOP_FILE), "")
                .with_context(|| format!("cannot stop the runner of {}", folder.display()))?;
            did.push("stopped the runner".to_string());
        }
    }
    for (part, pane) in part_panes(tmux, project.session(), lead)? {
        tmux.kill_window(&pane)?;
        did.push(format!("closed the part {part}"));
    }
    Ok(did)
}

/// `loopness review stop DIR`.
pub fn stop_command(cwd: &Path, folder: &str) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let folder = folder_of(&project, folder)?;
    let state =
        load_state(&folder).with_context(|| format!("no state.json in {}", folder.display()))?;
    let did = stop(&project, &tmux, &state.review.lead, Some(&folder))?;
    if did.is_empty() {
        result("note", "nothing to stop");
    } else {
        result("ok", &did.join("; "));
    }
    Ok(())
}

/// `loopness review status DIR`.
pub fn status(cwd: &Path, folder: &str) -> Result<()> {
    let project = session::project(cwd, None)?;
    let folder = folder_of(&project, folder)?;
    let state =
        load_state(&folder).with_context(|| format!("no state.json in {}", folder.display()))?;
    say!(
        "{}: mode {} ({})",
        folder.display(),
        state.mode,
        state.cause
    );
    for name in [
        "gate",
        "correctness",
        "scenarios",
        "tests",
        "security",
        "runner",
    ] {
        if let Some(step) = state.steps.get(name) {
            let findings = step
                .findings
                .map_or(String::new(), |count| format!(", {count} findings"));
            let detail = if step.detail.is_empty() {
                String::new()
            } else {
                format!(" ({})", step.detail)
            };
            say!("  {name:12} {}{findings}{detail}", step.status);
        }
    }
    Ok(())
}

/// The status of the gate of a review, and 1 line for each service with its report.
fn gate_text(folder: &Path) -> (String, String) {
    let state = load_state(folder).unwrap_or_default();
    let Some(step) = state
        .steps
        .get("gate")
        .filter(|step| step.status != "running")
    else {
        return ("running".to_string(), "The gate still runs.".to_string());
    };
    let mut lines = vec![format!("gate: {}", step.status)];
    for (name, gate) in &step.services {
        let detail = if gate.detail.is_empty() {
            String::new()
        } else {
            format!(" — {}", gate.detail)
        };
        let tests = if gate.tests.is_empty() {
            "no result"
        } else {
            gate.tests.as_str()
        };
        lines.push(format!(
            "  {name}: {}, tests {tests}{detail}. Report: {}/gate-{name}/gate.md",
            gate.verdict,
            folder.display()
        ));
    }
    (step.status.clone(), lines.join("\n"))
}

/// `loopness review wait-gate DIR [--seconds N]`: wait for the gate, for a part. The result is the
/// exit code.
pub fn wait_gate(cwd: &Path, folder: &str, seconds: u64) -> Result<u8> {
    let project = session::project(cwd, None)?;
    let folder = folder_of(&project, folder)?;
    if load_state(&folder).is_none() {
        bail!("no state.json in {}", folder.display());
    }
    let end = std::time::Instant::now() + Duration::from_secs(seconds);
    let (status, text) = loop {
        let (status, text) = gate_text(&folder);
        if status != "running" || std::time::Instant::now() >= end {
            break (status, text);
        }
        std::thread::sleep(Duration::from_millis(500));
    };
    say!("{text}");
    if status == "running" {
        say!(
            "Run this command again: loopness review wait-gate {}",
            folder.display()
        );
        return Ok(GATE_RUNS);
    }
    if status == "red" || status == "error" {
        result(
            "fail",
            "The gate is not green: the runner stops the parts. Stop your work.",
        );
        return Ok(GATE_STOPS);
    }
    Ok(0)
}

/// The hidden command `review run DIR`: the runner of parts mode.
pub fn run(cwd: &Path, folder: &str) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let folder = PathBuf::from(folder);
    let state = load_state(&folder).context("the review folder has no state.json")?;
    let review = state.review.clone();
    let runner = Runner {
        project,
        tmux,
        folder,
        review,
    };
    if let Err(error) = runner.run() {
        if runner.stopped() {
            // A stop closes the windows of the parts: a step on such a window then fails.
            let _ = set_step(&runner.folder, "runner", |step| {
                step.status = "stopped".to_string();
                step.ended = now();
            });
            println!("runner: stopped ({error:#})");
            return Ok(());
        }
        let _ = set_step(&runner.folder, "runner", |step| {
            step.status = "error".to_string();
            step.detail = format!("{error:#}");
        });
        runner.tell_lead(&format!(
            "REVIEW RUNNER ERROR — {} — {error:#}. Do the review in solo mode.",
            runner.review.folder
        ));
        println!("runner: error: {error:#}");
    }
    Ok(())
}

/// The parts that run: the time of their start, and their pane.
type Running = BTreeMap<&'static str, (std::time::Instant, PaneId)>;

struct Runner {
    project: Project,
    tmux: Tmux,
    folder: PathBuf,
    review: Review,
}

impl Runner {
    fn log(&self, text: &str) {
        println!("{} {text}", now());
    }

    fn stopped(&self) -> bool {
        self.folder.join(STOP_FILE).exists()
    }

    /// Send a message to the lead. `send` types nothing when the pane of the lead waits for a
    /// person or has text in its input line (exit 4): then send it again later, for
    /// `MESSAGE_TRIES` times. After exit 3 the text is in the input line of the lead: a new send
    /// cannot type it again, and the person or the CLI submits it.
    fn tell_lead(&self, text: &str) {
        let send = || {
            std::env::current_exe()
                .ok()
                .and_then(|program| {
                    Command::new(program)
                        .args(["send", &self.review.lead, text])
                        .current_dir(&self.project.root)
                        .env(crate::agentcli::ENV_AGENT, RUNNER)
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status()
                        .ok()
                })
                .and_then(|status| status.code())
                .unwrap_or(-1)
        };
        let mut code = send();
        for _ in 1..MESSAGE_TRIES {
            if code == 0 || code == 3 || self.stopped() {
                break;
            }
            std::thread::sleep(Duration::from_secs_f64(3.0 * poll()));
            code = send();
        }
        self.log(&format!(
            "message to {} (send exit {code}): {}",
            self.review.lead,
            text.chars().take(200).collect::<String>()
        ));
    }

    /// The gate of 1 service: `loopness gate` writes its report into the review folder.
    fn gate(&self, service: &ReviewService) -> JoinHandle<GateOf> {
        let out = self.folder.join(format!("gate-{}", service.name));
        let stop = self.folder.join(STOP_FILE);
        let (root, name, base) = (
            self.project.root.clone(),
            service.name.clone(),
            self.review.base.clone(),
        );
        std::thread::spawn(move || {
            let program = std::env::current_exe().ok();
            let output = program.and_then(|program| {
                Command::new(program)
                    .args(["gate", &name, "--base", &base, "--out"])
                    .arg(&out)
                    .env(ENV_GATE_STOP, &stop)
                    .env(ENV_PROGRAM, MARK)
                    .current_dir(&root)
                    .stdin(Stdio::null())
                    .output()
                    .ok()
            });
            let Some(output) = output else {
                return GateOf {
                    verdict: "error".to_string(),
                    tests: String::new(),
                    detail: format!("{name}: the gate did not start"),
                };
            };
            let report: Option<serde_json::Value> = std::fs::read_to_string(out.join("gate.json"))
                .ok()
                .and_then(|text| serde_json::from_str(&text).ok());
            match (output.status.code(), report) {
                (Some(0 | 3 | 4), Some(report)) => GateOf {
                    verdict: report["verdict"].as_str().unwrap_or("error").to_string(),
                    tests: report["checks"]
                        .as_array()
                        .and_then(|checks| {
                            checks
                                .iter()
                                .find(|check| check["check"] == "tests")
                                .and_then(|check| check["status"].as_str())
                        })
                        .unwrap_or_default()
                        .to_string(),
                    detail: String::new(),
                },
                (code, _) => {
                    let error = String::from_utf8_lossy(&output.stderr);
                    let reason = error
                        .lines()
                        .rev()
                        .find(|line| !line.trim().is_empty())
                        .map_or(format!("exit {}", code.unwrap_or(-1)), str::to_string);
                    GateOf {
                        verdict: "error".to_string(),
                        tests: String::new(),
                        detail: format!("{name}: {reason}"),
                    }
                }
            }
        })
    }

    /// The parts that work now in the session: each busy part pane, and each part of this review
    /// that runs and has no result yet. A complete part waits idle for a re-check: it does not
    /// count.
    fn working(&self, running: &[String]) -> Result<usize> {
        Ok(self
            .tmux
            .panes(self.project.session(), &[PART, LEAD, STATE, AGENT])?
            .into_iter()
            .filter(|pane| !pane.options[0].is_empty())
            .filter(|pane| {
                (pane.options[1] == self.review.lead && running.contains(&pane.options[0]))
                    || (pane.options[2] == "busy" && !pane.dead)
            })
            .count())
    }

    /// Start 1 part: a hidden window with the runtime of `codereview.<part>`, then the part prompt.
    /// The result is the pane and the exit code of `send` for the prompt.
    fn start_part(&self, part: &str) -> Result<Option<(PaneId, i32)>> {
        let clis = catalog::clis()?;
        // The runtime of the part: `[reviewers.parts.<part>]`, else the runtime of `codereview`.
        let key = format!("{}{part}", crate::config::PART_KEY);
        let runtime = self.project.config.runtime(&key, &clis)?;
        let cli = clis
            .get(&runtime.cli)
            .context("the runtime has a CLI of the catalog")?;
        let folder = PathBuf::from(&self.review.codereview);
        let name = format!("{}-{part}", self.review.lead);
        let tasks = crate::project::tasks_folder(&self.project.root);
        let start = start_command(cli, &runtime, &folder, &tasks, &name, None);
        let mut env = start.env;
        env.extend(self.project.environment(&self.tmux));
        let mut command = vec![start.program];
        command.extend(start.args);
        let spec = PaneSpec {
            dir: folder,
            command,
            env,
        };
        // A stop closes the part windows that it sees: so the check of the stop file, the new
        // window and its part option come under the lock of `stop`.
        let lock = parts_lock(&self.folder)?;
        if self.stopped() {
            return Ok(None);
        }
        let pane = self.tmux.new_window(self.project.session(), &name, &spec)?;
        self.tmux.set_pane_option(&pane, PART, part)?;
        self.tmux.set_pane_option(&pane, LEAD, &self.review.lead)?;
        drop(lock);
        set_agent_options(&self.tmux, &pane, &name, &runtime, cli)?;
        session::hidden_window(&self.tmux, &pane)?;
        self.tmux.set_pane_option(
            &pane,
            TITLE,
            &format!("PART {}: {}", part.to_uppercase(), self.review.lead),
        )?;
        self.log(&panes::wait(&self.tmux, &pane, &name, cli));
        let prompt = format!("/codereview part {part} {}", self.review.folder);
        let program = std::env::current_exe().context("cannot find the loopness program")?;
        let status = Command::new(program)
            .args(["send", &name, &prompt])
            .current_dir(&self.project.root)
            .env(crate::agentcli::ENV_AGENT, &self.review.lead)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;
        let code = status.code().unwrap_or(-1);
        self.log(&format!("{part}: started in {} (send exit {code})", pane.0));
        Ok(Some((pane, code)))
    }

    /// Close each part window of the lead: also a part that is complete, because the review
    /// starts again after the fix round.
    fn close_parts(&self) -> Result<()> {
        for (_, pane) in part_panes(&self.tmux, self.project.session(), &self.review.lead)? {
            let _ = self.tmux.kill_window(&pane);
        }
        Ok(())
    }

    fn run(&self) -> Result<()> {
        let started = now();
        set_step(&self.folder, "gate", |step| {
            step.status = "running".to_string();
            step.started = started;
        })?;
        self.log("gate: start, with the parts");
        let mut jobs: Vec<(String, JoinHandle<GateOf>)> = self
            .review
            .services
            .iter()
            .map(|service| (service.name.clone(), self.gate(service)))
            .collect();
        let mut waiting = self.plan_parts()?;
        let limit = self.project.config.reviewers.part_limit.max(1);
        let timeout = self.project.config.reviewers.part_timeout_minutes * 60.0;
        let mut running: Running = BTreeMap::new();
        let mut gate_done = false;
        loop {
            if self.stopped() {
                self.log("stopped");
                set_step(&self.folder, "runner", |step| {
                    step.status = "stopped".to_string();
                    step.ended = now();
                })?;
                return Ok(());
            }
            let mut state = load_state(&self.folder).context("no state.json")?;
            state.alive = now();
            save_state(&self.folder, &state)?;
            if !gate_done && jobs.iter().all(|(_, job)| job.is_finished()) {
                gate_done = true;
                if self.gate_end(&mut jobs, &mut running, &mut waiting)? {
                    return Ok(());
                }
            }
            self.start_parts(&mut waiting, &mut running, gate_done, limit)?;
            self.check_running(&mut running, timeout)?;
            if gate_done && waiting.is_empty() && running.is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_secs_f64(poll()));
        }
        let state = load_state(&self.folder).context("no state.json")?;
        set_step(&self.folder, "runner", |step| {
            step.status = "done".to_string();
            step.ended = now();
        })?;
        self.tell_lead(&done_message(&self.review, &state));
        Ok(())
    }

    /// Write the state of each part: waiting, or skipped with its cause. The result is the parts
    /// that wait.
    fn plan_parts(&self) -> Result<Vec<&'static str>> {
        let mut waiting = Vec::new();
        for part in PARTS {
            let cause = self.skip_cause(part);
            set_step(&self.folder, part, |step| {
                step.status = if cause.is_empty() {
                    "waiting"
                } else {
                    "skipped"
                }
                .to_string();
                step.detail = cause.to_string();
            })?;
            if cause.is_empty() {
                waiting.push(part);
            }
        }
        Ok(waiting)
    }

    /// The cause that the part `part` does not run, or an empty text when it runs.
    fn skip_cause(&self, part: &str) -> &'static str {
        if self.review.skip.iter().any(|skipped| skipped == part) {
            "the lead skipped it"
        } else if part == "scenarios" && self.review.scenarios.is_empty() {
            "the bundle has no scenarios.md"
        } else if part == "tests"
            && !self.review.services.iter().all(|service| {
                self.project
                    .config
                    .service(&service.name)
                    .is_some_and(|service| service.checks.tests.is_some())
            })
        {
            "a service has no tests command"
        } else {
            ""
        }
    }

    /// Write the verdict of the gate when its threads end. A red gate or an error skips each part
    /// that runs or waits, and the runner ends: the result is true then. A gate whose tests did
    /// not pass skips the tests part.
    fn gate_end(
        &self,
        jobs: &mut Vec<(String, JoinHandle<GateOf>)>,
        running: &mut Running,
        waiting: &mut Vec<&'static str>,
    ) -> Result<bool> {
        let verdicts: BTreeMap<String, GateOf> = jobs
            .drain(..)
            .map(|(name, job)| {
                // A gate thread that panics stops the program: the release profile has
                // `panic = "abort"`.
                (name, job.join().expect("a gate thread gives its verdict"))
            })
            .collect();
        let overall = ["red", "error", "incomplete"]
            .into_iter()
            .find(|verdict| verdicts.values().any(|gate| gate.verdict == *verdict))
            .unwrap_or("green");
        let ended = now();
        set_step(&self.folder, "gate", |step| {
            step.status = overall.to_string();
            step.services = verdicts.clone();
            step.ended = ended;
        })?;
        self.log(&format!("gate: {overall}"));
        if overall == "red" || overall == "error" {
            // The parts read a change that goes back to the service: close each part window, also
            // of a complete part: the review starts again after the fix round. A part that is
            // complete keeps its result.
            self.close_parts()?;
            for part in running.keys() {
                set_step(&self.folder, part, |step| {
                    step.status = "skipped".to_string();
                    step.detail = format!("the gate is {overall}");
                })?;
            }
            for part in waiting.iter() {
                set_step(&self.folder, part, |step| {
                    step.status = "skipped".to_string();
                    step.detail = format!("the gate is {overall}");
                })?;
            }
            set_step(&self.folder, "runner", |step| {
                step.status = "done".to_string();
                step.ended = now();
            })?;
            self.tell_lead(&gate_message(&self.review, &verdicts, overall));
            return Ok(true);
        }
        if verdicts.values().any(|gate| gate.tests != "pass") {
            // A mutant needs a suite that passes.
            let was_running = running
                .remove("tests")
                .map(|(_, pane)| {
                    let _ = self.tmux.kill_window(&pane);
                })
                .is_some();
            if was_running || waiting.contains(&"tests") {
                waiting.retain(|part| *part != "tests");
                set_step(&self.folder, "tests", |step| {
                    step.status = "skipped".to_string();
                    step.detail = TESTS_FAILED.to_string();
                })?;
                self.log("tests: stopped, the tests of the gate did not pass");
            }
        }
        Ok(false)
    }

    /// Start the waiting parts while the limit of the session permits it. The correctness part
    /// waits for the end of the gate.
    fn start_parts(
        &self,
        waiting: &mut Vec<&'static str>,
        running: &mut Running,
        gate_done: bool,
        limit: usize,
    ) -> Result<()> {
        loop {
            let names: Vec<String> = running.keys().map(|part| part.to_string()).collect();
            if self.working(&names)? >= limit {
                break;
            }
            let Some(at) = waiting
                .iter()
                .position(|part| gate_done || *part != AFTER_GATE)
            else {
                break;
            };
            // A stop during the start of the parts: start no more part.
            if self.stopped() {
                break;
            }
            let part = waiting.remove(at);
            let Some((pane, code)) = self.start_part(part)? else {
                break;
            };
            if self.stopped() {
                let _ = self.tmux.kill_window(&pane);
                break;
            }
            let started = now();
            if code != 0 {
                // The part did not get its prompt, for example because its CLI asks a question
                // first: it does nothing, so do not wait for its time limit.
                set_step(&self.folder, part, |step| {
                    step.status = "error".to_string();
                    step.detail = format!("the prompt did not arrive (send exit {code})");
                    step.started = started;
                    step.ended = started;
                })?;
                continue;
            }
            set_step(&self.folder, part, |step| {
                step.status = "running".to_string();
                step.started = started;
            })?;
            running.insert(part, (std::time::Instant::now(), pane));
        }
        Ok(())
    }

    /// End each running part that wrote its result, or that has no result in its time limit.
    fn check_running(&self, running: &mut Running, timeout: f64) -> Result<()> {
        let mut complete = Vec::new();
        for (part, (begin, pane)) in running.iter() {
            if let Some(findings) = part_findings(&self.folder.join(format!("part-{part}.md"))) {
                let ended = now();
                set_step(&self.folder, part, |step| {
                    step.status = "done".to_string();
                    step.findings = Some(findings);
                    step.ended = ended;
                })?;
                self.log(&format!("{part}: done, {findings} findings"));
                complete.push(*part);
            } else if begin.elapsed().as_secs_f64() >= timeout {
                let ended = now();
                set_step(&self.folder, part, |step| {
                    step.status = "timeout".to_string();
                    step.detail = "no result in its time".to_string();
                    step.ended = ended;
                })?;
                // Close it: its CLI can still work, and a busy part counts in the limit.
                let _ = self.tmux.kill_window(pane);
                self.log(&format!("{part}: timeout ({})", pane.0));
                complete.push(*part);
            }
        }
        for part in complete {
            running.remove(part);
        }
        Ok(())
    }
}

fn gate_message(review: &Review, verdicts: &BTreeMap<String, GateOf>, overall: &str) -> String {
    let kind = if overall == "red" {
        "GATE RED"
    } else {
        "GATE ERROR"
    };
    let bad: Vec<String> = verdicts
        .iter()
        .filter(|(_, gate)| gate.verdict == "red" || gate.verdict == "error")
        .map(|(name, gate)| format!("{name} {}", gate.verdict))
        .collect();
    let reports: Vec<String> = verdicts
        .keys()
        .map(|name| format!("{}/gate-{name}/gate.md", review.folder))
        .collect();
    let details: Vec<&str> = verdicts
        .values()
        .map(|gate| gate.detail.as_str())
        .filter(|detail| !detail.is_empty())
        .collect();
    let mut text = format!(
        "{kind} — {} — {}. The parts stopped. Reports: {}.",
        review.folder,
        bad.join(", "),
        reports.join(", ")
    );
    if !details.is_empty() {
        text.push_str(&format!(" {}.", details.join("; ")));
    }
    if overall == "red" {
        text.push_str(" Send the findings of the gate to the service. After FIXED, run loopness review start again.");
    } else {
        text.push_str(
            " Remove the cause and run loopness review start again, or do the review in solo mode.",
        );
    }
    text
}

fn done_message(review: &Review, state: &State) -> String {
    let items: Vec<String> = PARTS
        .iter()
        .map(|part| {
            let step = state.steps.get(*part).cloned().unwrap_or_default();
            match step.status.as_str() {
                "done" => format!("{part} {} findings", step.findings.unwrap_or(0)),
                "skipped" => format!("{part} skipped ({})", step.detail),
                status => format!("{part} {status}"),
            }
        })
        .collect();
    format!(
        "PARTS DONE — {} — {}. Read part-<name>.md in the folder, then do \"Merge the findings\" of lead.md. Do the checks of a part with no result yourself.",
        review.folder,
        items.join("; ")
    )
}
