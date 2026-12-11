//! `loopness model AGENT`: show or set the AI agent CLI, the model and the effort of an agent.

use crate::agentcli::files;
use crate::catalog;
use crate::config::{self, CONFIG_FILE, edit};
use anyhow::{Context, Result, bail};
use std::path::Path;

/// Show the runtime of `agent`. With a value, set it first: a pane gets it at its next start.
pub fn run(cwd: &Path, agent: &str, change: &edit::AgentChange) -> Result<()> {
    let root = config::require_root(cwd)?;
    let config = config::load(&root)?;
    let clis = catalog::clis()?;
    if crate::project::agent_folder(&root, &config, agent).is_none() {
        let mut names: Vec<&str> = config::AGENTS.to_vec();
        names.extend(config.services.iter().map(|service| service.name.as_str()));
        bail!("no agent `{agent}`. The agents: {}", names.join(", "));
    }
    let config = if change.cli.is_some() || change.model.is_some() || change.effort.is_some() {
        let cli_now = config.runtime(agent, &clis)?.cli;
        let mut document = edit::open(&root)?;
        edit::set_agent(&mut document, agent, change, &cli_now);
        let config = config::parse(&document.to_string(), &root.join(CONFIG_FILE))
            .context("the change makes the config not valid. The config did not change")?;
        edit::save(&root, &document)?;
        for path in files::install(&root, &config, &clis)? {
            println!("hook file: {path}");
        }
        config
    } else {
        config
    };
    let runtime = config.runtime(agent, &clis)?;
    let [cli, model, effort] = &runtime.sources;
    println!("agent: {agent}");
    println!("cli: {} ({cli})", runtime.cli);
    println!("model: {} ({model})", runtime.model);
    println!("effort: {} ({effort})", runtime.effort);
    Ok(())
}
