//! The project config `.loopness/loopness.toml`.
//!
//! The project root is the folder that holds `.loopness/`. This version reads only the keys of
//! session S1: the project name and the services. Each later session adds its keys.

pub mod lock;

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};

/// The path of the config, relative to the project root.
pub const CONFIG_FILE: &str = ".loopness/loopness.toml";

/// The newest format of the config that this version can read.
pub const SCHEMA: i64 = 1;

/// The project config.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// The format of the file. A newer loopness can write a higher number.
    pub schema: i64,
    pub project: Project,
    /// The services, in the order of the file.
    #[serde(default)]
    pub services: Vec<Service>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub name: String,
}

/// A folder with code that 1 service agent works in.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Service {
    pub name: String,
    /// The folder of the service, relative to the project root.
    pub path: PathBuf,
}

/// The project root: the first folder from `start` upward that has `.loopness/loopness.toml`.
pub fn find_root(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|folder| folder.join(CONFIG_FILE).is_file())
        .map(Path::to_path_buf)
}

/// Read the config of the project at `root`.
pub fn load(root: &Path) -> Result<Config> {
    let path = root.join(CONFIG_FILE);
    let text =
        fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
    // Read the schema first: a config of a newer loopness can have keys that this version does
    // not know, and then the person must update loopness.
    let table: toml::Table = text
        .parse()
        .with_context(|| format!("{} is not valid TOML", path.display()))?;
    if let Some(schema) = table.get("schema").and_then(toml::Value::as_integer) {
        if schema > SCHEMA {
            bail!(
                "{} has the schema {schema}, and this loopness reads the schema {SCHEMA} or lower. Update loopness.",
                path.display()
            );
        }
    }
    toml::from_str(&text)
        .with_context(|| format!("{} is not a valid loopness config", path.display()))
}
