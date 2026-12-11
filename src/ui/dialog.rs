//! The 3 popups: the question, the refusal and the move map (`docs/scenarios/buttons.md`).
//!
//! This module draws the rows of a popup and reads its input. It runs no tmux and no terminal. A
//! popup has a black area, and a dark footer with its buttons at the bottom. The positive button
//! (Yes, OK) is orange at the left, and the negative button (No, Cancel) is grey at the right. The
//! refusal and the move map have an orange heading. The border is the border of tmux.

use serde::{Deserialize, Serialize};

/// The answers: the exit code of the program in the popup. No answer is 0, because tmux gives 0
/// when it shows no popup. A place of the move map is `CHOICE` + its index.
///
/// A program that a signal stops gives tmux the number of the signal (1 to 64), and a panic of
/// Rust gives 101. NO and CANCEL can be such a number: the result is then no or cancel. A place is
/// never such a number, so a stopped program moves no pane.
pub const YES: i32 = 100;
pub const OK: i32 = 100;
pub const NO: i32 = 1;
pub const CANCEL: i32 = 2;
pub const CHOICE: i32 = 65;
/// The most places of a move map: the codes of the places are 65 to 99.
const MAX_CHOICES: usize = 35;

/// An area of the popup: the left column, the right column, the top row and the bottom row. They
/// count from 1, as in a mouse event.
pub type Area = (usize, usize, usize, usize);

/// The rows of a popup, and the area of each answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub rows: Vec<String>,
    pub areas: Vec<(i32, Area)>,
}

/// A popup and its text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Popup {
    /// A question with Yes and No.
    Question { question: String, detail: String },
    /// An action that is not permitted, with the reason and OK.
    Refusal { title: String, reason: String },
    /// The map of a window: the person selects the new place of a pane.
    Move(MoveMap),
}

/// The data of the move map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveMap {
    /// The name of the pane that moves.
    pub pane: String,
    pub columns: Vec<MapColumn>,
    /// The place "+ new column", when it is a place.
    pub new_column: Option<usize>,
}

/// A column of the move map: its panes from the top, and the place "+ bottom".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapColumn {
    pub items: Vec<MapItem>,
    pub bottom: Option<usize>,
}

/// A pane of the move map. `choice` is the index of its place, or None when it is not a place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapItem {
    pub label: String,
    pub choice: Option<usize>,
    /// The pane that moves.
    pub own: bool,
}

// The colors: the parameters of an SGR escape sequence.
const BASE: &str = "38;5;231;48;2;0;0;0";
const TITLE: &str = "38;5;231;48;2;0;0;0;1";
const TEXT: &str = "38;5;252;48;2;0;0;0";
const HEADING: &str = "38;2;255;255;255;48;2;255;136;0;1";
const HEADING_FILL: &str = "38;2;255;255;255;48;2;255;136;0";
const FOOTER_BG: &str = "48;2;28;28;28";
const FOOTER_FILL: &str = "38;5;252;48;2;28;28;28";
const POSITIVE: &str = "38;2;0;0;0;48;2;255;136;0;1";
const NEGATIVE: &str = "38;2;0;0;0;48;2;158;158;158;1";
// The move map: the pane that moves is blue, a pane that is not a place is grey, a pane that is a
// place is white on dark grey, and a "+" place is blue on dark grey.
const OWN: &str = "38;5;231;48;2;10;132;255;1";
const FIXED: &str = "38;5;243;48;5;235";
const PANE: &str = "38;5;231;48;5;237;1";
const PLACE: &str = "38;2;10;132;255;48;5;236;1";

