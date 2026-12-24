//! The layout of a window: the tree of its cells, the layout text of tmux, and the rules for the
//! place of a new pane (`docs/scenarios/layout.md`). This module runs no tmux.

use anyhow::{Context, Result, bail};
use serde::Deserialize;

/// A new column comes only when each agent pane keeps this width, in characters.
pub const MIN_COLUMN_WIDTH: usize = 60;
/// A column is full when 1 more pane gives a pane fewer rows than this.
pub const MIN_PANE_HEIGHT: usize = 10;

/// A cell of a window: a pane, a row of cells from left to right, or a column of cells from top to
/// bottom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Pane(u32),
    Row(Vec<Node>),
    Column(Vec<Node>),
}

/// A cell with its size and its position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub w: usize,
    pub h: usize,
    pub x: usize,
    pub y: usize,
    pub kind: Kind,
}

impl Node {
    pub fn pane(id: u32, w: usize, h: usize) -> Node {
        Node {
            w,
            h,
            x: 0,
            y: 0,
            kind: Kind::Pane(id),
        }
    }

    fn with(&self, kind: Kind) -> Node {
        Node { kind, ..*self }
    }
}

/// The checksum that tmux puts before a layout text (`layout_checksum` of tmux).
pub fn checksum(body: &str) -> String {
    let mut sum: u16 = 0;
    for byte in body.bytes() {
        sum = (sum >> 1) + ((sum & 1) << 15);
        sum = sum.wrapping_add(u16::from(byte));
    }
    format!("{sum:04x}")
}

/// The tree of a layout text, with or with no checksum, or of the JSON layout of tmux 3.8.
pub fn parse(text: &str) -> Result<Node> {
    if text.starts_with('{') {
        let layout: Json = serde_json::from_str(text).context("layout JSON: not valid")?;
        if layout.version != 2 {
            bail!("layout JSON: the version {} is not known", layout.version);
        }
        return layout.root.node();
    }
    let body = match text.split_once(',') {
        Some((head, rest)) if head.len() == 4 && head.chars().all(|c| c.is_ascii_hexdigit()) => {
            rest
        }
        _ => text,
    };
    let mut parser = Parser {
        text: body.as_bytes(),
        at: 0,
    };
    let node = parser.cell()?;
    if parser.at != body.len() {
        bail!(
            "layout text: text that is not expected at character {}",
            parser.at
        );
    }
    Ok(node)
}

/// The JSON layout of tmux 3.8 (`layout_append_v2` in `layout-custom.c` of tmux 3.8):
/// `{"V":2,"L":<cell>}`. A cell has its type `t` (`h` left to right, `v` top to bottom, `p` a
/// pane), its size and position, its cells `c`, and for a pane its ID `I` (`%3`).
#[derive(Deserialize)]
struct Json {
    #[serde(rename = "V")]
    version: u32,
    #[serde(rename = "L")]
    root: JsonCell,
}

#[derive(Deserialize)]
struct JsonCell {
    t: String,
    w: usize,
    h: usize,
    x: usize,
    y: usize,
    #[serde(default)]
    c: Vec<JsonCell>,
    #[serde(rename = "I", default)]
    id: String,
}

impl JsonCell {
    fn node(&self) -> Result<Node> {
        let cells = || {
            self.c
                .iter()
                .map(JsonCell::node)
                .collect::<Result<Vec<_>>>()
        };
        let kind = match self.t.as_str() {
            "p" => Kind::Pane(
                self.id
                    .strip_prefix('%')
                    .and_then(|id| id.parse().ok())
                    .with_context(|| {
                        format!("layout JSON: the pane ID `{}` is not valid", self.id)
                    })?,
            ),
            "h" => Kind::Row(cells()?),
            "v" => Kind::Column(cells()?),
            other => bail!("layout JSON: the cell type `{other}` is not known"),
        };
        Ok(Node {
            w: self.w,
            h: self.h,
            x: self.x,
            y: self.y,
            kind,
        })
    }
}

