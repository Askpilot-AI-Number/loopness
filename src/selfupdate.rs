//! `loopness self-update`: install the newest release with the installer of that release
//! (`docs/scenarios/release.md`). The newest version comes from the tags of the repository of the
//! releases, as for the version check of the board.

use crate::board::version;
use crate::output::{end, result};
use crate::process;
use crate::say;
use anyhow::{Context, Result, bail};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// The file name of the shell installer of `dist` in a release.
const INSTALLER: &str = "loopness-installer.sh";

/// Run `loopness self-update`. The result is the exit code.
pub fn run() -> Result<u8> {
    let program = program()?;
    if let Some(text) = managed(&program) {
        result("note", &text);
        return Ok(0);
    }
    let repository = version::repository();
    let Some(latest) = version::latest(&repository, version::TIMEOUT) else {
        bail!(
            "cannot read the version tags of {repository}. Check the network, or the repository in {}",
            version::ENV_RELEASES
        );
    };
    let Some(newer) = version::newer(version::INSTALLED, &latest) else {
        result(
            "ok",
            &format!("loopness {} is the newest version.", version::INSTALLED),
        );
        return Ok(0);
    };
    let folder = program
        .parent()
        .context("the loopness program has no folder")?;
    install(&repository, &newer, folder)?;
    Ok(0)
}

/// The path of the program that runs, with no link in it.
pub(crate) fn program() -> Result<PathBuf> {
    let program = std::env::current_exe().context("cannot find the loopness program")?;
    Ok(std::fs::canonicalize(&program).unwrap_or(program))
}

/// The text for a program of Homebrew or of cargo: where it came from, and the command that updates
/// it. None: `install` can update the program.
pub(crate) fn managed(program: &Path) -> Option<String> {
    manager(program).map(|text| format!("loopness {} came from {text}", version::INSTALLED))
}

/// Where the program `program` came from, and how to update it: Homebrew or cargo. None: the program
/// came from the installer of a release, or from a different place.
fn manager(program: &Path) -> Option<String> {
    // Homebrew 7.0.17 keeps a program in `<prefix>/Cellar/<name>/<version>/bin/`, and the link
    // in `<prefix>/bin` goes there.
    if program.to_string_lossy().contains("/Cellar/loopness/") {
        return Some("Homebrew. Run `brew upgrade loopness` to update it.".to_string());
    }
    let home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".cargo")))?;
    let home = std::fs::canonicalize(&home).unwrap_or(home);
    if program.parent() != Some(home.join("bin").as_path()) {
        return None;
    }
    // A line of `.crates.toml` of cargo 1.99.1: `"loopness 0.1.0 (<source>)" = ["loopness"]`. The
    // source of a build of a folder is `path+file://<folder>`.
    let text = std::fs::read_to_string(home.join(".crates.toml")).ok()?;
    let entry = text.lines().find(|line| line.starts_with("\"loopness "))?;
    match entry.split_once("(path+file://") {
        Some((_, rest)) => {
            let folder = rest.split(')').next().unwrap_or(rest);
            Some(format!(
                "a build of the source in {folder}. Run `git pull` and `cargo install --locked --path .` in that folder to update it."
            ))
        }
        None => Some("cargo. Run `cargo install --locked loopness` to update it.".to_string()),
    }
}

/// Download the installer of the release `version` with `curl`, and run it with `sh`. The installer
/// replaces the program in `folder`, and it does not change the shell profiles again.
pub(crate) fn install(repository: &str, version: &str, folder: &Path) -> Result<()> {
    let url = format!(
        "{}/releases/download/v{version}/{INSTALLER}",
        download_base(repository)
    );
    say!(
        "loopness {} → {version}: the installer of v{version} runs.",
        version::INSTALLED
    );
    // The installer goes to `sh` on its input, not through a file: an other user of the computer
    // cannot change a file between the download and the run (the review of S12a).
    let mut curl = Command::new("curl");
    curl.args(["--proto", "=https,file", "-fsSL"])
        .arg(&url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped());
    let download = process::start(&mut curl)
        .and_then(Child::wait_with_output)
        .context("cannot run curl")?;
    if !download.status.success() {
        bail!("curl cannot download {url}");
    }
    let mut sh = Command::new("sh");
    sh.arg("-s")
        .env("LOOPNESS_INSTALL_DIR", folder)
        .env("LOOPNESS_NO_MODIFY_PATH", "1")
        .stdin(Stdio::piped());
    let mut child = process::start(&mut sh).context("cannot run sh")?;
    child
        .stdin
        .take()
        .expect("the input of sh is piped")
        .write_all(&download.stdout)
        .context("cannot give the installer to sh")?;
    let status = child.wait().context("cannot run sh")?;
    if !status.success() {
        bail!("the installer of v{version} failed ({status})");
    }
    end(
        "ok",
        &format!(
            "The installer of v{version} is done: {}.",
            folder.join("loopness").display()
        ),
    );
    Ok(())
}

/// The base URL of the downloads of `repository`: a URL with no `.git` at its end, or a `file://`
/// URL for a local folder.
fn download_base(repository: &str) -> String {
    let base = repository.trim_end_matches('/');
    let base = base.strip_suffix(".git").unwrap_or(base);
    if base.contains("://") {
        base.to_string()
    } else {
        let path = std::fs::canonicalize(base).unwrap_or_else(|_| PathBuf::from(base));
        format!("file://{}", path.display())
    }
}
