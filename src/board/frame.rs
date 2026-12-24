//! The lines of the board: the task list, the GIT section, the section `WAITS` and the service list
//! (`docs/scenarios/board.md`). This module runs no tmux and no git.

use crate::board::git::State;
use crate::board::waits::{self, Kind};
use crate::board::{Board, Item, SECTIONS, Status, Tone};
use crate::review::boxes::{FRAME, LOADER};
use crate::ui::dialog::wrap;
use std::collections::BTreeMap;
use std::time::Duration;

// The colors: the parameters of an SGR escape sequence.
const GREEN: &str = "32";
const YELLOW: &str = "33";
const RED: &str = "31";
const WHITE: &str = "97;1";
const GREY: &str = "90";
/// The close cell of a task: the red of the close button of a pane (`src/ui/buttons.rs`).
const CLOSE_CELL: &str = "48;2;255;95;87";
/// The service list: white on black.
const SERVICE_TITLE: &str = "38;5;231;48;5;16;1";
const SERVICE_ROW: &str = "38;5;231;48;5;16";
/// The cell before a service: red (a pane waits for a person), green (a live pane), dark grey
/// (no pane). The character fills the lowest 7/8 of its row, so the cells of 2 rows do not touch.
const WAITING_CELL: &str = "38;5;196";
const OPEN_CELL: &str = "38;5;46";
const CLOSED_CELL: &str = "38;5;234";
const CELL_CHAR: char = '\u{2587}';
/// The line above the Architect and codereview, and the thin lines of the list.
const SEPARATOR_ROW: &str = "38;5;237;48;5;16";
const BORDER_ROW: &str = "38;5;245;48;5;16";
const BORDER_CHAR: char = '\u{2500}';
/// Grey text on black: the titles of the git columns, the version and a tooltip.
const GREY_ROW: &str = "90;48;5;16";
/// The row below the mouse pointer: white on dark grey.
const HOVER_ROW: &str = "38;5;231;48;5;237";
/// The last row when GitHub has a newer version: white on red.
const NEW_VERSION_ROW: &str = "38;5;231;48;5;160;1";
/// The blue cell of the CLI, model and effort popup (#0000ff), with 2 empty cells on its left. The
/// text of a row with no colors has `#` there.
const BLUE_CELL: &str = "38;2;0;0;255";
const BLUE_MARK: char = '#';
const BLUE_GAP: usize = 2;
const BLUE_SPACE: usize = BLUE_GAP + 1;
/// A message of the pane, in the place of the version: black on green.
const MESSAGE_ROW: &str = "38;5;16;48;2;0;200;83";
/// The magenta cell of a service with a worktree in a work: a click shows the sync popup. 1 empty
/// cell is between it and the blue cell. The devkit (2026-11-27): a bright magenta looked larger
/// than the blue cell, and `#870087` looked the same size.
const SYNC_CELL: &str = "38;2;135;0;135";
const SYNC_MARK: char = '~';
const SYNC_GAP: usize = 1;
const SYNC_SPACE: usize = SYNC_GAP + 1;
/// The red cell of a worktree row, in the column of the magenta cell: a click shows the close popup.
const CLOSE_TREE_CELL: &str = "38;5;196";
const CLOSE_TREE_MARK: char = 'x';
/// The worktree row starts in the column of the service name.
const WORKTREE_INDENT: usize = 3;
/// The branch of a main folder when the main session has a live pane of the service: dark yellow.
const MAIN_BRANCH: &str = "38;5;136";
/// The branch of a worktree when the session of the work has a live pane of the service: dark
/// green.
const TREE_BRANCH: &str = "38;5;28";
/// The fewest rows of the area of the services, and of the rows of `WAITS`, in the pane: 1 row and the
/// `lines:` row.
const MIN_AREA: usize = 2;
/// The key of a worktree row in the rows of the pane: this text and the service. A service name has
/// no `:`.
pub const WORKTREE_KEY: &str = "worktree:";
/// The loader of a row of `WAITS`: the color of the loader of the review box. A frame of the pane has
/// the character `LOADER_MARK`, and `loaders` draws the character of the time over it.
const LOADER_CELL: &str = "38;5;214";
const LOADER_MARK: char = '\u{2585}';
/// The name of a work: white on black.
const WORK_ROW: &str = "38;5;231;48;5;16;1";
/// The rows of the list above its first service: the empty row, the title and the line.
pub const SERVICE_HEAD_ROWS: usize = 3;
/// The smallest width of the task list: a narrower pane does not show the close cells.
pub const MIN_WIDTH: usize = 24;

fn paint(text: &str, code: &str, color: bool) -> String {
    if color && !code.is_empty() {
        format!("\x1b[{code}m{text}\x1b[0m")
    } else {
        text.to_string()
    }
}

/// A line with its background to the right edge of the pane (ESC [ K fills it).
fn paint_row(text: &str, code: &str, color: bool) -> String {
    if color {
        format!("\x1b[{code}m{text}\x1b[K\x1b[0m")
    } else {
        text.to_string()
    }
}

fn tone(tone: Tone) -> &'static str {
    match tone {
        Tone::Green => GREEN,
        Tone::Yellow => YELLOW,
        Tone::Red => RED,
    }
}

