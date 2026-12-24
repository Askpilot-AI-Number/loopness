//! The board pane: `board pane open|close`, `board show`, and `board watch`, the program of the
//! pane (`docs/scenarios/board.md`).
//!
//! The board pane is a side pane at the right of the Architect pane. It has no agent, so the
//! messages and `pane list` do not see it. Its program draws the task list and the service list,
//! and it reads the mouse: the wheel, a click on a service, a click on the close cell of a task.

use crate::access::{ENV_PROGRAM, MARK};
use crate::agentcli::label::pane_label;
use crate::agentcli::{TITLE, model};
use crate::board::frame::{self, Cell, GitLine, ServiceRow, Services};
use crate::board::git::{self, State};
use crate::board::waits::{self, Kind, Store};
use crate::board::{self, Board, idle, messages, models, version};
use crate::catalog::{self, Clis};
use crate::config::edit::{self, AgentChange};
use crate::config::{self, Config, Ship};
use crate::messaging::send;
use crate::mux::{Mux, PaneId, PaneInfo, PaneSpec, Tmux};
use crate::output::{self, result};
use crate::process;
use crate::review::boxes::FRAME;
use crate::session::{self, Project, agent_window, apply_tree, layout, panes};
use crate::ui::buttons::NEEDS_YOU;
use crate::ui::model::Selection;
use crate::ui::{self, dialog};
use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
use std::io::{IsTerminal, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The part of the Architect pane that the board gets, in percent (the size of the devkit).
pub const WIDTH_PERCENT: usize = 34;
/// The agents below the services: they have no service folder.
const AGENTS: [&str; 2] = config::AGENTS;
/// The time between 2 reads of the board file and of the panes. After a click: `FAST` for
/// `FAST_PERIOD`, so a new pane shows soon.
const STATE_PERIOD: Duration = Duration::from_secs(2);
const FAST: Duration = Duration::from_millis(500);
const FAST_PERIOD: Duration = Duration::from_secs(6);
/// The time between 2 reads of the git state, between 2 fetches, and between 2 commit checks.
const GIT_PERIOD: Duration = Duration::from_secs(30);
const FETCH_PERIOD: Duration = Duration::from_secs(120);
const COMMIT_PERIOD: Duration = Duration::from_secs(30);
/// The time between 2 looks at the messages that wait.
const MESSAGE_PERIOD: Duration = Duration::from_secs(1);
/// The time between 2 reads of the size of the terminal.
const SIZE_PERIOD: Duration = Duration::from_millis(500);
/// The time of the full frames after a new size of the pane.
const RESIZE_PERIOD: Duration = Duration::from_secs(3);
/// How long a message of the pane stays in the last row.
const MESSAGE_TIME: Duration = Duration::from_secs(30);
/// How long the hover row and the tooltip stay after the last movement of the mouse: on an edge
/// cell of the pane, and on a different cell (time to read a tooltip).
const EDGE_TIME: Duration = Duration::from_millis(400);
const HOVER_TIME: Duration = Duration::from_secs(20);
/// The time between 2 version checks.
const VERSION_PERIOD: Duration = Duration::from_secs(600);
/// The time between 2 looks at the kept model lists: a look reads 1 small file.
const MODELS_PERIOD: Duration = Duration::from_secs(2);
/// The pane option of the board pane with the tooltip of a title-line button, and how long the
/// tooltip stays.
pub const TOOLTIP: &str = "@loopness-tooltip";
const TITLE_TOOLTIP_TIME: Duration = Duration::from_secs(8);

/// The program of the board pane, with the environment of the loopness server and the mark of a
/// program command.
fn spec(tmux: &Tmux, project: &Project) -> Result<PaneSpec> {
    let program = std::env::current_exe().context("cannot find the loopness program")?;
    Ok(PaneSpec {
        dir: project.root.clone(),
        command: vec![
            program.to_string_lossy().into_owned(),
            "board".to_string(),
            "watch".to_string(),
        ],
        env: project.program_environment(tmux),
    })
}

/// Open the board pane at the right of the Architect pane, with the same height.
pub fn place(tmux: &Tmux, project: &Project, architect: &PaneId) -> Result<PaneId> {
    let pane = tmux.split(architect, true, Some(WIDTH_PERCENT), &spec(tmux, project)?)?;
    tmux.set_pane_option(&pane, session::BOARD, "1")?;
    tmux.set_pane_option(&pane, TITLE, "BOARD")?;
    Ok(pane)
}

/// `loopness board pane open`.
pub fn open(cwd: &Path) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let (_, panes) = agent_window(&tmux, project.session())?;
    if let Some(board) = session::board_of(&panes) {
        if board.dead {
            tmux.respawn(&board.id, &spec(&tmux, &project)?)?;
            result(
                "ok",
                &format!("The board pane starts again ({}).", board.id.0),
            );
        } else {
            result(
                "ok",
                &format!("The board pane is open already ({}).", board.id.0),
            );
        }
        return Ok(());
    }
    let Some(architect) = panes::pane_of(&panes, "architect") else {
        bail!("the session has no pane of the Architect");
    };
    let pane = place(&tmux, &project, &architect.id)?;
    result("ok", &format!("The board pane is open ({}).", pane.0));
    Ok(())
}

/// `loopness board pane close`: the Architect gets the width of the board.
pub fn close(cwd: &Path) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let (window, panes) = agent_window(&tmux, project.session())?;
    let Some(board) = session::board_of(&panes) else {
        result("note", "The board pane is not open.");
        return Ok(());
    };
    let (text, width, height) = tmux.layout(&window)?;
    // The window has an agent pane (`agent_window`), so the layout keeps a pane.
    let mut tree = layout::remove(layout::parse(&text)?, panes::number(&board.id))
        .context("the window has no pane other than the board")?;
    tmux.kill_pane(&board.id)?;
    // tmux alone gives the space of the pane to 1 neighbor: the tree gives it to each one.
    let _ = apply_tree(&tmux, &window, &mut tree, width, height);
    result(
        "ok",
        "The board pane is closed. `loopness board pane open` opens it again.",
    );
    Ok(())
}

/// The panes of a session with the options of `idle::OPTIONS`. No pane when tmux gives no list.
fn agent_panes(tmux: &Tmux, session: &str) -> Vec<PaneInfo> {
    tmux.panes(session, &idle::OPTIONS).unwrap_or_default()
}

/// The state of the pane of each agent: waits, a live pane, or no pane. With its pane ID. And the
/// ship way of the session from `loopness --ship`: the format of a pane gives an option of its
/// session too (tmux 3.7c), so this read is no call of its own. The first 3 options of `panes` are the
/// agent, the wait and the ship way.
fn pane_states(panes: &[PaneInfo]) -> (Cells, Option<Ship>) {
    let ship = panes
        .first()
        .and_then(|pane| clap::ValueEnum::from_str(&pane.options[2], false).ok());
    let cells = panes
        .iter()
        .filter(|pane| !pane.options[0].is_empty() && !pane.dead)
        .map(|pane| {
            let cell = if pane.options[1] == "1" {
                Cell::Waiting
            } else {
                Cell::Open
            };
            (pane.options[0].clone(), (cell, pane.id.clone()))
        })
        .collect();
    (cells, ship)
}

