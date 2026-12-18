//! `loopness position`: show the grid of the panes, swap 2 panes, or move 1 pane
//! (`docs/scenarios/panes.md`), with the layout tree.

use crate::board::frame::MIN_WIDTH as BOARD_MIN_WIDTH;
use crate::mux::{Mux, PaneId, PaneInfo, Tmux};
use crate::output::{dim, result};
use crate::say;
use crate::session::layout::{self, Node};
use crate::session::panes::{number, pane_of};
use crate::session::{self, agent_window, apply_tree};
use crate::ui::dialog::{MapColumn, MapItem, MoveMap};
use anyhow::{Context, Result, bail};
use std::ops::ControlFlow;
use std::path::Path;

/// A new column only when each column keeps this width, in characters.
const MIN_COLUMN_WIDTH: usize = 40;

/// The columns of the agent panes: the panes with the same left edge. The board is not in them.
fn grid(panes: &[PaneInfo]) -> Vec<Vec<u32>> {
    let cells: Vec<(u32, usize, usize)> = session::layout_panes(panes)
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
    say!("{}", dim("column row agent"));
    for (c, column) in grid(panes).iter().enumerate() {
        for (r, id) in column.iter().enumerate() {
            say!("{} {} {}", c + 1, r + 1, name_of(panes, *id));
        }
    }
}

/// `loopness position [AGENT AGENT | AGENT COLUMN ROW]`.
pub fn run(cwd: &Path, args: &[String]) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let (window, panes) = agent_window(&tmux, project.session())?;
    if !args.is_empty() {
        result("ok", &change(&tmux, &window, &panes, args)?);
    }
    let (_, panes) = agent_window(&tmux, project.session())?;
    show(&panes);
    Ok(())
}

