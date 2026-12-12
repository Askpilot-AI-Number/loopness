//! The board pane: `board pane open|close`, `board show`, and `board watch`, the program of the
//! pane (`docs/scenarios/board.md`).
//!
//! The board pane is a side pane at the right of the Architect pane. It has no agent, so the
//! messages and `pane list` do not see it. Its program draws the task list and the service list,
//! and it reads the mouse: the wheel, a click on a service, a click on the close cell of a task.

use crate::agentcli::{AGENT, TITLE, WAITING};
use crate::board::frame::{self, Cell, GitLine, ServiceRow, Services};
use crate::board::git::{self, State};
use crate::board::{self, Board};
use crate::config::{self, Config};
use crate::mux::{Mux, PaneId, PaneSpec, Tmux};
use crate::session::{self, Project, agent_window, apply_tree, layout, panes};
use crate::ui::{self, dialog};
use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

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
/// The time of the full frames after a new size of the pane.
const RESIZE_PERIOD: Duration = Duration::from_secs(3);
/// How long a message of the pane stays in the last row.
const MESSAGE_TIME: Duration = Duration::from_secs(30);

/// The program of the board pane, with the environment of the loopness server.
fn spec(tmux: &Tmux, root: &Path) -> Result<PaneSpec> {
    let program = std::env::current_exe().context("cannot find the loopness program")?;
    Ok(PaneSpec {
        dir: root.to_path_buf(),
        command: vec![
            program.to_string_lossy().into_owned(),
            "board".to_string(),
            "watch".to_string(),
        ],
        env: tmux.pane_environment(),
    })
}

/// Open the board pane at the right of the Architect pane, with the same height.
pub fn place(tmux: &Tmux, root: &Path, architect: &PaneId) -> Result<PaneId> {
    let pane = tmux.split(architect, true, Some(WIDTH_PERCENT), &spec(tmux, root)?)?;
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
            tmux.respawn(&board.id, &spec(&tmux, &project.root)?)?;
            println!("The board pane starts again ({}).", board.id.0);
        } else {
            println!("The board pane is open already ({}).", board.id.0);
        }
        return Ok(());
    }
    let Some(architect) = panes::pane_of(&panes, "architect") else {
        bail!("the session has no pane of the Architect");
    };
    let pane = place(&tmux, &project.root, &architect.id)?;
    println!("The board pane is open ({}).", pane.0);
    Ok(())
}

/// `loopness board pane close`: the Architect gets the width of the board.
pub fn close(cwd: &Path) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let (window, panes) = agent_window(&tmux, project.session())?;
    let Some(board) = session::board_of(&panes) else {
        println!("The board pane is not open.");
        return Ok(());
    };
    let (text, width, height) = tmux.layout(&window)?;
    let after = layout::remove(layout::parse(&text)?, panes::number(&board.id));
    tmux.kill_pane(&board.id)?;
    if let Some(mut tree) = after {
        // tmux alone gives the space of the pane to 1 neighbor: the tree gives it to each one.
        let _ = apply_tree(&tmux, &window, &mut tree, width, height);
    }
    println!("The board pane is closed. `loopness board pane open` opens it again.");
    Ok(())
}

/// The state of the pane of each agent: waits, a live pane, or no pane. With its pane ID.
fn pane_states(tmux: &Tmux, session: &str) -> BTreeMap<String, (Cell, PaneId)> {
    let Ok(panes) = tmux.panes(session, &[AGENT, WAITING]) else {
        return BTreeMap::new();
    };
    panes
        .into_iter()
        .filter(|pane| !pane.options[0].is_empty() && !pane.dead)
        .map(|pane| {
            let cell = if pane.options[1] == "1" {
                Cell::Waiting
            } else {
                Cell::Open
            };
            (pane.options[0].clone(), (cell, pane.id))
        })
        .collect()
}

fn version() -> String {
    format!("loopness v{}", env!("CARGO_PKG_VERSION"))
}

/// The service rows of the list.
fn rows<'a>(
    config: &'a Config,
    cells: &BTreeMap<String, (Cell, PaneId)>,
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
        pane_states(&tmux, project.session())
    } else {
        BTreeMap::new()
    };
    let titles = git::titles(config);
    let options = frame::Tasks {
        width,
        color,
        done: false,
        head: None,
        closes: false,
    };
    let (mut lines, _) = frame::tasks(&board::load(root)?, &git::lines(root, config), &options);
    lines.extend(frame::services(&Services {
        rows: rows(config, &cells, &states),
        agents: &AGENTS,
        titles: &titles,
        width,
        color,
        version: &version(),
        message: "",
    }));
    for line in lines {
        println!("{line}");
    }
    Ok(())
}

