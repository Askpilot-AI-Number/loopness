//! The output of the commands (`docs/scenarios/output.md`).
//!
//! With a pipe, and in the pane of an agent, each function prints plain text: the agents and the
//! scripts read it. In the terminal of a person, `start` prints the banner, and the functions print
//! marks and few colors. Each color has 1 meaning: green is OK or new, yellow is a note or a
//! change, and red is a problem.

use crate::agentcli::ENV_AGENT;
#[cfg(unix)]
use std::fs::File;
use std::io::{Error, ErrorKind, IsTerminal, Result, Write};
#[cfg(unix)]
use std::os::fd::AsFd as Handle;
#[cfg(windows)]
use std::os::windows::io::AsHandle as Handle;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// The word of the banner. Each character has 2 x 2 pixels. `install.sh` and `uninstall.sh` have
/// the same rows.
const WORD: [&str; 5] = [
    "▄▖",
    "█▌   ▗▄▄▄▖ ▗▄▄▄▖ ▄▄▄▄▖ ▄▄▄▄▖ ▗▄▄▄▖ ▗▄▄▄▄ ▗▄▄▄▄",
    "█▌   █▌ ▐█ █▌ ▐█ █▌ ▐█ █▌ ▐█ █▙▄▟█ ▜▙▄▄▖ ▜▙▄▄▖",
    "█▙▄▄ ▜▙▄▟▛ ▜▙▄▟▛ █▙▄▟▛ █▌ ▐█ ▜▙▄▄▄ ▄▄▄▟▛ ▄▄▄▟▛",
    "                 █▌",
];
/// The rows of each of the 3 bars at the left of the word. A bar has the height of the `L`,
/// and the space after it is 2 times its width, as for the icons in the title line of a pane.
const BARS: [&str; 5] = ["▄▄▄", "███", "███", "███", "   "];
/// A terminal with fewer columns gets the banner of 1 row.
const BANNER_WIDTH: usize = 77;
/// The empty columns before each line in the terminal of a person.
const INDENT: usize = 2;

/// The colors that the terminal shows.
#[derive(Clone, Copy)]
enum Colors {
    /// `NO_COLOR`: only bold and grey text.
    None,
    /// The 256 colors.
    Indexed,
    /// The colors of the logo.
    True,
}

#[derive(Clone, Copy)]
pub(crate) enum Style {
    Bold,
    Dim,
    Red,
    Yellow,
    Green,
    /// The selection of a person in a form.
    Blue,
    /// The background of a question with yes or no.
    Bar,
}

/// The colors and the columns of the terminal of a person, after `start`. Empty: the output is plain
/// text.
static TERMINAL: OnceLock<(Colors, usize)> = OnceLock::new();
/// The last line is empty: `gap` prints no second empty line.
static EMPTY: AtomicBool = AtomicBool::new(false);

/// A write to the standard output gave an error: loopness writes nothing more to it.
static CLOSED: AtomicBool = AtomicBool::new(false);
/// That error was not the end of the reader, so a part of the output is lost.
static LOST: AtomicBool = AtomicBool::new(false);

/// The standard output of loopness: no other code writes to it. The reader of a pipe can end before
/// the command, and a terminal can go away. `println!` then stops the program. After the first error,
/// this writer gives an error for each write, and it writes nothing more.
pub(crate) struct Stdout;

impl Write for Stdout {
    fn write(&mut self, bytes: &[u8]) -> Result<usize> {
        let all = || std::io::stdout().write_all(bytes);
        while_open(&CLOSED, all).map(|()| bytes.len())
    }

    fn flush(&mut self) -> Result<()> {
        while_open(&CLOSED, || std::io::stdout().flush())
    }
}

/// Do `step` when the output is not `closed`. An error of `step` closes it. An error that is not the
/// end of the reader, for example a full disk, gives its text here, 1 time, and `finish` gives its
/// exit code.
fn while_open(closed: &AtomicBool, step: impl FnOnce() -> Result<()>) -> Result<()> {
    if closed.load(Ordering::Relaxed) {
        return Err(ErrorKind::BrokenPipe.into());
    }
    step().inspect_err(|problem| {
        closed.store(true, Ordering::Relaxed);
        if !reader_ended(problem, &std::io::stdout()) {
            LOST.store(true, Ordering::Relaxed);
            error("fail", &format!("cannot write the output: {problem}"));
        }
    })
}