fn width_of(text: &str) -> usize {
    text.chars().count()
}

fn cut(text: &str, width: usize) -> String {
    text.chars().take(width).collect()
}

/// The options of the task list.
pub struct Tasks<'a> {
    pub width: usize,
    pub color: bool,
    /// Show the DONE section.
    pub done: bool,
    /// The head row with the number of open tasks and this time.
    pub head: Option<&'a str>,
    /// The close cell at the right end of the first line of each task (the pane).
    pub closes: bool,
}

/// A line of the GIT section: the service, the text, and red for uncommitted files.
pub type GitLine = (String, String, bool);

/// The lines of the task list and of the GIT section, and the task of each line with a close cell
/// (the index of the line from 0).
pub fn tasks(
    board: &Board,
    git: &[GitLine],
    options: &Tasks,
) -> (Vec<String>, BTreeMap<usize, String>) {
    let color = options.color;
    let width = options.width.max(MIN_WIDTH);
    let inner = width - 1;
    let mut lines = Vec::new();
    let mut closes = BTreeMap::new();
    if let Some(clock) = options.head {
        let open = board
            .items
            .iter()
            .filter(|item| item.status != Status::Done)
            .count();
        let title = format!(" BOARD  {open} open");
        let space = inner
            .saturating_sub(width_of(&title) + width_of(clock))
            .max(1);
        lines.push(paint(
            &format!("{title}{}{clock}", " ".repeat(space)),
            "1;7",
            color,
        ));
    }
    for section in SECTIONS {
        if section.1 == [Status::Done] && !options.done {
            continue;
        }
        add_section(&mut lines, &mut closes, board, section, options, inner);
    }
    let shown = board
        .items
        .iter()
        .any(|item| options.done || item.status != Status::Done);
    if !shown {
        lines.push(String::new());
        lines.push(" The board is empty.".to_string());
    }
    lines.extend(git_lines(git, inner, color));
    // With no head row, the list starts with its first section, not with an empty row.
    if options.head.is_none() && lines.first().is_some_and(String::is_empty) {
        lines.remove(0);
        closes = closes
            .into_iter()
            .map(|(index, id)| (index - 1, id))
            .collect();
    }
    (lines, closes)
}

/// Add the section `title` with the tasks of `statuses` to `lines`, and the task of each line with
/// a close cell to `closes`. A section with no task adds nothing. The newest done task comes
/// first. The other tasks come in the order of their status, then the oldest first.
fn add_section(
    lines: &mut Vec<String>,
    closes: &mut BTreeMap<usize, String>,
    board: &Board,
    (title, statuses): (&str, &[Status]),
    options: &Tasks,
    inner: usize,
) {
    let mut items: Vec<&Item> = board
        .items
        .iter()
        .filter(|item| statuses.contains(&item.status))
        .collect();
    if items.is_empty() {
        return;
    }
    if statuses == [Status::Done] {
        items.sort_by(|a, b| b.updated.cmp(&a.updated));
    } else {
        items.sort_by(|a, b| (a.status, &a.updated).cmp(&(b.status, &b.updated)));
    }
    lines.push(String::new());
    lines.push(paint(
        &format!(" {title} ({})", items.len()),
        "1",
        options.color,
    ));
    for item in items {
        if options.closes {
            closes.insert(lines.len(), item.id.clone());
        }
        lines.extend(item_lines(item, inner, options));
    }
}

/// The lines of the task `item`. The first line has its ID, its service and its status, and the
/// close cell at the end when the list has close cells. Then come 2 lines of its title at most,
/// and 2 lines of its description and its note at most.
fn item_lines(item: &Item, inner: usize, options: &Tasks) -> Vec<String> {
    let color = options.color;
    let code = tone(item.status.tone());
    let id = format!(" {:<4}", item.id);
    let service = format!("{:<13} ", item.service);
    let mut room = inner.saturating_sub(width_of(&id) + width_of(&service));
    if options.closes {
        // 1 space, then the close cell in the last cell of the line.
        room = room.saturating_sub(2);
    }
    let label = cut(item.status.label(), room);
    let mut line =
        paint(&id, code, color) + &paint(&service, WHITE, color) + &paint(&label, GREY, color);
    if options.closes {
        line.push_str(&" ".repeat(room - width_of(&label) + 1));
        line.push_str(&paint(" ", CLOSE_CELL, color));
    }
    let mut lines = vec![line];
    let text_width = inner.saturating_sub(5).max(10);
    for part in wrap(&item.title, text_width).into_iter().take(2) {
        lines.push(paint(&format!("     {part}"), &format!("{code};1"), color));
    }
    let mut extra = item.desc.clone();
    if !item.note.is_empty() {
        if !extra.is_empty() {
            extra.push(' ');
        }
        extra.push_str(&format!("[{}]", item.note));
    }
    for part in wrap(&extra, text_width).into_iter().take(2) {
        lines.push(paint(&format!("     {part}"), code, color));
    }
    lines
}

