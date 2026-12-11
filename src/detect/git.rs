//! The git user, and the languages of a git folder (decision D10).

use crate::catalog::{Language, Languages};
use crate::detect::program::run;
use anyhow::{Result, bail};
use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::Path;

/// The git user of the current folder. None for a value that the git config does not have.
#[derive(Debug, Clone)]
pub struct User {
    pub name: Option<String>,
    pub email: Option<String>,
}

/// The git user, from `git config`.
pub fn user(git: &Path) -> User {
    let value = |key: &str| {
        run(git, &["config", "--get", key])
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
            .filter(|value| !value.is_empty())
    };
    User {
        name: value("user.name"),
        email: value("user.email"),
    }
}

/// The languages of the files that git tracks in `folder`, with the number of files of each. The
/// language with the most files is first. For the same number, the catalog order wins. A file with an
/// extension that the catalog does not have does not count.
pub fn languages<'a>(
    git: &Path,
    folder: &Path,
    catalog: &'a Languages,
) -> Result<Vec<(&'a Language, usize)>> {
    let args = [
        OsStr::new("-C"),
        folder.as_os_str(),
        OsStr::new("ls-files"),
        OsStr::new("-z"),
    ];
    let Some(output) = run(git, &args) else {
        bail!("cannot start git");
    };
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        bail!(
            "{}",
            error.lines().next().unwrap_or("git ls-files failed").trim()
        );
    }
    let mut by_extension = HashMap::new();
    for (index, language) in catalog.languages.iter().enumerate() {
        for extension in &language.extensions {
            by_extension.insert(extension.as_str(), index);
        }
    }
    let mut counts = vec![0usize; catalog.languages.len()];
    for path in output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
    {
        let path = String::from_utf8_lossy(path);
        let name = path.rsplit('/').next().unwrap_or(&path);
        // A name that starts with its only dot, for example `.bashrc`, has no extension.
        let Some((stem, extension)) = name.rsplit_once('.') else {
            continue;
        };
        if stem.is_empty() {
            continue;
        }
        if let Some(index) = by_extension.get(extension.to_ascii_lowercase().as_str()) {
            counts[*index] += 1;
        }
    }
    let mut found: Vec<_> = catalog
        .languages
        .iter()
        .zip(counts)
        .filter(|(_, count)| *count > 0)
        .collect();
    // A stable sort keeps the catalog order for the same number of files.
    found.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    Ok(found)
}
