//! The messages of the board to the Architect (`docs/scenarios/board.md`).
//!
//! A message waits in the board file until the CLI of the Architect took it, or until it is not true
//! any more. The change of a task and its message go into the file in 1 write, so no message is lost
//! between them. `deliver` is the 1 place that sends: 1 try for all the messages that wait, in 1
//! text. It has the lock of `loopness send` from the read of the messages to the write of the result:
//! so 2 processes do not send the same message, for example the board pane and `loopness board check`.
//! It types only after the board file took a write, and it keeps a result that the file did not take.

use crate::board::idle::{self, StuckNow};
use crate::board::pull::{self, Event};
use crate::board::waits::{self, ReviewerWait, Waits, seconds_now};
use crate::board::{Board, Item, Status, change, load, now};
use crate::messaging::log;
use crate::messaging::send::{self, Told};
use crate::session::Project;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The seconds between 2 tries.
const RETRY: i64 = 5;
/// The seconds that a message with an end stays in the file: an open popup reads the end each second.
const KEPT: i64 = 60;
/// The recipient of each message, and the name of its row in `WAITS`.
pub const RECIPIENT: &str = "architect";

/// The fact that a message tells. It is not true any more when the fact changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fact {
    /// A commit stays true.
    Commit,
    /// The event of the pull request of `service` with the work of `tasks` and the head commit `head`.
    Pull {
        service: String,
        tasks: Vec<String>,
        head: String,
        event: Event,
    },
    /// The reviewer `name` is stuck. `told` is the time of the mark in its pane: a later idle period has
    /// a different one. The mark comes after the message, and the message waits for it.
    Reviewer { name: String, told: u64 },
}

impl Fact {
    /// True for the fact that the reviewer of `wait` is stuck, in the same idle period.
    pub fn is_of(&self, wait: &ReviewerWait) -> bool {
        matches!(self, Fact::Reviewer { name, told }
            if *name == wait.name && log::utc_stamp(*told) == wait.told)
    }
}

/// The end of a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum End {
    /// The Architect got it.
    Got,
    /// Its text is in the input line, and the CLI did not take it. The board does not type it again.
    Stays,
    /// It is not true any more.
    Dropped,
}

/// A message of the board to the Architect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub id: u32,
    pub text: String,
    pub fact: Fact,
    /// The time of the message.
    pub since: String,
    /// The time of the last try. Empty: no try yet.
    #[serde(default)]
    pub tried: String,
    /// The cause of the last refusal. Empty: no try was refused.
    #[serde(default)]
    pub cause: String,
    /// The last refusal has the cause `no pane`, and no other agent has a pane too.
    #[serde(default)]
    pub alone: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<End>,
}

/// Add a message to the board. The caller writes the board file, and it wakes the board pane.
pub fn add(board: &mut Board, text: String, fact: Fact) {
    let last = board.messages.iter().map(|message| message.id).max();
    board.messages.push(Message {
        id: last.unwrap_or(0) + 1,
        text,
        fact,
        since: now(),
        tried: String::new(),
        cause: String::new(),
        alone: false,
        end: None,
    });
}

/// The messages that wait for the pull request of `service` with the head commit `head` also get the
/// tasks `ids`: a task can get the status `pr` after the event.
pub fn join(board: &mut Board, service: &str, head: &str, ids: &[String]) {
    for message in board.messages.iter_mut().filter(|m| m.end.is_none()) {
        if let Fact::Pull {
            service: own,
            tasks,
            head: seen,
            ..
        } = &mut message.fact
            && own == service
            && seen == head
        {
            let before = pull::items_text(tasks);
            let new = ids.iter().filter(|id| !tasks.contains(id)).cloned();
            let new: Vec<String> = new.collect();
            tasks.extend(new);
            message.text = message.text.replace(&before, &pull::items_text(tasks));
        }
    }
}

/// The messages that wait after 1 refusal or more: the row of `WAITS` and its popup show them.
pub fn refused(board: &Board) -> impl Iterator<Item = &Message> {
    let waiting = |message: &&Message| message.end.is_none() && !message.cause.is_empty();
    board.messages.iter().filter(waiting)
}

