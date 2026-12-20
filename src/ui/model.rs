//! The popup of the blue cell of the board: the AI agent CLI, the model and the effort of an agent
//! (`docs/scenarios/board.md`). This module draws the rows of the popup and reads its input. It
//! runs no tmux and no terminal.
//!
//! The exit code of a popup cannot hold a CLI, a model and an effort. Save ends the popup with OK,
//! and the program in the popup writes the selection into the result file of the data.

use crate::agentcli::label::{model_label, pane_label};
use crate::catalog::Clis;
use crate::config::Config;
use crate::detect::program;
use crate::ui::dialog::{
    Area, BASE, CANCEL, Event, Frame, OK, TEXT, TITLE, WIDTH, area_at, center, centered, events,
    fit, heading, row, wrap,
};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The data of the popup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelChoice {
    pub agent: String,
    /// The CLI, the model and the effort now: `Claude Code · Opus 5.5 / high`.
    pub now: String,
    /// The agent has a live pane.
    pub running: bool,
    pub clis: Vec<CliChoice>,
    /// The runtime of the agent now.
    pub cli: String,
    pub model: String,
    pub effort: String,
    /// The file that Save writes.
    pub result: PathBuf,
}

/// A CLI of the popup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliChoice {
    pub key: String,
    pub label: String,
    /// The program of the CLI is on the `PATH`. A CLI that is not installed is grey.
    pub installed: bool,
    pub models: Vec<ModelEntry>,
    pub default_model: String,
    pub default_effort: String,
}

/// A model of a CLI, with its efforts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelEntry {
    pub id: String,
    pub label: String,
    pub efforts: Vec<String>,
}

/// The selection that Save writes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selection {
    pub cli: String,
    pub model: String,
    pub effort: String,
}

/// The data of the popup of `agent`, from the config and the catalog. `running`: the agent has a
/// live pane.
pub fn choice(
    config: &Config,
    clis: &Clis,
    agent: &str,
    running: bool,
    result: PathBuf,
) -> Result<ModelChoice> {
    let runtime = config.runtime(agent, clis)?;
    let label = clis
        .get(&runtime.cli)
        .map_or(runtime.cli.clone(), |cli| cli.label.clone());
    let choices = clis
        .clis
        .iter()
        .map(|cli| CliChoice {
            key: cli.key.clone(),
            label: cli.label.clone(),
            installed: program::find(&cli.program).is_some(),
            // The model of the agent now stays in the row, also when the CLI hides it. It is then
            // the last button: a hidden model comes after the listed models. A model with no effort
            // level cannot be in a valid config: no popup offers it.
            models: cli
                .models
                .iter()
                .filter(|model| {
                    !model.hidden || (cli.key == runtime.cli && model.id == runtime.model)
                })
                .filter(|model| !cli.efforts_of(&model.id).is_empty())
                .map(|model| ModelEntry {
                    id: model.id.clone(),
                    label: model_label(&model.id),
                    efforts: cli.efforts_of(&model.id).to_vec(),
                })
                .collect(),
            default_model: cli.default_model.clone(),
            default_effort: cli.default_effort.clone(),
        })
        .collect();
    Ok(ModelChoice {
        agent: agent.to_string(),
        now: format!("{label} · {}", pane_label(&runtime.model, &runtime.effort)),
        running,
        clis: choices,
        cli: runtime.cli,
        model: runtime.model,
        effort: runtime.effort,
        result,
    })
}

// The colors of the buttons: the selection is white on orange (the color of the heading), a CLI
// that is not installed is grey, and each other button is light grey on dark grey.
const SELECTED: &str = "38;5;231;48;2;255;136;0;1";
const CHOICE: &str = "38;5;252;48;5;237";
const GREY: &str = "38;5;242;48;5;235";
pub(crate) const LABEL: &str = "38;5;252;48;2;0;0;0;1";
/// The widths of the buttons, and the space between 2 buttons.
const CLI_WIDTH: usize = 17;
pub(crate) const MODEL_WIDTH: usize = 14;
const EFFORT_WIDTH: usize = 10;
const GAP: usize = 2;
/// The answers of the buttons of the rows: the base of each row, plus the index of the button.
/// They do not end the popup.
const CLI_AREA: i32 = 1000;
const MODEL_AREA: i32 = 2000;
const EFFORT_AREA: i32 = 3000;

/// The popup and its selection: the index of the CLI, of the model and of the effort.
pub struct ModelView {
    data: ModelChoice,
    cli: usize,
    model: usize,
    effort: usize,
}

