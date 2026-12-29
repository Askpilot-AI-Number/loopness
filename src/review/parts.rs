//! `loopness review start|run|wait-gate|status|stop`: the mode of a review, and parts mode
//! (`docs/scenarios/reviewers.md`).
//!
//! In parts mode, 4 AI agent sessions review 1 change, each with 1 focus: correctness, scenarios,
//! tests and security. The lead runs `review start`. The runner, a job of the tmux server, then:
//!
//! 1. runs the gate of each service, and at the same time starts the scenarios, tests and security
//!    parts, each in a hidden window. The correctness part starts after the gate: the gate report
//!    is part of its input. A gate can wait for a free place (`src/review/queue.rs`): the time limit of
//!    each part then stands still.
//! 2. On a red gate, or a gate that cannot run, it closes the parts that run and tells the lead
//!    (GATE RED, GATE ERROR). When the tests of the gate did not pass, the tests part stops: a
//!    mutant needs a suite that passes.
//! 3. Each part writes `part-<name>.md` in the review folder. Its last line `Findings: <n>.` tells
//!    that it is complete. When each part is complete or at its time limit, the runner tells the
//!    lead 1 time (PARTS DONE). A part that did not get its prompt has the status `error`. When a
//!    person sends the prompt by hand, the runner waits for that part too.
//!
//! `state.json` has the state of each step. A runner that starts after a restore of the session
//! continues from it (`docs/scenarios/workspace.md`, SC528): a complete step keeps its result, and
//! each part that worked at the stop gets the message `REVIEW RESTORED` 1 time.
//!
//! The lead uses no context while it waits: it gets 1 message. The part panes stay open until
//! `reviewer close`, so the lead can send a part a fix to check again (RE-CHECK).

use crate::access::{ENV_PROGRAM, MARK};
use crate::agentcli::start::start_command;
use crate::agentcli::{CLI, STATE, TITLE, WAITING};
use crate::catalog::{self, Cli};
use crate::config::{ReviewMode, Reviewers};
use crate::messaging::log;
use crate::mux::{Mux, PaneId, PaneSpec, Tmux};
use crate::output::{put, result};
use crate::process;
use crate::project::agent_folder;
use crate::review::gate;
use crate::review::numbers::{self, Event};
use crate::say;
use crate::session::panes::{self, pane_of};
use crate::session::reviewer::{self, CAUSE, CONTINUE, FOLDER, LEAD, MODE, PART};
use crate::session::{self, Project, named_panes, set_agent_options, settled, workspace};
use crate::statefile::{self, LockFile};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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
/// The file whose presence stops the gate of the runner. It is not `STOP_FILE`: a runner whose
/// session ended stops only its own gate, and the runner of the restored session starts a new one.
const GATE_STOP_FILE: &str = "gate.stop";
/// The message of the end of the review, until the lead got it. A stop of the session can come
/// before that: then the runner of the restored session sends it.
const MESSAGE_FILE: &str = "message.txt";
/// The lock of the runner. A runner lives after the end of its session until its next read (tmux
/// 3.7c does not stop the processes of a job), and the runner of the restored session waits for it.
const RUNNER_LOCK: &str = ".runner.lock";
/// The message of the runner to a part that worked at the stop of the session.
const RESTORED: &str =
    "REVIEW RESTORED — continue your part. The session stopped and started again.";
/// The most sends of 1 message to the lead: 20 tries 30 seconds apart are 10 minutes.
const MESSAGE_TRIES: usize = 20;
/// The variable that gives the gate its stop file (`src/review/gate.rs`).
pub const ENV_GATE_STOP: &str = "LOOPNESS_GATE_STOP";
/// The variable that gives the gate the file that it makes while it waits (`src/review/queue.rs`).
pub const ENV_GATE_WAIT: &str = "LOOPNESS_GATE_WAIT";
/// The detail of the step `gate` while a gate of the review waits. The status stays `running`: each other
/// word ends `wait-gate` with the exit code of a green gate.
const GATE_WAITS: &str = "waits for a free place";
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

/// Write `state.json`.
fn save_state(folder: &Path, state: &State) -> Result<()> {
    let text = serde_json::to_string_pretty(state)? + "\n";
    statefile::replace(&folder.join("state.json"), text)
        .with_context(|| format!("cannot write the state of {}", folder.display()))
}

