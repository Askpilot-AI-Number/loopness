//! `loopness send`, `broadcast`, `capture` and `focus` (`docs/scenarios/messaging.md`).
//!
//! A message goes into the pane of an agent as a bracketed paste, then Enter. Before the text,
//! the pane must not wait for a person: in each CLI, a key or a text in a dialog can approve a
//! command. After Enter, the prompt count of the hook (S3) or the screen of the input line tells
//! whether the CLI took the message.

use crate::agentcli::PROMPTS;
use crate::agentcli::screen::{InputState, input_state, shows_dialog};
use crate::catalog::{self, Cli, Clis};
use crate::config::Service;
use crate::messaging::log;
use crate::mux::{Mux, PaneId, PaneInfo, Tmux};
use crate::project::agent_folder;
use crate::session::{self, Project, agent_window, panes::pane_of};
use anyhow::{Context, Result, bail};
use std::fs::{self, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

/// The exit codes of `send` and `broadcast`. An error gives 2.
pub const PENDING: u8 = 3;
pub const WAITS: u8 = 4;
pub const DIRTY: u8 = 5;
pub const NO_CLI: u8 = 6;

/// The markers of a bracketed paste. They keep a long text in 1 piece, and an inner newline does
/// not submit the first part alone.
const PASTE_START: &str = "\x1b[200~";
const PASTE_END: &str = "\x1b[201~";
/// The skill of a dispatch (`docs/ARCHITECTURE.md`, the protocol words).
const DISPATCH: &str = "teamwork";
/// The most Enter presses for 1 message, and the first wait after an Enter (it doubles).
const MAX_ENTERS: usize = 3;
const FIRST_SETTLE: Duration = Duration::from_millis(400);

/// The result of the check before the text.
enum Check {
    Ready,
    /// A dialog or a question waits for a person.
    Waits(&'static str),
    /// The input line has text: a draft of a person, or a message that did not submit.
    Text,
    /// The CLI of the pane ended.
    Ended,
}

/// The result of a message after Enter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Delivery {
    Submitted,
    Pending,
    /// No input line of the CLI on the screen: the result cannot be checked.
    Unknown,
}

/// The positions of the pane options of `agent_window`.
const AGENT_AT: usize = 0;
const WAITING_AT: usize = 2;
const CLI_AT: usize = 3;

fn cli_of<'a>(clis: &'a Clis, pane: &PaneInfo) -> Result<&'a Cli> {
    let key = &pane.options[CLI_AT];
    clis.get(key).with_context(|| {
        format!(
            "the pane {} has the CLI `{key}`, which the catalog does not have",
            pane.id.0
        )
    })
}

/// The text as the CLI gets it in the paste: no newline at its end, each newline as CR, and no
/// escape character, so the text cannot end the paste. In a paste, Claude Code 2.1.345 drops an
/// LF and keeps a CR (`docs/cli-checks.md`), and `tmux paste-buffer` also sends CR.
fn paste_text(text: &str) -> String {
    text.trim_end_matches(['\n', '\r'])
        .replace("\r\n", "\r")
        .replace('\n', "\r")
        .replace('\x1b', "")
}

/// The message in the form of the CLI of the recipient: a first word `/<name>`, where `<name>` is
/// a skill in the folder of the recipient, becomes the skill call of its CLI (for example
/// `$teamwork` for Codex). Each other text stays as it is.
fn translate(text: &str, folder: &Path, cli: &Cli) -> String {
    let Some(rest) = text.strip_prefix('/') else {
        return text.to_string();
    };
    let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    let (name, tail) = rest.split_at(end);
    let skill = folder.join(&cli.skills_dir).join(name).join("SKILL.md");
    if name.is_empty() || !skill.is_file() {
        return text.to_string();
    }
    format!("{}{tail}", cli.skill_call.replace("<skill>", name))
}

/// True for a dispatch: a message that starts with `/teamwork`.
fn is_dispatch(text: &str) -> bool {
    let text = text.trim_start();
    text.strip_prefix('/')
        .and_then(|rest| rest.strip_prefix(DISPATCH))
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
}

