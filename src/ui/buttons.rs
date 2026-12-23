//! The buttons of the title line of an agent pane (`docs/scenarios/buttons.md`).
//!
//! A button is a mouse range of tmux (`#[range=control|N]`). A click on it runs the mouse binding
//! `MouseDown1ControlN` of the loopness server, which runs the hidden command
//! `loopness button ACTION PANE CLIENT` in the background. The command has the environment of the
//! server, so it finds the same server (checked with tmux 3.7c). It always ends with exit code 0:
//! tmux shows each other exit code as a box over the pane. A refusal shows in a popup.

use crate::access::{ENV_PROGRAM, MARK};
use crate::agentcli::{AGENT, STATE};
use crate::config;
use crate::messaging::log;
use crate::mux::{Mux, PaneId, PaneInfo, Tmux};
use crate::session::reviewer::{LEAD, PART};
use crate::session::work::OPTION as WORK;
use crate::session::{
    self, BOARD, BOX, Project, agent_window, panes, position, reviewer, shell_quote,
};
use crate::ui::{self, dialog::Popup};
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};

/// The oldest tmux with the mouse ranges of the title line: `control0` to `control9` came in tmux
/// 3.7 (the CHANGES file of tmux).
pub const MIN_TMUX: &str = "3.7";
/// The session option that holds the root of the project, for a click.
pub const ROOT: &str = "@loopness-root";
/// The pane option of the board pane with the number of the panes that wait for a person: the
/// "needs you" icon shows it.
pub const NEEDS_YOU: &str = "@loopness-needs-you";
/// The colors of the "needs you" icon: with 1 pane or more, and with 0.
const RED: &str = "#ff0000";
const GREY: &str = "#585858";

/// The action of a button. The board pane has 3 buttons of its own: clear, log and the "needs you"
/// icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Action {
    Close,
    Minimize,
    Zoom,
    Move,
    ClearBoard,
    Log,
    Back,
    NeedsYou,
}

const ACTIONS: [Action; 8] = [
    Action::Close,
    Action::Minimize,
    Action::Zoom,
    Action::Move,
    Action::ClearBoard,
    Action::Log,
    Action::Back,
    Action::NeedsYou,
];

impl Action {
    fn name(self) -> &'static str {
        match self {
            Action::Close => "close",
            Action::Minimize => "minimize",
            Action::Zoom => "zoom",
            Action::Move => "move",
            Action::ClearBoard => "clear-board",
            Action::Log => "log",
            Action::Back => "back",
            Action::NeedsYou => "needs-you",
        }
    }

    /// The mouse range of the button, from 0 to 9.
    fn control(self) -> u8 {
        match self {
            Action::Close => 0,
            Action::Minimize => 1,
            Action::Zoom => 2,
            Action::Move => 3,
            Action::ClearBoard => 4,
            Action::Log => 5,
            Action::Back => 6,
            Action::NeedsYou => 7,
        }
    }

    /// The colors of the window buttons of macOS. macOS has no move button: move has its blue. The
    /// clear button of the board has the red of close, and the log button is magenta.
    fn color(self) -> &'static str {
        match self {
            Action::Close | Action::ClearBoard => "#ff5f57",
            Action::Minimize => "#febc2e",
            Action::Zoom => "#28c840",
            Action::Move => "#0a84ff",
            Action::Log => "#ff00ff",
            Action::Back => "#0a84ff",
            Action::NeedsYou => RED,
        }
    }
}

/// 1 button: its mouse range, 1 cell in its color, and 1 space of padding at each side. When the
/// format `state` is true, the padding has the color too.
fn button(action: Action, state: Option<&str>) -> String {
    let start = format!(
        "#[range=control|{}]#[fg={}]",
        action.control(),
        action.color()
    );
    match state {
        None => format!("{start} #[reverse] #[noreverse] #[norange]"),
        Some(state) => format!(
            "{start}#{{?{state},#[reverse],}} #[reverse] #{{?{state},,#[noreverse]}} #[noreverse]#[norange]"
        ),
    }
}

