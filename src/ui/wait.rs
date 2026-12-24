//! The popup of a row of `WAITS` of the board (`docs/scenarios/board.md`): what the board waits for,
//! its state now, and what comes next.
//!
//! The popup reads `waits.json` and `board.json` each second. It never asks GitHub for the checks:
//! the board does that. A repository can change the 2 files, so the popup shows no control character
//! of their texts, and `gh` gets the URL only when it is the URL of a pull request.
//!
//! The popup of a stuck reviewer has the button `Go to the pane`: the popup ends with the exit code
//! `GO`, and then the board pane gives the pane of the reviewer the focus.

use crate::board::pull::Event;
use crate::board::waits::{self, CommitWait, Kind, PullWait, ReviewerWait};
use crate::board::{self, Item};
use crate::messaging::log;
use crate::review::boxes::{FRAME, LOADER};
use crate::ui::dialog::{self, Area, BASE, Frame, TEXT, TITLE, fit, heading, row, wrap};
use crate::ui::sync::count;
use crate::vcs::github::{GitHub, is_pull_url};
use crate::vcs::{Check, Checks, Outcome, PullRequest, PullState};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

/// The data of the popup: the wait at the click.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaitChoice {
    pub kind: Kind,
    /// The service, or the stuck reviewer.
    pub service: String,
    /// The folder of the service for a person.
    pub folder: String,
    /// The IDs of the tasks that wait.
    pub tasks: Vec<String>,
    /// The ship way is `ask` or `auto`: the Architect can send a ship dispatch.
    pub dispatch: bool,
    /// The state folder of the session.
    pub state: PathBuf,
    /// The project root: the folder of the `gh` command.
    pub root: PathBuf,
}

/// The exit code of the popup after `Go to the pane`. `dialog::CLOSE` is the other one.
pub const GO: i32 = 101;

/// The answer areas of the buttons.
const OPEN_AREA: i32 = 1;
const CLOSE_AREA: i32 = 3;
/// The cells of the longest time of a check at the right end of its row: `59 min`.
const TIME_WIDTH: usize = 6;

const GREEN: &str = "38;2;0;200;83;48;2;0;0;0";
const RED: &str = "38;2;255;95;87;48;2;0;0;0";
const ORANGE: &str = "38;5;214;48;2;0;0;0";
const GREY: &str = "38;5;245;48;2;0;0;0";

/// What a press or a key of the popup does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitAnswer {
    /// Open on GitHub.
    Open,
    /// Go to the pane of the reviewer.
    Go,
    Close,
}

