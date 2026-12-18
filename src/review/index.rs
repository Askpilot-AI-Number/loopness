//! `loopness review index`: the calibration index of past reviews (`docs/scenarios/reviewers.md`).
//!
//! It writes `tasks/INDEX.md` of the folder of `codereview`, with 1 line for each task folder
//! `YYYY-MM-DD-<name>`: the date, the services, the topic, the severity counts and the verdict.
//! Before a reviewer sets a severity, it finds the closest past review of the same service.

use crate::output::result;
use crate::project::agent_folder;
use crate::session::{self, Project};
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

const SEVERITIES: [&str; 5] = ["Critical", "High", "Medium", "Low", "Nitpick"];
/// The verdicts, as a review text gives them. A longer text comes first: `Verdict: DO NOT SHIP`
/// has no `Verdict: SHIP` in it, but the order keeps the rule clear.
const VERDICTS: [(&str, &str); 4] = [
    ("Verdict: DO NOT SHIP", "DO NOT SHIP"),
    ("Verdict: SHIP", "SHIP"),
    ("CHANGES REQUESTED", "CHANGES REQUESTED"),
    ("APPROVED", "APPROVED"),
];

/// 1 line of the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub date: String,
    pub folder: String,
    pub services: Vec<String>,
    pub topic: String,
    pub findings: String,
    pub verdict: String,
}

/// The Markdown files of `folder`, also a hidden one such as `.communication.md`, in name order.
/// A sub folder, such as the reports of the gate, gives no text.
fn markdown_files(folder: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

/// The severity counts of the table rows of the files, as `2H 1M`. 2 rows with the same severity
/// and the same first code span (the file and the line) are 1 finding: a summary table and a task
/// file often give the same finding.
fn findings(files: &[PathBuf]) -> String {
    let mut seen: Vec<(String, String)> = Vec::new();
    let mut counts = [0usize; 5];
    for file in files {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        for line in text
            .lines()
            .map(str::trim)
            .filter(|line| line.starts_with('|'))
        {
            let Some(severity) = line.split('|').map(str::trim).find_map(|cell| {
                SEVERITIES
                    .iter()
                    .position(|name| name.eq_ignore_ascii_case(cell))
            }) else {
                continue;
            };
            let span = line
                .split('`')
                .nth(1)
                .map_or(line.chars().take(60).collect(), str::to_string);
            let key = (SEVERITIES[severity].to_string(), span);
            if !seen.contains(&key) {
                seen.push(key);
                counts[severity] += 1;
            }
        }
    }
    let parts: Vec<String> = SEVERITIES
        .iter()
        .zip(counts)
        .filter(|(_, count)| *count > 0)
        .map(|(name, count)| format!("{count}{}", &name[..1]))
        .collect();
    if parts.is_empty() {
        "—".to_string()
    } else {
        parts.join(" ")
    }
}

/// The last verdict in the files: the last one of the last file that has one.
fn verdict(files: &[PathBuf]) -> String {
    let mut found = String::new();
    for file in files {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        let last = VERDICTS
            .iter()
            .filter_map(|(mark, verdict)| text.rfind(mark).map(|at| (at, *verdict)))
            .max_by_key(|(at, _)| *at);
        if let Some((_, verdict)) = last {
            found = verdict.to_string();
        }
    }
    if found.is_empty() {
        "—".to_string()
    } else {
        found
    }
}

/// True when the name of a task folder starts with a date and a `-`: `2026-12-11-<slug>`.
fn has_date(name: &str) -> bool {
    name.len() > 11
        && name.as_bytes()[4] == b'-'
        && name.as_bytes()[7] == b'-'
        && name.as_bytes()[10] == b'-'
        && name[..10].chars().filter(char::is_ascii_digit).count() == 8
}

/// The lines of the index of the task folders in `tasks`, the newest first.
pub fn lines(tasks: &Path, services: &[String]) -> Vec<Line> {
    let mut folders: Vec<String> = std::fs::read_dir(tasks)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .filter(|entry| entry.path().is_dir())
                .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    folders.sort();
    folders.reverse();
    let mut out = Vec::new();
    for name in folders {
        if !has_date(&name) {
            continue;
        }
        let (date, slug) = (name[..10].to_string(), name[11..].to_string());
        let folder = tasks.join(&name);
        let files = markdown_files(&folder);
        // The services: the task files `<service>.md`, else the service at the start of the name.
        let mut found: Vec<String> = services
            .iter()
            .filter(|service| folder.join(format!("{service}.md")).is_file())
            .cloned()
            .collect();
        if found.is_empty() {
            found.extend(
                services
                    .iter()
                    .filter(|service| slug == **service || slug.starts_with(&format!("{service}-")))
                    .max_by_key(|service| service.len())
                    .cloned(),
            );
        }
        let mut topic = slug.clone();
        if let Some(service) = found
            .iter()
            .filter(|service| slug.starts_with(&format!("{service}-")))
            .max_by_key(|service| service.len())
        {
            topic = slug[service.len() + 1..].to_string();
        }
        for tail in ["-review", "-followups"] {
            if let Some(cut) = topic.strip_suffix(tail) {
                topic = cut.to_string();
            }
        }
        out.push(Line {
            date,
            folder: name.clone(),
            services: found,
            topic: topic.replace('-', " "),
            findings: findings(&files),
            verdict: verdict(&files),
        });
    }
    out
}

/// Write `tasks/INDEX.md` of the folder of `codereview`. The result is its path and its number of
/// reviews.
pub fn write(project: &Project) -> Result<(PathBuf, usize)> {
    let tasks = agent_folder(&project.root, &project.config, "codereview")
        .context("the project has the agent codereview")?
        .join("tasks");
    std::fs::create_dir_all(&tasks)
        .with_context(|| format!("cannot make the folder {}", tasks.display()))?;
    let services: Vec<String> = project
        .config
        .services
        .iter()
        .map(|service| service.name.clone())
        .collect();
    let lines = lines(&tasks, &services);
    let mut text = vec![
        "# Past reviews: the calibration index".to_string(),
        String::new(),
        "Each review of this folder, the newest first. Before you set a severity, find the closest past review of the same service: what it found, at which severity, and how it ended. The findings are in each task folder: this index only points to them.".to_string(),
        String::new(),
        "The findings column: `2H 1M` is 2 High and 1 Medium. The counts have no duplicate of the same severity and the same first code span in the files of a task folder. They are close, but not exact.".to_string(),
        String::new(),
        "`loopness review index` writes this file, and `loopness reviewer close` writes it after each review.".to_string(),
        String::new(),
        "| Date | Services | Topic | Findings | Verdict | Task folder |".to_string(),
        "|---|---|---|---|---|---|".to_string(),
    ];
    for line in &lines {
        let services = if line.services.is_empty() {
            "—".to_string()
        } else {
            line.services.join(", ")
        };
        text.push(format!(
            "| {} | {services} | {} | {} | {} | [`{}`](./{}/) |",
            line.date, line.topic, line.findings, line.verdict, line.folder, line.folder
        ));
    }
    let path = tasks.join("INDEX.md");
    std::fs::write(&path, text.join("\n") + "\n")
        .with_context(|| format!("cannot write {}", path.display()))?;
    Ok((path, lines.len()))
}

/// `loopness review index`.
pub fn run(cwd: &Path) -> Result<()> {
    let project = session::project(cwd, None)?;
    let (path, count) = write(&project)?;
    let reviews = if count == 1 { "review" } else { "reviews" };
    result(
        "ok",
        &format!("Wrote {}: {count} {reviews}.", path.display()),
    );
    Ok(())
}
