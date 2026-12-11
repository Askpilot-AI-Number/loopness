//! `loopness position`: show the grid of the panes, swap 2 panes, or move 1 pane
//! (`docs/scenarios/panes.md`), with the layout tree.

use crate::mux::{Mux, PaneId, PaneInfo};
use crate::session::layout::{self, Node};
use crate::session::panes::{number, pane_of};
use crate::session::{self, agent_window, apply_tree};
use anyhow::{Context, Result, bail};
use std::path::Path;

/// A new column only when each column keeps this width, in characters.
const MIN_COLUMN_WIDTH: usize = 40;

/// The columns of the agent panes: the panes with the same left edge.
fn grid(panes: &[PaneInfo]) -> Vec<Vec<u32>> {
    let cells: Vec<(u32, usize, usize)> = panes
        .iter()
        .map(|pane| (number(&pane.id), pane.left, pane.top))
        .collect();
    layout::columns(&cells)
}

fn name_of(panes: &[PaneInfo], id: u32) -> String {
    panes
        .iter()
        .find(|pane| number(&pane.id) == id)
        .map(|pane| pane.options[0].clone())
        .unwrap_or_default()
}

fn show(panes: &[PaneInfo]) {
    println!("column row agent");
    for (c, column) in grid(panes).iter().enumerate() {
        for (r, id) in column.iter().enumerate() {
            println!("{} {} {}", c + 1, r + 1, name_of(panes, *id));
        }
    }
}

/// `loopness position [AGENT AGENT | AGENT COLUMN ROW]`.
pub fn run(cwd: &Path, args: &[String]) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let (window, panes) = agent_window(&tmux, project.session())?;
    let find = |agent: &str| -> Result<u32> {
        match pane_of(&panes, agent) {
            Some(pane) => Ok(number(&pane.id)),
            None => {
                let names: Vec<_> = panes.iter().map(|pane| pane.options[0].clone()).collect();
                bail!(
                    "no pane of `{agent}`. The agents with a pane: {}",
                    names.join(", ")
                )
            }
        }
    };
    match args {
        [] => {}
        [a, b] => {
            let (pa, pb) = (find(a)?, find(b)?);
            if pa == pb {
                println!("Nothing to do: `{a}` and `{b}` are the same pane.");
            } else {
                tmux.swap(&PaneId(format!("%{pa}")), &PaneId(format!("%{pb}")))?;
                println!("Done: `{a}` and `{b}` changed positions.");
            }
        }
        [agent, column, row] => {
            let (Ok(column), Ok(row)) = (column.parse::<usize>(), row.parse::<usize>()) else {
                bail!(
                    "the column and the row must be numbers: `loopness position AGENT COLUMN ROW`"
                );
            };
            let id = find(agent)?;
            let message = move_pane(&tmux, &window, &panes, agent, id, column, row)?;
            println!("{message}");
        }
        _ => bail!("give no argument, 2 agents, or an agent, a column and a row"),
    }
    let (_, panes) = agent_window(&tmux, project.session())?;
    show(&panes);
    Ok(())
}

/// Move only the pane `id` of `agent` to the column and the row (each from 1).
fn move_pane(
    tmux: &crate::mux::Tmux,
    window: &str,
    panes: &[PaneInfo],
    agent: &str,
    id: u32,
    column: usize,
    row: usize,
) -> Result<String> {
    let columns = grid(panes);
    let count = columns.len();
    let (own_column, own_row) = columns
        .iter()
        .enumerate()
        .find_map(|(c, cells)| {
            cells
                .iter()
                .position(|cell| *cell == id)
                .map(|r| (c + 1, r + 1))
        })
        .unwrap_or((0, 0));
    let target = columns
        .get(column.wrapping_sub(1))
        .and_then(|cells| cells.get(row.wrapping_sub(1)))
        .copied();
    let (text, width, height) = tmux.layout(window)?;
    let tree = layout::parse(&text)?;
    let mut tree: Node = match target {
        Some(target) if target == id => {
            return Ok(format!(
                "Nothing to do: `{agent}` is at column {column}, row {row} already."
            ));
        }
        Some(_) if own_column == column => {
            // In its own column: 1 row at a time, so each other pane keeps its order and each
            // position keeps its size.
            let cells = &columns[column - 1];
            let mut at = own_row;
            while at != row {
                let next = if at < row { at + 1 } else { at - 1 };
                tmux.swap(
                    &PaneId(format!("%{id}")),
                    &PaneId(format!("%{}", cells[next - 1])),
                )?;
                at = next;
            }
            return Ok(format!(
                "Done: `{agent}` moved to column {column}, row {row}."
            ));
        }
        Some(target) => {
            let rest = without(tree, id)?;
            layout::stack(rest, target, id, false)?
        }
        None if (1..=count).contains(&column) && row == columns[column - 1].len() + 1 => {
            let last = *columns[column - 1].last().unwrap_or(&id);
            if last == id {
                return Ok(format!(
                    "Nothing to do: `{agent}` is the last pane of column {column} already."
                ));
            }
            let rest = without(tree, id)?;
            layout::stack(rest, last, id, true)?
        }
        None if column == count + 1 && row == 1 => {
            if own_column == count && columns[count - 1].len() == 1 {
                return Ok(format!(
                    "Nothing to do: `{agent}` is alone in the last column already."
                ));
            }
            let new_count = if columns[own_column - 1].len() == 1 {
                count
            } else {
                count + 1
            };
            let each = (width.saturating_sub(new_count - 1)) / new_count;
            if each < MIN_COLUMN_WIDTH {
                bail!(
                    "no space for column {column}: each column gets {each} characters, and the minimum is {MIN_COLUMN_WIDTH}"
                );
            }
            let rest = without(tree, id)?;
            let mut tree = layout::add_column(rest, id, new_count - 1);
            layout::equal_columns(&mut tree);
            tree
        }
        None => {
            let sizes: Vec<String> = columns
                .iter()
                .enumerate()
                .map(|(c, cells)| format!("column {} has {} rows", c + 1, cells.len()))
                .collect();
            let hint = if (1..=count).contains(&column) {
                format!(
                    "Use a position that exists, or row {} for the bottom of column {column}",
                    columns[column - 1].len() + 1
                )
            } else {
                format!("Use a column from 1 to {count}")
            };
            bail!(
                "no position column {column}, row {row}. The window has: {}. {hint}, or column {}, row 1 for a new column.",
                sizes.join(", "),
                count + 1
            );
        }
    };
    if layout_columns(&tree) != count {
        layout::equal_columns(&mut tree);
    }
    apply_tree(tmux, window, &mut tree, width, height)?;
    Ok(format!(
        "Done: `{agent}` moved. No other pane changed its order."
    ))
}

/// The tree with no pane `id`. The window has 2 panes or more, unless a pane closed during the
/// command.
fn without(tree: Node, id: u32) -> Result<Node> {
    layout::remove(tree, id).context("the panes of the window changed during the command")
}

/// The number of columns of a tree: the cells of its top row, or 1.
fn layout_columns(tree: &Node) -> usize {
    match &tree.kind {
        layout::Kind::Row(cells) => cells.len(),
        _ => 1,
    }
}