/// The lines of the GIT section: 1 line for each service, red with uncommitted files. With no
/// line in `git`, the section does not show.
fn git_lines(git: &[GitLine], inner: usize, color: bool) -> Vec<String> {
    let mut lines = Vec::new();
    if !git.is_empty() {
        lines.push(String::new());
        lines.push(paint(" GIT (not released)", "1", color));
        for (service, text, dirty) in git {
            let line = cut(&format!(" {service:<14}{text}"), inner);
            lines.push(paint(&line, if *dirty { RED } else { YELLOW }, color));
        }
    }
    lines
}

/// The lines that the pane shows in `room` rows from the scroll position `scroll`, and the scroll
/// position in its limits. A list with more lines than the rows shows the number of lines above and
/// below in its last row.
pub fn scroll_view(
    lines: &[String],
    room: usize,
    scroll: usize,
    width: usize,
    color: bool,
) -> (Vec<String>, usize) {
    view(lines, room, scroll, width, |marker| {
        paint(marker, "2", color)
    })
}

/// `scroll_view` with the `lines:` row that `mark` paints.
fn view(
    lines: &[String],
    room: usize,
    scroll: usize,
    width: usize,
    mark: impl Fn(&str) -> String,
) -> (Vec<String>, usize) {
    if lines.len() <= room {
        return (lines.to_vec(), 0);
    }
    if room < 2 {
        return (lines[..room].to_vec(), 0);
    }
    let view = room - 1;
    let scroll = scroll.min(lines.len() - view);
    let below = lines.len() - view - scroll;
    let marker = cut(
        &format!(" lines: {scroll} above, {below} below"),
        width.saturating_sub(1).max(1),
    );
    let mut shown = lines[scroll..scroll + view].to_vec();
    shown.push(mark(&marker));
    (shown, scroll)
}

/// The state of the pane of a service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cell {
    /// The pane waits for a person.
    Waiting,
    /// A live pane.
    Open,
    /// No pane.
    Closed,
}

/// A row of the service list.
pub struct ServiceRow<'a> {
    pub name: &'a str,
    pub cell: Cell,
    pub state: Option<&'a State>,
    /// The main session has a live pane of the service, or a pane that waits for a person.
    pub main_open: bool,
    /// The main folder of the service for a person.
    pub folder: String,
}

/// The work of the board pane: its name, its folder, and the worktree of each service in it.
pub struct WorkRows<'a> {
    pub name: &'a str,
    /// The folder of the work, for a person.
    pub folder: &'a str,
    /// The path of the worktree for a person, and its git state, for each service of the work.
    pub worktrees: &'a BTreeMap<String, (String, Option<State>)>,
}

/// The service list.
pub struct Services<'a> {
    pub rows: Vec<ServiceRow<'a>>,
    /// The Architect and codereview, below the line.
    pub agents: &'a [&'a str],
    /// The titles of the git columns: the branch columns, then `files`.
    pub titles: &'a [String],
    pub width: usize,
    pub color: bool,
    /// The text of the last row: the version.
    pub version: &'a str,
    /// A newer version of loopness: the last row is red, and it names the version.
    pub newer: Option<&'a str>,
    /// A message of the pane, in the place of the version.
    pub message: &'a str,
    /// The pane: the blue cell at the end of the row of each agent.
    pub buttons: bool,
    /// The service or the agent of the row below the mouse pointer.
    pub hover: Option<&'a str>,
    /// The tooltip of the button at the pointer, in the place of the last rows.
    pub tooltip: &'a str,
    /// The work of the session: the worktree rows, the magenta and red cells, and the work rows.
    pub work: Option<WorkRows<'a>>,
}

/// `text`, or its end after `…` when it has more than `room` characters: the end of a path tells 2
/// paths apart.
fn keep_end(text: &str, room: usize) -> String {
    let count = width_of(text);
    if count <= room {
        return text.to_string();
    }
    if room <= 1 {
        return cut(text, room);
    }
    let end: String = text.chars().skip(count - (room - 1)).collect();
    format!("…{end}")
}

/// The title and the width of each git column: the full form, or the short form for a narrow pane.
fn columns(titles: &[String], short: bool) -> Vec<(String, usize)> {
    let count = titles.len();
    titles
        .iter()
        .enumerate()
        .map(|(index, title)| {
            let files = index + 1 == count;
            match (short, files) {
                (false, false) => (title.clone(), width_of(title).max(7)),
                (false, true) => (title.clone(), 5),
                (true, false) => (cut(title, 1), 4),
                (true, true) => (cut(title, 1), 3),
            }
        })
        .collect()
}

/// The cells of a set of columns: each column, and 2 spaces between 2 columns.
fn columns_width(columns: &[(String, usize)]) -> usize {
    columns.iter().map(|(_, size)| size).sum::<usize>() + 2 * columns.len().saturating_sub(1)
}

/// The text and the color of each git column of 1 service.
fn values(state: Option<&State>, columns: &[(String, usize)]) -> Vec<(String, &'static str)> {
    let count = columns.len();
    let mut cells = Vec::new();
    for (index, (_, size)) in columns.iter().enumerate() {
        if index + 1 == count {
            let files = state.and_then(|state| state.files);
            cells.push(match files {
                None => ("-".to_string(), GREY),
                Some(files) => {
                    let mut text = files.to_string();
                    // A number with no room: the biggest number that has room, and `+`.
                    if width_of(&text) > *size {
                        text = format!("{}+", "9".repeat(size.saturating_sub(1)));
                    }
                    (text, if files > 0 { RED } else { GREY })
                }
            });
            continue;
        }
        let value = state.and_then(|state| state.branches.get(index).copied().flatten());
        let Some((ahead, behind)) = value else {
            cells.push(("-".to_string(), GREY));
            continue;
        };
        let (text, code) = branch_cell(ahead, behind, *size);
        let fetched = state.is_some_and(|state| state.fetched);
        cells.push((text, if fetched { code } else { GREY }));
    }
    cells
}