impl ModelView {
    /// The popup with the runtime of the agent as its selection.
    pub fn new(data: ModelChoice) -> ModelView {
        let mut view = ModelView {
            cli: 0,
            model: 0,
            effort: 0,
            data,
        };
        let now = view
            .data
            .clis
            .iter()
            .position(|cli| cli.key == view.data.cli)
            .unwrap_or(0);
        view.select_cli(now);
        view
    }

    fn models(&self) -> &[ModelEntry] {
        self.data
            .clis
            .get(self.cli)
            .map_or(&[], |cli| cli.models.as_slice())
    }

    fn efforts(&self) -> &[String] {
        self.models()
            .get(self.model)
            .map_or(&[], |model| model.efforts.as_slice())
    }

    /// Select a CLI: its model and its effort now, or the defaults of the CLI.
    fn select_cli(&mut self, index: usize) {
        self.cli = index;
        // `new` gives the index of a CLI of the catalog, and `press` checks its index.
        let cli = &self.data.clis[index];
        let now = cli.key == self.data.cli;
        let (model, effort) = if now {
            (self.data.model.clone(), self.data.effort.clone())
        } else {
            (cli.default_model.clone(), cli.default_effort.clone())
        };
        self.model = cli
            .models
            .iter()
            .position(|entry| entry.id == model)
            .unwrap_or(0);
        self.select_effort(&effort);
    }

    /// Select a model. The effort stays when the new model has it.
    fn select_model(&mut self, index: usize) {
        let before = self.efforts().get(self.effort).cloned().unwrap_or_default();
        self.model = index;
        self.select_effort(&before);
    }

    /// Select the effort `prefer`, else the default effort of the CLI, else the first effort.
    fn select_effort(&mut self, prefer: &str) {
        let default = self
            .data
            .clis
            .get(self.cli)
            .map(|cli| cli.default_effort.clone())
            .unwrap_or_default();
        let efforts = self.efforts();
        self.effort = efforts
            .iter()
            .position(|effort| effort == prefer)
            .or_else(|| efforts.iter().position(|effort| *effort == default))
            .unwrap_or(0);
    }

    /// The selection now.
    pub fn selection(&self) -> Selection {
        let cli = self.data.clis.get(self.cli);
        Selection {
            cli: cli.map(|cli| cli.key.clone()).unwrap_or_default(),
            model: self
                .models()
                .get(self.model)
                .map(|model| model.id.clone())
                .unwrap_or_default(),
            effort: self.efforts().get(self.effort).cloned().unwrap_or_default(),
        }
    }

    /// Select the CLI, the model and the effort of `selection`. A model that the row does not have
    /// changes nothing: only the popup of the agent that uses a hidden model has that model.
    pub(crate) fn set_selection(&mut self, selection: &Selection) {
        // Each reviewer has the CLIs of the same catalog (`reviewers::choice`).
        let cli = self
            .data
            .clis
            .iter()
            .position(|cli| cli.key == selection.cli)
            .expect("each reviewer has the CLIs of the same catalog");
        let mut models = self.data.clis[cli].models.iter();
        if let Some(model) = models.position(|model| model.id == selection.model) {
            self.cli = cli;
            self.model = model;
            self.select_effort(&selection.effort);
        }
    }

    /// The file that Save writes.
    pub fn result(&self) -> &PathBuf {
        &self.data.result
    }

