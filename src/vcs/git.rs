//! The git commands of loopness.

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
