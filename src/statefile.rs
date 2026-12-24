//! The writes of the state files (`docs/scenarios/state.md`): replace, append and lock. Each write of a
//! state file goes through this module, because it never follows a symbolic link at the file: a cloned
//! repository can have a link there to a file of the person. SC611 finds a write around it.

use crate::messaging::log;
use anyhow::{Context, Result, bail};
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Component, Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

/// Make `path` a file of loopness: when it is a symbolic link, the link goes, and the loop log gets 1
/// line. The target does not change. Each write of this module does it first. A caller that reads a
/// file, changes it and writes it does it before the read: else the new file has the text of the target.
pub fn own(path: &Path) -> Result<()> {
    // On Windows, the behavior does not change.
    if cfg!(unix) && path.is_symlink() && remove_link(path)? {
        tell(path);
    }
    Ok(())
}

/// Remove the symbolic link `path`. False when a different command removed it first.
fn remove_link(path: &Path) -> Result<bool> {
    // 2 commands can find the same link. With the lock of the folder, the second one looks again, and it
    // does not remove the new file of the first one.
    let folder = path.parent().context("a state file is in a folder")?;
    let folder = File::open(folder).with_context(|| format!("cannot read {}", folder.display()))?;
    let _ = folder.lock();
    let link = path.is_symlink();
    if link {
        fs::remove_file(path)
            .with_context(|| format!("cannot remove the symbolic link {}", path.display()))?;
    }
    Ok(link)
}

/// Write the line about the removed link `path` into the loop log: the log of its state folder, or the
/// log of the main session for a file of a review folder. A file outside `.loopness` has no loop log.
fn tell(path: &Path) {
    let path = &full(path);
    let mut folders = path.ancestors().skip(1);
    let Some(home) = folders.find(|folder| folder.ends_with(".loopness")) else {
        return;
    };
    let state = match path.parent() {
        Some(folder) if folder.ends_with("state") => folder.to_path_buf(),
        _ => home.join("state"),
    };
    let name = path.strip_prefix(home).unwrap_or(path);
    log::write(
        &state,
        &format!(
            "removed a symbolic link: `.loopness/{}` is a file of loopness",
            name.display()
        ),
    );
}

/// The full path of `path`, with no `..`: `gate --out` can give a relative path. It keeps the links of the
/// folders: the real path of a linked state folder has no `.loopness`.
fn full(path: &Path) -> PathBuf {
    let mut full = PathBuf::new();
    // No current folder: the path is empty, and it gives no line.
    for part in std::path::absolute(path).unwrap_or_default().components() {
        match part {
            Component::ParentDir => drop(full.pop()),
            part => full.push(part),
        }
    }
    full
}

/// `options` for a file that is not a symbolic link: the open of a link gives an error.
fn no_link(options: &mut OpenOptions) -> &mut OpenOptions {
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(options, libc::O_NOFOLLOW);
    options
}

/// Give the file `path` the text `text`, with a temporary file and a rename: a reader never gets a part
/// of a file. Its folder exists. 2 threads do not replace the same file at the same time: they have the
/// same temporary file.
pub fn replace(path: &Path, text: impl AsRef<[u8]>) -> Result<()> {
    own(path)?;
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let temporary = path.with_file_name(format!(".{name}-{}.tmp", std::process::id()));
    // The file of a process that stopped, or a link: a person can guess the name. `create_new` then
    // opens only a new file.
    let _ = fs::remove_file(&temporary);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .and_then(|mut file| file.write_all(text.as_ref()))
        .and_then(|()| fs::rename(&temporary, path))
        .with_context(|| format!("cannot write {}", path.display()))
}

/// Add `text` to the end of the file `path`. Its folder exists. 1 write in append mode: 2 commands at the
/// same time do not mix their lines.
pub fn append(path: &Path, text: &str) -> Result<()> {
    own(path)?;
    no_link(OpenOptions::new().create(true).append(true))
        .open(path)
        .and_then(|mut file| file.write_all(text.as_bytes()))
        .with_context(|| format!("cannot write {}", path.display()))
}

/// Open the file `path` for a lock of the system: the system releases the lock when its process ends.
pub fn open_lock(path: &Path) -> Result<File> {
    own(path)?;
    no_link(OpenOptions::new().create(true).write(true).truncate(false))
        .open(path)
        .with_context(|| format!("cannot make {}", path.display()))
}

/// The lock. Its file goes when the value goes.
pub struct LockFile(PathBuf);

impl LockFile {
    /// Make the lock file `path`. Wait up to `wait` while a different command has it. A lock
    /// older than `stale` is from a command that stopped: it goes. `what` names the work of the
    /// other command in the error.
    pub fn take(path: &Path, wait: Duration, stale: Duration, what: &str) -> Result<LockFile> {
        // Each caller gives a file of a state folder: it has a parent folder.
        let folder = path.parent().expect("a lock is in a folder");
        fs::create_dir_all(folder)
            .with_context(|| format!("cannot make the folder {}", folder.display()))?;
        let start = Instant::now();
        loop {
            // A symbolic link is not the lock of a different command.
            own(path)?;
            match OpenOptions::new().write(true).create_new(true).open(path) {
                Ok(_) => return Ok(LockFile(path.to_path_buf())),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                    let age = fs::metadata(path)
                        .and_then(|meta| meta.modified())
                        .ok()
                        .and_then(|time| time.elapsed().ok());
                    if age.is_some_and(|age| stale.checked_sub(age).is_none()) {
                        let _ = fs::remove_file(path);
                        continue;
                    }
                    if wait.checked_sub(start.elapsed()).is_none() {
                        bail!("{what} takes too long: the lock {} stays", path.display());
                    }
                    sleep(Duration::from_millis(20));
                }
                Err(error) => {
                    return Err(error).with_context(|| format!("cannot make {}", path.display()));
                }
            }
        }
    }
}

impl Drop for LockFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// A link that comes after the look of `own`: the open does not follow it.
    #[test]
    fn sc608_the_open_of_a_link() {
        let folder = tempfile::TempDir::new().unwrap();
        let (target, link) = (folder.path().join("target"), folder.path().join("link"));
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let open = |path: &Path| no_link(OpenOptions::new().create(true).append(true)).open(path);

        assert!(open(&link).is_err());
        assert!(!target.exists());
        assert!(open(&target).is_ok());
    }
}
