//! The command line of loopness.

use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

/// The arguments of the `loopness` command.
///
/// Each session of `docs/ROADMAP.md` adds its commands here.
#[derive(Debug, Parser)]
#[command(
    name = "loopness",
    // The usage line shows this name on each system. With no `bin_name`, clap reads the name of
    // the program file, which is `loopness.exe` on Windows (clap 4.6.10).
    bin_name = "loopness",
    version,
    // The flags of the session go only with no command.
    args_conflicts_with_subcommands = true,
    about = "Run a plan, build and review loop of AI coding agents in tmux.",
    long_about = "loopness runs a plan, build and review loop of AI coding agents in tmux.\n\n\
                  With no command, loopness starts the session of the project, or attaches to it.\n\
                  See the roadmap:\n\
                  https://github.com/Askpilot-AI-Number/loopness/blob/main/docs/ROADMAP.md"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
    /// The project of the registry, for a start in a folder of a different project.
    #[arg(long, value_name = "NAME")]
    pub project: Option<String>,
    /// Make the session, and do not attach to it.
    #[arg(long)]
    pub no_attach: bool,
    /// Stop the session of the project.
    #[arg(long)]
    pub stop: bool,
}

/// The commands of loopness.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Check the system, the tools, the AI agent CLIs and the project. It changes nothing.
    Doctor,
    /// Make or change the project in the current folder: the folder that holds your repositories.
    Init {
        /// A TOML file with the answers: no questions.
        #[arg(long, value_name = "FILE")]
        answers: Option<PathBuf>,
        /// Show the plan, and change nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Bring the managed files of this loopness version into the project.
    Update {
        /// Show the steps, and change nothing.
        #[arg(long)]
        dry_run: bool,
        /// The decision for a managed file that you changed, with no question.
        #[arg(long, value_enum)]
        on_conflict: Option<OnConflict>,
    },
    /// Show the difference between each managed file that you changed and its managed version.
    Diff,
    /// List the projects on this computer.
    Projects,
    /// Add, list or remove the services of the project.
    Service {
        #[command(subcommand)]
        action: ServiceAction,
    },
    /// Show the facts of the project: the agents read them.
    Info,
    /// Show or set the AI agent CLI, the model and the effort of an agent. A pane gets a new value at
    /// its next start.
    Model {
        /// The name of the agent: architect, codereview or a service.
        agent: String,
        /// The key of the CLI. A different CLI removes the own model and effort that you do not give.
        #[arg(long)]
        cli: Option<String>,
        /// The model.
        #[arg(long)]
        model: Option<String>,
        /// The effort.
        #[arg(long)]
        effort: Option<String>,
    },
    /// Show the folder of an agent: architect, codereview or a service.
    Where {
        /// The name of the agent.
        agent: String,
    },
    /// Open, close or list the panes of the agents in the session.
    Pane {
        #[command(subcommand)]
        action: PaneAction,
    },
    /// Show the grid of the panes, swap 2 panes (AGENT AGENT), or move 1 pane (AGENT COLUMN ROW).
    Position {
        /// No argument, 2 agents, or an agent, a column and a row (each from 1).
        args: Vec<String>,
    },
    /// Save, show, apply or undo your grid of the panes.
    Grid {
        #[command(subcommand)]
        action: GridAction,
    },
    /// A click on a button of a title line.
    #[command(hide = true)]
    Button {
        action: crate::ui::buttons::Action,
        pane: String,
        client: String,
    },
    /// The program in a popup. Its exit code is the answer.
    #[command(hide = true)]
    Popup { data: String },
    /// The first run of a session: type the call of /loopness-init into the Architect pane.
    #[command(hide = true)]
    FirstRun {
        #[arg(long)]
        pane: String,
        #[arg(long)]
        cli: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum PaneAction {
    /// Open the pane of each agent, and start its AI agent CLI.
    Open {
        #[arg(required = true)]
        agents: Vec<String>,
    },
    /// Close the pane of an agent.
    Close {
        agent: String,
        /// Close a pane that works now.
        #[arg(long)]
        force: bool,
    },
    /// List the agents and their panes.
    List,
    /// Give the pane of an agent 1 row, or its height from before.
    Minimize { agent: String },
    /// The pane of an agent fills the window, or the zoom ends.
    Zoom { agent: String },
}

#[derive(Debug, Subcommand)]
pub enum GridAction {
    /// Save the grid of the session as your grid.
    Save,
    /// Show your saved grid.
    Show,
    /// Give the session your saved grid.
    Apply,
    /// Make the grid from before the last save your grid again.
    Undo,
}

/// The decision for a managed file that a person changed.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum OnConflict {
    /// Keep your text.
    Keep,
    /// Write the managed text.
    Replace,
}

#[derive(Debug, Subcommand)]
pub enum ServiceAction {
    /// Add a folder of the project as a service.
    Add {
        /// The folder of the service.
        path: PathBuf,
        /// The name of the service. The default is the name of the folder.
        #[arg(long)]
        name: Option<String>,
        /// Where the agents run the commands: host, docker-exec or compose-run. The default comes
        /// from the Docker files of the folder.
        #[arg(long)]
        exec: Option<String>,
        /// The container (docker-exec) or the compose service (compose-run). The default is the
        /// name of the service.
        #[arg(long)]
        container: Option<String>,
    },
    /// List the services.
    List,
    /// Remove a service from the config. Its folder stays.
    Remove {
        /// The name of the service.
        name: String,
    },
}

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::CommandFactory;

    #[test]
    fn the_command_definition_is_valid() {
        Cli::command().debug_assert();
    }
}
