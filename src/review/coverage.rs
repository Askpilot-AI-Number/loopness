//! The coverage report of the tests check, for the CRAP check of the gate (S10a,
//! `docs/scenarios/gate.md`). loopness finds the format from the content: LCOV, Cobertura XML,
//! JaCoCo XML or the Go profile. Each format gives units: a line or a block, and each branch.

use anyhow::{Context, Result, bail};
use quick_xml::XmlVersion;
use quick_xml::events::{BytesStart, Event};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// A unit of the report: `total` parts at a place of a file, and `covered` of them ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unit {
    /// The line, from 1.
    pub line: usize,
    /// The column from 0 in bytes, when the format gives it (the Go profile).
    pub column: Option<usize>,
    pub total: u64,
    pub covered: u64,
}

/// The units of each file of a report, by the path of the report.
pub type Report = BTreeMap<String, Vec<Unit>>;

/// Read a report. An error for a text that is not 1 of the 4 formats.
pub fn read(text: &str) -> Result<Report> {
    let start = text.trim_start();
    if start.starts_with("mode:") {
        return Ok(go(start));
    }
    if start.starts_with('<') {
        if text.contains("<report") && text.contains("<sourcefile") {
            return jacoco(text);
        }
        if text.contains("<coverage") {
            return cobertura(text);
        }
    }
    if text.lines().any(|line| line.starts_with("SF:")) {
        return Ok(lcov(text));
    }
    let first = start.lines().next().unwrap_or("").trim();
    let first: String = first.chars().take(200).collect();
    bail!(
        "the coverage report is not LCOV, Cobertura XML, JaCoCo XML or a Go profile. Its first line: {}",
        if first.is_empty() { "(empty)" } else { &first }
    )
}

/// LCOV: `SF:` starts a file, `DA:<line>,<hits>` is a line, and `BRDA:<line>,<block>,<branch>,<taken>`
/// is a branch (`-`: the line did not run). A line or a branch in 2 records of a file counts 1 time.
fn lcov(text: &str) -> Report {
    #[derive(Default)]
    struct File {
        lines: BTreeMap<usize, bool>,
        branches: BTreeMap<(usize, String, String), bool>,
    }
    let mut files: BTreeMap<String, File> = BTreeMap::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        let line = line.trim();
        if let Some(path) = line.strip_prefix("SF:") {
            current = Some(path.to_string());
            files.entry(path.to_string()).or_default();
        } else if line == "end_of_record" {
            current = None;
        } else if let Some(file) = current.as_ref().and_then(|path| files.get_mut(path)) {
            if let Some(data) = line.strip_prefix("DA:") {
                let mut parts = data.split(',');
                if let (Some(Ok(number)), Some(hits)) =
                    (parts.next().map(str::parse::<usize>), parts.next())
                {
                    let ran = hits.trim().parse::<f64>().is_ok_and(|hits| hits > 0.0);
                    *file.lines.entry(number).or_default() |= ran;
                }
            } else if let Some(data) = line.strip_prefix("BRDA:") {
                let parts: Vec<&str> = data.split(',').collect();
                if let [number, block, branch, taken] = parts[..]
                    && let Ok(number) = number.parse::<usize>()
                {
                    let ran = taken.parse::<f64>().is_ok_and(|taken| taken > 0.0);
                    *file
                        .branches
                        .entry((number, block.to_string(), branch.to_string()))
                        .or_default() |= ran;
                }
            }
        }
    }
    files
        .into_iter()
        .map(|(path, file)| {
            let lines = file.lines.into_iter();
            let branches = file
                .branches
                .into_iter()
                .map(|((line, ..), ran)| (line, ran));
            let units = lines
                .chain(branches)
                .map(|(line, ran)| Unit {
                    line,
                    column: None,
                    total: 1,
                    covered: u64::from(ran),
                })
                .collect();
            (path, units)
        })
        .collect()
}

/// The Go profile: `mode: <mode>`, then `<path>:<line>.<column>,<line>.<column> <statements> <count>`
/// for each block. A block in 2 lines of the profile counts 1 time.
fn go(text: &str) -> Report {
    // For each file, the blocks by their start: the statements, and true when the block ran.
    type Blocks = BTreeMap<(usize, usize), (u64, bool)>;
    let mut files: BTreeMap<String, Blocks> = BTreeMap::new();
    for line in text.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let [place, statements, count] = parts[..] else {
            continue;
        };
        let Some((path, range)) = place.rsplit_once(':') else {
            continue;
        };
        let start = range.split(',').next().unwrap_or("");
        let Some((number, column)) = start.split_once('.') else {
            continue;
        };
        let (Ok(number), Ok(column), Ok(statements), Ok(count)) = (
            number.parse::<usize>(),
            column.parse::<usize>(),
            statements.parse::<u64>(),
            count.parse::<u64>(),
        ) else {
            continue;
        };
        let block = files
            .entry(path.to_string())
            .or_default()
            .entry((number, column.saturating_sub(1)))
            .or_insert((statements, false));
        block.1 |= count > 0;
    }
    files
        .into_iter()
        .map(|(path, blocks)| {
            let units = blocks
                .into_iter()
                .map(|((line, column), (statements, ran))| Unit {
                    line,
                    column: Some(column),
                    total: statements,
                    covered: if ran { statements } else { 0 },
                })
                .collect();
            (path, units)
        })
        .collect()
}

