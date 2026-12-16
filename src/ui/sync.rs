//! The live view of `loopness work sync` and the sync popup of the magenta cell of the board
//! (`docs/scenarios/works.md`, `docs/scenarios/board.md`). The devkit design (2026-11-27): a bar for
//! each worktree, in the board popup and in the terminal at the start of a work.

use crate::ui::dialog::{self, Area, BASE, Frame, TEXT, centered, fit, heading, row, wrap};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Instant;

/// An event of a sync: 1 JSON line of `loopness work sync --events`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "lowercase")]
pub enum SyncEvent {
    /// The sync starts: the work and the label of each worktree.
    Start {
        work: String,
        worktrees: Vec<String>,
    },
    /// A step of 1 worktree: the part of its sync that is done, from 0 to 1.
    Progress {
        worktree: String,
        part: f64,
        step: String,
    },
    /// The end of the sync of 1 worktree: the text of its result, and the new commits.
    Done {
        worktree: String,
        ok: bool,
        text: String,
        moved: usize,
    },
    /// The end of the sync.
    End { ok: bool },
    /// The sync did not start.
    Error { text: String },
}

/// The phases of `git fetch --progress` that show a percent, and the part of the fetch that each
/// one starts and ends at. git 2.54.0 shows a local phase (`Receiving objects`, `Resolving
/// deltas`) only after a delay, so a small fetch shows only the phases of the remote.
const FETCH_PHASES: [(&str, f64, f64); 5] = [
    ("Enumerating objects", 0.0, 0.1),
    ("Counting objects", 0.1, 0.2),
    ("Compressing objects", 0.2, 0.3),
    ("Receiving objects", 0.3, 0.85),
    ("Resolving deltas", 0.85, 1.0),
];

/// The phase and the percent of 1 progress line of git: `remote: Counting objects:  50% (5/10)`.
/// None for a line with no percent.
pub fn fetch_phase(line: &str) -> Option<(String, u32)> {
    let line = line.trim();
    let line = line.strip_prefix("remote: ").unwrap_or(line);
    let (phase, rest) = line.split_once(':')?;
    let percent: u32 = rest.trim_start().split('%').next()?.trim().parse().ok()?;
    rest.contains('%').then(|| (phase.to_string(), percent))
}

/// The part of the fetch (0 to 1) of a phase and its percent.
pub fn fetch_part(phase: &str, percent: u32) -> Option<f64> {
    let (_, start, end) = FETCH_PHASES.iter().find(|(name, _, _)| *name == phase)?;
    Some(start + (end - start) * f64::from(percent.min(100)) / 100.0)
}

const SPINNER: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
/// The time of 1 frame of the spinner, in milliseconds.
pub const SPIN_MILLIS: u64 = 80;
/// A done cell of a bar, and a cell of the rest of a bar in the text form. In color, the rest is a
/// done cell in the color of the track.
const FULL: char = '▇';
const EMPTY: char = '░';
const MAX_BAR: usize = 32;
const GREEN: &str = "38;2;0;200;83";
const TRACK: &str = "38;5;238";
const AMBER: &str = "38;2;255;175;0";
const RED: &str = "38;2;255;95;87";
const CYAN: &str = "38;2;0;215;255";
const WHITE: &str = "38;5;231;1";
const GREY: &str = "38;5;245";
const DIM: &str = "38;5;238";
/// The texts of a failure that changed nothing or lost nothing: a warning sign, not a cross.
const SAFE: [&str; 2] = ["Nothing changed", "--ff-only"];

/// The state of 1 worktree in the view.
#[derive(Debug, Clone, Default)]
struct Row {
    part: f64,
    step: String,
    started: bool,
    done: bool,
    ok: bool,
    text: String,
    moved: usize,
}

/// The mark of `row` and its color. A row that runs shows the spinner at the time `millis`, and a
/// row before its start shows a dot. At the end, the mark is a check, or a cross for a failure. A
/// failure that lost nothing gets a warning sign.
fn mark_of(row: &Row, millis: u64) -> (char, &'static str) {
    if !row.done {
        if row.started {
            (
                SPINNER[(millis / SPIN_MILLIS) as usize % SPINNER.len()],
                CYAN,
            )
        } else {
            ('·', DIM)
        }
    } else if row.ok {
        ('✔', GREEN)
    } else if SAFE.iter().any(|safe| row.text.contains(safe)) {
        ('⚠', AMBER)
    } else {
        ('✖', RED)
    }
}

