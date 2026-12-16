//! The close popup of the red cell of a worktree row of the board (`docs/scenarios/board.md`): the
//! check of the worktree, a question, then the result of `loopness work remove`. The devkit design
//! (2026-12-01).

use crate::ui::dialog::{self, Area, Frame, centered, fit, heading, row, wrap};
use crate::ui::sync::count;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The data of the close popup: the worktree of a service, and what a close of it would lose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloseChoice {
    pub work: String,
    pub service: String,
    /// The folder of the worktree from the project root.
    pub folder: String,
    pub branch: String,
    /// The files that are not committed.
    pub files: Vec<String>,
    /// The commits that only the branch of the work or its HEAD has (`<hash> <subject>`), and the
    /// files that they change.
    pub commits: Vec<String>,
    pub commit_files: Vec<String>,
    /// The reviewers of a review of the service that runs now.
    pub reviews: Vec<String>,
    /// The agent of a service of the worktree works now.
    pub busy: bool,
    /// The services of the worktree: a repository with more than 1 service has 1 worktree, and the
    /// close removes the pane of each.
    pub services: Vec<String>,
    /// The project root: the folder of the close command.
    pub root: PathBuf,
    /// The variables of the session for the command: the tmux server and the work.
    pub env: Vec<(String, String)>,
}

impl CloseChoice {
    /// True when the close is not possible: a file is not committed, or a review runs.
    pub fn blocked(&self) -> bool {
        !self.files.is_empty() || !self.reviews.is_empty()
    }
}

/// The answers of the close popup: 100 when the worktree is removed, 102 when it is not, 2 for
/// Cancel and for OK of a close that is not possible.
pub const REMOVED: i32 = 100;
pub const FAILED: i32 = 102;
const CLOSE_AREA: i32 = 1;
const OK_AREA: i32 = 3;
/// The width and the height of the popup: the screen gives less.
pub const SIZE: (usize, usize) = (100, 30);
/// The files of 1 list: the popup gives the number of the others.
const MAX_FILES: usize = 8;
const GREY: &str = "38;5;245;48;2;0;0;0";
const AMBER: &str = "38;2;255;175;0;48;2;0;0;0;1";
const RED: &str = "38;2;255;0;0;48;2;0;0;0;1";
const GREEN: &str = "38;2;0;255;0;48;2;0;0;0;1";

/// The buttons of 1 side of the footer: the answer and the label of each.
type Buttons<'a> = Vec<(i32, &'a str)>;

/// What a press or a key of the close popup does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseAnswer {
    /// Close: the close starts.
    Start,
    /// The popup ends with this code.
    End(i32),
}

/// The close popup: the check and the question, then the close, then its result.
#[derive(Debug, Clone)]
pub struct ClosePopup {
    pub data: CloseChoice,
    /// The close runs.
    pub running: bool,
    /// The exit code of `work remove`, and its lines.
    pub result: Option<(i32, Vec<String>)>,
}

