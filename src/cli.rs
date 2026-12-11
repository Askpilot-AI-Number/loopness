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
    // With no argument, this version has nothing to do: show the help. clap prints it on the
    // error output with the exit code 2.
    arg_required_else_help = true,
    about = "Run a plan, build and review loop of AI coding agents in tmux.",
    long_about = "loopness runs a plan, build and review loop of AI coding agents in tmux.\n\n\
                  The commands of this version set up and check a project. See the roadmap:\n\
                  https://github.com/Askpilot-AI-Number/loopness/blob/main/docs/ROADMAP.md"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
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
