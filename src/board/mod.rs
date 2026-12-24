//! The board: the task list of the Architect, its commands and its pane
//! (`docs/scenarios/board.md`).
//!
//! The board is 1 JSON file in the state folder of the session (`.loopness/state/`, or the state of a
//! work). The Architect writes it with `loopness board`.
//! The board pane writes it too: a click on a close cell, and the commit check of a SHIP task.

pub mod frame;
pub mod git;
pub mod idle;
pub mod models;
pub mod pane;
pub mod pull;
pub mod version;
pub mod waits;

use crate::board::waits::CommitWait;
use crate::config::Config;
use crate::lockfile::LockFile;
use crate::messaging::{log, ship};
use crate::output::{columns, put, result};
use crate::process;
use crate::say;
use crate::session::{self, Project};
use crate::vcs;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The board file and its archive. Git ignores `state/`: a tracked board file makes a service
/// with the path `.` dirty, and the commit check needs a clean folder.
pub const FILE: &str = "board.json";
pub const ARCHIVE: &str = "board-archive.jsonl";
/// The done tasks that the board keeps. An older done task goes to the archive.
const DONE_KEPT: usize = 3;

/// The status of a task.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, clap::ValueEnum,
)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Done,
    Integrated,
    /// The pull request is open: only `loopness pr merge` ends the task.
    Pr,
    Ship,
    Build,
    Review,
    Fix,
    Planned,
    Blocked,
    You,
}

/// The color of a task: green = done, yellow = in work, red = not started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Green,
    Yellow,
    Red,
}

impl Status {
    pub fn name(self) -> &'static str {
        match self {
            Status::Done => "done",
            Status::Integrated => "integrated",
            Status::Pr => "pr",
            Status::Ship => "ship",
            Status::Build => "build",
            Status::Review => "review",
            Status::Fix => "fix",
            Status::Planned => "planned",
            Status::Blocked => "blocked",
            Status::You => "you",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Status::Done => "done",
            Status::Integrated => "integrated, not released",
            Status::Pr => "pull request",
            Status::Ship => "SHIP, commit",
            Status::Build => "in build",
            Status::Review => "in review",
            Status::Fix => "fix round",
            Status::Planned => "planned",
            Status::Blocked => "blocked",
            Status::You => "waits for you",
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            Status::Done => Tone::Green,
            Status::Integrated
            | Status::Pr
            | Status::Ship
            | Status::Build
            | Status::Review
            | Status::Fix => Tone::Yellow,
            Status::Planned | Status::Blocked | Status::You => Tone::Red,
        }
    }
}

/// The sections of the board from the top: what is done, then what is nearest to done.
pub const SECTIONS: [(&str, &[Status]); 6] = [
    ("DONE", &[Status::Done]),
    ("READY", &[Status::Integrated, Status::Pr, Status::Ship]),
    ("IN WORK", &[Status::Build, Status::Review, Status::Fix]),
    ("PLANNED", &[Status::Planned]),
    ("BLOCKED", &[Status::Blocked]),
    ("WAITS FOR YOU", &[Status::You]),
];

/// The board file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Board {
    /// The number of the next task.
    #[serde(default = "first")]
    pub next: u32,
    #[serde(default)]
    pub items: Vec<Item>,
}

fn first() -> u32 {
    1
}

impl Default for Board {
    fn default() -> Board {
        Board {
            next: 1,
            items: Vec::new(),
        }
    }
}

/// A task of the board.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub service: String,
    pub title: String,
    #[serde(default)]
    pub desc: String,
    pub status: Status,
    #[serde(default)]
    pub bundle: String,
    #[serde(default)]
    pub note: String,
    pub created: String,
    pub updated: String,
    /// The HEAD of the service folder at the status `ship`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ship_sha: Option<String>,
    /// The time of the status `ship`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ship_at: Option<String>,
    /// The folder had uncommitted files at the status `ship`: the work was not in `ship_sha`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ship_open: bool,
    /// The cause when the commit check cannot read the folder. The loop log gets it 1 time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit_problem: Option<String>,
    /// The pull request of the task, and what the board told about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull: Option<pull::Seen>,
    /// The cause when the board cannot read the pull request. The loop log gets it 1 time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull_problem: Option<String>,
}