struct Parser<'a> {
    text: &'a [u8],
    at: usize,
}

impl Parser<'_> {
    fn number(&mut self) -> Result<usize> {
        let start = self.at;
        while self.text.get(self.at).is_some_and(u8::is_ascii_digit) {
            self.at += 1;
        }
        if start == self.at {
            bail!("layout text: a number is missing at character {start}");
        }
        Ok(std::str::from_utf8(&self.text[start..self.at])?.parse()?)
    }

    fn expect(&mut self, byte: u8) -> Result<()> {
        if self.text.get(self.at) != Some(&byte) {
            bail!(
                "layout text: '{}' is missing at character {}",
                byte as char,
                self.at
            );
        }
        self.at += 1;
        Ok(())
    }

    fn cell(&mut self) -> Result<Node> {
        let w = self.number()?;
        self.expect(b'x')?;
        let h = self.number()?;
        self.expect(b',')?;
        let x = self.number()?;
        self.expect(b',')?;
        let y = self.number()?;
        if let Some(&open) = self
            .text
            .get(self.at)
            .filter(|byte| **byte == b'{' || **byte == b'[')
        {
            let close = if open == b'{' { b'}' } else { b']' };
            self.at += 1;
            let mut children = vec![self.cell()?];
            while self.text.get(self.at) == Some(&b',') {
                self.at += 1;
                children.push(self.cell()?);
            }
            self.expect(close)?;
            let kind = if open == b'{' {
                Kind::Row(children)
            } else {
                Kind::Column(children)
            };
            return Ok(Node { w, h, x, y, kind });
        }
        self.expect(b',')?;
        let id = u32::try_from(self.number()?)?;
        Ok(Node {
            w,
            h,
            x,
            y,
            kind: Kind::Pane(id),
        })
    }
}

/// The layout text of the tree, with no checksum.
pub fn print(node: &Node) -> String {
    let head = format!("{}x{},{},{}", node.w, node.h, node.x, node.y);
    match &node.kind {
        Kind::Pane(id) => format!("{head},{id}"),
        Kind::Row(children) => format!(
            "{head}{{{}}}",
            children.iter().map(print).collect::<Vec<_>>().join(",")
        ),
        Kind::Column(children) => format!(
            "{head}[{}]",
            children.iter().map(print).collect::<Vec<_>>().join(",")
        ),
    }
}

/// The layout text of the tree with its checksum, as `select-layout` takes it.
pub fn text(node: &Node) -> String {
    let body = print(node);
    format!("{},{body}", checksum(&body))
}

/// Scale the sizes to the sum `total`. Each result is 1 or more. `place` gives a `total` of 1 or
/// more for each size, so a sum above `total` always has a cell with more than 1.
fn share(sizes: &[usize], total: usize) -> Vec<usize> {
    let old: usize = sizes.iter().sum::<usize>().max(1);
    let mut result: Vec<usize> = sizes
        .iter()
        .map(|size| ((*size as f64 * total as f64 / old as f64).round_ties_even() as usize).max(1))
        .collect();
    // The largest cell takes the rows or the columns that the rounding lost.
    while result.iter().sum::<usize>() != total {
        let largest = (0..result.len())
            .max_by_key(|i| (result[*i], std::cmp::Reverse(*i)))
            .unwrap_or(0);
        if result.iter().sum::<usize>() < total {
            result[largest] += 1;
        } else {
            result[largest] -= 1;
        }
    }
    result
}