/// The panes of the main session of `project`, with `cells` the panes of the session of
/// `project`. In a work, only when the session with the name of the main session is of this
/// project: a session of a different project can have the same name.
fn main_panes(tmux: &Tmux, project: &Project, cells: &Cells) -> Cells {
    let main = &project.config.project.name;
    if project.work.is_none() {
        cells.clone()
    } else if session::owns(tmux, main, &project.root) {
        pane_states(&agent_panes(tmux, main)).0
    } else {
        BTreeMap::new()
    }
}

fn version() -> String {
    format!("loopness v{}", version::INSTALLED)
}

/// The panes of the agents of a session: their state and their pane ID (`pane_states`).
type Cells = BTreeMap<String, (Cell, PaneId)>;

/// The service rows of the list of the project at `root`: the cells of the session of the pane,
/// and the panes of the main session for the color of the branch of each main folder.
fn rows<'a>(
    root: &Path,
    config: &'a Config,
    (cells, main_cells): (&Cells, &Cells),
    states: &'a BTreeMap<String, State>,
) -> Vec<ServiceRow<'a>> {
    config
        .services
        .iter()
        .map(|service| ServiceRow {
            name: &service.name,
            cell: cells
                .get(&service.name)
                .map_or(Cell::Closed, |(cell, _)| *cell),
            state: states.get(&service.name),
            main_open: main_cells.contains_key(&service.name),
            folder: for_person(&crate::project::service_folder(root, service)),
        })
        .collect()
}

/// `loopness board show`: the board and the service list 1 time, with colors in a terminal.
pub fn show(cwd: &Path) -> Result<()> {
    let project = session::project(cwd, None)?;
    let (root, config) = (&project.root, &project.config);
    let color = std::io::stdout().is_terminal();
    let (width, _) = ui::terminal_size().unwrap_or((80, 40));
    let fetched = git::fetch_all(root, config);
    let states = git::states(root, config, &fetched);
    let tmux = Tmux::loopness();
    let cells = if tmux.has_session(project.session()).unwrap_or(false) {
        pane_states(&agent_panes(&tmux, project.session())).0
    } else {
        BTreeMap::new()
    };
    let main_cells = main_panes(&tmux, &project, &cells);
    let titles = git::titles(config);
    let options = frame::Tasks {
        width,
        color,
        done: false,
        head: None,
        closes: false,
    };
    let (mut lines, _) = frame::tasks(
        &board::load(&project.state())?,
        &git::lines(root, config),
        &options,
    );
    let newer = version::check(version::TIMEOUT);
    lines.extend(frame::services(&Services {
        rows: rows(root, config, (&cells, &main_cells), &states),
        agents: &AGENTS,
        titles: &titles,
        width,
        color,
        version: &version(),
        newer: newer.as_deref(),
        message: "",
        buttons: false,
        hover: None,
        tooltip: "",
        work: None,
    }));
    for line in lines {
        output::put(&line);
    }
    Ok(())
}

/// The worktrees of a work: the folder of the worktree for a person, and its git state, for each
/// service of the work.
type Worktrees = BTreeMap<String, (String, Option<State>)>;

/// The git state that a thread of the pane keeps: the state of each service, the GIT section, and
/// the worktrees of the work.
type GitStore = Arc<Mutex<(BTreeMap<String, State>, Vec<GitLine>, Worktrees)>>;

/// The thread of the git state: the local state at once, and after each fetch. A message on `wake`
/// (a sync of a worktree) gives a new state at once.
fn watch_git(project: Project, store: GitStore, wake: Receiver<()>) {
    let (root, config) = (&project.root, &project.config);
    let mut fetched = BTreeMap::new();
    let mut fetched_at: Option<Instant> = None;
    loop {
        let update = |fetched: &BTreeMap<String, bool>| {
            let states = git::states(root, config, fetched);
            let lines = git::lines(root, config);
            let worktrees = git::worktree_states(&project, fetched)
                .into_iter()
                .map(|(service, state)| {
                    let label = for_person(&tree_folder(&project, &service));
                    (service, (label, Some(state)))
                })
                .collect();
            // No thread panics while it holds the lock: the release profile has `panic = "abort"`.
            *store.lock().expect("the store of the git thread") = (states, lines, worktrees);
        };
        update(&fetched);
        if fetched_at.is_none_or(|at| at.elapsed() >= FETCH_PERIOD) {
            fetched = git::fetch_all(root, config);
            fetched_at = Some(Instant::now());
            update(&fetched);
        }
        // The loop of the pane holds the sender: the channel closes only when `watch` returns, just
        // before the process ends.
        let _ = wake.recv_timeout(GIT_PERIOD);
    }
}

/// Do 1 input `event` of the pane: a press, the wheel, a movement of the mouse, or a right-click
/// on a title-line button. `(width, height)` is the size of the frame `shown`.
fn on_event(
    watch: &mut Watch,
    event: dialog::Event,
    (width, height): (usize, usize),
    size: Option<(usize, usize)>,
    size_at: &mut Option<Instant>,
    shown: &frame::PaneFrame,
) {
    match event {
        dialog::Event::Press(x, y) => press_on(watch, (x, y), width, size, size_at, shown),
        dialog::Event::Scroll(dialog::Scroll::Rows(rows)) => {
            watch.scroll = watch.scroll.saturating_add_signed(rows as isize);
        }
        // The wheel moves the list below the pointer.
        dialog::Event::Scroll(dialog::Scroll::Wheel(rows, _, y)) => {
            let scroll = if y >= shown.services_top {
                &mut watch.services_scroll
            } else if y >= shown.waits_top {
                &mut watch.waits_scroll
            } else {
                &mut watch.scroll
            };
            *scroll = scroll.saturating_add_signed(rows as isize);
        }
        dialog::Event::Motion(x, y) => watch.motion(x, y, width, height),
        // A right-click on a title-line button: the pointer is not on the board now.
        dialog::Event::Wake => {
            watch.pointer = None;
            watch.read_title_tip();
        }
        _ => {}
    }
}

/// A click at `(x, y)` on the frame `shown` of the size `size`. tmux fits the old frame to a new size
/// at once (tmux 3.7c), and the board reads its size only at the start of a pass. So a click after
/// a change of the size does nothing, and the next pass reads the size at once (SC335).
fn press_on(
    watch: &mut Watch,
    (x, y): (usize, usize),
    width: usize,
    size: Option<(usize, usize)>,
    size_at: &mut Option<Instant>,
    shown: &frame::PaneFrame,
) {
    if ui::terminal_size() != size {
        *size_at = None;
        return;
    }
    watch.press(x, y, width, shown);
}

/// The worktree of `service` in the work of `project`.
fn tree_folder(project: &Project, service: &str) -> std::path::PathBuf {
    project
        .config
        .service(service)
        .map(|service| crate::project::service_folder(&project.code_root(), service))
        .unwrap_or_default()
}