/// True when the error `problem` of a write to `output` tells that its reader ended: the program at
/// the other end of a pipe, or a terminal that went away. The terminal gives EIO, on macOS 27.2 and
/// on Linux 7.0. A disk gives EIO too, but its file is not a character device.
fn reader_ended(problem: &Error, output: &impl Handle) -> bool {
    if problem.kind() == ErrorKind::BrokenPipe {
        return true;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt;
        const EIO: i32 = 5;
        let file = output.as_fd().try_clone_to_owned().map(File::from);
        let data = file.and_then(|file| file.metadata());
        problem.raw_os_error() == Some(EIO)
            && data.is_ok_and(|data| data.file_type().is_char_device())
    }
    #[cfg(not(unix))]
    {
        let _ = output;
        false
    }
}

/// Print `text`. A closed output does not stop the command, and it gives no error text.
pub(crate) fn write(text: &str) {
    let _ = Stdout
        .write_all(text.as_bytes())
        .and_then(|()| Stdout.flush());
}

/// Print `text` on the error output. An error output that is closed does not stop the command, and it
/// does not change the exit code.
fn write_error(text: &str) {
    let _ = std::io::stderr().write_all(text.as_bytes());
}

/// Print the banner with the name of the command `command`, 1 time. With no terminal, with
/// `TERM=dumb` and in the pane of an agent, it prints nothing, and the output is plain text.
pub fn start(command: &str) {
    let Some(colors) = terminal_colors() else {
        return;
    };
    if pretty() {
        return;
    }
    // A terminal with no size, for example a serial console, gives 0 columns.
    let width = crate::ui::terminal_size()
        .map(|(width, _)| width)
        .filter(|width| *width > 0)
        .unwrap_or(usize::MAX);
    let _ = TERMINAL.set((colors, width));
    put("");
    for row in banner(width) {
        put(&row);
    }
    put("");
    let name = format!("{} · {command}", crate::VERSION);
    put(&format!("  {}", dim(&name)));
    put("");
}

/// The colors of the terminal of a person, or None for plain text.
fn terminal_colors() -> Option<Colors> {
    let value = |name: &str| std::env::var(name).unwrap_or_default();
    let person =
        std::io::stdout().is_terminal() && value("TERM") != "dumb" && value(ENV_AGENT).is_empty();
    person.then(|| {
        if !value("NO_COLOR").is_empty() {
            Colors::None
        } else if ["truecolor", "24bit"].contains(&value("COLORTERM").as_str()) {
            Colors::True
        } else {
            Colors::Indexed
        }
    })
}

/// The rows of the banner in a terminal of `width` columns.
pub(crate) fn banner(width: usize) -> Vec<String> {
    let row = |bar: &str, gap: &str, word: &str| {
        let bars = [Style::Red, Style::Yellow, Style::Green].map(|style| paint(style, bar));
        format!("  {}{gap}{}", bars.join(gap), bold(word))
    };
    if width < BANNER_WIDTH {
        return vec![row("█", "  ", "Loopness")];
    }
    WORD.iter()
        .zip(BARS)
        .map(|(word, bar)| row(bar, "      ", word))
        .collect()
}

/// True after `start` in the terminal of a person.
pub fn pretty() -> bool {
    TERMINAL.get().is_some()
}

/// The SGR code of a style. The colors of the logo, or the nearest yellow, red and green of the 256
/// colors.
fn code(style: Style, colors: Colors) -> &'static str {
    let [none, indexed, all] = match style {
        Style::Bold => ["1"; 3],
        Style::Dim => ["2"; 3],
        Style::Red => ["", "38;5;203", "38;2;237;106;94"],
        Style::Yellow => ["", "38;5;221", "38;2;244;191;79"],
        Style::Green => ["", "38;5;77", "38;2;97;197;84"],
        Style::Blue => ["", "38;5;75", "38;2;92;160;255"],
        Style::Bar => [
            "1",
            "1;38;5;231;48;5;24",
            "1;38;2;255;255;255;48;2;38;56;84",
        ],
    };
    match colors {
        Colors::None => none,
        Colors::Indexed => indexed,
        Colors::True => all,
    }
}

/// `text` in a style. With plain text or with no color, `text` as it is.
pub(crate) fn paint(style: Style, text: &str) -> String {
    match TERMINAL.get().map(|(colors, _)| code(style, *colors)) {
        None | Some("") => text.to_string(),
        Some(code) => format!("\x1b[{code}m{text}\x1b[0m"),
    }
}

/// Grey text in the terminal of a person: a detail, or the heads of a table.
pub fn dim(text: &str) -> String {
    paint(Style::Dim, text)
}

/// Bold text in the terminal of a person.
pub fn bold(text: &str) -> String {
    paint(Style::Bold, text)
}