/// Give the node its position and its size, and do the same for its cells. 2 cells have 1 border
/// line between them.
pub fn place(node: &mut Node, x: usize, y: usize, w: usize, h: usize) -> Result<()> {
    node.x = x;
    node.y = y;
    node.w = w;
    node.h = h;
    match &mut node.kind {
        Kind::Pane(_) => Ok(()),
        Kind::Row(children) => {
            let gaps = children.len() - 1;
            if w < gaps + children.len() {
                bail!("the window is too narrow for the layout");
            }
            let widths = share(&children.iter().map(|c| c.w).collect::<Vec<_>>(), w - gaps);
            let mut x = x;
            for (child, width) in children.iter_mut().zip(widths) {
                place(child, x, y, width, h)?;
                x += width + 1;
            }
            Ok(())
        }
        Kind::Column(children) => {
            let gaps = children.len() - 1;
            if h < gaps + children.len() {
                bail!("the window has too few rows for the layout");
            }
            let heights = share(&children.iter().map(|c| c.h).collect::<Vec<_>>(), h - gaps);
            let mut y = y;
            for (child, height) in children.iter_mut().zip(heights) {
                place(child, x, y, w, height)?;
                y += height + 1;
            }
            Ok(())
        }
    }
}

/// The panes of the tree, in the order of the layout.
pub fn panes(node: &Node) -> Vec<u32> {
    match &node.kind {
        Kind::Pane(id) => vec![*id],
        Kind::Row(children) | Kind::Column(children) => children.iter().flat_map(panes).collect(),
    }
}

/// The panes of the tree with their sizes, in the order of the layout.
pub fn pane_sizes(node: &Node) -> Vec<(u32, usize, usize)> {
    match &node.kind {
        Kind::Pane(id) => vec![(*id, node.w, node.h)],
        Kind::Row(children) | Kind::Column(children) => {
            children.iter().flat_map(pane_sizes).collect()
        }
    }
}

/// The tree with no pane `id`. A cell that keeps 1 cell becomes that cell, with the size of the
/// cell before. None when the tree had only that pane.
pub fn remove(node: Node, id: u32) -> Option<Node> {
    let (w, h) = (node.w, node.h);
    let (children, row) = match node.kind {
        Kind::Pane(own) => return (own != id).then_some(node),
        Kind::Row(children) => (children, true),
        Kind::Column(children) => (children, false),
    };
    let mut kept: Vec<Node> = children
        .into_iter()
        .filter_map(|child| remove(child, id))
        .collect();
    match kept.len() {
        0 => None,
        1 => {
            let mut only = kept.remove(0);
            only.w = w;
            only.h = h;
            Some(only)
        }
        _ => Some(Node {
            w,
            h,
            x: node.x,
            y: node.y,
            kind: if row {
                Kind::Row(kept)
            } else {
                Kind::Column(kept)
            },
        }),
    }
}

/// The tree with the pane `new` below (or above) the pane `target`, in the column of `target`.
/// The new pane gets 1 of N of the height of a column of N cells. The other cells keep their ratio.
pub fn stack(tree: Node, target: u32, new: u32, below: bool) -> Result<Node> {
    stack_cell(tree, &[target], new, below)
}

/// The tree with the pane `new` below (or above) the cell that holds the panes `unit` and no other
/// pane: a pane, or the Architect with the board at its right (`docs/scenarios/board.md`). The new
/// pane gets the full width of the cell.
pub fn stack_cell(tree: Node, unit: &[u32], new: u32, below: bool) -> Result<Node> {
    let (tree, found) = insert(tree, unit, new, below);
    if !found {
        bail!("the layout has no cell of the panes {unit:?}");
    }
    Ok(tree)
}

