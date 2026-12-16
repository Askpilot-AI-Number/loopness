//! The CRAP check of the gate (S10a, `docs/scenarios/gate.md`): CRAP = CC² × (1 − cov)³ + CC for
//! each changed function, from the CC of `complexity.rs` and the coverage report of the tests check
//! (`coverage.rs`). The check never makes the gate red: the no-growth rule is a judgment of the
//! reviewer (the maintainer, 2026-12-13).

use super::complexity::{self, Function};
use super::coverage::{self, Unit};
use crate::catalog::{Complexity, Languages};
use anyhow::{Result, bail};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::{Command, Stdio};

/// The note of a row with no coverage: the report does not list its file.
pub const NOT_IN_REPORT: &str = "not in the coverage report";
/// The note of a row with no coverage: the report has no unit in its lines.
pub const NO_UNITS: &str = "no coverage lines";
/// The most rows of the table: the rows with the highest CRAP. The summary counts each row.
pub const MAX_ROWS: usize = 50;

/// A row of the table: a changed function.
#[derive(Debug, Clone, Serialize)]
pub struct Row {
    pub file: String,
    pub line: usize,
    pub name: String,
    pub cc: i64,
    /// The CC at the merge base. None: a new function.
    pub cc_base: Option<i64>,
    /// The coverage in percent. None: no coverage data.
    pub cov: Option<f64>,
    pub crap: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<&'static str>,
}

/// The data of the change that the check reads.
pub struct Change<'a> {
    /// The service folder.
    pub folder: &'a Path,
    /// The changed files and their changed lines. None: a new file, so each line.
    pub changed: &'a BTreeMap<String, Option<BTreeSet<usize>>>,
    /// The files of the service, from the service folder.
    pub files: &'a BTreeSet<String>,
    /// The commit of the merge base, and the path of the service folder in its repository.
    pub start: &'a str,
    pub prefix: &'a str,
}

/// The changed files that have complexity rules and are not test files, with their rules.
pub fn files<'a>(
    languages: &'a Languages,
    change: &Change,
) -> Vec<(String, &'a Complexity, &'a str)> {
    change
        .changed
        .keys()
        .filter_map(|path| {
            let (rules, grammar) = complexity::rules_of(languages, path)?;
            (!complexity::is_skipped(rules, path)).then(|| (path.clone(), rules, grammar))
        })
        .collect()
}