/// The messages of `board` with no end, when the time for a try is there: 1 of them had no try yet, or
/// its last try is `RETRY` seconds ago.
fn due(board: &Board, now: i64) -> Vec<Message> {
    let waiting = board.messages.iter().filter(|m| m.end.is_none());
    let time = |m: &Message| log::parse_stamp(&m.tried).is_none_or(|at| now - at >= RETRY);
    match waiting.clone().any(time) {
        true => waiting.cloned().collect(),
        false => Vec::new(),
    }
}

/// `the task B29 is done`: the cause when no task of `tasks` has the status `pr`.
fn tasks_text(board: &Board, tasks: &[String]) -> String {
    let texts: Vec<String> = tasks
        .iter()
        .map(|id| match board.items.iter().find(|item| item.id == *id) {
            Some(item) => format!("the task {id} is {}", item.status.name()),
            None => format!("the task {id} is not on the board"),
        })
        .collect();
    texts.join(", ")
}

/// The text of `message` now, or the cause when it is not true any more. None: it is true, and the pane
/// of its reviewer does not have the mark yet. `stuck`: the reviewers that are stuck now.
fn text_now(
    message: &Message,
    board: &Board,
    stuck: &[StuckNow],
) -> std::result::Result<Option<String>, String> {
    let text = || Some(message.text.clone());
    let (tasks, head, event) = match &message.fact {
        Fact::Commit => return Ok(text()),
        Fact::Reviewer { name, told } => {
            let own = |now: &&StuckNow| now.name == *name && idle::is_of_period(*told, now.since);
            return match stuck.iter().find(own) {
                Some(now) => Ok(now.marked.then(|| now.text.clone())),
                None => Err(format!("{name} is not idle now, or it is closed")),
            };
        }
        Fact::Pull {
            tasks, head, event, ..
        } => (tasks, head, event),
    };
    let own = |item: &&Item| item.status == Status::Pr && tasks.contains(&item.id);
    let mut items = board.items.iter().filter(own).peekable();
    if items.peek().is_none() {
        return Err(tasks_text(board, tasks));
    }
    let same = |item: &Item| item.pull.as_ref().is_some_and(|seen| seen.head == *head);
    match *event == Event::Merged || items.any(same) {
        true => Ok(text()),
        false => Err("the pull request has a new head commit".to_string()),
    }
}

/// A message, and its text now or the cause when it is not true any more.
type Checked = (Message, std::result::Result<String, String>);

/// 1 try, when its time is there: send all the messages that wait and that are still true. The result
/// goes into the loop log and into the board file. `unsaved`: the results that the board file did not
/// take. They go into the file first: with no result there, a try sends the same messages again.
pub fn deliver(project: &Project, unsaved: &mut Vec<Message>) -> Result<()> {
    let state = project.state();
    save(&state, unsaved)?;
    if due(&load(&state)?, seconds_now()).is_empty() {
        return Ok(());
    }
    let _lock = send::lock(&state)?;
    // A different process can have sent them before it gave the lock back.
    let board = load(&state)?;
    let messages = due(&board, seconds_now());
    let reviewer = |message: &Message| matches!(message.fact, Fact::Reviewer { .. });
    let stuck = match messages.iter().any(reviewer) {
        true => idle::facts(project),
        false => Ok(Vec::new()),
    };
    let check = |message: Message| {
        let text = match &stuck {
            Ok(stuck) => text_now(&message, &board, stuck).transpose()?,
            // tmux gave no list of the panes: nothing tells that a reviewer works again.
            Err(_) => Ok(message.text.clone()),
        };
        Some((message, text))
    };
    let checked: Vec<Checked> = messages.into_iter().filter_map(check).collect();
    let texts = checked.iter().filter_map(|(_, text)| text.as_deref().ok());
    let text = texts.collect::<Vec<_>>().join("\n");
    let again = checked.iter().any(|(message, _)| !message.tried.is_empty());
    let told = match stuck {
        Err(error) => Told::Refused(format!("{error:#}")),
        Ok(_) if text.is_empty() => Told::Got,
        Ok(_) => {
            start(&state, &checked)?;
            send::tell(project, RECIPIENT, &text, again)
        }
    };
    let tried = checked.into_iter();
    let tried = tried.map(|(message, text)| after(&state, message, text, &told));
    unsaved.extend(tried);
    save(&state, unsaved)
}