/// A folder for a person: `~` in place of the home folder.
fn for_person(folder: &Path) -> String {
    let folder = folder.display().to_string();
    match std::env::var("HOME") {
        Ok(home) if !home.is_empty() && folder.starts_with(&format!("{home}/")) => {
            format!("~{}", &folder[home.len()..])
        }
        _ => folder,
    }
}

/// The thread of the commit check of the SHIP tasks. `sender` wakes the thread of the messages.
fn watch_commits(project: Project, waits: Arc<Store>, sender: mpsc::Sender<()>) {
    loop {
        let _ =
            board::commits(&project).map(|round| waits.change(|waits| waits.commits = round.waits));
        let _ = sender.send(());
        std::thread::sleep(COMMIT_PERIOD);
    }
}

/// The thread of the pull requests of the `pr` tasks. `sender` wakes the thread of the messages.
fn watch_pulls(project: Project, waits: Arc<Store>, sender: mpsc::Sender<()>) {
    loop {
        let _ = board::pull::round(&project, &waits);
        let _ = sender.send(());
        std::thread::sleep(board::pull::period());
    }
}

/// The thread of the messages to the Architect. A new message of this process wakes it. It also reads
/// the board file each `MESSAGE_PERIOD`: `loopness board check` can add a message, and a message that
/// waits gets its next try. With no message, a read starts no process.
fn watch_messages(project: Project, wake: Receiver<()>) {
    let mut unsaved = Vec::new();
    loop {
        let _ = messages::deliver(&project, &mut unsaved);
        // The loop of the pane holds a sender, as for the git thread.
        let _ = wake.recv_timeout(MESSAGE_PERIOD);
    }
}

/// The thread of the version check: at the start of the pane, then each `VERSION_PERIOD`. A check
/// that fails keeps the result from before.
fn watch_version(store: Arc<Mutex<Option<String>>>) {
    if !version::enabled() {
        return;
    }
    loop {
        if let Some(latest) = version::latest(&version::repository(), version::TIMEOUT)
            && let Ok(mut store) = store.lock()
        {
            *store = version::newer(version::INSTALLED, &latest);
        }
        std::thread::sleep(VERSION_PERIOD);
    }
}

/// The thread of the model check: it runs the model command of each CLI of `catalog` when its kept
/// list is old.
fn watch_models(catalog: Clis) {
    loop {
        for cli in &catalog.clis {
            let _ = models::check(cli);
        }
        std::thread::sleep(MODELS_PERIOD);
    }
}

/// The thread that reads the input of the terminal. None: the terminal went away.
pub(crate) fn read_input() -> Receiver<Option<Vec<u8>>> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut input = std::io::stdin();
        loop {
            let mut buffer = [0u8; 1024];
            let chunk = match input.read(&mut buffer) {
                Ok(0) | Err(_) => None,
                Ok(count) => Some(buffer[..count].to_vec()),
            };
            let end = chunk.is_none();
            if sender.send(chunk).is_err() || end {
                return;
            }
        }
    });
    receiver
}

/// A popup of the pane that shows now. A thread waits for its answer, so the pane keeps its
/// updates.
enum Asking {
    /// The question of the close cell of a task.
    Remove(String, Receiver<Result<i32>>),
    /// The CLI, model and effort popup of an agent, and the runtime of the agent at the start.
    Model(String, Selection, Receiver<Result<Option<Selection>>>),
    /// The reviewers popup, and the runtime of each reviewer at the start.
    Reviewers(
        BTreeMap<String, Selection>,
        Receiver<Result<Option<BTreeMap<String, Selection>>>>,
    ),
    /// The sync popup of the worktree of a service.
    Sync(String, Receiver<Result<i32>>),
    /// The close popup of the worktree of a service.
    CloseTree(String, Receiver<Result<i32>>),
    /// The popup of a wait of a service.
    Wait(String, Receiver<Result<i32>>),
}

/// The state of the program of the pane between 2 frames.
struct Watch {
    /// Wakes the git thread: a sync changed a worktree.
    wake: mpsc::Sender<()>,
    /// Wakes the thread of the messages: a reviewer is stuck.
    sender: mpsc::Sender<()>,
    /// The worktrees of the work at the last frame.
    worktrees: Worktrees,
    project: Project,
    tmux: Tmux,
    /// The CLI catalog at the start of the board, with no model cache.
    catalog: Clis,
    /// `catalog` with the model caches of the last read.
    clis: Clis,
    board: Board,
    cells: Cells,
    /// The panes of the main session: the color of the branch of each main folder.
    main_cells: Cells,
    /// The CLI label, and the label of the CLI, model and effort, of each agent.
    runtimes: BTreeMap<String, (String, String)>,
    scroll: usize,
    /// The scroll position of the rows of the services.
    services_scroll: usize,
    /// The scroll position of the rows of `WAITS`.
    waits_scroll: usize,
    /// The ship way of the session at the last read of the panes. None: the key of loopness.toml.
    ship: Option<Ship>,
    message: Option<(String, Instant)>,
    /// The `pane open` commands that run now.
    opening: Vec<(String, Child)>,
    asking: Option<Asking>,
    state_at: Option<Instant>,
    fast_until: Option<Instant>,
    /// The cell of the mouse pointer at its last movement, and the time when the hover row and the
    /// tooltip go.
    pointer: Option<(usize, usize)>,
    hover_until: Instant,
    /// The tooltip of a title-line button (a right-click), and the time when it goes.
    title_tip: Option<(String, f64)>,
}

/// The label of a CLI, a model and an effort: `Claude Code · Opus 5.5 / high`.
fn runtime_label(clis: &Clis, cli: &str, model: &str, effort: &str) -> (String, String) {
    let label = clis
        .get(cli)
        .map_or(cli.to_string(), |entry| entry.label.clone());
    let full = format!("{label} · {}", pane_label(model, effort));
    (label, full)
}

/// The labels of the runtime of each agent of the config.
fn runtimes(config: &Config, clis: &Clis) -> BTreeMap<String, (String, String)> {
    session::agent_names(config)
        .into_iter()
        .filter_map(|agent| {
            let runtime = config.runtime(agent, clis).ok()?;
            Some((
                agent.to_string(),
                runtime_label(clis, &runtime.cli, &runtime.model, &runtime.effort),
            ))
        })
        .collect()
}

/// The board pane. `place` starts the board in a pane, so tmux gives it `TMUX_PANE` (tmux 3.7c).
fn own_pane() -> PaneId {
    PaneId(std::env::var("TMUX_PANE").unwrap_or_default())
}

/// The seconds since 1970 now.
fn seconds_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|time| time.as_secs_f64())
        .unwrap_or(0.0)
}

/// The time until the next pass of the board pane, at the time `now`: `period`, or `FAST` until
/// `resized_until`, after a new size. The pass comes in time to remove the hover row at
/// `hover_until`, and the tooltip of a title-line button at `tip_until`. `tip_until` and `seconds`
/// (the time now) count the seconds since 1970. With no mouse pointer, `hover_until` is `None`.
/// The time is 50 ms or more.
pub fn next_period(
    period: Duration,
    now: Instant,
    resized_until: Option<Instant>,
    hover_until: Option<Instant>,
    (tip_until, seconds): (Option<f64>, f64),
) -> Duration {
    let mut period = if resized_until.is_some_and(|until| now < until) {
        FAST
    } else {
        period
    };
    if let Some(until) = hover_until {
        period = period.min(until.saturating_duration_since(now));
    }
    if let Some(until) = tip_until {
        period = period.min(Duration::from_secs_f64((until - seconds).max(0.05)));
    }
    period.max(Duration::from_millis(50))
}

