//! The reviewers popup of the blue cell of `codereview` in the board (`docs/scenarios/board.md`):
//! the AI agent CLI, the model and the effort of the lead reviewer and of each part of parts mode.
//!
//! The selector row at the top selects a reviewer. Below it are the rows of the CLIs, the models and
//! the efforts of the CLI popup (`src/ui/model.rs`) for that reviewer. Each reviewer keeps its own
//! selection. Save writes the selection of each reviewer into the result file of the data.

use crate::catalog::Clis;
use crate::config::{Config, PART_KEY, REVIEW_PARTS};
use crate::ui::dialog::{
    Area, BASE, CANCEL, Event, Frame, OK, TEXT, WIDTH, area_at, centered, events, fit, heading,
    row, wrap,
};
use crate::ui::model::{
    self, LABEL, MODEL_WIDTH, ModelChoice, ModelView, Selection, buttons, row_width,
};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The answers of the selector row: the base, plus the index of the reviewer. They do not end the
/// popup, and they are not answers of the rows of the CLI popup.
const SELECTOR_AREA: i32 = 4000;
const NOTE: &str = "A part that runs keeps its model. Each reviewer and each part that starts after Save gets the new values.";

/// 1 reviewer of the popup: its key (`codereview` or `codereview.<part>`), its title and the data
/// of its rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewerChoice {
    pub key: String,
    pub title: String,
    pub model: ModelChoice,
}

/// The data of the popup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewersChoice {
    pub reviewers: Vec<ReviewerChoice>,
    /// The file that Save writes.
    pub result: PathBuf,
}

/// The data of the popup, from the config and the catalog: the lead, then each part.
pub fn choice(config: &Config, clis: &Clis, result: PathBuf) -> Result<ReviewersChoice> {
    let mut keys = vec![("codereview".to_string(), "Lead".to_string())];
    for part in REVIEW_PARTS {
        let mut title = part.to_string();
        title[..1].make_ascii_uppercase();
        keys.push((format!("{PART_KEY}{part}"), title));
    }
    let reviewers = keys
        .into_iter()
        .map(|(key, title)| {
            Ok(ReviewerChoice {
                model: model::choice(config, clis, &key, false, result.clone())?,
                key,
                title,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(ReviewersChoice { reviewers, result })
}

/// The popup and its selections: 1 view of the CLI popup for each reviewer.
pub struct ReviewersView {
    reviewers: Vec<(String, String, ModelView)>,
    selected: usize,
    result: PathBuf,
}

impl ReviewersView {
    /// The popup with the runtime of each reviewer as its selection, and the lead selected.
    pub fn new(data: ReviewersChoice) -> ReviewersView {
        ReviewersView {
            reviewers: data
                .reviewers
                .into_iter()
                .map(|reviewer| (reviewer.key, reviewer.title, ModelView::new(reviewer.model)))
                .collect(),
            selected: 0,
            result: data.result,
        }
    }

    /// The selection of each reviewer, by its key.
    pub fn selections(&self) -> BTreeMap<String, Selection> {
        self.reviewers
            .iter()
            .map(|(key, _, view)| (key.clone(), view.selection()))
            .collect()
    }

    /// A click on a CLI, a model or an effort of the selected reviewer. A part with the values of
    /// the lead follows a change of the lead: in the config, a part with no values of its own
    /// takes the values of the lead.
    fn press(&mut self, area: i32) {
        // `selected` is a reviewer: the selector row has 1 area for each reviewer.
        let (_, _, view) = &mut self.reviewers[self.selected];
        let before = view.selection();
        view.press(area);
        let after = view.selection();
        if self.selected != 0 || before == after {
            return;
        }
        for (_, _, part) in self.reviewers.iter_mut().skip(1) {
            if part.selection() == before {
                part.set_selection(&after);
            }
        }
    }

    /// The file that Save writes.
    pub fn result(&self) -> &PathBuf {
        &self.result
    }

    /// The width of the widest row of buttons, in a popup of `width`.
    fn widest(&self, width: usize) -> usize {
        self.reviewers
            .iter()
            .map(|(_, _, view)| view.widest(width))
            .chain([row_width(self.reviewers.len(), MODEL_WIDTH, width)])
            .max()
            .unwrap_or(0)
    }

    /// The width and the height that the popup needs, in the border of tmux. The popup can have
    /// `room` cells in a row. The height has space for the rows of each CLI, model and reviewer.
    pub fn size(&self, room: usize) -> (usize, usize) {
        let width = WIDTH.max(self.widest(room) + 4).min(room);
        let (rows, _) = self.body(width);
        let views = self.reviewers.iter().map(|(_, _, view)| view);
        let most = views.map(|view| view.choice_rows(width).1).max();
        let (now, _) = self.reviewers[self.selected].2.choice_rows(width);
        (
            width,
            rows.len() + most.unwrap_or(now) - now + crate::ui::dialog::FOOTER_ROWS,
        )
    }

    /// The rows above the footer, and the area of each button.
    fn body(&self, width: usize) -> (Vec<String>, Vec<(i32, Area)>) {
        let mut rows = heading(
            &["AI agent CLI, model and effort of each reviewer".to_string()],
            width,
        );
        for line in wrap(NOTE, width.saturating_sub(4).max(10))
            .into_iter()
            .take(2)
        {
            rows.push(centered(&line, width, TEXT));
        }
        rows.push(row(&[]));
        rows.push(row(&[]));
        let left = width.saturating_sub(self.widest(width)) / 2;
        rows.push(row(&[
            (" ".repeat(left), BASE),
            ("Reviewer".to_string(), LABEL),
        ]));
        let titles: Vec<&str> = self
            .reviewers
            .iter()
            .map(|(_, title, _)| title.as_str())
            .collect();
        let top = rows.len() + 1;
        let (line, mut areas) = buttons(
            &titles,
            self.selected,
            MODEL_WIDTH,
            width,
            top,
            SELECTOR_AREA,
            left,
            &[],
        );
        rows.push(line);
        rows.push(row(&[]));
        let (_, _, view) = &self.reviewers[self.selected];
        areas.extend(view.button_rows(width, left, &mut rows));
        rows.push(row(&[]));
        (rows, areas)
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

    /// A click on the selector row selects a reviewer. A click on a CLI, a model or an effort
    /// changes the selection of that reviewer. Save (a click, or the key `s`) gives OK, and Cancel
    /// (a click, or the key `c`) gives Cancel. Each other input does nothing.
    pub fn answer(&mut self, input: &[u8], areas: &[(i32, Area)]) -> (Option<i32>, Vec<u8>) {
        let (events, rest) = events(input);
        for event in events {
            match event {
                Event::Press(x, y) => match area_at(areas, x, y) {
                    Some(answer @ (OK | CANCEL)) => return (Some(answer), Vec::new()),
                    // The selector row has 1 area for each reviewer.
                    Some(area) if area >= SELECTOR_AREA => {
                        self.selected = (area - SELECTOR_AREA) as usize;
                    }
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