/// The blocks of the changes of the worktree. The files that are not committed get 1 block, and
/// the commits that are not on origin get 1 block. With neither, 1 block says that nothing is lost.
fn change_blocks(data: &CloseChoice) -> Vec<Vec<(String, &'static str)>> {
    let list = |files: &[String]| -> Vec<(String, &'static str)> {
        let mut lines: Vec<(String, &'static str)> = files
            .iter()
            .take(MAX_FILES)
            .map(|file| (file.clone(), dialog::TEXT))
            .collect();
        if files.len() > MAX_FILES {
            lines.push((format!("… and {} more", files.len() - MAX_FILES), GREY));
        }
        lines
    };
    let mut blocks = Vec::new();
    if !data.files.is_empty() {
        let mut block = vec![(
            format!(
                "✗ {} not committed. The close is not possible: it would delete them. Commit them, or remove them first.",
                count(data.files.len(), "file")
            ),
            RED,
        )];
        block.extend(list(&data.files));
        blocks.push(block);
    }
    if !data.commits.is_empty() {
        let mut block = vec![(
            format!(
                "⚠ {} not on origin, with {}. The branch {} keeps them after the close.",
                count(data.commits.len(), "commit"),
                count(data.commit_files.len(), "file"),
                data.branch
            ),
            AMBER,
        )];
        block.extend(list(&data.commits));
        block.extend(list(&data.commit_files));
        blocks.push(block);
    }
    if data.files.is_empty() && data.commits.is_empty() {
        blocks.push(vec![(
            "✓ No change: nothing of the worktree is lost.".to_string(),
            GREEN,
        )]);
    }
    blocks
}

/// The answer of an event before a close that is possible: Close or `y` starts the close, and
/// Cancel or `n` ends the popup.
fn start_or_cancel(area: Option<i32>, key: Option<u8>) -> Option<CloseAnswer> {
    if area == Some(CLOSE_AREA) || matches!(key, Some(b'y' | b'Y')) {
        return Some(CloseAnswer::Start);
    }
    if area == Some(dialog::CANCEL) || matches!(key, Some(b'n' | b'N')) {
        return Some(CloseAnswer::End(dialog::CANCEL));
    }
    None
}

impl ClosePopup {
    pub fn new(data: CloseChoice) -> ClosePopup {
        ClosePopup {
            data,
            running: false,
            result: None,
        }
    }

    /// The blocks of the check: each block is 1 line or more, with 1 empty row between 2 blocks.
    fn blocks(&self) -> Vec<Vec<(String, &'static str)>> {
        let data = &self.data;
        let mut blocks = vec![
            vec![(
                format!("Close the worktree of {}?", data.service),
                dialog::TITLE,
            )],
            vec![(format!("{} · branch {}", data.folder, data.branch), GREY)],
        ];
        blocks.extend(change_blocks(data));
        if !data.reviews.is_empty() {
            blocks.push(vec![(
                format!(
                    "✗ A review of {} runs now ({}). Close the worktree after its REVIEW COMPLETE.",
                    data.service,
                    data.reviews.join(", ")
                ),
                RED,
            )]);
        }
        let names = if data.services.is_empty() {
            data.service.clone()
        } else {
            data.services.join(", ")
        };
        if data.busy && !data.blocked() {
            blocks.push(vec![(
                format!("⚠ An agent of {names} works now. The close stops it."),
                AMBER,
            )]);
        }
        if !data.blocked() {
            let panes = if data.services.len() > 1 {
                format!("The panes of {names} close")
            } else {
                format!("The pane of {names} closes")
            };
            blocks.push(vec![(
                format!(
                    "{panes}, the folder of the worktree goes, and the work forgets {names}. The other worktrees of the work stay."
                ),
                GREY,
            )]);
        }
        blocks
    }

    pub fn frame(&self, width: usize, height: usize) -> Frame {
        let mut body = heading(&[format!("CLOSE WORKTREE  {}", self.data.service)], width);
        let blocks = match (&self.result, self.running) {
            (Some((code, lines)), _) => {
                // The last line of the command is its result; the notes come before it.
                let color = if *code == 0 { GREEN } else { RED };
                let (last, notes) = lines
                    .split_last()
                    .map_or(("", &[][..]), |(last, notes)| (last.as_str(), notes));
                let mut blocks = vec![vec![(last.to_string(), color)]];
                if !notes.is_empty() {
                    blocks.push(notes.iter().map(|note| (note.clone(), GREY)).collect());
                }
                blocks
            }
            (None, true) => vec![vec![("The worktree closes …".to_string(), dialog::TEXT)]],
            (None, false) => self.blocks(),
        };
        for (index, block) in blocks.iter().enumerate() {
            if index > 0 {
                body.push(row(&[]));
            }
            for (text, color) in block {
                for piece in wrap(text, width.saturating_sub(4).max(10)) {
                    body.push(centered(&piece, width, color));
                }
            }
        }
        body.push(row(&[]));
        let (positive, negative) = self.buttons();
        fit(body, Vec::new(), &positive, &negative, width, height)
    }

    /// The positive and the negative buttons. After the close, OK. While it runs, none. For a
    /// close that is not possible, OK. In other cases, Close and Cancel.
    fn buttons(&self) -> (Buttons<'static>, Buttons<'static>) {
        match (&self.result, self.running) {
            (Some(_), _) => (vec![(OK_AREA, "OK")], Vec::new()),
            (None, true) => (Vec::new(), Vec::new()),
            (None, false) if self.data.blocked() => (Vec::new(), vec![(OK_AREA, "OK")]),
            (None, false) => (
                vec![(CLOSE_AREA, "Close")],
                vec![(dialog::CANCEL, "Cancel")],
            ),
        }
    }

    /// The answer of the input. Before the close: Close or `y` starts it, Cancel or `n` ends the
    /// popup; with a close that is not possible, OK or Enter ends it. After the close: OK or Enter.
    pub fn answer(&self, input: &[u8], areas: &[(i32, Area)]) -> (Option<CloseAnswer>, Vec<u8>) {
        let (events, rest) = dialog::events(input);
        for event in events {
            let (area, key) = dialog::area_and_key(event, areas);
            if let Some(answer) = self.answer_of(area, key) {
                return (Some(answer), Vec::new());
            }
        }
        (None, rest)
    }

    /// The answer of 1 event. `area` is the code of the area that it presses, and `key` is its key.
    /// The result is None when the event gives no answer.
    fn answer_of(&self, area: Option<i32>, key: Option<u8>) -> Option<CloseAnswer> {
        let enter = matches!(key, Some(b'\r' | b'\n'));
        match (&self.result, self.running) {
            (Some((code, _)), _) if area == Some(OK_AREA) || enter => {
                let answer = if *code == 0 { REMOVED } else { FAILED };
                Some(CloseAnswer::End(answer))
            }
            (None, false) if self.data.blocked() => {
                if area == Some(OK_AREA) || enter || matches!(key, Some(b'n' | b'N')) {
                    return Some(CloseAnswer::End(dialog::CANCEL));
                }
                None
            }
            (None, false) => start_or_cancel(area, key),
            _ => None,
        }
    }
}
