//! The review box (`docs/scenarios/reviewers.md`): a small pane in the place of a reviewer in the
//! grid, directly below the pane of its service. The lead and the parts of the review run in
//! hidden windows. The box has 1 row for each session of the review, from the top:
//!
//! ```text
//!   lead         working, waits, waits for the parts, or REVIEW COMPLETE sent
//!   gate         running, green, red, incomplete or error       (parts mode)
//!   correctness  scenarios  tests  security                      (parts mode)
//! ```
//!
//! In solo mode, the box has the lead and 1 note. A row that runs has the loader. A complete row
//! keeps its place and gets its color: green with no findings, yellow with findings, red for an
//! error or a timeout. A part whose pane works again after its result runs a re-check of the lead.
//! A click on the row of the lead or of a part shows its hidden window, and a click on the gate
//! shows its report in a popup. The box fits the height of its pane to its rows.
//!
//! The functions of the rows take values, so their tests need no tmux.

use crate::agentcli::{STATE, WAITING};
use crate::mux::{Mux, PaneId, PaneInfo, Tmux};
use crate::review::parts::{self, PARTS, State, Step};
use crate::session::reviewer::{CAUSE, COMPLETE, FOLDER, LEAD, MODE, PART};
use crate::session::{self, BOX, layout, named_panes};
use crate::ui::dialog::{Event, events};
use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// The loader of a row that runs: it fills up from the bottom and empties again, 1 frame each
/// `FRAME`. The same loader as the box of the private tool that loopness comes from.
pub const LOADER: [char; 10] = ['▂', '▃', '▄', '▅', '▆', '▇', '▆', '▅', '▄', '▃'];
pub const FRAME: Duration = Duration::from_millis(150);
/// The time between 2 reads of tmux and of `state.json`.
const REFRESH: Duration = Duration::from_secs(1);
/// The reads with no lead pane before the box ends.
const STOP_AFTER: usize = 5;
/// The mark of a row that does not run: a full cell, so 2 rows have a thin line between them.
const CELL: char = '▇';
const LABEL_WIDTH: usize = 12;
/// The text of a row whose CLI waits for a person, in its hidden window.
const WAITS: &str = "waits for a person: click this row";
/// The pane option of the height of a minimized pane (`src/session/panes.rs`): a minimized box
/// keeps its size.
const MINIMIZED: &str = "@loopness-height";

/// The color of a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    Gray,
    Green,
    Yellow,
    Red,
    Running,
}

impl Color {
    /// The SGR code of the mark of the row.
    fn code(self) -> &'static str {
        match self {
            Color::Gray => "38;5;244",
            Color::Green => "38;5;46",
            Color::Yellow => "38;5;226",
            Color::Red => "38;5;196",
            Color::Running => "38;5;214",
        }
    }
}

/// 1 row of the box. A click shows `target` (the pane of the lead or of a part) in its window, or
/// the report `report` of the gate in a popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub key: String,
    pub label: String,
    pub text: String,
    pub color: Color,
    pub moving: bool,
    pub target: Option<PaneId>,
    /// The report of the gate, and its service.
    pub report: Option<(PathBuf, String)>,
}

impl Row {
    fn new(key: &str, text: impl Into<String>, color: Color) -> Row {
        Row {
            key: key.to_string(),
            label: key.to_string(),
            text: text.into(),
            color,
            moving: false,
            target: None,
            report: None,
        }
    }

    fn moving(mut self) -> Row {
        self.moving = true;
        self
    }

    fn target(mut self, pane: Option<&PaneId>) -> Row {
        self.target = pane.cloned();
        self
    }
}

/// The lead of a review, as tmux gives it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lead {
    /// The pane of the AI agent CLI of the lead. None: the pane is closed.
    pub pane: Option<PaneId>,
    /// `busy`, `idle`, or empty before the first hook of the CLI.
    pub state: String,
    /// True after its REVIEW COMPLETE report.
    pub complete: bool,
    /// True while its CLI waits for a person: a question or a permission dialog.
    pub waiting: bool,
    /// `solo`, `parts`, or empty before `loopness review start`.
    pub mode: String,
    pub cause: String,
}

