//! The screen of an agent pane: the input line, a dialog that waits for a person, the busy state
//! and the trust question. The marks come from `[clis.screen]`. loopness reads them with no case
//! difference: a CLI changes the case of a footer between versions (`docs/cli-checks.md`).

use crate::catalog::{Input, Screen};
use std::iter::Peekable;
use std::str::Chars;

/// The number of rows with text at the bottom of the screen where a dialog shows.
const DIALOG_ROWS: usize = 8;

/// The state of the input line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputState {
    /// The input line is empty.
    Submitted,
    /// The input line has text.
    Pending,
    /// A dialog waits for a person. Never type into it.
    Dialog,
    /// No input line of the CLI: a shell, or a screen that loopness does not know.
    Unknown,
}

/// A row with no padding characters: a TUI pads with U+00A0 and U+200B, not only with spaces.
fn clean(row: &str) -> String {
    row.replace(['\u{a0}', '\u{200b}'], " ")
}

fn has_mark(text: &str, marks: &[String]) -> bool {
    let text = text.to_lowercase();
    marks.iter().any(|mark| text.contains(&mark.to_lowercase()))
}

/// The rows of the screen down to the last row with text.
fn drawn_rows(text: &str) -> Vec<&str> {
    let mut rows: Vec<&str> = text.lines().collect();
    while rows.last().is_some_and(|row| clean(row).trim().is_empty()) {
        rows.pop();
    }
    rows
}

/// True when the last rows with text show a dialog that waits for a person.
pub fn shows_dialog(screen: &Screen, text: &str) -> bool {
    let rows: Vec<&str> = drawn_rows(text)
        .into_iter()
        .filter(|row| !clean(row).trim().is_empty())
        .collect();
    let start = rows.len().saturating_sub(DIALOG_ROWS);
    rows[start..]
        .iter()
        .any(|row| has_mark(row, &screen.dialog_marks))
}

/// True when the screen shows that the CLI works on a turn.
pub fn busy(screen: &Screen, text: &str) -> bool {
    has_mark(text, &screen.busy_marks)
}

/// True when the screen shows the trust question of the CLI.
pub fn asks_for_trust(screen: &Screen, text: &str) -> bool {
    has_mark(text, &screen.trust_marks)
}

/// The state of the input line. The prompt mark also marks the old messages and the cursor of a
/// dialog, so the dialog check comes first, and the shape of the input box counts.
pub fn input_state(screen: &Screen, text: &str) -> InputState {
    if shows_dialog(screen, text) {
        return InputState::Dialog;
    }
    let content = match screen.input {
        Input::Box => box_content(screen, text),
        Input::Line => line_content(screen, text),
    };
    match content {
        None => InputState::Unknown,
        Some(content) if is_empty(screen, &content) => InputState::Submitted,
        Some(_) => InputState::Pending,
    }
}

fn is_border(screen: &Screen, row: &str, start: &str) -> bool {
    row.matches(screen.rule_char.as_str()).count() >= screen.rule_min
        && clean(row).trim_start().starts_with(start)
}

/// The first row of the input line. A box: the last row with the prompt mark under a top border. A
/// line: the last row that starts with the prompt mark.
fn input_row(screen: &Screen, rows: &[&str]) -> Option<usize> {
    match screen.input {
        Input::Box => (1..rows.len()).rev().find(|&i| {
            rows[i].contains(&screen.prompt_mark) && is_border(screen, rows[i - 1], &screen.box_top)
        }),
        Input::Line => rows
            .iter()
            .rposition(|row| clean(row).starts_with(&screen.prompt_mark)),
    }
}

/// True when the screen shows an input line of the CLI, with or with no text.
pub fn shows_input_line(screen: &Screen, text: &str) -> bool {
    input_row(screen, &text.lines().collect::<Vec<_>>()).is_some()
}

/// The characters of `text` that a CLI draws as they are: no space, no border and no decoration.
fn bare(screen: &Screen, text: &str) -> String {
    let border = screen.border.as_deref().unwrap_or_default();
    clean(text)
        .chars()
        .filter(|c| !c.is_whitespace() && !border.contains(*c) && !screen.decoration.contains(*c))
        .collect()
}