/// The value of the attribute `key` of an element.
fn attribute(element: &BytesStart, key: &str) -> Option<String> {
    element
        .attributes()
        .flatten()
        .find(|attribute| attribute.key.as_ref() == key)
        .and_then(|attribute| {
            attribute
                .normalized_value(XmlVersion::Implicit1_0)
                .ok()
                .map(|value| value.into_owned())
        })
}

/// The number in an attribute, or 0.
fn number(element: &BytesStart, key: &str) -> u64 {
    attribute(element, key)
        .and_then(|value| value.parse().ok())
        .unwrap_or(0)
}

/// Each start element and each empty element of an XML text, with the text of the `source`
/// elements.
fn elements(text: &str, mut each: impl FnMut(&BytesStart)) -> Result<Vec<String>> {
    let mut reader = quick_xml::Reader::from_str(text);
    let mut sources = Vec::new();
    let mut in_source = false;
    loop {
        match reader
            .read_event()
            .context("the coverage report is not valid XML")?
        {
            Event::Start(element) => {
                in_source = element.name().as_ref() == "source";
                each(&element);
            }
            Event::Empty(element) => each(&element),
            Event::Text(content) if in_source => {
                sources.push(
                    content
                        .xml_content(XmlVersion::Implicit1_0)
                        .trim()
                        .to_string(),
                );
            }
            Event::End(_) => in_source = false,
            Event::Eof => return Ok(sources),
            _ => {}
        }
    }
}

/// Cobertura XML (coverage.py): `<class filename>` and `<line number hits condition-coverage>`.
/// `condition-coverage="50% (1/2)"` gives 2 branches with 1 covered. A relative path starts at the
/// `<source>` of the report, when it has 1.
fn cobertura(text: &str) -> Result<Report> {
    let mut files: BTreeMap<String, BTreeMap<usize, (bool, u64, u64)>> = BTreeMap::new();
    let mut current: Option<String> = None;
    let sources = elements(text, |element| match element.name().as_ref() {
        "class" => current = attribute(element, "filename"),
        "line" => {
            let Some(file) = &current else { return };
            let line = number(element, "number") as usize;
            let ran = number(element, "hits") > 0;
            let (covered, total) = attribute(element, "condition-coverage")
                .and_then(|text| {
                    let inner = text.split_once('(')?.1.strip_suffix(')')?;
                    let (covered, total) = inner.split_once('/')?;
                    Some((covered.parse().ok()?, total.parse().ok()?))
                })
                .unwrap_or((0, 0));
            let entry = files
                .entry(file.clone())
                .or_default()
                .entry(line)
                .or_default();
            entry.0 |= ran;
            entry.1 = entry.1.max(total);
            entry.2 = entry.2.max(covered);
        }
        _ => {}
    })?;
    let root = match &sources[..] {
        [source] => Some(source.trim_end_matches('/').to_string()),
        _ => None,
    };
    Ok(files
        .into_iter()
        .map(|(path, lines)| {
            let path = match &root {
                Some(root) if !path.starts_with('/') => format!("{root}/{path}"),
                _ => path,
            };
            (path, line_units(lines))
        })
        .collect())
}

/// JaCoCo XML: `<package name>`, `<sourcefile name>` and `<line nr ci mb cb>`. The path is the
/// package and the file name: `com/example/Calc.java`.
fn jacoco(text: &str) -> Result<Report> {
    let mut files: BTreeMap<String, BTreeMap<usize, (bool, u64, u64)>> = BTreeMap::new();
    let mut package = String::new();
    let mut current: Option<String> = None;
    elements(text, |element| match element.name().as_ref() {
        "package" => package = attribute(element, "name").unwrap_or_default(),
        "sourcefile" => {
            let name = attribute(element, "name").unwrap_or_default();
            current = Some(match package.as_str() {
                "" => name,
                package => format!("{package}/{name}"),
            });
        }
        "class" => current = None,
        "line" => {
            let Some(file) = &current else { return };
            let line = number(element, "nr") as usize;
            let covered = number(element, "cb");
            let entry = files
                .entry(file.clone())
                .or_default()
                .entry(line)
                .or_default();
            entry.0 |= number(element, "ci") > 0;
            entry.1 = entry.1.max(number(element, "mb") + covered);
            entry.2 = entry.2.max(covered);
        }
        _ => {}
    })?;
    Ok(files
        .into_iter()
        .map(|(path, lines)| (path, line_units(lines)))
        .collect())
}