/// The "needs you" icon: 1 space, the number of the pane option `NEEDS_YOU`, 1 space. The number 0
/// and no number are false in a condition of a format (checked with tmux 3.7c).
fn icon() -> String {
    format!(
        "#[range=control|{}]#[fg=#ffffff]#{{?{NEEDS_YOU},#[bg={}]#[bold],#[bg={GREY}]}} #{{?{NEEDS_YOU},#{{{NEEDS_YOU}}},0}} #[norange]",
        Action::NeedsYou.control(),
        Action::NeedsYou.color()
    )
}

/// The title line of an agent pane with the buttons: close, minimize and zoom at the left, then
/// the title and the model, and move at the right end. The Architect has no move button. After the
/// move button come 1 space and 2 lines of the border, so the right end has the space of the left.
/// The board pane has its clear and log buttons at the left, and the "needs you" icon at the right
/// end.
pub fn border_format() -> String {
    let left = format!(
        " {}{}{} ",
        button(Action::Close, None),
        button(Action::Minimize, Some("#{e|<=:#{pane_height},1}")),
        button(Action::Zoom, Some("window_zoomed_flag")),
    );
    let board = format!(
        " {}{} ",
        button(Action::ClearBoard, None),
        button(Action::Log, None)
    );
    let right = format!(" {} #[default]══", button(Action::Move, None));
    let board_right = format!(" {}#[default] ══", icon());
    format!(
        "#[bold]#{{?{AGENT},{left},#{{?{BOARD},{board},}}}}#[fg=default]#{{@loopness-title}}#[nobold]\
         #{{?@loopness-model, (#{{@loopness-model}}),}} #[align=right]\
         #{{?{AGENT},#{{?#{{==:#{{{AGENT}}},architect}},,{right}}},#{{?{BOARD},{board_right},}}}}"
    )
}

/// The title line of a hidden window (a reviewer and its parts): the back button, then the title
/// and the model.
pub fn hidden_format() -> String {
    format!(
        "#[bold] {} #[fg=default]#{{@loopness-title}}#[nobold]#{{?@loopness-model, (#{{@loopness-model}}),}} ",
        button(Action::Back, None)
    )
}

/// Bind a click on each button to the hidden command `button`, and a right-click to the hidden
/// command `tooltip`: tmux runs no command for a pointer on a border with no click. A right-click
/// on a mouse range runs `MouseDown3ControlN` (checked with tmux 3.7c).
pub fn bind(tmux: &Tmux) -> Result<()> {
    let program = std::env::current_exe().context("cannot find the loopness program")?;
    let program = shell_quote(&program.to_string_lossy());
    for action in ACTIONS {
        for (key, command) in [("MouseDown1", "button"), ("MouseDown3", "tooltip")] {
            // The mark of a program command, as an assignment of `sh` (checked with tmux 3.7c).
            let line = format!(
                "{ENV_PROGRAM}={MARK} {program} {command} {} '#{{pane_id}}' '#{{client_name}}'",
                action.name()
            );
            tmux.bind_mouse(&format!("{key}Control{}", action.control()), &line)?;
        }
    }
    Ok(())
}

/// The mouse event of no real button (255) that wakes the program of the board pane: it then reads
/// the tooltip at once. `send-keys -l` types it into the pane (checked with tmux 3.7c).
const WAKE: &str = "\x1b[<255;1;1M";