/// The time now in UTC, ISO 8601.
fn now() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|time| time.as_secs())
        .unwrap_or(0);
    log::utc_stamp(seconds)
}

pub fn path(state: &Path) -> PathBuf {
    state.join(FILE)
}

/// The board of the project. A project with no board file has an empty board.
pub fn load(state: &Path) -> Result<Board> {
    let file = path(state);
    let text = match fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Board::default());
        }
        Err(error) => bail!("cannot read {}: {error}", file.display()),
    };
    serde_json::from_str(&text)
        .with_context(|| format!("{} is not a valid board file", file.display()))
}

/// Write the board with a temporary file and a rename, so a reader never gets half a file.
pub fn save(state: &Path, board: &Board) -> Result<()> {
    let file = path(state);
    let folder = file.parent().context("the board file has a folder")?;
    fs::create_dir_all(folder).with_context(|| format!("cannot make {}", folder.display()))?;
    let temporary = folder.join(format!(".board-{}.tmp", std::process::id()));
    let mut text = serde_json::to_string_pretty(board)?;
    text.push('\n');
    fs::write(&temporary, text).with_context(|| format!("cannot write {}", temporary.display()))?;
    fs::rename(&temporary, &file).with_context(|| format!("cannot write {}", file.display()))
}

/// The lock of the board file: the commands and the board pane change the board 1 at a time.
const LOCK_FILE: &str = "board.lock";
const LOCK_WAIT: Duration = Duration::from_secs(10);
/// A lock this old is from a command that stopped: a change takes less than 1 second.
const STALE_LOCK: Duration = Duration::from_secs(30);

/// Read the board of the session with the state folder `state`, change it with `apply`, and write
/// it, with the lock.
fn change<T>(state: &Path, apply: impl FnOnce(&mut Board) -> Result<T>) -> Result<T> {
    let _lock = LockFile::take(
        &state.join(LOCK_FILE),
        LOCK_WAIT,
        STALE_LOCK,
        "a different change of the board",
    )?;
    let mut board = load(state)?;
    let result = apply(&mut board)?;
    save(state, &board)?;
    Ok(result)
}

/// Add the tasks to the archive: 1 JSON line for each task.
fn archive(state: &Path, items: &[Item]) -> Result<()> {
    if items.is_empty() {
        return Ok(());
    }
    let file = state.join(ARCHIVE);
    let mut text = String::new();
    for item in items {
        text.push_str(&serde_json::to_string(item)?);
        text.push('\n');
    }
    let mut handle = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file)
        .with_context(|| format!("cannot write {}", file.display()))?;
    handle.write_all(text.as_bytes())?;
    Ok(())
}

/// Keep the `DONE_KEPT` newest done tasks, and move the older ones to the archive. The result is
/// the number of tasks that moved.
fn prune_done(state: &Path, board: &mut Board) -> Result<usize> {
    let mut done: Vec<&Item> = board
        .items
        .iter()
        .filter(|item| item.status == Status::Done)
        .collect();
    // The time has whole seconds: in the same second, the task with the higher number is newer.
    done.sort_by(|a, b| (&b.updated, number(&b.id)).cmp(&(&a.updated, number(&a.id))));
    let old: Vec<String> = done
        .iter()
        .skip(DONE_KEPT)
        .map(|item| item.id.clone())
        .collect();
    if old.is_empty() {
        return Ok(0);
    }
    let (gone, kept): (Vec<Item>, Vec<Item>) = std::mem::take(&mut board.items)
        .into_iter()
        .partition(|item| old.contains(&item.id));
    board.items = kept;
    archive(state, &gone)?;
    Ok(gone.len())
}