/// The live view of a sync: it reads the events, and it draws the rows.
#[derive(Debug, Clone)]
pub struct SyncView {
    base: String,
    rows: Vec<(String, Row)>,
    started: Instant,
    ended: Option<Instant>,
    ok: Option<bool>,
    error: String,
}

impl SyncView {
    /// A view of a sync to `origin/<base>`.
    pub fn new(base: &str) -> SyncView {
        SyncView {
            base: base.to_string(),
            rows: Vec::new(),
            started: Instant::now(),
            ended: None,
            ok: None,
            error: String::new(),
        }
    }

    fn row(&mut self, label: &str) -> &mut Row {
        if !self.rows.iter().any(|(name, _)| name == label) {
            self.rows.push((label.to_string(), Row::default()));
        }
        &mut self
            .rows
            .iter_mut()
            .find(|(name, _)| name == label)
            .expect("the row is in the list")
            .1
    }

    pub fn apply(&mut self, event: &SyncEvent) {
        match event {
            SyncEvent::Start { worktrees, .. } => {
                for label in worktrees {
                    self.row(label);
                }
            }
            SyncEvent::Progress {
                worktree,
                part,
                step,
            } => {
                let row = self.row(worktree);
                row.part = row.part.max(part.clamp(0.0, 1.0));
                row.step.clone_from(step);
                row.started = true;
            }
            SyncEvent::Done {
                worktree,
                ok,
                text,
                moved,
            } => {
                let row = self.row(worktree);
                (row.done, row.ok, row.part, row.started) = (true, *ok, 1.0, true);
                row.text.clone_from(text);
                row.moved = *moved;
            }
            SyncEvent::End { ok } => {
                self.ended = Some(Instant::now());
                self.ok = Some(*ok);
            }
            SyncEvent::Error { text } => {
                self.ended = Some(Instant::now());
                self.ok = Some(false);
                self.error.clone_from(text);
            }
        }
    }

    pub fn finished(&self) -> bool {
        self.ended.is_some()
    }

    /// True when the sync ended and each worktree has the base.
    pub fn good(&self) -> bool {
        self.ok == Some(true)
    }

    /// The part of the sync that is done, from 0 to 1: the mean of the rows. With no row, 1 at the
    /// end and 0 before it.
    fn part(&self) -> f64 {
        let total = self.rows.len();
        if total == 0 {
            if self.finished() { 1.0 } else { 0.0 }
        } else {
            self.rows.iter().map(|(_, row)| row.part).sum::<f64>() / total as f64
        }
    }

