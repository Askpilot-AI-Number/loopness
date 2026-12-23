//! The workspace of a session: its state in `workspace.json` of the state folder of the session,
//! and the watcher that keeps the file current (`docs/scenarios/workspace.md`).
//!
//! The workspace has no secret: only names, paths, sizes, options of loopness and session IDs.

use crate::agentcli::{AGENT, CLI, CLI_SESSION, MODEL, STATE, TITLE, is_cli_session};
use crate::catalog::{self, Clis};
use crate::config;
use crate::mux::{Mux, PaneId, PaneInfo, PaneOption, Scope, Tmux};
use crate::session::grid::{self, Cell};
use crate::session::panes::{self, HEIGHT};
use crate::session::reviewer::{
    self, CAUSE, COMPLETE, CONTINUE, FOLDER, LEAD, MODE, OPENED, PART, REVIEW, SCHEDULED,
};
use crate::session::{BOARD, BOX, Project, layout};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The file of the workspace in the state folder of the session.
pub const FILE: &str = "workspace.json";
/// The name of a workspace that loopness cannot read, in the same folder.
const UNREADABLE: &str = "workspace.unreadable.json";
/// The lock of a write of the watcher and of a stop, in the same folder. The system releases it when
/// its process ends.
const LOCK: &str = "workspace.lock";
/// The longest wait for the lock.
const LOCK_LIMIT: Duration = Duration::from_secs(2);
/// The version of the format of the file.
pub const VERSION: u64 = 1;
/// The seconds between 2 snapshots of the watcher. A test gives a shorter time with the variable
/// `LOOPNESS_WORKSPACE_PERIOD`.
const PERIOD: f64 = 2.0;
const ENV_PERIOD: &str = "LOOPNESS_WORKSPACE_PERIOD";
/// The session option of a session whose start is complete: each pane is open and has its place. The
/// watcher starts before that, and a workspace of that time would lose panes at the next restore. So
/// the watcher and a stop write no workspace before.
const READY: &str = "@loopness-ready";
/// The time that the watcher waits for `READY`: a start that stops early does not set it. Then the
/// watcher sets it.
const READY_LIMIT: Duration = Duration::from_secs(5);
/// The pane option of an agent that worked at the stop, until the Architect gets the message
/// `RESTORED`: a stop before the message does not lose the agent.
pub const WORKED: &str = "@loopness-worked";
/// The most columns and rows of a cell of the layout: the limit of a tmux window (tmux 3.7c).
const CELL_MAX: usize = 10_000;
/// The options of `list-panes` for a snapshot: the kind of the pane, its CLI and its session ID,
/// the focus, then the other options that the workspace keeps.
const QUERY: [&str; 21] = [
    AGENT,
    BOARD,
    BOX,
    LEAD,
    REVIEW,
    CLI,
    CLI_SESSION,
    "pane_active",
    TITLE,
    STATE,
    MODEL,
    HEIGHT,
    WORKED,
    OPENED,
    COMPLETE,
    SCHEDULED,
    PART,
    MODE,
    CAUSE,
    FOLDER,
    CONTINUE,
];
/// The place of `PART` in `QUERY`.
const PART_AT: usize = 16;
/// The pane options that the workspace keeps, each with its place in `QUERY`.
const OPTIONS: [(&str, usize); 15] = [
    (LEAD, 3),
    (REVIEW, 4),
    (TITLE, 8),
    (STATE, 9),
    (MODEL, 10),
    (HEIGHT, 11),
    (WORKED, 12),
    (OPENED, 13),
    (COMPLETE, 14),
    (SCHEDULED, 15),
    (PART, PART_AT),
    (MODE, 17),
    (CAUSE, 18),
    (FOLDER, 19),
    (CONTINUE, 20),
];

/// The state of a session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workspace {
    pub version: u64,
    #[serde(default)]
    pub panes: Vec<Pane>,
    /// The layout tree of the window of the agents, as `grid.json` has it.
    pub layout: Cell,
    /// The pane that fills the window.
    #[serde(default)]
    pub zoom: Option<String>,
    /// The pane with the focus.
    #[serde(default)]
    pub focus: Option<String>,
}

