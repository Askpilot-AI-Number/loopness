//! `loopness pane open|close|list` (`docs/scenarios/panes.md`).

use crate::agentcli::CLI_SESSION;
use crate::agentcli::screen::{InputState, input_state, shows_dialog};
use crate::catalog::{self, Cli};
use crate::messaging::log;
use crate::mux::{Mux, PaneId, PaneInfo, Tmux};
use crate::output::{dim, result};
use crate::say;
use crate::session::{
    self, Project, agent_names, agent_pane, agent_window, apply_tree, grid, layout,
    set_agent_options, workspace,
};
use anyhow::{Result, bail};
use std::path::Path;
use std::time::{Duration, Instant};

/// The time that `open` waits for the input line of the CLI.
const START_TIMEOUT: Duration = Duration::from_secs(30);

/// The pane ID as a number of the layout.
pub fn number(pane: &PaneId) -> u32 {
    pane.0.trim_start_matches('%').parse().unwrap_or_default()
}

/// The pane of `agent` in the list, if it has one.
pub fn pane_of<'a>(panes: &'a [PaneInfo], agent: &str) -> Option<&'a PaneInfo> {
    panes
        .iter()
        .find(|pane| pane.options.first().map(String::as_str) == Some(agent))
}

/// `loopness pane open AGENT…`.
pub fn open(cwd: &Path, agents: &[String]) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let clis = catalog::clis()?;
    for agent in agents {
        // In a work, a service with no worktree gets it first.
        if let Some(work) = &project.work
            && project
                .config
                .service(agent)
                .is_some_and(|service| !project.has(service))
        {
            for line in session::work::open(&project, work, std::slice::from_ref(agent))? {
                say!("{line}");
            }
        }
        let (spec, runtime, cli) = agent_pane(&tmux, &project, &clis, agent)?;
        let (window, panes) = agent_window(&tmux, project.session())?;
        let (pane, before) = match pane_of(&panes, agent) {
            Some(pane) if !pane.dead => {
                result(
                    "ok",
                    &format!("{agent}: the pane is open already ({}).", pane.id.0),
                );
                continue;
            }
            Some(pane) => {
                // The new CLI gives the ID of its new session. Until then, the pane has none.
                workspace::clear(&tmux, &pane.id, CLI_SESSION)?;
                tmux.respawn(&pane.id, &spec)?;
                result(
                    "note",
                    &format!("{agent}: the CLI of the pane ended, and it starts again."),
                );
                (pane.id.clone(), None)
            }
            None => {
                // The layout before the split: the split changes the size of 1 pane.
                let before = tmux.layout(&window)?;
                let pane = add(&tmux, &panes, &spec)?;
                log::write(&project.state(), &format!("{agent}: the pane opened"));
                result("ok", &format!("{agent}: the pane is open ({}).", pane.0));
                (pane, Some(before))
            }
        };
        set_agent_options(&tmux, &pane, agent, &runtime, cli)?;
        if let Some(before) = before
            && let Err(error) = place(&tmux, &project, &window, &panes, before, &pane, agent)
        {
            result(
                "note",
                &format!(
                    "{agent}: the pane did not get its place ({error:#}). `loopness position` can move it."
                ),
            );
        }
        say!("{}", wait(&tmux, &pane, agent, cli));
    }
    Ok(())
}

/// Make a new pane for `spec` in the window. It starts as a part of the largest pane, but not of
/// the board: the board then gets 1 new size only, from the place of the new pane.
pub(crate) fn add(tmux: &Tmux, panes: &[PaneInfo], spec: &crate::mux::PaneSpec) -> Result<PaneId> {
    let agents = session::layout_panes(panes);
    for side in [false, true] {
        let source = agents
            .iter()
            .max_by_key(|pane| if side { pane.width } else { pane.height });
        if let Some(Ok(pane)) = source.map(|source| tmux.split(&source.id, side, None, spec)) {
            return Ok(pane);
        }
    }
    bail!("no pane has the space for 1 more pane. Make the terminal window larger, then try again.")
}