    fn note(&self) -> &'static str {
        if self.data.running {
            "The pane runs now. It starts with the new values the next time that its CLI starts."
        } else {
            "The pane starts its CLI with these values when it opens."
        }
    }

    /// The width of the widest row of buttons of each CLI, model and effort, in a popup of `width`.
    pub(crate) fn widest(&self, width: usize) -> usize {
        let mut widest = row_width(self.data.clis.len(), CLI_WIDTH, width);
        for cli in &self.data.clis {
            let size = model_width(&cli.models);
            let count = cli.models.len().min(fit_in_row(size, width));
            widest = widest.max(row_width(count, size, width));
            for model in &cli.models {
                let size = effort_width(&model.efforts);
                let count = model.efforts.len().min(fit_in_row(size, width));
                widest = widest.max(row_width(count, size, width));
            }
        }
        widest
    }

    /// The number of the model rows and the effort rows in a popup of `width`: of the selection,
    /// and the most of a model.
    pub(crate) fn choice_rows(&self, width: usize) -> (usize, usize) {
        let rows = |models: &[ModelEntry], efforts: &[String]| {
            row_count(models.len(), model_width(models), width)
                + row_count(efforts.len(), effort_width(efforts), width)
        };
        let now = rows(self.models(), self.efforts());
        let clis = self.data.clis.iter().map(|cli| &cli.models);
        let all = clis.flat_map(|models| models.iter().map(|model| rows(models, &model.efforts)));
        (now, all.max().unwrap_or(now))
    }

    /// The width and the height that the popup needs, in the border of tmux. The popup can have
    /// `room` cells in a row. The height has space for the rows of each CLI and model.
    pub fn size(&self, room: usize) -> (usize, usize) {
        let width = WIDTH.max(self.widest(room) + 4).min(room);
        let (rows, _) = self.body(width);
        let (now, most) = self.choice_rows(width);
        (
            width,
            rows.len() + most - now + crate::ui::dialog::FOOTER_ROWS,
        )
    }

    /// The rows above the footer, and the area of each button.
    fn body(&self, width: usize) -> (Vec<String>, Vec<(i32, Area)>) {
        let mut rows = heading(
            &[format!(
                "AI agent CLI, model and effort of {}",
                self.data.agent
            )],
            width,
        );
        rows.push(centered(&format!("Now: {}", self.data.now), width, TITLE));
        for line in wrap(self.note(), width.saturating_sub(4).max(10))
            .into_iter()
            .take(2)
        {
            rows.push(centered(&line, width, TEXT));
        }
        rows.push(row(&[]));
        rows.push(row(&[]));
        // Each row starts at the left edge of the widest row of each CLI, so a row of a different
        // CLI does not move the rows, and no row goes past the right edge.
        let left = width.saturating_sub(self.widest(width)) / 2;
        let areas = self.button_rows(width, left, &mut rows);
        rows.push(row(&[]));
        (rows, areas)
    }

    /// The rows of the CLIs, the models and the efforts, each with its title, from the column
    /// `left`, at the end of `rows`. The models and the efforts that do not fit in 1 row continue
    /// on the next row. The result is the area of each button.
    pub(crate) fn button_rows(
        &self,
        width: usize,
        left: usize,
        rows: &mut Vec<String>,
    ) -> Vec<(i32, Area)> {
        let mut areas = Vec::new();
        let clis: Vec<&str> = self.data.clis.iter().map(|c| c.label.as_str()).collect();
        let grey: Vec<bool> = self.data.clis.iter().map(|c| !c.installed).collect();
        let models: Vec<&str> = self.models().iter().map(|m| m.label.as_str()).collect();
        let efforts: Vec<&str> = self.efforts().iter().map(String::as_str).collect();
        let model_size = model_width(self.models());
        let effort_size = effort_width(self.efforts());
        for (title, labels, selected, size, in_row, base, off) in [
            (
                "AI agent CLI",
                &clis,
                self.cli,
                CLI_WIDTH,
                usize::MAX,
                CLI_AREA,
                &grey[..],
            ),
            (
                "Model",
                &models,
                self.model,
                model_size,
                fit_in_row(model_size, width),
                MODEL_AREA,
                &[][..],
            ),
            (
                "Effort",
                &efforts,
                self.effort,
                effort_size,
                fit_in_row(effort_size, width),
                EFFORT_AREA,
                &[][..],
            ),
        ] {
            rows.push(row(&[(" ".repeat(left), BASE), (title.to_string(), LABEL)]));
            // A row with no button is an empty row.
            for first in (0..labels.len().max(1)).step_by(in_row) {
                let end = labels.len().min(first.saturating_add(in_row));
                let top = rows.len() + 1;
                // In a row after the row of the selection, the index wraps to a very large number.
                let selected = selected.wrapping_sub(first);
                let base = base + first as i32;
                let labels = &labels[first..end];
                let (line, found) = buttons(labels, selected, size, width, top, base, left, off);
                rows.push(line);
                areas.extend(found);
            }
            rows.push(row(&[]));
        }
        areas
    }

    /// A click on the button `area` of a CLI, a model or an effort. A CLI that is not installed
    /// does nothing. Each other area does nothing.
    pub(crate) fn press(&mut self, area: i32) {
        // The efforts have the last areas. The reviewers popup reads its selector areas before this.
        if area >= EFFORT_AREA {
            self.effort = (area - EFFORT_AREA) as usize;
        } else if (MODEL_AREA..EFFORT_AREA).contains(&area) {
            self.select_model((area - MODEL_AREA) as usize);
        } else {
            // The other areas of the buttons are the CLIs: `CLI_AREA..MODEL_AREA`.
            let index = (area - CLI_AREA) as usize;
            let installed = self.data.clis.get(index).is_some_and(|cli| cli.installed);
            if installed && index != self.cli {
                self.select_cli(index);
            }
        }
    }

    /// The rows of the popup for `width` x `height` cells, and the area of each answer.
    pub fn frame(&self, width: usize, height: usize) -> Frame {
        let (body, areas) = self.body(width);
        fit(
            body,
            areas,
            &[(OK, "Save")],
            &[(CANCEL, "Cancel")],
            width,
            height,
        )
    }

    /// A click on a CLI, a model or an effort changes the selection and gives no answer. A CLI that
    /// is not installed does nothing. Save (a click, or the key `s`) gives OK, and Cancel (a click,
    /// or the key `c`) gives Cancel. Each other input does nothing.
    pub fn answer(&mut self, input: &[u8], areas: &[(i32, Area)]) -> (Option<i32>, Vec<u8>) {
        let (events, rest) = events(input);
        for event in events {
            match event {
                Event::Press(x, y) => match area_at(areas, x, y) {
                    Some(answer @ (OK | CANCEL)) => return (Some(answer), Vec::new()),
                    Some(area) => self.press(area),
                    None => {}
                },
                Event::Key(b's' | b'S') => return (Some(OK), Vec::new()),
                Event::Key(b'c' | b'C') => return (Some(CANCEL), Vec::new()),
                _ => {}
            }
        }
        (None, rest)
    }
}