fn insert(node: Node, unit: &[u32], new: u32, below: bool) -> (Node, bool) {
    if panes(&node) == unit {
        let added = Node::pane(new, node.w, node.h);
        let cells = if below {
            vec![node.clone(), added]
        } else {
            vec![added, node.clone()]
        };
        return (node.with(Kind::Column(cells)), true);
    }
    match node.kind {
        Kind::Pane(_) => (node, false),
        Kind::Column(mut cells) => {
            if let Some(at) = cells.iter().position(|cell| panes(cell) == unit) {
                let total: usize = cells.iter().map(|cell| cell.h).sum();
                let mean = ((total as f64 / cells.len() as f64).round_ties_even() as usize).max(1);
                cells.insert(
                    if below { at + 1 } else { at },
                    Node::pane(new, node.w, mean),
                );
                return (
                    Node {
                        kind: Kind::Column(cells),
                        w: node.w,
                        h: node.h,
                        x: node.x,
                        y: node.y,
                    },
                    true,
                );
            }
            let (cells, found) = insert_into(cells, unit, new, below);
            (
                Node {
                    kind: Kind::Column(cells),
                    w: node.w,
                    h: node.h,
                    x: node.x,
                    y: node.y,
                },
                found,
            )
        }
        Kind::Row(cells) => {
            let (cells, found) = insert_into(cells, unit, new, below);
            (
                Node {
                    kind: Kind::Row(cells),
                    w: node.w,
                    h: node.h,
                    x: node.x,
                    y: node.y,
                },
                found,
            )
        }
    }
}

fn insert_into(cells: Vec<Node>, unit: &[u32], new: u32, below: bool) -> (Vec<Node>, bool) {
    let mut found = false;
    let cells = cells
        .into_iter()
        .map(|cell| {
            if found {
                return cell;
            }
            let (cell, here) = insert(cell, unit, new, below);
            found = here;
            cell
        })
        .collect();
    (cells, found)
}

/// The tree with the pane `new` as a column at the right, with the full height of the window. The
/// new column gets the mean width of the `columns` columns. A row with more cells than columns is 1
/// column: the Architect with the board.
pub fn add_column(tree: Node, new: u32, columns: usize) -> Node {
    let columns = columns.max(1);
    match tree.kind {
        Kind::Row(mut cells) if cells.len() == columns => {
            let total: usize = cells.iter().map(|cell| cell.w).sum();
            let width = ((total as f64 / columns as f64).round_ties_even() as usize).max(1);
            cells.push(Node::pane(new, width, tree.h));
            Node {
                w: tree.w + width + 1,
                kind: Kind::Row(cells),
                h: tree.h,
                x: tree.x,
                y: tree.y,
            }
        }
        _ => {
            let width = ((tree.w as f64 / columns as f64).round_ties_even() as usize).max(1);
            let (w, h) = (tree.w, tree.h);
            Node {
                w: w + width + 1,
                h,
                x: 0,
                y: 0,
                kind: Kind::Row(vec![tree, Node::pane(new, width, h)]),
            }
        }
    }
}

/// Give each cell of the top row of the tree the same width.
pub fn equal_columns(tree: &mut Node) {
    if let Kind::Row(cells) = &mut tree.kind {
        for cell in cells.iter_mut() {
            cell.w = 1;
        }
    }
}

/// True when 1 more column leaves each pane, and the new column, `MIN_COLUMN_WIDTH` characters
/// or more, in a window of `width` x `height`. A side pane (`side`, the board) can get narrower:
/// it is not a column.
pub fn has_width_for_a_column(
    tree: &Node,
    columns: usize,
    width: usize,
    height: usize,
    side: &[u32],
) -> bool {
    let mut trial = add_column(tree.clone(), u32::MAX, columns);
    if place(&mut trial, 0, 0, width, height).is_err() {
        return false;
    }
    pane_sizes(&trial)
        .iter()
        .filter(|(id, _, _)| !side.contains(id))
        .all(|(_, w, _)| *w >= MIN_COLUMN_WIDTH)
}

/// The tree with the pane `side` at the right of the pane `target`, with `percent` of its width.
/// The 2 panes are then 1 cell of the size of `target` before.
pub fn add_side(node: Node, target: u32, side: u32, percent: usize) -> Node {
    let Node { w, h, x, y, kind } = node;
    let kind = match kind {
        Kind::Pane(id) if id == target => {
            let width = (w * percent / 100).clamp(1, w.saturating_sub(2).max(1));
            let cells = vec![
                Node::pane(id, w.saturating_sub(width + 1).max(1), h),
                Node::pane(side, width, h),
            ];
            Kind::Row(cells)
        }
        Kind::Pane(id) => Kind::Pane(id),
        Kind::Row(cells) => Kind::Row(
            cells
                .into_iter()
                .map(|cell| add_side(cell, target, side, percent))
                .collect(),
        ),
        Kind::Column(cells) => Kind::Column(
            cells
                .into_iter()
                .map(|cell| add_side(cell, target, side, percent))
                .collect(),
        ),
    };
    Node { w, h, x, y, kind }
}

