//! The command line of loopness.

use clap::Parser;

/// The arguments of the `loopness` command.
///
/// Version 0.0.1 has only `--version` and `--help`. Each session of `docs/ROADMAP.md` adds its
/// commands here.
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
                  This version has no commands. See the roadmap:\n\
                  https://github.com/Askpilot-AI-Number/loopness/blob/main/docs/ROADMAP.md"
)]
pub struct Cli {}

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::CommandFactory;

    #[test]
    fn the_command_definition_is_valid() {
        Cli::command().debug_assert();
    }
}
