use anyhow::Result;
use clap::Parser;
use loopness::assets::sync::Decision;
use loopness::cli::{
    BoardAction, BoardPaneAction, Cli, Command, GridAction, OnConflict, PackAction, PaneAction,
    ReleaseAction, ReviewAction, ReviewerAction, ServiceAction, WorkAction,
};
#[cfg(not(windows))]
use loopness::selfupdate::run as self_update;
use loopness::{init, project};
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    #[cfg(all(coverage, unix))]
    loopness::coverage::save_on_signal();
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
            None => loopness::session::start(
                &cwd,
                cli.project.as_deref(),
                &loopness::session::Start {
                    work: cli.work.as_deref(),
                    attach: !cli.no_attach,
                    stop: cli.stop,
                    close: cli.close,
                },
            ),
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
        Command::SelfUpdate => return self_update(),
        Command::Init {
            answers,
            dry_run,
            done,
        } => {
            if done {
                init::done(cwd)?;
            } else {
                let options = init::Options { answers, dry_run };
                init::run(cwd, &options)?;
            }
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
            ServiceAction::Set {
                name,
                language,
                lint,
                format,
                types,
                tests,
                coverage,
                coverage_report,
            } => project::service_set(
                cwd,
                &name,
                language.as_deref(),
                &[
                    ("lint", lint.as_deref()),
                    ("format", format.as_deref()),
                    ("types", types.as_deref()),
                    ("tests", tests.as_deref()),
                    ("coverage", coverage.as_deref()),
                    ("coverage_report", coverage_report.as_deref()),
                ],
            )?,
            ServiceAction::Remove { name } => project::service_remove(cwd, &name)?,
        },
        Command::Pack { action } => match action {
            PackAction::List => loopness::packs::list(cwd)?,
            PackAction::Show { name } => loopness::packs::show(cwd, &name)?,
            PackAction::On { name } => loopness::packs::turn(cwd, &name, true)?,
            PackAction::Off { name } => loopness::packs::turn(cwd, &name, false)?,
            PackAction::Set { name, key, value } => {
                loopness::packs::set(cwd, &name, &key, value.as_deref())?
            }
        },
        Command::Release { action } => match action {
            ReleaseAction::Status => loopness::packs::release::status(cwd)?,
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
        Command::Reviewer { action } => match action {
            ReviewerAction::Open { services, name } => {
                loopness::session::reviewer::open(cwd, &services, name.as_deref())?
            }
            ReviewerAction::List => loopness::session::reviewer::list(cwd)?,
            ReviewerAction::Close { name, force } => {
                loopness::session::reviewer::close(cwd, &name, force)?
            }
            ReviewerAction::CloseWhenIdle { name } => {
                loopness::session::reviewer::close_when_idle(cwd, &name)?
            }
        },
        Command::Review { action } => match action {
            ReviewAction::Start {
                services,
                folder,
                bundle,
                plan,
                skip,
                base,
                parts,
                solo,
            } => {
                let force = if parts {
                    Some(loopness::config::ReviewMode::Parts)
                } else if solo {
                    Some(loopness::config::ReviewMode::Solo)
                } else {
                    None
                };
                loopness::review::parts::start(
                    cwd,
                    &services,
                    &folder,
                    bundle.as_deref(),
                    &plan,
                    skip.as_deref(),
                    &base,
                    force,
                )?
            }
            ReviewAction::WaitGate { folder, seconds } => {
                return loopness::review::parts::wait_gate(cwd, &folder, seconds);
            }
            ReviewAction::Status { folder } => loopness::review::parts::status(cwd, &folder)?,
            ReviewAction::Stop { folder } => loopness::review::parts::stop_command(cwd, &folder)?,
            ReviewAction::Run { folder } => loopness::review::parts::run(cwd, &folder)?,
            ReviewAction::Numbers { since, json } => {
                loopness::review::numbers::run(cwd, since.as_deref(), json)?
            }
            ReviewAction::Index => loopness::review::index::run(cwd)?,
            ReviewAction::Box { lead } => loopness::review::boxes::run(cwd, &lead)?,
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
        Command::Tooltip {
            action,
            pane,
            client,
        } => loopness::ui::buttons::tooltip(action, &pane, &client),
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
        Command::Board { action } => board(action, cwd)?,
        Command::Work { action } => {
            use loopness::session::work;
            let project = loopness::session::project(cwd, None)?;
            return match action {
                WorkAction::Open { name, services } => {
                    for line in work::open(&project, &name, &services)? {
                        println!("{line}");
                    }
                    Ok(0)
                }
                WorkAction::Close { name } => work::close(&project, &name),
                WorkAction::Remove { name, service } => work::remove(&project, &name, &service),
                WorkAction::Sync {
                    name,
                    services,
                    merge,
                    events,
                } => work::sync(&project, &name, &services, merge, events),
                WorkAction::List => work::list(&project).map(|()| 0),
            };
        }
        Command::Exec {
            agent,
            print,
            command,
        } => return loopness::exec::run(cwd, agent.as_deref(), print, &command),
        Command::Gate {
            service,
            base,
            only,
            out,
            json,
        } => {
            return loopness::review::gate::run(
                cwd,
                &service,
                &base,
                only.as_deref(),
                out.as_deref(),
                json,
            );
        }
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

/// Run a `board` command in the folder `cwd`.
fn board(action: BoardAction, cwd: &Path) -> Result<()> {
    use loopness::board::{self, pane};
    match action {
        BoardAction::Add {
            service,
            title,
            desc,
            status,
            bundle,
            note,
        } => board::add(
            cwd,
            &board::NewItem {
                service: &service,
                title: &title,
                desc: desc.as_deref(),
                status,
                bundle: bundle.as_deref(),
                note: note.as_deref(),
            },
        ),
        BoardAction::Set { id, status, note } => board::set(cwd, &id, status, note.as_deref()),
        BoardAction::Edit {
            id,
            title,
            desc,
            service,
            bundle,
            note,
        } => board::edit(
            cwd,
            &id,
            &board::Changes {
                title: title.as_deref(),
                desc: desc.as_deref(),
                service: service.as_deref(),
                bundle: bundle.as_deref(),
                note: note.as_deref(),
            },
        ),
        BoardAction::Rm { id } => board::remove(cwd, &id),
        BoardAction::Clear => board::clear(cwd),
        BoardAction::List { json } => board::list(cwd, json),
        BoardAction::Show => pane::show(cwd),
        BoardAction::Check => board::check(cwd),
        BoardAction::Pane { action } => match action {
            BoardPaneAction::Open => pane::open(cwd),
            BoardPaneAction::Close => pane::close(cwd),
        },
        BoardAction::Watch => pane::watch(cwd),
    }
}

/// On Windows, loopness runs in WSL: `self-update` runs there.
#[cfg(windows)]
fn self_update() -> Result<u8> {
    anyhow::bail!("on Windows, loopness runs in WSL: run `loopness self-update` in WSL")
}

fn decision(choice: OnConflict) -> Decision {
    match choice {
        OnConflict::Keep => Decision::Keep,
        OnConflict::Replace => Decision::Replace,
    }
}