/// The number of uncommitted files in the folder of a service. The folders of the other services
/// in it do not count: a root service can hold the repositories of other services. None when git
/// cannot read the folder.
fn uncommitted(project: &Project, service: &Service) -> Option<usize> {
    let mut pathspec = vec![".".to_string()];
    for other in project
        .config
        .services
        .iter()
        .filter(|other| other.name != service.name)
    {
        let inside = if service.path == Path::new(".") {
            Some(other.path.as_path())
        } else {
            other.path.strip_prefix(&service.path).ok()
        };
        if let Some(inside) = inside.filter(|inside| !inside.as_os_str().is_empty()) {
            pathspec.push(format!(":(exclude){}", inside.display()));
        }
    }
    let output = Command::new("git")
        .arg("-C")
        .arg(project.root.join(&service.path))
        .args(["status", "--porcelain", "--"])
        .args(&pathspec)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter(|line| !line.is_empty())
            .count(),
    )
}

/// The check before the text. A waiting mark can be old: a person who answers a dialog with Esc
/// fires no hook. When the screen shows the input line of the CLI and no dialog, the mark is old.
fn precheck(tmux: &Tmux, pane: &PaneInfo, cli: &Cli) -> Result<Check> {
    if pane.dead {
        return Ok(Check::Ended);
    }
    let screen = tmux.capture(&pane.id)?;
    if shows_dialog(&cli.screen, &screen) {
        return Ok(Check::Waits("a dialog"));
    }
    let input = input_state(&cli.screen, &screen);
    if input == InputState::Pending {
        return Ok(Check::Text);
    }
    if pane.options[WAITING_AT] == "1" && input != InputState::Submitted {
        return Ok(Check::Waits("a question"));
    }
    Ok(Check::Ready)
}

/// The time for the CLI to read a paste before the Enter (`paste_wait_ms` of its catalog entry):
/// a base time, a time for each 1000 characters, and a most time.
fn paste_wait(cli: &Cli, length: usize) -> Duration {
    let [base, per_thousand, most] = cli.paste_wait_ms;
    Duration::from_millis((base + length as u64 * per_thousand / 1000).min(most))
}

fn prompts(tmux: &Tmux, pane: &PaneId) -> Option<u64> {
    tmux.pane_option(pane, PROMPTS)
        .ok()
        .flatten()
        .and_then(|value| value.parse().ok())
}

fn delivery(tmux: &Tmux, pane: &PaneId, cli: &Cli, before: Option<u64>) -> Delivery {
    let now = prompts(tmux, pane);
    if now.is_some() && now > before {
        return Delivery::Submitted;
    }
    match tmux
        .capture(pane)
        .map(|screen| input_state(&cli.screen, &screen))
    {
        Ok(InputState::Submitted) => Delivery::Submitted,
        Ok(InputState::Pending) => Delivery::Pending,
        _ => Delivery::Unknown,
    }
}

/// Press Enter in each pane, and check the result. A pane gets 1 more Enter only when the text
/// stays in its input line and its CLI has `second_enter`. The result: the delivery of each pane
/// and the number of Enter rounds.
fn submit(tmux: &Tmux, panes: &[(PaneId, &Cli)], length: usize) -> Result<(Vec<Delivery>, usize)> {
    let before: Vec<Option<u64>> = panes.iter().map(|(pane, _)| prompts(tmux, pane)).collect();
    let wait = panes
        .iter()
        .map(|(_, cli)| paste_wait(cli, length))
        .max()
        .unwrap_or_default();
    sleep(wait);
    let mut results = vec![Delivery::Unknown; panes.len()];
    let mut pending: Vec<usize> = (0..panes.len()).collect();
    let mut rounds = 0;
    let mut settle = FIRST_SETTLE;
    while !pending.is_empty() && rounds < MAX_ENTERS {
        for index in &pending {
            tmux.send_enter(&panes[*index].0)?;
        }
        rounds += 1;
        sleep(settle);
        let mut still = Vec::new();
        for index in pending {
            let (pane, cli) = &panes[index];
            let result = delivery(tmux, pane, cli, before[index]);
            if result == Delivery::Pending && cli.second_enter && rounds < MAX_ENTERS {
                still.push(index);
            }
            results[index] = result;
        }
        pending = still;
        settle *= 2;
    }
    Ok((results, rounds))
}

/// The lock of the messages of a session: 1 `send` or `broadcast` at a time types into its panes.
/// 2 messages at the same time to 1 pane merge in its input line.
struct Lock(PathBuf);

/// The longest wait for the lock. A message takes about 8 seconds at most: the paste wait and 3
/// Enter presses.
const LOCK_WAIT: Duration = Duration::from_secs(30);
/// A lock this old is from a command that stopped.
const STALE_LOCK: Duration = Duration::from_secs(60);

