//! What the board waits for (`docs/scenarios/board.md`): the reads of the pull requests and of the
//! folders, the file `waits.json` for the popup, and the rows of the section `WAITS`.
//!
//! The board pane keeps the reads in its memory, and it writes them to `waits.json` in the state
//! folder of the session. Only the popup reads the file. A repository can change the file: a file
//! that is not valid is the same as no file, and the popup shows no control character of it.

use crate::board::messages::{self, RECIPIENT};
use crate::board::{Board, Item, Status, now, pull};
use crate::config::Ship;
use crate::messaging::log;
use crate::vcs::{Checks, PullRequest, PullState};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The file in the state folder of a session.
pub const FILE: &str = "waits.json";
/// The key of a row of `WAITS` in the rows of the pane: this text, the kind, `:` and the service. A
/// service name has no `:`.
pub const KEY: &str = "wait:";

/// What a row of `WAITS` waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The pull request of a `pr` task.
    Pull,
    /// The commit of a `ship` task.
    Commit,
    /// The report of a stuck reviewer (`idle.rs`). It has the name of the reviewer in the place of the
    /// service.
    Reviewer,
    /// The input line of the Architect: a message of the board waits for it (`messages.rs`).
    Message,
}

impl Kind {
    /// The status of the tasks that wait. A stuck reviewer and a message have no task of their own.
    pub fn status(self) -> Option<Status> {
        match self {
            Kind::Pull => Some(Status::Pr),
            Kind::Commit => Some(Status::Ship),
            Kind::Reviewer | Kind::Message => None,
        }
    }

    /// The name of the kind in a row key.
    fn name(self) -> &'static str {
        match self {
            Kind::Reviewer => "reviewer",
            Kind::Message => "message",
            Kind::Pull => Status::Pr.name(),
            Kind::Commit => Status::Ship.name(),
        }
    }

    /// The key of the row of `service`: `wait:pr:api`.
    fn key(self, service: &str) -> String {
        format!("{KEY}{}:{service}", self.name())
    }
}

/// The kind and the service of the row key `key`. None: the key of a different row.
pub fn of_key(key: &str) -> Option<(Kind, &str)> {
    let (name, service) = key.strip_prefix(KEY)?.split_once(':')?;
    let kind = [Kind::Pull, Kind::Commit, Kind::Reviewer, Kind::Message]
        .into_iter()
        .find(|kind| kind.name() == name)?;
    Some((kind, service))
}

/// The last read of the pull request of a service.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PullWait {
    pub service: String,
    /// The branch of the folder of the service.
    pub branch: String,
    /// The time of the last good read.
    pub read: String,
    /// The cause when the last read failed. The other values are from the last good read.
    pub problem: Option<String>,
    /// The tasks whose work the pull request has. A different task still waits for its own.
    pub tasks: Vec<String>,
    /// The time of the first read of the head commit.
    pub since: String,
    pub pull: Option<PullRequest>,
}

impl PullWait {
    /// A good read that found no pull request with the work of a task.
    pub fn none(service: &str, branch: &str) -> PullWait {
        PullWait {
            service: service.to_string(),
            branch: branch.to_string(),
            read: now(),
            ..PullWait::default()
        }
    }

    /// The pull request, when it has the work of 1 of `items`.
    pub fn of(&self, items: &[&Item]) -> Option<&PullRequest> {
        self.pull
            .as_ref()
            .filter(|_| items.iter().any(|item| self.tasks.contains(&item.id)))
    }
}

/// The last look of the commit check at the folder of a service.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CommitWait {
    pub service: String,
    pub read: String,
    /// The uncommitted files.
    pub files: usize,
    /// The cause when the check cannot read the folder.
    pub problem: Option<String>,
}

/// What the board saw of the pane of a service at its last read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    /// In a turn, or it waits for a person.
    Works,
    Idle,
    /// No pane, or its CLI ended.
    #[default]
    Gone,
}

/// The last work of a service with a review (`idle.rs`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServiceLook {
    pub service: String,
    pub look: Look,
    /// The end of its last work, in seconds since 1970. 0: not known.
    pub worked: u64,
}

/// A stuck reviewer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewerWait {
    pub name: String,
    /// Each service of the review with the state of its pane: `api (idle)`.
    pub services: Vec<String>,
    /// The start of the idle time.
    pub since: String,
    /// The time of the message to the Architect.
    pub told: String,
}