impl Watch {
    fn tell(&mut self, text: String) {
        self.message = Some((text, Instant::now()));
    }

    /// Collect the `pane open` commands that ended, and the answer of a popup.
    fn collect(&mut self) {
        let mut ended = Vec::new();
        self.opening.retain_mut(|(service, child)| {
            let status = child.try_wait();
            if let Ok(None) = status {
                return true;
            }
            if let Ok(Some(status)) = status
                && !status.success()
            {
                let mut text = String::new();
                let _ = child
                    .stderr
                    .take()
                    .expect("the error output is piped")
                    .read_to_string(&mut text);
                let last = text.lines().rev().find(|line| !line.trim().is_empty());
                let cause = last
                    .map(|line| line.trim_start_matches("loopness: ").to_string())
                    .unwrap_or_else(|| "the pane did not open".to_string());
                ended.push(format!("{service}: {cause}"));
            }
            // The command ended, or `try_wait` has an error: the OS cannot give the state.
            false
        });
        for text in ended {
            self.tell(text);
        }
        self.collect_answer();
        if self
            .message
            .as_ref()
            .is_some_and(|(_, at)| at.elapsed() >= MESSAGE_TIME)
        {
            self.message = None;
        }
        if Instant::now() >= self.hover_until {
            self.pointer = None;
        }
        if self
            .title_tip
            .as_ref()
            .is_some_and(|(_, until)| seconds_now() >= *until)
        {
            self.title_tip = None;
        }
    }

    /// The answer of the popup that shows, when it came. With no answer yet, the popup stays the
    /// popup that shows.
    fn collect_answer(&mut self) {
        match self.asking.take() {
            Some(Asking::Remove(id, answer)) => self.collect_remove(id, answer),
            Some(Asking::Model(agent, now, answer)) => self.collect_model(agent, now, answer),
            Some(Asking::Reviewers(now, answer)) => self.collect_reviewers(now, answer),
            Some(Asking::Sync(service, answer)) => self.collect_sync(service, answer),
            Some(Asking::CloseTree(service, answer)) => self.collect_close_tree(service, answer),
            Some(Asking::Wait(service, answer)) => self.collect_wait(service, answer),
            None => {}
        }
    }

    /// The answer of the question of the close cell of the task `id`: Yes removes the task.
    fn collect_remove(&mut self, id: String, answer: Receiver<Result<i32>>) {
        match answer.try_recv() {
            Ok(answer) => {
                if answer.ok() == Some(dialog::YES) {
                    if let Err(error) = board::remove_item(&self.project.state(), &id) {
                        self.tell(format!("{id}: {error:#}"));
                    }
                    self.state_at = None;
                }
            }
            // The thread of a popup always sends 1 answer: the release profile has `panic = "abort"`.
            Err(_) => self.asking = Some(Asking::Remove(id, answer)),
        }
    }

    /// The answer of the popup of the CLI, the model and the effort of `agent`: a new selection
    /// goes into the config.
    fn collect_model(
        &mut self,
        agent: String,
        now: Selection,
        answer: Receiver<Result<Option<Selection>>>,
    ) {
        match answer.try_recv() {
            Ok(Ok(Some(chosen))) => self.save_model(&agent, &now, &chosen),
            Ok(Ok(None)) => {}
            Ok(Err(error)) => self.tell(format!("{agent}: {error:#}")),
            Err(_) => self.asking = Some(Asking::Model(agent, now, answer)),
        }
    }

    /// The answer of the reviewers popup: the new selections go into the config.
    fn collect_reviewers(
        &mut self,
        now: BTreeMap<String, Selection>,
        answer: Receiver<Result<Option<BTreeMap<String, Selection>>>>,
    ) {
        match answer.try_recv() {
            Ok(Ok(Some(chosen))) => self.save_reviewers(&now, &chosen),
            Ok(Ok(None)) => {}
            Ok(Err(error)) => self.tell(format!("codereview: {error:#}")),
            Err(_) => self.asking = Some(Asking::Reviewers(now, answer)),
        }
    }

    /// The answer of the sync popup of the worktree of `service`: its result in the message row.
    fn collect_sync(&mut self, service: String, answer: Receiver<Result<i32>>) {
        match answer.try_recv() {
            Ok(Ok(code)) => {
                let base = session::work::base(&self.project);
                match code {
                    ui::sync::SYNCED => {
                        self.tell(format!("{service}: the worktree is at origin/{base}."))
                    }
                    ui::sync::FAILED => self.tell(format!(
                        "{service}: the sync did not complete. The popup showed the cause."
                    )),
                    _ => {}
                }
                // The worktree changed: the git thread reads its state at once.
                let _ = self.wake.send(());
            }
            Ok(Err(error)) => self.tell(format!("{service}: {error:#}")),
            Err(_) => self.asking = Some(Asking::Sync(service, answer)),
        }
    }

    /// The answer of the close popup of the worktree of `service`: its result in the message row.
    fn collect_close_tree(&mut self, service: String, answer: Receiver<Result<i32>>) {
        match answer.try_recv() {
            Ok(Ok(code)) => {
                match code {
                    ui::worktree::REMOVED => {
                        self.tell(format!("{service}: the worktree is removed."));
                    }
                    ui::worktree::FAILED => self.tell(format!(
                        "{service}: the worktree stays. The popup gave the cause."
                    )),
                    _ => {}
                }
                let _ = self.wake.send(());
                self.state_at = None;
            }
            Ok(Err(error)) => self.tell(format!("{service}: {error:#}")),
            Err(_) => self.asking = Some(Asking::CloseTree(service, answer)),
        }
    }

    /// The end of the popup of a wait of `service`: only an error of tmux, or a pane that is gone, has a
    /// message.
    fn collect_wait(&mut self, service: String, answer: Receiver<Result<i32>>) {
        match answer.try_recv() {
            Ok(Ok(_)) => {}
            Ok(Err(error)) => self.tell(format!("{service}: {error:#}")),
            Err(_) => self.asking = Some(Asking::Wait(service, answer)),
        }
    }

    /// Write the selections of the reviewers popup into the config, in 1 edit: all of them, or
    /// none. A part with the values of the lead gets no table, so it follows the lead. A part with
    /// different values gets its CLI, its model and its effort: the popup showed them at Save.
    fn save_reviewers(
        &mut self,
        now: &BTreeMap<String, Selection>,
        chosen: &BTreeMap<String, Selection>,
    ) {
        // A part that follows the lead changes with the lead: the message names only the lead.
        let lead = chosen.get("codereview");
        let lead_changed = lead != now.get("codereview");
        let changed: Vec<&str> = chosen
            .iter()
            .filter(|(key, selection)| now.get(*key) != Some(*selection))
            .filter(|(key, selection)| {
                *key == "codereview" || !lead_changed || Some(*selection) != lead
            })
            .map(|(key, _)| key.as_str())
            .collect();
        if changed.is_empty() {
            return;
        }
        if let Err(error) = self.write_reviewers(now, chosen) {
            return self.tell(format!("codereview: {error:#}"));
        }
        self.tell(format!(
            "Saved: {}. A reviewer gets it at its next start.",
            changed.join(", ")
        ));
    }