/// The status of the step `step`. Empty: the step has no state yet.
pub fn step_status<'a>(state: &'a State, step: &str) -> &'a str {
    state
        .steps
        .get(step)
        .map_or("", |step| step.status.as_str())
}

/// The state of the review of the lead `lead` in `folder` when its runner did not end before a stop
/// of the session: it worked, or the lead did not get its message. None: a restore starts no runner.
///
/// An error when a restore must not continue the review. The workspace and `state.json` are input: a
/// repository can have them. The runner writes into the folder, and it starts the gates and the
/// parts of the state.
pub fn unfinished(project: &Project, lead: &str, folder: &str) -> Result<Option<State>> {
    if folder.is_empty() {
        return Ok(None);
    }
    let path = Path::new(folder);
    check_folder(project, path)?;
    let state = load_state(path).context("loopness cannot read its `state.json`")?;
    if state.review.lead != lead || state.review.folder != folder {
        bail!("its `state.json` is the state of a different review");
    }
    if step_status(&state, "runner") != "running" && !path.join(MESSAGE_FILE).is_file() {
        return Ok(None);
    }
    // The name of a service goes into a path and into the arguments of the gate.
    let known = |service: &ReviewService| project.config.service(&service.name).is_some();
    if !state.review.services.iter().all(known) {
        bail!("a service of the review is not in loopness.toml");
    }
    Ok(Some(state))
}

/// An error when the review folder `folder` is not a folder in `tasks/` of codereview, or when a
/// symbolic link in it can take a write of the runner out of it.
fn check_folder(project: &Project, folder: &Path) -> Result<()> {
    // The real path has no `..` and no symbolic link.
    let Ok(real) = folder.canonicalize() else {
        bail!("the review folder does not exist");
    };
    let tasks = folder_of(project, "")?.canonicalize();
    if !tasks.is_ok_and(|tasks| real != tasks && real.starts_with(tasks)) {
        bail!("the review folder is not in the tasks folder of codereview");
    }
    if has_link(folder)? {
        bail!("the review folder has a symbolic link");
    }
    Ok(())
}

/// True when `folder`, or a folder `gate-<service>` in it, has a symbolic link.
fn has_link(folder: &Path) -> Result<bool> {
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let gate = kind.is_dir() && entry.file_name().to_string_lossy().starts_with("gate-");
        if kind.is_symlink() || (gate && has_link(&entry.path())?) {
            return Ok(true);
        }
    }
    Ok(false)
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

/// The part panes of a review that are open: the pane of each part, and the state of its CLI.
pub type PartPanes = BTreeMap<String, (PaneId, String)>;

/// The step `step` of a part as it is now. A person can send the prompt by hand to a part that did not
/// get it. So for `error` and `timeout`, the result comes from the part file `file` first, and then from
/// the state `pane_state` of its pane (`docs/scenarios/reviewers.md`). A step with no time of its start
/// shows no time.
fn part_now(step: &Step, file: &Path, pane_state: &str) -> Step {
    let error = step.status == "error";
    if !error && step.status != "timeout" {
        return step.clone();
    }
    let new = |status: &str| Step {
        status: status.to_string(),
        ..Step::default()
    };
    match part_findings(file) {
        Some(findings) => Step {
            findings: Some(findings),
            // The times of an error are the times of a prompt that did not arrive.
            started: if error { 0 } else { step.started },
            ended: if error { 0 } else { step.ended },
            ..new("done")
        },
        None if error && matches!(pane_state, "busy" | "waiting") => new("running"),
        None => step.clone(),
    }
}

/// The file of the findings of the part `part`.
fn part_file(folder: &Path, part: &str) -> PathBuf {
    folder.join(format!("part-{part}.md"))
}

/// The state `state` of the review in `folder`, with each part as it is now (`part_now`).
pub fn live(folder: &Path, mut state: State, panes: &PartPanes) -> State {
    for part in PARTS {
        if let Some(step) = state.steps.get_mut(part) {
            let pane_state = panes.get(part).map_or("", |(_, state)| state.as_str());
            *step = part_now(step, &part_file(folder, part), pane_state);
        }
    }
    state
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
        MESSAGE_FILE.to_string(),
    ];
    old.extend(PARTS.iter().map(|part| format!("part-{part}.md")));
    for name in old {
        let _ = std::fs::remove_file(folder.join(name));
    }
    let scenarios = bundle
        .map(|bundle| bundle.join("scenarios.md"))
        .filter(|path| path.is_file());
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
    };
    statefile::replace(&folder.join("context.md"), context(&review))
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
    start_runner(&project, &tmux, &folder.to_string_lossy())?;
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