/// Give the new pane its place: the saved grid when it applies, else the rules of a new pane.
/// `panes` and `before` are the panes and the layout of the window before the new pane.
pub(crate) fn place(
    tmux: &Tmux,
    project: &Project,
    window: &str,
    panes: &[PaneInfo],
    before: (String, usize, usize),
    pane: &PaneId,
    agent: &str,
) -> Result<()> {
    match grid::apply_saved(tmux, project, window) {
        Ok(true) => return Ok(()),
        Ok(false) => {}
        Err(error) => result(
            "note",
            &format!(
                "{agent}: loopness did not use the saved grid ({error:#}). The rules place the pane."
            ),
        ),
    }
    let (text, width, height) = before;
    let before = session::grouped(layout::parse(&text)?, panes);
    let new = number(pane);
    let agents = session::layout_panes(panes);
    let cells: Vec<(u32, usize, usize)> = agents
        .iter()
        .map(|other| (number(&other.id), other.left, other.top))
        .collect();
    let columns = layout::columns(&cells);
    let architect = pane_of(panes, "architect").map(|pane| number(&pane.id));
    let architect_column = columns
        .iter()
        .position(|column| architect.is_some_and(|id| column.contains(&id)));
    let rows: Vec<usize> = columns.iter().map(Vec::len).collect();
    let side: Vec<u32> = session::board_of(panes)
        .map(|board| number(&board.id))
        .into_iter()
        .collect();
    let wide = layout::has_width_for_a_column(&before, columns.len(), width, height, &side);
    let choice = layout::choose_column(&rows, layout::row_limit(height), wide, architect_column);
    let mut tree = match choice {
        None => layout::add_column(before, new, columns.len()),
        Some(column) => {
            let last = *columns[column].last().unwrap_or(&new);
            layout::stack_cell(before, &session::cell_of(panes, last), new, true)?
        }
    };
    apply_tree(tmux, window, &mut tree, width, height)
}

/// Wait until the CLI of the pane shows its input line or a dialog, and tell the result. After the
/// input line, a CLI can still ask a question for `settle_ms` of its screen (Codex 0.172.0: "Hooks
/// need review" about 1 second after its input line).
pub(crate) fn wait(tmux: &Tmux, pane: &PaneId, agent: &str, cli: &Cli) -> String {
    let question = || {
        format!(
            "{agent}: {} asks a question in its pane. Answer it there: loopness types nothing into a question.",
            cli.label
        )
    };
    let start = Instant::now();
    let mut ready_at: Option<Instant> = None;
    while start.elapsed() < START_TIMEOUT {
        // A pane that tmux cannot read is gone, for example closed by a stop of its review.
        let Ok(screen) = tmux.capture(pane) else {
            return format!("{agent}: the pane closed before its CLI was ready.");
        };
        if shows_dialog(&cli.screen, &screen) {
            return question();
        }
        if ready_at.is_none() && input_state(&cli.screen, &screen) != InputState::Unknown {
            ready_at = Some(Instant::now());
        }
        if ready_at.is_some_and(|at| at.elapsed() >= Duration::from_millis(cli.screen.settle_ms)) {
            return format!("{agent}: {} is ready.", cli.label);
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    format!(
        "{agent}: {} did not show its input line in {} seconds.",
        cli.label,
        START_TIMEOUT.as_secs()
    )
}

/// `loopness pane close AGENT [--force]`.
pub fn close(cwd: &Path, agent: &str, force: bool) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    // A reviewer has a box and a lead with its name: `pane close` would close the box only.
    let (_, grid) = agent_window(&tmux, project.session())?;
    let named = session::named_panes(&tmux, project.session())?;
    let is_box = pane_of(&grid, agent).is_some_and(|pane| {
        tmux.pane_option(&pane.id, session::BOX)
            .ok()
            .flatten()
            .as_deref()
            == Some("1")
    });
    let is_lead =
        pane_of(&named, agent).is_some_and(|pane| session::reviewer::is_reviewer(&tmux, pane));
    if is_box || is_lead {
        bail!(
            "`{agent}` is a reviewer. `loopness reviewer close {agent}` closes it, with its lead and its parts."
        );
    }
    let help = format!("`loopness pane close {agent} --force` closes it.");
    let busy = (!force).then_some(help.as_str());
    result("ok", &close_pane(&project, &tmux, agent, busy)?);
    Ok(())
}

/// Close the pane of `agent`. The result tells the change. With `busy`, a pane that works now stays:
/// the text tells the caller how to close it.
pub fn close_pane(
    project: &Project,
    tmux: &Tmux,
    agent: &str,
    busy: Option<&str>,
) -> Result<String> {
    if agent == "architect" {
        bail!("the pane of the Architect closes with the session: `loopness --stop` stops it");
    }
    let (window, panes) = agent_window(tmux, project.session())?;
    let Some(pane) = pane_of(&panes, agent) else {
        bail!("`{agent}` has no pane");
    };
    // A dead pane works no more, also when its last state is busy.
    if let Some(help) = busy
        && pane.options[1] == "busy"
        && !pane.dead
    {
        bail!("`{agent}` works now: its pane is busy. {help}");
    }
    let (text, width, height) = tmux.layout(&window)?;
    let after = layout::remove(layout::parse(&text)?, number(&pane.id));
    tmux.kill_pane(&pane.id)?;
    log::write(&project.state(), &format!("{agent}: the pane closed"));
    let mut notes = String::new();
    let saved = grid::apply_saved(tmux, project, &window).unwrap_or_else(|error| {
        notes = format!(" loopness did not use the saved grid ({error:#}).");
        false
    });
    if !saved && let Some(mut tree) = after {
        // tmux alone gives the space of the pane to 1 neighbor: the tree gives it to each one.
        let _ = apply_tree(tmux, &window, &mut tree, width, height);
    }
    Ok(format!("{agent}: the pane is closed.{notes}"))
}

/// The pane option that keeps the height of a pane before its minimize.
pub(crate) const HEIGHT: &str = "@loopness-height";

/// `loopness pane minimize AGENT`.
pub fn minimize(cwd: &Path, agent: &str) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let (window, panes) = agent_window(&tmux, project.session())?;
    let Some(pane) = pane_of(&panes, agent) else {
        bail!("`{agent}` has no pane");
    };
    result("ok", &toggle_minimize(&tmux, &window, &pane.id, agent)?);
    Ok(())
}