/// The text of the tooltip of a button of the pane of `agent` in `session`.
fn tooltip_text(action: Action, agent: &str, session: &str) -> String {
    match action {
        Action::Close if agent == "architect" => {
            format!("Close the full session {session}: each pane stops. A question comes first.")
        }
        Action::Close => format!("Close the pane of {agent}. A question comes first."),
        Action::Minimize => {
            format!("Minimize the pane of {agent} to 1 row. A second click gives its height back.")
        }
        Action::Zoom => {
            format!("Zoom the pane of {agent}: it fills the window. A second click ends the zoom.")
        }
        Action::Move => format!("Move the pane of {agent}: click a place on the map."),
        Action::ClearBoard => "Remove each task of the board. A question comes first.".to_string(),
        Action::Log => "Show the loop log of this session.".to_string(),
        Action::Back => "Show the window of the agents again.".to_string(),
        Action::NeedsYou => "Show the panes that wait for you.".to_string(),
    }
}

/// The hidden command `tooltip`: a right-click on a button of the pane `pane` in the client
/// `client`. The board pane of the session shows the tooltip, else the message line of the client.
/// It always ends with exit code 0, as `button`.
pub fn tooltip(action: Action, pane: &str, client: &str) {
    let tmux = Tmux::loopness();
    let _ = show_tooltip(&tmux, action, &PaneId(pane.to_string()), client);
}

fn show_tooltip(tmux: &Tmux, action: Action, pane: &PaneId, client: &str) -> Result<()> {
    let facts = tmux.display(&pane.0, &format!("#{{session_name}}\t#{{{AGENT}}}"))?;
    let (session, agent) = facts.split_once('\t').unwrap_or((&facts, ""));
    let text = tooltip_text(action, agent, session);
    let (_, panes) = agent_window(tmux, session)?;
    let Some(board) = crate::session::board_of(&panes).filter(|board| !board.dead) else {
        return tmux.message(client, &text);
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|time| time.as_secs_f64())
        .unwrap_or(0.0);
    tmux.set_pane_option(
        &board.id,
        crate::board::pane::TOOLTIP,
        &format!("{now:.3}\t{text}"),
    )?;
    // In copy mode, tmux gives the keys to the copy mode, not to the program: no wake event then.
    // The board reads the tooltip at its next read of the state.
    if tmux.display(&board.id.0, "#{pane_in_mode}")? == "1" {
        return Ok(());
    }
    tmux.send_text(&board.id, WAKE)
}

/// The hidden command `button`: a click on a button of the pane `pane` in the client `client`.
pub fn click(action: Action, pane: &str, client: &str) {
    let tmux = Tmux::loopness();
    let pane = PaneId(pane.to_string());
    if let Err(error) = act(&tmux, action, &pane, client) {
        let popup = Popup::Refusal {
            title: format!("{} is not permitted", capital(action.name())),
            reason: capital(&format!("{error:#}")),
        };
        // With no popup, nothing can tell the person.
        let _ = ui::ask(&tmux, client, &popup);
    }
}

fn capital(text: &str) -> String {
    text.chars()
        .take(1)
        .flat_map(char::to_uppercase)
        .chain(text.chars().skip(1))
        .collect()
}

fn act(tmux: &Tmux, action: Action, pane: &PaneId, client: &str) -> Result<()> {
    let format = format!(
        "#{{session_name}}\t#{{window_id}}\t#{{{AGENT}}}\t#{{{ROOT}}}\t#{{{STATE}}}\t#{{pane_dead}}\t#{{{BOX}}}\t#{{{LEAD}}}\t#{{{WORK}}}"
    );
    let facts = tmux.display(&pane.0, &format)?;
    let [
        session,
        window,
        agent,
        root,
        state,
        dead,
        review_box,
        lead,
        work,
    ] = facts.split('\t').collect::<Vec<_>>()[..]
    else {
        bail!("tmux gave no facts for the pane {}: {facts}", pane.0);
    };
    let work = Some(work.to_string()).filter(|work| !work.is_empty());
    let files = session::work::state(Path::new(root), work.as_deref());
    let busy = [state, dead] == ["busy", "0"];
    match action {
        Action::Close if agent == "architect" => {
            close_session(tmux, session, client, (root, work), &files)
        }
        Action::Close if review_box == "1" => close_reviewer(tmux, client, root, agent),
        Action::Back => back(tmux, session, agent, lead),
        Action::Close => close_agent(tmux, client, root, agent, work, busy),
        Action::Minimize => {
            let message = panes::toggle_minimize(tmux, window, pane, agent)?;
            tmux.message(client, &message)
        }
        Action::Zoom => tmux.zoom(pane),
        Action::Move => move_pane(tmux, session, window, pane, client),
        Action::ClearBoard => clear_board(tmux, client, &files),
        Action::Log => ui::show_log(tmux, client, &log::path(&files)),
        Action::NeedsYou => needs_you(tmux, session, client),
    }
}

