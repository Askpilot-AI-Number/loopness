//! The project registry: the name and the root folder of each project on this computer
//! (decision D6). `loopness init` writes it, and `loopness projects` shows it.

use crate::config::CONFIG_FILE;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const HEADER: &str = "# loopness writes this file: the projects on this computer.\n";

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registry {
    #[serde(default)]
    pub projects: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub name: String,
    /// The absolute path of the project root.
    pub root: PathBuf,
}

/// The home folder of the person.
pub fn home() -> Option<PathBuf> {
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

/// The path of the registry: `$XDG_CONFIG_HOME/loopness/projects.toml`, else
/// `~/.config/loopness/projects.toml`.
pub fn path() -> Result<PathBuf> {
    let base = match env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
        Some(folder) => PathBuf::from(folder),
        None => home().context("no home folder: set HOME")?.join(".config"),
    };
    Ok(base.join("loopness").join("projects.toml"))
}

/// The folder of the kept model lists: `model-lists` in the folder of the registry.
pub fn model_lists() -> Result<PathBuf> {
    Ok(path()?.with_file_name("model-lists"))
}

/// The folder of the places of the gates (`src/review/queue.rs`): `gates` in the folder of the registry.
pub fn gates() -> Result<PathBuf> {
    Ok(path()?.with_file_name("gates"))
}

impl Registry {
    /// Read the registry at `path`. With no file, the registry is empty.
    pub fn load(path: &Path) -> Result<Registry> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Registry::default()),
            Err(error) => {
                return Err(error).with_context(|| format!("cannot read {}", path.display()));
            }
        };
        toml::from_str(&text).with_context(|| format!("{} is not a valid registry", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let text = toml::to_string(self).context("cannot write the registry as TOML")?;
        // The only caller, `init`, gives the path from `path()`: a file in the folder `loopness`.
        let folder = path.parent().expect("the registry is in a folder");
        fs::create_dir_all(folder)
            .with_context(|| format!("cannot make the folder {}", folder.display()))?;
        fs::write(path, format!("{HEADER}{text}"))
            .with_context(|| format!("cannot write {}", path.display()))
    }

    /// An error if `name` belongs to a project at a different root that still has its config. A
    /// root with no config gives its name free.
    pub fn check(&self, name: &str, root: &Path) -> Result<()> {
        for entry in &self.projects {
            if entry.name == name && entry.root != root && entry.root.join(CONFIG_FILE).is_file() {
                bail!(
                    "the name `{name}` belongs to the project at {}. Give a different project name.",
                    entry.root.display()
                );
            }
        }
        Ok(())
    }

    /// Record the project `name` at `root`. The old entries of the name and of the root go.
    pub fn register(&mut self, name: &str, root: &Path) -> Result<()> {
        self.check(name, root)?;
        self.projects
            .retain(|entry| entry.name != name && entry.root != root);
        self.projects.push(Entry {
            name: name.to_string(),
            root: root.to_path_buf(),
        });
        Ok(())
    }
}