/// The number of a task ID: 12 for `B12`.
fn number(id: &str) -> u32 {
    id.trim_start_matches('B').parse().unwrap_or(0)
}

/// The project of `cwd`, in its main session or in a work.
fn project(cwd: &Path) -> Result<Project> {
    session::project_here(cwd)
}

/// The index of the task `id` (no case difference), or an error with the IDs of the board.
fn find(board: &Board, id: &str) -> Result<usize> {
    let wanted = id.trim().to_uppercase();
    match board.items.iter().position(|item| item.id == wanted) {
        Some(index) => Ok(index),
        None => {
            let ids: Vec<&str> = board.items.iter().map(|item| item.id.as_str()).collect();
            bail!(
                "no task `{id}` on the board. The tasks: {}",
                if ids.is_empty() {
                    "none".to_string()
                } else {
                    ids.join(", ")
                }
            )
        }
    }
}

/// The service `name` of the config, or an error with the services.
fn check_service(config: &Config, name: &str) -> Result<()> {
    if config.service(name).is_none() {
        let names: Vec<&str> = config.services.iter().map(|s| s.name.as_str()).collect();
        bail!(
            "no service `{name}`. The services: {}",
            if names.is_empty() {
                "none".to_string()
            } else {
                names.join(", ")
            }
        );
    }
    Ok(())
}

/// Record the HEAD of the service folder (in the code root of the session) at the status `ship`: a
/// different HEAD later, with a clean folder, is the commit of the work.
fn record_ship(project: &Project, item: &mut Item) {
    let head = project
        .config
        .service(&item.service)
        .and_then(|service| project.service_folder(service).ok())
        .and_then(|folder| vcs::git::output(&folder, &["rev-parse", "HEAD"]))
        .map(|text| text.trim().to_string())
        .filter(|head| !head.is_empty());
    item.ship_open = project
        .config
        .service(&item.service)
        .and_then(|service| {
            vcs::git::uncommitted(&project.code_root(), &project.config.services, service)
        })
        .is_some_and(|count| count > 0);
    item.ship_sha = head;
    item.ship_at = Some(now());
    item.commit_problem = None;
}

/// The values of a new task.
pub struct NewItem<'a> {
    pub service: &'a str,
    pub title: &'a str,
    pub desc: Option<&'a str>,
    pub status: Status,
    pub bundle: Option<&'a str>,
    pub note: Option<&'a str>,
}

/// `loopness board add`: the result is the ID of the new task.
pub fn add(cwd: &Path, new: &NewItem) -> Result<()> {
    let project = project(cwd)?;
    let (state, config) = (project.state(), &project.config);
    check_service(config, new.service)?;
    if new.status == Status::Pr {
        bail!(ship::ONLY_FROM_SHIP);
    }
    let item = change(&state, |board| {
        let stamp = now();
        let mut item = Item {
            id: format!("B{}", board.next),
            service: new.service.to_string(),
            title: new.title.to_string(),
            desc: new.desc.unwrap_or_default().to_string(),
            status: new.status,
            bundle: new.bundle.unwrap_or_default().to_string(),
            note: new.note.unwrap_or_default().to_string(),
            created: stamp.clone(),
            updated: stamp,
            ship_sha: None,
            ship_at: None,
            ship_open: false,
            commit_problem: None,
            pull: None,
            pull_problem: None,
        };
        if item.status == Status::Ship {
            record_ship(&project, &mut item);
        }
        board.next += 1;
        board.items.push(item.clone());
        prune_done(&state, board)?;
        Ok(item)
    })?;
    log::write(
        &state,
        &format!(
            "board: {} {} added ({}): {}",
            item.id,
            item.service,
            item.status.name(),
            item.title
        ),
    );
    result("ok", &item.id);
    Ok(())
}

