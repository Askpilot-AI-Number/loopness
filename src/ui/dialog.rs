//! The 4 popups: the question, the refusal, the move map and the panes that wait for a person
//! (`docs/scenarios/buttons.md`).
//!
//! This module draws the rows of a popup and reads its input. It runs no tmux and no terminal. A
//! popup has a black area, and a dark footer with its buttons at the bottom. The positive button
//! (Yes, OK) is orange at the left, and the negative button (No, Cancel) is grey at the right. The
//! refusal, the move map and the list of the panes have an orange heading. The border is the border
//! of tmux.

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
    /// The panes that wait for a person: 1 row for each text, and Close.
    NeedsYou { panes: Vec<String> },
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
pub(crate) const BASE: &str = "38;5;231;48;2;0;0;0";
/// The black background of a popup.
pub(crate) const BLACK: &str = "48;2;0;0;0";
pub(crate) const TITLE: &str = "38;5;231;48;2;0;0;0;1";
pub(crate) const TEXT: &str = "38;5;252;48;2;0;0;0";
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
pub(crate) const FOOTER_ROWS: usize = 4;
const BUTTON_WIDTH: usize = 14;
const BUTTON_GAP: usize = 4;
const FOOTER_MARGIN: usize = 2;
const BUTTON_TOP: &str = "▄";
const BUTTON_BOTTOM: &str = "▀";
/// The empty rows after a heading.
const HEADING_GAP: usize = 2;
/// The width of the question and of the refusal.
pub(crate) const WIDTH: usize = 64;
/// The move map: the width of a column, the space between 2 columns, the smallest width.
const COLUMN_WIDTH: usize = 22;
const COLUMN_GAP: usize = 2;
const MAP_MIN_WIDTH: usize = 60;
const BOTTOM_LABEL: &str = "+ bottom";
const NEW_COLUMN_LABEL: &str = "+ new column";
/// The cells around the text of a row of a pane that waits: 3 at the left and 3 at the right.
const PANE_MARGIN: usize = 6;
const NO_PANE: &str = "No pane waits for you.";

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
            Popup::NeedsYou { panes } => {
                let longest = panes.iter().map(|text| text.chars().count()).max();
                (
                    WIDTH.max(longest.unwrap_or(0) + PANE_MARGIN),
                    3 + HEADING_GAP + panes.len().max(1) + 1 + FOOTER_ROWS,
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
            Popup::NeedsYou { panes } => {
                let (rows, areas) = pane_rows(panes, width);
                // Not the code 100 of the other Close: it is the code of the row 35 too.
                (rows, areas, vec![(CANCEL, "Close")], Vec::new())
            }
        };
        fit(body, body_areas, &positive, &negative, width, height)
    }

    /// The answer in the input, and the rest of the input that can be the start of a sequence.
    pub fn answer(&self, input: &[u8], areas: &[(i32, Area)]) -> (Option<i32>, Vec<u8>) {
        let (events, rest) = events(input);
        for event in &events {
            if let Event::Press(x, y) = event
                && let Some(answer) = area_at(areas, *x, *y)
            {
                return (Some(answer), Vec::new());
            }
        }
        for event in events {
            let answer = match (self, event) {
                (Popup::Question { .. }, Event::Key(b'y' | b'Y')) => Some(YES),
                (Popup::Question { .. }, Event::Key(b'n' | b'N')) => Some(NO),
                (Popup::Refusal { .. }, Event::Key(b'\r' | b'\n' | b'o' | b'O')) => Some(OK),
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

/// The words of `text` in lines of `width` characters or fewer. A longer word continues on the
/// next lines.
pub(crate) fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    let mut words: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        let chars: Vec<char> = word.chars().collect();
        words.extend(
            chars
                .chunks(width)
                .map(|part| part.iter().collect::<String>()),
        );
    }
    for word in words {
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
pub(crate) fn center(text: &str, width: usize) -> String {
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
pub(crate) fn row(parts: &[(String, &str)]) -> String {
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

pub(crate) fn centered(text: &str, width: usize, color: &str) -> String {
    let text: String = text.chars().take(width.saturating_sub(1)).collect();
    let space = (width.saturating_sub(text.chars().count())) / 2;
    row(&[(" ".repeat(space), BASE), (text, color)])
}

/// The heading: an orange row, each line of the title in the middle, an orange row, then the empty
/// rows after it.
pub(crate) fn heading(lines: &[String], width: usize) -> Vec<String> {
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
/// `negative` has 1 button or none: a second button would be on top of the first.
pub(crate) fn fit(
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
    // The negative button is at the right edge, after the positive button.
    let right = width.saturating_sub(FOOTER_MARGIN + negative.len() * BUTTON_WIDTH);
    column = column.max(right);
    for (answer, label) in negative {
        places.push((column, *answer, label, NEGATIVE));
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
    // The 2 styles of a button, `POSITIVE` and `NEGATIVE`, each have a background.
    let start = style
        .find("48;2;")
        .expect("the style of a button has a background");
    let rgb: Vec<&str> = style[start + 5..].split(';').take(3).collect();
    format!("38;2;{}", rgb.join(";"))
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
    let tallest = columns.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let mut areas = Vec::new();
    // Each row of places has 1 empty row under it.
    for line in 0..tallest {
        let top = rows.len() + 1;
        let mut parts = vec![(" ".repeat(start), BASE)];
        for (index, buttons) in columns.iter().enumerate() {
            if index > 0 {
                parts.push((" ".repeat(COLUMN_GAP), BASE));
            }
            match buttons.get(line) {
                Some((label, color, choice)) => {
                    let label: String = label.chars().take(size.saturating_sub(2)).collect();
                    parts.push((center(&label, size), color));
                    if let Some(choice) = choice.filter(|choice| *choice < MAX_CHOICES) {
                        let left = start + index * (size + COLUMN_GAP) + 1;
                        areas.push((CHOICE + choice as i32, (left, left + size - 1, top, top)));
                    }
                }
                None => parts.push((" ".repeat(size), BASE)),
            }
        }
        rows.push(row(&parts));
        rows.push(row(&[]));
    }
    (rows, areas)
}

/// The rows of the panes that wait for a person above the footer, and the area of each row.
fn pane_rows(panes: &[String], width: usize) -> (Vec<String>, Vec<(i32, Area)>) {
    let mut rows = heading(&[format!("NEEDS YOU  {}", panes.len())], width);
    if panes.is_empty() {
        rows.push(centered(NO_PANE, width, TEXT));
    }
    let size = width.saturating_sub(PANE_MARGIN);
    let mut areas = Vec::new();
    for (answer, text) in (CHOICE..).zip(panes) {
        rows.push(row(&[
            ("  ".to_string(), BASE),
            (format!(" {text:<size$.size$} "), PANE),
        ]));
        areas.push((answer, (3, size + 4, rows.len(), rows.len())));
    }
    rows.push(row(&[]));
    (rows, areas)
}

/// An event of the input of a popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Event {
    /// A press of the left mouse button at a column and a row (from 1).
    Press(usize, usize),
    /// A key that is not part of a sequence.
    Key(u8),
    /// A wheel turn or a scroll key.
    Scroll(Scroll),
    /// The key Left or Shift-Tab: the question before, in a form (`src/ui/form.rs`).
    Previous,
    /// The key Right: the next question.
    Next,
    /// A movement of the mouse to a column and a row, with no button or with a button held.
    Motion(usize, usize),
    /// The mouse event of no real button (255) that a command types into a pane to wake its
    /// program (`src/ui/buttons.rs`).
    Wake,
}

/// A change of the view of the log popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scroll {
    Rows(i64),
    /// A turn of the mouse wheel: its rows, and the column and the row of the pointer (from 1).
    Wheel(i64, usize, usize),
    PageUp,
    PageDown,
    Home,
    End,
}

/// The rows of 1 turn of the mouse wheel.
const WHEEL_ROWS: i64 = 3;

/// The events of the input, and the rest of the input that can be the start of a sequence. A
/// lone Escape, a report of the terminal and an unknown sequence give no event.
pub(crate) fn events(input: &[u8]) -> (Vec<Event>, Vec<u8>) {
    let mut events = Vec::new();
    let mut at = 0;
    while at < input.len() {
        if input[at] != 0x1b {
            events.push(Event::Key(input[at]));
            at += 1;
            continue;
        }
        match input.get(at + 1) {
            // A lone Escape at the end can be the start of a sequence: keep it for the next read.
            None => return (events, input[at..].to_vec()),
            Some(b'[') => {
                let mut end = at + 2;
                while end < input.len() && (0x20..=0x3f).contains(&input[end]) {
                    end += 1;
                }
                if end >= input.len() {
                    return (events, input[at..].to_vec());
                }
                events.extend(csi_event(&input[at + 2..end], input[end]));
                at = end + 1;
            }
            Some(b'O') => {
                let Some(key) = input.get(at + 2) else {
                    return (events, input[at..].to_vec());
                };
                events.extend(ss3_event(*key));
                at += 3;
            }
            // Escape and a key: Escape does nothing.
            Some(_) => at += 1,
        }
    }
    (events, Vec::new())
}

/// The event of a sequence `ESC [` with the parameters `body` and the final byte `last`: a mouse
/// report, an arrow or a scroll key. Other sequences give no event.
fn csi_event(body: &[u8], last: u8) -> Option<Event> {
    if let Some(mouse) = body.strip_prefix(b"<") {
        return mouse_event(mouse, last);
    }
    match (body, last) {
        (b"5", b'~') => Some(Event::Scroll(Scroll::PageUp)),
        (b"6", b'~') => Some(Event::Scroll(Scroll::PageDown)),
        (b"1", b'~') => Some(Event::Scroll(Scroll::Home)),
        (b"4", b'~') => Some(Event::Scroll(Scroll::End)),
        (b"", b'Z') => Some(Event::Previous),
        (b"", last) => ss3_event(last),
        _ => None,
    }
}

/// The event of a mouse report in SGR form, after `ESC [ <`: the button, the column, the row and
/// `M`. Only a press of the left button, a movement, the wheel and the wake report (255) give an
/// event. A release (`m`) and the other buttons give no event.
fn mouse_event(mouse: &[u8], last: u8) -> Option<Event> {
    let fields: Vec<usize> = String::from_utf8_lossy(mouse)
        .split(';')
        .filter_map(|field| field.parse().ok())
        .collect();
    match (last, fields.as_slice()) {
        (b'M', [0, x, y]) => Some(Event::Press(*x, *y)),
        (b'M', [255, _, _]) => Some(Event::Wake),
        // Bit 32: a movement. Bit 64 with it is not a movement but the wheel.
        (b'M', [button, x, y]) if button & 32 != 0 && button & 64 == 0 => {
            Some(Event::Motion(*x, *y))
        }
        (b'M', [64, x, y]) => Some(Event::Scroll(Scroll::Wheel(-WHEEL_ROWS, *x, *y))),
        (b'M', [65, x, y]) => Some(Event::Scroll(Scroll::Wheel(WHEEL_ROWS, *x, *y))),
        _ => None,
    }
}

/// The event of the sequence `ESC O` and `key`, or `ESC [` and `key`: an arrow, Home or End. Other
/// keys give no event.
fn ss3_event(key: u8) -> Option<Event> {
    match key {
        b'A' => Some(Event::Scroll(Scroll::Rows(-1))),
        b'B' => Some(Event::Scroll(Scroll::Rows(1))),
        b'C' => Some(Event::Next),
        b'D' => Some(Event::Previous),
        b'H' => Some(Event::Scroll(Scroll::Home)),
        b'F' => Some(Event::Scroll(Scroll::End)),
        _ => None,
    }
}

/// The answer of the area that `event` presses, and the key of `event`.
pub(crate) fn area_and_key(event: Event, areas: &[(i32, Area)]) -> (Option<i32>, Option<u8>) {
    let area = match event {
        Event::Press(x, y) => area_at(areas, x, y),
        _ => None,
    };
    let key = match event {
        Event::Key(key) => Some(key),
        _ => None,
    };
    (area, key)
}

/// The answer of the area at the column `x` and the row `y`.
pub(crate) fn area_at(areas: &[(i32, Area)], x: usize, y: usize) -> Option<i32> {
    areas
        .iter()
        .find(|(_, (left, right, top, bottom))| {
            (*left..=*right).contains(&x) && (*top..=*bottom).contains(&y)
        })
        .map(|(answer, _)| *answer)
}

/// The answer of the log popup: Close.
pub const CLOSE: i32 = 100;
/// The width of the time of a line (`2026-12-11 23:15:03`) and the cells after it.
const TIME_WIDTH: usize = 19;
const TIME_GAP: usize = 2;
const LOG_TIME: &str = "38;5;245;48;2;0;0;0";
/// The dotted line between 2 lines of the log.
const SEPARATOR: &str = "┈";
const SEPARATOR_COLOR: &str = "38;5;240;48;2;0;0;0";
/// The scroll bar: a dark grey track and a light grey thumb.
const TRACK: &str = "38;5;238;48;2;0;0;0";
const THUMB: &str = "38;5;250;48;2;0;0;0";
const EMPTY_LOG: &str = "The loop log has no lines yet.";
const EMPTY_TEXT: &str = "The file is empty.";
/// The rows of the heading of the log popup, and the empty row above its footer.
const LOG_HEAD_ROWS: usize = 3 + HEADING_GAP;
const LOG_FOOT_ROWS: usize = 1 + FOOTER_ROWS;

/// The popup of the loop log: its lines (the local time and the text) and the place of the view.
/// `first` is the first row of the log that the view shows. None is the bottom: the view follows
/// the new lines. With a `title`, the popup shows a text file: its lines, with no time and no line
/// between them.
#[derive(Debug, Clone, Default)]
pub struct LogView {
    entries: Vec<(String, String)>,
    first: Option<usize>,
    rows: usize,
    total: usize,
    title: Option<String>,
}

/// The cells of the scroll bar: the view shows `rows` of the `total` rows, from the row `first`.
/// `last` is the first row of the view at the bottom. When all rows fit, the cells are empty.
fn scroll_bar(rows: usize, total: usize, first: usize, last: usize) -> Vec<&'static str> {
    let mut bar = vec![""; rows];
    if total > rows {
        let size = (rows * rows / total).max(1);
        let top = ((rows - size) * first).checked_div(last).unwrap_or(0);
        for (index, cell) in bar.iter_mut().enumerate() {
            *cell = if (top..top + size).contains(&index) {
                "█"
            } else {
                "│"
            };
        }
    }
    bar
}

impl LogView {
    /// The width and the height that the log popup needs: the screen gives less.
    pub const SIZE: (usize, usize) = (140, 50);

    pub fn new(entries: Vec<(String, String)>) -> LogView {
        LogView {
            entries,
            ..LogView::default()
        }
    }

    /// The popup of a text file with the title `title`, for example a report of the gate. It starts
    /// at the first line of the file.
    pub fn text(title: &str, lines: Vec<String>) -> LogView {
        LogView {
            entries: lines
                .into_iter()
                .map(|line| (String::new(), line))
                .collect(),
            first: Some(0),
            title: Some(title.to_string()),
            ..LogView::default()
        }
    }

    /// The rows of the entries for text `width` cells wide: None is the line between 2 entries of
    /// the log. A long text continues on the next rows with no time.
    fn lines(&self, width: usize) -> Vec<Option<(String, String)>> {
        let mut lines = Vec::new();
        for (index, (time, text)) in self.entries.iter().enumerate() {
            if index > 0 && self.title.is_none() {
                lines.push(None);
            }
            let mut parts = wrap(text, width).into_iter();
            lines.push(Some((time.clone(), parts.next().unwrap_or_default())));
            lines.extend(parts.map(|part| Some((String::new(), part))));
        }
        lines
    }

    /// New lines of the log. The view stays where it is.
    pub fn set_entries(&mut self, entries: Vec<(String, String)>) {
        self.entries = entries;
    }

    /// The rows of the popup for `width` x `height` cells, and the area of Close.
    pub fn frame(&mut self, width: usize, height: usize) -> Frame {
        self.rows = height.saturating_sub(LOG_HEAD_ROWS + LOG_FOOT_ROWS).max(1);
        // A text file has no time column.
        let (time_width, gap) = if self.title.is_some() {
            (0, 0)
        } else {
            (TIME_WIDTH, TIME_GAP)
        };
        // 1 cell at the left, the time, the gap, the text, 1 cell, the bar.
        let text_width = width.saturating_sub(1 + time_width + gap + 2).max(10);
        let lines = self.lines(text_width);
        self.total = lines.len();
        let last = self.total.saturating_sub(self.rows);
        let first = self.first.unwrap_or(last).min(last);
        let bar = scroll_bar(self.rows, self.total, first, last);
        let count = self
            .title
            .clone()
            .unwrap_or_else(|| format!("LOOP LOG · {} lines", self.entries.len()));
        let empty = self.title.as_ref().map_or(EMPTY_LOG, |_| EMPTY_TEXT);
        let mut body = heading(&[count], width);
        for (index, cell) in bar.iter().enumerate() {
            let mut parts: Vec<(String, &str)> = match lines.get(first + index) {
                Some(None) => vec![
                    (" ".to_string(), BASE),
                    (
                        SEPARATOR.repeat(time_width + gap + text_width),
                        SEPARATOR_COLOR,
                    ),
                ],
                Some(Some((time, text))) => vec![
                    (" ".to_string(), BASE),
                    (format!("{time:<time_width$}"), LOG_TIME),
                    (" ".repeat(gap), BASE),
                    (format!("{text:<text_width$}"), BASE),
                ],
                None if lines.is_empty() && index == self.rows / 2 => {
                    vec![(center(empty, width.saturating_sub(2)), TEXT)]
                }
                None => Vec::new(),
            };
            if !cell.is_empty() {
                let used: usize = parts.iter().map(|(text, _)| text.chars().count()).sum();
                parts.push((" ".repeat(width.saturating_sub(1 + used)), BASE));
                parts.push((cell.to_string(), if *cell == "█" { THUMB } else { TRACK }));
            }
            body.push(row(&parts));
        }
        body.push(row(&[]));
        fit(body, Vec::new(), &[(CLOSE, "Close")], &[], width, height)
    }

    /// Close for a press on Close and for Enter. A wheel turn or a scroll key moves the view.
    pub fn answer(&mut self, input: &[u8], areas: &[(i32, Area)]) -> (Option<i32>, Vec<u8>) {
        let (events, rest) = events(input);
        for event in events {
            match event {
                Event::Press(x, y) if area_at(areas, x, y) == Some(CLOSE) => {
                    return (Some(CLOSE), Vec::new());
                }
                Event::Key(b'\r' | b'\n') => return (Some(CLOSE), Vec::new()),
                Event::Scroll(scroll) => self.scroll(scroll),
                _ => {}
            }
        }
        (None, rest)
    }

    /// The first row of the log that the view shows.
    pub fn first_row(&self) -> usize {
        let last = self.total.saturating_sub(self.rows);
        self.first.unwrap_or(last).min(last)
    }

    fn scroll(&mut self, change: Scroll) {
        let last = self.total.saturating_sub(self.rows) as i64;
        let now = self.first_row() as i64;
        let page = (self.rows as i64 - 1).max(1);
        let now = match change {
            Scroll::Rows(rows) | Scroll::Wheel(rows, _, _) => now + rows,
            Scroll::PageUp => now - page,
            Scroll::PageDown => now + page,
            Scroll::Home => 0,
            Scroll::End => last,
        }
        .clamp(0, last);
        // At the bottom, the view follows the new lines.
        self.first = if now >= last {
            None
        } else {
            Some(now as usize)
        };
    }
}