/// Swap 2 panes (`AGENT AGENT`), or move 1 pane (`AGENT COLUMN ROW`). `panes` are the panes of the
/// window. The result tells the change.
pub fn change(tmux: &Tmux, window: &str, panes: &[PaneInfo], args: &[String]) -> Result<String> {
    let find = |agent: &str| -> Result<u32> {
        match pane_of(panes, agent) {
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
    if session::board_of(panes).is_some() && args.iter().take(2).any(|arg| arg == "architect") {
        bail!(
            "the Architect does not move: the board stays at its right. `loopness board pane close` closes the board."
        );
    }
    match args {
        [a, b] => {
            let (pa, pb) = (find(a)?, find(b)?);
            if pa == pb {
                return Ok(format!("Nothing to do: `{a}` and `{b}` are the same pane."));
            }
            tmux.swap(&PaneId(format!("%{pa}")), &PaneId(format!("%{pb}")))?;
            Ok(format!("Done: `{a}` and `{b}` changed positions."))
        }
        [agent, column, row] => {
            let (Ok(column), Ok(row)) = (column.parse::<usize>(), row.parse::<usize>()) else {
                bail!(
                    "the column and the row must be numbers: `loopness position AGENT COLUMN ROW`"
                );
            };
            let id = find(agent)?;
            move_pane(tmux, window, panes, agent, id, column, row)
        }
        _ => bail!("give no argument, 2 agents, or an agent, a column and a row"),
    }
}

/// The move map of the pane `pane` (`docs/scenarios/buttons.md`), and the arguments of `change`
/// for each of its places. A place is a different pane (a swap), the bottom of a column, or a new
/// column at the right. The Architect is not a place. A place where the pane is already is not in
/// the map: the bottom of its column when it is the last pane there, and a new column when it is
/// alone in the last column.
pub fn map(panes: &[PaneInfo], pane: &PaneId) -> (MoveMap, Vec<Vec<String>>) {
    let own = number(pane);
    let agent = name_of(panes, own);
    let columns = grid(panes);
    let mut places: Vec<Vec<String>> = Vec::new();
    let mut map_columns = Vec::new();
    let mut alone_in_last = false;
    for (index, column) in columns.iter().enumerate() {
        let mut items = Vec::new();
        for id in column {
            let name = name_of(panes, *id);
            let place = *id != own && name != "architect";
            items.push(MapItem {
                label: name.clone(),
                choice: place.then_some(places.len()),
                own: *id == own,
            });
            if place {
                places.push(vec![agent.clone(), name]);
            }
        }
        let mut bottom = None;
        if column.last() != Some(&own) {
            bottom = Some(places.len());
            places.push(vec![
                agent.clone(),
                (index + 1).to_string(),
                (column.len() + 1).to_string(),
            ]);
        }
        map_columns.push(MapColumn { items, bottom });
        if index + 1 == columns.len() && column[..] == [own] {
            alone_in_last = true;
        }
    }
    let mut new_column = None;
    if !alone_in_last {
        new_column = Some(places.len());
        places.push(vec![
            agent.clone(),
            (columns.len() + 1).to_string(),
            "1".to_string(),
        ]);
    }
    let map = MoveMap {
        pane: agent,
        columns: map_columns,
        new_column,
    };
    (map, places)
}

/// Move only the pane `id` of `agent` to the column and the row (each from 1).
fn move_pane(
    tmux: &Tmux,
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
    let architect = pane_of(panes, "architect").map(|pane| number(&pane.id));
    let board_column = session::board_of(panes).and_then(|_| {
        columns
            .iter()
            .position(|cells| architect.is_some_and(|id| cells.contains(&id)))
            .map(|index| index + 1)
    });
    let (text, width, height) = tmux.layout(window)?;
    let tree = session::grouped(layout::parse(&text)?, panes);
    let mut tree: Node = match target {
        Some(target) if target == id => {
            return Ok(format!(
                "Nothing to do: `{agent}` is at column {column}, row {row} already."
            ));
        }
        // In the column of the Architect with the board: a swap with the Architect puts the board
        // at the right of a different pane. The tree moves the pane past the cell of the Architect
        // and the board.
        Some(target) if own_column == column && board_column == Some(column) => {
            let rest = session::grouped(without(tree, id)?, panes);
            layout::stack_cell(rest, &session::cell_of(panes, target), id, own_row < row)?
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
            layout::stack_cell(rest, &session::cell_of(panes, target), id, false)?
        }
        None => match to_new_place(
            panes,
            &columns,
            tree,
            width,
            (agent, id, own_column),
            (column, row),
        )? {
            ControlFlow::Break(text) => return Ok(text),
            ControlFlow::Continue(tree) => tree,
        },
    };
    if layout_columns(&tree) != count {
        layout::equal_columns(&mut tree);
    }
    apply_tree(tmux, window, &mut tree, width, height)?;
    Ok(format!(
        "Done: `{agent}` moved. No other pane changed its order."
    ))
}

/// The tree after the move of a pane to a place with no pane. The place is the bottom of a column,
/// or a new column at the right. The pane has its agent, its number and its column. The place has
/// a column and a row. `Break` has the text of a move with nothing to do.
fn to_new_place(
    panes: &[PaneInfo],
    columns: &[Vec<u32>],
    tree: Node,
    width: usize,
    (agent, id, own_column): (&str, u32, usize),
    (column, row): (usize, usize),
) -> Result<ControlFlow<String, Node>> {
    let count = columns.len();
    let tree = if (1..=count).contains(&column) && row == columns[column - 1].len() + 1 {
        let last = *columns[column - 1].last().unwrap_or(&id);
        if last == id {
            return Ok(ControlFlow::Break(format!(
                "Nothing to do: `{agent}` is the last pane of column {column} already."
            )));
        }
        let rest = without(tree, id)?;
        layout::stack_cell(rest, &session::cell_of(panes, last), id, true)?
    } else if column == count + 1 && row == 1 {
        if own_column == count && columns[count - 1].len() == 1 {
            return Ok(ControlFlow::Break(format!(
                "Nothing to do: `{agent}` is alone in the last column already."
            )));
        }
        new_column(panes, columns, tree, width, id, own_column, column)?
    } else {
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
    };
    Ok(ControlFlow::Continue(tree))
}

/// The tree with the pane `id` in a new column at the right: the column `column`. The pane leaves
/// its column `own_column`. An error when a column gets less than `MIN_COLUMN_WIDTH`, or the board
/// gets less than `BOARD_MIN_WIDTH`.
fn new_column(
    panes: &[PaneInfo],
    columns: &[Vec<u32>],
    tree: Node,
    width: usize,
    id: u32,
    own_column: usize,
    column: usize,
) -> Result<Node> {
    let count = columns.len();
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
    // The board keeps its part of the column of the Architect.
    if let (Some(board), Some(architect)) = (session::board_of(panes), pane_of(panes, "architect"))
    {
        let cell = architect.width + 1 + board.width;
        let share = each * board.width / cell.max(1);
        if share < BOARD_MIN_WIDTH {
            bail!(
                "no space for column {column}: the board needs {BOARD_MIN_WIDTH} characters, and it gets {share}"
            );
        }
    }
    let rest = session::grouped(without(tree, id)?, panes);
    let mut tree = layout::add_column(rest, id, new_count - 1);
    layout::equal_columns(&mut tree);
    Ok(tree)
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