/// The units of the lines of an XML report: 1 unit for each line, and its branches.
fn line_units(lines: BTreeMap<usize, (bool, u64, u64)>) -> Vec<Unit> {
    lines
        .into_iter()
        .flat_map(|(line, (ran, total, covered))| {
            let mut units = vec![Unit {
                line,
                column: None,
                total: 1,
                covered: u64::from(ran),
            }];
            if total > 0 {
                units.push(Unit {
                    line,
                    column: None,
                    total,
                    covered,
                });
            }
            units
        })
        .collect()
}

/// The base of a tool run in the paths of its report.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Base {
    /// The path of a file from the service folder comes after the base.
    Plain(String),
    /// The path of a file from the root of its repository comes after the base: the report of a
    /// tool that ran in the root of a repository with more than 1 service.
    Prefix(String),
    /// The path is the end of the path of a file, and the base is the start of the file path: the
    /// package path of JaCoCo under `src/main/java/`.
    Source(String),
}

/// The file of the service of each path of the report, as a path from the service folder with
/// `/`. `files` are the files of the service, and `prefix` is the path of the service folder in
/// its repository.
/// - An absolute path on this computer in the service folder names its file. Then the report is
///   of this computer, and no other path counts.
/// - Else 1 run of a tool has 1 base. Each path votes for each base with which it names a file of
///   the service, and the base with the most votes wins. For the same number of votes, a base
///   with the prefix wins, then the longer base.
pub fn files_of<'a>(
    folder: &Path,
    prefix: &str,
    paths: impl Iterator<Item = &'a String>,
    files: &BTreeSet<String>,
) -> BTreeMap<String, String> {
    let root = folder.canonicalize().ok();
    let mut by_name: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for file in files {
        let name = file.rsplit('/').next().unwrap_or(file);
        by_name.entry(name).or_default().push(file);
    }
    let mut exact = BTreeMap::new();
    let mut candidates: Vec<(&String, Base, String)> = Vec::new();
    for original in paths {
        let path = original.replace('\\', "/");
        let absolute = path.starts_with('/') || path.as_bytes().get(1) == Some(&b':');
        if absolute && let Some(file) = on_this_computer(&path, root.as_deref()) {
            exact.insert(original.clone(), file);
            continue;
        }
        let name = path.rsplit('/').next().unwrap_or(&path);
        for file in by_name.get(name).into_iter().flatten() {
            for base in bases_of(&path, file, prefix, absolute) {
                candidates.push((original, base, file.to_string()));
            }
        }
    }
    if !exact.is_empty() {
        return exact;
    }
    pick(candidates)
}

/// The bases with which the path `path` of a report names the file `file` of the service.
fn bases_of(path: &str, file: &str, prefix: &str, absolute: bool) -> Vec<Base> {
    let base_of = |end: &str| {
        path.strip_suffix(end)
            .filter(|base| base.is_empty() || base.ends_with('/'))
            .map(str::to_string)
    };
    let mut bases = Vec::new();
    if let Some(base) = base_of(file) {
        bases.push(Base::Plain(base));
    }
    if !prefix.is_empty()
        && let Some(base) = base_of(&format!("{prefix}{file}"))
    {
        bases.push(Base::Prefix(base));
    }
    if !absolute
        && let Some(source) = file.strip_suffix(path)
        && source.ends_with('/')
    {
        bases.push(Base::Source(source.to_string()));
    }
    bases
}

/// The file of each path with the base that has the most votes (`files_of`).
fn pick(candidates: Vec<(&String, Base, String)>) -> BTreeMap<String, String> {
    let mut votes: BTreeMap<&Base, usize> = BTreeMap::new();
    for (_, base, _) in &candidates {
        *votes.entry(base).or_default() += 1;
    }
    let key = |base: &Base| match base {
        Base::Prefix(text) => (1, text.len()),
        Base::Plain(text) | Base::Source(text) => (0, text.len()),
    };
    let Some(winner) = votes
        .iter()
        .max_by_key(|(base, count)| (**count, key(base)))
        .map(|(base, _)| (*base).clone())
    else {
        return BTreeMap::new();
    };
    let mut found = BTreeMap::new();
    for (path, base, file) in candidates {
        if base == winner {
            found.entry(path.clone()).or_insert(file);
        }
    }
    found
}

/// The file of the service folder of an absolute path on this computer, from the canonical
/// paths: a link in a path (`/var` of macOS) does not change the file.
fn on_this_computer(path: &str, root: Option<&Path>) -> Option<String> {
    let file = Path::new(path).canonicalize().ok()?;
    let rest = file.strip_prefix(root?).ok()?;
    let parts: Vec<String> = rest
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    file.is_file().then(|| parts.join("/"))
}