/// A pane of the session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pane {
    /// The agent of the pane, or `@board` for the board.
    pub name: String,
    pub kind: Kind,
    pub window: Window,
    /// The CLI of the pane: the CLI of its session ID.
    #[serde(default)]
    pub cli: String,
    /// The model and the effort of the next start: the config has them.
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub effort: String,
    #[serde(default)]
    pub folder: String,
    /// The ID of the CLI session, when the CLI gave one.
    #[serde(
        default,
        deserialize_with = "cli_session",
        skip_serializing_if = "Option::is_none"
    )]
    pub session: Option<String>,
    /// The pane options of loopness that have a value.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<String, String>,
}

/// The session ID of a pane in the file. A person can change the file, and the ID is an argument of
/// the CLI: a value that is not a session ID is no ID.
fn cli_session<'de, D: Deserializer<'de>>(value: D) -> Result<Option<String>, D::Error> {
    let id = Value::deserialize(value)?;
    Ok(id
        .as_str()
        .filter(|id| is_cli_session(id))
        .map(str::to_string))
}

impl Workspace {
    /// The agents that worked at the stop, also the leads and the parts of the reviewers. A part has
    /// the name `<reviewer>/<part>`.
    pub fn worked(&self) -> Vec<String> {
        self.panes
            .iter()
            .filter(|pane| pane.worked())
            .map(|pane| match pane.kind {
                Kind::Part => format!("{}/{}", pane.option(LEAD), pane.option(PART)),
                _ => pane.name.clone(),
            })
            .collect()
    }
}

impl Pane {
    /// True when the agent worked at the stop, or when the Architect did not get the message about
    /// it after the restore before.
    pub fn worked(&self) -> bool {
        self.option(STATE) == "busy" || self.option(WORKED) == "1"
    }

    /// The value of the pane option `name`, or an empty text.
    pub fn option(&self, name: &str) -> &str {
        self.options.get(name).map_or("", String::as_str)
    }

    /// The key of the runtime of the pane in the config: a lead has the runtime of `codereview`, and
    /// a part the runtime of its key.
    pub fn key(&self) -> String {
        key_of(self.kind, &self.name, self.option(PART))
    }

    /// The agent whose folder the pane has: a lead and a part work in the folder of `codereview`.
    pub fn agent(&self) -> &str {
        agent_of(self.kind, &self.name)
    }

    /// The pane with a name and option values that a terminal and a prompt can show: the name keeps
    /// the characters of a pane name, and `-` replaces each other character. An option of a review
    /// stays only on its kind of pane.
    fn plain(mut self) -> Pane {
        let name = |c: char| c.is_ascii_alphanumeric() || "@-_.".contains(c);
        self.name = self
            .name
            .chars()
            .map(|c| if name(c) { c } else { '-' })
            .collect();
        let kind = self.kind;
        self.options.retain(|name, _| belongs(name, kind));
        for value in self.options.values_mut() {
            value.retain(|c| !c.is_control());
        }
        self
    }
}

/// True when a pane of the kind `kind` can have the pane option `option`.
fn belongs(option: &str, kind: Kind) -> bool {
    match option {
        REVIEW | OPENED | COMPLETE | SCHEDULED | MODE | CAUSE | FOLDER => kind == Kind::Lead,
        PART | LEAD | CONTINUE => kind == Kind::Part,
        _ => true,
    }
}

/// The kind of a pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Agent,
    Board,
    /// The review box of a reviewer.
    Box,
    /// The lead of a reviewer, in a hidden window.
    Lead,
    /// A part of a review, in a hidden window.
    Part,
}

/// The window of a pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Window {
    Agents,
    Hidden,
}

/// The result of a read of the workspace file.
#[derive(Debug)]
pub enum Loaded {
    None,
    Ready(Workspace),
    /// The file exists, and loopness cannot read it: the cause.
    Unreadable(String),
}

/// The workspace file of the session.
pub fn path(project: &Project) -> PathBuf {
    project.state().join(FILE)
}

/// The kind of a pane from the first 5 options of `QUERY`. None: the pane is not of loopness.
fn kind_of(options: &[String]) -> Option<Kind> {
    if options[1] == "1" {
        Some(Kind::Board)
    } else if options[0].is_empty() {
        None
    } else if options[2] == "1" {
        Some(Kind::Box)
    } else if !options[3].is_empty() {
        Some(Kind::Part)
    } else if !options[4].is_empty() {
        Some(Kind::Lead)
    } else {
        Some(Kind::Agent)
    }
}

