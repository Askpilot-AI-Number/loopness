//! Find a program on the `PATH`, and read its version.

use crate::catalog::{Manager, Program, Ready};
use std::env;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A program that is on the `PATH`.
#[derive(Debug, Clone)]
pub struct Found {
    pub path: PathBuf,
    /// None if the output of the version command has no version.
    pub version: Option<String>,
}

/// The path of the program `name` in the first folder of the `PATH` that has it.
pub fn find(name: &str) -> Option<PathBuf> {
    let folders = env::var_os("PATH")?;
    env::split_paths(&folders).find_map(|folder| executable(&folder.join(name)))
}

#[cfg(unix)]
fn executable(path: &Path) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let metadata = path.metadata().ok()?;
    (metadata.is_file() && metadata.permissions().mode() & 0o111 != 0).then(|| path.to_path_buf())
}

#[cfg(windows)]
fn executable(path: &Path) -> Option<PathBuf> {
    // On Windows, a program has 1 of the extensions of PATHEXT, for example `.EXE`.
    let extensions = env::var("PATHEXT").unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".to_string());
    extensions
        .split(';')
        .filter(|ext| !ext.is_empty())
        .find_map(|ext| {
            let mut name = path.as_os_str().to_os_string();
            name.push(ext);
            let candidate = PathBuf::from(name);
            candidate.is_file().then_some(candidate)
        })
}

/// Run the program at `path` with `args`. The program gets no input, so it cannot wait for a person.
/// None if the program does not start.
pub fn run<S: AsRef<OsStr>>(path: &Path, args: &[S]) -> Option<Output> {
    Command::new(path)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .ok()
}

/// Find `program` on the `PATH`, and read its version.
pub fn probe(program: &Program) -> Option<Found> {
    let path = find(&program.program)?;
    let version = run(&path, &program.version_args).and_then(|output| {
        version_in(&String::from_utf8_lossy(&output.stdout))
            .or_else(|| version_in(&String::from_utf8_lossy(&output.stderr)))
    });
    Some(Found { path, version })
}

/// True if the ready command of a tool gives the exit code 0.
pub fn ready(path: &Path, ready: &Ready) -> bool {
    run(path, &ready.args).is_some_and(|output| output.status.success())
}

/// The first word of the first line that starts with a digit and has a dot: `2.54.0` in
/// `git version 2.54.0 (Apple Git-157)`, `3.7c` in `tmux 3.7c`, `29.8.0` in
/// `Docker version 29.8.0, build 88096ef`.
pub fn version_in(text: &str) -> Option<String> {
    text.lines()
        .next()?
        .split(|c: char| c.is_whitespace() || c == '(' || c == ',')
        .find(|word| word.starts_with(|c: char| c.is_ascii_digit()) && word.contains('.'))
        .map(str::to_string)
}

/// True when the version `have` (for example `3.7c`) is `want` (for example `3.2`) or newer. The
/// numbers count, and a letter after them does not. The version is the first number of the text:
/// a tmux built from its git source gives `next-3.9`. A text with no number is a version that
/// loopness cannot compare, and it passes.
pub fn version_at_least(have: &str, want: &str) -> bool {
    let Some(start) = have.find(|c: char| c.is_ascii_digit()) else {
        return true;
    };
    let have = &have[start..];
    let numbers = |text: &str| -> Vec<u32> {
        text.split('.')
            .map(|part| {
                part.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
                    .parse()
                    .unwrap_or(0)
            })
            .collect()
    };
    numbers(have) >= numbers(want)
}

/// The install command of `program`: the command of the first manager in `managers` that has
/// it, else the installer script. None if the catalog has neither.
pub fn install_command<'a>(program: &'a Program, managers: &[&Manager]) -> Option<&'a str> {
    managers
        .iter()
        .find_map(|manager| program.install.get(&manager.key))
        .or_else(|| program.install.get("script"))
        .map(String::as_str)
}

/// How a person installs `program`: its install command, else its install page.
pub fn install_hint(program: &Program, managers: &[&Manager]) -> String {
    match install_command(program, managers) {
        Some(command) => format!("Install command: {command}"),
        None => format!("Install page: {}", program.url),
    }
}