/// A line of the popup: a text and its color. The popup wraps a long text.
type Line = (String, &'static str);
/// The labels at the start of a line. `room` is always larger than a label.
const LABELS: [&str; 4] = ["Task:    ", "Branch:  ", "Folder:  ", "Services: "];

/// The popup and the last values that it read.
pub struct WaitPopup {
    data: WaitChoice,
    /// The tasks of the wait at the last read that found them.
    items: Vec<Item>,
    /// The board has no task of the wait now.
    removed: bool,
    pull: Option<PullWait>,
    commit: Option<CommitWait>,
    reviewer: Option<ReviewerWait>,
    /// No task of the wait has its status now, or the reviewer is not stuck now.
    ended: bool,
    /// The seconds east of UTC of the local time zone.
    offset: i64,
    /// The `gh` that opens the browser now.
    opening: Option<Receiver<Result<(), String>>>,
    /// The error of the last `gh`.
    error: Option<String>,
}

impl WaitPopup {
    pub fn new(data: WaitChoice, offset: i64) -> WaitPopup {
        WaitPopup {
            data,
            items: Vec::new(),
            removed: false,
            pull: None,
            commit: None,
            reviewer: None,
            ended: false,
            offset,
            opening: None,
            error: None,
        }
    }

    /// The width and the height of the popup: the screen gives less, and the popup then scrolls.
    pub fn size(data: &WaitChoice) -> (usize, usize) {
        match data.kind {
            Kind::Pull => (90, 34),
            Kind::Commit => (90, 20),
            Kind::Reviewer => (90, 16),
        }
    }

    /// Read the 2 files. When the wait ended, the popup keeps the last read of the wait: a later
    /// read can be of a different task. A board file that is not valid changes nothing.
    pub fn read(&mut self) {
        let Some(status) = self.data.kind.status() else {
            self.read_reviewer();
            return;
        };
        let Ok(board) = board::load(&self.data.state) else {
            return;
        };
        let own = |item: &Item| self.data.tasks.contains(&item.id);
        let found: Vec<Item> = board.items.into_iter().filter(own).collect();
        self.ended = !found.iter().any(|item| item.status == status);
        self.removed = found.is_empty();
        if !self.removed {
            self.items = found;
        }
        if self.ended {
            return;
        }
        let waits = waits::load(&self.data.state);
        self.pull = waits.pull(&self.data.service).cloned();
        self.commit = waits.commit(&self.data.service).cloned();
    }

    /// Read the wait of the reviewer. When the wait ended, the popup keeps its last values.
    fn read_reviewer(&mut self) {
        let waits = waits::load(&self.data.state);
        let found = waits.reviewer(&self.data.service).cloned();
        self.ended = found.is_none();
        self.reviewer = found.or(self.reviewer.take());
    }

    /// Open the pull request in the browser, in a thread: `gh` asks GitHub first. 1 `gh` runs at a
    /// time.
    pub fn open(&mut self) {
        let Some(url) = self.url().filter(|_| self.opening.is_none()) else {
            return;
        };
        self.error = None;
        let root = self.data.root.clone();
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let result = GitHub::on_path().and_then(|github| github.open(&root, &url));
            let _ = sender.send(result.map_err(|error| format!("{error:#}")));
        });
        self.opening = Some(receiver);
    }

    /// Take the result of the `gh` that opens the browser, when it came.
    pub fn collect(&mut self) {
        let result = self
            .opening
            .as_ref()
            .and_then(|opening| opening.try_recv().ok());
        if let Some(result) = result {
            self.opening = None;
            self.error = result.err();
        }
    }

    /// The pull request with the work of the tasks.
    fn pull(&self) -> Option<&PullRequest> {
        let items: Vec<&Item> = self.items.iter().collect();
        self.pull.as_ref()?.of(&items)
    }

    /// True when the Architect got `CHECKS NONE` for the head commit of `pull`.
    fn told_no_check(&self, pull: &PullRequest) -> bool {
        let seen = self.items.iter().filter_map(|item| item.pull.as_ref());
        seen.filter(|seen| seen.head == pull.head)
            .any(|seen| seen.told.contains(&Event::NoCheck))
    }

    /// The URL of the pull request, when `gh` can get it.
    fn url(&self) -> Option<String> {
        let url = &self.pull()?.url;
        is_pull_url(url).then(|| url.clone())
    }

    /// The rows of the popup at the time `now` (seconds since 1970). `elapsed` is the time since its
    /// start: it gives the frame of the loaders.
    pub fn frame(&self, width: usize, height: usize, now: i64, elapsed: Duration) -> Frame {
        let mut body = heading(
            &[clean(&format!("WAITS FOR  {}", self.data.service))],
            width,
        );
        let room = width.saturating_sub(4).max(10);
        let (lines, next) = match self.data.kind {
            Kind::Pull => self.pull_lines(now),
            Kind::Commit => self.commit_lines(now),
            Kind::Reviewer => self.reviewer_lines(now),
        };
        add(&mut body, &lines, room);
        if let Some(pull) = self.pull() {
            for part in check_rows(&pull.checks, room, now, elapsed) {
                body.push(row(&part));
            }
        }
        body.push(row(&[]));
        if !self.ended {
            add(&mut body, &[(format!("Next: {next}"), TEXT)], room);
        }
        if let Some(error) = &self.error {
            let text = format!("The browser did not open: {error}");
            add(&mut body, &[(text, RED)], room);
        }
        body.push(row(&[]));
        let open: &[(i32, &str)] = match (self.data.kind, self.url()) {
            (Kind::Reviewer, _) => &[(OPEN_AREA, "Go to the pane")],
            (_, Some(_)) => &[(OPEN_AREA, "Open on GitHub")],
            (_, None) => &[],
        };
        let close = [(CLOSE_AREA, "Close")];
        fit(body, Vec::new(), open, &close, width, height)
    }

    /// The first line: `text`, or the end of the wait. Then 1 line for each task. After the end of the
    /// wait, a task has its new status and its note. A task that the board does not have now has no
    /// status: its last status is not the result.
    fn head(&self, text: String) -> Vec<Line> {
        let first = if self.ended {
            "The wait ended.".to_string()
        } else {
            text
        };
        let mut lines = vec![(first, TITLE)];
        for item in &self.items {
            lines.push((format!("Task:    {} {}", item.id, item.title), TEXT));
        }
        if self.ended {
            for id in &self.data.tasks {
                let found = self.items.iter().find(|item| item.id == *id);
                let Some(item) = found.filter(|_| !self.removed) else {
                    lines.push((format!("{id} is not on the board now."), TEXT));
                    continue;
                };
                let text = format!("{} is {}: {}", item.id, item.status.label(), item.note);
                let text = text.trim_end_matches(": ").to_string();
                lines.push((text, GREEN));
            }
        }
        lines
    }

    /// The lines of a pull request above its checks, and the next step.
    fn pull_lines(&self, now: i64) -> (Vec<Line>, &'static str) {
        let wait = self.pull.clone().unwrap_or_default();
        let items: Vec<&Item> = self.items.iter().collect();
        let pull = self.pull();
        let (text, next) = match pull {
            Some(pull) => pull_text(pull, self.told_no_check(pull)),
            None => (
                format!(
                    "The board waits for the pull request of {}.",
                    self.data.service
                ),
                "the service opens the pull request. Then the board waits for its checks.",
            ),
        };
        let mut lines = self.head(text);
        if !wait.branch.is_empty() {
            lines.push((format!("Branch:  {}", wait.branch), TEXT));
        }
        if let Some(pull) = pull {
            lines.push((pull.url.clone(), TEXT));
        }
        lines.push((String::new(), TEXT));
        let ended = match pull {
            Some(pull) if !pull.checks.is_empty() => {
                let all = waits::checks(pull.checks.len());
                format!("{} of {all} ended.  ", pull.ended())
            }
            _ => String::new(),
        };
        let since = self.since(&waits::pull_since(Some(&wait), &items), now);
        let read = self.clock(&wait.read, "Last read: ", "The board did not read it yet.");
        lines.push((format!("{ended}{since}{read}"), TEXT));
        if let Some(problem) = &wait.problem {
            lines.push((format!("The board cannot read GitHub: {problem}"), RED));
        }
        (lines, next)
    }

    /// The lines of a commit, and the next step.
    fn commit_lines(&self, now: i64) -> (Vec<Line>, &'static str) {
        let service = &self.data.service;
        let text = if self.data.dispatch {
            format!(
                "The board waits for the ship dispatch of the Architect, or for your commit in {service}."
            )
        } else {
            format!("The board waits for your commit in {service}.")
        };
        let mut lines = self.head(text);
        lines.push((format!("Folder:  {}", self.data.folder), TEXT));
        lines.push((String::new(), TEXT));
        let wait = self.commit.clone().unwrap_or_default();
        let files = match (&self.commit, &wait.problem) {
            (Some(_), None) => format!("{}.  ", count(wait.files, "uncommitted file")),
            _ => String::new(),
        };
        let items: Vec<&Item> = self.items.iter().collect();
        let since = self.since(&waits::commit_since(&items), now);
        let read = self.clock(&wait.read, "Last look: ", "The board did not look yet.");
        lines.push((format!("{files}{since}{read}"), TEXT));
        if let Some(problem) = &wait.problem {
            lines.push((format!("The board cannot read the folder: {problem}"), RED));
        }
        let next = "The board looks each 30 seconds. After your commit, the task is done, and the Architect gets COMMITTED.";
        (lines, next)
    }

    /// The lines of a stuck reviewer, and the next step.
    fn reviewer_lines(&self, now: i64) -> (Vec<Line>, &'static str) {
        let name = &self.data.service;
        let mut lines = self.head(format!(
            "The reviewer {name} is idle, and its review is not complete."
        ));
        let wait = self.reviewer.clone().unwrap_or_default();
        lines.push((format!("Services: {}", wait.services.join(", ")), TEXT));
        lines.push((String::new(), TEXT));
        // After the end of the wait, the reviewer works: its idle time does not go on.
        let since = match self.ended {
            true => String::new(),
            false => self.since(&wait.since, now),
        };
        let told = self.clock(&wait.told, "Message to the Architect: ", "");
        lines.push((format!("{since}{told}"), TEXT));
        let next = "the Architect reads the pane, finds the run that hangs, and tells the reviewer to stop it and continue. Loopness never closes the reviewer.";
        (lines, next)
    }

    /// `Since 11:39 (22 min).  ` in the local time, or an empty text for a text that is not a time.
    fn since(&self, since: &str, now: i64) -> String {
        log::parse_stamp(since).map_or(String::new(), |time| {
            let clock = log::local_time(time, self.offset);
            format!("Since {} ({}).  ", &clock[11..16], waits::span(now - time))
        })
    }

    /// `label` and the local time of `stamp`, or `none` for a text that is not a time.
    fn clock(&self, stamp: &str, label: &str, none: &str) -> String {
        log::parse_stamp(stamp).map_or(none.to_string(), |time| {
            format!("{label}{}.", &log::local_time(time, self.offset)[11..])
        })
    }

    /// The answer of the input: `Open on GitHub` or `o`, `Go to the pane` or `g`, and Close, `c` or
    /// Enter.
    pub fn answer(&self, input: &[u8], areas: &[(i32, Area)]) -> (Option<WaitAnswer>, Vec<u8>) {
        let (events, rest) = dialog::events(input);
        let (open, keys) = match self.data.kind {
            Kind::Reviewer => (WaitAnswer::Go, *b"gG"),
            _ => (WaitAnswer::Open, *b"oO"),
        };
        for event in events {
            let answer = match dialog::area_and_key(event, areas) {
                (Some(OPEN_AREA), _) => open,
                (_, Some(key)) if keys.contains(&key) => open,
                (Some(CLOSE_AREA), _) | (_, Some(b'c' | b'C' | b'\r' | b'\n')) => WaitAnswer::Close,
                _ => continue,
            };
            return (Some(answer), Vec::new());
        }
        (None, rest)
    }
}