/// Start the runner of the review in `folder` as a job of the tmux server.
pub fn start_runner(project: &Project, tmux: &Tmux, folder: &str) -> Result<()> {
    reviewer::job(
        project,
        tmux,
        &["review", "run", folder],
        &[ENV_POLL],
        Some(&Path::new(folder).join("runner.log")),
    )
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

/// The part panes of the lead `lead`: the part, its pane and the state of its CLI. The state is
/// `ended`, `waiting` (for a person), or the state of the last hook.
pub fn part_panes(
    tmux: &Tmux,
    session: &str,
    lead: &str,
) -> Result<Vec<(String, (PaneId, String))>> {
    Ok(tmux
        .panes(session, &[PART, LEAD, STATE, WAITING])?
        .into_iter()
        .filter(|pane| !pane.options[0].is_empty() && pane.options[1] == lead)
        .map(|pane| {
            let state = if pane.dead {
                "ended"
            } else if pane.options[3] == "1" {
                "waiting"
            } else {
                &pane.options[2]
            };
            (pane.options[0].clone(), (pane.id, state.to_string()))
        })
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
            for file in [STOP_FILE, GATE_STOP_FILE] {
                statefile::replace(&folder.join(file), "")
                    .with_context(|| format!("cannot stop the runner of {}", folder.display()))?;
            }
            did.push("stopped the runner".to_string());
        }
    }
    for (part, (pane, _)) in part_panes(tmux, project.session(), lead)? {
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

/// The part panes of the review `review`. None with no session, and none when its lead works on a
/// different review: the panes are then the panes of that review.
fn review_panes(cwd: &Path, review: &Review) -> Result<PartPanes> {
    let (project, tmux) = session::running(cwd)?;
    let named = named_panes(&tmux, project.session())?;
    let lead = pane_of(&named, &review.lead).context("the lead has no pane")?;
    if tmux.pane_option(&lead.id, FOLDER)?.as_ref() != Some(&review.folder) {
        return Ok(PartPanes::new());
    }
    let panes = part_panes(&tmux, project.session(), &review.lead)?;
    Ok(panes.into_iter().collect())
}

/// `loopness review status DIR`.
pub fn status(cwd: &Path, folder: &str) -> Result<()> {
    let project = session::project(cwd, None)?;
    let folder = folder_of(&project, folder)?;
    let state =
        load_state(&folder).with_context(|| format!("no state.json in {}", folder.display()))?;
    let panes = review_panes(cwd, &state.review).unwrap_or_default();
    let state = live(&folder, state, &panes);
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
            let findings = match step.findings {
                None => String::new(),
                Some(1) => ", 1 finding".to_string(),
                Some(count) => format!(", {count} findings"),
            };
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
    let step = state.steps.get("gate").cloned().unwrap_or_default();
    if matches!(step.status.as_str(), "" | "running") {
        let text = match step.detail.as_str() {
            "" => "The gate still runs.".to_string(),
            detail => format!("The gate {detail}."),
        };
        return ("running".to_string(), text);
    }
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

/// The title of the pane of the part `part` of the reviewer `lead`.
pub fn part_title(part: &str, lead: &str) -> String {
    format!("PART {}: {lead}", part.to_uppercase())
}

/// The hidden command `review run DIR`: the runner of parts mode. After a restore of the session, it
/// continues from `state.json`.
pub fn run(cwd: &Path, text: &str) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let folder = PathBuf::from(text);
    let session = workspace::session_id(&tmux, project.session());
    let state = load_state(&folder).context("the review folder has no state.json")?;
    let mut review = state.review.clone();
    // `review start` writes no step of the gate: the runner writes it.
    let restored = !step_status(&state, "gate").is_empty();
    let lock = statefile::open_lock(&folder.join(RUNNER_LOCK))?;
    if restored {
        lock.lock().context("cannot take the lock of the runner")?;
        // The runner before can complete the review in this time.
        let Some(state) = unfinished(&project, &review.lead, text)? else {
            put("runner: the review is complete");
            return Ok(());
        };
        review = state.review;
    } else {
        // A new review does not wait: the runner of the review before can still try its message.
        let _ = lock.try_lock();
    }
    let runner = Runner {
        project,
        tmux,
        folder,
        review,
        session,
        restored,
    };
    let mut gates = Vec::new();
    let end = runner.run(&mut gates);
    if runner.ended() {
        // A step of the runner can fail because its session ended. The state stays as it is: the
        // runner of the restored session continues from it.
        runner.stop_gates(gates);
        put("runner: the session ended");
        return Ok(());
    }
    if let Err(error) = end {
        if runner.stopped() {
            // A stop closes the windows of the parts: a step on such a window then fails.
            let _ = set_step(&runner.folder, "runner", |step| {
                step.status = "stopped".to_string();
                step.ended = now();
            });
            put(&format!("runner: stopped ({error:#})"));
            return Ok(());
        }
        let text = format!(
            "REVIEW RUNNER ERROR — {} — {error:#}. Do the review in solo mode.",
            runner.review.folder
        );
        runner.keep_message(&text);
        let _ = set_step(&runner.folder, "runner", |step| {
            step.status = "error".to_string();
            step.detail = format!("{error:#}");
        });
        runner.tell_lead(&text);
        put(&format!("runner: error: {error:#}"));
    }
    Ok(())
}

/// The parts that run: the time of their start, and their pane.
type Running = BTreeMap<&'static str, (Instant, PaneId)>;
/// The gate of each service that runs.
type Gates = Vec<(String, JoinHandle<GateOf>)>;

/// The wait of the gates at the last read of the runner.
struct GateWait {
    waits: bool,
    read: Instant,
}

struct Runner {
    project: Project,
    tmux: Tmux,
    folder: PathBuf,
    review: Review,
    /// The session of the runner (`workspace::session_id`).
    session: Option<String>,
    /// The runner continues a review after a restore of its session.
    restored: bool,
}

impl Runner {
    fn log(&self, text: &str) {
        put(&format!("{} {text}", now()));
    }

    fn stopped(&self) -> bool {
        self.folder.join(STOP_FILE).exists()
    }

    /// True when the session of the runner ended, also when a new session has its name. Its pane IDs
    /// can then be panes of the new session.
    fn ended(&self) -> bool {
        workspace::session_id(&self.tmux, self.project.session()) != self.session
    }

    /// Run `loopness send` as the agent `sender`. The result is its exit code.
    fn send(&self, sender: &str, agent: &str, text: &str) -> i32 {
        std::env::current_exe()
            .ok()
            .and_then(|program| {
                process::status(
                    Command::new(program)
                        .args(["send", agent, text])
                        .current_dir(&self.project.root)
                        .env(crate::agentcli::ENV_AGENT, sender)
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null()),
                )
                .ok()
            })
            .and_then(|status| status.code())
            .unwrap_or(-1)
    }

    /// Keep the message `text` for the lead in the review folder until the lead got it.
    fn keep_message(&self, text: &str) {
        let _ = statefile::replace(&self.folder.join(MESSAGE_FILE), text);
    }

    /// Wait until the CLI of the lead shows its input line: after a restore, it can still start.
    fn wait_for_lead(&self) -> Result<()> {
        let clis = catalog::clis()?;
        let lead = &self.review.lead;
        let named = named_panes(&self.tmux, self.project.session())?;
        if let Some(pane) = pane_of(&named, lead)
            && let Some(cli) = clis.get(&pane.options[3])
        {
            self.log(&panes::wait(&self.tmux, &pane.id, lead, cli));
        }
        Ok(())
    }

    /// Send a message to the lead. `send` types nothing when the pane of the lead waits for a
    /// person or has text in its input line (exit 4): then send it again later, for
    /// `MESSAGE_TRIES` times. After exit 3 the text is in the input line of the lead: a new send
    /// cannot type it again, and the person or the CLI submits it. When the session ends first, the
    /// message stays in the review folder.
    fn tell_lead(&self, text: &str) {
        let mut code = 0;
        for _ in 0..MESSAGE_TRIES {
            // Also before the first try: in `wait_for_lead`, the session can end and start again.
            if self.ended() {
                return;
            }
            code = self.send(RUNNER, &self.review.lead, text);
            if code == 0 || code == 3 || self.stopped() {
                break;
            }
            std::thread::sleep(Duration::from_secs_f64(3.0 * poll()));
        }
        let _ = std::fs::remove_file(self.folder.join(MESSAGE_FILE));
        self.log(&format!(
            "message to {} (send exit {code}): {}",
            self.review.lead,
            text.chars().take(200).collect::<String>()
        ));
    }

    /// The file that is there while the gate of `service` waits for a free place.
    fn wait_file(&self, service: &str) -> PathBuf {
        self.folder.join(format!("gate-{service}.waits"))
    }

    /// Read which gates wait for a free place. The state gets the start and the end of the wait. The time
    /// limit of each part in `running` stands still while a gate waits.
    fn follow_wait(
        &self,
        gates: &Gates,
        running: &mut Running,
        before: &mut GateWait,
    ) -> Result<()> {
        // A gate that a person killed leaves its file.
        let waits = gates
            .iter()
            .any(|(service, gate)| !gate.is_finished() && self.wait_file(service).exists());
        let read = Instant::now();
        let passed = read - before.read;
        if waits || before.waits {
            // A part that started after the last read gets a full time limit, not more.
            for (begin, _) in running.values_mut() {
                *begin = (*begin + passed).min(read);
            }
        }
        if waits != before.waits {
            set_step(&self.folder, "gate", |step| {
                step.detail = if waits { GATE_WAITS } else { "" }.to_string();
                if !waits {
                    step.started = now();
                }
            })?;
            self.log(match waits {
                true => "gate: waits for a free place",
                false => "gate: the wait ended",
            });
        }
        *before = GateWait { waits, read };
        Ok(())
    }

    /// The gate of 1 service: `loopness gate` writes its report into the review folder. The main
    /// thread of the runner starts it, and a thread waits for its end.
    fn gate(&self, service: &ReviewService) -> JoinHandle<GateOf> {
        let out = self.folder.join(format!("gate-{}", service.name));
        let name = service.name.clone();
        // The gate of a session that ended hard can leave the file.
        let wait = self.wait_file(&name);
        let _ = std::fs::remove_file(&wait);
        let child = std::env::current_exe().and_then(|program| {
            process::start(
                Command::new(program)
                    .args(["gate", &name, "--base", &self.review.base, "--out"])
                    .arg(&out)
                    .env(ENV_GATE_STOP, self.folder.join(GATE_STOP_FILE))
                    .env(ENV_GATE_WAIT, &wait)
                    .env(ENV_PROGRAM, MARK)
                    .current_dir(&self.project.root)
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped()),
            )
        });
        std::thread::spawn(move || {
            let Ok(output) = child.and_then(Child::wait_with_output) else {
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
        // The folder comes from the config: `state.json` is input.
        let folder = agent_folder(&self.project.root, &self.project.config, "codereview")
            .context("the project has the agent codereview")?;
        let name = format!("{}-{part}", self.review.lead);
        let tasks = crate::project::tasks_folder(&self.project.root);
        let home = crate::config::registry::home();
        let start = start_command(cli, &runtime, &folder, &tasks, &name, None, home.as_deref());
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
        let title = part_title(part, &self.review.lead);
        self.tmux.set_pane_option(&pane, TITLE, &title)?;
        self.log(&panes::wait(&self.tmux, &pane, &name, cli));
        let code = self.send(&self.review.lead, &name, &self.prompt(part));
        self.log(&format!("{part}: started in {} (send exit {code})", pane.0));
        Ok(Some((pane, code)))
    }

    /// The prompt of the part `part`.
    fn prompt(&self, part: &str) -> String {
        format!("/codereview part {part} {}", self.review.folder)
    }

    /// Tell each part that worked at the stop of the session to continue, 1 time: its pane has the
    /// option `CONTINUE` until then. A part whose CLI session did not resume knows nothing of its
    /// work: it gets its prompt again. `ready` has the time since the input line of a pane shows.
    fn continue_parts(&self, ready: &mut BTreeMap<String, Option<Instant>>) -> Result<()> {
        let clis = catalog::clis()?;
        let panes = self
            .tmux
            .panes(self.project.session(), &[CONTINUE, PART, LEAD, CLI])?;
        let marked = panes
            .iter()
            .filter(|pane| !pane.options[0].is_empty() && pane.options[2] == self.review.lead);
        for pane in marked {
            let cli = clis.get(&pane.options[3]);
            if !cli.is_some_and(|cli| self.ready(&pane.id, cli, ready)) {
                continue;
            }
            let part = &pane.options[1];
            let text = if pane.options[0] == "new" {
                self.prompt(part)
            } else {
                RESTORED.to_string()
            };
            let name = format!("{}-{part}", self.review.lead);
            let code = self.send(RUNNER, &name, &text);
            self.log(&format!("{part}: continues (send exit {code})"));
            // Exit 3: the text is in the input line. A new send cannot type it again.
            if code == 0 || code == 3 {
                let _ = workspace::clear(&self.tmux, &pane.id, CONTINUE);
            }
        }
        Ok(())
    }

    /// True when a text can go into the pane `pane` (`settled`).
    fn ready(
        &self,
        pane: &PaneId,
        cli: &Cli,
        since: &mut BTreeMap<String, Option<Instant>>,
    ) -> bool {
        let screen = self.tmux.capture_escaped(pane).unwrap_or_default();
        settled(cli, &screen, since.entry(pane.0.clone()).or_default())
    }

    /// Close each part window of the lead: also a part that is complete, because the review
    /// starts again after the fix round.
    fn close_parts(&self) -> Result<()> {
        for (_, (pane, _)) in part_panes(&self.tmux, self.project.session(), &self.review.lead)? {
            let _ = self.tmux.kill_window(&pane);
        }
        Ok(())
    }

    fn run(&self, gates: &mut Gates) -> Result<()> {
        // The review can stop while the runner waits for its lock.
        if self.halted()? {
            return Ok(());
        }
        if let Ok(text) = std::fs::read_to_string(self.folder.join(MESSAGE_FILE)) {
            // The session stopped before the lead got the message of the end.
            return self.end(&text);
        }
        // A part file can be complete since the last read of the runner before.
        self.follow_parts(&mut Running::new())?;
        let state = load_state(&self.folder).context("no state.json")?;
        let gate_done = matches!(step_status(&state, "gate"), "green" | "incomplete");
        if !gate_done {
            self.start_gates(gates)?;
        }
        let (waiting, running) = self.plan_parts(&state)?;
        if self.rounds(gates, gate_done, waiting, running)? {
            let state = load_state(&self.folder).context("no state.json")?;
            self.end(&done_message(&self.review, &state))?;
        }
        Ok(())
    }

    /// End the review: write the state of the runner, and tell the lead.
    fn end(&self, text: &str) -> Result<()> {
        self.keep_message(text);
        set_step(&self.folder, "runner", |step| {
            step.status = "done".to_string();
            step.ended = now();
        })?;
        if self.restored {
            self.wait_for_lead()?;
        }
        self.tell_lead(text);
        Ok(())
    }

    /// Start the gate of each service. A gate that ran at the stop of the session starts again.
    fn start_gates(&self, gates: &mut Gates) -> Result<()> {
        // A computer that stopped can leave the file.
        let _ = std::fs::remove_file(self.folder.join(GATE_STOP_FILE));
        let started = now();
        set_step(&self.folder, "gate", |step| {
            step.status = "running".to_string();
            step.detail = String::new();
            step.started = started;
        })?;
        self.log("gate: start, with the parts");
        gates.extend(
            self.review
                .services
                .iter()
                .map(|service| (service.name.clone(), self.gate(service))),
        );
        Ok(())
    }

    /// Stop the gates of a session that ended, and wait for their end: the runner of the restored
    /// session starts them again, and 2 gates of 1 service must not run at the same time.
    fn stop_gates(&self, gates: Gates) {
        let file = self.folder.join(GATE_STOP_FILE);
        let _ = statefile::replace(&file, "");
        for (_, gate) in gates {
            let _ = gate.join();
        }
        let _ = std::fs::remove_file(&file);
    }

    /// Read the state of the review again and again, and do its next steps. True when each step is
    /// complete, and false when the review or its session stopped, or when the gate ended the
    /// review.
    fn rounds(
        &self,
        gates: &mut Gates,
        mut gate_done: bool,
        mut waiting: Vec<&'static str>,
        mut running: Running,
    ) -> Result<bool> {
        let timeout = self.project.config.reviewers.part_timeout_minutes * 60.0;
        let mut ready = BTreeMap::new();
        let mut wait = GateWait {
            waits: false,
            read: Instant::now(),
        };
        while !self.halted()? {
            let mut state = load_state(&self.folder).context("no state.json")?;
            state.alive = now();
            save_state(&self.folder, &state)?;
            self.follow_parts(&mut running)?;
            // The results come after this read of the gate and before `gate_end`: a part that wrote
            // its result before the end of a red gate keeps it. They also come before
            // `continue_parts`: a part can write its result before the stop of the session.
            let gate_ends = !gate_done && gates.iter().all(|(_, gate)| gate.is_finished());
            self.follow_wait(gates, &mut running, &mut wait)?;
            self.check_running(&mut running, timeout)?;
            if gate_ends {
                gate_done = true;
                if self.gate_end(gates, &mut running, &mut waiting)? {
                    return Ok(false);
                }
            }
            if self.restored {
                self.continue_parts(&mut ready)?;
            }
            self.start_parts(&mut waiting, &mut running, gate_done)?;
            if gate_done && waiting.is_empty() && self.complete(&mut running)? {
                return Ok(true);
            }
            std::thread::sleep(Duration::from_secs_f64(poll()));
        }
        Ok(false)
    }

    /// True when no part runs. The start of a part can take 30 seconds: in that time, a person can send
    /// the prompt by hand to a part with an error. Then the review is not complete.
    fn complete(&self, running: &mut Running) -> Result<bool> {
        if running.is_empty() {
            self.follow_parts(running)?;
        }
        Ok(running.is_empty())
    }

    /// Write the new status of each part with `error` or `timeout` (`part_now`). A part that works after
    /// a prompt by hand goes into `running`, with a new time limit.
    fn follow_parts(&self, running: &mut Running) -> Result<()> {
        let state = load_state(&self.folder).context("no state.json")?;
        let mut panes: PartPanes =
            part_panes(&self.tmux, self.project.session(), &self.review.lead)?
                .into_iter()
                .collect();
        let new = live(&self.folder, state.clone(), &panes);
        for part in PARTS {
            let (before, status) = (step_status(&state, part), step_status(&new, part));
            if status == before {
                continue;
            }
            self.log(&format!("{part}: {status}, after {before}"));
            let mut step = new.steps[part].clone();
            if status == "running"
                && let Some((pane, _)) = panes.remove(part)
            {
                step.started = now();
                running.insert(part, (Instant::now(), pane));
            }
            set_step(&self.folder, part, |old| *old = step)?;
        }
        Ok(())
    }

    /// True when the session of the runner ended, or when the review stopped: then the runner has
    /// the status `stopped`.
    fn halted(&self) -> Result<bool> {
        if self.ended() {
            return Ok(true);
        }
        if !self.stopped() {
            return Ok(false);
        }
        self.log("stopped");
        set_step(&self.folder, "runner", |step| {
            step.status = "stopped".to_string();
            step.ended = now();
        })?;
        Ok(true)
    }

    /// The parts that wait and the parts that run, with their state in `state.json`. A part with a
    /// result keeps it. A part that worked at the stop of the session works again, and its time limit
    /// starts again. Each other part waits, or it is skipped with its cause.
    fn plan_parts(&self, state: &State) -> Result<(Vec<&'static str>, Running)> {
        let mut open: PartPanes =
            part_panes(&self.tmux, self.project.session(), &self.review.lead)?
                .into_iter()
                .collect();
        let (mut waiting, mut running) = (Vec::new(), Running::new());
        for part in PARTS {
            match (step_status(state, part), open.remove(part)) {
                ("running", Some((pane, _))) => {
                    set_step(&self.folder, part, |step| step.started = now())?;
                    running.insert(part, (Instant::now(), pane));
                }
                ("" | "waiting" | "running", _) if self.plan_part(part)? => waiting.push(part),
                // The old runner can complete a part after the restore read the state.
                (_, Some((pane, _))) => {
                    let _ = workspace::clear(&self.tmux, &pane, CONTINUE);
                }
                _ => {}
            }
        }
        Ok((waiting, running))
    }

    /// Write the state of the part `part`: waiting, or skipped with its cause. True when it waits.
    fn plan_part(&self, part: &str) -> Result<bool> {
        let cause = self.skip_cause(part);
        let status = if cause.is_empty() {
            "waiting"
        } else {
            "skipped"
        };
        set_step(&self.folder, part, |step| {
            step.status = status.to_string();
            step.detail = cause.to_string();
        })?;
        Ok(cause.is_empty())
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
        jobs: &mut Gates,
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
            self.end(&gate_message(&self.review, &verdicts, overall))?;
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

    /// Start the waiting parts, one after the other. The correctness part waits for the end of the gate.
    fn start_parts(
        &self,
        waiting: &mut Vec<&'static str>,
        running: &mut Running,
        gate_done: bool,
    ) -> Result<()> {
        while let Some(at) = waiting
            .iter()
            .position(|part| gate_done || *part != AFTER_GATE)
        {
            // A stop during the start of the parts: start no more part.
            if self.stopped() {
                break;
            }
            let part = waiting.remove(at);
            let Some((pane, code)) = self.start_part(part)? else {
                break;
            };
            if self.ended() {
                bail!("the session ended");
            }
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
            running.insert(part, (Instant::now(), pane));
        }
        Ok(())
    }

    /// End each running part that wrote its result, or that has no result in its time limit.
    fn check_running(&self, running: &mut Running, timeout: f64) -> Result<()> {
        let mut complete = Vec::new();
        for (part, (begin, pane)) in running.iter() {
            if let Some(findings) = part_findings(&part_file(&self.folder, part)) {
                let ended = now();
                set_step(&self.folder, part, |step| {
                    step.status = "done".to_string();
                    step.findings = Some(findings);
                    step.ended = ended;
                })?;
                self.log(&format!("{part}: done, {findings} findings"));
                let _ = workspace::clear(&self.tmux, pane, CONTINUE);
                complete.push(*part);
            } else if begin.elapsed().as_secs_f64() >= timeout {
                let ended = now();
                set_step(&self.folder, part, |step| {
                    step.status = "timeout".to_string();
                    step.detail = "no result in its time".to_string();
                    step.ended = ended;
                })?;
                // Close it: its CLI can still work.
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The table of `docs/scenarios/reviewers.md`, "The status of a part with `error` or `timeout`".
    #[test]
    fn the_status_of_a_part_now() {
        let folder = tempfile::tempdir().unwrap();
        let (complete, open) = (folder.path().join("complete"), folder.path().join("open"));
        statefile::replace(&complete, "F1\n\nFindings: 2.\n").unwrap();
        statefile::replace(&open, "F1\n").unwrap();
        let missing = folder.path().join("missing");
        let now = |status: &str, file: &Path, pane_state: &str| {
            let step = Step {
                status: status.to_string(),
                detail: "a cause".to_string(),
                started: 100,
                ended: 130,
                ..Step::default()
            };
            let step = part_now(&step, file, pane_state);
            let times = (step.started, step.ended);
            (step.status, step.detail, step.findings, times)
        };
        let step = |status: &str, detail: &str, findings, times| {
            (status.to_string(), detail.to_string(), findings, times)
        };
        for state in ["busy", "waiting", "idle", "ended", ""] {
            let done = |times| step("done", "", Some(2), times);
            assert_eq!(now("error", &complete, state), done((0, 0)), "{state}");
            assert_eq!(now("timeout", &complete, state), done((100, 130)));
            for file in [&open, &missing] {
                let error = match state {
                    "busy" | "waiting" => step("running", "", None, (0, 0)),
                    _ => step("error", "a cause", None, (100, 130)),
                };
                assert_eq!(now("error", file, state), error, "{state}");
            }
            for status in ["waiting", "running", "done", "skipped", "timeout"] {
                let same = step(status, "a cause", None, (100, 130));
                assert_eq!(now(status, &open, state), same, "{status} {state}");
            }
            let running = step("running", "a cause", None, (100, 130));
            assert_eq!(now("running", &complete, state), running, "{state}");
        }
    }
}