impl Lock {
    fn take(root: &Path) -> Result<Lock> {
        let path = root.join(".loopness/state/send.lock");
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)
                .with_context(|| format!("cannot make the folder {}", folder.display()))?;
        }
        let start = Instant::now();
        loop {
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(_) => return Ok(Lock(path)),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                    let age = fs::metadata(&path)
                        .and_then(|meta| meta.modified())
                        .ok()
                        .and_then(|time| time.elapsed().ok());
                    if age.is_some_and(|age| age > STALE_LOCK) {
                        let _ = fs::remove_file(&path);
                        continue;
                    }
                    if start.elapsed() > LOCK_WAIT {
                        bail!(
                            "a different message to the session takes too long: the lock {} stays",
                            path.display()
                        );
                    }
                    sleep(Duration::from_millis(50));
                }
                Err(error) => {
                    return Err(error).with_context(|| format!("cannot make {}", path.display()));
                }
            }
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// The pane of `agent`, with the list of the agents with a pane in the error.
fn pane<'a>(panes: &'a [PaneInfo], agent: &str) -> Result<&'a PaneInfo> {
    match pane_of(panes, agent) {
        Some(pane) => Ok(pane),
        None => {
            let names: Vec<&str> = panes
                .iter()
                .map(|pane| pane.options[AGENT_AT].as_str())
                .collect();
            bail!(
                "`{agent}` has no pane. The agents with a pane: {}",
                names.join(", ")
            )
        }
    }
}

/// The text of the paste for the pane of `agent`.
fn typed(project: &Project, agent: &str, text: &str, cli: &Cli) -> String {
    let translated = match agent_folder(&project.root, &project.config, agent) {
        Some(folder) => translate(text, &folder, cli),
        None => text.to_string(),
    };
    paste_text(&translated)
}

/// `loopness send [--allow-dirty] AGENT TEXT…`. The result is the exit code.
pub fn send(cwd: &Path, agent: &str, words: &[String], allow_dirty: bool) -> Result<u8> {
    let (project, tmux) = session::running(cwd)?;
    let text = words.join(" ");
    let sender = log::sender();
    let clis = catalog::clis()?;
    let (_, panes) = agent_window(&tmux, project.session())?;
    let pane = pane(&panes, agent)?;
    let cli = cli_of(&clis, pane)?;
    let not_sent = |note: &str| log::message(&project.root, &sender, agent, &text, note);

    // A dispatch needs a clean service folder: the earlier work must be committed first, or the
    // next review gets a mixed diff.
    let service = project
        .config
        .services
        .iter()
        .find(|service| service.name == agent);
    if let (false, true, Some(service)) = (allow_dirty, is_dispatch(&text), service) {
        let folder = project.root.join(&service.path);
        if let Some(count) = uncommitted(&project, service).filter(|count| *count > 0) {
            not_sent(&format!("(NOT sent: {count} uncommitted files)"));
            eprintln!(
                "loopness: `{agent}` has {count} uncommitted files. Commit them first, or send again with --allow-dirty.\n  See them with: git -C {} status --short",
                folder.display()
            );
            return Ok(DIRTY);
        }
    }
    let _lock = Lock::take(&project.root)?;
    match precheck(&tmux, pane, cli)? {
        Check::Ready => {}
        Check::Text => {
            not_sent("(NOT sent: the input line has text)");
            eprintln!(
                "loopness: the input line of `{agent}` has text: a draft of a person, or a message that did not submit. Nothing was typed. See it with: loopness capture {agent} 30"
            );
            return Ok(WAITS);
        }
        Check::Ended => {
            not_sent("(NOT sent: the CLI of the pane ended)");
            eprintln!(
                "loopness: the CLI of `{agent}` ended. Nothing was typed. `loopness pane open {agent}` starts it again."
            );
            return Ok(NO_CLI);
        }
        Check::Waits(what) => {
            not_sent("(NOT sent: the pane waits for a person)");
            eprintln!(
                "loopness: `{agent}` waits for a person ({what}). Nothing was typed. See it with: loopness capture {agent} 30"
            );
            return Ok(WAITS);
        }
    }
    let typed = typed(&project, agent, &text, cli);
    tmux.send_text(&pane.id, &format!("{PASTE_START}{typed}{PASTE_END}"))?;
    let (results, rounds) = submit(&tmux, &[(pane.id.clone(), cli)], typed.chars().count())?;
    match results[0] {
        Delivery::Submitted => {
            log::message(&project.root, &sender, agent, &text, "");
            if rounds > 1 {
                eprintln!("loopness: `{agent}` needed {rounds} Enter presses.");
            }
            Ok(0)
        }
        Delivery::Pending => {
            not_sent("(NOT submitted)");
            eprintln!(
                "loopness: `{agent}` did not submit the message: the text is still in its input line after {rounds} Enter presses.\n  See it with: loopness capture {agent} 30"
            );
            Ok(PENDING)
        }
        Delivery::Unknown => {
            log::message(&project.root, &sender, agent, &text, "");
            eprintln!(
                "loopness: sent to `{agent}`, but the screen shows no input line of its CLI to check it. See it with: loopness capture {agent} 30"
            );
            Ok(0)
        }
    }
}

