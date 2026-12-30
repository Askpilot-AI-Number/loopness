//! `loopness send`, `broadcast`, `capture` and `focus` (`docs/scenarios/messaging.md`).
//!
//! A message goes into the pane of an agent as a bracketed paste, then Enter. Before the text, and
//! again directly before each Enter, the pane must not wait for a person: in each CLI, a key or a
//! text in a dialog can approve a command. After Enter, the prompt count of the hook (S3) or the
//! screen of the input line tells whether the CLI took the message.

use crate::agentcli::screen::{
    InputState, Typed, holds_typed, holds_whole, input_state_escaped, plain, shows_dialog,
    shows_dialog_beside, shows_input_line,
};
use crate::agentcli::{PROMPTS, WAITING};
use crate::catalog::{self, Cli, Clis};
use crate::messaging::{log, ship};
use crate::mux::{Mux, PaneId, PaneInfo, Tmux};
use crate::output::{error, put};
use crate::say;
use crate::session::{self, Project, named_panes, panes::pane_of, reviewer};
use crate::statefile::LockFile;
use anyhow::{Context, Result, bail};
use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

/// The exit codes of `send` and `broadcast`. An error gives 2.
pub const PENDING: u8 = 3;
pub const WAITS: u8 = 4;
pub const DIRTY: u8 = 5;
pub const NO_CLI: u8 = 6;
pub const REFUSED: u8 = 7;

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

impl Check {
    /// The cause when nothing can be typed, for the loop log and the board. None: the pane is ready.
    fn cause(&self) -> Option<&'static str> {
        match self {
            Check::Ready => None,
            Check::Text => Some(TEXT),
            Check::Ended => Some(ENDED),
            Check::Waits(_) => Some(WAITS_FOR_PERSON),
        }
    }
}

/// The causes of a message that `send` did not type. The board shows them, with the next step.
pub const TEXT: &str = "the input line has text";
pub const ENDED: &str = "the CLI of the pane ended";
pub const WAITS_FOR_PERSON: &str = "the pane waits for a person";
/// The causes that only the board has: `send` gives an error for the first one, and it types with no
/// input line on the screen.
pub const NO_PANE: &str = "no pane";
const NO_INPUT_LINE: &str = "the pane shows no input line";

/// The result of a message after its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Delivery {
    Submitted,
    Pending,
    /// A dialog came after the text: loopness pressed no Enter in it.
    Dialog,
    /// No input line of the CLI on the screen: the result cannot be checked.
    Unknown,
}

impl Delivery {
    /// False when the CLI did not take the message.
    fn arrived(self) -> bool {
        matches!(self, Delivery::Submitted | Delivery::Unknown)
    }
}

/// A pane that got the text of a message: the pane, its CLI, and the text.
type Target<'a> = (&'a PaneInfo, &'a Cli, Typed);

/// The positions of the pane options of `named_panes`.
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

/// The message in the form of the CLI `cli` of the recipient. When its first word calls a skill in
/// the folder of the recipient, in the form of a CLI of the catalog, the word becomes the skill call
/// of `cli` (for example `$teamwork` for Codex). Each other text stays as it is.
fn translate(clis: &Clis, text: &str, folder: &Path, cli: &Cli) -> String {
    let skills = folder.join(&cli.skills_dir);
    let skill = clis
        .skill_calls(text)
        .into_iter()
        .find(|name| skills.join(name).join("SKILL.md").is_file());
    let Some(name) = skill else {
        return text.to_string();
    };
    let text = text.trim_start();
    let end = text.find(char::is_whitespace).unwrap_or(text.len());
    let call = cli.skill_call.replace("<skill>", name);
    format!("{call}{}", &text[end..])
}