/// The time of a step as m:ss: from its start to its end, or to `now` while it runs.
fn elapsed(step: &Step, now: u64) -> String {
    if step.started == 0 {
        return String::new();
    }
    let end = if step.ended > 0 { step.ended } else { now };
    let seconds = end.saturating_sub(step.started);
    format!(" · {}:{:02}", seconds / 60, seconds % 60)
}

/// The result of a complete part, with no time: "2 findings", "no findings", or the error.
fn result(step: &Step) -> String {
    if step.status != "done" {
        return if step.detail.is_empty() {
            step.status.clone()
        } else {
            format!("{}: {}", step.status, step.detail)
        };
    }
    match step.findings.unwrap_or(0) {
        0 => "no findings".to_string(),
        1 => "1 finding".to_string(),
        count => format!("{count} findings"),
    }
}

/// The rows of the box. `state` is `state.json` of the review folder (None before parts mode, and
/// in solo mode). `parts`: the pane and the state of each part pane that is open.
pub fn rows(
    lead: &Lead,
    state: Option<&State>,
    parts: &BTreeMap<String, (PaneId, String)>,
    now: u64,
) -> Vec<Row> {
    let waits_for_parts = state.is_some_and(|state| parts_open(state, parts));
    let mut out = vec![lead_row(lead, waits_for_parts).target(lead.pane.as_ref())];
    if lead.mode == "solo" {
        out.push(solo_note(&lead.cause));
        return out;
    }
    let Some(state) = state else {
        return out;
    };
    let mut gate = gate_row(&step_of(state, "gate"), now);
    gate.report = state.review.services.first().map(|service| {
        (
            PathBuf::from(&state.review.folder).join(format!("gate-{}/gate.md", service.name)),
            service.name.clone(),
        )
    });
    out.push(gate);
    for part in PARTS {
        let (pane, pane_state) = parts
            .get(part)
            .map_or((None, ""), |(pane, state)| (Some(pane), state.as_str()));
        out.push(part_row(part, &step_of(state, part), pane_state, now).target(pane));
    }
    out
}

/// The step `name` of `state`, or an empty step.
fn step_of(state: &State, name: &str) -> Step {
    state.steps.get(name).cloned().unwrap_or_default()
}

/// True while the gate runs, a part waits or runs, or a part pane is busy.
fn parts_open(state: &State, parts: &BTreeMap<String, (PaneId, String)>) -> bool {
    PARTS
        .iter()
        .any(|part| matches!(step_of(state, part).status.as_str(), "waiting" | "running"))
        || parts.values().any(|(_, state)| state == "busy")
        || step_of(state, "gate").status == "running"
}

/// The row of the lead. `waits_for_parts`: parts mode, and the gate or a part works.
fn lead_row(lead: &Lead, waits_for_parts: bool) -> Row {
    match &lead.pane {
        None => Row::new("lead", "the lead pane is closed", Color::Red),
        Some(_) if lead.complete => Row::new("lead", "REVIEW COMPLETE sent", Color::Green),
        // The hidden window shows a question or a permission dialog: only a person can answer.
        Some(_) if lead.waiting => Row::new("lead", WAITS, Color::Yellow),
        Some(_) if lead.state == "ended" => Row::new("lead", "the CLI ended", Color::Red),
        Some(_) if lead.state == "busy" => Row::new("lead", "working", Color::Running).moving(),
        Some(_) if lead.state.is_empty() => Row::new("lead", "starting", Color::Gray),
        Some(_) if waits_for_parts => Row::new("lead", "waits for the parts", Color::Gray),
        Some(_) => Row::new("lead", "waits", Color::Gray),
    }
}

/// The note of solo mode, with its cause.
fn solo_note(cause: &str) -> Row {
    let cause = if cause.is_empty() {
        String::new()
    } else {
        format!(" ({cause})")
    };
    let mut note = Row::new(
        "note",
        format!("the lead does the gate and the 4 parts{cause}"),
        Color::Gray,
    );
    note.label = "solo".to_string();
    note
}

