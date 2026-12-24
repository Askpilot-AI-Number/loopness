//! The popup of a row of `WAITS` of the board (`docs/scenarios/board.md`): what the board waits for,
//! its state now, and what comes next.
//!
//! The popup reads `waits.json` and `board.json` each second. It never asks GitHub for the checks:
//! the board does that. A repository can change the 2 files, so the popup shows no control character
//! of their texts, and `gh` gets the URL only when it is the URL of a pull request.
//!
//! The popup of a stuck reviewer has the button `Go to the pane`: the popup ends with the exit code
//! `GO`, and then the board pane gives the pane of the reviewer the focus. The popup of the messages that
//! wait for the Architect has the same button.

use crate::board::messages::{self, End, Fact, Message};
use crate::board::pull::{Event, Seen};
use crate::board::waits::{self, CommitWait, Kind, PullWait, ReviewerWait, Waits};
use crate::board::{self, Board, Item};
use crate::messaging::{log, send};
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
    /// The service, the stuck reviewer, or `architect` for the messages that wait.
    pub service: String,
    /// The folder of the service for a person.
    pub folder: String,
    /// The IDs of the tasks that wait.
    pub tasks: Vec<String>,
    /// The IDs of the messages that wait.
    #[serde(default)]
    pub messages: Vec<u32>,
    /// The ship way is `ask` or `auto`: the Architect can send a ship dispatch.
    pub dispatch: bool,
    /// The state folder of the session.
    pub state: PathBuf,
    /// The project root: the folder of the `gh` command.
    pub root: PathBuf,
    /// The work of the session, or None for the main session.
    #[serde(default)]
    pub work: Option<String>,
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
    /// Go to the pane of the reviewer, or of the Architect.
    Go,
    Close,
}

