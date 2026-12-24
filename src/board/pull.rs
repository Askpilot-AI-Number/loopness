//! The pull requests of the `pr` tasks (`docs/scenarios/ship.md`): the read of the pull request of
//! a service, the messages of the board to the Architect, and the status changes of the ship loop.

use crate::board::messages::{self, Fact};
use crate::board::waits::{PullWait, Store};
use crate::board::{Board, Item, Status, change, load, now, prune_done};
use crate::config::Flow;
use crate::messaging::log;
use crate::session::Project;
use crate::vcs::git::output;
use crate::vcs::github::GitHub;
use crate::vcs::{Checks, PullRequest, PullState, VcsHost};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::Duration;

/// What the board keeps about the pull request of a task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    pub branch: String,
    /// The head commit, and the time of its first read.
    pub head: String,
    pub since: String,
    /// The events of this head commit that have a message to the Architect.
    #[serde(default)]
    pub told: Vec<Event>,
}

/// An event of a pull request. The Architect gets each 1 time for each head commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Event {
    Passed,
    Failed,
    /// The pull request has no check after `checks_wait`.
    NoCheck,
    Merged,
}

/// The seconds of the variable `name`, else `default`. The tests give a shorter time.
fn seconds(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(default)
}

/// The time between 2 reads of a pull request.
pub fn period() -> Duration {
    Duration::from_secs(seconds("LOOPNESS_PR_PERIOD", 30))
}

/// How long a pull request can have no check before it counts as a pull request with no check, in
/// seconds: GitHub makes the checks some seconds after the push.
fn checks_wait() -> u64 {
    seconds("LOOPNESS_PR_CHECKS_WAIT", 120)
}

/// The seconds that a pull request with no check must still wait at the time `now`: 0 when more
/// than `wait` seconds passed after `since`. The times have whole seconds.
pub fn rest(since: &str, now: &str, wait: u64) -> u64 {
    let time = |stamp| log::parse_stamp(stamp).unwrap_or(0);
    let passed = time(now) - time(since);
    (wait as i64 + 1 - passed).max(0) as u64
}

/// The branch of the folder of a service, and its pull request.
type Read = (String, Option<PullRequest>);

/// `rest` for a pull request whose head commit has its first read at `since`.
pub fn rest_now(since: &str) -> u64 {
    rest(since, &now(), checks_wait())
}

/// The branch of the folder of `service`, and its pull request. A branch of the git flow has none:
/// the release pull request of the integration flow has the integration branch as its head.
pub fn read(project: &Project, service: &str) -> Result<Read> {
    let found = project
        .config
        .service(service)
        .with_context(|| format!("the project has no service {service}"))?;
    let folder = project.service_folder(found)?;
    let branch = output(&folder, &["branch", "--show-current"])
        .with_context(|| format!("git failed in {}", folder.display()))?
        .trim()
        .to_string();
    let git = &project.config.git;
    // A checkout of a commit has no branch.
    if branch.is_empty() || branch == git.target() || branch == git.release {
        return Ok((branch, None));
    }
    let pull = GitHub::on_path()?.pull_request(&folder, &branch)?;
    Ok((branch, pull))
}

/// The `pr` tasks of `service`.
fn tasks<'a>(board: &'a mut Board, service: &'a str) -> impl Iterator<Item = &'a mut Item> {
    board
        .items
        .iter_mut()
        .filter(move |item| item.status == Status::Pr && item.service == service)
}

/// True when `pull` cannot have the work of `item`: its head commit is older than the work. The
/// folder can be on the branch of a pull request from before until the service commits the work. A
/// folder with no uncommitted file at the status `ship` can have the work in `ship_sha`: for example
/// after a push that failed.
fn is_older(project: &Project, item: &Item, pull: &PullRequest) -> bool {
    let (Some(ship), Some(folder)) = (&item.ship_sha, project.folder(&item.service)) else {
        return false;
    };
    if *ship == pull.head {
        return item.ship_open;
    }
    // git gives an error for a head commit that the folder does not have: it is not older.
    let args = ["merge-base", "--is-ancestor", &pull.head, ship];
    output(&folder, &args).is_some()
}

/// The `pr` tasks of `service` whose work `pull` cannot have.
pub fn newer_tasks(project: &Project, service: &str, pull: &PullRequest) -> Result<Vec<String>> {
    let mut board = load(&project.state())?;
    Ok(tasks(&mut board, service)
        .filter(|item| is_older(project, item, pull))
        .map(|item| item.id.clone())
        .collect())
}

/// The services with a `pr` task, each 1 time, in the order of the board.
pub fn services(board: &Board) -> Vec<String> {
    services_with(board, Status::Pr)
}