/// The row of the gate.
fn gate_row(gate: &Step, now: u64) -> Row {
    match gate.status.as_str() {
        "" => Row::new("gate", "waiting", Color::Gray),
        "running" => Row::new(
            "gate",
            format!("running{}", elapsed(gate, now)),
            Color::Running,
        )
        .moving(),
        "green" => Row::new("gate", "green", Color::Green),
        "red" => Row::new(
            "gate",
            "red: the review goes back to the service",
            Color::Red,
        ),
        "incomplete" => Row::new("gate", "incomplete: a check stopped", Color::Yellow),
        "error" => Row::new("gate", "error: the gate cannot run", Color::Red),
        other => Row::new("gate", other, Color::Red),
    }
}

/// The row of the part `part`. `pane_state`: the state of its pane, empty with no pane.
fn part_row(part: &str, step: &Step, pane_state: &str, now: u64) -> Row {
    let complete = matches!(step.status.as_str(), "done" | "error" | "timeout");
    match step.status.as_str() {
        "running" | "done" if pane_state == "waiting" => Row::new(part, WAITS, Color::Yellow),
        "running" => Row::new(
            part,
            format!("running{}", elapsed(step, now)),
            Color::Running,
        )
        .moving(),
        // A re-check of the lead in a fix round: state.json still has the first result.
        _ if complete && pane_state == "busy" => {
            Row::new(part, format!("re-check ({})", result(step)), Color::Running).moving()
        }
        "done" if step.findings.unwrap_or(0) > 0 => Row::new(
            part,
            format!("{}{}", result(step), elapsed(step, now)),
            Color::Yellow,
        ),
        "done" => Row::new(
            part,
            format!("{}{}", result(step), elapsed(step, now)),
            Color::Green,
        ),
        "error" | "timeout" => Row::new(part, result(step), Color::Red),
        "skipped" => {
            let detail = if step.detail.is_empty() {
                "does not apply"
            } else {
                step.detail.as_str()
            };
            Row::new(part, format!("skipped: {detail}"), Color::Gray)
        }
        _ => Row::new(part, "waiting", Color::Gray),
    }
}

/// The lines of the box, `width` cells wide. A row that runs shows the loader frame `frame`. With
/// `color`, the mark has the color of its state and the text is bright white.
pub fn render(rows: &[Row], width: usize, frame: usize, color: bool) -> Vec<String> {
    rows.iter()
        .map(|row| {
            let mark = if row.moving {
                LOADER[frame % LOADER.len()]
            } else if row.key == "note" {
                ' '
            } else {
                CELL
            };
            let text: String = format!("{:<LABEL_WIDTH$}{}", row.label, row.text)
                .chars()
                .take(width.saturating_sub(3))
                .collect();
            if !color {
                return format!(" {mark} {text}");
            }
            let mark_color = if row.moving {
                Color::Running.code()
            } else {
                row.color.code()
            };
            let bold = if matches!(row.color, Color::Red | Color::Yellow) {
                "1;"
            } else {
                ""
            };
            format!("\x1b[1;{mark_color}m {mark} \x1b[0;{bold}97m{text}\x1b[0m")
        })
        .collect()
}

