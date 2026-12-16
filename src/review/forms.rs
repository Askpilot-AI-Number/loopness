//! The locations in the output of a check tool (`docs/scenarios/gate.md`, SC200).
//!
//! The forms are general: the code has no tool name. `docs/pack-checks.md` gives the tool and the
//! version of each form:
//! - `path:line:col` and `path:line:`, also after ` --> `;
//! - `path(line,col)` and `path:[line,col]`;
//! - a line with only a path, then rows that start with `line:col`;
//! - `path:line:` at the end of a line, then a diff: the `-` lines of the diff;
//! - a unified diff (`--- path`, `+++ path`, `@@ -a,b +c,d @@`): the `-` lines of each hunk;
//! - a short line that ends with a path, with no line.
//!
//! A path counts only when it names a file of the service (`Place`). So a version, a URL and a
//! folder are not a location.

use std::path::{Path, PathBuf};

/// A place in the output of a check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    /// The path of the file, relative to the service folder, with `/`.
    pub file: String,
    /// The lines. Empty: the output names the file with no line.
    pub lines: Vec<usize>,
    /// The text of the output line, without the location at its start.
    pub text: String,
}

/// The service folder, as the gate reads the output of its checks.
pub struct Place<'a> {
    /// The service folder on this computer.
    pub folder: &'a Path,
    /// The path of the service folder from the root of its repository, with `/` at its end, or
    /// empty. A tool can give a path from the root of the repository.
    pub prefix: &'a str,
    /// True when the checks run in a container: then an absolute path is a path of the
    /// container, and its end names the file of the service.
    pub container: bool,
}

/// The most words of a line that names a file with no line, for example `[warn] path`.
const FILE_LINE_WORDS: usize = 3;

/// `text` with no escape sequence of a terminal, for example the color codes of a diff.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            out.push(c);
            continue;
        }
        match chars.next() {
            // A control sequence: parameters, then 1 final character from `@` to `~`.
            Some('[') => {
                for next in chars.by_ref() {
                    if ('@'..='~').contains(&next) {
                        break;
                    }
                }
            }
            // A character set: 1 more character.
            Some('(' | ')') => {
                chars.next();
            }
            _ => {}
        }
    }
    out
}

/// The relative path of the file of the service that `path` names.
fn file_of(path: &str, place: &Place) -> Option<String> {
    let path = path.trim_start_matches("./");
    let is_file = |relative: &str| !relative.is_empty() && place.folder.join(relative).is_file();
    if path.is_empty() {
        return None;
    }
    // A path of a container starts with `/`. On Windows, a path of this computer starts with a
    // drive, for example `C:\`.
    let absolute = path.starts_with('/') || Path::new(path).is_absolute();
    if !absolute {
        if is_file(path) {
            return Some(path.to_string());
        }
        let rest = path
            .strip_prefix(place.prefix)
            .filter(|_| !place.prefix.is_empty())?;
        return is_file(rest).then(|| rest.to_string());
    }
    if place.container && path.starts_with('/') {
        // A path of the container: the longest end of it that is a file of the service.
        let mut rest = path;
        while let Some(at) = rest.find('/') {
            rest = &rest[at + 1..];
            if is_file(rest) {
                return Some(rest.to_string());
            }
        }
        return None;
    }
    // A path on this computer: only a path in the service folder.
    let folders: Vec<PathBuf> = [
        Some(place.folder.to_path_buf()),
        place.folder.canonicalize().ok(),
    ]
    .into_iter()
    .flatten()
    .collect();
    folders.iter().find_map(|folder| {
        let rest = Path::new(path).strip_prefix(folder).ok()?.to_str()?;
        is_file(rest).then(|| rest.to_string())
    })
}

/// The digits at the start of `text`, as a number, and the text after them.
fn number(text: &str) -> Option<(usize, &str)> {
    let end = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    let value = text[..end].parse().ok().filter(|line| *line > 0)?;
    Some((value, &text[end..]))
}