/// The services with a task of the status `status`, each 1 time, in the order of the board.
pub fn services_with(board: &Board, status: Status) -> Vec<String> {
    let mut services: Vec<String> = Vec::new();
    for item in &board.items {
        if item.status == status && !services.contains(&item.service) {
            services.push(item.service.clone());
        }
    }
    services
}

/// What the board knows about the head commit of `pull`: from a task of `service` that saw it, else
/// the first read is now.
fn seen(board: &Board, service: &str, branch: &str, pull: &PullRequest) -> Seen {
    board
        .items
        .iter()
        .filter(|item| item.service == service)
        .filter_map(|item| item.pull.as_ref())
        .find(|seen| seen.head == pull.head)
        .cloned()
        .unwrap_or_else(|| Seen {
            branch: branch.to_string(),
            head: pull.head.clone(),
            since: now(),
            told: Vec::new(),
        })
}

/// The event of `pull`, and its line for the Architect with no board item. None: nothing to tell.
fn event(service: &str, pull: &PullRequest, waits: bool) -> Option<(Event, String)> {
    let number = pull.number;
    match (pull.state, pull.result()) {
        (PullState::Merged, _) => Some((
            Event::Merged,
            format!("MERGED {service}: pull request {number}, not by the loop."),
        )),
        (PullState::Open, Checks::Passed) => Some((
            Event::Passed,
            format!(
                "CHECKS PASSED {service}: pull request {number}, {} checks.",
                pull.checks.len()
            ),
        )),
        (PullState::Open, Checks::Failed(names)) => Some((
            Event::Failed,
            format!(
                "CHECKS FAILED {service}: pull request {number}: {}.",
                names.join(", ")
            ),
        )),
        (PullState::Open, Checks::None) if !waits => Some((
            Event::NoCheck,
            format!("CHECKS NONE {service}: pull request {number} has no check."),
        )),
        _ => None,
    }
}

/// `Board item B1.`, or `Board items B1, B2.`
pub fn items_text(ids: &[String]) -> String {
    let noun = if ids.len() == 1 { "item" } else { "items" };
    format!("Board {noun} {}.", ids.join(", "))
}

/// Write the read of `pull` into the `pr` tasks of `service` whose work it can have. When the pull
/// request has an event that the Architect did not get, the board gets a message for it. The result is
/// the text of that message, and the read for the section `WAITS`.
fn update(
    project: &Project,
    board: &mut Board,
    service: &str,
    branch: &str,
    pull: &PullRequest,
) -> (Option<String>, PullWait) {
    let mut seen = seen(board, service, branch, pull);
    let waits = rest_now(&seen.since) > 0;
    let new = event(service, pull, waits).filter(|(event, _)| !seen.told.contains(event));
    if let Some((event, _)) = &new {
        seen.told.push(*event);
    }
    let mut ids = Vec::new();
    for item in tasks(board, service).filter(|item| !is_older(project, item, pull)) {
        item.pull = Some(seen.clone());
        ids.push(item.id.clone());
    }
    messages::join(board, service, &pull.head, &ids);
    // The tasks can change between the read of the pull request and this write, and the pull request
    // can be older than the work of each task.
    let line = new.filter(|_| !ids.is_empty()).map(|(event, line)| {
        let line = format!("{line} {}", items_text(&ids));
        let fact = Fact::Pull {
            service: service.to_string(),
            tasks: ids.clone(),
            head: pull.head.clone(),
            event,
        };
        messages::add(board, line.clone(), fact);
        line
    });
    let wait = PullWait {
        tasks: ids,
        since: seen.since,
        pull: Some(pull.clone()),
        ..PullWait::none(service, branch)
    };
    (line, wait)
}

/// Write the problem `cause` into the `pr` tasks of `service`. The result is 1 loop log line for
/// each task that had no problem before.
fn problem(board: &mut Board, service: &str, cause: &str) -> Vec<String> {
    tasks(board, service)
        .filter(|item| item.pull_problem.is_none())
        .map(|item| {
            item.pull_problem = Some(cause.to_string());
            format!("pull request check: item {}: {cause}", item.id)
        })
        .collect()
}