/// The reads of the board: `waits.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Waits {
    pub pulls: Vec<PullWait>,
    pub commits: Vec<CommitWait>,
    pub reviewers: Vec<ReviewerWait>,
    pub services: Vec<ServiceLook>,
}

impl Waits {
    pub fn pull(&self, service: &str) -> Option<&PullWait> {
        self.pulls.iter().find(|wait| wait.service == service)
    }

    pub fn commit(&self, service: &str) -> Option<&CommitWait> {
        self.commits.iter().find(|wait| wait.service == service)
    }

    pub fn reviewer(&self, name: &str) -> Option<&ReviewerWait> {
        self.reviewers.iter().find(|wait| wait.name == name)
    }

    /// Put the reads of 1 round in the place of the reads before. A read that failed keeps the
    /// values of the last good read of its service.
    pub fn set_pulls(&mut self, reads: Vec<PullWait>) {
        self.pulls = reads
            .into_iter()
            .map(|read| match self.pull(&read.service) {
                Some(before) if read.problem.is_some() => PullWait {
                    problem: read.problem,
                    ..before.clone()
                },
                _ => read,
            })
            .collect();
    }
}

/// The reads in `waits.json` of the state folder `state`. A file that is not valid, or no file,
/// gives no read.
pub fn load(state: &Path) -> Waits {
    fs::read_to_string(state.join(FILE))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Write `waits.json` with a temporary file and a rename, so the popup never gets half a file.
fn save(state: &Path, waits: &Waits) -> Result<()> {
    fs::create_dir_all(state)?;
    let temporary = state.join(format!(".waits-{}.tmp", std::process::id()));
    fs::write(&temporary, serde_json::to_string_pretty(waits)? + "\n")?;
    Ok(fs::rename(&temporary, state.join(FILE))?)
}

/// The reads that the threads of the board pane share.
pub struct Store {
    state: PathBuf,
    waits: Mutex<Waits>,
}

impl Store {
    /// The store of a board pane that starts, with no read. The file of an earlier pane can have an
    /// old head commit: a file with only the services of the reviews replaces it. A service with a pane
    /// at the last read could work after it: when its pane is gone now, that work ended now.
    pub fn new(state: PathBuf) -> Store {
        let mut services = load(&state).services;
        for service in &mut services {
            if service.look == Look::Idle {
                service.look = Look::Works;
            }
        }
        let waits = Waits {
            services,
            ..Waits::default()
        };
        let _ = save(&state, &waits);
        Store {
            state,
            waits: Mutex::new(waits),
        }
    }

    pub fn get(&self) -> Waits {
        // No thread panics while it holds the lock: the release profile has `panic = "abort"`.
        self.waits.lock().expect("the reads of the board").clone()
    }

    /// Change the reads, and write them to the file when they are different: with no wait, each round
    /// has the same empty reads. The lock covers the write, so the file always gets the newest reads
    /// last. When the write fails, only the popup misses the new values.
    pub fn change(&self, apply: impl FnOnce(&mut Waits)) {
        let mut waits = self.waits.lock().expect("the reads of the board");
        let before = waits.clone();
        apply(&mut waits);
        if *waits != before {
            let _ = save(&self.state, &waits);
        }
    }
}

/// A row of the section `WAITS`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The key of the row: `of_key` reads it.
    pub key: String,
    pub name: String,
    pub text: String,
    /// The start of the wait.
    pub since: String,
    /// Nothing works there: the row is red with no loader, and the time is at the end of its text.
    pub stuck: bool,
}

/// The row of the messages to the Architect that wait after a refusal, with the time of the oldest one.
fn message_row(board: &Board) -> Option<Row> {
    let since = messages::refused(board).map(|message| &message.since);
    let text = match messages::refused(board).count() {
        1 => "1 message waits".to_string(),
        count => format!("{count} messages wait"),
    };
    Some(Row {
        key: Kind::Message.key(RECIPIENT),
        name: RECIPIENT.to_string(),
        text,
        since: since.min()?.clone(),
        stuck: false,
    })
}

