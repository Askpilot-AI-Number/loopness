//! The data catalogs in `assets/catalog/`: the AI agent CLIs, the tools and the languages.
//!
//! A fact about a CLI, a tool or a language is data in these files, not code.

use anyhow::{Context, Result};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;

/// A program that loopness looks for on the `PATH`: a tool or an AI agent CLI.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Program {
    pub key: String,
    pub label: String,
    pub program: String,
    pub version_args: Vec<String>,
    /// Only the tools have it. An AI agent CLI is optional, but loopness needs 1 of them.
    #[serde(default)]
    pub need: Need,
    pub url: String,
    /// The install command for each package manager key, and `script` for an installer that works
    /// on macOS and Linux.
    #[serde(default)]
    pub install: BTreeMap<String, String>,
    pub ready: Option<Ready>,
}

/// Does loopness work with no such tool?
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Need {
    Required,
    #[default]
    Optional,
}

/// A command that tells if a tool can do its work now, for example if its server runs.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ready {
    pub args: Vec<String>,
    /// The text when the exit code is 0.
    pub ok: String,
    /// The text when the exit code is not 0.
    pub fail: String,
}

/// A package manager.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manager {
    pub key: String,
    pub program: String,
}

/// `tools.toml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tools {
    pub docker: Docker,
    /// In the order of the search.
    pub managers: Vec<Manager>,
    pub tools: Vec<Program>,
}

/// The files that tell that a service folder uses Docker.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Docker {
    pub compose_files: Vec<String>,
    pub dockerfiles: Vec<String>,
}

/// `clis.toml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clis {
    pub clis: Vec<Program>,
}

/// `languages.toml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Languages {
    pub languages: Vec<Language>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Language {
    pub key: String,
    pub label: String,
    /// In lower case, with no dot.
    pub extensions: Vec<String>,
}

/// The tools catalog.
pub fn tools() -> Result<Tools> {
    load("catalog/tools.toml")
}

/// The AI agent CLI catalog.
pub fn clis() -> Result<Clis> {
    load("catalog/clis.toml")
}

/// The language catalog.
pub fn languages() -> Result<Languages> {
    load("catalog/languages.toml")
}

fn load<T: DeserializeOwned>(path: &str) -> Result<T> {
    let bytes =
        crate::assets::get(path).with_context(|| format!("the binary has no asset {path}"))?;
    let text =
        std::str::from_utf8(bytes).with_context(|| format!("the asset {path} is not UTF-8"))?;
    toml::from_str(text).with_context(|| format!("the asset {path} is not valid"))
}