    /// The rows of the view for `width` cells. `background`: the background code of each cell (the
    /// popup), or "" (the terminal). With no color: the text only.
    pub fn lines(&self, width: usize, color: bool, background: &str) -> Vec<String> {
        let paint = |parts: &[(String, &str)]| -> String {
            if !color {
                return parts.iter().map(|(text, _)| text.as_str()).collect();
            }
            let mut out = String::new();
            for (text, code) in parts {
                let codes: Vec<&str> = [*code, background]
                    .into_iter()
                    .filter(|code| !code.is_empty())
                    .collect();
                out.push_str(&format!("\x1b[0;{}m{text}", codes.join(";")));
            }
            let end = if background.is_empty() {
                "\x1b[0m\x1b[K".to_string()
            } else {
                format!("\x1b[0;{background}m\x1b[K\x1b[0m")
            };
            out + &end
        };
        let bar = |part: f64, size: usize| -> Vec<(String, &'static str)> {
            let full = ((part.clamp(0.0, 1.0) * size as f64).round() as usize).min(size);
            let rest = if color { FULL } else { EMPTY };
            vec![
                (FULL.to_string().repeat(full), GREEN),
                (rest.to_string().repeat(size - full), TRACK),
            ]
        };
        let millis = self.started.elapsed().as_millis() as u64;
        let names = self
            .rows
            .iter()
            .map(|(name, _)| name.chars().count())
            .max()
            .unwrap_or(4);
        let bar_size = (width.saturating_sub(names + 14) / 3).clamp(8, MAX_BAR);
        let mut lines = Vec::new();
        for (name, row) in &self.rows {
            let (mark, mark_color) = mark_of(row, millis);
            let (text, text_color) = if row.done {
                (row.text.clone(), if row.ok { GREEN } else { mark_color })
            } else {
                (row.step.clone(), GREY)
            };
            let mut parts: Vec<(String, &str)> = vec![
                (" ".to_string(), ""),
                (mark.to_string(), mark_color),
                (" ".to_string(), ""),
                (format!("{name:<names$}"), WHITE),
                ("  ".to_string(), ""),
            ];
            parts.extend(bar(row.part, bar_size));
            parts.push((format!(" {:>3}%", (row.part * 100.0).round() as u32), WHITE));
            parts.push(("  ".to_string(), ""));
            let used = names + bar_size + 12;
            let room = width.saturating_sub(used).max(10);
            let mut pieces = wrap(&text, room).into_iter();
            parts.push((pieces.next().unwrap_or_default(), text_color));
            lines.push(paint(&parts));
            // A failure keeps its full text: the rest below its row.
            let indent = " ".repeat(names + 5);
            for piece in pieces {
                lines.push(paint(&[(indent.clone(), ""), (piece, text_color)]));
            }
        }
        lines.push(paint(&[]));
        let total = self.rows.len();
        let done = self.rows.iter().filter(|(_, row)| row.done).count();
        let part = self.part();
        let seconds = self
            .ended
            .unwrap_or_else(Instant::now)
            .duration_since(self.started)
            .as_secs_f64();
        let mut summary: Vec<(String, &str)> = vec![(" ".to_string(), "")];
        summary.extend(bar(
            part,
            (names + 7 + bar_size).min(width.saturating_sub(30).max(8)),
        ));
        summary.push((format!("  {done}/{total} worktrees"), WHITE));
        summary.push((format!(" · {seconds:.1} s"), GREY));
        lines.push(paint(&summary));
        if !self.error.is_empty() {
            lines.push(paint(&[]));
            for piece in wrap(&self.error, width.saturating_sub(4).max(10)) {
                lines.push(paint(&[(" ✖ ".to_string(), RED), (piece, RED)]));
            }
        } else if self.finished() {
            lines.push(paint(&[]));
            let good = self
                .rows
                .iter()
                .filter(|(_, row)| row.done && row.ok)
                .count();
            let moved: usize = self.rows.iter().map(|(_, row)| row.moved).sum();
            let base = format!("origin/{}", self.base);
            lines.push(if self.good() {
                paint(&[
                    (" ✔ ".to_string(), GREEN),
                    (format!("{good} of {total} worktrees are at {base}"), GREEN),
                    (format!(" · {} in all", count(moved, "new commit")), GREY),
                ])
            } else {
                paint(&[
                    (" ⚠ ".to_string(), AMBER),
                    (format!("{good} of {total} worktrees are at {base}."), AMBER),
                    (
                        " The lines above give the cause for the others.".to_string(),
                        GREY,
                    ),
                ])
            });
        }
        lines
    }
}

/// "1 commit", "3 commits".
pub fn count(number: usize, word: &str) -> String {
    if number == 1 {
        format!("1 {word}")
    } else {
        format!("{number} {word}s")
    }
}

/// The data of the sync popup: the worktree of a service, and its state at the last fetch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncChoice {
    pub work: String,
    pub service: String,
    /// The branch on origin that the work follows.
    pub base: String,
    /// The folder of the worktree from the project root.
    pub folder: String,
    pub branch: String,
    /// The commits that only origin has, the commits that only the worktree has, and the
    /// uncommitted files. None: not known.
    pub behind: Option<usize>,
    pub ahead: Option<usize>,
    pub files: Option<usize>,
    /// The agent of the service is busy, or a review of the service runs.
    pub warnings: Vec<String>,
    /// The project root: the folder of the sync command.
    pub root: PathBuf,
    /// The variables of the session for the command: the tmux server and the work.
    pub env: Vec<(String, String)>,
}

/// The answers of the sync popup: 100 when the sync is good, 102 when it is not, 2 for Cancel.
pub const SYNCED: i32 = 100;
pub const FAILED: i32 = 102;
/// The answer areas of the buttons.
const SYNC_AREA: i32 = 1;
const CLOSE_AREA: i32 = 3;
/// The width and the height of the popup: the screen gives less.
pub const SIZE: (usize, usize) = (100, 24);
const RUN_HINT: &str = "The sync runs. Close ends the popup after it.";