/// The key of the runtime of a pane of the kind `kind` (`Pane::key`).
fn key_of(kind: Kind, name: &str, part: &str) -> String {
    match kind {
        Kind::Lead => "codereview".to_string(),
        Kind::Part => format!("{}{part}", config::PART_KEY),
        _ => name.to_string(),
    }
}

/// The agent whose folder a pane of the kind `kind` has (`Pane::agent`).
fn agent_of(kind: Kind, name: &str) -> &str {
    match kind {
        Kind::Lead | Kind::Part => "codereview",
        _ => name,
    }
}

/// The name of a pane of the snapshot: its agent, or `@board`.
fn name_of(pane: &PaneInfo) -> String {
    if pane.options[1] == "1" {
        grid::BOARD_NAME.to_string()
    } else {
        pane.options[0].clone()
    }
}

/// The workspace pane of a pane of the session. `window` is the window of the agents.
fn pane_of(info: &PaneInfo, window: &str, project: &Project, clis: &Clis) -> Option<Pane> {
    let kind = kind_of(&info.options)?;
    let name = name_of(info);
    let key = key_of(kind, &name, &info.options[PART_AT]);
    // The board and a review box have no AI agent CLI: no model and no effort.
    let (model, effort) = match project.config.runtime(&key, clis) {
        Ok(runtime) => (runtime.model, runtime.effort),
        Err(_) => Default::default(),
    };
    let folder = match kind {
        Kind::Board | Kind::Box => Some(project.root.clone()),
        _ => project.folder(agent_of(kind, &name)),
    };
    let options = OPTIONS
        .iter()
        .map(|(option, at)| (option.to_string(), info.options[*at].clone()))
        .filter(|(_, value)| !value.is_empty())
        .collect();
    Some(Pane {
        name,
        kind,
        window: if info.window == window {
            Window::Agents
        } else {
            Window::Hidden
        },
        cli: info.options[5].clone(),
        model,
        effort,
        folder: folder
            .map(|path| path.display().to_string())
            .unwrap_or_default(),
        session: Some(info.options[6].clone()).filter(|id| !id.is_empty()),
        options,
    })
}

/// The workspace of the session that runs now.
pub fn snapshot(tmux: &Tmux, project: &Project, clis: &Clis) -> Result<Workspace> {
    let session = project.session();
    let all = tmux.panes(session, &QUERY)?;
    let Some(window) = all
        .iter()
        .find(|pane| !pane.options[0].is_empty())
        .map(|pane| pane.window.clone())
    else {
        bail!("the session {session} has no agent pane");
    };
    let panes = all
        .iter()
        .filter_map(|info| pane_of(info, &window, project, clis))
        .collect();
    let in_window: Vec<&PaneInfo> = all.iter().filter(|pane| pane.window == window).collect();
    let names: BTreeMap<u32, String> = in_window
        .iter()
        .map(|pane| (panes::number(&pane.id), name_of(pane)))
        .collect();
    let (text, _, _) = tmux.layout(&window)?;
    let layout = grid::cell_of(&layout::parse(&text)?, &names)?;
    let focus = in_window
        .iter()
        .find(|pane| pane.options[7] == "1")
        .map(|pane| name_of(pane));
    let zoomed = tmux.display(&window, "#{window_zoomed_flag}")? == "1";
    Ok(Workspace {
        version: VERSION,
        panes,
        layout,
        zoom: focus.clone().filter(|_| zoomed),
        focus,
    })
}

/// The text of the file of `workspace`.
fn text_of(workspace: &Workspace) -> Result<String> {
    let mut text = serde_json::to_string_pretty(workspace)?;
    text.push('\n');
    Ok(text)
}

/// Write `text` as the workspace file of the session: a temporary file, then a rename, so a reader
/// never gets a part of a file.
fn write(project: &Project, text: &str) -> Result<()> {
    let folder = project.state();
    fs::create_dir_all(&folder).context("cannot make the state folder")?;
    // Each process has its own temporary file: the watcher and a stop can write at the same time.
    let temporary = folder.join(format!("{FILE}.{}.tmp", std::process::id()));
    fs::write(&temporary, text).context("cannot write the workspace file")?;
    fs::rename(&temporary, path(project)).context("cannot replace the workspace file")
}

