//! `loopness pane open|close|list` (`docs/scenarios/panes.md`).

use crate::agentcli::screen::{InputState, input_state, shows_dialog};
use crate::catalog::{self, Cli};
use crate::mux::{Mux, PaneId, PaneInfo, Tmux};
use crate::session::{
    self, Project, agent_names, agent_pane, agent_window, apply_tree, grid, layout,
    set_agent_options,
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
        let (spec, runtime, cli) = agent_pane(&tmux, &project, &clis, agent)?;
        let (window, panes) = agent_window(&tmux, project.session())?;
        let (pane, before) = match pane_of(&panes, agent) {
            Some(pane) if !pane.dead => {
                println!("{agent}: the pane is open already ({}).", pane.id.0);
                continue;
            }
            Some(pane) => {
                tmux.respawn(&pane.id, &spec)?;
                println!("{agent}: the CLI of the pane ended, and it starts again.");
                (pane.id.clone(), None)
            }
            None => {
                // The layout before the split: the split changes the size of 1 pane.
                let before = tmux.layout(&window)?;
                let pane = add(&tmux, &panes, &spec)?;
                println!("{agent}: the pane is open ({}).", pane.0);
                (pane, Some(before))
            }
        };
        set_agent_options(&tmux, &pane, agent, &runtime, cli)?;
        if let Some(before) = before {
            if let Err(error) = place(&tmux, &project, &window, &panes, before, &pane, agent) {
                println!(
                    "{agent}: the pane did not get its place ({error:#}). `loopness position` can move it."
                );
            }
        }
        println!("{}", wait(&tmux, &pane, agent, cli));
    }
    Ok(())
}

/// Make a new pane for `spec` in the window. It starts as a part of the largest pane.
fn add(tmux: &Tmux, panes: &[PaneInfo], spec: &crate::mux::PaneSpec) -> Result<PaneId> {
    for side in [false, true] {
        let source = panes
            .iter()
            .max_by_key(|pane| if side { pane.width } else { pane.height });
        if let Some(Ok(pane)) = source.map(|source| tmux.split(&source.id, side, spec)) {
            return Ok(pane);
        }
    }
    bail!("no pane has the space for 1 more pane. Make the terminal window larger, then try again.")
}

/// Give the new pane its place: the saved grid when it applies, else the rules of a new pane.
/// `panes` and `before` are the panes and the layout of the window before the new pane.
fn place(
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
        Err(error) => println!(
            "{agent}: loopness did not use the saved grid ({error:#}). The rules place the pane."
        ),
    }
    let (text, width, height) = before;
    let before = layout::parse(&text)?;
    let new = number(pane);
    let cells: Vec<(u32, usize, usize)> = panes
        .iter()
        .map(|other| (number(&other.id), other.left, other.top))
        .collect();
    let columns = layout::columns(&cells);
    let architect = pane_of(panes, "architect").map(|pane| number(&pane.id));
    let architect_column = columns
        .iter()
        .position(|column| architect.is_some_and(|id| column.contains(&id)));
    let rows: Vec<usize> = columns.iter().map(Vec::len).collect();
    let wide = layout::has_width_for_a_column(&before, columns.len(), width, height);
    let choice = layout::choose_column(&rows, layout::row_limit(height), wide, architect_column);
    let mut tree = match choice {
        None => layout::add_column(before, new, columns.len()),
        Some(column) => {
            let last = *columns[column].last().unwrap_or(&new);
            layout::stack(before, last, new, true)?
        }
    };
    apply_tree(tmux, window, &mut tree, width, height)
}

/// Wait until the CLI of the pane shows its input line or a dialog, and tell the result.
fn wait(tmux: &Tmux, pane: &PaneId, agent: &str, cli: &Cli) -> String {
    let start = Instant::now();
    while start.elapsed() < START_TIMEOUT {
        if let Ok(screen) = tmux.capture(pane) {
            if shows_dialog(&cli.screen, &screen) {
                return format!(
                    "{agent}: {} asks a question in its pane. Answer it there: loopness types nothing into a question.",
                    cli.label
                );
            }
            if input_state(&cli.screen, &screen) != InputState::Unknown {
                return format!("{agent}: {} is ready.", cli.label);
            }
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
    if agent == "architect" {
        bail!("the pane of the Architect closes with the session: `loopness --stop` stops it");
    }
    let (window, panes) = agent_window(&tmux, project.session())?;
    let Some(pane) = pane_of(&panes, agent) else {
        bail!("`{agent}` has no pane");
    };
    // A dead pane works no more, also when its last state is busy.
    if pane.options[1] == "busy" && !pane.dead && !force {
        bail!(
            "`{agent}` works now: its pane is busy. `loopness pane close {agent} --force` closes it."
        );
    }
    let (text, width, height) = tmux.layout(&window)?;
    let after = layout::remove(layout::parse(&text)?, number(&pane.id));
    tmux.kill_pane(&pane.id)?;
    let saved = grid::apply_saved(&tmux, &project, &window).unwrap_or_else(|error| {
        println!("{agent}: loopness did not use the saved grid ({error:#}).");
        false
    });
    if !saved {
        if let Some(mut tree) = after {
            // tmux alone gives the space of the pane to 1 neighbor: the tree gives it to each one.
            let _ = apply_tree(&tmux, &window, &mut tree, width, height);
        }
    }
    println!("{agent}: the pane is closed.");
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
    println!(
        "{:<width$}  {:<6}  {:<12}  {:<5}  waits",
        "agent", "pane", "cli", "state"
    );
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
                println!(
                    "{name:<width$}  {:<6}  {:<12}  {state:<5}  {waits}",
                    pane.id.0, pane.options[3]
                );
            }
            None => println!("{name:<width$}  {:<6}  {:<12}  {:<5}  -", "-", "-", "-"),
        }
    }
    Ok(())
}