/// A text that loopness typed into the empty input line of a CLI.
pub struct Typed {
    pub text: String,
    /// The first row with text below the input line, directly before the text. It is `bare`.
    below: Option<String>,
}

impl Typed {
    /// `before` is the screen directly before the text.
    pub fn new(screen: &Screen, before: &str, text: String) -> Typed {
        let rows: Vec<&str> = before.lines().collect();
        let below = input_row(screen, &rows).and_then(|at| {
            let mut below = rows[at + 1..].iter().map(|row| bare(screen, row));
            below.find(|row| !row.is_empty())
        });
        Typed { text, below }
    }

    /// True when `row` closes the input line: the bottom border of a box, or the row that was below
    /// the line before the text. A dialog in the place of the input line does not have this row.
    fn closed_by(&self, screen: &Screen, row: &str) -> bool {
        match screen.input {
            Input::Box => is_border(screen, row, &screen.box_bottom),
            Input::Line => self.below.as_ref() == Some(&bare(screen, row)),
        }
    }

    /// The rows of the input line that hold the text: the first row, the row after the last one,
    /// and true for the full text. The rows together must be the start of the text, and the next
    /// row with text must close the input line. So a row of a dialog does not count, also when it
    /// has the prompt mark of the CLI and the text quotes it. None: the input line has a different
    /// text, or no text.
    fn rows(&self, screen: &Screen, rows: &[&str]) -> Option<(usize, usize, bool)> {
        let at = input_row(screen, rows)?;
        let (_, first) = rows[at].split_once(&screen.prompt_mark)?;
        let text = bare(screen, &self.text);
        let mut shown = String::new();
        let mut end = at;
        for row in std::iter::once(&first).chain(&rows[at + 1..]) {
            let more = format!("{shown}{}", bare(screen, row));
            if !text.starts_with(&more) {
                break;
            }
            shown = more;
            end += 1;
        }
        let closed = rows.get(end).is_some_and(|row| self.closed_by(screen, row));
        (closed && !shown.is_empty()).then(|| (at, end, shown == text))
    }
}

/// True when the input line holds the text `typed`, or the start of it.
pub fn holds_typed(screen: &Screen, text: &str, typed: &Typed) -> bool {
    let rows: Vec<&str> = text.lines().collect();
    typed.rows(screen, &rows).is_some()
}

/// True when the input line holds the full text `typed` and no other text.
pub fn holds_whole(screen: &Screen, text: &str, typed: &Typed) -> bool {
    let rows: Vec<&str> = text.lines().collect();
    typed.rows(screen, &rows).is_some_and(|(_, _, whole)| whole)
}

/// `shows_dialog` after loopness typed `typed`: a mark of a dialog in this text in the input line
/// is not a dialog. The input line counts as 1 row with no text, so the check reads the same rows
/// as the check before the text.
pub fn shows_dialog_beside(screen: &Screen, text: &str, typed: &Typed) -> bool {
    let mut rows: Vec<&str> = text.lines().collect();
    if let Some((at, end, _)) = typed.rows(screen, &rows) {
        rows.splice(at..end, [screen.prompt_mark.as_str()]);
    }
    shows_dialog(screen, &rows.join("\n"))
}

/// The text of the input box: the row of the prompt mark, and the rows down to the bottom border.
fn box_content(screen: &Screen, text: &str) -> Option<String> {
    let rows: Vec<&str> = text.lines().collect();
    let at = input_row(screen, &rows)?;
    let row = rows[at];
    let mut content = row[row.find(&screen.prompt_mark)? + screen.prompt_mark.len()..].to_string();
    for row in &rows[at + 1..] {
        if is_border(screen, row, &screen.box_bottom) {
            break;
        }
        content.push(' ');
        content.push_str(row);
    }
    Some(content)
}

/// The text of the input line: the last row that starts with the prompt mark.
fn line_content(screen: &Screen, text: &str) -> Option<String> {
    let rows: Vec<&str> = text.lines().collect();
    let row = clean(rows[input_row(screen, &rows)?]);
    Some(row[screen.prompt_mark.len()..].to_string())
}