/// The text with no control character: a text of a file can have an escape sequence.
fn clean(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}

/// Add each line to `body`, wrapped to `room` cells. An empty text is an empty row. The rest of a
/// text after a label continues below its start.
fn add(body: &mut Vec<String>, lines: &[Line], room: usize) {
    for (text, color) in lines {
        let text = clean(text);
        if text.chars().count() <= room {
            body.push(row(&[("  ".to_string(), BASE), (text, color)]));
            continue;
        }
        let label = LABELS
            .into_iter()
            .find(|label| text.starts_with(label))
            .unwrap_or_default();
        for (index, piece) in wrap(&text[label.len()..], room - label.len())
            .into_iter()
            .enumerate()
        {
            let start = if index == 0 { label } else { "" };
            let piece = format!("{start:<size$}{piece}", size = label.len());
            body.push(row(&[("  ".to_string(), BASE), (piece, color)]));
        }
    }
}

/// What the board waits for in the state of `pull`, and the next step. `no_check`: the Architect got
/// `CHECKS NONE`.
fn pull_text(pull: &PullRequest, no_check: bool) -> (String, &'static str) {
    let number = pull.number;
    match (pull.state, pull.result()) {
        (PullState::Merged, _) => (
            format!("Pull request {number} is merged."),
            "the Architect ends the task.",
        ),
        (PullState::Closed, _) => (
            format!("Pull request {number} is closed with no merge."),
            "a person or the Architect decides. The Architect gets no message for this state.",
        ),
        (PullState::Open, Checks::None) if no_check => (
            format!("Pull request {number} has no check. The Architect got CHECKS NONE."),
            "the Architect merges the pull request, and the task ends.",
        ),
        (PullState::Open, Checks::None) => (
            format!("The board waits for the checks of pull request {number}."),
            "when no check comes in the 120 seconds after the first read, the Architect gets CHECKS NONE.",
        ),
        (PullState::Open, Checks::Running) => (
            format!("The board waits for the checks of pull request {number}."),
            "the Architect gets CHECKS PASSED or CHECKS FAILED, and continues the loop.",
        ),
        (PullState::Open, Checks::Passed) => (
            format!("The checks of pull request {number} passed. The Architect got CHECKS PASSED."),
            "the Architect merges the pull request, and the task ends.",
        ),
        (PullState::Open, Checks::Failed(names)) => (
            format!(
                "{} of pull request {number} failed. The Architect got CHECKS FAILED.",
                waits::checks(names.len())
            ),
            "the Architect sends the cause to the service. After a push, the checks run again.",
        ),
    }
}

