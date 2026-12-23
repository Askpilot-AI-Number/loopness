//! The loop log of a session (`docs/scenarios/messaging.md`).
//!
//! Each step of the loop adds 1 line to `loop.log` of the state folder of the session (`.loopness/state/`,
//! or the state of a work): the start and the stop of the
//! session, a pane that opens or closes, each message, and `loopness log TEXT`. A line is the time
//! in UTC (ISO 8601), a tab, and the text. The text has no tab and no newline, and it has
//! `MAX_TEXT` characters or fewer. A write never fails a command.

use crate::agentcli::ENV_AGENT;
use crate::mux::Mux;
use crate::output::dim;
use crate::say;
use crate::session;
use crate::ui;
use anyhow::{Result, bail};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The log file in the state folder of a session.
pub const FILE: &str = "loop.log";
/// The longest text of 1 line. A dispatch can have some thousand characters: the log keeps its
/// start.
const MAX_TEXT: usize = 300;
/// The lines that `loopness log` prints.
const PRINT_LINES: usize = 50;

/// The log file of the session with the state folder `state`.
pub fn path(state: &Path) -> PathBuf {
    state.join(FILE)
}

/// The sender of a command: the agent of the pane, or a person.
pub fn sender() -> String {
    std::env::var(ENV_AGENT)
        .ok()
        .filter(|agent| !agent.is_empty())
        .unwrap_or_else(|| "a person".to_string())
}

/// The text on 1 line, with `limit` characters or fewer.
fn clean(text: &str, limit: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= limit {
        return text;
    }
    let mut short: String = text.chars().take(limit.saturating_sub(1)).collect();
    short.push('…');
    short
}

/// Add 1 line to the log of the session with the state folder `state`. It never fails.
pub fn write(state: &Path, text: &str) {
    write_line(state, &clean(text, MAX_TEXT));
}

// Each caller gives a text that is not empty: a `format!` text with words in it.
fn write_line(state: &Path, text: &str) {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|time| time.as_secs())
        .unwrap_or(0);
    let file = path(state);
    // The log is a file of the state folder: it has a parent folder.
    let _ = std::fs::create_dir_all(file.parent().expect("the log is in a folder"));
    // 1 write in append mode: 2 commands at the same time do not mix their lines.
    if let Ok(mut handle) = OpenOptions::new().create(true).append(true).open(&file) {
        let _ = handle.write_all(format!("{}\t{text}\n", utc_stamp(seconds)).as_bytes());
    }
}

/// The line of a message: its sender, its recipient and its text, and a note after it. A long
/// text gets shorter, and the note stays whole.
pub fn message(state: &Path, sender: &str, recipient: &str, text: &str, note: &str) {
    let note = clean(note, MAX_TEXT);
    let head = clean(
        &format!("{sender} → {recipient}: {text}"),
        MAX_TEXT.saturating_sub(note.chars().count()),
    );
    let separator = if note.is_empty() { "" } else { " " };
    write_line(state, &format!("{head}{separator}{note}"));
}

/// The last `limit` lines of a log: the time in seconds since 1970 (UTC) and the text, the
/// oldest first. A line that is not correct is not in the list.
pub fn read(file: &Path, limit: usize) -> Vec<(i64, String)> {
    let Ok(text) = std::fs::read_to_string(file) else {
        return Vec::new();
    };
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(limit)..]
        .iter()
        .filter_map(|line| {
            let (stamp, text) = line.split_once('\t')?;
            Some((parse_stamp(stamp)?, text.to_string()))
        })
        .collect()
}

/// `loopness log [--popup] [TEXT…]`.
pub fn run(cwd: &Path, text: &[String], popup: bool) -> Result<()> {
    let project = session::project(cwd, None)?;
    if popup {
        let tmux = session::server()?;
        let name = project.session();
        if !tmux.has_session(name)? {
            bail!("the session {name} does not run. `loopness` starts it.");
        }
        let Some(client) = tmux.clients(name)?.into_iter().next() else {
            bail!("no terminal shows the session {name}. `loopness` in the project shows it.");
        };
        ui::show_log(&tmux, &client, &path(&project.state()))?;
        return Ok(());
    }
    if !text.is_empty() {
        write(
            &project.state(),
            &format!("{}: {}", sender(), text.join(" ")),
        );
        return Ok(());
    }
    let offset = local_offset();
    for (time, text) in read(&path(&project.state()), PRINT_LINES) {
        say!("{}  {text}", dim(&local_time(time, offset)));
    }
    Ok(())
}

/// The time of a line: `2026-12-11T22:15:03Z`.
pub fn utc_stamp(seconds: u64) -> String {
    let seconds = seconds as i64;
    let (year, month, day) = civil_from_days(seconds.div_euclid(86_400));
    let rest = seconds.rem_euclid(86_400);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// The seconds since 1970 of a time of a line. None when the text is not such a time, also when a
/// value is out of its range: the month 13 or the day 2026-02-30.
pub fn parse_stamp(stamp: &str) -> Option<i64> {
    let bytes = stamp.as_bytes();
    if bytes.len() != 20
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[19] != b'Z'
    {
        return None;
    }
    let number = |from: usize, to: usize| stamp.get(from..to)?.parse::<i64>().ok();
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    let days = days_from_civil(year, month, day);
    // A date out of range gives a different date back: 2026-02-30 gives 2026-03-02.
    let valid = civil_from_days(days) == (year, month, day)
        && (0..24).contains(&hour)
        && (0..60).contains(&minute)
        && (0..60).contains(&second);
    valid.then_some(days * 86_400 + hour * 3600 + minute * 60 + second)
}

/// The date and the time of a line in the local time zone: `2026-12-11 23:15:03`.
pub fn local_time(seconds: i64, offset: i64) -> String {
    let stamp = utc_stamp((seconds + offset).max(0) as u64);
    format!("{} {}", &stamp[..10], &stamp[11..19])
}

/// The seconds east of UTC of the local time zone now. `date +%z` gives it on Linux and macOS.
/// With no such program, the time stays in UTC.
pub fn local_offset() -> i64 {
    #[cfg(unix)]
    {
        if let Ok(output) = crate::process::output(std::process::Command::new("date").arg("+%z")) {
            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let sign = if text.starts_with('-') { -1 } else { 1 };
            let digits = text.trim_start_matches(['+', '-']);
            if digits.len() == 4
                && let (Ok(hours), Ok(minutes)) =
                    (digits[..2].parse::<i64>(), digits[2..].parse::<i64>())
            {
                return sign * (hours * 3600 + minutes * 60);
            }
        }
    }
    0
}

/// The year, the month and the day of a day count since 1970-01-01 (the algorithm of Howard
/// Hinnant, "chrono-Compatible Low-Level Date Algorithms").
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year.rem_euclid(400);
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