/// Each reading of a word as a path and a line: `path:line…`, `path:[line,col]…` and
/// `path(line,col)…`, at each place where the form can start. A path can have a `(` or a `:`, so
/// the caller takes the first reading whose path is a file of the service.
fn readings(word: &str) -> Vec<(&str, usize)> {
    let mut found = Vec::new();
    for (at, c) in word.char_indices() {
        let rest = &word[at + c.len_utf8()..];
        let reading = match c {
            ':' if rest.starts_with('[') => number(&rest[1..]).map(|(line, _)| line),
            ':' => number(rest).map(|(line, _)| line),
            '(' => number(rest)
                .filter(|(_, after)| after.starts_with(',') || after.starts_with(')'))
                .map(|(line, _)| line),
            _ => None,
        };
        if let Some(line) = reading.filter(|_| at > 0) {
            found.push((&word[..at], line));
        }
    }
    found
}

/// The line of a row `line:col …`.
fn row_line(row: &str) -> Option<usize> {
    let word = row.split_whitespace().next()?;
    let (line, col) = word.split_once(':')?;
    let digits = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
    if !digits(line) || !digits(col) {
        return None;
    }
    number(line).map(|(line, _)| line)
}

/// The changed lines of a diff below `path:line:`: each `-` line, and the place of a `+` line
/// with no `-` line before it. The second value is the index of the first line after the diff.
fn diff_lines(lines: &[String], from: usize, start: usize) -> (Vec<usize>, usize) {
    let mut found = Vec::new();
    let mut current = start;
    let mut removal = false;
    let mut index = from;
    while let Some(line) = lines.get(index) {
        match line.chars().next() {
            Some(' ') => {
                current += 1;
                removal = false;
            }
            Some('-') => {
                found.push(current);
                current += 1;
                removal = true;
            }
            Some('+') => {
                if !removal {
                    found.push(current);
                }
            }
            _ => break,
        }
        index += 1;
    }
    found.dedup();
    (found, index)
}

/// The start and the count of 1 side of a hunk header: `-a,b` or `+c,d`. With no count, 1.
fn side(part: &str) -> Option<(usize, usize)> {
    match part[1..].split_once(',') {
        Some((start, count)) => Some((start.parse().ok()?, count.parse().ok()?)),
        None => Some((part[1..].parse().ok()?, 1)),
    }
}

/// A unified diff from `lines[index]` (`--- path`, `+++ path`, then hunks): the file and the
/// changed lines of the file as it is now (the `-` side), and the index after the diff.
fn unified(lines: &[String], index: usize, place: &Place) -> Option<(String, Vec<usize>, usize)> {
    let old = lines.get(index)?.strip_prefix("--- ")?;
    let new = lines.get(index + 1)?.strip_prefix("+++ ")?;
    if !lines.get(index + 2)?.starts_with("@@ ") {
        return None;
    }
    let name = |text: &str| text.split('\t').next().unwrap_or(text).trim().to_string();
    let (old, new) = (name(old), name(new));
    let file = [
        new.as_str(),
        new.strip_prefix("b/").unwrap_or(&new),
        old.as_str(),
        old.strip_prefix("a/").unwrap_or(&old),
    ]
    .into_iter()
    .find_map(|path| file_of(path, place))?;
    let mut found = Vec::new();
    let mut at = index + 2;
    while let Some(header) = lines.get(at).and_then(|line| line.strip_prefix("@@ ")) {
        let mut parts = header.split_whitespace();
        let (Some((start, mut old_left)), Some((_, mut new_left))) =
            (parts.next().and_then(side), parts.next().and_then(side))
        else {
            break;
        };
        at += 1;
        let mut current = start;
        let mut removal = false;
        while old_left + new_left > 0 {
            let Some(line) = lines.get(at) else { break };
            match line.chars().next() {
                Some('-') => {
                    found.push(current);
                    current += 1;
                    old_left = old_left.saturating_sub(1);
                    removal = true;
                }
                Some('+') => {
                    if !removal {
                        found.push(current);
                    }
                    new_left = new_left.saturating_sub(1);
                }
                _ => {
                    current += 1;
                    old_left = old_left.saturating_sub(1);
                    new_left = new_left.saturating_sub(1);
                    removal = false;
                }
            }
            at += 1;
        }
    }
    found.sort_unstable();
    found.dedup();
    Some((file, found, at))
}