/// The place of a check in the list: failed, running, passed. A skipped check has no row.
fn place(outcome: Outcome) -> Option<usize> {
    match outcome {
        Outcome::Failure | Outcome::Cancelled => Some(0),
        Outcome::Running => Some(1),
        Outcome::Success => Some(2),
        Outcome::Skipped => None,
    }
}

/// The rows of the checks in `room` cells: the mark, the name and the time of each check, then the
/// number of the skipped ones.
fn check_rows(checks: &[Check], room: usize, now: i64, elapsed: Duration) -> Vec<Vec<Line>> {
    let loader = LOADER[(elapsed.as_millis() / FRAME.as_millis()) as usize % LOADER.len()];
    let mut shown: Vec<(usize, &Check)> = checks
        .iter()
        .filter_map(|check| Some((place(check.outcome)?, check)))
        .collect();
    // The sort keeps the order of GitHub in each group.
    shown.sort_by_key(|(place, _)| *place);
    let skipped = checks.len() - shown.len();
    let names = shown
        .iter()
        .map(|(_, check)| clean(&check.name).chars().count());
    let most = room.saturating_sub(TIME_WIDTH + 6).max(1);
    let size = names.max().unwrap_or(0).min(most);
    let mut rows: Vec<Vec<Line>> = shown
        .into_iter()
        .map(|(place, check)| {
            let (mark, color) = [('✗', RED), (loader, ORANGE), ('✓', GREEN)][place];
            let name = clean(&check.name);
            let time = check_time(check, now);
            vec![
                (format!("   {mark} "), color),
                (format!("{name:<size$.size$}  {time:>TIME_WIDTH$}"), TEXT),
            ]
        })
        .collect();
    if skipped > 0 {
        rows.push(vec![(format!("   – {skipped} skipped"), GREY)]);
    }
    rows
}

/// The time of a check: from its start to its end, or to `now` while it runs. A check with no start
/// has the year 1 or no time.
fn check_time(check: &Check, now: i64) -> String {
    let time = |stamp: &str| log::parse_stamp(stamp).filter(|time| *time > 0);
    let end = match check.outcome {
        Outcome::Running => Some(now),
        _ => time(&check.ended),
    };
    match (time(&check.started), end) {
        (Some(start), Some(end)) => waits::span(end - start),
        _ => String::new(),
    }
}