/// The "needs you" icon: the list of the panes of `session` that wait for a person. The pane of the
/// row that the person clicks gets the focus.
fn needs_you(tmux: &Tmux, session: &str, client: &str) -> Result<()> {
    let mut waiting: Vec<(String, PaneId)> = session::waiting_panes(tmux, session)?
        .into_iter()
        .map(|pane| (row_text(tmux, &pane), pane.id))
        .collect();
    waiting.sort_by(|a, b| a.0.cmp(&b.0));
    let popup = Popup::NeedsYou {
        panes: waiting.iter().map(|(text, _)| text.clone()).collect(),
    };
    let answer = ui::ask(tmux, client, &popup)?;
    let row = usize::try_from(answer - ui::dialog::CHOICE).ok();
    let Some((text, pane)) = row.and_then(|row| waiting.get(row)) else {
        return Ok(());
    };
    // The popup can stay open for a long time, and the error of tmux has only the ID of the pane.
    if tmux.focus(pane).is_err() {
        bail!("the pane of {text} closed. Click the icon again for a new list.");
    }
    Ok(())
}

/// The text of the row of a pane that waits: the name of its agent, or the reviewer and the part.
fn row_text(tmux: &Tmux, pane: &PaneInfo) -> String {
    let option = |name: &str| tmux.pane_option(&pane.id, name).ok().flatten();
    match (option(LEAD), option(PART)) {
        (Some(lead), Some(part)) => format!("{lead} · {part}"),
        _ => pane.options[0].clone(),
    }
}

/// The close button of a reviewer: a question, then the close of the reviewer in the project
/// `root`.
fn close_reviewer(tmux: &Tmux, client: &str, root: &str, agent: &str) -> Result<()> {
    let popup = Popup::Question {
        question: format!("Close the reviewer {agent}?"),
        detail: "Its lead and its parts stop. The files of the review stay.".to_string(),
    };
    if ui::ask(tmux, client, &popup)? != ui::dialog::YES {
        return Ok(());
    }
    let message = reviewer::close_in(Path::new(root), agent, true)?;
    tmux.message(client, &message)
}

/// The back button: the pane of `agent` gets the focus, or the window of the agents when the pane
/// is not there. A part shows the box of its `lead`.
fn back(tmux: &Tmux, session: &str, agent: &str, lead: &str) -> Result<()> {
    let name = if lead.is_empty() { agent } else { lead };
    let (_, panes) = agent_window(tmux, session)?;
    match panes::pane_of(&panes, name) {
        Some(found) => tmux.focus(&found.id),
        None => tmux.focus(&PaneId(format!("={session}:{}", session::WINDOW))),
    }
}

/// The close button of an agent: a question, then the close of its pane. A `busy` agent stops
/// its work.
fn close_agent(
    tmux: &Tmux,
    client: &str,
    root: &str,
    agent: &str,
    work: Option<String>,
    busy: bool,
) -> Result<()> {
    let question = if busy {
        format!("{agent} is busy. Stop its work and close the pane?")
    } else {
        format!("Close {agent}?")
    };
    let popup = Popup::Question {
        question,
        detail: String::new(),
    };
    if ui::ask(tmux, client, &popup)? != ui::dialog::YES {
        return Ok(());
    }
    let root = PathBuf::from(root);
    let project = Project::new(root.clone(), config::load(&root)?, work);
    // The agent can start its work while the question is open.
    let again = "Click the close button again to stop its work.";
    let message = panes::close_pane(&project, tmux, agent, (!busy).then_some(again))?;
    tmux.message(client, &message)
}