/// `loopness board set ID STATUS [-n NOTE]`.
pub fn set(cwd: &Path, id: &str, status: Status, note: Option<&str>) -> Result<()> {
    let project = project(cwd)?;
    let state = project.state();
    let (id, service, before, moved) = change(&state, |board| {
        let index = find(board, id)?;
        let item = &mut board.items[index];
        let before = item.status;
        if status == Status::Pr {
            ship::check_pr(&project, item)?;
            item.pull_problem = None;
        }
        item.status = status;
        if let Some(note) = note {
            item.note = note.to_string();
        }
        item.updated = now();
        // Only a new `ship` records the HEAD: a commit after the first `ship` stays new.
        if status == Status::Ship && before != Status::Ship {
            record_ship(&project, item);
        }
        let (id, service) = (item.id.clone(), item.service.clone());
        Ok((id, service, before, prune_done(&state, board)?))
    })?;
    if before != status {
        log::write(
            &state,
            &format!(
                "board: {id} {service} {} → {}",
                before.name(),
                status.name()
            ),
        );
    }
    let note = match moved {
        0 => String::new(),
        1 => " (1 old done task moved to the archive)".to_string(),
        count => format!(" ({count} old done tasks moved to the archive)"),
    };
    result("ok", &format!("{id} {}{note}", status.name()));
    Ok(())
}

/// The changes of `loopness board edit`.
#[derive(Default)]
pub struct Changes<'a> {
    pub title: Option<&'a str>,
    pub desc: Option<&'a str>,
    pub service: Option<&'a str>,
    pub bundle: Option<&'a str>,
    pub note: Option<&'a str>,
}

/// `loopness board edit ID`: change only the given fields.
pub fn edit(cwd: &Path, id: &str, changes: &Changes) -> Result<()> {
    let project = project(cwd)?;
    let (state, config) = (project.state(), &project.config);
    if let Some(service) = changes.service {
        check_service(config, service)?;
    }
    let id = change(&state, |board| {
        let index = find(board, id)?;
        let item = &mut board.items[index];
        let service = item.service.clone();
        for (field, value) in [
            (&mut item.title, changes.title),
            (&mut item.desc, changes.desc),
            (&mut item.service, changes.service),
            (&mut item.bundle, changes.bundle),
            (&mut item.note, changes.note),
        ] {
            if let Some(value) = value {
                *field = value.to_string();
            }
        }
        item.updated = now();
        // A SHIP task of a different service: the HEAD of the new service folder.
        if item.status == Status::Ship && item.service != service {
            record_ship(&project, item);
        }
        Ok(item.id.clone())
    })?;
    result("ok", &format!("{id} changed"));
    Ok(())
}

/// `loopness board rm ID`.
pub fn remove(cwd: &Path, id: &str) -> Result<()> {
    let state = project(cwd)?.state();
    let id = remove_item(&state, id)?;
    result("ok", &format!("{id} removed"));
    Ok(())
}

/// Remove the task `id` from the board of the session with the state folder `state`. The result is
/// its ID.
pub fn remove_item(state: &Path, id: &str) -> Result<String> {
    let id = change(state, |board| {
        let index = find(board, id)?;
        Ok(board.items.remove(index).id)
    })?;
    log::write(state, &format!("board: {id} removed"));
    Ok(id)
}

/// `loopness board clear`.
pub fn clear(cwd: &Path) -> Result<()> {
    let state = project(cwd)?.state();
    let count = clear_root(&state)?;
    result(
        "ok",
        &format!(
            "The board is clear: {} moved to {}.",
            tasks(count),
            state.join(ARCHIVE).display()
        ),
    );
    Ok(())
}

/// Move each task of the board of the session with the state folder `state` to the archive. The
/// next ID stays, so a new task does not get the ID of a task in the archive. The result is the
/// number of tasks.
pub fn clear_root(state: &Path) -> Result<usize> {
    let items = change(state, |board| {
        let items = std::mem::take(&mut board.items);
        archive(state, &items)?;
        Ok(items)
    })?;
    log::write(
        state,
        &format!(
            "board: cleared: {} moved to the archive",
            tasks(items.len())
        ),
    );
    Ok(items.len())
}