/// The footer: its rows, the width of a button label, the space between 2 buttons, and the space
/// from the edge. The first footer row is empty. A button is 3 rows: its label between 2 rows of
/// half blocks in its color.
const FOOTER_ROWS: usize = 4;
const BUTTON_WIDTH: usize = 14;
const BUTTON_GAP: usize = 4;
const FOOTER_MARGIN: usize = 2;
const BUTTON_TOP: &str = "▄";
const BUTTON_BOTTOM: &str = "▀";
/// The empty rows after a heading.
const HEADING_GAP: usize = 2;
/// The width of the question and of the refusal.
const WIDTH: usize = 64;
/// The move map: the width of a column, the space between 2 columns, the smallest width.
const COLUMN_WIDTH: usize = 22;
const COLUMN_GAP: usize = 2;
const MAP_MIN_WIDTH: usize = 60;
const BOTTOM_LABEL: &str = "+ bottom";
const NEW_COLUMN_LABEL: &str = "+ new column";

impl Popup {
    /// The width and the height that the popup needs, in the border of tmux.
    pub fn size(&self) -> (usize, usize) {
        match self {
            Popup::Question { question, detail } => {
                let (first, second) = text_lines(question, detail, WIDTH, 4, 4);
                let detail_rows = if second.is_empty() {
                    0
                } else {
                    1 + second.len()
                };
                (WIDTH, 1 + first.len() + detail_rows + 1 + FOOTER_ROWS)
            }
            Popup::Refusal { title, reason } => {
                let (first, second) = text_lines(title, reason, WIDTH, 2, 6);
                let reason_rows = if second.is_empty() {
                    0
                } else {
                    second.len() + 1
                };
                (
                    WIDTH,
                    2 + first.len() + HEADING_GAP + reason_rows + FOOTER_ROWS,
                )
            }
            Popup::Move(map) => {
                let columns = entries(map);
                let count = columns.len();
                let width = MAP_MIN_WIDTH
                    .max(count * COLUMN_WIDTH + count.saturating_sub(1) * COLUMN_GAP + 4);
                let tallest = columns.iter().map(Vec::len).max().unwrap_or(1).max(1);
                let hint = wrap(&hint(map), width.saturating_sub(4)).len().min(2);
                (
                    width,
                    3 + HEADING_GAP + hint + 1 + (2 * tallest - 1) + 1 + FOOTER_ROWS,
                )
            }
        }
    }

    /// The rows of the popup for `width` x `height` cells, and the area of each answer.
    pub fn frame(&self, width: usize, height: usize) -> Frame {
        let (body, body_areas, positive, negative) = match self {
            Popup::Question { question, detail } => {
                let (first, second) = text_lines(question, detail, width, 4, 4);
                let mut rows = vec![row(&[])];
                rows.extend(first.iter().map(|line| centered(line, width, TITLE)));
                if !second.is_empty() {
                    rows.push(row(&[]));
                    rows.extend(second.iter().map(|line| centered(line, width, TEXT)));
                }
                rows.push(row(&[]));
                (rows, Vec::new(), vec![(YES, "Yes")], vec![(NO, "No")])
            }
            Popup::Refusal { title, reason } => {
                let (first, second) = text_lines(title, reason, width, 2, 6);
                let mut rows = heading(&first, width);
                if !second.is_empty() {
                    rows.extend(second.iter().map(|line| centered(line, width, TEXT)));
                    rows.push(row(&[]));
                }
                (rows, Vec::new(), vec![(OK, "OK")], Vec::new())
            }
            Popup::Move(map) => {
                let (rows, areas) = map_rows(map, width);
                (rows, areas, Vec::new(), vec![(CANCEL, "Cancel")])
            }
        };
        fit(body, body_areas, &positive, &negative, width, height)
    }