/// Print 1 line as it is.
pub fn put(line: &str) {
    write(&format!("{line}\n"));
    EMPTY.store(line.is_empty(), Ordering::Relaxed);
}

/// An empty line. In the terminal of a person, not after an empty line.
pub fn gap() {
    if !pretty() || !EMPTY.load(Ordering::Relaxed) {
        put("");
    }
}

/// Print a line of a command, with an indent in the terminal of a person.
#[macro_export]
macro_rules! say {
    ($($part:tt)*) => {
        $crate::output::say(&format!($($part)*))
    };
}

/// The function of the macro `say!`.
pub fn say(text: &str) {
    let Some((_, width)) = TERMINAL.get() else {
        return put(text);
    };
    for row in rows(text, *width) {
        put(&row);
    }
}

/// The columns for a text that a command draws for `columns` columns: fewer in a terminal with less
/// space.
pub fn columns(columns: usize) -> usize {
    TERMINAL.get().map_or(columns, |(_, width)| {
        columns.min(width.saturating_sub(INDENT))
    })
}

/// The rows of `text` with an indent, in a terminal of `width` columns. An empty line stays empty.
pub fn rows(text: &str, width: usize) -> Vec<String> {
    let text = text.strip_suffix('\n').unwrap_or(text);
    text.split('\n')
        .flat_map(|line| match line {
            "" => vec![String::new()],
            line => wrap(&format!("{}{line}", " ".repeat(INDENT)), width),
        })
        .collect()
}

/// The rows of a line that can be wider than the terminal. A row ends between 2 words, and the next
/// row starts below the last column of the line, or below its text.
fn wrap(line: &str, width: usize) -> Vec<String> {
    let text = visible(line);
    let start = |text: &str| text.chars().take_while(|c| *c == ' ').count();
    let mut indent = start(&text);
    if text.trim_start().starts_with(['✓', '•', '✗']) {
        indent += 2;
    }
    let column = text
        .trim_end()
        .rfind("  ")
        .map_or(0, |at| text[..at + 2].chars().count());
    if column <= width / 2 {
        indent = indent.max(column);
    }
    let mut rows = vec![String::new()];
    let mut used = 0;
    for (index, word) in line.split(' ').enumerate() {
        let size = visible(word).chars().count();
        if used > indent && used + 1 + size > width {
            rows.push(" ".repeat(indent));
            used = indent;
        } else if index > 0 {
            rows.last_mut().expect("a row").push(' ');
            used += 1;
        }
        rows.last_mut().expect("a row").push_str(word);
        used += size;
    }
    rows
}

/// `line` with no escape sequence of color.
pub fn visible(line: &str) -> String {
    let mut text = String::new();
    let mut parts = line.split("\x1b[");
    text.push_str(parts.next().unwrap_or_default());
    for part in parts {
        text.push_str(part.split_once('m').map_or("", |(_, rest)| rest));
    }
    text
}

/// Print a text with its own line ends, for example a report.
pub fn text(text: &str) {
    if pretty() {
        say(text);
    } else {
        write(text);
    }
}

/// A line that only plain text needs: the banner has its data.
pub fn plain(text: &str) {
    if !pretty() {
        put(text);
    }
}

/// The title of a part of the output, after an empty line.
pub fn section(title: &str) {
    gap();
    say(&bold(title));
}

/// The sign of a mark: `ok`, `note` or `fail`.
fn sign(mark: &str) -> String {
    match mark {
        "ok" => paint(Style::Green, "✓"),
        "note" => paint(Style::Yellow, "•"),
        _ => paint(Style::Red, "✗"),
    }
}

/// `text` after the sign of `mark`. Each next line starts below the text of the first line.
fn marked(mark: &str, text: &str) -> String {
    format!("{} {}", sign(mark), text.trim_end().replace('\n', "\n  "))
}

/// 1 line with a mark: `ok`, `note` or `fail`. A text with more than 1 line, for example a TOML
/// error, gets the same indent on each line.
pub fn line(mark: &str, text: &str) {
    if pretty() {
        let text = marked(mark, text).replace('\n', "\n  ");
        return say(&format!("  {text}"));
    }
    let mut lines = text.trim_end().lines();
    put(&format!(
        "  {mark:<4}  {}",
        lines.next().unwrap_or_default()
    ));
    for next in lines {
        put(&format!("        {next}"));
    }
}

/// The result of a command, with its mark in the terminal of a person.
pub fn result(mark: &str, text: &str) {
    if pretty() {
        say(&marked(mark, text));
    } else {
        put(text);
    }
}

