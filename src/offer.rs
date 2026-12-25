//! The update offer at the start of a session (`docs/scenarios/release.md`, SC517 to SC524): a newer
//! version of loopness, and a question before the session starts.

use crate::board::version::{self, INSTALLED};
use crate::{output, say, selfupdate};
use anyhow::{Context, Result};
use std::io::IsTerminal;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

/// The longest time of the check: a start with no network does not wait for long.
const LIMIT: Duration = Duration::from_secs(3);
/// The mark of the new start after an update: its process ID. The panes of the session get the
/// variable from the tmux server, but a loopness in a pane has a different process ID.
const ENV_RESTARTED: &str = "LOOPNESS_RESTARTED";

/// Offer a newer version to the person in the terminal, before the session starts. After an update,
/// the new program takes the place of this process. False: the person does not start the session.
pub fn run() -> bool {
    if !can_ask() {
        return true;
    }
    let Some((newer, program)) = version::check(LIMIT).zip(selfupdate::program().ok()) else {
        return true;
    };
    say!("loopness v{newer} is available. The installed version is v{INSTALLED}.");
    if let Some(text) = selfupdate::managed(&program) {
        say!("{text}");
        let answer = ask(&format!("Start the session with v{INSTALLED}? [Y/n]"));
        return !["n", "no"].contains(&answer.as_str());
    }
    if ["y", "yes"].contains(&ask("Update now? [y/N]").as_str())
        && let Err(error) = update(&program, &newer)
    {
        output::result("fail", &format!("{error:#}"));
        ask(&format!(
            "Press Enter to start the session with v{INSTALLED}."
        ));
    }
    true
}

/// True when a person can answer, and this process is not the new start after an update.
fn can_ask() -> bool {
    let id = std::process::id().to_string();
    std::env::var(ENV_RESTARTED).as_ref() != Ok(&id)
        && std::io::stdin().is_terminal()
        && std::io::stdout().is_terminal()
}

/// The answer of the person to `question`, in lower case. An input that ends gives an empty answer,
/// as Enter does.
fn ask(question: &str) -> String {
    output::prompt(question);
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
    line.trim().to_lowercase()
}

/// Install the version `newer` in the folder of `program`, and start the program of that folder with
/// the arguments of this process. It returns only with an error.
fn update(program: &Path, newer: &str) -> Result<()> {
    let folder = program
        .parent()
        .context("the loopness program has no folder")?;
    selfupdate::install(&version::repository(), newer, folder)?;
    let program = folder.join("loopness");
    #[cfg(coverage)]
    let _saved = crate::coverage::save();
    let error = Command::new(&program)
        .args(std::env::args_os().skip(1))
        .env(ENV_RESTARTED, std::process::id().to_string())
        .exec();
    Err(error).with_context(|| format!("cannot start {}", program.display()))
}