/// The button that clears the board: a question, then each task of the board of the state
/// folder `files` goes to the archive.
fn clear_board(tmux: &Tmux, client: &str, files: &Path) -> Result<()> {
    let popup = Popup::Question {
        question: "Remove each task of the board?".to_string(),
        detail: "The tasks go to the archive.".to_string(),
    };
    if ui::ask(tmux, client, &popup)? != ui::dialog::YES {
        return Ok(());
    }
    let count = crate::board::clear_root(files)?;
    let tasks = if count == 1 { "task" } else { "tasks" };
    tmux.message(
        client,
        &format!("The board is clear: {count} {tasks} moved to the archive."),
    )
}

/// The close button of the Architect: a question, then the end of the full session.
fn close_session(
    tmux: &Tmux,
    session: &str,
    client: &str,
    (root, work): (&str, Option<String>),
    files: &Path,
) -> Result<()> {
    let (_, panes) = agent_window(tmux, session)?;
    let busy: Vec<&str> = panes
        .iter()
        .filter(|pane| pane.options[1] == "busy" && !pane.dead)
        .map(|pane| pane.options[0].as_str())
        .collect();
    let mut detail = match busy.len() {
        0 => String::new(),
        1 => format!("1 agent works now, and its work stops: {}. ", busy[0]),
        count => format!(
            "{count} agents work now, and their work stops: {}. ",
            busy.join(", ")
        ),
    };
    detail.push_str(
        "Each pane stops. The files stay. The next start of `loopness` restores the session.",
    );
    let popup = Popup::Question {
        question: format!("Close the full session {session}?"),
        detail,
    };
    if ui::ask(tmux, client, &popup)? == ui::dialog::YES {
        // As `loopness --stop`: the lock, then the workspace, which the next start restores
        // (`docs/scenarios/workspace.md`).
        let _lock = session::workspace::lock(files);
        let _ = session::workspace::save_at(tmux, Path::new(root), work);
        // Write the line before the end: this command is a job of the tmux server, and a server with
        // no session ends with its jobs.
        log::write(
            files,
            &format!("the session {session} stopped with the close button of the Architect"),
        );
        tmux.kill_session(session)?;
    }
    Ok(())
}

/// The move button: the move map, then the change of `position`.
fn move_pane(tmux: &Tmux, session: &str, window: &str, pane: &PaneId, client: &str) -> Result<()> {
    // The zoom hides the other panes: end it first. Cancel gives it back.
    let zoomed = tmux.display(window, "#{window_zoomed_flag}")? == "1";
    if zoomed {
        tmux.zoom(pane)?;
    }
    let (_, panes) = agent_window(tmux, session)?;
    let (map, places) = position::map(&panes, pane);
    let answer = ui::ask(tmux, client, &Popup::Move(map));
    let place = answer
        .as_ref()
        .ok()
        .and_then(|answer| usize::try_from(answer - ui::dialog::CHOICE).ok())
        .and_then(|index| places.get(index));
    let Some(args) = place else {
        if zoomed {
            tmux.zoom(pane)?;
        }
        return answer.map(drop);
    };
    // The map can stay open for a long time. A place of a different grid is not the place that
    // the person saw.
    let (_, now) = agent_window(tmux, session)?;
    if position::map(&now, pane).1 != places {
        bail!(
            "the panes of the window changed while the map was open. Click the move button again."
        );
    }
    let message = position::change(tmux, window, &now, args)?;
    tmux.message(client, &message)
}