/// The git state that a thread of the pane keeps: the state of each service, and the GIT section.
type GitStore = Arc<Mutex<(BTreeMap<String, State>, Vec<GitLine>)>>;

/// The thread of the git state: the local state at once, and after each fetch.
fn watch_git(root: PathBuf, config: Config, store: GitStore) {
    let mut fetched = BTreeMap::new();
    let mut fetched_at: Option<Instant> = None;
    loop {
        let update = |fetched: &BTreeMap<String, bool>| {
            let states = git::states(&root, &config, fetched);
            let lines = git::lines(&root, &config);
            if let Ok(mut store) = store.lock() {
                *store = (states, lines);
            }
        };
        update(&fetched);
        if fetched_at.is_none_or(|at| at.elapsed() >= FETCH_PERIOD) {
            fetched = git::fetch_all(&root, &config);
            fetched_at = Some(Instant::now());
            update(&fetched);
        }
        std::thread::sleep(GIT_PERIOD);
    }
}

/// The thread of the commit check of the SHIP tasks.
fn watch_commits(root: PathBuf, config: Config) {
    loop {
        let _ = board::commits(&root, &config);
        std::thread::sleep(COMMIT_PERIOD);
    }
}

/// The thread that reads the input of the terminal. None: the terminal went away.
fn read_input() -> Receiver<Option<Vec<u8>>> {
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

/// The state of the program of the pane between 2 frames.
struct Watch {
    project: Project,
    tmux: Tmux,
    board: Board,
    cells: BTreeMap<String, (Cell, PaneId)>,
    scroll: usize,
    message: Option<(String, Instant)>,
    /// The `pane open` commands that run now.
    opening: Vec<(String, Child)>,
    /// The question of a close cell that shows now: the task and the answer.
    asking: Option<(String, Receiver<Result<i32>>)>,
    state_at: Option<Instant>,
    fast_until: Option<Instant>,
}

impl Watch {
    fn tell(&mut self, text: String) {
        self.message = Some((text, Instant::now()));
    }

    /// Collect the `pane open` commands that ended, and the answer of the question.
    fn collect(&mut self) {
        let mut ended = Vec::new();
        self.opening
            .retain_mut(|(service, child)| match child.try_wait() {
                Ok(None) => true,
                Ok(Some(status)) => {
                    if !status.success() {
                        let mut text = String::new();
                        if let Some(mut error) = child.stderr.take() {
                            let _ = error.read_to_string(&mut text);
                        }
                        let last = text.lines().rev().find(|line| !line.trim().is_empty());
                        let cause = last
                            .map(|line| line.trim_start_matches("loopness: ").to_string())
                            .unwrap_or_else(|| "the pane did not open".to_string());
                        ended.push(format!("{service}: {cause}"));
                    }
                    false
                }
                Err(_) => false,
            });
        for text in ended {
            self.tell(text);
        }
        if let Some((id, answer)) = &self.asking {
            let id = id.clone();
            match answer.try_recv() {
                Ok(answer) => {
                    self.asking = None;
                    if answer.ok() == Some(dialog::YES) {
                        if let Err(error) = board::remove_item(&self.project.root, &id) {
                            self.tell(format!("{id}: {error:#}"));
                        }
                        self.state_at = None;
                    }
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.asking = None,
            }
        }
        if self
            .message
            .as_ref()
            .is_some_and(|(_, at)| at.elapsed() >= MESSAGE_TIME)
        {
            self.message = None;
        }
    }

    /// The time until the next read of the state.
    fn period(&self) -> Duration {
        let fast = self.fast_until.is_some_and(|until| Instant::now() < until)
            || self.asking.is_some()
            || !self.opening.is_empty();
        if fast { FAST } else { STATE_PERIOD }
    }

    /// Read the board file and the panes when the period ended.
    fn refresh(&mut self) {
        if self.state_at.is_some_and(|at| at.elapsed() < self.period()) {
            return;
        }
        match board::load(&self.project.root) {
            Ok(board) => self.board = board,
            Err(error) => self.tell(format!("{error:#}")),
        }
        self.cells = pane_states(&self.tmux, self.project.session());
        self.state_at = Some(Instant::now());
    }

    /// A press of the left mouse button at the column `x` and the row `y` of the pane.
    fn press(&mut self, x: usize, y: usize, width: usize, shown: &frame::PaneFrame) {
        if let Some(id) = shown.closes.get(&y) {
            if x.abs_diff(frame::close_column(width)) <= 1 {
                self.ask_remove(id.clone());
                return;
            }
        }
        let Some(key) = shown.rows.get(&y).cloned() else {
            return;
        };
        // The Architect and codereview have no service pane to open.
        if AGENTS.contains(&key.as_str()) {
            return;
        }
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
        let program = match std::env::current_exe() {
            Ok(program) => program,
            Err(error) => return self.tell(format!("{key}: {error}")),
        };
        // A person clicked: the pane opens with no sender.
        let child = Command::new(program)
            .args(["pane", "open", &key])
            .current_dir(&self.project.root)
            .env_remove(crate::agentcli::ENV_AGENT)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn();
        match child {
            Ok(child) => {
                self.opening.push((key, child));
                self.fast_until = Some(Instant::now() + FAST_PERIOD);
                self.state_at = None;
            }
            Err(error) => self.tell(format!("{key}: cannot start loopness pane open: {error}")),
        }
    }

    /// Ask the question of the close cell of the task `id` in a popup. A thread waits for the
    /// answer, so the pane keeps its updates. Only 1 question shows at a time.
    fn ask_remove(&mut self, id: String) {
        if self.asking.is_some() {
            return;
        }
        let client = self
            .tmux
            .clients(self.project.session())
            .ok()
            .and_then(|clients| clients.into_iter().next());
        let Some(client) = client else {
            return self.tell(format!("{id}: no tmux client for the question"));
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
        self.asking = Some((id, receiver));
    }
}

/// `loopness board watch`: the program of the board pane.
pub fn watch(cwd: &Path) -> Result<()> {
    let project = session::project(cwd, None)?;
    let tmux = Tmux::loopness();
    let saved = ui::stty(&["-g"])?;
    // No line mode, no echo, no signals and no flow control, as in a popup (`src/ui/mod.rs`).
    ui::stty(&[
        "-icanon", "-echo", "-isig", "-ixon", "min", "1", "time", "0",
    ])?;
    let mut out = std::io::stdout();
    // Hide the cursor, write no text past the right edge, and ask for the presses of the mouse in
    // the SGR form. tmux 3.7c sends a press and the wheel to the program of a pane that asks for
    // them, also when the pane is not the active pane.
    let _ = write!(out, "\x1b[?25l\x1b[?7l\x1b[?1000h\x1b[?1006h");
    let store: GitStore = Arc::new(Mutex::new((BTreeMap::new(), Vec::new())));
    {
        let (root, config, store) = (
            project.root.clone(),
            project.config.clone(),
            Arc::clone(&store),
        );
        std::thread::spawn(move || watch_git(root, config, store));
    }
    {
        let (root, config) = (project.root.clone(), project.config.clone());
        std::thread::spawn(move || watch_commits(root, config));
    }
    let input = read_input();
    let titles = git::titles(&project.config);
    let version = version();
    let mut watch = Watch {
        project,
        tmux,
        board: Board::default(),
        cells: BTreeMap::new(),
        scroll: 0,
        message: None,
        opening: Vec::new(),
        asking: None,
        state_at: None,
        fast_until: None,
    };
    let mut pending = Vec::new();
    let mut last = String::new();
    let mut last_size = None;
    let mut resized_until: Option<Instant> = None;
    loop {
        watch.collect();
        watch.refresh();
        let size = ui::terminal_size();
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
        let (states, lines) = store.lock().map(|store| store.clone()).unwrap_or_default();
        let message = watch
            .message
            .as_ref()
            .map(|(text, _)| text.clone())
            .unwrap_or_default();
        let list = Services {
            rows: rows(&watch.project.config, &watch.cells, &states),
            agents: &AGENTS,
            titles: &titles,
            width,
            color: true,
            version: &version,
            message: &message,
        };
        let shown = frame::pane(&watch.board, &lines, &list, height, watch.scroll);
        watch.scroll = shown.scroll;
        if !ui::draw(&mut out, &shown.lines, height, &mut last) {
            break;
        }
        let period = if resized_until.is_some_and(|until| Instant::now() < until) {
            FAST
        } else {
            watch.period()
        };
        match input.recv_timeout(period) {
            Ok(Some(chunk)) => {
                pending.extend_from_slice(&chunk);
                let (events, rest) = dialog::events(&pending);
                pending = rest;
                for event in events {
                    match event {
                        dialog::Event::Press(x, y) => watch.press(x, y, width, &shown),
                        dialog::Event::Scroll(dialog::Scroll::Rows(rows)) => {
                            watch.scroll = watch.scroll.saturating_add_signed(rows as isize);
                        }
                        _ => {}
                    }
                }
            }
            Ok(None) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
    let _ = write!(out, "\x1b[?1006l\x1b[?1000l\x1b[?7h\x1b[?25h\x1b[0m");
    let _ = out.flush();
    let _ = ui::stty(&[saved.trim()]);
    Ok(())
}