/// Write the time of the try into the board file, before the paste. A file that does not take it does
/// not take the result too: then the board types nothing.
fn start(state: &Path, checked: &[Checked]) -> Result<()> {
    change(state, |board| {
        for message in &mut board.messages {
            if checked.iter().any(|(tried, _)| tried.id == message.id) {
                message.tried = now();
            }
        }
        Ok(())
    })
}

/// Write the results `unsaved` into the board file. They stay in the list when the file does not take
/// them.
fn save(state: &Path, unsaved: &mut Vec<Message>) -> Result<()> {
    if !unsaved.is_empty() {
        write(state, unsaved)?;
        unsaved.clear();
    }
    Ok(())
}

/// `message` after a try with the result `told`. The loop log gets 1 line for its first refusal, and 1
/// line for its end.
fn after(
    state: &Path,
    mut message: Message,
    text: std::result::Result<String, String>,
    told: &Told,
) -> Message {
    message.tried = now();
    let text = match text {
        Ok(text) => text,
        Err(cause) => {
            message.end = Some(End::Dropped);
            let line = format!("message dropped: {} ({cause})", message.text);
            log::write(state, &line);
            return message;
        }
    };
    message.text = text;
    let first = message.cause.is_empty();
    message.alone = *told == Told::NoPane { alone: true };
    let mut refused = |cause: &str| {
        message.cause = cause.to_string();
        format!("(NOT sent: {cause})")
    };
    let note = match told {
        Told::Got => {
            message.end = Some(End::Got);
            String::new()
        }
        Told::Stays => {
            message.end = Some(End::Stays);
            "(NOT submitted)".to_string()
        }
        Told::Refused(cause) => refused(cause),
        Told::NoPane { .. } => refused(send::NO_PANE),
    };
    if first || message.end.is_some() {
        log::message(state, "board", RECIPIENT, &message.text, &note);
    }
    message
}

/// True when `message` stays in the board file: it waits, or a popup can still need its end. A popup
/// takes a message that is not in the file as delivered. So a message that the CLI did not submit stays
/// while its fact is the present one (`present`), and also a message about a reviewer that arrived: its
/// popup shows the time. Each other end stays for `KEPT` seconds. Only a different delivery with no
/// refusal goes at once.
fn kept(message: &Message, now: i64, present: impl Fn(&Message) -> bool) -> bool {
    let recent = |at: i64| now - at < KEPT;
    match (message.end, &message.fact) {
        (None, _) => true,
        (Some(End::Stays), _) | (Some(End::Got), Fact::Reviewer { .. }) if present(message) => true,
        (Some(End::Got), _) if message.cause.is_empty() => false,
        (Some(_), _) => log::parse_stamp(&message.tried).is_some_and(recent),
    }
}

/// True when a popup of the board can show the fact of `message` now: the checks of the present head
/// commit, or a reviewer that is stuck in the same idle period.
fn present(message: &Message, board: &Board, waits: &Waits) -> bool {
    match &message.fact {
        Fact::Pull { event, .. } => {
            *event != Event::Merged && text_now(message, board, &[]).is_ok()
        }
        fact @ Fact::Reviewer { name, .. } => {
            waits.reviewer(name).is_some_and(|wait| fact.is_of(wait))
        }
        Fact::Commit => false,
    }
}

/// Put the results `tried` into `board`. A result can be old: a message with an end keeps it, and a new
/// message can have the ID of one that is gone. The event of a dropped message can come again.
fn put(board: &mut Board, tried: &[Message]) {
    for message in board.messages.iter_mut().filter(|m| m.end.is_none()) {
        let own = |new: &&Message| new.id == message.id && new.since == message.since;
        let Some(new) = tried.iter().find(own) else {
            continue;
        };
        message.clone_from(new);
        if new.end == Some(End::Dropped)
            && let Fact::Pull {
                service,
                head,
                event,
                ..
            } = &new.fact
        {
            pull::forget(&mut board.items, service, head, *event);
        }
    }
}

