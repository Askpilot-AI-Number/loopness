//! A lock between the commands of a project: a file that only 1 command at a time can make.

use anyhow::{Context, Result, bail};
use std::fs::{self, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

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
            match OpenOptions::new().write(true).create_new(true).open(path) {
                Ok(_) => return Ok(LockFile(path.to_path_buf())),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                    let age = fs::metadata(path)
                        .and_then(|meta| meta.modified())
                        .ok()
                        .and_then(|time| time.elapsed().ok());
                    if age.is_some_and(|age| age > stale) {
                        let _ = fs::remove_file(path);
                        continue;
                    }
                    if start.elapsed() > wait {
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