    fn write_reviewers(
        &mut self,
        now: &BTreeMap<String, Selection>,
        chosen: &BTreeMap<String, Selection>,
    ) -> Result<()> {
        // The reviewers popup always has the lead: `ui::reviewers::choice` puts it first.
        let (lead_now, lead) = (&now["codereview"], &chosen["codereview"]);
        let root = self.project.root.clone();
        let mut document = edit::open(&root)?;
        if lead != lead_now {
            let other = lead.cli != lead_now.cli;
            let change = AgentChange {
                cli: other.then_some(lead.cli.as_str()),
                model: (other || lead.model != lead_now.model).then_some(lead.model.as_str()),
                effort: (other || lead.effort != lead_now.effort).then_some(lead.effort.as_str()),
            };
            edit::set_agent(&mut document, "codereview", &change, &lead_now.cli);
        }
        // The reviewers popup has each part (`ui::reviewers::choice`).
        for part in crate::config::REVIEW_PARTS {
            let selection = &chosen[&format!("{}{part}", crate::config::PART_KEY)];
            let values = (selection != lead).then_some([
                selection.cli.as_str(),
                selection.model.as_str(),
                selection.effort.as_str(),
            ]);
            edit::set_part(&mut document, part, values);
        }
        let (config, _) = model::commit(&root, &document, &self.clis)?;
        self.project.config = config;
        self.runtimes = runtimes(&self.project.config, &self.clis);
        Ok(())
    }

    /// Write the selection of the popup of `agent` into the config. A selection that is the same
    /// as now changes nothing.
    fn save_model(&mut self, agent: &str, now: &Selection, chosen: &Selection) {
        if chosen == now {
            return;
        }
        match self.write_model(agent, now, chosen) {
            Ok(label) => self.tell(format!(
                "{agent}: {label}. The pane gets it at its next start."
            )),
            Err(error) => self.tell(format!("{agent}: {error:#}")),
        }
    }

    /// Write 1 selection that changed into the config. The result is the label of the new values.
    fn write_model(&mut self, agent: &str, now: &Selection, chosen: &Selection) -> Result<String> {
        // A different CLI needs its model and its effort. The same CLI changes only the values
        // that changed, so a value from `[agents]` stays there.
        let other = chosen.cli != now.cli;
        let change = AgentChange {
            cli: other.then_some(chosen.cli.as_str()),
            model: (other || chosen.model != now.model).then_some(chosen.model.as_str()),
            effort: (other || chosen.effort != now.effort).then_some(chosen.effort.as_str()),
        };
        let root = self.project.root.clone();
        let (config, _) = model::set(&root, &self.project.config, &self.clis, agent, &change)?;
        self.project.config = config;
        self.runtimes = runtimes(&self.project.config, &self.clis);
        let (_, label) = runtime_label(&self.clis, &chosen.cli, &chosen.model, &chosen.effort);
        Ok(label)
    }

    /// The key of the hover row (a service, an agent or a worktree row) and the tooltip at the
    /// pointer, from the rows of the last frame `shown`. With no button at the pointer, the
    /// tooltip of a title-line button shows.
    fn hover_and_tooltip(
        &self,
        shown: Option<&frame::PaneFrame>,
        width: usize,
        tips: &frame::Tips,
    ) -> (Option<String>, String) {
        let (hover, mut tooltip) = match (self.pointer, shown) {
            (Some((x, y)), Some(shown)) => (
                shown.rows.get(&y).cloned(),
                frame::tooltip(x, y, width, shown, tips),
            ),
            _ => (None, String::new()),
        };
        // A button of this pane wins over a right-click on a title-line button.
        if tooltip.is_empty()
            && let Some((text, _)) = &self.title_tip
        {
            tooltip = text.clone();
        }
        (hover, tooltip)
    }

    /// The time between 2 reads of the state. The board must get the answer of a popup soon. The popup
    /// of a wait has no answer, and it can stay open for a long time.
    fn period(&self) -> Duration {
        if let Some(Asking::Wait(..)) = self.asking {
            return STATE_PERIOD;
        }
        let fast = self.fast_until.is_some_and(|until| Instant::now() < until)
            || self.asking.is_some()
            || !self.opening.is_empty();
        if fast { FAST } else { STATE_PERIOD }
    }

    /// The time until the next read of the state: the rest of the period. A pass between 2 reads,
    /// for example for a movement of the mouse, does not make the next read later.
    fn next_read(&self) -> Duration {
        self.state_at.map_or(Duration::ZERO, |at| {
            self.period().saturating_sub(at.elapsed())
        })
    }

    /// Read the board file, the panes and the tooltip of a title-line button when the period
    /// ended. The panes also give the stuck reviewers for `store`.
    fn refresh(&mut self, store: &Store) {
        if self.state_at.is_some_and(|at| at.elapsed() < self.period()) {
            return;
        }
        match board::load(&self.project.state()) {
            Ok(board) => self.board = board,
            Err(error) => self.tell(format!("{error:#}")),
        }
        let panes = agent_panes(&self.tmux, self.project.session());
        (self.cells, self.ship) = pane_states(&panes);
        self.main_cells = main_panes(&self.tmux, &self.project, &self.cells);
        self.write_needs_you();
        self.read_config();
        if idle::round(&self.project, &self.tmux, &panes, store) {
            let _ = self.sender.send(());
        }
        self.read_title_tip();
        self.state_at = Some(Instant::now());
    }

    /// Write the number of the panes that wait for a person into the pane option of this pane: the
    /// "needs you" icon shows it. When tmux gives no list, the number from before stays. tmux draws
    /// the full screen of each client again for each write of an option, also with the same value
    /// (tmux 3.7c): write only a different number.
    fn write_needs_you(&self) {
        if let Ok(waiting) = session::waiting_panes(&self.tmux, self.project.session()) {
            let (own, count) = (own_pane(), waiting.len().to_string());
            let shown = self.tmux.pane_option(&own, NEEDS_YOU).ok().flatten();
            if shown.as_ref() != Some(&count) {
                let _ = self.tmux.set_pane_option(&own, NEEDS_YOU, &count);
            }
        }
    }

    /// Read the config and the model lists of the account again: `loopness model` or a person can
    /// change the config while the pane runs, and a CLI or the model check can change a model list. A
    /// config that is not valid now keeps the config from before.
    fn read_config(&mut self) {
        self.clis = self.catalog.with_account_lists();
        if let Ok(config) = config::load(&self.project.root) {
            self.runtimes = runtimes(&config, &self.clis);
            self.project.config = config;
        }
    }

