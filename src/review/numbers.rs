//! The events of the reviews and `loopness review numbers` (`docs/scenarios/reviewers.md`).
//!
//! loopness adds 1 JSON line to `.loopness/state/reviews.jsonl` for each event of a review: the
//! open, the mode, the dispatch, each FIXED, the REVIEW COMPLETE report and the close. The loop log
//! cuts each message line, so it cannot give the findings and the verdict of a long report. The
//! numbers come only from these events: no cost and no tokens (the answer of the maintainer, S8).

use crate::messaging::log;
use crate::output;
use crate::session::{self, Project};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The event file, under the project root.
const EVENTS: &str = ".loopness/state/reviews.jsonl";

/// 1 event of a review.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    /// The time: `2026-12-12T10:00:00Z`.
    pub time: String,
    /// `opened`, `mode`, `dispatch`, `fixed`, `report` or `closed`.
    pub event: String,
    pub reviewer: String,
    /// The work of the session of the reviewer: empty in the main session.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub work: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub services: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mode: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cause: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub folder: String,
    /// The findings raised, fixed and accepted as-is of a report.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub findings: Option<[usize; 3]>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub verdict: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub forced: bool,
}

impl Event {
    /// An event of `reviewer` now.
    pub fn new(event: &str, reviewer: &str) -> Event {
        Event {
            time: log::utc_stamp(crate::review::parts::now()),
            event: event.to_string(),
            reviewer: reviewer.to_string(),
            ..Event::default()
        }
    }
}

fn events_file(root: &Path) -> PathBuf {
    root.join(EVENTS)
}

/// Add `event` of the session of `project` to the event file of the project: the main state folder,
/// also for a work, so the numbers keep the reviews of a closed work. A failure stops no command:
/// the event is then not in the numbers.
pub fn record(project: &Project, event: &Event) {
    let path = events_file(&project.root);
    let event = Event {
        work: project.work.clone().unwrap_or_default(),
        ..event.clone()
    };
    // An event has only text, numbers, lists and a flag: it always gives JSON.
    let line = serde_json::to_string(&event).expect("an event gives JSON");
    let _ = std::fs::create_dir_all(path.parent().expect("the event file is in a folder"));
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        // 1 write for each line: 2 writers in append mode do not mix their lines.
        let _ = file.write_all(format!("{line}\n").as_bytes());
    }
}

/// The findings and the verdict of the text of a REVIEW COMPLETE report: `Findings: <n> raised,
/// <n> fixed, <n> accepted as-is` and `Verdict: SHIP` or `Verdict: DO NOT SHIP`.
pub fn report_values(text: &str) -> (Option<[usize; 3]>, String) {
    let findings = text.split("Findings:").nth(1).and_then(|rest| {
        let mut numbers = [0usize; 3];
        let words: Vec<&str> = rest.split_whitespace().collect();
        for (index, label) in ["raised", "fixed", "accepted"].iter().enumerate() {
            let at = words
                .iter()
                .position(|word| word.trim_end_matches([',', '.']) == *label)?;
            numbers[index] = words.get(at.checked_sub(1)?)?.parse().ok()?;
        }
        Some(numbers)
    });
    let verdict =
        text.split("Verdict:")
            .nth(1)
            .map(str::trim_start)
            .map_or(String::new(), |rest| {
                if rest.starts_with("DO NOT SHIP") {
                    "DO NOT SHIP".to_string()
                } else if rest.starts_with("SHIP") {
                    "SHIP".to_string()
                } else {
                    String::new()
                }
            });
    (findings, verdict)
}

/// The numbers of 1 review: its events from its `opened` to its `closed`.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Review {
    pub reviewer: String,
    /// The work of the reviewer: empty in the main session. A work and the main session can have a
    /// reviewer with the same name.
    pub work: String,
    pub opened: String,
    pub services: Vec<String>,
    pub mode: String,
    pub complete: bool,
    /// The minutes from the dispatch (else the open) to the report.
    pub minutes: Option<u64>,
    pub fix_rounds: usize,
    pub findings: Option<[usize; 3]>,
    pub verdict: String,
    pub closed: bool,
}

/// True when `event` is of the reviewer of `review`: the same name in the same session.
fn same(review: &Review, event: &Event) -> bool {
    review.reviewer == event.reviewer && review.work == event.work
}

/// The reviews of the events, the oldest first.
pub fn reviews(events: &[Event]) -> Vec<Review> {
    let mut done: Vec<Review> = Vec::new();
    let mut open: Vec<(Review, Option<i64>)> = Vec::new();
    for event in events {
        let time = log::parse_stamp(&event.time);
        if event.event == "opened" {
            // A session stop closes no reviewer: the next open of the same name ends its review.
            if let Some(at) = open.iter().position(|(review, _)| same(review, event)) {
                let (mut review, _) = open.remove(at);
                review.closed = true;
                done.push(review);
            }
            let review = Review {
                reviewer: event.reviewer.clone(),
                work: event.work.clone(),
                opened: event.time.clone(),
                services: event.services.clone(),
                ..Review::default()
            };
            open.push((review, time));
            continue;
        }
        let Some(at) = open.iter().rposition(|(review, _)| same(review, event)) else {
            continue;
        };
        let (review, start) = &mut open[at];
        match event.event.as_str() {
            "dispatch" => *start = time,
            "mode" => review.mode.clone_from(&event.mode),
            "fixed" => review.fix_rounds += 1,
            "report" => {
                review.complete = true;
                review.findings = event.findings;
                review.verdict.clone_from(&event.verdict);
                review.minutes = start
                    .or_else(|| log::parse_stamp(&review.opened))
                    .zip(time)
                    .map(|(from, to)| (to - from).max(0) as u64 / 60);
            }
            "closed" => {
                let (mut review, _) = open.remove(at);
                review.closed = true;
                done.push(review);
            }
            _ => {}
        }
    }
    done.extend(open.into_iter().map(|(review, _)| review));
    done.sort_by(|a, b| a.opened.cmp(&b.opened));
    done
}

