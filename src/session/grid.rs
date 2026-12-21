//! `loopness grid save|show|apply|undo`: the saved grid of a person (`docs/scenarios/panes.md`).
//!
//! The grid is the layout tree of the window, with the agent name in place of each pane ID, in
//! `grid.json` of the state folder of the session (git ignores it). `pane open` and `pane close` give the window
//! the saved grid of the open panes when each agent with a pane is in the saved grid.

use crate::mux::{Mux, Tmux};
use crate::output::{self, result};
use crate::session::layout::{self, Kind, Node};
use crate::session::{self, Project, agent_window, apply_tree};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const GRID_FILE: &str = "grid.json";
const PREVIOUS_FILE: &str = "grid.previous.json";
/// The name of the board pane in the grid. No agent name can be this text.
pub(crate) const BOARD_NAME: &str = "@board";

/// The name of a pane in the grid: its agent, or `@board`.
pub(crate) fn name(pane: &crate::mux::PaneInfo, panes: &[crate::mux::PaneInfo]) -> String {
    match session::board_of(panes) {
        Some(board) if board.id == pane.id => BOARD_NAME.to_string(),
        _ => pane.options[0].clone(),
    }
}

/// A cell of the saved grid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cell {
    pub w: usize,
    pub h: usize,
    /// The agent of a pane. None for a row or a column.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// `row` (cells from left to right) or `column` (cells from top to bottom).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cells: Vec<Cell>,
}

/// The grid file of the session, and its path from the project root for a person.
fn grid_file(project: &Project) -> (PathBuf, String) {
    let path = project.state().join(GRID_FILE);
    let text = path
        .strip_prefix(&project.root)
        .unwrap_or(&path)
        .display()
        .to_string();
    (path, text)
}

/// The saved grid of the session. None when there is none.
fn load(project: &Project) -> Result<Option<Cell>> {
    let (path, _) = grid_file(project);
    if !path.is_file() {
        return Ok(None);
    }
    let text =
        fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
    Ok(Some(serde_json::from_str(&text).with_context(|| {
        format!("{} is not a valid grid", path.display())
    })?))
}

/// The cell of a layout node, with the agent names of the pane numbers.
pub(crate) fn cell_of(node: &Node, names: &BTreeMap<u32, String>) -> Result<Cell> {
    Ok(match &node.kind {
        Kind::Pane(id) => {
            let Some(agent) = names.get(id) else {
                bail!("the pane %{id} has no agent");
            };
            Cell {
                w: node.w,
                h: node.h,
                agent: Some(agent.clone()),
                kind: None,
                cells: Vec::new(),
            }
        }
        Kind::Row(children) | Kind::Column(children) => Cell {
            w: node.w,
            h: node.h,
            agent: None,
            kind: Some(
                if matches!(node.kind, Kind::Row(_)) {
                    "row"
                } else {
                    "column"
                }
                .to_string(),
            ),
            cells: children
                .iter()
                .map(|child| cell_of(child, names))
                .collect::<Result<_>>()?,
        },
    })
}

/// The layout node of a cell, with the pane numbers of the agent names. A cell of an agent with no
/// pane is not in the result.
pub(crate) fn node_of(cell: &Cell, panes: &BTreeMap<String, u32>) -> Option<Node> {
    if let Some(agent) = &cell.agent {
        return panes.get(agent).map(|id| Node::pane(*id, cell.w, cell.h));
    }
    let children: Vec<Node> = cell
        .cells
        .iter()
        .filter_map(|child| node_of(child, panes))
        .collect();
    match children.len() {
        0 => None,
        1 => {
            let mut only = children.into_iter().next()?;
            only.w = cell.w;
            only.h = cell.h;
            Some(only)
        }
        _ => {
            let kind = if cell.kind.as_deref() == Some("row") {
                Kind::Row(children)
            } else {
                Kind::Column(children)
            };
            Some(Node {
                w: cell.w,
                h: cell.h,
                x: 0,
                y: 0,
                kind,
            })
        }
    }
}

fn agents(cell: &Cell) -> Vec<String> {
    match &cell.agent {
        Some(agent) => vec![agent.clone()],
        None => cell.cells.iter().flat_map(agents).collect(),
    }
}