/// The tree with the panes `unit` as 1 cell: a row with only them. They must be cells next to each
/// other in a row with more cells. A tree where they are 1 cell already does not change.
pub fn group(node: Node, unit: &[u32]) -> Node {
    let Node { w, h, x, y, kind } = node;
    let kind = match kind {
        Kind::Pane(id) => Kind::Pane(id),
        Kind::Column(cells) => Kind::Column(cells.into_iter().map(|c| group(c, unit)).collect()),
        Kind::Row(cells) => {
            let ids: Vec<Option<u32>> = cells
                .iter()
                .map(|cell| match cell.kind {
                    Kind::Pane(id) => Some(id),
                    _ => None,
                })
                .collect();
            let start = (0..cells.len()).find(|at| {
                unit.len() < cells.len()
                    && ids.len() >= at + unit.len()
                    && ids[*at..at + unit.len()]
                        .iter()
                        .zip(unit)
                        .all(|(id, want)| *id == Some(*want))
            });
            match start {
                Some(at) => {
                    let mut cells = cells;
                    let inside: Vec<Node> = cells.drain(at..at + unit.len()).collect();
                    let width = inside.iter().map(|cell| cell.w).sum::<usize>() + inside.len() - 1;
                    let row = Node {
                        w: width,
                        h,
                        x: inside[0].x,
                        y: inside[0].y,
                        kind: Kind::Row(inside),
                    };
                    cells.insert(at, row);
                    Kind::Row(cells)
                }
                None => Kind::Row(cells.into_iter().map(|c| group(c, unit)).collect()),
            }
        }
    };
    Node { w, h, x, y, kind }
}

/// The number of panes that a column of a window of `height` rows can hold.
pub fn row_limit(height: usize) -> usize {
    ((height + 1) / (MIN_PANE_HEIGHT + 1)).max(1)
}

/// The place of 1 more pane: None for a new column at the right, else the index of the column that
/// gets it at its bottom. `rows` has the number of panes of each column, `limit` is `row_limit`,
/// `new_column` tells that the window has the width for 1 more column, and `architect` is the
/// index of the column of the Architect.
pub fn choose_column(
    rows: &[usize],
    limit: usize,
    new_column: bool,
    architect: Option<usize>,
) -> Option<usize> {
    if new_column || rows.is_empty() {
        return None;
    }
    let has_rows = |index: usize| rows[index] < limit;
    let others: Vec<usize> = (0..rows.len())
        .filter(|i| Some(*i) != architect && has_rows(*i))
        .collect();
    if let Some(best) = others.iter().copied().min_by_key(|i| (rows[*i], *i)) {
        return Some(best);
    }
    if let Some(index) = architect.filter(|index| has_rows(*index)) {
        return Some(index);
    }
    (0..rows.len()).min_by_key(|i| (rows[*i], Some(*i) == architect, *i))
}

/// The columns of a window from its panes `(id, left, top)`: the panes with the same left edge, from
/// left to right, each column from top to bottom.
pub fn columns(panes: &[(u32, usize, usize)]) -> Vec<Vec<u32>> {
    let mut sorted = panes.to_vec();
    sorted.sort_by_key(|(_, left, top)| (*left, *top));
    let mut result: Vec<(usize, Vec<u32>)> = Vec::new();
    for (id, left, _) in sorted {
        match result.last_mut() {
            Some((column_left, column)) if *column_left == left => column.push(id),
            _ => result.push((left, vec![id])),
        }
    }
    result.into_iter().map(|(_, column)| column).collect()
}