fn median(mut values: Vec<u64>) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    let middle = values.len() / 2;
    Some(if values.len().is_multiple_of(2) {
        (values[middle - 1] + values[middle]) as f64 / 2.0
    } else {
        values[middle] as f64
    })
}

/// `loopness review numbers [--since YYYY-MM-DD] [--json]`.
pub fn run(cwd: &Path, since: Option<&str>, json: bool) -> Result<()> {
    let project = session::project(cwd, None)?;
    let path = events_file(&project.root);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => {
            return Err(error).with_context(|| format!("cannot read {}", path.display()));
        }
    };
    let events: Vec<Event> = text
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    let mut all = reviews(&events);
    if let Some(since) = since {
        let Some(from) = log::parse_stamp(&format!("{since}T00:00:00Z")) else {
            bail!("`{since}` is not a valid date in the form YYYY-MM-DD");
        };
        all.retain(|review| log::parse_stamp(&review.opened).is_some_and(|time| time >= from));
    }
    if json {
        println!("{}", serde_json::to_string_pretty(&all)?);
        return Ok(());
    }
    output::text(&table(&all));
    Ok(())
}

/// The table of the reviews and the summary, for a person.
pub fn table(reviews: &[Review]) -> String {
    let columns = [
        "DATE", "REVIEWER", "SERVICES", "MODE", "MIN", "FIX", "FINDINGS", "VERDICT",
    ];
    let rows: Vec<[String; 8]> = reviews
        .iter()
        .map(|review| {
            [
                review.opened.get(..10).unwrap_or("-").to_string(),
                if review.work.is_empty() {
                    review.reviewer.clone()
                } else {
                    format!("{}/{}", review.work, review.reviewer)
                },
                review.services.join(" "),
                if review.mode.is_empty() {
                    "-".to_string()
                } else {
                    review.mode.clone()
                },
                match review.minutes {
                    Some(minutes) => minutes.to_string(),
                    None if review.closed => "ended".to_string(),
                    None => "open".to_string(),
                },
                review.fix_rounds.to_string(),
                review
                    .findings
                    .map_or("-".to_string(), |[raised, fixed, accepted]| {
                        format!("{raised}/{fixed}/{accepted}")
                    }),
                if review.verdict.is_empty() {
                    "-".to_string()
                } else {
                    review.verdict.clone()
                },
            ]
        })
        .collect();
    let widths: Vec<usize> = (0..columns.len())
        .map(|index| {
            rows.iter()
                .map(|row| row[index].chars().count())
                .chain([columns[index].len()])
                .max()
                .unwrap_or(0)
        })
        .collect();
    let line = |cells: Vec<&str>| -> String {
        cells
            .iter()
            .enumerate()
            .map(|(index, cell)| format!("{cell:<width$}", width = widths[index]))
            .collect::<Vec<_>>()
            .join("  ")
            .trim_end()
            .to_string()
    };
    let mut out = vec![line(columns.to_vec())];
    out.extend(
        rows.iter()
            .map(|row| line(row.iter().map(String::as_str).collect())),
    );
    let complete: Vec<&Review> = reviews.iter().filter(|review| review.complete).collect();
    let findings: Vec<[usize; 3]> = complete
        .iter()
        .filter_map(|review| review.findings)
        .collect();
    let [raised, fixed, accepted] = findings.iter().fold([0; 3], |sum, found| {
        [sum[0] + found[0], sum[1] + found[1], sum[2] + found[2]]
    });
    let value = |number: Option<f64>| number.map_or("-".to_string(), |number| format!("{number}"));
    let ship = complete
        .iter()
        .filter(|review| review.verdict == "SHIP")
        .count();
    let stop = complete
        .iter()
        .filter(|review| review.verdict == "DO NOT SHIP")
        .count();
    out.push(String::new());
    out.push(format!(
        "Reviews: {} ({} complete, {} ended with no report, {} open). In parts mode: {}.",
        reviews.len(),
        complete.len(),
        reviews
            .iter()
            .filter(|review| !review.complete && review.closed)
            .count(),
        reviews
            .iter()
            .filter(|review| !review.complete && !review.closed)
            .count(),
        reviews
            .iter()
            .filter(|review| review.mode == "parts")
            .count()
    ));
    out.push(format!(
        "Time: median {} minutes from the dispatch to REVIEW COMPLETE.",
        value(median(
            complete
                .iter()
                .filter_map(|review| review.minutes)
                .collect()
        ))
    ));
    out.push(format!(
        "Fix rounds: median {}.",
        value(median(
            complete
                .iter()
                .map(|review| review.fix_rounds as u64)
                .collect()
        ))
    ));
    out.push(format!(
        "Findings: {raised} raised, {fixed} fixed, {accepted} accepted as-is ({accepted} of {raised})."
    ));
    out.push(format!("Verdicts: {ship} SHIP, {stop} DO NOT SHIP."));
    out.join("\n") + "\n"
}