/// The width of the model buttons of a CLI: the longest label and 3 cells, or more.
fn model_width(models: &[ModelEntry]) -> usize {
    let labels = models.iter().map(|model| model.label.chars().count());
    (labels.max().unwrap_or(0) + 3).max(MODEL_WIDTH)
}

/// The width of the effort buttons of a model: the longest label and 2 cells, or more.
fn effort_width(efforts: &[String]) -> usize {
    let labels = efforts.iter().map(|effort| effort.chars().count());
    (labels.max().unwrap_or(0) + 2).max(EFFORT_WIDTH)
}

/// The number of rows of `count` buttons of `size` cells in a popup of `width`. A row with no
/// button is 1 row.
fn row_count(count: usize, size: usize, width: usize) -> usize {
    count.max(1).div_ceil(fit_in_row(size, width))
}

/// The number of buttons of `size` cells that fit in 1 row of a popup of `width`: 1 or more.
fn fit_in_row(size: usize, width: usize) -> usize {
    ((width.saturating_sub(4) + GAP) / (size + GAP)).max(1)
}

/// The size of the buttons of a row of `count` buttons of `size` cells in a popup of `width`: a
/// narrow popup gives each button fewer cells.
fn button_size(count: usize, size: usize, width: usize) -> usize {
    let count = count.max(1);
    size.min(width.saturating_sub(4 + GAP * (count - 1)) / count)
        .max(4)
}

/// The width of a row of `count` buttons of `size` cells in a popup of `width`.
pub(crate) fn row_width(count: usize, size: usize, width: usize) -> usize {
    let size = button_size(count, size, width);
    count * size + count.saturating_sub(1) * GAP
}

/// 1 row of buttons from the column `start`: the row, and the area of each button. A button of
/// `grey` is grey.
#[allow(clippy::too_many_arguments)]
pub(crate) fn buttons(
    labels: &[&str],
    selected: usize,
    size: usize,
    width: usize,
    top: usize,
    base: i32,
    start: usize,
    grey: &[bool],
) -> (String, Vec<(i32, Area)>) {
    let size = button_size(labels.len(), size, width);
    let mut parts = vec![(" ".repeat(start), BASE)];
    let mut areas = Vec::new();
    for (index, label) in labels.iter().enumerate() {
        if index > 0 {
            parts.push((" ".repeat(GAP), BASE));
        }
        let style = if index == selected {
            SELECTED
        } else if grey.get(index).copied().unwrap_or(false) {
            GREY
        } else {
            CHOICE
        };
        let label: String = label.chars().take(size.saturating_sub(2)).collect();
        parts.push((center(&label, size), style));
        let left = start + index * (size + GAP) + 1;
        areas.push((base + index as i32, (left, left + size - 1, top, top)));
    }
    (row(&parts), areas)
}