/// The lead, the state of the review and the part panes of the lead `name`, from tmux and the
/// files.
fn read(
    tmux: &Tmux,
    session: &str,
    name: &str,
) -> (Lead, Option<State>, BTreeMap<String, (PaneId, String)>) {
    let mut lead = Lead::default();
    let mut folder = String::new();
    if let Some(pane) = named_panes(tmux, session)
        .ok()
        .and_then(|panes| panes.into_iter().find(|pane| pane.options[0] == name))
    {
        let option = |option: &str| {
            tmux.pane_option(&pane.id, option)
                .ok()
                .flatten()
                .unwrap_or_default()
        };
        lead.state = if pane.dead {
            "ended".to_string()
        } else {
            pane.options[1].clone()
        };
        lead.waiting = !pane.dead && pane.options[2] == "1";
        lead.complete = option(COMPLETE) == "1";
        lead.mode = option(MODE);
        lead.cause = option(CAUSE);
        folder = option(FOLDER);
        lead.pane = Some(pane.id);
    }
    let state = (!folder.is_empty())
        .then(|| parts::load_state(Path::new(&folder)))
        .flatten();
    let parts = tmux
        .panes(session, &[PART, LEAD, STATE, WAITING])
        .map(|panes| {
            panes
                .into_iter()
                .filter(|pane| !pane.options[0].is_empty() && pane.options[1] == name)
                .map(|pane| {
                    let state = if !pane.dead && pane.options[3] == "1" {
                        "waiting".to_string()
                    } else {
                        pane.options[2].clone()
                    };
                    (pane.options[0].clone(), (pane.id, state))
                })
                .collect()
        })
        .unwrap_or_default();
    (lead, state, parts)
}

/// Give the box pane `pane` the height `rows`. A minimized box and a box in a zoomed window keep their
/// size. The other boxes of the window keep their height: 2 boxes in a low column would take the rows
/// from each other at each read. A minimized pane keeps its 1 row too.
fn fit(tmux: &Tmux, pane: &PaneId, rows: usize) -> Result<()> {
    // 1 read of all facts: with 2 reads, a zoom between them gives a mix of 2 states.
    let format =
        format!("#{{window_id}}\t#{{window_zoomed_flag}}\t#{{{MINIMIZED}}}\t#{{pane_height}}");
    let facts = tmux.display(&pane.0, &format)?;
    // The format has 4 values, and no value has a tab.
    let values: Vec<&str> = facts.split('\t').collect();
    let (window, zoomed, minimized, height) = (values[0], values[1], values[2], values[3]);
    if zoomed == "1" || !minimized.is_empty() || height.parse() == Ok(rows) {
        return Ok(());
    }
    let (text, width, window_height) = tmux.layout(window)?;
    let mut tree = layout::parse(&text)?;
    let own = session::panes::number(pane);
    if layout::column_cell(&tree, own).is_none() {
        return Ok(());
    }
    // The mark of a minimized pane stays when a different command gives the pane more rows.
    let keeps = |other: &PaneInfo| {
        other.options[0] == "1" || (!other.options[1].is_empty() && other.height == 1)
    };
    let panes = tmux.panes(window, &[BOX, MINIMIZED])?;
    let kept: Vec<u32> = panes
        .iter()
        .filter(|other| other.id != *pane && keeps(other))
        .map(|other| session::panes::number(&other.id))
        .collect();
    if !layout::fit_cell(&mut tree, own, rows, &kept)? {
        return Ok(());
    }
    layout::place(&mut tree, 0, 0, width, window_height)?;
    // An other command can move a pane after the read of the layout, for example `reviewer open`. Then
    // the old layout would move the pane back: the box writes nothing, and its next read tries again.
    let order = panes.iter().map(|pane| session::panes::number(&pane.id));
    let swaps = layout::swaps(order.collect(), &layout::panes(&tree))?;
    tmux.change_layout(window, &text, &swaps, &layout::text(&tree))
}

/// Try to give the box the height of its `rows` when the terminal has a different `size`. The next read
/// tries again after an error. A box with the correct height asks tmux for nothing.
fn keep_height(tmux: &Tmux, own: &PaneId, size: Option<(usize, usize)>, rows: usize) {
    if size.map(|(_, height)| height) != Some(rows) {
        let _ = fit(tmux, own, rows);
    }
}

/// Wait up to 1 frame for input, and run the action of each row that a person presses. The result:
/// true after a press on a row, and None when the input ends.
fn take_input(
    input: &Receiver<Option<Vec<u8>>>,
    pending: &mut Vec<u8>,
    tmux: &Tmux,
    session: &str,
    shown: &[Row],
) -> Option<bool> {
    let bytes = match input.recv_timeout(FRAME) {
        Ok(Some(bytes)) => bytes,
        Ok(None) | Err(RecvTimeoutError::Disconnected) => return None,
        Err(RecvTimeoutError::Timeout) => return Some(false),
    };
    pending.extend(bytes);
    let (found, rest) = events(pending);
    *pending = rest;
    let mut clicked = false;
    for event in found {
        if let Event::Press(_, y) = event
            && let Some(row) = shown.get(y.saturating_sub(1))
        {
            click(tmux, session, row);
            clicked = true;
        }
    }
    Some(clicked)
}