/// The rows of `WAITS`: the row of the messages that wait, 1 row for each stuck reviewer, 1 row for each
/// service with a `pr` task, then 1 row for each service with a `ship` task. `ship`: the ship way of the session.
pub fn rows(board: &Board, waits: &Waits, ship: Ship) -> Vec<Row> {
    let row = |kind: Kind, service: String| {
        let items = tasks(board, kind, &service);
        let (text, since) = match kind {
            Kind::Pull => {
                let wait = waits.pull(&service);
                (pull_text(wait, &items), pull_since(wait, &items))
            }
            _ => (commit_text(ship).to_string(), commit_since(&items)),
        };
        Row {
            key: kind.key(&service),
            name: service,
            text,
            since,
            stuck: false,
        }
    };
    let stuck = waits.reviewers.iter().map(|wait| Row {
        key: Kind::Reviewer.key(&wait.name),
        name: wait.name.clone(),
        text: "idle for".to_string(),
        since: wait.since.clone(),
        stuck: true,
    });
    let tasks = [(Kind::Pull, Status::Pr), (Kind::Commit, Status::Ship)]
        .into_iter()
        .flat_map(|(kind, status)| {
            pull::services_with(board, status)
                .into_iter()
                .map(move |service| (kind, service))
        })
        .map(|(kind, service)| row(kind, service));
    message_row(board)
        .into_iter()
        .chain(stuck)
        .chain(tasks)
        .collect()
}

/// The tasks of `service` that wait for `kind`.
pub fn tasks<'a>(board: &'a Board, kind: Kind, service: &str) -> Vec<&'a Item> {
    board
        .items
        .iter()
        .filter(|item| item.service == service && Some(item.status) == kind.status())
        .collect()
}

/// The short text of a pull request: `PR 83: 15 of 21 checks`.
fn pull_text(wait: Option<&PullWait>, items: &[&Item]) -> String {
    let pull = wait.and_then(|wait| wait.of(items));
    let name = pull.map_or("the pull request".to_string(), |pull| {
        format!("PR {}", pull.number)
    });
    if wait.is_some_and(|wait| wait.problem.is_some()) {
        return format!("{name}: cannot read GitHub");
    }
    match pull {
        Some(pull) => format!("{name}: {}", state_text(pull)),
        None => name,
    }
}

fn state_text(pull: &PullRequest) -> String {
    match (pull.state, pull.result()) {
        (PullState::Merged, _) => "merged".to_string(),
        (PullState::Closed, _) => "closed".to_string(),
        (PullState::Open, Checks::None) => "no check yet".to_string(),
        (PullState::Open, Checks::Running) => {
            let text = format!("{} of {} checks", pull.ended(), pull.checks.len());
            match pull.failed().len() {
                0 => text,
                failed => format!("{text}, {failed} failed"),
            }
        }
        (PullState::Open, Checks::Passed) => "passed, the merge is next".to_string(),
        (PullState::Open, Checks::Failed(names)) => format!("{} failed", checks(names.len())),
    }
}

/// `1 check`, `2 checks`.
pub fn checks(count: usize) -> String {
    crate::ui::sync::count(count, "check")
}

fn commit_text(ship: Ship) -> &'static str {
    match ship {
        Ship::Person => "your commit",
        Ship::Ask | Ship::Auto => "the ship dispatch, or your commit",
    }
}

/// The start of the wait for a pull request: the first read of its head commit. With no pull
/// request yet, the time of the status `pr`. After a start of the board, a task knows the first
/// read of its head commit before the board reads the pull request again.
pub fn pull_since(wait: Option<&PullWait>, items: &[&Item]) -> String {
    if let Some(wait) = wait.filter(|wait| wait.of(items).is_some()) {
        return wait.since.clone();
    }
    let since = |item: &&Item| {
        let read = item.pull.as_ref().map(|seen| seen.since.clone());
        read.unwrap_or_default().max(item.updated.clone())
    };
    items.iter().map(since).min().unwrap_or_default()
}

/// The start of the wait for a commit: the time of the status `ship` of the oldest task.
pub fn commit_since(items: &[&Item]) -> String {
    let times = items.iter().filter_map(|item| item.ship_at.clone());
    times.min().unwrap_or_default()
}

/// The seconds since 1970 now.
pub fn seconds_now() -> i64 {
    log::parse_stamp(&now()).unwrap_or(0)
}

/// The time from `since` to `now` (seconds since 1970): `22 min`, or `2 h` from 60 minutes. A text
/// that is not a time gives an empty text.
pub fn time_text(since: &str, now: i64) -> String {
    log::parse_stamp(since).map_or(String::new(), |since| span(now - since))
}

/// The time `seconds` in full minutes or full hours.
pub fn span(seconds: i64) -> String {
    match seconds.max(0) / 60 {
        minutes @ 0..60 => format!("{minutes} min"),
        minutes => format!("{} h", minutes / 60),
    }
}