/// The last line of a command with more than 1 step: its result in bold text after an empty line.
pub fn end(mark: &str, text: &str) {
    if pretty() {
        gap();
        say(&format!("{} {}", sign(mark), bold(text)));
    } else {
        put(text);
    }
}

/// A fact: `name: value`, or 2 columns in the terminal of a person.
pub fn field(name: &str, value: &str) {
    if pretty() {
        say(&format!("{} {value}", dim(&format!("{name:<17}"))));
    } else {
        put(&format!("{name}: {value}"));
    }
}

/// A step of a plan: its word and its object. Green is new, and yellow is a change.
pub fn step(word: &str, object: &str) {
    let style = match word {
        "add" | "install" | "folder" | "service" | "GitHub" => Style::Green,
        "update" | "changed" | "delete" | "rename" => Style::Yellow,
        _ => Style::Dim,
    };
    let word = paint(style, &format!("{word:<9}"));
    say(&format!("  {word}{object}"));
}

/// The rows of a question with yes or no: the text at the left of a colored bar over the full width,
/// with an empty row above and below it. `hint` has the keys, or the answer.
pub fn bar(text: &str, hint: &str, width: usize) -> Vec<String> {
    let mut texts = vec![String::new()];
    texts.extend(rows(&format!("{text}   {hint}"), width));
    texts.push(String::new());
    texts
        .iter()
        .map(|text| paint(Style::Bar, &format!("{text:<width$}")))
        .collect()
}

/// Print a question, and stay on its line.
pub fn question(text: &str) {
    let indent = if pretty() { "    " } else { "  " };
    write(&format!("{indent}{} {text} ", bold("?")));
    EMPTY.store(false, Ordering::Relaxed);
}

/// Print a question at the indent of `say`, and stay on its line.
pub fn prompt(text: &str) {
    let indent = if pretty() { INDENT } else { 0 };
    write(&format!("{:indent$}{text} ", ""));
    EMPTY.store(false, Ordering::Relaxed);
}

/// A problem or a note on the error output.
pub fn error(mark: &str, text: &str) {
    match TERMINAL.get() {
        Some((_, width)) if std::io::stderr().is_terminal() => {
            for row in rows(&marked(mark, text), *width) {
                write_error(&format!("{row}\n"));
            }
            EMPTY.store(false, Ordering::Relaxed);
        }
        _ => write_error(&format!("loopness: {text}\n")),
    }
}

/// The text of clap: the help, the version, or an error of the arguments.
pub fn usage(error: &clap::Error) {
    let text = match TERMINAL.get() {
        None | Some((Colors::None, _)) => error.render().to_string(),
        Some(_) => error.render().ansi().to_string(),
    };
    match TERMINAL.get() {
        _ if !error.use_stderr() => self::text(&text),
        Some((_, width)) if std::io::stderr().is_terminal() => {
            for row in rows(&text, *width) {
                write_error(&format!("{row}\n"));
            }
            EMPTY.store(false, Ordering::Relaxed);
        }
        _ => {
            let _ = error.print();
        }
    }
}

/// The end of the output: an empty line before the next prompt of the shell. The result is the exit
/// code: the exit code `code` of the work, or 2 when the work is good and a part of its output is
/// lost.
pub fn finish(code: u8) -> u8 {
    if pretty() {
        gap();
    }
    if code == 0 && LOST.load(Ordering::Relaxed) {
        2
    } else {
        code
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sc578_nothing_more_after_the_output_closed() {
        let closed = AtomicBool::new(false);
        assert!(while_open(&closed, || Ok(())).is_ok());
        assert!(while_open(&closed, || Err(ErrorKind::BrokenPipe.into())).is_err());

        let more = while_open(&closed, || panic!("a write after the output closed"));

        assert_eq!(more.unwrap_err().kind(), ErrorKind::BrokenPipe);
    }

    #[cfg(unix)]
    #[test]
    fn sc578_the_errors_of_a_reader_that_ended() {
        let device = File::open("/dev/null").unwrap();
        let file = File::open("Cargo.toml").unwrap();
        // EIO is 5 and ENOSPC, a full disk, is 28 on Linux and macOS.
        for (code, output, ended) in [
            (5, &device, true),
            (5, &file, false),
            (28, &device, false),
            (28, &file, false),
        ] {
            let error = Error::from_raw_os_error(code);
            assert_eq!(reader_ended(&error, output), ended, "{error}");
        }
        assert!(reader_ended(&ErrorKind::BrokenPipe.into(), &file));
    }
}
