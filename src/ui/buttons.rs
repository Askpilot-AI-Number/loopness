//! The buttons of the title line of an agent pane (`docs/scenarios/buttons.md`).
//!
//! A button is a mouse range of tmux (`#[range=control|N]`). A click on it runs the mouse binding
//! `MouseDown1ControlN` of the loopness server, which runs the hidden command
//! `loopness button ACTION PANE CLIENT` in the background. The command has the environment of the
//! server, so it finds the same server (checked with tmux 3.7c). It always ends with exit code 0:
//! tmux shows each other exit code as a box over the pane. A refusal shows in a popup.

use crate::agentcli::{AGENT, STATE};
use crate::config;
use crate::messaging::log;
use crate::mux::{Mux, PaneId, Tmux};
use crate::session::{BOARD, Project, agent_window, panes, position, shell_quote};
use crate::ui::{self, dialog::Popup};
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};

/// The oldest tmux with the mouse ranges of the title line: `control0` to `control9` came in tmux
/// 3.7 (the CHANGES file of tmux).
pub const MIN_TMUX: &str = "3.7";
/// The session option that holds the root of the project, for a click.
pub const ROOT: &str = "@loopness-root";

/// The action of a button. The board pane has 2 buttons of its own: clear and log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Action {
    Close,
    Minimize,
    Zoom,
    Move,
    ClearBoard,
    Log,
}

const ACTIONS: [Action; 6] = [
    Action::Close,
    Action::Minimize,
    Action::Zoom,
    Action::Move,
    Action::ClearBoard,
    Action::Log,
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

/// The title line of an agent pane with the buttons: close, minimize and zoom at the left, then
/// the title and the model, and move at the right end. The Architect has no move button. After the
/// move button come 1 space and 2 lines of the border, so the right end has the space of the left.
/// The board pane has its clear and log buttons at the left.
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
    format!(
        "#[bold]#{{?{AGENT},{left},#{{?{BOARD},{board},}}}}#[fg=default]#{{@loopness-title}}#[nobold]\
         #{{?@loopness-model, (#{{@loopness-model}}),}} #[align=right]\
         #{{?{AGENT},#{{?#{{==:#{{{AGENT}}},architect}},,{right}}},}}"
    )
}

/// Bind a click on each button to the hidden command `button`.
pub fn bind(tmux: &Tmux) -> Result<()> {
    let program = std::env::current_exe().context("cannot find the loopness program")?;
    let program = shell_quote(&program.to_string_lossy());
    for action in ACTIONS {
        let command = format!(
            "{program} button {} '#{{pane_id}}' '#{{client_name}}'",
            action.name()
        );
        tmux.bind_mouse(&format!("MouseDown1Control{}", action.control()), &command)?;
    }
    Ok(())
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
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn act(tmux: &Tmux, action: Action, pane: &PaneId, client: &str) -> Result<()> {
    let format = format!(
        "#{{session_name}}\t#{{window_id}}\t#{{{AGENT}}}\t#{{{ROOT}}}\t#{{{STATE}}}\t#{{pane_dead}}"
    );
    let facts = tmux.display(&pane.0, &format)?;
    let [session, window, agent, root, state, dead] = facts.split('\t').collect::<Vec<_>>()[..]
    else {
        bail!("tmux gave no facts for the pane {}: {facts}", pane.0);
    };
    let busy = state == "busy" && dead != "1";
    match action {
        Action::Close if agent == "architect" => close_session(tmux, session, client),
        Action::Close => {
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
            let project = Project {
                config: config::load(&root)?,
                root,
            };
            let message = panes::close_pane(&project, tmux, agent, busy)?;
            tmux.message(client, &message)
        }
        Action::Minimize => {
            let message = panes::toggle_minimize(tmux, window, pane, agent)?;
            tmux.message(client, &message)
        }
        Action::Zoom => tmux.zoom(pane),
        Action::Move => move_pane(tmux, session, window, pane, client),
        Action::ClearBoard => {
            let popup = Popup::Question {
                question: "Remove each task of the board?".to_string(),
                detail: "The tasks go to the archive.".to_string(),
            };
            if ui::ask(tmux, client, &popup)? != ui::dialog::YES {
                return Ok(());
            }
            let count = crate::board::clear_root(Path::new(root))?;
            let tasks = if count == 1 { "task" } else { "tasks" };
            tmux.message(
                client,
                &format!("The board is clear: {count} {tasks} moved to the archive."),
            )
        }
        Action::Log => ui::show_log(tmux, client, &log::path(Path::new(root))),
    }
}

/// The close button of the Architect: a question, then the end of the full session.
fn close_session(tmux: &Tmux, session: &str, client: &str) -> Result<()> {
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
    detail.push_str("Each pane stops. The files stay.");
    let popup = Popup::Question {
        question: format!("Close the full session {session}?"),
        detail,
    };
    if ui::ask(tmux, client, &popup)? == ui::dialog::YES {
        // The root of the project is a session option: read it before the session ends.
        let root = tmux.display(&format!("={session}:"), &format!("#{{{ROOT}}}"))?;
        tmux.kill_session(session)?;
        log::write(
            Path::new(&root),
            &format!("the session {session} stopped with the close button of the Architect"),
        );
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