    /// The tooltip of a title-line button in the pane option of this pane: `<time>\t<text>`.
    fn read_title_tip(&mut self) {
        let Ok(Some(value)) = self.tmux.pane_option(&own_pane(), TOOLTIP) else {
            return;
        };
        let Some((when, text)) = value.split_once('\t') else {
            return;
        };
        let Ok(when) = when.parse::<f64>() else {
            return;
        };
        let until = when + TITLE_TOOLTIP_TIME.as_secs_f64();
        if until > seconds_now() {
            self.title_tip = Some((text.to_string(), until));
        }
    }

    /// A movement of the mouse to the cell (`x`, `y`) of a pane of `width` x `height`.
    fn motion(&mut self, x: usize, y: usize, width: usize, height: usize) {
        self.pointer = Some((x, y));
        // tmux sends no event when the pointer leaves the pane. A pointer that leaves the pane
        // usually moves over an edge cell last.
        let edge = x <= 1 || x >= width || y <= 1 || y >= height;
        self.hover_until = Instant::now() + if edge { EDGE_TIME } else { HOVER_TIME };
    }

    /// A press of the left mouse button at the column `x` and the row `y` of the pane.
    fn press(&mut self, x: usize, y: usize, width: usize, shown: &frame::PaneFrame) {
        // A popup that ended just now: its answer first, so this click can open the next popup.
        self.collect();
        // After a click, the tooltip goes: the message of the click shows in its place.
        self.pointer = None;
        if let Some(id) = shown.closes.get(&y)
            && frame::near(x, frame::close_column(width))
        {
            self.ask_remove(id.clone());
            return;
        }
        let Some(key) = shown.rows.get(&y).cloned() else {
            return;
        };
        match waits::of_key(&key) {
            Some((kind, service)) => self.ask_wait(kind, service),
            None => self.press_row(key, x, width),
        }
    }

    /// A press at the column `x` of the row with the key `key` of the service list.
    fn press_row(&mut self, key: String, x: usize, width: usize) {
        // The red cell of a worktree row, and the magenta cell of a service with a worktree.
        if let Some(service) = key.strip_prefix(frame::WORKTREE_KEY) {
            if frame::on_sync(x, width) {
                self.ask_close_tree(service);
            }
            return;
        }
        if self.worktrees.contains_key(&key) && frame::on_sync(x, width) {
            self.ask_sync(&key);
            return;
        }
        if frame::near(x, frame::blue_column(width)) {
            self.ask_model(&key);
            return;
        }
        // The Architect and codereview have no service pane to open.
        if AGENTS.contains(&key.as_str()) {
            return;
        }
        self.focus_or_open(key);
    }