/// The hidden command `review box LEAD`: the program of the box pane.
pub fn run(cwd: &Path, name: &str) -> Result<()> {
    let project = session::project(cwd, None)?;
    let tmux = Tmux::loopness();
    let session = project.session().to_string();
    // `reviewer open` starts the box in a pane, so tmux gives it `TMUX_PANE` (tmux 3.7c). Outside
    // a pane, `fit` would change the size of the current pane of tmux.
    let own = PaneId(std::env::var("TMUX_PANE").context("the review box runs in its pane")?);
    let saved = crate::ui::stty(&["-g"])?;
    crate::ui::stty(&[
        "-icanon", "-echo", "-isig", "-ixon", "min", "1", "time", "0",
    ])?;
    let mut out = crate::output::Stdout;
    // Hide the cursor, write no text past the right edge, and ask for the presses of the mouse in
    // the SGR form.
    let _ = write!(out, "\x1b[?25l\x1b[?7l\x1b[?1000h\x1b[?1006h\x1b[2J");
    let input = crate::board::pane::read_input();
    let mut pending: Vec<u8> = Vec::new();
    let (mut lead, mut state, mut part_panes) = read(&tmux, &session, name);
    let mut read_at = Instant::now();
    let mut size = crate::ui::terminal_size();
    let mut drawn = String::new();
    let mut missing = 0;
    let mut frame = 0;
    // The box compares its height with its rows after each read: 1 try can be lost.
    let mut fresh = true;
    let result = loop {
        if read_at.elapsed() >= REFRESH {
            (lead, state, part_panes) = read(&tmux, &session, name);
            // The size needs a `stty` process: read it with the rest, not in each frame.
            size = crate::ui::terminal_size();
            read_at = Instant::now();
            fresh = true;
            missing = if lead.pane.is_some() { 0 } else { missing + 1 };
            if missing >= STOP_AFTER {
                break Ok(());
            }
        }
        let shown = rows(&lead, state.as_ref(), &part_panes, parts::now());
        if std::mem::take(&mut fresh) {
            keep_height(&tmux, &own, size, shown.len());
        }
        let (width, height) = size.unwrap_or((60, shown.len()));
        let lines = render(&shown, width, frame, true);
        let text: Vec<String> = lines
            .iter()
            .take(height)
            .map(|line| format!("{line}\x1b[K"))
            .collect();
        let text = text.join("\r\n");
        // A box with no loader draws only a change.
        if text != drawn {
            let _ = write!(out, "\x1b[H{text}\x1b[J");
            let _ = out.flush();
            drawn = text;
        }
        frame += 1;
        let Some(clicked) = take_input(&input, &mut pending, &tmux, &session, &shown) else {
            break Ok(());
        };
        if clicked {
            read_at = Instant::now() - REFRESH;
        }
    };
    let _ = write!(out, "\x1b[?1000l\x1b[?1006l\x1b[?7h\x1b[?25h");
    let _ = out.flush();
    let _ = crate::ui::stty(&[saved.trim()]);
    result
}

/// A click on a row: show the window of its pane, or the report of the gate.
fn click(tmux: &Tmux, session: &str, row: &Row) {
    if let Some(pane) = &row.target {
        let _ = tmux.focus(pane);
        return;
    }
    let Some((report, service)) = row.report.as_ref().filter(|(report, _)| report.is_file()) else {
        return;
    };
    if let Some(client) = tmux
        .clients(session)
        .ok()
        .and_then(|clients| clients.into_iter().next())
    {
        let title = format!("GATE REPORT · {service}");
        let _ = crate::ui::show_text(tmux, &client, report, &title);
    }
}