/// Give the pane 1 row, or give a minimized pane its height from before. The other panes of its
/// column give or take the rows. The result tells the change.
pub fn toggle_minimize(tmux: &Tmux, window: &str, pane: &PaneId, agent: &str) -> Result<String> {
    // The zoom hides the other panes of the column: end it first.
    if tmux.display(window, "#{window_zoomed_flag}")? == "1" {
        tmux.zoom(pane)?;
    }
    let (text, width, height) = tmux.layout(window)?;
    let mut tree = layout::parse(&text)?;
    let id = number(pane);
    let Some(cell) = layout::column_cell(&tree, id) else {
        bail!("the pane of {agent} is the only pane in its column. Its height cannot change.");
    };
    let message = if cell.height <= cell.min {
        let before = tmux
            .pane_option(pane, HEIGHT)?
            .and_then(|value| value.parse().ok());
        layout::resize_cell(&mut tree, id, before.unwrap_or(cell.even))?;
        tmux.set_pane_option(pane, HEIGHT, "")?;
        format!("{agent}: the pane has its height from before.")
    } else {
        layout::resize_cell(&mut tree, id, cell.min)?;
        tmux.set_pane_option(pane, HEIGHT, &cell.height.to_string())?;
        format!(
            "{agent}: the pane is minimized. Do it again to give the pane its height from before."
        )
    };
    apply_tree(tmux, window, &mut tree, width, height)?;
    Ok(message)
}

/// `loopness pane zoom AGENT`: the pane fills the window, or the zoom ends.
pub fn zoom(cwd: &Path, agent: &str) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let (window, panes) = agent_window(&tmux, project.session())?;
    let Some(pane) = pane_of(&panes, agent) else {
        bail!("`{agent}` has no pane");
    };
    tmux.zoom(&pane.id)?;
    if tmux.display(&window, "#{window_zoomed_flag}")? == "1" {
        result(
            "ok",
            &format!(
                "{agent}: the pane fills the window. `loopness pane zoom {agent}` ends the zoom."
            ),
        );
    } else {
        result("ok", &format!("{agent}: the zoom ended."));
    }
    Ok(())
}

/// `loopness pane list`.
pub fn list(cwd: &Path) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let (_, panes) = agent_window(&tmux, project.session())?;
    let names = agent_names(&project.config);
    let width = names
        .iter()
        .map(|name| name.len())
        .max()
        .unwrap_or(5)
        .max(5);
    let head = format!(
        "{:<width$}  {:<6}  {:<12}  {:<5}  waits",
        "agent", "pane", "cli", "state"
    );
    say!("{}", dim(&head));
    for name in names {
        match pane_of(&panes, name) {
            Some(pane) => {
                let state = if pane.dead {
                    "ended"
                } else if pane.options[1].is_empty() {
                    "-"
                } else {
                    &pane.options[1]
                };
                let waits = if pane.options[2] == "1" { "yes" } else { "-" };
                say!(
                    "{name:<width$}  {:<6}  {:<12}  {state:<5}  {waits}",
                    pane.id.0,
                    pane.options[3]
                );
            }
            None => say!("{name:<width$}  {:<6}  {:<12}  {:<5}  -", "-", "-", "-"),
        }
    }
    Ok(())
}
