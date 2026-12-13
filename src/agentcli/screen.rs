//! The screen of an agent pane: the input line, a dialog that waits for a person, the busy state
//! and the trust question. The marks come from `[clis.screen]`. loopness reads them with no case
//! difference: a CLI changes the case of a footer between versions (`docs/cli-checks.md`).

use crate::catalog::{Input, Screen};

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

/// The text of the input box: the last row with the prompt mark under a top border, and the rows
/// down to the bottom border.
fn box_content(screen: &Screen, text: &str) -> Option<String> {
    let rows: Vec<&str> = text.lines().collect();
    let at = (1..rows.len()).rev().find(|&i| {
        rows[i].contains(&screen.prompt_mark) && is_border(screen, rows[i - 1], &screen.box_top)
    })?;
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
    let row = drawn_rows(text)
        .into_iter()
        .rev()
        .map(clean)
        .find(|row| row.starts_with(&screen.prompt_mark))?;
    Some(row[screen.prompt_mark.len()..].to_string())
}

/// True for an input line with no text: only spaces, side borders or a placeholder.
fn is_empty(screen: &Screen, content: &str) -> bool {
    let mut text = clean(content);
    if let Some(border) = &screen.border {
        text = text.replace(border.as_str(), " ");
    }
    let text = text.trim();
    text.is_empty()
        || screen
            .placeholders
            .iter()
            .any(|mark| match mark.split_once('*') {
                // A `*` matches any text: a suggestion that changes from start to start.
                Some((start, end)) => {
                    text.len() >= start.len() + end.len()
                        && text.starts_with(start)
                        && text.ends_with(end)
                }
                None => text == mark || text.ends_with(mark.as_str()),
            })
}