/// The text and the color of the git column of 1 branch, `size` cells wide. When no side has a
/// commit of its own, the text is a check. Else it is `↑` with the commits `ahead`, and `↓` with
/// the commits `behind`. A text with no room keeps the arrows only.
fn branch_cell(ahead: usize, behind: usize, size: usize) -> (String, &'static str) {
    if ahead == 0 && behind == 0 {
        return ("✓".to_string(), GREEN);
    }
    let mut text = String::new();
    if ahead > 0 {
        text.push_str(&format!("↑{ahead}"));
    }
    if behind > 0 {
        text.push_str(&format!("↓{behind}"));
    }
    if width_of(&text) > size {
        // No room for the numbers: the arrows only.
        text = format!(
            "{}{}",
            if ahead > 0 { "↑" } else { "" },
            if behind > 0 { "↓" } else { "" }
        );
    }
    (text, YELLOW)
}

/// A line below a service: its branch or its path, from the column of the service name, in the
/// color `code`. The text ends at the cell `end` or before it, and it keeps its end.
fn sub_row(text: &str, code: &str, end: usize, color: bool) -> String {
    let text = keep_end(text, end.saturating_sub(WORKTREE_INDENT).max(1));
    let indent = " ".repeat(WORKTREE_INDENT);
    if color {
        format!("\x1b[{SERVICE_ROW}m{indent}\x1b[{code}m{text}\x1b[K\x1b[0m")
    } else {
        format!("{indent}{text}")
    }
}

/// The line of the branch of a folder with the git state `state`: in `code` when the session has a
/// live pane of the service (`open`), else grey. A folder that git cannot read shows `-` in grey.
fn branch_row(state: Option<&State>, open: bool, code: &str, end: usize, color: bool) -> String {
    match state.and_then(|state| state.branch.as_deref()) {
        Some(branch) => sub_row(branch, if open { code } else { GREY }, end, color),
        None => sub_row("-", GREY, end, color),
    }
}

/// A thin line for the full width of the pane. It fills each cell of the row, so it has no ESC [ K:
/// after the last cell, that sequence removes the character of the last cell.
fn border_row(width: usize, code: &str, color: bool) -> String {
    paint(&BORDER_CHAR.to_string().repeat(width.max(1)), code, color)
}