    /// The pane of the service `key` gets the focus, or it opens when it is not open yet.
    fn focus_or_open(&mut self, key: String) {
        if let Some((_, pane)) = self.cells.get(&key) {
            if let Err(error) = self.tmux.focus(pane) {
                self.tell(format!("{key}: {error:#}"));
            }
            return;
        }
        // The pane opens now: a second click opens no second pane.
        if self.opening.iter().any(|(service, _)| *service == key) {
            return;
        }
        // A person clicked: the pane opens with no sender. The program of loopness can be gone: a
        // person or an update removed it while the board ran.
        let child = std::env::current_exe().and_then(|program| {
            process::start(
                Command::new(program)
                    .args(["pane", "open", &key])
                    .current_dir(&self.project.root)
                    .env_remove(crate::agentcli::ENV_AGENT)
                    .env(ENV_PROGRAM, MARK)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::piped()),
            )
        });
        match child {
            Ok(child) => {
                self.opening.push((key, child));
                self.fast_until = Some(Instant::now() + FAST_PERIOD);
                self.state_at = None;
            }
            Err(error) => self.tell(format!("{key}: cannot start loopness: {error}")),
        }
    }

    /// The client for a popup: the client of the session with the newest activity.
    fn client(&mut self, what: &str) -> Option<String> {
        let client = self
            .tmux
            .clients(self.project.session())
            .ok()
            .and_then(|clients| clients.into_iter().next());
        if client.is_none() {
            self.tell(format!("{what}: no tmux client for the popup"));
        }
        client
    }

    /// Ask the question of the close cell of the task `id` in a popup. Only 1 popup shows at a
    /// time.
    fn ask_remove(&mut self, id: String) {
        if self.asking.is_some() {
            return;
        }
        let Some(client) = self.client(&id) else {
            return;
        };
        let detail = self
            .board
            .items
            .iter()
            .find(|item| item.id == id)
            .map(|item| format!("{}: {}", item.service, item.title))
            .unwrap_or_default();
        let popup = dialog::Popup::Question {
            question: format!("Remove {id} from the board?"),
            detail,
        };
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(ui::ask(&Tmux::loopness(), &client, &popup));
        });
        self.asking = Some(Asking::Remove(id, receiver));
    }

    /// The ship way of the session. The ship loop does not run in a work.
    fn ship_way(&self) -> Ship {
        match self.project.work {
            Some(_) => Ship::Person,
            None => self.ship.unwrap_or(self.project.config.git.ship),
        }
    }

    /// The section `WAITS` of the next frame.
    fn wait_list(&self, store: &Store) -> frame::WaitList {
        frame::WaitList {
            rows: waits::rows(&self.board, &store.get(), self.ship_way()),
            now: waits::seconds_now(),
            scroll: self.waits_scroll,
        }
    }

    /// Show the popup of the wait of `service` for `kind`. Only 1 popup shows at a time.
    fn ask_wait(&mut self, kind: Kind, service: &str) {
        if self.asking.is_some() {
            return;
        }
        let Some(client) = self.client(service) else {
            return;
        };
        let tasks = waits::tasks(&self.board, kind, service);
        let tasks = tasks.iter().map(|item| item.id.clone()).collect();
        let messages = messages::refused(&self.board).map(|message| message.id);
        let data = ui::wait::WaitChoice {
            kind,
            service: service.to_string(),
            folder: for_person(&tree_folder(&self.project, service)),
            tasks,
            messages: messages.collect(),
            dispatch: self.ship_way() != Ship::Person,
            state: self.project.state(),
            root: self.project.root.clone(),
            work: self.project.work.clone(),
        };
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let answer = ui::ask_wait(&Tmux::loopness(), &client, &data);
            let done = answer.and_then(|answer| match answer {
                ui::wait::GO => send::focus(&data.root, &data.service).map(|()| answer),
                _ => Ok(answer),
            });
            let _ = sender.send(done);
        });
        self.asking = Some(Asking::Wait(service.to_string(), receiver));
    }

    /// The reviewers of a review of each service that runs now, and the services whose agent works
    /// now.
    fn activity(&self) -> (BTreeMap<String, Vec<String>>, Vec<String>) {
        let session = self.project.session();
        let panes = session::named_panes(&self.tmux, session).unwrap_or_default();
        let reviews = self
            .project
            .config
            .services
            .iter()
            .map(|service| {
                let names = session::reviewer::reviewers_of(&self.tmux, &panes, &service.name);
                (service.name.clone(), names)
            })
            .filter(|(_, names)| !names.is_empty())
            .collect();
        let busy = self
            .cells
            .iter()
            .filter(|(_, (_, pane))| {
                self.tmux
                    .pane_option(pane, crate::agentcli::STATE)
                    .is_ok_and(|state| state.as_deref() == Some("busy"))
            })
            .map(|(name, _)| name.clone())
            .collect();
        (reviews, busy)
    }

    /// Show the sync popup of the worktree of `service`. Only 1 popup shows at a time.
    fn ask_sync(&mut self, service: &str) {
        // Only a work has worktree rows and sync cells.
        let work = self.project.work.clone().expect("a worktree is of a work");
        if self.asking.is_some() {
            return;
        }
        let (_, state) = self.worktrees.get(service).cloned().unwrap_or_default();
        // The popup shows the folder of the worktree from the project root.
        let folder = tree_folder(&self.project, service);
        let folder = folder
            .strip_prefix(&self.project.root)
            .unwrap_or(&folder)
            .display()
            .to_string();
        let (reviews, busy) = self.activity();
        let reviews = reviews.get(service).cloned().unwrap_or_default();
        let busy = busy.iter().any(|name| name == service);
        let mut warnings = Vec::new();
        if busy {
            warnings.push(format!(
                "The agent of {service} works now. Its files can change while it works."
            ));
        }
        if !reviews.is_empty() {
            warnings.push(format!(
                "A review of {service} runs now ({}). Its reviewer can read files that change.",
                reviews.join(", ")
            ));
        }
        // The first branch column: the commits that only the worktree has, and the commits that
        // only origin has.
        let column = state
            .as_ref()
            .and_then(|state| state.branches.first().copied().flatten());
        let data = ui::sync::SyncChoice {
            branch: format!("{}{work}", session::work::BRANCH),
            work,
            service: service.to_string(),
            base: session::work::base(&self.project),
            folder,
            behind: column.map(|(_, behind)| behind),
            ahead: column.map(|(ahead, _)| ahead),
            files: state.and_then(|state| state.files),
            warnings,
            root: self.project.root.clone(),
            env: self.project.environment(&self.tmux),
        };
        let Some(client) = self.client(service) else {
            return;
        };
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(ui::ask_sync(&Tmux::loopness(), &client, &data));
        });
        self.asking = Some(Asking::Sync(service.to_string(), receiver));
    }

    /// Show the close popup of the worktree of `service`. Only 1 popup shows at a time. The check of
    /// the worktree reads its folders, so it runs in the thread of the popup, not in the thread that
    /// draws the board.
    fn ask_close_tree(&mut self, service: &str) {
        // Only a work has worktree rows and sync cells.
        let work = self.project.work.clone().expect("a worktree is of a work");
        if self.asking.is_some() {
            return;
        }
        let (reviews, busy) = self.activity();
        let Some(client) = self.client(service) else {
            return;
        };
        let project = Project::new(
            self.project.root.clone(),
            self.project.config.clone(),
            self.project.work.clone(),
        );
        let env = self.project.environment(&self.tmux);
        let name = service.to_string();
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let answer = session::work::close_facts(&project, &work, &name).and_then(|facts| {
                let data = ui::worktree::CloseChoice {
                    work,
                    service: name,
                    folder: facts.folder,
                    branch: facts.branch,
                    files: facts.files,
                    commits: facts.commits,
                    commit_files: facts.commit_files,
                    reviews: facts
                        .services
                        .iter()
                        .flat_map(|service| reviews.get(service).cloned().unwrap_or_default())
                        .collect(),
                    busy: facts.services.iter().any(|service| busy.contains(service)),
                    services: facts.services,
                    root: project.root.clone(),
                    env,
                };
                ui::ask_close_tree(&Tmux::loopness(), &client, &data)
            });
            let _ = sender.send(answer);
        });
        self.asking = Some(Asking::CloseTree(service.to_string(), receiver));
    }

    /// Show the reviewers popup: the lead and each part of a review. Only 1 popup shows at a time.
    fn ask_reviewers(&mut self) {
        let result = self
            .project
            .root
            .join(format!(".loopness/state/popup-{}.json", std::process::id()));
        let data = match ui::reviewers::choice(&self.project.config, &self.clis, result) {
            Ok(data) => data,
            Err(error) => return self.tell(format!("codereview: {error:#}")),
        };
        let Some(client) = self.client("codereview") else {
            return;
        };
        let now: BTreeMap<String, Selection> = data
            .reviewers
            .iter()
            .map(|reviewer| {
                let model = &reviewer.model;
                (
                    reviewer.key.clone(),
                    Selection {
                        cli: model.cli.clone(),
                        model: model.model.clone(),
                        effort: model.effort.clone(),
                    },
                )
            })
            .collect();
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(ui::ask_reviewers(&Tmux::loopness(), &client, &data));
        });
        self.asking = Some(Asking::Reviewers(now, receiver));
    }

    /// Show the CLI, model and effort popup of `agent`. Only 1 popup shows at a time. The popup of
    /// `codereview` is the reviewers popup.
    fn ask_model(&mut self, agent: &str) {
        if self.asking.is_some() {
            return;
        }
        self.read_config();
        if agent == "codereview" {
            return self.ask_reviewers();
        }
        let result = self
            .project
            .root
            .join(format!(".loopness/state/popup-{}.json", std::process::id()));
        let running = self.cells.contains_key(agent);
        let data = match ui::model::choice(&self.project.config, &self.clis, agent, running, result)
        {
            Ok(data) => data,
            Err(error) => return self.tell(format!("{agent}: {error:#}")),
        };
        let Some(client) = self.client(agent) else {
            return;
        };
        let now = Selection {
            cli: data.cli.clone(),
            model: data.model.clone(),
            effort: data.effort.clone(),
        };
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(ui::ask_model(&Tmux::loopness(), &client, &data));
        });
        self.asking = Some(Asking::Model(agent.to_string(), now, receiver));
    }
}

/// Wait for the input of the pane for the time `period`. The loader of each row of `WAITS` of the
/// frame `shown` moves in that time. `started` is the start of the board: the loader has the frame of
/// the time since then. A frame of the loader is no pass of the board: a pass reads the size of the
/// terminal with a process. With no wait, this is 1 wait for the input.
fn next_input(
    input: &Receiver<Option<Vec<u8>>>,
    period: Duration,
    out: &mut impl Write,
    (shown, hover): (&frame::PaneFrame, Option<&str>),
    started: Instant,
) -> Result<Option<Vec<u8>>, RecvTimeoutError> {
    let until = Instant::now() + period;
    loop {
        let loaders = frame::loaders(shown, hover, started.elapsed());
        let rest = until.saturating_duration_since(Instant::now());
        if loaders.is_empty() {
            return input.recv_timeout(rest);
        }
        // A terminal that went away ends the input too.
        let _ = write!(out, "{loaders}").and_then(|()| out.flush());
        let received = input.recv_timeout(rest.min(FRAME));
        if rest <= FRAME || received != Err(RecvTimeoutError::Timeout) {
            return received;
        }
    }
}