/// 1 round of the watch: read the pull request of each service with a `pr` task, 1 time for each
/// service. The board gets a message for the Architect for each event, and the loop log gets 1 line for
/// each event. No task changes its status. `waits` gets each read.
pub fn round(project: &Project, waits: &Store) -> Result<()> {
    let state = project.state();
    let reads: Vec<(String, Result<Read>)> = services(&load(&state)?)
        .into_iter()
        .map(|service| {
            let read = read(project, &service);
            (service, read)
        })
        .collect();
    if reads.iter().all(|(_, read)| matches!(read, Ok((_, None)))) {
        let none = reads.iter().filter_map(|(service, read)| {
            let (branch, _) = read.as_ref().ok()?;
            Some(PullWait::none(service, branch))
        });
        waits.change(|waits| waits.set_pulls(none.collect()));
        return Ok(());
    }
    // Read the board again, with the lock, just before the write, as the commit check does.
    let (lines, notes, found) = change(&state, |board| {
        let mut lines = Vec::new();
        let mut notes = Vec::new();
        let mut found = Vec::new();
        for (service, read) in &reads {
            found.push(match read {
                Ok((branch, Some(pull))) => {
                    let (line, wait) = update(project, board, service, branch, pull);
                    lines.extend(line);
                    wait
                }
                Ok((branch, None)) => PullWait::none(service, branch),
                Err(error) => {
                    let cause = format!("{error:#}");
                    notes.extend(problem(board, service, &cause));
                    PullWait {
                        service: service.clone(),
                        problem: Some(cause),
                        ..PullWait::default()
                    }
                }
            });
        }
        Ok((lines, notes, found))
    })?;
    waits.change(|waits| waits.set_pulls(found));
    for note in notes {
        log::write(&state, &note);
    }
    for line in &lines {
        log::write(&state, &format!("pull request seen: {line}"));
    }
    Ok(())
}

/// True when `service` has a task with the status `status`.
pub fn has(state: &Path, service: &str, status: Status) -> Result<bool> {
    let board = load(state)?;
    Ok(board
        .items
        .iter()
        .any(|item| item.service == service && item.status == status))
}

/// The CLI of `service` took a ship dispatch: each `ship` task of the service gets the status `pr`.
pub fn shipped(state: &Path, service: &str) -> Result<()> {
    let ids = change(state, |board| {
        let mut ids = Vec::new();
        for item in &mut board.items {
            if item.service == service && item.status == Status::Ship {
                item.status = Status::Pr;
                item.updated = now();
                item.pull_problem = None;
                ids.push(item.id.clone());
            }
        }
        Ok(ids)
    })?;
    for id in ids {
        log::write(state, &format!("board: {id} {service} ship → pr"));
    }
    Ok(())
}

/// The branch that the `pr` tasks of `service` had at the last read of their pull request.
pub fn branch_of(state: &Path, service: &str) -> Result<Option<String>> {
    let mut board = load(state)?;
    Ok(tasks(&mut board, service).find_map(|item| item.pull.as_ref().map(|s| s.branch.clone())))
}

/// Write the read of `pull` into the `pr` tasks of `service` before a merge. The result is the time
/// of the first read of its head commit.
pub fn record(state: &Path, service: &str, branch: &str, pull: &PullRequest) -> Result<String> {
    change(state, |board| {
        let seen = seen(board, service, branch, pull);
        for item in tasks(board, service) {
            item.pull = Some(seen.clone());
        }
        Ok(seen.since)
    })
}

/// The loop merges the pull request of `service` now (`own`), so the board does not tell the
/// Architect that a person merged it. After a merge that failed, `own` is false.
pub fn own_merge(state: &Path, service: &str, own: bool) -> Result<()> {
    change(state, |board| {
        for seen in tasks(board, service).filter_map(|item| item.pull.as_mut()) {
            seen.told.retain(|event| *event != Event::Merged);
            if own {
                seen.told.push(Event::Merged);
            }
        }
        Ok(())
    })
}

/// The Architect did not get `event` of the head commit `head` of `service`: the next read of the pull
/// request gives the message again when it is true then.
pub fn forget(items: &mut [Item], service: &str, head: &str, event: Event) {
    let own = items.iter_mut().filter(|item| item.service == service);
    for seen in own.filter_map(|item| item.pull.as_mut()) {
        if seen.head == head {
            seen.told.retain(|told| *told != event);
        }
    }
}

/// The end of the `pr` tasks of `service`: `done` in the trunk flow, `integrated` in the integration
/// flow, with `note`. The result is the IDs and the new status.
pub fn finish(project: &Project, service: &str, note: &str) -> Result<(String, Status)> {
    let status = match project.config.git.flow {
        Flow::Trunk => Status::Done,
        Flow::Integration => Status::Integrated,
    };
    let state = project.state();
    let ids = change(&state, |board| {
        let mut ids = Vec::new();
        for item in tasks(board, service) {
            item.status = status;
            item.note = note.to_string();
            item.updated = now();
            ids.push(item.id.clone());
        }
        prune_done(&state, board)?;
        Ok(ids)
    })?;
    Ok((ids.join(", "), status))
}