/// The rows of the service list.
pub fn services(list: &Services) -> Vec<String> {
    let color = list.color;
    let inner = list.width.saturating_sub(1).max(4);
    // In the pane of a work, each row has the place of the magenta cell before the blue cell.
    let worktrees = list.work.as_ref().map(|work| work.worktrees);
    let magenta = list.buttons && worktrees.is_some();
    // The last cell of the text of a row: the blue cell and its 2 empty cells come after it, and
    // in a work the place of the magenta cell and its empty cell.
    let end = if list.buttons {
        inner.saturating_sub(BLUE_SPACE + if magenta { SYNC_SPACE } else { 0 })
    } else {
        inner
    };
    let title = " SERVICES";
    // The git columns show when the title and each service name have room next to them.
    let longest = list
        .rows
        .iter()
        .map(|row| width_of(row.name))
        .max()
        .unwrap_or(0);
    let room = end.saturating_sub(width_of(title).max(3 + longest) + 1);
    let columns = [false, true]
        .into_iter()
        .map(|short| columns(list.titles, short))
        .find(|columns| !columns.is_empty() && room >= columns_width(columns))
        .unwrap_or_default();
    let mut lines = vec![
        paint_row("", SERVICE_ROW, color),
        service_head(title, &columns, end, inner, color),
        border_row(list.width, BORDER_ROW, color),
    ];
    // The background of a row: dark grey below the mouse pointer.
    let background = |name: &str| {
        if list.hover == Some(name) {
            HOVER_ROW
        } else {
            SERVICE_ROW
        }
    };
    // A cell of the pane in its color, then the background of the row again.
    let cell = |code: &str, mark: char, background: &str| -> String {
        if color {
            format!("\x1b[{code}m{CELL_CHAR}\x1b[0;{background}m")
        } else {
            mark.to_string()
        }
    };
    // The cells after `used` cells of a row: in a work the magenta cell (`sync`) or its place, then
    // the blue cell, with the background of the row.
    let blue = |used: usize, background: &str, sync: bool| -> String {
        if !list.buttons {
            return String::new();
        }
        let mut text = " ".repeat(end.saturating_sub(used) + BLUE_GAP);
        if magenta {
            text.push_str(&if sync {
                cell(SYNC_CELL, SYNC_MARK, background)
            } else {
                " ".to_string()
            });
            text.push_str(&" ".repeat(SYNC_GAP));
        }
        text + &cell(BLUE_CELL, BLUE_MARK, background)
    };
    // The git columns of 1 row after `used` cells, to `end`. `grey`: each value in grey (a worktree).
    let values_text = |state: Option<&State>, used: usize, grey: bool| -> String {
        let mut right = " ".repeat(end.saturating_sub(used + columns_width(&columns)));
        let cells: Vec<String> = values(state, &columns)
            .into_iter()
            .zip(&columns)
            .map(|((text, code), (_, size))| {
                let pad = " ".repeat(size.saturating_sub(width_of(&text)));
                let code = if grey { GREY } else { code };
                if color {
                    format!("{pad}\x1b[{code}m{text}")
                } else {
                    format!("{pad}{text}")
                }
            })
            .collect();
        right.push_str(&cells.join("  "));
        right
    };
    // The worktree row of `service`: the folder `label` and the values in grey. Its red cell is
    // in the column of the magenta cell.
    let worktree_row = |service: &str, label: &str, state: Option<&State>| -> String {
        let key = format!("{WORKTREE_KEY}{service}");
        let back = background(&key);
        let room = end.saturating_sub(
            WORKTREE_INDENT
                + if columns.is_empty() {
                    0
                } else {
                    columns_width(&columns) + 1
                },
        );
        let label = keep_end(label, room.max(1));
        let mut used = WORKTREE_INDENT + width_of(&label);
        let right = if columns.is_empty() {
            String::new()
        } else {
            let text = values_text(state, used, true);
            used = end;
            text
        };
        let red = if list.buttons {
            " ".repeat(end.saturating_sub(used) + BLUE_GAP)
                + &cell(CLOSE_TREE_CELL, CLOSE_TREE_MARK, back)
        } else {
            String::new()
        };
        let indent = " ".repeat(WORKTREE_INDENT);
        if color {
            format!(
                "\x1b[{back}m{indent}\x1b[{GREY}m{label}{right}\x1b[0;{back}m{red}\x1b[K\x1b[0m"
            )
        } else {
            format!("{indent}{label}{right}{red}")
        }
    };
    for row in &list.rows {
        let name = cut(row.name, end.saturating_sub(3).max(1));
        let mut right = String::new();
        let mut used = 3 + width_of(&name);
        if !columns.is_empty() {
            right = values_text(row.state, used, false);
            used = end;
        }
        let worktree = worktrees.and_then(|worktrees| worktrees.get(row.name));
        let (code, mark) = cell_mark(row.cell);
        let back = background(row.name);
        let blue = blue(used, back, worktree.is_some());
        lines.push(if color {
            format!(
                "\x1b[{back}m \x1b[{code}m{CELL_CHAR}\x1b[{back}m {name}{right}{blue}\x1b[K\x1b[0m"
            )
        } else {
            format!(" {mark} {name}{right}{blue}")
        });
        lines.push(branch_row(
            row.state,
            row.main_open,
            MAIN_BRANCH,
            end,
            color,
        ));
        lines.push(sub_row(&row.folder, GREY, end, color));
        if let Some((label, state)) = worktree {
            let open = row.cell != Cell::Closed;
            lines.push(branch_row(state.as_ref(), open, TREE_BRANCH, end, color));
            lines.push(worktree_row(row.name, label, state.as_ref()));
        }
    }
    if !list.agents.is_empty() {
        lines.push(border_row(list.width, SEPARATOR_ROW, color));
        for agent in list.agents {
            let name = cut(agent, end.saturating_sub(1));
            let back = background(agent);
            let blue = blue(1 + width_of(&name), back, false);
            lines.push(paint_row(&format!(" {name}{blue}"), back, color));
        }
    }
    add_foot(&mut lines, list, inner);
    lines
}

/// Add the rows below the services and the agents to `lines`: the work, the message or the
/// version, and the tooltip. The tooltip covers these rows from the last row up.
fn add_foot(lines: &mut Vec<String>, list: &Services, inner: usize) {
    let color = list.color;
    let foot = lines.len();
    if let Some(work) = &list.work {
        lines.push(border_row(list.width, BORDER_ROW, color));
        lines.push(paint_row(
            &cut(&format!(" work: {}", work.name), inner),
            WORK_ROW,
            color,
        ));
        lines.push(paint_row(
            &format!(" {}", keep_end(work.folder, inner.saturating_sub(1))),
            GREY_ROW,
            color,
        ));
    }
    lines.push(border_row(list.width, BORDER_ROW, color));
    if !list.message.is_empty() {
        let mut text = format!(
            " {}",
            list.message
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        );
        if width_of(&text) > inner {
            text = cut(&text, inner.saturating_sub(1).max(1)) + "…";
        }
        lines.push(paint_row(&text, MESSAGE_ROW, color));
    } else if let Some(newer) = list.newer {
        // The longest text about the new version that has room.
        let base = format!(" {}", list.version);
        let more = [
            format!("  new version v{newer}"),
            format!("  new v{newer}"),
            String::new(),
        ]
        .into_iter()
        .find(|more| width_of(&base) + width_of(more) <= inner)
        .unwrap_or_default();
        lines.push(paint_row(
            &cut(&(base + &more), inner),
            NEW_VERSION_ROW,
            color,
        ));
    } else {
        lines.push(paint_row(
            &cut(&format!(" {}", list.version), inner),
            GREY_ROW,
            color,
        ));
    }
    if !list.tooltip.is_empty() {
        // The tooltip: from the last row up, over the rows below the services.
        let rows = tooltip_rows(list.tooltip, inner, lines.len() - foot);
        let at = lines.len() - rows.len();
        for (index, text) in rows.into_iter().enumerate() {
            lines[at + index] = paint_row(&format!(" {text}"), GREY_ROW, color);
        }
    }
}