    /// The answer in the input, and the rest of the input that can be the start of a sequence.
    pub fn answer(&self, input: &[u8], areas: &[(i32, Area)]) -> (Option<i32>, Vec<u8>) {
        let (presses, keys, rest) = read_input(input);
        for (x, y) in presses {
            if let Some((answer, _)) = areas.iter().find(|(_, (left, right, top, bottom))| {
                (*left..=*right).contains(&x) && (*top..=*bottom).contains(&y)
            }) {
                return (Some(*answer), Vec::new());
            }
        }
        for key in keys {
            let answer = match (self, key) {
                (Popup::Question { .. }, b'y' | b'Y') => Some(YES),
                (Popup::Question { .. }, b'n' | b'N') => Some(NO),
                (Popup::Refusal { .. }, b'\r' | b'\n' | b'o' | b'O') => Some(OK),
                _ => None,
            };
            if answer.is_some() {
                return (answer, Vec::new());
            }
        }
        (None, rest)
    }

    /// The answer when the terminal of the popup goes away: no, or cancel.
    pub fn gone(&self) -> i32 {
        match self {
            Popup::Move(_) => CANCEL,
            _ => NO,
        }
    }
}

/// The lines of a title and of a text, each with a maximum number of lines.
fn text_lines(
    title: &str,
    text: &str,
    width: usize,
    most: usize,
    most_text: usize,
) -> (Vec<String>, Vec<String>) {
    let room = width.saturating_sub(4).max(10);
    let mut first = wrap(title, room);
    first.truncate(most);
    if first.is_empty() {
        first.push(String::new());
    }
    let mut second = wrap(text, room);
    second.truncate(most_text);
    (first, second)
}