fn tasks(count: usize) -> String {
    if count == 1 {
        "1 task".to_string()
    } else {
        format!("{count} tasks")
    }
}

/// `loopness board list [--json]`.
pub fn list(cwd: &Path, json: bool) -> Result<()> {
    let board = load(&project(cwd)?.state())?;
    if json {
        put(&serde_json::to_string_pretty(&board)?);
        return Ok(());
    }
    let clock = log::local_time(log::parse_stamp(&now()).unwrap_or(0), log::local_offset());
    let options = frame::Tasks {
        width: columns(100),
        color: false,
        done: true,
        head: Some(&clock[11..16]),
        closes: false,
    };
    for line in frame::tasks(&board, &[], &options).0 {
        say!("{line}");
    }
    Ok(())
}

/// `loopness board check`: the commit check of the SHIP tasks now.
pub fn check(cwd: &Path) -> Result<()> {
    let done = commits(&project(cwd)?)?.done;
    match done.len() {
        0 => result("note", "No SHIP task has a new commit."),
        _ => {
            for commit in done {
                result(
                    "ok",
                    &format!(
                        "{}: {} committed {} {}",
                        commit.id, commit.service, commit.short, commit.subject
                    ),
                );
            }
        }
    }
    Ok(())
}

/// A SHIP task whose service folder has its commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub id: String,
    pub service: String,
    pub short: String,
    pub subject: String,
}

/// What the check sees in the folder of a SHIP task.
enum Seen {
    Commit(Commit),
    /// No new commit, and the number of the uncommitted files.
    Nothing(usize),
    Problem(String),
}

fn look(project: &Project, item: &Item) -> Seen {
    let (code, config) = (&project.code_root(), &project.config);
    let Some(service) = config.service(&item.service) else {
        return Seen::Problem(format!("the project has no service {}", item.service));
    };
    let Ok(folder) = project.service_folder(service) else {
        return Seen::Problem(format!("the work has no worktree of {}", item.service));
    };
    if !folder.is_dir() {
        return Seen::Problem(format!("the folder of {} does not exist", item.service));
    }
    let dirty = vcs::git::uncommitted(code, &config.services, service);
    let head = vcs::git::output(&folder, &["rev-parse", "HEAD"]).map(|t| t.trim().to_string());
    let (Some(dirty), Some(head)) = (dirty, head) else {
        return Seen::Problem(format!("git failed in {}", folder.display()));
    };
    if dirty > 0 {
        return Seen::Nothing(dirty);
    }
    match &item.ship_sha {
        Some(recorded) if *recorded == head => return Seen::Nothing(0),
        Some(_) => {}
        // The folder had no commit at the status `ship`: a commit after that time counts.
        None => {
            let committed = vcs::git::output(&folder, &["log", "-1", "--format=%ct"])
                .and_then(|text| text.trim().parse::<i64>().ok());
            let shipped = item.ship_at.as_deref().and_then(log::parse_stamp);
            match (committed, shipped) {
                (Some(committed), Some(shipped)) if committed > shipped => {}
                _ => return Seen::Nothing(0),
            }
        }
    }
    let subject = vcs::git::output(&folder, &["log", "-1", "--format=%s"]).unwrap_or_default();
    Seen::Commit(Commit {
        id: item.id.clone(),
        service: item.service.clone(),
        short: head.chars().take(7).collect(),
        subject: subject.trim().to_string(),
    })
}

/// The result of 1 round of the commit check.
pub struct Round {
    /// The commits of the tasks that are done now.
    pub done: Vec<Commit>,
    /// What the check saw in the folder of each service whose commit is not there yet.
    pub waits: Vec<CommitWait>,
}