/// The title row of the service list: the title, and the names of the git `columns` at the right,
/// up to the cell `end`.
fn service_head(
    title: &str,
    columns: &[(String, usize)],
    end: usize,
    inner: usize,
    color: bool,
) -> String {
    if columns.is_empty() {
        return paint_row(&cut(title, inner), SERVICE_TITLE, color);
    }
    let head: Vec<String> = columns
        .iter()
        .map(|(name, size)| format!("{name:>size$}"))
        .collect();
    let head = head.join("  ");
    let gap = " ".repeat(end - width_of(title) - width_of(&head));
    if color {
        format!("\x1b[{SERVICE_TITLE}m{title}{gap}\x1b[0;{GREY_ROW}m{head}\x1b[K\x1b[0m")
    } else {
        format!("{title}{gap}{head}")
    }
}

/// The color and the mark of the cell of a service: `!` waits for a person, `+` is open, and `-`
/// has no pane.
fn cell_mark(cell: Cell) -> (&'static str, char) {
    match cell {
        Cell::Waiting => (WAITING_CELL, '!'),
        Cell::Open => (OPEN_CELL, '+'),
        Cell::Closed => (CLOSED_CELL, '-'),
    }
}

/// The text of a tooltip in rows of `inner` cells with 1 space at the left, `room` rows or fewer.
/// The last row of a text with no room ends with `…`.
fn tooltip_rows(text: &str, inner: usize, room: usize) -> Vec<String> {
    let mut rows = wrap(text, inner.saturating_sub(1).max(1));
    if rows.is_empty() {
        rows.push(String::new());
    }
    let room = room.max(1);
    if rows.len() > room {
        rows.truncate(room);
        let last = rows.pop().unwrap_or_default();
        rows.push(cut(&last, inner.saturating_sub(2).max(1)) + "…");
    }
    rows
}

/// The lines of the board pane, and its click areas.
pub struct PaneFrame {
    pub lines: Vec<String>,
    /// The service or the agent of each row of the service list. A row counts from 1 at the top
    /// of the pane.
    pub rows: BTreeMap<usize, String>,
    /// The task of each row with a close cell.
    pub closes: BTreeMap<usize, String>,
    /// The scroll position in its limits.
    pub scroll: usize,
    /// The scroll position of the rows of the services in its limits.
    pub services_scroll: usize,
    /// The scroll position of the rows of `WAITS` in its limits.
    pub waits_scroll: usize,
    /// The first row of the section `WAITS`, or of the service list with no wait.
    pub waits_top: usize,
    /// The first row of the service list. A row counts from 1 at the top of the pane.
    pub services_top: usize,
}

/// The key of each row of the area of the services: the service, "" for its lines 1 to 3, and
/// the key of its worktree row.
fn area_keys(list: &Services) -> Vec<String> {
    let mut keys = Vec::new();
    for row in &list.rows {
        keys.extend([row.name.to_string(), String::new(), String::new()]);
        if list
            .work
            .as_ref()
            .is_some_and(|work| work.worktrees.contains_key(row.name))
        {
            keys.extend([String::new(), format!("{WORKTREE_KEY}{}", row.name)]);
        }
    }
    keys
}

/// The service list in a pane of `height` rows. A list that needs more than half of the rows
/// shows the rows of its services in a scroll view, from the scroll position `scroll`: the view
/// gets the other rows of the half, and `MIN_AREA` rows at the least. The result: the rows of the
/// list, the key of each row ("" for a row with no key), and the scroll position in its limits.
fn service_box(list: &Services, height: usize, scroll: usize) -> (Vec<String>, Vec<String>, usize) {
    let mut rows = services(list);
    let area = area_keys(list);
    let limit = height / 2;
    let room = if rows.len() <= limit {
        area.len()
    } else {
        limit.saturating_sub(rows.len() - area.len()).max(MIN_AREA)
    };
    let range = SERVICE_HEAD_ROWS..SERVICE_HEAD_ROWS + area.len();
    let (shown, scroll) = view(&rows[range.clone()], room, scroll, list.width, |marker| {
        paint_row(marker, GREY_ROW, list.color)
    });
    let mut keys = vec![String::new(); SERVICE_HEAD_ROWS];
    // The last shown row is the `lines:` row when the area has more rows than its room.
    let body = shown.len() - usize::from(area.len() > room);
    keys.extend(area[scroll..scroll + body].iter().cloned());
    keys.resize(SERVICE_HEAD_ROWS + shown.len(), String::new());
    if !list.agents.is_empty() {
        keys.push(String::new());
        keys.extend(list.agents.iter().map(|agent| agent.to_string()));
    }
    rows.splice(range, shown);
    (rows, keys, scroll)
}