/// Write the messages `tried` into the board file.
fn write(state: &Path, tried: &[Message]) -> Result<()> {
    change(state, |board| {
        put(board, tried);
        let now = seconds_now();
        let waits = waits::load(state);
        let messages = std::mem::take(&mut board.messages);
        let kept =
            |message: &Message| kept(message, now, |message| present(message, board, &waits));
        board.messages = messages.into_iter().filter(kept).collect();
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    /// A message with a refusal, and its last try `age` seconds before `NOW`.
    fn tried(age: i64) -> Message {
        Message {
            id: 1,
            text: "COMMITTED".to_string(),
            fact: Fact::Commit,
            since: String::new(),
            tried: log::utc_stamp((NOW - age) as u64),
            cause: send::TEXT.to_string(),
            alone: false,
            end: None,
        }
    }

    #[test]
    fn sc598_the_time_of_the_next_try() {
        let due = |messages: &[Message]| {
            let messages = messages.to_vec();
            let board = Board {
                messages,
                ..Board::default()
            };
            due(&board, NOW).len()
        };
        assert_eq!(due(&[]), 0);
        assert_eq!(due(&[tried(4)]), 0);
        assert_eq!(due(&[tried(5)]), 1);
        // A new message does not wait for the time of the others: all go in 1 text.
        let mut new = tried(0);
        new.tried.clear();
        assert_eq!(due(&[tried(1), new]), 2);
        // An end is no message that waits.
        let mut ended = tried(100);
        ended.end = Some(End::Got);
        assert_eq!(due(&[ended.clone()]), 0);
        assert_eq!(due(&[ended, tried(5)]), 1);
    }

    #[test]
    fn sc604_an_end_stays_for_the_popup() {
        let kept = |message: &Message, present: bool| kept(message, NOW, |_| present);
        assert!(kept(&tried(1000), false), "it waits");
        for end in [End::Got, End::Dropped, End::Stays] {
            let ended = |age: i64| Message {
                end: Some(end),
                ..tried(age)
            };
            assert!(kept(&ended(59), false), "{end:?}");
            assert!(!kept(&ended(60), false), "{end:?}");
            // The CLI did not submit it: the popup of its fact shows that.
            assert_eq!(kept(&ended(60), true), end == End::Stays, "{end:?}");
            let mut first = ended(0);
            first.cause.clear();
            assert_eq!(kept(&first, false), end != End::Got, "{end:?}: no refusal");
            // The popup of a stuck reviewer shows the time of the delivery.
            first.fact = Fact::Reviewer {
                name: "codereview-api".to_string(),
                told: 7,
            };
            first.tried = tried(60).tried;
            assert_eq!(kept(&first, true), end != End::Dropped, "{end:?}: present");
            assert!(!kept(&first, false), "{end:?}: a different idle period");
        }
    }

    #[test]
    fn sc604_the_present_fact() {
        let wait = ReviewerWait {
            name: "codereview-api".to_string(),
            told: log::utc_stamp(NOW as u64),
            ..ReviewerWait::default()
        };
        let waits = Waits {
            reviewers: vec![wait],
            ..Waits::default()
        };
        let present = |fact: Fact| {
            let message = Message { fact, ..tried(0) };
            present(&message, &Board::default(), &waits)
        };
        let reviewer = |name: &str, told: i64| Fact::Reviewer {
            name: name.to_string(),
            told: told as u64,
        };
        assert!(present(reviewer("codereview-api", NOW)));
        assert!(!present(reviewer("codereview-api", NOW - 1)));
        assert!(!present(reviewer("codereview-web", NOW)));
        assert!(!present(Fact::Commit));
        // The popup of a pull request does not tell about `MERGED`.
        let board = board();
        let message = |event| Message {
            fact: pull("api", "aaa", event),
            ..tried(0)
        };
        assert!(super::present(&message(Event::Passed), &board, &waits));
        assert!(!super::present(&message(Event::Merged), &board, &waits));
    }

    fn pull(service: &str, head: &str, event: Event) -> Fact {
        Fact::Pull {
            service: service.to_string(),
            tasks: vec!["B1".to_string()],
            head: head.to_string(),
            event,
        }
    }

    /// The `pr` tasks B1 of `api` and B2 of `web`: 1 pull request with the head commit `aaa`, and the
    /// board told `MERGED` and `CHECKS PASSED`.
    fn board() -> Board {
        let item = |id: &str, service: &str| {
            serde_json::json!({
                "id": id, "service": service, "title": "One", "status": "pr", "created": "",
                "updated": "", "pull": {
                    "branch": "feat/x", "head": "aaa", "since": "", "told": ["merged", "passed"],
                },
            })
        };
        Board {
            items: [("B1", "api"), ("B2", "web")]
                .map(|(id, service)| serde_json::from_value(item(id, service)).unwrap())
                .to_vec(),
            ..Board::default()
        }
    }

    #[test]
    fn sc598_a_kept_result() {
        let result = |end: Option<End>| Message {
            cause: String::new(),
            end,
            ..tried(0)
        };
        let after = |present: Message, result: Message| {
            let mut board = board();
            board.messages = vec![present];
            put(&mut board, &[result]);
            board.messages.remove(0)
        };
        let got = result(Some(End::Got));
        assert_eq!(after(tried(9), got.clone()), got);
        // A different process sent the message after the refusal of this one.
        assert_eq!(after(got.clone(), result(None)), got);
        // A new message has the ID of the one that is gone.
        let new = Message {
            since: "2026-12-24T10:00:00Z".to_string(),
            ..tried(9)
        };
        assert_eq!(after(new.clone(), got.clone()), new);
        let other = Message { id: 2, ..tried(9) };
        assert_eq!(after(other.clone(), got), other);
    }

    #[test]
    fn sc600_a_dropped_event_can_come_again() {
        let told = |fact: Fact, end: End| {
            let message = Message { fact, ..tried(9) };
            let mut board = board();
            board.messages = vec![message.clone()];
            let end = Some(end);
            put(&mut board, &[Message { end, ..message }]);
            let told = |item: &Item| item.pull.clone().unwrap().told;
            board.items.iter().map(told).collect::<Vec<_>>()
        };
        let all = vec![Event::Merged, Event::Passed];
        let passed = || pull("api", "aaa", Event::Passed);
        let dropped = told(passed(), End::Dropped);
        assert_eq!(dropped, [vec![Event::Merged], all.clone()]);
        let merged = told(pull("web", "aaa", Event::Merged), End::Dropped);
        assert_eq!(merged, [all.clone(), vec![Event::Passed]]);
        let same = [all.clone(), all];
        assert_eq!(told(passed(), End::Got), same);
        assert_eq!(told(pull("api", "old", Event::Passed), End::Dropped), same);
        assert_eq!(told(Fact::Commit, End::Dropped), same);
    }

    #[test]
    fn sc600_a_new_task_of_the_pull_request() {
        let joined = |fact: Fact, end: Option<End>, ids: &[&str]| {
            let mut board = board();
            board.messages = vec![Message {
                text: "CHECKS PASSED api. Board item B1.".to_string(),
                fact,
                end,
                ..tried(9)
            }];
            let ids: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
            join(&mut board, "api", "aaa", &ids);
            board.messages.remove(0)
        };
        for event in [Event::Passed, Event::Merged] {
            let own = || pull("api", "aaa", event);
            let message = joined(own(), None, &["B1", "B3"]);
            assert_eq!(message.text, "CHECKS PASSED api. Board items B1, B3.");
            let is_own = |tasks: &[String]| tasks == ["B1", "B3"];
            assert!(matches!(message.fact, Fact::Pull { tasks, .. } if is_own(&tasks)));
            // B1 is not `pr` now, and no task is new.
            let same = "CHECKS PASSED api. Board item B1.";
            assert_eq!(joined(own(), None, &[]).text, same);
            assert_eq!(joined(own(), Some(End::Got), &["B3"]).text, same);
            assert_eq!(joined(pull("web", "aaa", event), None, &["B3"]).text, same);
            assert_eq!(joined(pull("api", "old", event), None, &["B3"]).text, same);
        }
    }
}