/// The look at the folder of `service` for the section `WAITS`. None: the commit is there.
fn commit_wait(service: &str, seen: &Seen) -> Option<CommitWait> {
    let (files, problem) = match seen {
        Seen::Commit(_) => return None,
        Seen::Nothing(files) => (*files, None),
        Seen::Problem(cause) => (0, Some(cause.clone())),
    };
    Some(CommitWait {
        service: service.to_string(),
        read: now(),
        files,
        problem,
    })
}

/// 1 round of the commit check. The task of each commit goes to `done`, and the loop log gets 1
/// line. The Architect gets 1 message with 1 `COMMITTED` line for each commit: 2 sends at the same
/// time can lose 1 (S11b). A folder that the check cannot read gets 1 loop log line, 1 time. The
/// result is the commits, and the folders that still wait for one.
pub fn commits(project: &Project) -> Result<Round> {
    let state = project.state();
    let board = load(&state)?;
    let (mut seen, mut waits) = (Vec::new(), Vec::new());
    for item in board.items.iter().filter(|i| i.status == Status::Ship) {
        let look = look(project, item);
        waits.extend(commit_wait(&item.service, &look));
        seen.push((item.id.clone(), look));
    }
    if seen
        .iter()
        .all(|(_, seen)| matches!(seen, Seen::Nothing(_)))
    {
        let done = Vec::new();
        return Ok(Round { done, waits });
    }
    // Read the board again, with the lock, just before the write: the Architect, a click or a
    // second check can change it at the same time. A task that is not `ship` now does not change.
    let (done, notes) = change(&state, |board| {
        let stamp = now();
        let mut done = Vec::new();
        let mut notes = Vec::new();
        for (id, seen) in seen {
            let Some(item) = board
                .items
                .iter_mut()
                .find(|item| item.id == id && item.status == Status::Ship)
            else {
                continue;
            };
            match seen {
                Seen::Commit(commit) => {
                    item.status = Status::Done;
                    item.note = format!("committed {} {}", commit.short, commit.subject)
                        .trim()
                        .to_string();
                    item.updated = stamp.clone();
                    item.commit_problem = None;
                    done.push(commit);
                }
                Seen::Problem(cause) if item.commit_problem.is_none() => {
                    notes.push(format!("commit check: item {id}: {cause}"));
                    item.commit_problem = Some(cause);
                }
                Seen::Problem(_) | Seen::Nothing(_) => {}
            }
        }
        prune_done(&state, board)?;
        Ok((done, notes))
    })?;
    for note in notes {
        log::write(&state, &note);
    }
    let mut lines = Vec::new();
    for commit in &done {
        log::write(
            &state,
            &format!(
                "commit seen: {} {}, item {} done",
                commit.service, commit.short, commit.id
            ),
        );
        lines.push(format!(
            "COMMITTED {}: {} {}. Board item {} is done.",
            commit.service, commit.short, commit.subject, commit.id
        ));
    }
    if !lines.is_empty()
        && let Err(error) = tell_architect(project, &lines.join("\n"))
    {
        log::write(
            &state,
            &format!("commit seen: the COMMITTED message did not start: {error:#}"),
        );
    }
    Ok(Round { done, waits })
}

/// Send `text` to the Architect in the background: `send` waits for the pane, and the board does
/// not wait for it.
fn tell_architect(project: &Project, text: &str) -> Result<()> {
    let program = std::env::current_exe().context("cannot find the loopness program")?;
    // The work of the task: the check can get it from its folder, and `send` runs in the root.
    let mut command = std::process::Command::new(program);
    command
        .args(["send", "architect", text])
        .current_dir(&project.root)
        .env(
            session::work::ENV,
            project.work.as_deref().unwrap_or_default(),
        )
        .env(crate::agentcli::ENV_AGENT, "board")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    let mut child = process::start(&mut command).context("cannot start loopness")?;
    // The board pane runs for days: a thread collects the end of the process, so no zombie stays.
    std::thread::spawn(move || child.wait());
    Ok(())
}