/// True for an input line with no text: only spaces, side borders or a placeholder. With a decoration
/// character of the CLI, only a placeholder is no text.
fn is_empty(screen: &Screen, content: &str) -> bool {
    let mut text = clean(content);
    if let Some(border) = &screen.border {
        text = text.replace(border.as_str(), " ");
    }
    let decoration = |c| screen.decoration.contains(c);
    let decorated = text.contains(decoration);
    let text = text.replace(decoration, " ");
    let text = text.trim();
    (text.is_empty() && !decorated)
        || screen
            .placeholders
            .iter()
            .any(|mark| text == mark || text.ends_with(mark.as_str()))
}

/// The text of a screen of `capture-pane -e`, with no escape sequence. With `drop_dim`, each dim
/// character (SGR 2) is a space: a CLI draws a suggestion of its own in dim text.
pub fn plain(escaped: &str, drop_dim: bool) -> String {
    text_of(escaped, |c| drop_dim && c != '\n')
}

/// The text of a screen of `capture-pane -e`. Each dim character for which `drop` is true is a space.
fn text_of(escaped: &str, drop: impl Fn(char) -> bool) -> String {
    let mut out = String::new();
    let mut dim = false;
    let mut chars = escaped.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            out.push(if dim && drop(c) { ' ' } else { c });
            continue;
        }
        match chars.next() {
            Some('[') => dim = skip_csi(&mut chars, dim),
            Some(']') => skip_osc(&mut chars),
            _ => {}
        }
    }
    out
}

/// Read the rest of a CSI sequence from `chars`: parameters, then a final byte. The result is the
/// dim state after the sequence: only `m` (SGR) changes it.
fn skip_csi(chars: &mut Peekable<Chars<'_>>, dim: bool) -> bool {
    let mut parameters = String::new();
    for c in chars.by_ref() {
        if ('@'..='~').contains(&c) {
            if c == 'm' {
                return sgr_dim(&parameters, dim);
            }
            break;
        }
        parameters.push(c);
    }
    dim
}

/// Read the rest of an OSC sequence from `chars`, for example a link: up to BEL or ESC \.
fn skip_osc(chars: &mut Peekable<Chars<'_>>) {
    while let Some(c) = chars.next() {
        if c == '\x07' || (c == '\x1b' && chars.next_if_eq(&'\\').is_some()) {
            break;
        }
    }
}

/// The dim state after the SGR parameters `parameters`: 2 sets it, 0 (or none) and 22 clear it. The
/// numbers of a color (`38;5;n`, `38;2;r;g;b`, also 48 and 58) are not attributes. A parameter
/// with `:` holds its sub-parameters in itself: tmux 3.7c sends double underline as `4:2`, and a
/// color can come as `38:2::r:g:b`.
fn sgr_dim(parameters: &str, mut dim: bool) -> bool {
    let parts: Vec<&str> = parameters.split(';').collect();
    let mut at = 0;
    while at < parts.len() {
        let (code, colon) = match parts[at].split_once(':') {
            Some((code, _)) => (code, true),
            None => (parts[at], false),
        };
        match code.parse().unwrap_or(0) {
            0 | 22 => dim = false,
            2 => dim = true,
            38 | 48 | 58 if !colon => {
                at += match parts.get(at + 1).map(|part| part.parse().unwrap_or(0)) {
                    Some(5) => 2,
                    Some(2) => 4,
                    _ => 0,
                };
            }
            _ => {}
        }
        at += 1;
    }
    dim
}

/// The state of the input line of a screen of `capture-pane -e`. With `dim_suggestions`, an input
/// line with only dim text is empty: the text is a suggestion of the CLI, not of a person. The prompt
/// mark stays: Claude Code 2.1.358 draws it in dim text too while it works, for example before
/// `Press up to edit queued messages`.
pub fn input_state_escaped(screen: &Screen, escaped: &str) -> InputState {
    let state = input_state(screen, &plain(escaped, false));
    let drop = |c| c != '\n' && !screen.prompt_mark.contains(c);
    if state == InputState::Pending
        && screen.dim_suggestions
        && input_state(screen, &text_of(escaped, drop)) == InputState::Submitted
    {
        return InputState::Submitted;
    }
    state
}