/// Each location in `output`, for the service in `place`. A location comes 1 time. A file with
/// no line is a location only when the output gives no line for that file.
pub fn locations(output: &str, place: &Place) -> Vec<Location> {
    let lines: Vec<String> = plain(output).lines().map(str::to_string).collect();
    let mut found: Vec<Location> = Vec::new();
    let mut previous = String::new();
    let mut index = 0;
    while index < lines.len() {
        if let Some((file, changed, next)) = unified(&lines, index, place) {
            if !changed.is_empty() {
                let text = format!("the diff of the tool changes line {}", changed[0]);
                add(
                    &mut found,
                    Location {
                        file,
                        lines: changed,
                        text,
                    },
                );
            }
            index = next;
            continue;
        }
        let trimmed = lines[index].trim();
        index += 1;
        if trimmed.is_empty() {
            continue;
        }
        let words: Vec<&str> = trimmed.split_whitespace().collect();
        let found_lines = line_locations(&words, trimmed, &previous, &lines, &mut index, place);
        if found_lines.is_empty() {
            index += file_locations(&words, trimmed, &lines[index..], place, &mut found);
        }
        for location in found_lines {
            add(&mut found, location);
        }
        previous = trimmed.to_string();
    }
    let with_lines: Vec<String> = found
        .iter()
        .filter(|location| !location.lines.is_empty())
        .map(|location| location.file.clone())
        .collect();
    found.retain(|location| !location.lines.is_empty() || !with_lines.contains(&location.file));
    found
}

/// Add `location` to `found`, when it is not there yet.
fn add(found: &mut Vec<Location>, location: Location) {
    if !found.contains(&location) {
        found.push(location);
    }
}

/// The locations with a line in the words of the line `trimmed` of the output. `previous` is the
/// line before it, and `index` is the next line: a diff after the line moves it.
fn line_locations(
    words: &[&str],
    trimmed: &str,
    previous: &str,
    lines: &[String],
    index: &mut usize,
    place: &Place,
) -> Vec<Location> {
    let mut found = Vec::new();
    for (at, word) in words.iter().enumerate() {
        let Some((file, line)) = readings(word)
            .into_iter()
            .find_map(|(path, line)| Some((file_of(path, place)?, line)))
        else {
            continue;
        };
        let leading = at == 0 || (at == 1 && words[0] == "-->");
        let mut text = if leading {
            words[at + 1..].join(" ")
        } else {
            trimmed.to_string()
        };
        if text.is_empty() {
            text = previous.to_string();
        }
        let mut lines_of = vec![line];
        if at + 1 == words.len() && word.ends_with(':') {
            let (changed, next) = diff_lines(lines, *index, line);
            if !changed.is_empty() {
                lines_of = changed;
                *index = next;
            }
        }
        found.push(Location {
            file,
            lines: lines_of,
            text,
        });
    }
    found
}

/// Add to `found` the locations of the file that the output line `trimmed` names with no line
/// number. A path alone gets 1 location for each row `line:col` of `rest` below it. A short text
/// gets 1 location with no line. The result is the number of rows of `rest` that it read.
fn file_locations(
    words: &[&str],
    trimmed: &str,
    rest: &[String],
    place: &Place,
    found: &mut Vec<Location>,
) -> usize {
    let last = words[words.len() - 1].trim_end_matches([':', ',']);
    let Some(file) = file_of(last, place) else {
        return 0;
    };
    let rows: Vec<&String> = rest
        .iter()
        .take_while(|row| row_line(row).is_some())
        .collect();
    if words.len() == 1 && !rows.is_empty() {
        // A path line with rows `line:col` below it.
        for row in &rows {
            let mut parts = row.split_whitespace();
            let line = row_line(row).unwrap_or_default();
            parts.next();
            add(
                found,
                Location {
                    file: file.clone(),
                    lines: vec![line],
                    text: parts.collect::<Vec<_>>().join(" "),
                },
            );
        }
        return rows.len();
    }
    if words.len() <= FILE_LINE_WORDS {
        add(
            found,
            Location {
                file,
                lines: Vec::new(),
                text: trimmed.to_string(),
            },
        );
    }
    0
}