/// The section `WAITS` of the pane.
#[derive(Default)]
pub struct WaitList {
    pub rows: Vec<waits::Row>,
    /// The time now, in seconds since 1970.
    pub now: i64,
    /// The scroll position of the rows.
    pub scroll: usize,
}

/// The row of a wait: the loader, the name in `size` cells, the text, and the time at the right end.
/// In a narrow pane, the time goes away first, then the end of the text.
fn wait_row(row: &waits::Row, size: usize, now: i64, list: &Services) -> String {
    // 1 empty cell, the loader and 1 empty cell come before the text, as in a service row.
    let room = list.width.saturating_sub(4).max(1);
    let time = waits::time_text(&row.since, now);
    let text = format!("{:<size$}  {}", row.name, row.text);
    let back = if list.hover == Some(&row.key) {
        HOVER_ROW
    } else {
        SERVICE_ROW
    };
    if row.stuck {
        // Nothing works there: a red row with no loader, and the time is in the text.
        let text = cut(&format!("{text} {time}"), room);
        return match list.color {
            true => format!("\x1b[{back}m   \x1b[{WAITING_CELL}m{text}\x1b[K\x1b[0m"),
            false => format!("   {text}"),
        };
    }
    let mut text = cut(&text, room);
    if width_of(&text) + 2 + width_of(&time) <= room {
        text = format!("{text}{time:>size$}", size = room - width_of(&text));
    }
    if !list.color {
        return format!(" {LOADER_MARK} {text}");
    }
    format!("\x1b[{back}m \x1b[{LOADER_CELL}m{LOADER_MARK}\x1b[0;{back}m {text}\x1b[K\x1b[0m")
}

/// The section `WAITS` in a pane of `height` rows: the title and the rows, in 1/4 of the rows of the
/// pane at most, and `MIN_AREA` rows below the title at the least. The result is as the result of
/// `service_box`. With no wait, there is no section.
fn wait_box(waits: &WaitList, list: &Services, height: usize) -> (Vec<String>, Vec<String>, usize) {
    if waits.rows.is_empty() {
        return (Vec::new(), Vec::new(), 0);
    }
    let size = waits.rows.iter().map(|row| width_of(&row.name)).max();
    let rows: Vec<String> = waits
        .rows
        .iter()
        .map(|row| wait_row(row, size.unwrap_or(0), waits.now, list))
        .collect();
    let room = (height / 4).saturating_sub(1).max(MIN_AREA);
    let (shown, scroll) = view(&rows, room, waits.scroll, list.width, |marker| {
        paint_row(marker, GREY_ROW, list.color)
    });
    // A row of `WAITS` has a key. The `lines:` row has none.
    let mut keys = vec![String::new()];
    let body = shown.len() - usize::from(rows.len() > room);
    let below = waits.rows[scroll..scroll + body].iter();
    keys.extend(below.map(|row| row.key.clone()));
    keys.resize(shown.len() + 1, String::new());
    let title = cut(&format!(" WAITS ({})", rows.len()), list.width);
    let mut lines = vec![paint_row(&title, SERVICE_TITLE, list.color)];
    lines.extend(shown);
    (lines, keys, scroll)
}

/// The text that draws the loader of each row of `WAITS` of the frame `shown` over its cell, for the
/// time `elapsed` since the start. A stuck reviewer has no loader. It is empty with no loader. `hover`: the key of the hover row.
pub fn loaders(shown: &PaneFrame, hover: Option<&str>, elapsed: Duration) -> String {
    let mark = LOADER[(elapsed.as_millis() / FRAME.as_millis()) as usize % LOADER.len()];
    shown
        .rows
        .iter()
        .filter(|(_, key)| waits::of_key(key).is_some_and(|(kind, _)| kind != Kind::Reviewer))
        .map(|(y, key)| {
            let back = if hover == Some(key) {
                HOVER_ROW
            } else {
                SERVICE_ROW
            };
            format!("\x1b[{y};2H\x1b[{back};{LOADER_CELL}m{mark}\x1b[0m")
        })
        .collect()
}

/// The lines of the pane: the task list in the rows above the section `WAITS` and the service list.
/// `scroll` is the scroll position of the task list, and `services_scroll` of the rows of the
/// services.
pub fn pane(
    board: &Board,
    git: &[GitLine],
    list: &Services,
    waits: &WaitList,
    height: usize,
    scroll: usize,
    services_scroll: usize,
) -> PaneFrame {
    let (block, keys, services_scroll) = service_box(list, height, services_scroll);
    let (section, wait_keys, waits_scroll) = wait_box(waits, list, height);
    let room = height.saturating_sub(block.len() + section.len());
    let options = Tasks {
        width: list.width,
        color: list.color,
        done: false,
        head: None,
        closes: true,
    };
    let (full, marks) = tasks(board, git, &options);
    let (shown, scroll) = scroll_view(&full, room, scroll, list.width, list.color);
    // The last shown row is the `lines:` row when the list has more lines than the rows.
    let body = shown.len() - usize::from(full.len() > room && room >= 2);
    let closes = marks
        .into_iter()
        .filter(|(index, _)| *index >= scroll && *index - scroll < body)
        .map(|(index, id)| (index - scroll + 1, id))
        .collect();
    let mut lines = shown;
    lines.resize(room.max(lines.len()), String::new());
    let start = lines.len();
    let services_top = start + section.len() + 1;
    lines.extend(section);
    lines.extend(block);
    let rows = wait_keys
        .into_iter()
        .chain(keys)
        .enumerate()
        .filter(|(_, key)| !key.is_empty())
        .map(|(index, key)| (start + 1 + index, key))
        .collect();
    PaneFrame {
        lines,
        rows,
        closes,
        scroll,
        services_scroll,
        waits_scroll,
        waits_top: start + 1,
        services_top,
    }
}