/// Take the lock of the workspace in the state folder `state`. An error when an other process has it
/// for longer than `LOCK_LIMIT`.
pub fn lock(state: &Path) -> Result<File> {
    fs::create_dir_all(state).context("cannot make the state folder")?;
    let file = File::create(state.join(LOCK)).context("cannot make the lock of the workspace")?;
    let start = Instant::now();
    while file.try_lock().is_err() {
        if LOCK_LIMIT.checked_sub(start.elapsed()).is_none() {
            bail!("an other process has the lock of the workspace");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(file)
}

/// Write the workspace of the session that stops now. The workspace of a start that is not complete
/// stays as it was. The caller has the lock until the session ended.
pub fn save(tmux: &Tmux, project: &Project) -> Result<()> {
    if !is_ready(tmux, project.session()) {
        return Ok(());
    }
    let clis = catalog::clis()?;
    write(project, &text_of(&snapshot(tmux, project, &clis)?)?)
}

/// `save` for the project at `root`, in its main session or in the work `work`.
pub fn save_at(tmux: &Tmux, root: &Path, work: Option<String>) -> Result<()> {
    let config = config::load(root)?;
    save(tmux, &Project::new(root.to_path_buf(), config, work))
}

/// The cell with sizes that a window can have.
fn limited(mut cell: Cell) -> Cell {
    cell.w = cell.w.min(CELL_MAX);
    cell.h = cell.h.min(CELL_MAX);
    cell.cells = cell.cells.into_iter().map(limited).collect();
    cell
}

/// The workspace in the text of a workspace file, or the cause for a person.
pub fn parse(text: &str) -> Result<Workspace, String> {
    let value: Value =
        serde_json::from_str(text).map_err(|_| "the file is not valid JSON".to_string())?;
    match value.get("version").and_then(Value::as_u64) {
        Some(VERSION) => {}
        Some(version) => return Err(format!("the version {version} is not known")),
        None => return Err("the file has no version".to_string()),
    }
    let mut workspace: Workspace =
        serde_json::from_value(value).map_err(|_| "the file is not a workspace".to_string())?;
    workspace.panes = workspace.panes.into_iter().map(Pane::plain).collect();
    workspace.layout = limited(workspace.layout);
    Ok(workspace)
}

/// Read the workspace file of the session.
pub fn load(project: &Project) -> Loaded {
    let path = path(project);
    if !path.is_file() {
        return Loaded::None;
    }
    let text = fs::read_to_string(&path).map_err(|_| "cannot read the file".to_string());
    match text.and_then(|text| parse(&text)) {
        Ok(workspace) => Loaded::Ready(workspace),
        Err(cause) => Loaded::Unreadable(cause),
    }
}

/// Keep the workspace file that loopness cannot read: it gets the name `workspace.unreadable.json`.
/// The result is its new path.
pub fn keep(project: &Project) -> Result<PathBuf> {
    let kept = project.state().join(UNREADABLE);
    fs::rename(path(project), &kept).context("cannot rename the workspace file")?;
    Ok(kept)
}

/// Remove the workspace file of the session, if it exists.
pub fn forget(project: &Project) -> Result<()> {
    let path = path(project);
    if path.is_file() {
        fs::remove_file(&path).context("cannot remove the workspace file")?;
    }
    Ok(())
}

/// Remove the mark `WORKED` of each pane in the session of the pane `pane`.
pub fn clear_worked(tmux: &Tmux, pane: &str) -> Result<()> {
    let session = tmux.display(pane, "#{session_name}")?;
    for pane in tmux.panes(&session, &[WORKED])? {
        clear(tmux, &pane.id, WORKED)?;
    }
    Ok(())
}

/// Remove the value of the pane option `option`.
pub fn clear(tmux: &Tmux, pane: &PaneId, option: &'static str) -> Result<()> {
    tmux.update_pane_options(pane, &[PaneOption::Unset(option)])
}

/// The PID of the tmux server and the ID of the tmux session `session` (`4711 $3`). A new session
/// with the same name has a new ID, but a new server starts its IDs at `$0` again. None with no such
/// session: tmux 3.7c then gives an empty text and exit 0.
pub(crate) fn session_id(tmux: &Tmux, session: &str) -> Option<String> {
    tmux.display(
        &format!("={session}:"),
        "#{?session_id,#{pid} #{session_id},}",
    )
    .ok()
    .filter(|id| !id.is_empty())
}

/// Mark the session of `project`: its start is complete, so its watcher can write the workspace.
pub fn set_ready(tmux: &Tmux, project: &Project) -> Result<()> {
    tmux.set_option(Scope::Session(project.session()), READY, "1")
}

/// True when the start of the tmux session `session` is complete.
fn is_ready(tmux: &Tmux, session: &str) -> bool {
    tmux.display(&format!("={session}:"), &format!("#{{{READY}}}"))
        .is_ok_and(|value| value == "1")
}

/// Write the workspace of the session `id` ([`session_id`]) when its text is not `last`. The result
/// is the new text.
fn refresh(
    tmux: &Tmux,
    id: &str,
    root: &Path,
    work: Option<&str>,
    clis: &Clis,
    last: &str,
) -> Result<String> {
    let work = work.map(str::to_string);
    let project = Project::new(root.to_path_buf(), config::load(root)?, work);
    let text = text_of(&snapshot(tmux, &project, clis)?)?;
    if text != last {
        let _lock = lock(&project.state())?;
        // A stop can come after the snapshot: its save is the last write.
        if session_id(tmux, project.session()).as_deref() == Some(id) {
            write(&project, &text)?;
        }
    }
    Ok(text)
}

/// The hidden command `workspace-watch`: write the workspace of the session of the project at
/// `root` (and of the work `work`) when it changed. It ends when the session ends.
pub fn watch(root: &Path, work: Option<&str>) -> Result<()> {
    let tmux = Tmux::loopness();
    let clis = catalog::clis()?;
    let project = Project::new(
        root.to_path_buf(),
        config::load(root)?,
        work.map(str::to_string),
    );
    let Some(id) = session_id(&tmux, project.session()) else {
        return Ok(());
    };
    let period = Duration::from_secs_f64(reviewer::seconds(ENV_PERIOD, PERIOD));
    let start = Instant::now();
    let mut ready = false;
    let mut last = String::new();
    while session_id(&tmux, project.session()).as_ref() == Some(&id) {
        if !ready && start.elapsed() >= READY_LIMIT {
            let _ = set_ready(&tmux, &project);
        }
        ready = ready || is_ready(&tmux, project.session());
        if ready {
            // An error is not the end: for example, a person edits the config now, and it is not
            // valid.
            last = refresh(&tmux, &id, root, work, &clis, &last).unwrap_or(last);
        }
        std::thread::sleep(period);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(values: [&str; 5]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn the_kind_of_a_pane() {
        assert_eq!(kind_of(&options(["", "1", "", "", ""])), Some(Kind::Board));
        assert_eq!(kind_of(&options(["", "", "", "", ""])), None);
        assert_eq!(
            kind_of(&options(["codereview-api", "", "1", "", ""])),
            Some(Kind::Box)
        );
        assert_eq!(
            kind_of(&options(["tests", "", "", "codereview-api", ""])),
            Some(Kind::Part)
        );
        assert_eq!(
            kind_of(&options(["codereview-api", "", "", "", "api"])),
            Some(Kind::Lead)
        );
        assert_eq!(
            kind_of(&options(["api", "", "", "", ""])),
            Some(Kind::Agent)
        );
    }

    #[test]
    fn the_parse_of_a_workspace_file() {
        let workspace = parse(
            r#"{"version":1,"panes":[],"layout":{"w":80,"h":24,"agent":"architect"},"focus":"architect"}"#,
        )
        .unwrap();
        assert_eq!(workspace.focus.as_deref(), Some("architect"));
        assert_eq!(workspace.zoom, None);
        assert_eq!(
            parse(r#"{"version":2}"#).unwrap_err(),
            "the version 2 is not known"
        );
        assert_eq!(
            parse(r#"{"panes":[]}"#).unwrap_err(),
            "the file has no version"
        );
        assert!(
            parse("{")
                .unwrap_err()
                .starts_with("the file is not valid JSON")
        );
        assert!(
            parse(r#"{"version":1,"panes":3}"#)
                .unwrap_err()
                .starts_with("the file is not a workspace")
        );
    }
}