/// The rows of the changed functions, from the text of the coverage report.
pub fn rows(languages: &Languages, change: &Change, report: &str) -> Result<Vec<Row>> {
    let report = coverage::read(report)?;
    let Some(first) = report.keys().next() else {
        bail!("the coverage report lists no file");
    };
    let names = coverage::files_of(change.folder, change.prefix, report.keys(), change.files);
    if names.is_empty() {
        bail!("the coverage report names no file of the service. Its first path: {first}");
    }
    let mut units: BTreeMap<String, Vec<Unit>> = BTreeMap::new();
    for (path, list) in &report {
        if let Some(file) = names.get(path) {
            units.entry(file.clone()).or_default().extend(list);
        }
    }
    // The folders below the service folder with a file of the report.
    let measured: BTreeSet<String> = units.keys().flat_map(|file| folders(file)).collect();
    let mut rows = Vec::new();
    for (file, rules, grammar) in files(languages, change) {
        let found = units.get(&file);
        if found.is_none()
            && !folders(&file)
                .iter()
                .any(|folder| measured.contains(folder))
        {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(change.folder.join(&file)) else {
            continue;
        };
        let functions = complexity::functions(&text, rules, grammar)?;
        let base = base_cc(change, &file, rules, grammar);
        let covered = found.map(|list| own_units(&functions, list));
        let lines = change.changed.get(&file).cloned().flatten();
        let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
        for (index, function) in functions.iter().enumerate() {
            let occurrence = seen.entry(&function.name).or_default();
            let key = (function.name.clone(), *occurrence);
            *occurrence += 1;
            let touched = lines.as_ref().is_none_or(|lines| {
                lines
                    .iter()
                    .any(|line| (function.line..=function.end).contains(line))
            });
            if !touched {
                continue;
            }
            let (cov, note) = coverage_of(covered.as_deref(), index);
            rows.push(Row {
                file: file.clone(),
                line: function.line,
                name: function.name.clone(),
                cc: function.cc,
                cc_base: base.as_ref().and_then(|base| base.get(&key).copied()),
                cov,
                crap: cov.map(|cov| score(function.cc, cov)),
                note,
            });
        }
    }
    // The highest score first. The rows with no coverage come last, by their CC.
    rows.sort_by(|a, b| {
        let key = |row: &Row| (row.crap.is_some(), row.crap.unwrap_or(0.0), row.cc);
        key(b)
            .partial_cmp(&key(a))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(rows)
}

/// CRAP = CC² × (1 − cov)³ + CC, with 1 decimal. `cov` is in percent.
pub fn score(cc: i64, cov: f64) -> f64 {
    let cc = cc as f64;
    let uncovered = 1.0 - cov / 100.0;
    ((cc * cc * uncovered.powi(3) + cc) * 10.0).round() / 10.0
}

/// The folders of a path from the service folder, below the service folder: `a/b/c.py` gives `a`
/// and `a/b`.
fn folders(file: &str) -> Vec<String> {
    let parts: Vec<&str> = file.split('/').collect();
    (1..parts.len()).map(|end| parts[..end].join("/")).collect()
}

/// The coverage of the function `index` in percent, from the units of the functions of its file.
/// With no coverage, the note of the cause.
fn coverage_of(
    covered: Option<&[(u64, u64)]>,
    index: usize,
) -> (Option<f64>, Option<&'static str>) {
    match covered {
        None => (None, Some(NOT_IN_REPORT)),
        Some(parts) => match parts[index] {
            (0, _) => (None, Some(NO_UNITS)),
            (total, done) => (Some(100.0 * done as f64 / total as f64), None),
        },
    }
}

/// The units of each function: (all, covered). A unit belongs to the innermost function whose body
/// contains it.
fn own_units(functions: &[Function], units: &[Unit]) -> Vec<(u64, u64)> {
    let mut parts = vec![(0, 0); functions.len()];
    for unit in units {
        let place = (unit.line, unit.column.unwrap_or(usize::MAX));
        let owner = functions
            .iter()
            .enumerate()
            .filter(|(_, function)| {
                let start = match unit.column {
                    Some(_) => function.body,
                    None => (function.body.0, 0),
                };
                start <= place && unit.line <= function.end
            })
            // The innermost function has the latest body.
            .max_by_key(|(_, function)| function.body)
            .map(|(index, _)| index);
        if let Some(index) = owner {
            parts[index].0 += unit.total;
            parts[index].1 += unit.covered;
        }
    }
    parts
}

/// The CC of each function of the file at the merge base, by its name and the number of earlier
/// functions with that name. None: the file is not at the base.
fn base_cc(
    change: &Change,
    file: &str,
    rules: &Complexity,
    grammar: &str,
) -> Option<BTreeMap<(String, usize), i64>> {
    let output = Command::new("git")
        .arg("-C")
        .arg(change.folder)
        .args(["show", &format!("{}:{}{file}", change.start, change.prefix)])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let functions = complexity::functions(&text, rules, grammar).ok()?;
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    Some(
        functions
            .into_iter()
            .map(|function| {
                let occurrence = seen.entry(function.name.clone()).or_default();
                let key = (function.name, *occurrence);
                *occurrence += 1;
                (key, function.cc)
            })
            .collect(),
    )
}

/// The ΔCC of a row: `new`, `+n`, `0` or `-n`.
pub fn delta(row: &Row) -> String {
    match row.cc_base {
        None => "new".to_string(),
        Some(base) if row.cc == base => "0".to_string(),
        Some(base) => format!("{:+}", row.cc - base),
    }
}

/// The table of the first `MAX_ROWS` rows, and the summary line of all rows.
pub fn table(rows: &[Row], limit: f64) -> String {
    let mut lines = vec![format!(
        "{:>7}  {:>3}  {:>3}  {:>6}  LOCATION  NAME",
        "CRAP", "CC", "ΔCC", "COV%"
    )];
    for row in rows.iter().take(MAX_ROWS) {
        let crap = row
            .crap
            .map_or("n/a".to_string(), |crap| format!("{crap:.1}"));
        let cov = row.cov.map_or("n/a".to_string(), |cov| format!("{cov:.1}"));
        let mark = if row.crap.is_some_and(|crap| crap > limit) {
            "!"
        } else {
            " "
        };
        let note = row.note.map_or(String::new(), |note| format!("  ({note})"));
        lines.push(format!(
            "{crap:>7}{mark} {:>3}  {:>3}  {cov:>6}  {}:{}  {}{note}",
            row.cc,
            delta(row),
            row.file,
            row.line,
            row.name
        ));
    }
    if rows.len() > MAX_ROWS {
        lines.push(format!(
            "{} more rows are not in the table.",
            rows.len() - MAX_ROWS
        ));
    }
    lines.push(summary(rows, limit));
    lines.join("\n")
}

/// `<n> changed functions. Above <limit>: <n>. No coverage data: <n>. CC above <limit> and new or
/// increased: <n>.` A function with CC above the limit cannot get below it with tests.
pub fn summary(rows: &[Row], limit: f64) -> String {
    let above = rows
        .iter()
        .filter(|row| row.crap.is_some_and(|crap| crap > limit))
        .count();
    let none = rows.iter().filter(|row| row.cov.is_none()).count();
    let grew = rows
        .iter()
        .filter(|row| row.cc as f64 > limit && row.cc_base.is_none_or(|base| row.cc > base))
        .count();
    format!(
        "{} changed functions. Above {limit}: {above}. No coverage data: {none}. CC above {limit} and new or increased: {grew}.",
        rows.len()
    )
}