/// The check before the text. A waiting mark can be old: a person who answers a dialog with Esc
/// fires no hook. When the screen shows the input line of the CLI and no dialog, the mark is old.
fn precheck(tmux: &Tmux, pane: &PaneInfo, cli: &Cli) -> Result<Check> {
    if pane.dead {
        return Ok(Check::Ended);
    }
    let escaped = tmux.capture_escaped(&pane.id)?;
    if shows_dialog(&cli.screen, &plain(&escaped, false)) {
        return Ok(Check::Waits("a dialog"));
    }
    let input = input_state_escaped(&cli.screen, &escaped);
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

fn delivery(tmux: &Tmux, (pane, cli, typed): &Target, before: Option<u64>) -> Delivery {
    let now = prompts(tmux, &pane.id);
    if now.is_some() && now > before {
        return Delivery::Submitted;
    }
    // A pane that is gone has an empty screen: no input line.
    let escaped = tmux.capture_escaped(&pane.id).unwrap_or_default();
    // The text can have the words of a dialog, so it comes before the state of the input line.
    if holds_typed(&cli.screen, &plain(&escaped, false), typed) {
        return Delivery::Pending;
    }
    match input_state_escaped(&cli.screen, &escaped) {
        InputState::Submitted => Delivery::Submitted,
        InputState::Pending => Delivery::Pending,
        _ => Delivery::Unknown,
    }
}

/// True when the pane has the waiting mark of the hook.
pub(crate) fn waits(tmux: &Tmux, pane: &PaneId) -> Result<bool> {
    Ok(tmux.pane_option(pane, WAITING)?.as_deref() == Some("1"))
}

/// The facts of 1 screen directly before an Enter, after the text.
pub(crate) struct Look {
    /// The pane waits for a person: it must get no Enter.
    pub stops: bool,
    /// The input line has the full text and no other text.
    pub whole: bool,
}

/// The look directly before an Enter, after the text `typed`. The hook can set the waiting mark
/// before the CLI draws its question, so a new mark counts alone. With `old_mark`, the mark was
/// there before the text: it counts only when the screen shows no input line, as in the check
/// before the text.
pub(crate) fn look(
    tmux: &Tmux,
    pane: &PaneId,
    cli: &Cli,
    typed: &Typed,
    old_mark: bool,
) -> Result<Look> {
    let screen = plain(&tmux.capture_escaped(pane)?, false);
    let old_mark = old_mark && shows_input_line(&cli.screen, &screen);
    Ok(Look {
        stops: shows_dialog_beside(&cli.screen, &screen, typed)
            || (waits(tmux, pane)? && !old_mark),
        whole: holds_whole(&cli.screen, &screen, typed),
    })
}

/// Type `text` into the pane as 1 paste. The result keeps the text and the screen before it.
fn paste(tmux: &Tmux, pane: &PaneId, cli: &Cli, text: String) -> Result<Typed> {
    let before = plain(&tmux.capture_escaped(pane)?, false);
    tmux.send_text(pane, &format!("{PASTE_START}{text}{PASTE_END}"))?;
    Ok(Typed::new(&cli.screen, &before, text))
}

/// Press Enter in each pane that does not wait for a person, and check the result. A pane gets 1
/// more Enter only when the text stays in its input line and its CLI has `second_enter`. The
/// result: the delivery of each pane and the number of Enter rounds.
fn submit(tmux: &Tmux, panes: &[Target]) -> Result<(Vec<Delivery>, usize)> {
    let before: Vec<Option<u64>> = panes
        .iter()
        .map(|(pane, ..)| prompts(tmux, &pane.id))
        .collect();
    let wait = panes
        .iter()
        .map(|(_, cli, typed)| paste_wait(cli, typed.text.chars().count()))
        .max()
        .unwrap_or_default();
    sleep(wait);
    let mut results = vec![Delivery::Unknown; panes.len()];
    let mut pending: Vec<usize> = (0..panes.len()).collect();
    let mut rounds = 0;
    let mut settle = FIRST_SETTLE;
    while !pending.is_empty() && rounds < MAX_ENTERS {
        let mut pressed = Vec::new();
        for index in pending {
            let (pane, cli, typed) = &panes[index];
            let old_mark = pane.options[WAITING_AT] == "1";
            if look(tmux, &pane.id, cli, typed, old_mark)?.stops {
                results[index] = Delivery::Dialog;
            } else {
                tmux.send_enter(&pane.id)?;
                pressed.push(index);
            }
        }
        if pressed.is_empty() {
            break;
        }
        rounds += 1;
        sleep(settle);
        let mut still = Vec::new();
        for index in pressed {
            let result = delivery(tmux, &panes[index], before[index]);
            let second_enter = panes[index].1.second_enter;
            if result == Delivery::Pending && second_enter && rounds < MAX_ENTERS {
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
const LOCK_FILE: &str = "send.lock";
/// The longest wait for the lock. A message takes about 8 seconds at most: the paste wait and 3
/// Enter presses.
const LOCK_WAIT: Duration = Duration::from_secs(30);
/// A lock this old is from a command that stopped.
const STALE_LOCK: Duration = Duration::from_secs(60);

pub fn lock(state: &Path) -> Result<LockFile> {
    LockFile::take(
        &state.join(LOCK_FILE),
        LOCK_WAIT,
        STALE_LOCK,
        "a different message to the session",
    )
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

/// The text of the paste for the pane of `agent`. A reviewer has the skills of `codereview`.
fn typed(project: &Project, clis: &Clis, agent: &str, text: &str, cli: &Cli) -> String {
    let owner = if agent.starts_with(reviewer::PREFIX) {
        "codereview"
    } else {
        agent
    };
    let translated = match project.folder(owner) {
        Some(folder) => translate(clis, text, &folder, cli),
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
    let panes = named_panes(&tmux, project.session())?;
    // A service reports FIXED to `codereview`: the message goes to the reviewer of that service.
    let routed = (agent == "codereview")
        .then(|| reviewer::reviewer_for(&tmux, &panes, &sender))
        .flatten();
    let agent = routed.as_deref().unwrap_or(agent);
    if let Some(cause) = ship::refusal(&project, &clis, &sender, agent, &text)? {
        return Ok(refused(&project, &sender, agent, &text, &cause));
    }
    let pane = pane(&panes, agent)?;
    let cli = cli_of(&clis, pane)?;
    let not_sent = |note: &str| log::message(&project.state(), &sender, agent, &text, note);
    // The REVIEW COMPLETE report of a reviewer marks its pane: `reviewer close` reads the mark.
    let report = agent == "architect" && reviewer::is_report(&text);

    // A dispatch needs a clean service folder: the earlier work must be committed first, or the
    // next review gets a mixed diff.
    let service = project
        .config
        .services
        .iter()
        .find(|service| service.name == agent);
    // A fix round of a reviewer goes to the uncommitted work of its review: no check. A message of
    // a reviewer to a service outside its review gets the check.
    let from_review = sender == "codereview" || reviewer::reviews(&tmux, &panes, &sender, agent);
    let dispatch = clis.skill_calls(&text).contains(&DISPATCH);
    if let (false, true, Some(service)) = (allow_dirty || from_review, dispatch, service) {
        let code = project.code_root();
        let folder = project.service_folder(service)?;
        if let Some(count) = crate::vcs::git::uncommitted(&code, &project.config.services, service)
            .filter(|count| *count > 0)
        {
            not_sent(&format!("(NOT sent: {count} uncommitted files)"));
            error(
                "fail",
                &format!(
                    "`{agent}` has {count} uncommitted files. Commit them first, or send again with --allow-dirty.\n  See them with: git -C {} status --short",
                    folder.display()
                ),
            );
            return Ok(DIRTY);
        }
    }
    let _lock = lock(&project.state())?;
    if let Some(code) = not_ready(&project, &sender, agent, &text, precheck(&tmux, pane, cli)?) {
        return Ok(code);
    }
    let typed = typed(&project, &clis, agent, &text, cli);
    let typed = paste(&tmux, &pane.id, cli, typed)?;
    let (results, rounds) = submit(&tmux, &[(pane, cli, typed)])?;
    if results[0].arrived() {
        if report {
            reviewer::mark_report(&project, &tmux, &panes, &sender, &text)?;
        }
        reviewer::record_message(&project, &tmux, &clis, pane, &text);
    }
    let code = delivery_code(&project, &sender, agent, &text, results[0], rounds);
    ship::after(&project, &clis, agent, &text, code)?;
    Ok(code)
}

/// The result of `tell`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// The CLI took the message (the exit code 0 of `send`).
    Got,
    /// The CLI did not take the typed text (the exit code 3): a second message would type it again.
    Stays,
    /// Nothing was typed, with the cause (the exit codes 2, 4 and 6).
    Refused(String),
    /// Nothing was typed: `agent` has no pane. `alone`: no other agent has a pane too, and then
    /// `loopness pane open` gives an error.
    NoPane { alone: bool },
}

/// Send the text of the board to `agent`. The caller has the lock of the messages (`lock`), and it
/// writes the loop log. `again`: a try before this one was refused.
pub fn tell(project: &Project, agent: &str, text: &str, again: bool) -> Told {
    try_tell(project, agent, text, again)
        .unwrap_or_else(|error| Told::Refused(format!("{error:#}")))
}

fn try_tell(project: &Project, agent: &str, text: &str, again: bool) -> Result<Told> {
    let tmux = session::server_of(project)?;
    let panes = named_panes(&tmux, project.session())?;
    let Some(pane) = pane_of(&panes, agent) else {
        let alone = panes.is_empty();
        return Ok(Told::NoPane { alone });
    };
    let clis = catalog::clis()?;
    let cli = cli_of(&clis, pane)?;
    let mut cause = no_text(&tmux, pane, cli)?;
    // After a refusal, the CLI can start now: it can still ask a question for `settle_ms`.
    if again && cause.is_none() {
        sleep(Duration::from_millis(cli.screen.settle_ms));
        cause = no_text(&tmux, pane, cli)?;
    }
    if let Some(cause) = cause {
        return Ok(Told::Refused(cause.to_string()));
    }
    let typed = typed(project, &clis, agent, text, cli);
    let typed = paste(&tmux, &pane.id, cli, typed)?;
    let (results, _) = submit(&tmux, &[(pane, cli, typed)])?;
    Ok(if results[0].arrived() {
        Told::Got
    } else {
        Told::Stays
    })
}

/// The cause when the board cannot type into `pane` now. The board tries again with no person, also
/// while a CLI starts, for example after a restore. So it types only into an empty input line that it
/// sees.
fn no_text(tmux: &Tmux, pane: &PaneInfo, cli: &Cli) -> Result<Option<&'static str>> {
    let cause = precheck(tmux, pane, cli)?.cause();
    if cause.is_some() || session::takes_text(cli, &tmux.capture_escaped(&pane.id)?) {
        return Ok(cause);
    }
    Ok(Some(NO_INPUT_LINE))
}

/// The exit code when the ship rules refuse the message, after its error and its line in the loop log.
fn refused(project: &Project, sender: &str, recipient: &str, text: &str, cause: &str) -> u8 {
    let note = format!("(NOT sent: {cause})");
    log::message(&project.state(), sender, recipient, text, &note);
    error("fail", &format!("nothing was typed: {cause}."));
    REFUSED
}

/// The exit code when the pane of `agent` cannot get the text, after its error and its line in
/// the loop log. The result is None when the pane is ready.
fn not_ready(project: &Project, sender: &str, agent: &str, text: &str, check: Check) -> Option<u8> {
    let note = format!("(NOT sent: {})", check.cause().unwrap_or_default());
    let not_sent = || log::message(&project.state(), sender, agent, text, &note);
    match check {
        Check::Ready => None,
        Check::Text => {
            not_sent();
            error(
                "fail",
                &format!(
                    "the input line of `{agent}` has text: a draft of a person, or a message that did not submit. Nothing was typed. See it with: loopness capture {agent} 30"
                ),
            );
            Some(WAITS)
        }
        Check::Ended => {
            not_sent();
            let again = if agent.starts_with(reviewer::PREFIX) {
                format!(
                    "Close it with `loopness reviewer close {agent} --force`, and open a new reviewer."
                )
            } else {
                format!("`loopness pane open {agent}` starts it again.")
            };
            error(
                "fail",
                &format!("the CLI of `{agent}` ended. Nothing was typed. {again}"),
            );
            Some(NO_CLI)
        }
        Check::Waits(what) => {
            not_sent();
            error(
                "fail",
                &format!(
                    "`{agent}` waits for a person ({what}). Nothing was typed. See it with: loopness capture {agent} 30"
                ),
            );
            Some(WAITS)
        }
    }
}

/// The exit code of a message after its Enter presses (`rounds`), with its line in the loop log.
fn delivery_code(
    project: &Project,
    sender: &str,
    agent: &str,
    text: &str,
    result: Delivery,
    rounds: usize,
) -> u8 {
    match result {
        Delivery::Submitted => {
            log::message(&project.state(), sender, agent, text, "");
            if rounds > 1 {
                error("note", &format!("`{agent}` needed {rounds} Enter presses."));
            }
            0
        }
        Delivery::Pending => {
            log::message(&project.state(), sender, agent, text, "(NOT submitted)");
            error(
                "fail",
                &format!(
                    "`{agent}` did not submit the message: the text is still in its input line after {rounds} Enter presses.\n  See it with: loopness capture {agent} 30"
                ),
            );
            PENDING
        }
        Delivery::Dialog => {
            log::message(&project.state(), sender, agent, text, "(NOT submitted)");
            error(
                "fail",
                &format!(
                    "`{agent}` did not get the message: a dialog came after the text, and loopness pressed no Enter in it. A person must answer the dialog.\n  See it with: loopness capture {agent} 30"
                ),
            );
            PENDING
        }
        Delivery::Unknown => {
            log::message(&project.state(), sender, agent, text, "");
            error(
                "note",
                &format!(
                    "sent to `{agent}`, but the screen shows no input line of its CLI to check it. See it with: loopness capture {agent} 30"
                ),
            );
            0
        }
    }
}

/// `loopness broadcast TEXT…`: the message to each agent pane except the pane of the sender.
pub fn broadcast(cwd: &Path, words: &[String]) -> Result<u8> {
    let (project, tmux) = session::running(cwd)?;
    let text = words.join(" ");
    let sender = log::sender();
    let clis = catalog::clis()?;
    if let Some(cause) = ship::broadcast_refusal(&clis, &text) {
        return Ok(refused(&project, &sender, "all", &text, &cause));
    }
    let panes = named_panes(&tmux, project.session())?;
    let targets: Vec<&PaneInfo> = panes
        .iter()
        .filter(|pane| !pane.options[AGENT_AT].is_empty() && pane.options[AGENT_AT] != sender)
        .collect();
    if targets.is_empty() {
        bail!("no agent pane to send to");
    }
    let _lock = lock(&project.state())?;
    let mut ready = Vec::new();
    let mut skipped = Vec::new();
    for pane in targets {
        let cli = cli_of(&clis, pane)?;
        let agent = pane.options[AGENT_AT].as_str();
        match precheck(&tmux, pane, cli)? {
            Check::Ready => ready.push((pane, cli, typed(&project, &clis, agent, &text, cli))),
            Check::Waits(_) | Check::Text | Check::Ended => skipped.push(agent),
        }
    }
    let note = if skipped.is_empty() {
        String::new()
    } else {
        format!("(NOT sent to {})", skipped.join(", "))
    };
    log::message(&project.state(), &sender, "all", &text, &note);
    say!("Broadcast to {} panes:", ready.len());
    let mut targets = Vec::new();
    for (pane, cli, typed) in ready {
        say!("  {} ({})", pane.options[AGENT_AT], pane.id.0);
        targets.push((pane, cli, paste(&tmux, &pane.id, cli, typed)?));
    }
    let results = submit_ready(&tmux, &targets)?;
    Ok(broadcast_code(&results, &skipped))
}

/// The exit code of a broadcast, after its errors: `results` has the agents that got the text, and
/// `skipped` the agents that got no text.
fn broadcast_code(results: &[(&str, Delivery)], skipped: &[&str]) -> u8 {
    let with = |wanted: Delivery| -> Vec<&str> {
        let found = results.iter().filter(|(_, result)| *result == wanted);
        found.map(|(agent, _)| *agent).collect()
    };
    let (failed, asked) = (with(Delivery::Pending), with(Delivery::Dialog));
    let unknown = with(Delivery::Unknown);
    if !unknown.is_empty() {
        error(
            "note",
            &format!(
                "no input line of the CLI to check it: {}",
                unknown.join(", ")
            ),
        );
    }
    if !skipped.is_empty() {
        error(
            "fail",
            &format!(
                "nothing typed in {}: the pane waits for a person, its input line has text, or its CLI ended.",
                skipped.join(", ")
            ),
        );
    }
    if !failed.is_empty() {
        error(
            "fail",
            &format!(
                "did not submit in {}: the text is still in the input line.",
                failed.join(", ")
            ),
        );
    }
    if !asked.is_empty() {
        error(
            "fail",
            &format!(
                "a dialog came after the text in {}: loopness pressed no Enter in it. A person must answer the dialog.",
                asked.join(", ")
            ),
        );
    }
    if !failed.is_empty() || !asked.is_empty() {
        return PENDING;
    }
    if skipped.is_empty() { 0 } else { WAITS }
}

/// Push Enter in each pane of `targets`. The result is the delivery of each agent.
fn submit_ready<'a>(tmux: &Tmux, targets: &[Target<'a>]) -> Result<Vec<(&'a str, Delivery)>> {
    let (results, _) = submit(tmux, targets)?;
    let agents = targets
        .iter()
        .map(|(pane, ..)| pane.options[AGENT_AT].as_str());
    Ok(agents.zip(results).collect())
}

/// `loopness capture AGENT [LINES]`: the last lines of the pane. It types nothing.
pub fn capture(cwd: &Path, agent: &str, lines: usize) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let panes = named_panes(&tmux, project.session())?;
    let pane = pane(&panes, agent)?;
    let text = tmux.capture_lines(&pane.id, lines)?;
    let rows: Vec<&str> = text.trim_end_matches(['\n', ' ']).lines().collect();
    for row in &rows[rows.len().saturating_sub(lines)..] {
        put(row);
    }
    Ok(())
}

/// `loopness focus AGENT`: the pane of the agent becomes the active pane.
pub fn focus(cwd: &Path, agent: &str) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let panes = named_panes(&tmux, project.session())?;
    tmux.focus(&pane(&panes, agent)?.id)
}