/// What a press or a key of the sync popup does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncAnswer {
    /// Sync: the sync starts.
    Start,
    /// The popup ends with this code.
    End(i32),
}

/// The sync popup: the question, then the live view of the sync.
#[derive(Debug, Clone)]
pub struct SyncPopup {
    pub data: SyncChoice,
    pub view: Option<SyncView>,
}

impl SyncPopup {
    pub fn new(data: SyncChoice) -> SyncPopup {
        SyncPopup { data, view: None }
    }

    /// The live view starts: the sync of the worktree runs. The `start` event of the sync gives
    /// its rows: the label of a worktree names each service of its repository.
    pub fn start(&mut self) {
        self.view = Some(SyncView::new(&self.data.base));
    }

    pub fn frame(&self, width: usize, height: usize) -> Frame {
        let title = format!("WORK SYNC  {}", self.data.service);
        let mut body = heading(&[title], width);
        let Some(view) = &self.view else {
            let data = &self.data;
            let base = format!("origin/{}", data.base);
            let known = |value: Option<usize>, word: &str| {
                value.map_or(format!("? {word}s"), |value| count(value, word))
            };
            let mut lines: Vec<(String, &str)> = vec![
                (
                    format!("Bring the worktree of {} forward to {base}?", data.service),
                    dialog::TITLE,
                ),
                (
                    format!("{} · branch {}", data.folder, data.branch),
                    GREY_TEXT,
                ),
                (
                    format!(
                        "↓ {} on {base} (at the last fetch) · ↑ {} · {} not committed",
                        known(data.behind, "new commit"),
                        known(data.ahead, "own commit"),
                        known(data.files, "file")
                    ),
                    TEXT,
                ),
                (
                    "Fast-forward only: a branch with commits of its own stays as it is."
                        .to_string(),
                    GREY_TEXT,
                ),
            ];
            for warning in &data.warnings {
                lines.push((format!("⚠ {warning}"), AMBER_TEXT));
            }
            for (index, (text, color)) in lines.iter().enumerate() {
                if index > 0 {
                    body.push(row(&[]));
                }
                for piece in wrap(text, width.saturating_sub(4).max(10)) {
                    body.push(centered(&piece, width, color));
                }
            }
            body.push(row(&[]));
            return fit(
                body,
                Vec::new(),
                &[(SYNC_AREA, "Sync")],
                &[(dialog::CANCEL, "Cancel")],
                width,
                height,
            );
        };
        for line in view.lines(width.saturating_sub(2), true, dialog::BLACK) {
            body.push(format!("\x1b[{BASE}m {line}"));
        }
        if view.finished() {
            return fit(
                body,
                Vec::new(),
                &[(CLOSE_AREA, "Close")],
                &[],
                width,
                height,
            );
        }
        body.push(row(&[]));
        body.push(centered(RUN_HINT, width, GREY_TEXT));
        fit(body, Vec::new(), &[], &[], width, height)
    }

    /// The answer of the input: Sync or `y` starts the sync, Cancel or `n` ends the popup, and at the
    /// end Close or Enter ends it. While the sync runs, the popup does not end: a stop in the middle
    /// of a merge can leave the worktree half done.
    pub fn answer(&self, input: &[u8], areas: &[(i32, Area)]) -> (Option<SyncAnswer>, Vec<u8>) {
        let (events, rest) = dialog::events(input);
        for event in events {
            let (area, key) = dialog::area_and_key(event, areas);
            match &self.view {
                None if area == Some(SYNC_AREA) || matches!(key, Some(b'y' | b'Y')) => {
                    return (Some(SyncAnswer::Start), Vec::new());
                }
                None if area == Some(dialog::CANCEL) || matches!(key, Some(b'n' | b'N')) => {
                    return (Some(SyncAnswer::End(dialog::CANCEL)), Vec::new());
                }
                Some(view)
                    if view.finished()
                        && (area == Some(CLOSE_AREA) || matches!(key, Some(b'\r' | b'\n'))) =>
                {
                    let code = if view.good() { SYNCED } else { FAILED };
                    return (Some(SyncAnswer::End(code)), Vec::new());
                }
                _ => {}
            }
        }
        (None, rest)
    }
}

const GREY_TEXT: &str = "38;5;245;48;2;0;0;0";
const AMBER_TEXT: &str = "38;2;255;175;0;48;2;0;0;0;1";