/// `loopness broadcast TEXT…`: the message to each agent pane except the pane of the sender.
pub fn broadcast(cwd: &Path, words: &[String]) -> Result<u8> {
    let (project, tmux) = session::running(cwd)?;
    let text = words.join(" ");
    let sender = log::sender();
    let clis = catalog::clis()?;
    let (_, panes) = agent_window(&tmux, project.session())?;
    let targets: Vec<&PaneInfo> = panes
        .iter()
        .filter(|pane| !pane.options[AGENT_AT].is_empty() && pane.options[AGENT_AT] != sender)
        .collect();
    if targets.is_empty() {
        bail!("no agent pane to send to");
    }
    let _lock = Lock::take(&project.root)?;
    let mut ready = Vec::new();
    let mut skipped = Vec::new();
    for pane in targets {
        let cli = cli_of(&clis, pane)?;
        let agent = pane.options[AGENT_AT].as_str();
        match precheck(&tmux, pane, cli)? {
            Check::Ready => ready.push((pane, cli, typed(&project, agent, &text, cli))),
            Check::Waits(_) | Check::Text | Check::Ended => skipped.push(agent),
        }
    }
    let note = if skipped.is_empty() {
        String::new()
    } else {
        format!("(NOT sent to {})", skipped.join(", "))
    };
    log::message(&project.root, &sender, "all", &text, &note);
    println!("Broadcast to {} panes:", ready.len());
    for (pane, _, typed) in &ready {
        println!("  {} ({})", pane.options[AGENT_AT], pane.id.0);
        tmux.send_text(&pane.id, &format!("{PASTE_START}{typed}{PASTE_END}"))?;
    }
    let mut failed = Vec::new();
    let mut unknown = Vec::new();
    if !ready.is_empty() {
        let length = ready
            .iter()
            .map(|(_, _, typed)| typed.chars().count())
            .max()
            .unwrap_or(0);
        let targets: Vec<(PaneId, &Cli)> = ready
            .iter()
            .map(|(pane, cli, _)| (pane.id.clone(), *cli))
            .collect();
        let (results, _) = submit(&tmux, &targets, length)?;
        for ((pane, _, _), result) in ready.iter().zip(results) {
            match result {
                Delivery::Submitted => {}
                Delivery::Pending => failed.push(pane.options[AGENT_AT].as_str()),
                Delivery::Unknown => unknown.push(pane.options[AGENT_AT].as_str()),
            }
        }
    }
    if !unknown.is_empty() {
        eprintln!(
            "loopness: no input line of the CLI to check it: {}",
            unknown.join(", ")
        );
    }
    if !skipped.is_empty() {
        eprintln!(
            "loopness: nothing typed in {}: the pane waits for a person, its input line has text, or its CLI ended.",
            skipped.join(", ")
        );
    }
    if !failed.is_empty() {
        eprintln!(
            "loopness: did not submit in {}: the text is still in the input line.",
            failed.join(", ")
        );
        return Ok(PENDING);
    }
    Ok(if skipped.is_empty() { 0 } else { WAITS })
}

/// `loopness capture AGENT [LINES]`: the last lines of the pane. It types nothing.
pub fn capture(cwd: &Path, agent: &str, lines: usize) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let (_, panes) = agent_window(&tmux, project.session())?;
    let pane = pane(&panes, agent)?;
    let text = tmux.capture_lines(&pane.id, lines)?;
    let rows: Vec<&str> = text.trim_end_matches(['\n', ' ']).lines().collect();
    for row in &rows[rows.len().saturating_sub(lines)..] {
        println!("{row}");
    }
    Ok(())
}

/// `loopness focus AGENT`: the pane of the agent becomes the active pane.
pub fn focus(cwd: &Path, agent: &str) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let (_, panes) = agent_window(&tmux, project.session())?;
    tmux.focus(&pane(&panes, agent)?.id)
}