/// The column of the close cell of a task in a pane of `width` cells: the last cell of the list.
/// The first column is 1.
pub fn close_column(width: usize) -> usize {
    width.max(MIN_WIDTH) - 1
}

/// The column of the blue cell in a pane of `width` cells: the last cell of the service list. The
/// first column is 1.
pub fn blue_column(width: usize) -> usize {
    width.saturating_sub(1).max(4)
}

/// The column of the magenta cell and of the red cell of a work in a pane of `width` cells: 1 empty
/// cell before the blue cell.
pub fn sync_column(width: usize) -> usize {
    blue_column(width).saturating_sub(SYNC_SPACE)
}

/// True for a click or a pointer on the magenta cell or the red cell: the cell, or its empty cell
/// at the left. The empty cell at its right belongs to the blue cell.
pub fn on_sync(x: usize, width: usize) -> bool {
    let column = sync_column(width);
    x == column || x + 1 == column
}

/// True for a click or a pointer on the cell `column`, or on the cell on each side of it.
pub fn near(x: usize, column: usize) -> bool {
    x.abs_diff(column) <= 1
}

/// The facts of the tooltips of the board.
pub struct Tips<'a> {
    pub board: &'a Board,
    /// The agents with a live pane.
    pub opened: &'a [&'a str],
    /// The label of the CLI of each agent, and the label of its CLI, model and effort:
    /// (`Claude Code`, `Claude Code · Opus 5.5 / high`).
    pub runtimes: &'a BTreeMap<String, (String, String)>,
    /// The Architect and codereview: they have no service pane.
    pub agents: &'a [&'a str],
    /// The worktrees of the work, and the branch on origin that a work follows.
    pub worktrees: Option<&'a BTreeMap<String, (String, Option<State>)>>,
    pub base: &'a str,
}

/// The tooltip of the button at the pointer (`x`, `y`) of the pane `shown`, or an empty text when
/// the pointer is on no button. The areas are the areas of the clicks.
pub fn tooltip(x: usize, y: usize, width: usize, shown: &PaneFrame, tips: &Tips) -> String {
    if let Some(id) = shown.closes.get(&y)
        && near(x, close_column(width))
    {
        let title = tips
            .board
            .items
            .iter()
            .find(|item| item.id == *id)
            .map(|item| item.title.as_str())
            .unwrap_or_default();
        return format!("Remove {id} from the board: {title}")
            .trim_end_matches(": ")
            .to_string();
    }
    let Some(key) = shown.rows.get(&y) else {
        return String::new();
    };
    match waits::of_key(key) {
        Some((Kind::Pull, service)) => {
            format!("Show the pull request that the board waits for in {service}.")
        }
        Some((Kind::Commit, service)) => {
            format!("Show the commit that the board waits for in {service}.")
        }
        Some((Kind::Reviewer, name)) => {
            format!("{name} is idle with no report: show its popup, and go to its pane.")
        }
        Some((Kind::Message, _)) => {
            "The board cannot type a message to the Architect: show the cause.".to_string()
        }
        None => row_tip(key, x, width, tips),
    }
}

/// The tooltip of the row with the key `key` of the service list, at the column `x`.
fn row_tip(key: &str, x: usize, width: usize, tips: &Tips) -> String {
    if let Some(service) = key.strip_prefix(WORKTREE_KEY) {
        return if on_sync(x, width) {
            format!("Close the worktree of {service}: a check of its changes, then a question.")
        } else {
            String::new()
        };
    }
    if let Some((_, state)) = tips.worktrees.and_then(|worktrees| worktrees.get(key))
        && on_sync(x, width)
    {
        // The commits that only origin has: the second side of the first branch column.
        let new = state
            .as_ref()
            .and_then(|state| state.branches.first().copied().flatten())
            .map_or("new commits not known yet".to_string(), |(_, behind)| {
                if behind == 1 {
                    "1 new commit".to_string()
                } else {
                    format!("{behind} new commits")
                }
            });
        return format!(
            "Sync the worktree of {key} with origin/{}: {new}. Fast-forward only.",
            tips.base
        );
    }
    let (cli, label) = tips.runtimes.get(key).cloned().unwrap_or_default();
    if near(x, blue_column(width)) {
        return format!("CLI, model and effort of {key}: {label}. Click to change them.");
    }
    if tips.agents.contains(&key) {
        String::new()
    } else if tips.opened.contains(&key) {
        format!("Go to the pane of {key}.")
    } else {
        format!("Open the pane of {key} and start {cli} in it.")
    }
}