/// The words of `text` in lines of `width` characters or fewer. A longer word is cut.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let word: String = word.chars().take(width).collect();
        let length = line.chars().count();
        if length > 0 && length + 1 + word.chars().count() > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(&word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// The text `text` with `width` characters or fewer, in the middle of a field of `width`.
fn center(text: &str, width: usize) -> String {
    let text: String = text.chars().take(width).collect();
    let space = width - text.chars().count();
    format!(
        "{}{text}{}",
        " ".repeat(space / 2),
        " ".repeat(space - space / 2)
    )
}

/// A row of the black area: each part is a text and its color. The color fills the row to the
/// right edge (`ESC [ K`).
fn row(parts: &[(String, &str)]) -> String {
    fill(parts, BASE)
}

fn fill<C: AsRef<str>>(parts: &[(String, C)], background: &str) -> String {
    let mut text: String = parts
        .iter()
        .map(|(text, color)| format!("\x1b[{}m{text}", color.as_ref()))
        .collect();
    text.push_str(&format!("\x1b[{background}m\x1b[K\x1b[0m"));
    text
}

fn centered(text: &str, width: usize, color: &str) -> String {
    let text: String = text.chars().take(width.saturating_sub(1)).collect();
    let space = (width.saturating_sub(text.chars().count())) / 2;
    row(&[(" ".repeat(space), BASE), (text, color)])
}

/// The heading: an orange row, each line of the title in the middle, an orange row, then the empty
/// rows after it.
fn heading(lines: &[String], width: usize) -> Vec<String> {
    let empty: &[(String, &str)] = &[];
    let mut rows = vec![fill(empty, HEADING_FILL)];
    for line in lines {
        let text: String = line.chars().take(width.saturating_sub(1)).collect();
        let space = (width.saturating_sub(text.chars().count())) / 2;
        rows.push(fill(
            &[(" ".repeat(space), HEADING_FILL), (text, HEADING)],
            HEADING_FILL,
        ));
    }
    rows.push(fill(empty, HEADING_FILL));
    rows.extend((0..HEADING_GAP).map(|_| row(&[])));
    rows
}

/// The rows of the popup for `height` rows: the body, then the footer with the buttons at the
/// bottom. A body that is too long loses its last rows. The areas of the footer move with it.
fn fit(
    mut body: Vec<String>,
    body_areas: Vec<(i32, Area)>,
    positive: &[(i32, &str)],
    negative: &[(i32, &str)],
    width: usize,
    height: usize,
) -> Frame {
    let room = height.max(FOOTER_ROWS + 1) - FOOTER_ROWS;
    body.truncate(room);
    while body.len() < room {
        body.push(row(&[]));
    }
    let mut areas: Vec<(i32, Area)> = body_areas
        .into_iter()
        .filter(|(_, area)| area.3 <= room)
        .collect();
    let (footer, footer_areas) = footer(positive, negative, width, room + 1);
    body.extend(footer);
    areas.extend(footer_areas);
    Frame { rows: body, areas }
}

/// A part of a row: a text and its color.
type Part = (String, String);

/// The footer rows: the first row is empty, then the 3 rows of the buttons. `top` is the row of
/// the first footer row.
fn footer(
    positive: &[(i32, &str)],
    negative: &[(i32, &str)],
    width: usize,
    top: usize,
) -> (Vec<String>, Vec<(i32, Area)>) {
    let mut places: Vec<(usize, i32, &str, &str)> = Vec::new();
    let mut column = FOOTER_MARGIN;
    for (answer, label) in positive {
        places.push((column, *answer, label, POSITIVE));
        column += BUTTON_WIDTH + BUTTON_GAP;
    }
    let right = width.saturating_sub(
        FOOTER_MARGIN
            + negative.len() * BUTTON_WIDTH
            + negative.len().saturating_sub(1) * BUTTON_GAP,
    );
    column = column.max(right);
    for (answer, label) in negative {
        places.push((column, *answer, label, NEGATIVE));
        column += BUTTON_WIDTH + BUTTON_GAP;
    }
    let mut above: Vec<Part> = Vec::new();
    let mut middle: Vec<Part> = Vec::new();
    let mut below: Vec<Part> = Vec::new();
    let mut areas = Vec::new();
    let mut used = 0;
    for (start, answer, label, style) in places {
        let space = (" ".repeat(start - used), FOOTER_FILL.to_string());
        // The half blocks have the color of the button on the color of the footer.
        let side = format!("{};{FOOTER_BG}", foreground_of(style));
        above.push(space.clone());
        middle.push(space.clone());
        below.push(space);
        above.push((BUTTON_TOP.repeat(BUTTON_WIDTH), side.clone()));
        middle.push((center(label, BUTTON_WIDTH), style.to_string()));
        below.push((BUTTON_BOTTOM.repeat(BUTTON_WIDTH), side));
        areas.push((answer, (start + 1, start + BUTTON_WIDTH, top + 1, top + 3)));
        used = start + BUTTON_WIDTH;
    }
    let rows = [Vec::new(), above, middle, below]
        .iter()
        .map(|parts| fill(parts, FOOTER_FILL))
        .collect();
    (rows, areas)
}

/// The foreground color of the background color of a style: `48;2;R;G;B` gives `38;2;R;G;B`.
fn foreground_of(style: &str) -> String {
    match style.find("48;2;") {
        Some(start) => {
            let rgb: Vec<&str> = style[start + 5..].split(';').take(3).collect();
            format!("38;2;{}", rgb.join(";"))
        }
        None => "38;2;0;0;0".to_string(),
    }
}

/// The hint of the move map.
fn hint(map: &MoveMap) -> String {
    format!(
        "Click a pane to switch with it. Click a + place to move {} there.",
        map.pane
    )
}

/// The buttons of each column of the move map, from the top: the label, the color and the place.
/// The place "+ new column" is 1 more column at the right.
fn entries(map: &MoveMap) -> Vec<Vec<(String, &'static str, Option<usize>)>> {
    let mut columns: Vec<Vec<(String, &'static str, Option<usize>)>> = map
        .columns
        .iter()
        .map(|column| {
            let mut buttons: Vec<_> = column
                .items
                .iter()
                .map(|item| {
                    let color = match (item.own, item.choice) {
                        (true, _) => OWN,
                        (false, None) => FIXED,
                        (false, Some(_)) => PANE,
                    };
                    (item.label.clone(), color, item.choice)
                })
                .collect();
            if let Some(bottom) = column.bottom {
                buttons.push((BOTTOM_LABEL.to_string(), PLACE, Some(bottom)));
            }
            buttons
        })
        .collect();
    if let Some(new_column) = map.new_column {
        columns.push(vec![(
            NEW_COLUMN_LABEL.to_string(),
            PLACE,
            Some(new_column),
        )]);
    }
    columns
}

/// The rows of the move map above its footer, and the area of each place.
fn map_rows(map: &MoveMap, width: usize) -> (Vec<String>, Vec<(i32, Area)>) {
    let columns = entries(map);
    let count = columns.len().max(1);
    let size =
        ((width.saturating_sub(4 + COLUMN_GAP * (count - 1))) / count).clamp(6, COLUMN_WIDTH);
    let start = width.saturating_sub(count * size + COLUMN_GAP * (count - 1)) / 2;
    let mut rows = heading(&[format!("Move {}", map.pane)], width);
    let mut hint_lines = wrap(&hint(map), width.saturating_sub(4).max(10));
    hint_lines.truncate(2);
    rows.extend(hint_lines.iter().map(|line| centered(line, width, TEXT)));
    rows.push(row(&[]));
    let top = rows.len() + 1;
    let tallest = columns.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let mut areas = Vec::new();
    for line in 0..(2 * tallest - 1) {
        let mut parts = vec![(" ".repeat(start), BASE)];
        for (index, buttons) in columns.iter().enumerate() {
            if index > 0 {
                parts.push((" ".repeat(COLUMN_GAP), BASE));
            }
            match buttons.get(line / 2) {
                Some((label, color, choice)) if line % 2 == 0 => {
                    let label: String = label.chars().take(size.saturating_sub(2)).collect();
                    parts.push((center(&label, size), color));
                    if let Some(choice) = choice.filter(|choice| *choice < MAX_CHOICES) {
                        let left = start + index * (size + COLUMN_GAP) + 1;
                        areas.push((
                            CHOICE + choice as i32,
                            (left, left + size - 1, top + line, top + line),
                        ));
                    }
                }
                _ => parts.push((" ".repeat(size), BASE)),
            }
        }
        rows.push(row(&parts));
    }
    rows.push(row(&[]));
    (rows, areas)
}

/// The input of the popup: the positions of the presses of the left mouse button, the keys, and
/// the rest of the input that can be the start of a sequence. The keys have no byte of a sequence
/// (an arrow key, a mouse event, a report of the terminal), and no lone Escape.
fn read_input(input: &[u8]) -> (Vec<(usize, usize)>, Vec<u8>, Vec<u8>) {
    let (mut presses, mut keys) = (Vec::new(), Vec::new());
    let mut at = 0;
    while at < input.len() {
        if input[at] != 0x1b {
            keys.push(input[at]);
            at += 1;
            continue;
        }
        match input.get(at + 1) {
            // A lone Escape at the end can be the start of a sequence: keep it for the next read.
            None => return (presses, keys, input[at..].to_vec()),
            Some(b'[') => {
                let mut end = at + 2;
                while end < input.len() && (0x20..=0x3f).contains(&input[end]) {
                    end += 1;
                }
                if end >= input.len() {
                    return (presses, keys, input[at..].to_vec());
                }
                let body = &input[at + 2..end];
                let last = input[end];
                if let Some(mouse) = body.strip_prefix(b"<") {
                    let fields: Vec<usize> = String::from_utf8_lossy(mouse)
                        .split(';')
                        .filter_map(|field| field.parse().ok())
                        .collect();
                    if last == b'M' && fields.len() == 3 && fields[0] == 0 {
                        presses.push((fields[1], fields[2]));
                    }
                }
                at = end + 1;
            }
            Some(b'O') => at += 3,
            // Escape and a key: Escape does nothing.
            Some(_) => at += 1,
        }
    }
    (presses, keys, Vec::new())
}
