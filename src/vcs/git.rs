//! The git commands of loopness.

use crate::config::Service;
use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::{Command, Stdio};

/// Make `folder` a new git repository on the branch `branch` (`git init -b`, git 2.28 or newer;
/// checked with git 2.54.0).
pub fn init(git: &Path, folder: &Path, branch: &str) -> Result<()> {
    let output = Command::new(git)
        .arg("init")
        .arg("--quiet")
        .arg("-b")
        .arg(branch)
        .arg(folder)
        .stdin(Stdio::null())
        .output()
        .context("cannot start git")?;
    if !output.status.success() {
        bail!(
            "git init {} failed: {}",
            folder.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(())
}

/// The output of `git -C <folder> ARGS`, or None when git fails.
pub fn output(folder: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The number of uncommitted files in the folder of `service`, or None when git cannot read it. A
/// folder of a different service inside it does not count. In the folder `.`, `.loopness/` does
/// not count: the Architect writes its task bundles there. `--no-optional-locks`: the status does
/// not write the index, so it does not stop a git command of an agent.
pub fn uncommitted(root: &Path, services: &[Service], service: &Service) -> Option<usize> {
    let mut pathspec = vec![".".to_string()];
    let top = service.path == Path::new(".");
    if top {
        pathspec.push(":(exclude).loopness".to_string());
    }
    for other in services.iter().filter(|other| other.name != service.name) {
        let inside = if top {
            Some(other.path.as_path())
        } else {
            other.path.strip_prefix(&service.path).ok()
        };
        if let Some(inside) = inside.filter(|inside| !inside.as_os_str().is_empty()) {
            pathspec.push(format!(":(exclude){}", inside.display()));
        }
    }
    let mut args = vec!["--no-optional-locks", "status", "--porcelain", "--"];
    args.extend(pathspec.iter().map(String::as_str));
    let text = output(&root.join(&service.path), &args)?;
    Some(text.lines().filter(|line| !line.is_empty()).count())
}
