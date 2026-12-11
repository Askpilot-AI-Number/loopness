use anyhow::Result;
use clap::Parser;
use loopness::assets::sync::Decision;
use loopness::cli::{Cli, Command, GridAction, OnConflict, PaneAction, ServiceAction};
use loopness::{init, project};
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    // The fast path: the AI agent CLIs run `hook` and `statusline` on each tool call. They get no
    // parse of the full command line and no load of the project config (rule 11).
    let mut args = std::env::args();
    match args.nth(1).as_deref() {
        Some("hook") => {
            loopness::agentcli::hook::run(args.next().as_deref());
            return ExitCode::SUCCESS;
        }
        Some("statusline") => {
            loopness::agentcli::statusline::run(args.next().as_deref());
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    let cli = Cli::parse();
    let result = std::env::current_dir()
        .map_err(anyhow::Error::from)
        .and_then(|cwd| match cli.command {
            Some(command) => run(command, &cwd),
            None => {
                loopness::session::start(&cwd, cli.project.as_deref(), !cli.no_attach, cli.stop)
                    .map(|()| 0)
            }
        });
    match result {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("loopness: {error:#}");
            ExitCode::from(2)
        }
    }
}

/// Run the command in the folder `cwd`. The result is the exit code.
fn run(command: Command, cwd: &Path) -> Result<u8> {
    match command {
        Command::Doctor => return loopness::detect::doctor::run(cwd),
        Command::Init { answers, dry_run } => {
            let options = init::Options { answers, dry_run };
            init::run(cwd, &options)?;
        }
        Command::Update {
            dry_run,
            on_conflict,
        } => init::update::update(cwd, dry_run, on_conflict.map(decision))?,
        Command::Diff => init::update::diff(cwd)?,
        Command::Projects => project::projects()?,
        Command::Service { action } => match action {
            ServiceAction::Add {
                path,
                name,
                exec,
                container,
            } => project::service_add(
                cwd,
                &path,
                name.as_deref(),
                exec.as_deref(),
                container.as_deref(),
            )?,
            ServiceAction::List => project::service_list(cwd)?,
            ServiceAction::Remove { name } => project::service_remove(cwd, &name)?,
        },
        Command::Info => project::info(cwd)?,
        Command::Where { agent } => project::where_agent(cwd, &agent)?,
        Command::Pane { action } => match action {
            PaneAction::Open { agents } => loopness::session::panes::open(cwd, &agents)?,
            PaneAction::Close { agent, force } => {
                loopness::session::panes::close(cwd, &agent, force)?
            }
            PaneAction::List => loopness::session::panes::list(cwd)?,
            PaneAction::Minimize { agent } => loopness::session::panes::minimize(cwd, &agent)?,
            PaneAction::Zoom { agent } => loopness::session::panes::zoom(cwd, &agent)?,
        },
        Command::Position { args } => loopness::session::position::run(cwd, &args)?,
        Command::Grid { action } => match action {
            GridAction::Save => loopness::session::grid::save(cwd)?,
            GridAction::Show => loopness::session::grid::show(cwd)?,
            GridAction::Apply => loopness::session::grid::apply(cwd)?,
            GridAction::Undo => loopness::session::grid::undo(cwd)?,
        },
        Command::FirstRun { pane, cli } => loopness::session::first_run(&pane, &cli)?,
        Command::Button {
            action,
            pane,
            client,
        } => loopness::ui::buttons::click(action, &pane, &client),
        Command::Popup { data } => return loopness::ui::run(&data),
        Command::Send {
            allow_dirty,
            agent,
            text,
        } => return loopness::messaging::send::send(cwd, &agent, &text, allow_dirty),
        Command::Broadcast { text } => return loopness::messaging::send::broadcast(cwd, &text),
        Command::Capture { agent, lines } => {
            loopness::messaging::send::capture(cwd, &agent, lines)?
        }
        Command::Focus { agent } => loopness::messaging::send::focus(cwd, &agent)?,
        Command::Log { popup, text } => loopness::messaging::log::run(cwd, &text, popup)?,
        Command::Exec {
            agent,
            print,
            command,
        } => return loopness::exec::run(cwd, agent.as_deref(), print, &command),
        Command::Model {
            agent,
            cli,
            model,
            effort,
        } => {
            let change = loopness::config::edit::AgentChange {
                cli: cli.as_deref(),
                model: model.as_deref(),
                effort: effort.as_deref(),
            };
            loopness::agentcli::model::run(cwd, &agent, &change)?
        }
    }
    Ok(0)
}

fn decision(choice: OnConflict) -> Decision {
    match choice {
        OnConflict::Keep => Decision::Keep,
        OnConflict::Replace => Decision::Replace,
    }
}