/// Give the window the saved grid of its panes. False, with no change, when there is no saved grid
/// or a pane of the window has an agent that the saved grid does not have.
pub fn apply_saved(tmux: &Tmux, project: &Project, window: &str) -> Result<bool> {
    let Some(saved) = load(project)? else {
        return Ok(false);
    };
    let (_, panes) = agent_window(tmux, project.session())?;
    let in_grid = agents(&saved);
    let mut numbers = BTreeMap::new();
    // A grid with no board (saved before the board, or with the board closed): the board gets its
    // place at the right of the Architect.
    let mut board = None;
    for pane in &panes {
        let agent = name(pane, &panes);
        if agent == BOARD_NAME && !in_grid.contains(&agent) {
            board = Some(super::panes::number(&pane.id));
            continue;
        }
        if !in_grid.contains(&agent) {
            return Ok(false);
        }
        numbers.insert(agent, super::panes::number(&pane.id));
    }
    // Each pane of the window is in the grid, and the window has an agent pane (`agent_window`).
    let mut tree = node_of(&saved, &numbers).context("the saved grid has no pane of the window")?;
    if let Some(board) = board {
        let Some(architect) = numbers.get("architect") else {
            return Ok(false);
        };
        tree = layout::add_side(tree, *architect, board, crate::board::pane::WIDTH_PERCENT);
    }
    let (_, width, height) = tmux.layout(window)?;
    apply_tree(tmux, window, &mut tree, width, height)?;
    Ok(true)
}

/// `loopness grid save`.
pub fn save(cwd: &Path) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let (window, panes) = agent_window(&tmux, project.session())?;
    let (text, _, _) = tmux.layout(&window)?;
    let names: BTreeMap<u32, String> = panes
        .iter()
        .map(|pane| (super::panes::number(&pane.id), name(pane, &panes)))
        .collect();
    let cell = cell_of(&layout::parse(&text)?, &names)?;
    let (path, text) = grid_file(&project);
    let folder = project.state();
    fs::create_dir_all(&folder)
        .with_context(|| format!("cannot make the folder {}", folder.display()))?;
    if path.is_file() {
        fs::rename(&path, project.state().join(PREVIOUS_FILE))
            .context("cannot keep the grid from before")?;
    }
    let mut json = serde_json::to_string_pretty(&cell)?;
    json.push('\n');
    fs::write(&path, json).with_context(|| format!("cannot write {}", path.display()))?;
    let count = agents(&cell)
        .iter()
        .filter(|agent| *agent != BOARD_NAME)
        .count();
    result(
        "ok",
        &format!("Saved: the grid of {count} panes in {text}."),
    );
    output::text(&lines(&cell, 0));
    Ok(())
}

/// `loopness grid show`.
pub fn show(cwd: &Path) -> Result<()> {
    let project = session::project(cwd, None)?;
    let Some(cell) = load(&project)? else {
        let (_, text) = grid_file(&project);
        bail!("no saved grid: {text} does not exist. `loopness grid save` saves it.");
    };
    output::text(&lines(&cell, 0));
    Ok(())
}

/// `loopness grid apply`.
pub fn apply(cwd: &Path) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let (window, _) = agent_window(&tmux, project.session())?;
    if apply_saved(&tmux, &project, &window)? {
        result("ok", "Done: the window has the saved grid.");
    } else {
        result(
            "note",
            "Nothing to do: no saved grid, or a pane has an agent that the saved grid does not have.",
        );
    }
    Ok(())
}

/// `loopness grid undo`: the grid from before the last save becomes the saved grid, and the other way.
pub fn undo(cwd: &Path) -> Result<()> {
    let project = session::project(cwd, None)?;
    let ((grid, _), previous) = (grid_file(&project), project.state().join(PREVIOUS_FILE));
    if !previous.is_file() {
        bail!(
            "no grid from before: {} does not exist",
            previous
                .strip_prefix(&project.root)
                .unwrap_or(&previous)
                .display()
        );
    }
    let swap = project.state().join("grid.swap.json");
    if grid.is_file() {
        fs::rename(&grid, &swap)?;
    }
    fs::rename(&previous, &grid)?;
    if swap.is_file() {
        fs::rename(&swap, &previous)?;
    }
    result(
        "ok",
        "Done: the grid from before the last save is the saved grid again.",
    );
    Ok(())
}

/// The cell as lines for a person.
fn lines(cell: &Cell, depth: usize) -> String {
    let indent = "  ".repeat(depth);
    match &cell.agent {
        Some(agent) => format!("{indent}{agent}  {}x{}\n", cell.w, cell.h),
        None => {
            let label = if cell.kind.as_deref() == Some("row") {
                "left to right"
            } else {
                "top to bottom"
            };
            let mut text = format!("{indent}{label}  {}x{}\n", cell.w, cell.h);
            for child in &cell.cells {
                text.push_str(&lines(child, depth + 1));
            }
            text
        }
    }
}