/// A line of the popup: a text and its color. The popup wraps a long text.
type Line = (String, &'static str);
/// The labels at the start of a line. `room` is always larger than a label.
const LABELS: [&str; 5] = [
    "Task:    ",
    "Branch:  ",
    "Folder:  ",
    "Services: ",
    "Cause:   ",
];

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
    /// The messages that waited while the popup was open, each with its end. For a pull request and a
    /// reviewer, each message of the board that the popup read.
    messages: Vec<Message>,
    /// No task of the wait has its status now, the reviewer is not stuck now, or no message waits now.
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
            messages: Vec::new(),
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
            Kind::Commit | Kind::Message => (90, 20),
            Kind::Reviewer => (90, 16),
        }
    }

    /// Read the 2 files. When the wait ended, the popup keeps the last read of the wait: a later
    /// read can be of a different task. A board file that is not valid changes nothing. The board
    /// writes a message into `board.json`, and then its event into `waits.json`. So the popup reads them
    /// in the other order: with a new event, it always has the message.
    pub fn read(&mut self) {
        let waits = waits::load(&self.data.state);
        let board = board::load(&self.data.state);
        if self.data.kind == Kind::Reviewer {
            self.read_reviewer(&waits);
        }
        let Ok(board) = board else {
            return;
        };
        if self.data.kind == Kind::Message {
            return self.read_messages(&board);
        }
        self.track(&board);
        let Some(status) = self.data.kind.status() else {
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
        self.pull = waits.pull(&self.data.service).cloned();
        self.commit = waits.commit(&self.data.service).cloned();
    }

    /// Read the wait of the reviewer. When the wait ended, the popup keeps its last values.
    fn read_reviewer(&mut self, waits: &Waits) {
        let found = waits.reviewer(&self.data.service).cloned();
        self.ended = found.is_none();
        self.reviewer = found.or(self.reviewer.take());
    }

    /// Read each message of the board. A message that waited and that the file does not have now is
    /// delivered: each other end stays in the file for a time (`messages.rs`).
    fn track(&mut self, board: &Board) {
        let same = |a: &Message, b: &Message| a.id == b.id && a.fact == b.fact;
        for old in &mut self.messages {
            if old.end.is_none() && !board.messages.iter().any(|new| same(old, new)) {
                old.end = Some(End::Got);
            }
        }
        self.messages
            .retain(|old| !board.messages.iter().any(|new| same(old, new)));
        self.messages.extend(board.messages.iter().cloned());
    }

    /// The text `text` about the message with the word `word` when the Architect did not get it. None:
    /// the Architect got it. `own` finds the message.
    fn not_got(&self, word: &str, own: impl Fn(&Message) -> bool) -> Option<String> {
        let found = self.messages.iter().rev().find(|message| own(message))?;
        match found.end {
            None => Some(waits_text(word)),
            Some(End::Got) => None,
            Some(End::Stays) => Some(format!(
                "The board typed {word} into the input line of the Architect, and its CLI did not take it."
            )),
            Some(End::Dropped) => Some(format!(
                "The message {word} is not true any more: loopness does not send it."
            )),
        }
    }

    /// `The Architect got CHECKS PASSED.` for the event `event` of `pull` with the name `word`, after the
    /// delivery only.
    fn told(&self, pull: &PullRequest, event: Event, word: &str) -> String {
        // After a drop, the event has no message. Then the next read of the pull request makes a new one,
        // and the drop does not count any more.
        let has_message = |seen: &Seen| seen.told.contains(&event);
        let open = self.seen(pull).any(|seen| !has_message(seen));
        let own = |message: &Message| {
            matches!(&message.fact, Fact::Pull { service, head, event: own, .. }
                if *service == self.data.service && *head == pull.head && *own == event)
                && (open || message.end != Some(End::Dropped))
        };
        self.not_got(word, own).unwrap_or_else(|| match open {
            true => waits_text(word),
            false => format!("The Architect got {word}."),
        })
    }

    /// What the board keeps about the head commit of `pull`, for each task.
    fn seen(&self, pull: &PullRequest) -> impl Iterator<Item = &Seen> {
        let seen = self.items.iter().filter_map(|item| item.pull.as_ref());
        seen.filter(|seen| seen.head == pull.head)
    }

    /// Read the messages that waited at the click, and each one that waits now. After the end of the
    /// wait, the popup keeps them.
    fn read_messages(&mut self, board: &Board) {
        if self.ended {
            return;
        }
        let waiting: Vec<u32> = messages::refused(board).map(|message| message.id).collect();
        self.ended = waiting.is_empty();
        for new in &board.messages {
            let old = self.messages.iter_mut().find(|old| old.id == new.id);
            match old {
                Some(old) => old.clone_from(new),
                None if waiting.contains(&new.id) || self.data.messages.contains(&new.id) => {
                    self.messages.push(new.clone());
                }
                None => {}
            }
        }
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

    /// True when the board has the event `CHECKS NONE` for the head commit of `pull`.
    fn told_no_check(&self, pull: &PullRequest) -> bool {
        self.seen(pull)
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
            Kind::Message => self.message_lines(now),
        };
        let next = self.restart().unwrap_or_else(|| next.to_string());
        add(&mut body, &lines, room);
        if let Some(pull) = self.pull() {
            for part in check_rows(&pull.checks, room, now, elapsed) {
                body.push(row(&part));
            }
        }
        body.push(row(&[]));
        add(&mut body, &self.next_lines(&next), room);
        if let Some(error) = &self.error {
            let text = format!("The browser did not open: {error}");
            add(&mut body, &[(text, RED)], room);
        }
        body.push(row(&[]));
        let open: &[(i32, &str)] = match (self.data.kind, self.url()) {
            (Kind::Reviewer | Kind::Message, _) => &[(OPEN_AREA, "Go to the pane")],
            (_, Some(_)) => &[(OPEN_AREA, "Open on GitHub")],
            (_, None) => &[],
        };
        let close = [(CLOSE_AREA, "Close")];
        fit(body, Vec::new(), open, &close, width, height)
    }

    /// The next step `next`. A message that waits also tells the next try. No line after the end of the
    /// wait.
    fn next_lines(&self, next: &str) -> Vec<Line> {
        if self.ended {
            return Vec::new();
        }
        let mut lines = vec![(format!("Next: {next}"), TEXT)];
        if self.data.kind == Kind::Message && next != TRIES_AGAIN {
            lines.push((TRIES_AGAIN.to_string(), TEXT));
        }
        lines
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
            Some(pull) => {
                let told = |event, word: &str| self.told(pull, event, word);
                pull_text(pull, self.told_no_check(pull), told)
            }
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
        // The message can wait for a long time: its last try is the delivery. With no message in the file,
        // it arrived at the first try, at the time of the mark.
        let own = |message: &Message| message.fact.is_of(&wait);
        let message = self.messages.iter().rev().find(|message| own(message));
        let tried = message.map(|message| &message.tried);
        let time = tried.filter(|tried| !tried.is_empty());
        let told = self.not_got("REVIEWER IDLE", own).unwrap_or_else(|| {
            let time = time.unwrap_or(&wait.told);
            self.clock(time, "Message to the Architect: ", "")
        });
        lines.push((format!("{since}{told}"), TEXT));
        let next = "the Architect reads the pane, finds the run that hangs, and tells the reviewer to stop it and continue. Loopness never closes the reviewer.";
        (lines, next)
    }

    /// The lines of the messages that wait for the Architect, and the next step. After the end of the
    /// wait, the result of the messages is in the place of the cause.
    fn message_lines(&self, now: i64) -> (Vec<Line>, &'static str) {
        if self.ended {
            return (self.message_results(), "");
        }
        let waiting = self.messages.iter().filter(|message| message.end.is_none());
        let waiting: Vec<&Message> = waiting.collect();
        let text = match waiting.len() {
            1 => "1 message for the Architect, and it cannot type it.".to_string(),
            count => format!("{count} messages for the Architect, and it cannot type them."),
        };
        let mut lines = vec![(format!("The board has {text}"), TITLE)];
        // Each try has all the messages: the newest one has the cause of the last try.
        let last = waiting.last();
        let cause = last.map_or("", |message| message.cause.as_str());
        lines.push((format!("Cause:   {cause}"), TEXT));
        lines.push((self.message_times(&waiting, Some(now)), TEXT));
        lines.push((String::new(), TEXT));
        lines.extend(waiting.iter().map(|message| (message.text.clone(), TEXT)));
        (lines, next_step(cause))
    }

    /// The next step for a message that waits when no agent has a pane: `loopness pane open` gives an
    /// error then. The session of a work has its own stop: `loopness --stop` stops the main session.
    fn restart(&self) -> Option<String> {
        let waiting = |message: &&Message| message.end.is_none();
        let last = self.messages.iter().rfind(waiting)?;
        if self.data.kind != Kind::Message || !last.alone {
            return None;
        }
        let work = self.data.work.as_ref();
        let work = work.map_or(String::new(), |work| format!(" --work {work}"));
        Some(format!(
            "run `loopness{work} --stop`, then `loopness{work}`: the start restores the Architect."
        ))
    }

    /// The end of each message: first the messages that the Architect got.
    fn message_results(&self) -> Vec<Line> {
        let mut lines = vec![("The wait ended.".to_string(), TITLE)];
        for (end, color) in [(End::Got, GREEN), (End::Stays, RED), (End::Dropped, TEXT)] {
            let own = self
                .messages
                .iter()
                .filter(|message| message.end == Some(end));
            let own: Vec<&Message> = own.collect();
            if own.is_empty() {
                continue;
            }
            lines.push((end_text(end, own.len()), color));
            lines.push((self.message_times(&own, None), TEXT));
            lines.push((String::new(), TEXT));
            lines.extend(own.iter().map(|message| (message.text.clone(), TEXT)));
            lines.push((String::new(), TEXT));
        }
        lines
    }

    /// `Since:   12:01 (3 min).  Last try: 12:04:10.` for `messages`. With no `now`, the wait ended, and
    /// its time does not go on.
    fn message_times(&self, messages: &[&Message], now: Option<i64>) -> String {
        let since = messages.iter().map(|message| message.since.as_str()).min();
        let tried = messages.iter().map(|message| message.tried.as_str()).max();
        let clock = log::parse_stamp(since.unwrap_or_default()).map_or(String::new(), |time| {
            let clock = log::local_time(time, self.offset);
            let span = now.map(|now| format!(" ({})", waits::span(now - time)));
            let span = span.unwrap_or_default();
            format!("Since:   {}{span}.  ", &clock[11..16])
        });
        clock + &self.clock(tried.unwrap_or_default(), "Last try: ", "")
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
            Kind::Reviewer | Kind::Message => (WaitAnswer::Go, *b"gG"),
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

/// The last line below the next step. For a cause with no known step, it is the next step.
const TRIES_AGAIN: &str = "The board tries again each 5 seconds.";

/// The next step of a person for a message that waits with the cause `cause`.
fn next_step(cause: &str) -> &'static str {
    match cause {
        send::TEXT => "submit or delete the text in the input line of the Architect.",
        send::WAITS_FOR_PERSON => "answer the question in the pane of the Architect.",
        send::ENDED | send::NO_PANE => "run `loopness pane open architect`.",
        _ => TRIES_AGAIN,
    }
}

/// The result of `count` messages with the end `end`.
fn end_text(end: End, count: usize) -> String {
    let (one, more) = match end {
        End::Got => (
            "The Architect got the message.",
            "The Architect got the messages.",
        ),
        End::Stays => (
            "The text is in the input line of the Architect, and its CLI did not take it.",
            "The texts are in the input line of the Architect, and its CLI did not take them.",
        ),
        End::Dropped => (
            "The message is not true any more: loopness does not send it.",
            "The messages are not true any more: loopness does not send them.",
        ),
    };
    if count == 1 { one } else { more }.to_string()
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

/// The text for the message with the word `word` before the Architect gets it.
fn waits_text(word: &str) -> String {
    format!("The message {word} waits for the Architect.")
}

/// What the board waits for in the state of `pull`, and the next step. `no_check`: the event is
/// `CHECKS NONE`. `told` gives the text about the delivery of an event.
fn pull_text(
    pull: &PullRequest,
    no_check: bool,
    told: impl Fn(Event, &str) -> String,
) -> (String, &'static str) {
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
            format!(
                "Pull request {number} has no check. {}",
                told(Event::NoCheck, "CHECKS NONE")
            ),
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
            format!(
                "The checks of pull request {number} passed. {}",
                told(Event::Passed, "CHECKS PASSED")
            ),
            "the Architect merges the pull request, and the task ends.",
        ),
        (PullState::Open, Checks::Failed(names)) => (
            format!(
                "{} of pull request {number} failed. {}",
                waits::checks(names.len()),
                told(Event::Failed, "CHECKS FAILED")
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
