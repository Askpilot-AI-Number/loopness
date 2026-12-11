use clap::Parser;
use loopness::cli::{Cli, Command};
use std::process::ExitCode;

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Doctor => std::env::current_dir()
            .map_err(anyhow::Error::from)
            .and_then(|cwd| loopness::detect::doctor::run(&cwd)),
    };
    match result {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("loopness: {error:#}");
            ExitCode::from(2)
        }
    }
}
