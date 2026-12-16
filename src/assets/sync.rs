//! The sync: install the managed files and blocks into a project, with the lock rules.
//!
//! The lock file holds the hash of each target at the last sync. The rules for a target:
//!
//! 1. The target is missing: add it.
//! 2. Nobody changed the target since the last sync: replace it with the new version.
//! 3. A person changed the target: keep it, until the decision of a person replaces it.
//! 4. The package removed the target: delete it, but only if nobody changed it.
//!
//! With no lock entry (the first sync), a target that is equal to the new version is adopted. A
//! different target counts as changed (rule 3).

use crate::assets::block;
use crate::config::lock::{Lock, hash};
use anyhow::{Context, Result};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The kind of a target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A full file: loopness writes each byte.
    File,
    /// A managed block in an instruction file (see [`block`]).
    Block,
}

/// A file or a block that the package installs.
#[derive(Debug, Clone)]
pub struct Managed {
    pub kind: Kind,
    /// The path of the target, relative to the project root, with `/`.
    pub path: String,
    /// The new text: the full file, or the text of the block.
    pub content: Vec<u8>,
}

/// What the sync does with a target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// The target is missing: write it.
    Add,
    /// The target is equal to the new version.
    Same,
    /// No lock entry, and the target is equal to the new version: only record its hash.
    Adopt,
    /// Nobody changed the target: write the new version.
    Update,
    /// A person changed the target. The decision of a person tells what to do.
    Changed,
    /// The package removed the target, and nobody changed it: delete it.
    Delete,
    /// The package removed the target, but a person changed it or it is missing: only remove its
    /// lock entry.
    Forget,
}

/// The decision for a changed target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Keep the text of the person.
    Keep,
    /// Write the new version.
    Replace,
}

/// 1 step of the sync.
#[derive(Debug, Clone)]
pub struct Step {
    pub action: Action,
    pub kind: Kind,
    /// The path of the target, relative to the project root, with `/`.
    pub path: String,
    /// The text of the target now: the file, or the block in it. None if it is missing.
    pub local: Option<Vec<u8>>,
    /// The new text. None for [`Action::Delete`] and [`Action::Forget`].
    pub new: Option<Vec<u8>>,
}

/// The steps that make the project equal to `managed`. The plan changes nothing.
pub fn plan(root: &Path, managed: &[Managed], lock: &Lock) -> Result<Vec<Step>> {
    let mut steps = Vec::new();
    for item in managed {
        steps.push(managed_step(root, item, lock)?);
    }
    for kind in [Kind::File, Kind::Block] {
        for (path, entry) in lock_entries(lock, kind) {
            if managed
                .iter()
                .any(|item| item.kind == kind && item.path == *path)
            {
                continue;
            }
            // A removed block stays in its file: the file is the file of the person.
            let local = match kind {
                Kind::File => local(root, kind, path)?,
                Kind::Block => None,
            };
            let action = match &local {
                Some(text) if hash(text) == *entry => Action::Delete,
                _ => Action::Forget,
            };
            steps.push(Step {
                action,
                kind,
                path: path.clone(),
                local,
                new: None,
            });
        }
    }
    Ok(steps)
}

/// The step of the managed target `item`. It compares the target in the project, the new version
/// and the lock entry to find the action.
fn managed_step(root: &Path, item: &Managed, lock: &Lock) -> Result<Step> {
    let new = content(item.kind, &item.content);
    let local = local(root, item.kind, &item.path)?;
    let entry = lock_entries(lock, item.kind).get(&item.path);
    let action = match &local {
        None => Action::Add,
        Some(text) if *text == new => match entry {
            Some(_) => Action::Same,
            None => Action::Adopt,
        },
        Some(text) if entry == Some(&hash(text)) => Action::Update,
        Some(_) => Action::Changed,
    };
    Ok(Step {
        action,
        kind: item.kind,
        path: item.path.clone(),
        local,
        new: Some(new),
    })
}

/// Do the steps, and record the result in `lock`. `decide` gives the decision for each changed
/// target. A kept target gets the hash of the new version in the lock. So it stays changed until a
/// person replaces it, or makes it equal to the new version.
pub fn apply(
    root: &Path,
    steps: &[Step],
    lock: &mut Lock,
    mut decide: impl FnMut(&Step) -> Decision,
) -> Result<()> {
    for step in steps {
        match step.action {
            Action::Add | Action::Update => write(root, step)?,
            Action::Changed if decide(step) == Decision::Replace => write(root, step)?,
            Action::Delete => delete(root, &step.path)?,
            _ => {}
        }
        let entries = lock_entries_mut(lock, step.kind);
        match &step.new {
            Some(new) => entries.insert(step.path.clone(), hash(new)),
            None => entries.remove(&step.path),
        };
    }
    lock.loopness = crate::VERSION.to_string();
    Ok(())
}

/// The text to compare and to hash: the file, or the block in its standard form.
fn content(kind: Kind, text: &[u8]) -> Vec<u8> {
    match kind {
        Kind::File => text.to_vec(),
        Kind::Block => block::normalize(&String::from_utf8_lossy(text)).into_bytes(),
    }
}

/// The text of the target now: the file, or the block in the file. None if it is missing.
fn local(root: &Path, kind: Kind, path: &str) -> Result<Option<Vec<u8>>> {
    let target = root.join(path);
    let bytes = match fs::read(&target) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(error).with_context(|| format!("cannot read {}", target.display()));
        }
    };
    Ok(match kind {
        Kind::File => Some(bytes),
        Kind::Block => {
            let text = String::from_utf8_lossy(&bytes);
            block::check(&text).with_context(|| {
                format!(
                    "{} has a managed block that is not complete",
                    target.display()
                )
            })?;
            block::get(&text).map(String::into_bytes)
        }
    })
}

fn write(root: &Path, step: &Step) -> Result<()> {
    let target = root.join(&step.path);
    let new = step.new.as_deref().unwrap_or_default();
    let bytes = match step.kind {
        Kind::File => new.to_vec(),
        Kind::Block => {
            let text = match fs::read(&target) {
                Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
                Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
                Err(error) => {
                    return Err(error).with_context(|| format!("cannot read {}", target.display()));
                }
            };
            block::put(&text, &String::from_utf8_lossy(new)).into_bytes()
        }
    };
    // The target is a file of the project: it has a parent folder.
    let folder = target.parent().expect("a file is in a folder");
    fs::create_dir_all(folder)
        .with_context(|| format!("cannot make the folder {}", folder.display()))?;
    fs::write(&target, bytes).with_context(|| format!("cannot write {}", target.display()))
}

/// Delete the file, then each parent folder that is empty, up to the project root.
fn delete(root: &Path, path: &str) -> Result<()> {
    let target = root.join(path);
    fs::remove_file(&target).with_context(|| format!("cannot delete {}", target.display()))?;
    let mut folder: Option<PathBuf> = target.parent().map(Path::to_path_buf);
    while let Some(current) = folder {
        if current == root || fs::remove_dir(&current).is_err() {
            break;
        }
        folder = current.parent().map(Path::to_path_buf);
    }
    Ok(())
}

fn lock_entries(lock: &Lock, kind: Kind) -> &std::collections::BTreeMap<String, String> {
    match kind {
        Kind::File => &lock.files,
        Kind::Block => &lock.blocks,
    }
}

fn lock_entries_mut(
    lock: &mut Lock,
    kind: Kind,
) -> &mut std::collections::BTreeMap<String, String> {
    match kind {
        Kind::File => &mut lock.files,
        Kind::Block => &mut lock.blocks,
    }
}