/// `loopness board watch`: the program of the board pane.
pub fn watch(cwd: &Path) -> Result<()> {
    let project = session::project(cwd, None)?;
    let catalog = catalog::clis_without_caches()?;
    let clis = catalog.with_account_lists();
    let tmux = Tmux::loopness();
    let saved = ui::stty(&["-g"])?;
    // No line mode, no echo, no signals and no flow control, as in a popup (`src/ui/mod.rs`).
    ui::stty(&[
        "-icanon", "-echo", "-isig", "-ixon", "min", "1", "time", "0",
    ])?;
    let mut out = crate::output::Stdout;
    // Hide the cursor, write no text past the right edge, and ask for the presses and each
    // movement of the mouse in the SGR form. tmux 3.7c sends a press, the wheel and a movement to
    // the program of a pane that asks for them, also when the pane is not the active pane.
    let _ = write!(out, "\x1b[?25l\x1b[?7l\x1b[?1000h\x1b[?1003h\x1b[?1006h");
    let waits = Arc::new(Store::new(project.state()));
    let store: GitStore = Arc::new(Mutex::new((BTreeMap::new(), Vec::new(), BTreeMap::new())));
    let (wake, woken) = mpsc::channel();
    let (sender, added) = mpsc::channel();
    {
        let project = Project::new(
            project.root.clone(),
            project.config.clone(),
            project.work.clone(),
        );
        std::thread::spawn(move || watch_messages(project, added));
    }
    {
        let project = Project::new(
            project.root.clone(),
            project.config.clone(),
            project.work.clone(),
        );
        let store = Arc::clone(&store);
        std::thread::spawn(move || watch_git(project, store, woken));
    }
    {
        let project = Project::new(
            project.root.clone(),
            project.config.clone(),
            project.work.clone(),
        );
        let waits = Arc::clone(&waits);
        let sender = sender.clone();
        std::thread::spawn(move || watch_commits(project, waits, sender));
    }
    {
        let project = Project::new(
            project.root.clone(),
            project.config.clone(),
            project.work.clone(),
        );
        let waits = Arc::clone(&waits);
        let sender = sender.clone();
        std::thread::spawn(move || watch_pulls(project, waits, sender));
    }
    let newer: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    {
        let newer = Arc::clone(&newer);
        std::thread::spawn(move || watch_version(newer));
    }
    {
        let catalog = catalog.clone();
        std::thread::spawn(move || watch_models(catalog));
    }
    let input = read_input();
    let titles = git::titles(&project.config);
    let version = version();
    let base = session::work::base(&project);
    let folder = project
        .work
        .as_deref()
        .map(|work| for_person(&session::work::folder(&project.root, work)))
        .unwrap_or_default();
    let mut watch = Watch {
        wake,
        sender,
        worktrees: BTreeMap::new(),
        runtimes: runtimes(&project.config, &clis),
        project,
        tmux,
        catalog,
        clis,
        board: Board::default(),
        cells: BTreeMap::new(),
        main_cells: BTreeMap::new(),
        scroll: 0,
        services_scroll: 0,
        waits_scroll: 0,
        ship: None,
        message: None,
        opening: Vec::new(),
        asking: None,
        state_at: None,
        fast_until: None,
        pointer: None,
        hover_until: Instant::now(),
        title_tip: None,
    };
    let started = Instant::now();
    let mut pending = Vec::new();
    let mut last = String::new();
    let mut last_size = None;
    let mut size = None;
    let mut size_at: Option<Instant> = None;
    let mut resized_until: Option<Instant> = None;
    // The rows and the close cells of the last frame give the buttons at the pointer: the frame of
    // this pass has the same rows.
    let mut previous: Option<frame::PaneFrame> = None;
    loop {
        watch.collect();
        watch.refresh(&waits);
        // Each movement of the mouse is a pass: read the size (a `stty` process) only each
        // `SIZE_PERIOD`.
        if size_at.is_none_or(|at| at.elapsed() >= SIZE_PERIOD) {
            size = ui::terminal_size();
            size_at = Some(Instant::now());
        }
        let (width, height) = size.unwrap_or((40, 30));
        // tmux can reflow the screen of the pane after the program drew its frame for a new size
        // (seen with tmux 3.7c when a new pane opened). So after a new size, the pane draws its
        // full frame again for some seconds.
        if size != last_size {
            last_size = size;
            resized_until = Some(Instant::now() + RESIZE_PERIOD);
        }
        if resized_until.is_some_and(|until| Instant::now() < until) {
            last.clear();
        }
        let (states, lines, worktrees) =
            store.lock().map(|store| store.clone()).unwrap_or_default();
        watch.worktrees.clone_from(&worktrees);
        let newer = newer.lock().map(|newer| newer.clone()).unwrap_or_default();
        let message = watch
            .message
            .as_ref()
            .map(|(text, _)| text.clone())
            .unwrap_or_default();
        let opened: Vec<&str> = watch.cells.keys().map(String::as_str).collect();
        let tips = frame::Tips {
            board: &watch.board,
            opened: &opened,
            runtimes: &watch.runtimes,
            agents: &AGENTS,
            worktrees: watch.project.work.as_ref().map(|_| &worktrees),
            base: &base,
        };
        let (hover, tooltip) = watch.hover_and_tooltip(previous.as_ref(), width, &tips);
        let list = Services {
            rows: rows(
                &watch.project.root,
                &watch.project.config,
                (&watch.cells, &watch.main_cells),
                &states,
            ),
            agents: &AGENTS,
            titles: &titles,
            width,
            color: true,
            version: &version,
            newer: newer.as_deref(),
            message: &message,
            buttons: true,
            hover: hover.as_deref(),
            tooltip: &tooltip,
            work: watch.project.work.as_deref().map(|name| frame::WorkRows {
                name,
                folder: &folder,
                worktrees: &worktrees,
            }),
        };
        let shown = frame::pane(
            &watch.board,
            &lines,
            &list,
            &watch.wait_list(&waits),
            height,
            watch.scroll,
            watch.services_scroll,
        );
        watch.scroll = shown.scroll;
        watch.services_scroll = shown.services_scroll;
        watch.waits_scroll = shown.waits_scroll;
        if !ui::draw(&mut out, &shown.lines, height, &mut last) {
            break;
        }
        let period = next_period(
            watch.next_read(),
            Instant::now(),
            resized_until,
            watch.pointer.map(|_| watch.hover_until),
            (
                watch.title_tip.as_ref().map(|(_, until)| *until),
                seconds_now(),
            ),
        );
        let received = next_input(
            &input,
            period,
            &mut out,
            (&shown, hover.as_deref()),
            started,
        );
        previous = Some(shown);
        let shown = previous.as_ref().expect("the frame of this pass");
        match received {
            Ok(Some(chunk)) => {
                pending.extend_from_slice(&chunk);
                let (events, rest) = dialog::events(&pending);
                pending = rest;
                for event in events {
                    on_event(
                        &mut watch,
                        event,
                        (width, height),
                        size,
                        &mut size_at,
                        shown,
                    );
                }
            }
            Ok(None) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
    let _ = write!(
        out,
        "\x1b[?1006l\x1b[?1003l\x1b[?1000l\x1b[?7h\x1b[?25h\x1b[0m"
    );
    let _ = out.flush();
    let _ = ui::stty(&[saved.trim()]);
    Ok(())
}