/// The facts of the cell that holds a pane in its column: the height of the cell, its smallest
/// height, and an equal part of the column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColumnCell {
    pub height: usize,
    pub min: usize,
    pub even: usize,
}

/// The smallest height of a cell: 1 row for each pane. A pane at the top of the window has its
/// title line in its cell (`pane-border-status top`), so it needs 2 rows.
fn min_height(node: &Node) -> usize {
    match &node.kind {
        Kind::Pane(_) if node.y == 0 => 2,
        Kind::Pane(_) => 1,
        Kind::Row(cells) => cells.iter().map(min_height).max().unwrap_or(1),
        Kind::Column(cells) => cells.iter().map(min_height).sum::<usize>() + cells.len() - 1,
    }
}

fn holds(node: &Node, id: u32) -> bool {
    panes(node).contains(&id)
}

/// The cell that holds the pane `id` in its nearest column. None when no column holds the pane:
/// the pane is alone in its column.
pub fn column_cell(node: &Node, id: u32) -> Option<ColumnCell> {
    match &node.kind {
        Kind::Pane(_) => None,
        Kind::Row(cells) => cells.iter().find_map(|cell| column_cell(cell, id)),
        Kind::Column(cells) => {
            let cell = cells.iter().find(|cell| holds(cell, id))?;
            column_cell(cell, id).or(Some(ColumnCell {
                height: cell.h,
                min: min_height(cell),
                even: (node.h + 1 - cells.len()) / cells.len(),
            }))
        }
    }
}

/// Give the cell that holds the pane `id` in its nearest column the height `height`, or the
/// nearest height that the column can give. The result is that height.
///
/// The other cells that are not at their smallest height give or take the rows, in the ratio of
/// their heights. So a minimized pane stays minimized. When each other cell is at its smallest
/// height, the next cell (below, or above the last cell) gives or takes the rows.
pub fn resize_cell(node: &mut Node, id: u32, height: usize) -> Result<usize> {
    resize_cell_beside(node, id, height, &[])
}

/// `resize_cell`, and a cell that holds a pane of `kept` gives no row.
pub fn resize_cell_beside(node: &mut Node, id: u32, height: usize, kept: &[u32]) -> Result<usize> {
    let h = node.h;
    match &mut node.kind {
        Kind::Pane(_) => bail!("the pane is alone in its column"),
        Kind::Row(cells) => {
            let Some(cell) = cells.iter_mut().find(|cell| holds(cell, id)) else {
                bail!("the layout has no pane %{id}");
            };
            resize_cell_beside(cell, id, height, kept)
        }
        Kind::Column(cells) => {
            let Some(index) = cells.iter().position(|cell| holds(cell, id)) else {
                bail!("the layout has no pane %{id}");
            };
            if column_cell(&cells[index], id).is_some() {
                return resize_cell_beside(&mut cells[index], id, height, kept);
            }
            resize_in_column(cells, h, index, height, kept)
        }
    }
}

/// The swaps of 2 panes that change the order `order` into the order `wanted`. tmux gives the cells of
/// a layout to the panes in the order of its list of the panes, and it ignores the IDs of the layout
/// text. That order can be different from the layout, for example after a `join-pane` of a person.
pub fn swaps(mut order: Vec<u32>, wanted: &[u32]) -> Result<Vec<(u32, u32)>> {
    let (mut have, mut want) = (order.clone(), wanted.to_vec());
    have.sort_unstable();
    want.sort_unstable();
    if have != want {
        bail!("the panes of the window changed during the command");
    }
    let mut swaps = Vec::new();
    for (index, id) in wanted.iter().enumerate() {
        let at = order.iter().position(|other| other == id).unwrap_or(index);
        if at != index {
            swaps.push((*id, order[index]));
            order.swap(index, at);
        }
    }
    Ok(swaps)
}

