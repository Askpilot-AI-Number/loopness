//! The AI agent CLIs: their start command, their hooks, their status line, their screen and their
//! hook files. The facts of each CLI are data in `assets/catalog/clis.toml` (rule 9). This module
//! has code only for what data cannot describe.

pub mod files;
pub mod hook;
pub mod label;
pub mod model;
pub mod screen;
pub mod start;
pub mod statusline;

/// The pane options that the launcher sets: the name of the agent, the key of its CLI, and the
/// title of the pane (`<agent> · <CLI label>`).
pub const AGENT: &str = "@loopness-agent";
pub const CLI: &str = "@loopness-cli";
pub const TITLE: &str = "@loopness-title";

/// The pane options of an agent pane (design rule 3).
pub const STATE: &str = "@loopness-state";
pub const PROMPTS: &str = "@loopness-prompts";
pub const WAITING: &str = "@loopness-waiting";
pub const MODEL: &str = "@loopness-model";

/// The environment variables of an agent pane: the key of its CLI, and the name of its agent.
pub const ENV_CLI: &str = "LOOPNESS_CLI";
pub const ENV_AGENT: &str = "LOOPNESS_AGENT";

/// The hook command of loopness for the CLI `key`. It has no absolute path: an installed file has
/// none (rule 10).
pub fn hook_command(key: &str) -> String {
    format!("loopness hook {key}")
}

/// The status line command of loopness for the CLI `key`.
pub fn statusline_command(key: &str) -> String {
    format!("loopness statusline {key}")
}
