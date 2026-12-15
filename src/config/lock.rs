//! The lock file `.loopness/loopness.lock`: the hash of each file and block that the sync
//! installed. The update rule of `docs/ARCHITECTURE.md` reads it.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path};

/// The path of the lock file, relative to the project root.
pub const LOCK_FILE: &str = ".loopness/loopness.lock";

const HEADER: &str = "# loopness writes this file. Do not change it.\n";

/// The content of the lock file. The paths are relative to the project root, with `/`. Git keeps
/// the file, so it has no absolute path, and the entries are in path order.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lock {
    /// The version of loopness at the last sync.
    pub loopness: String,
    /// The SHA-256 of each installed file.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, String>,
    /// The SHA-256 of each installed block, by the path of its file.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub blocks: BTreeMap<String, String>,
}

impl Lock {
    /// Read the lock file of the project at `root`. With no lock file, the lock is empty.
    pub fn load(root: &Path) -> Result<Lock> {
        let path = root.join(LOCK_FILE);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Lock::default()),
            Err(error) => {
                return Err(error).with_context(|| format!("cannot read {}", path.display()));
            }
        };
        let lock: Lock = toml::from_str(&text)
            .with_context(|| format!("{} is not a valid lock file", path.display()))?;
        // Git keeps the lock file, so a clone can bring any path. The sync deletes the files of the
        // lock that the package removed: a path outside the project must not get to it.
        let outside = lock
            .files
            .keys()
            .chain(lock.blocks.keys())
            .find(|entry| !inside(entry));
        if let Some(entry) = outside {
            bail!(
                "{} has the path `{entry}`, which is not in the project. Each path must be relative, with no `..`.",
                path.display()
            );
        }
        Ok(lock)
    }

    /// Write the lock file of the project at `root`.
    pub fn save(&self, root: &Path) -> Result<()> {
        let path = root.join(LOCK_FILE);
        let text = toml::to_string(self).context("cannot write the lock file as TOML")?;
        // The lock is a file of the folder `.loopness`: it has a parent folder.
        let folder = path.parent().expect("the lock is in a folder");
        fs::create_dir_all(folder)
            .with_context(|| format!("cannot make the folder {}", folder.display()))?;
        fs::write(&path, format!("{HEADER}{text}"))
            .with_context(|| format!("cannot write {}", path.display()))
    }
}

/// True for a relative path with no `..`, `.` or root part.
fn inside(path: &str) -> bool {
    !path.is_empty()
        && Path::new(path)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}

/// The SHA-256 of `data`, in lower case hexadecimal.
pub fn hash(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .fold(String::with_capacity(64), |mut text, byte| {
            let _ = write!(text, "{byte:02x}");
            text
        })
}