/// True when the pane `id` is at the top of the window: its cell has its title line too
/// (`min_height`).
fn at_top(node: &Node, id: u32) -> bool {
    match &node.kind {
        Kind::Pane(pane) => *pane == id && node.y == 0,
        Kind::Row(cells) | Kind::Column(cells) => cells.iter().any(|cell| at_top(cell, id)),
    }
}

/// Give the pane `id` the height `rows`, and leave the height of the cells of `kept` as it is. True
/// when its cell has a new height. False: the height is correct, the column has no row to give, or only
/// a cell of `kept` can take the rows. Then the caller does not use `node`.
pub fn fit_cell(node: &mut Node, id: u32, rows: usize, kept: &[u32]) -> Result<bool> {
    let height = rows + usize::from(at_top(node, id));
    let height_of = |node: &Node, id: u32| column_cell(node, id).map(|cell| cell.height);
    let heights = |node: &Node| -> Vec<Option<usize>> {
        kept.iter().map(|id| height_of(node, *id)).collect()
    };
    let before = (height_of(node, id), heights(node));
    let given = resize_cell_beside(node, id, height, kept)?;
    Ok(before.0 != Some(given) && heights(node) == before.1)
}

fn resize_in_column(
    cells: &mut [Node],
    column_height: usize,
    index: usize,
    height: usize,
    kept: &[u32],
) -> Result<usize> {
    let minimum = |cell: &Node| match kept.iter().any(|id| holds(cell, *id)) {
        true => cell.h,
        false => min_height(cell),
    };
    let minimums: Vec<usize> = cells.iter().map(minimum).collect();
    let space = column_height + 1 - cells.len();
    let others: Vec<usize> = (0..cells.len()).filter(|other| *other != index).collect();
    let mut flexible: Vec<usize> = others
        .iter()
        .copied()
        .filter(|other| cells[*other].h > minimums[*other])
        .collect();
    if flexible.is_empty() {
        flexible = vec![if index + 1 < cells.len() {
            index + 1
        } else {
            index - 1
        }];
    }
    let fixed: usize = others
        .iter()
        .filter(|other| !flexible.contains(other))
        .map(|other| cells[*other].h)
        .sum();
    let floor: usize = flexible.iter().map(|other| minimums[*other]).sum();
    let height = height
        .min(space.saturating_sub(fixed + floor))
        .max(minimums[index]);
    let sizes: Vec<usize> = flexible.iter().map(|other| cells[*other].h).collect();
    let lows: Vec<usize> = flexible.iter().map(|other| minimums[*other]).collect();
    let shared = share_min(&sizes, space.saturating_sub(fixed + height), &lows)?;
    for (other, size) in flexible.iter().zip(shared) {
        cells[*other].h = size;
    }
    cells[index].h = height;
    Ok(height)
}

/// Scale the sizes to the sum `total`. Each result is its minimum or more.
fn share_min(sizes: &[usize], total: usize, minimums: &[usize]) -> Result<Vec<usize>> {
    let old = sizes.iter().sum::<usize>().max(1);
    let mut result: Vec<usize> = sizes
        .iter()
        .zip(minimums)
        .map(|(size, low)| {
            ((*size as f64 * total as f64 / old as f64).round_ties_even() as usize).max(*low)
        })
        .collect();
    // The first largest cell takes a row; the first cell with the most rows over its minimum gives one.
    while result.iter().sum::<usize>() != total {
        if result.iter().sum::<usize>() < total {
            let largest = (0..result.len())
                .rev()
                .max_by_key(|i| result[*i])
                .unwrap_or(0);
            result[largest] += 1;
            continue;
        }
        let Some(giver) = (0..result.len())
            .rev()
            .filter(|i| result[*i] > minimums[*i])
            .max_by_key(|i| result[*i] - minimums[*i])
        else {
            bail!("the column has too few rows");
        };
        result[giver] -= 1;
    }
    Ok(result)
}
