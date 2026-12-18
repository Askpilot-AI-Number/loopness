//! `loopness model AGENT`: show or set the AI agent CLI, the model and the effort of an agent.

use crate::agentcli::files;
use crate::catalog::{self, Clis};
use crate::config::{self, CONFIG_FILE, Config, edit};
use crate::output::field;
use anyhow::{Context, Result, bail};
use std::path::Path;

/// Show the runtime of `agent`. With a value, set it first: a pane gets it at its next start.
pub fn run(cwd: &Path, agent: &str, change: &edit::AgentChange) -> Result<()> {
    let root = config::require_root(cwd)?;
    let config = config::load(&root)?;
    let clis = catalog::clis()?;
    if crate::project::agent_folder(&root, &config, agent).is_none() && !config::is_part_key(agent)
    {
        let mut names: Vec<String> = config::AGENTS.iter().map(|name| name.to_string()).collect();
        names.extend(config.services.iter().map(|service| service.name.clone()));
        names.extend(
            config::REVIEW_PARTS
                .iter()
                .map(|part| format!("{}{part}", config::PART_KEY)),
        );
        bail!("no agent `{agent}`. The agents: {}", names.join(", "));
    }
    let config = if change.cli.is_some() || change.model.is_some() || change.effort.is_some() {
        let (config, hook_files) = set(&root, &config, &clis, agent, change)?;
        for path in hook_files {
            field("cli file", &path);
        }
        config
    } else {
        config
    };
    let runtime = config.runtime(agent, &clis)?;
    let [cli, model, effort] = &runtime.sources;
    field("agent", agent);
    field("cli", &format!("{} ({cli})", runtime.cli));
    field("model", &format!("{} ({model})", runtime.model));
    field("effort", &format!("{} ({effort})", runtime.effort));
    Ok(())
}

/// Set the CLI, the model or the effort of `agent` in the config of the project at `root`, and
/// write the hook files of the CLIs. The result: the new config, and each hook file that changed.
/// A change that makes the config not valid changes nothing.
pub fn set(
    root: &Path,
    config: &Config,
    clis: &Clis,
    agent: &str,
    change: &edit::AgentChange,
) -> Result<(Config, Vec<String>)> {
    let cli_now = config.runtime(agent, clis)?.cli;
    let mut document = edit::open(root)?;
    edit::set_agent(&mut document, agent, change, &cli_now);
    commit(root, &document, clis)
}

/// Check the changed config `document`, save it, and write the hook files of the CLIs. A document
/// that is not a valid config changes nothing. The result: the new config, and each hook file
/// that changed.
pub fn commit(
    root: &Path,
    document: &toml_edit::DocumentMut,
    clis: &Clis,
) -> Result<(Config, Vec<String>)> {
    let config = config::parse(&document.to_string(), &root.join(CONFIG_FILE))
        .context("the change makes the config not valid. The config did not change")?;
    edit::save(root, document)?;
    let hook_files = files::install_all(root, &config, clis)?;
    Ok((config, hook_files))
}
