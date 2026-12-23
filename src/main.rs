// Only `src/output.rs` prints: `println!` and `eprintln!` stop the program when the output is closed.
#![deny(clippy::print_stdout, clippy::print_stderr)]
// Only `src/process.rs` starts a process (`clippy.toml`).
#![deny(clippy::disallowed_methods)]

use anyhow::Result;
use clap::error::ErrorKind;
use clap::{ArgMatches, CommandFactory, FromArgMatches};
use loopness::access;
use loopness::assets::sync::Decision;
use loopness::cli::{
    BoardAction, BoardPaneAction, Cli, Command, GridAction, LoopCommand, MessageCommand,
    OnConflict, PackAction, PaneAction, PrAction, ProjectCommand, ReleaseAction, ReviewAction,
    ReviewerAction, ServiceAction, SessionCommand, SetupCommand, WorkAction,
};
#[cfg(not(windows))]
use loopness::selfupdate::run as self_update;
use loopness::{init, output, project};
use std::io::IsTerminal;
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    #[cfg(all(coverage, unix))]
    loopness::coverage::save_on_signal();
    // The fast path: the AI agent CLIs run `hook` and `statusline` on each tool call. They get no
    // parse of the full command line and no load of the project config (rule 11).
    let mut args = words();
    match args.next().as_deref() {
        Some("hook") => return fast("hook", loopness::agentcli::hook::run, args.next()),
        Some("statusline") => {
            return fast(
                "statusline",
                loopness::agentcli::statusline::run,
                args.next(),
            );
        }
        _ => {}
    }
    let caller = access::caller();
    let words: Vec<String> = words().collect();
    if let Some(command) = access::refused(caller, &words) {
        return refuse(&command);
    }
    let matches = match access::command(caller).try_get_matches() {
        Ok(matches) => matches,
        Err(mut error) => {
            access::clean(caller, &words, &mut error);
            return usage(&error);
        }
    };
    if let Some(title) = title(&matches) {
        output::start(&title);
    }
    let cli = Cli::from_arg_matches(&matches).expect("clap checked the arguments");
    let session = cli.command.is_none();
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
                    new: cli.new,
                    ship: cli.ship,
                },
            ),
        });
    let code = result.unwrap_or_else(|error| {
        // A start that attaches has no banner, but its error has one.
        if session {
            output::start("session");
        }
        output::error("fail", &format!("{error:#}"));
        2
    });
    ExitCode::from(output::finish(code))
}

/// The arguments as text, for the check of the command. An argument can have bytes that are not UTF-8,
/// for example a path on Linux: each wrong byte is a replacement character. clap reads the original
/// arguments.
fn words() -> impl Iterator<Item = String> {
    std::env::args_os()
        .skip(1)
        .map(|word| word.to_string_lossy().into_owned())
}

/// Run a command of the fast path for the CLI `cli`. The CLI gives the event on a pipe. With a
/// terminal as the input, a person typed the command: the read of the input does not end there.
fn fast(command: &str, run: fn(Option<&str>), cli: Option<String>) -> ExitCode {
    if std::io::stdin().is_terminal() {
        return refuse(command);
    }
    run(cli.as_deref());
    ExitCode::SUCCESS
}

/// Print the error of the internal command `command`. The result is the exit code of an error.
fn refuse(command: &str) -> ExitCode {
    output::start(command);
    output::error("fail", &access::error(command));
    ExitCode::from(output::finish(2))
}

/// Print the help, the version, or an error of the arguments. The result is the exit code of clap:
/// 0, or 2 for an error.
fn usage(error: &clap::Error) -> ExitCode {
    let title = match error.kind() {
        ErrorKind::DisplayVersion => "version",
        _ => "help",
    };
    output::start(title);
    output::usage(error);
    ExitCode::from(output::finish(error.exit_code() as u8))
}

/// The name of the command in the banner, for example `board add`. None: the output is data, or a
/// program of loopness runs the command, or the command attaches to the session.
fn title(matches: &ArgMatches) -> Option<String> {
    let mut command = Cli::command();
    let mut names = Vec::new();
    let mut last = matches;
    while let Some((name, next)) = last.subcommand() {
        command = command.find_subcommand(name)?.clone();
        names.push(name);
        last = next;
    }
    let flag = |name: &str| matches!(last.try_get_one::<bool>(name), Ok(Some(true)));
    if names.is_empty() {
        let shows = ["no_attach", "stop", "close"].into_iter().any(flag);
        return shows.then(|| "session".to_string());
    }
    let data = ["exec", "capture"].contains(&names[0]) || flag("json") || flag("events");
    (!data && !command.is_hide_set()).then(|| names.join(" "))
}

/// Run the command in the folder `cwd`. The result is the exit code.
fn run(command: Command, cwd: &Path) -> Result<u8> {
    match command {
        Command::Setup(command) => setup_command(command, cwd),
        Command::Project(command) => project_command(command, cwd),
        Command::Session(command) => session_command(command, cwd),
        Command::Message(command) => message_command(command, cwd),
        Command::Loop(command) => loop_command(command, cwd),
    }
}

/// Run a command of the setup in the folder `cwd`. The result is the exit code.
fn setup_command(command: SetupCommand, cwd: &Path) -> Result<u8> {
    match command {
        SetupCommand::Doctor => return loopness::detect::doctor::run(cwd),
        SetupCommand::SelfUpdate => return self_update(),
        SetupCommand::Init {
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
        SetupCommand::Update {
            dry_run,
            on_conflict,
        } => init::update::update(cwd, dry_run, on_conflict.map(decision))?,
        SetupCommand::Diff => init::update::diff(cwd)?,
        SetupCommand::Projects => project::projects()?,
    }
    Ok(0)
}

/// Run a command of the services, the packs, the facts or the agents of the project in the folder
/// `cwd`. The result is the exit code.
fn project_command(command: ProjectCommand, cwd: &Path) -> Result<u8> {
    match command {
        ProjectCommand::Service { action } => service(action, cwd)?,
        ProjectCommand::Pack { action } => pack(action, cwd)?,
        ProjectCommand::Release { action } => match action {
            ReleaseAction::Status => loopness::packs::release::status(cwd)?,
        },
        ProjectCommand::Info => project::info(cwd)?,
        ProjectCommand::Where { agent } => project::where_agent(cwd, &agent)?,
        ProjectCommand::Model {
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

/// Run a `service` command in the folder `cwd`.
fn service(action: ServiceAction, cwd: &Path) -> Result<()> {
    match action {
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
        ),
        ServiceAction::List => project::service_list(cwd),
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
        ),
        ServiceAction::Remove { name } => project::service_remove(cwd, &name),
    }
}

/// Run a `pack` command in the folder `cwd`.
fn pack(action: PackAction, cwd: &Path) -> Result<()> {
    match action {
        PackAction::List => loopness::packs::list(cwd),
        PackAction::Show { name } => loopness::packs::show(cwd, &name),
        PackAction::On { name } => loopness::packs::turn(cwd, &name, true),
        PackAction::Off { name } => loopness::packs::turn(cwd, &name, false),
        PackAction::Set { name, key, value } => {
            loopness::packs::set(cwd, &name, &key, value.as_deref())
        }
    }
}

/// Run a command of the panes or the reviews in the folder `cwd`. The result is the exit code.
fn session_command(command: SessionCommand, cwd: &Path) -> Result<u8> {
    match command {
        SessionCommand::Pane { action } => pane(action, cwd)?,
        SessionCommand::Reviewer { action } => reviewer(action, cwd)?,
        SessionCommand::Review { action } => return review(action, cwd),
        SessionCommand::Position { args } => loopness::session::position::run(cwd, &args)?,
        SessionCommand::Grid { action } => grid(action, cwd)?,
    }
    Ok(0)
}

/// Run a `pane` command in the folder `cwd`.
fn pane(action: PaneAction, cwd: &Path) -> Result<()> {
    match action {
        PaneAction::Open { agents } => loopness::session::panes::open(cwd, &agents),
        PaneAction::Close { agent, force } => loopness::session::panes::close(cwd, &agent, force),
        PaneAction::List => loopness::session::panes::list(cwd),
        PaneAction::Minimize { agent } => loopness::session::panes::minimize(cwd, &agent),
        PaneAction::Zoom { agent } => loopness::session::panes::zoom(cwd, &agent),
    }
}

/// Run a `reviewer` command in the folder `cwd`.
fn reviewer(action: ReviewerAction, cwd: &Path) -> Result<()> {
    match action {
        ReviewerAction::Open { services, name } => {
            loopness::session::reviewer::open(cwd, &services, name.as_deref())
        }
        ReviewerAction::List => loopness::session::reviewer::list(cwd),
        ReviewerAction::Close { name, force } => {
            loopness::session::reviewer::close(cwd, &name, force)
        }
        ReviewerAction::CloseWhenIdle { name } => {
            loopness::session::reviewer::close_when_idle(cwd, &name)
        }
    }
}

/// Run a `review` command in the folder `cwd`. The result is the exit code.
fn review(action: ReviewAction, cwd: &Path) -> Result<u8> {
    match action {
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
    }
    Ok(0)
}

/// Run a `grid` command in the folder `cwd`.
fn grid(action: GridAction, cwd: &Path) -> Result<()> {
    match action {
        GridAction::Save => loopness::session::grid::save(cwd),
        GridAction::Show => loopness::session::grid::show(cwd),
        GridAction::Apply => loopness::session::grid::apply(cwd),
        GridAction::Undo => loopness::session::grid::undo(cwd),
    }
}

/// Run a command of the messages, the board or the loop log in the folder `cwd`. The result is the
/// exit code.
fn message_command(command: MessageCommand, cwd: &Path) -> Result<u8> {
    match command {
        MessageCommand::Send {
            allow_dirty,
            agent,
            text,
        } => return loopness::messaging::send::send(cwd, &agent, &text, allow_dirty),
        MessageCommand::Broadcast { text } => {
            return loopness::messaging::send::broadcast(cwd, &text);
        }
        MessageCommand::Capture { agent, lines } => {
            loopness::messaging::send::capture(cwd, &agent, lines)?
        }
        MessageCommand::Focus { agent } => loopness::messaging::send::focus(cwd, &agent)?,
        MessageCommand::Log { popup, text } => loopness::messaging::log::run(cwd, &text, popup)?,
        MessageCommand::Board { action } => board(action, cwd)?,
        MessageCommand::Pr { action } => pr(action, cwd)?,
    }
    Ok(0)
}

/// Run a command of the gate, the works or exec, or a hidden command, in the folder `cwd`. The
/// result is the exit code.
fn loop_command(command: LoopCommand, cwd: &Path) -> Result<u8> {
    match command {
        LoopCommand::FirstRun { pane, cli } => loopness::session::first_run(&pane, &cli)?,
        LoopCommand::WorkspaceWatch { root, work } => {
            loopness::session::workspace::watch(&root, work.as_deref())?
        }
        LoopCommand::ModelCheck { cli, limit, seen } => {
            loopness::board::models::run(&cli, limit, seen)?
        }
        LoopCommand::Restored {
            pane,
            cli,
            state,
            text,
        } => loopness::session::restored(&pane, &cli, &state, &text)?,
        LoopCommand::Button {
            action,
            pane,
            client,
        } => loopness::ui::buttons::click(action, &pane, &client),
        LoopCommand::Tooltip {
            action,
            pane,
            client,
        } => loopness::ui::buttons::tooltip(action, &pane, &client),
        LoopCommand::Popup { data } => return loopness::ui::run(&data),
        LoopCommand::Work { action } => return work(action, cwd),
        LoopCommand::Exec {
            agent,
            print,
            command,
        } => return loopness::exec::run(cwd, agent.as_deref(), print, &command),
        LoopCommand::Gate {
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
    }
    Ok(0)
}

/// Run a `work` command in the folder `cwd`. The result is the exit code.
fn work(action: WorkAction, cwd: &Path) -> Result<u8> {
    use loopness::session::work;
    let project = loopness::session::project(cwd, None)?;
    match action {
        WorkAction::Open { name, services } => {
            for line in work::open(&project, &name, &services)? {
                loopness::say!("{line}");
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
    }
}

/// Run a `pr` command in the folder `cwd`.
fn pr(action: PrAction, cwd: &Path) -> Result<()> {
    match action {
        PrAction::Status { service } => loopness::pull::status(cwd, service.as_deref()),
        PrAction::Merge { service } => loopness::pull::merge(cwd, &service),
    }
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
        BoardAction::Pane { action } => board_pane(action, cwd),
        BoardAction::Watch => pane::watch(cwd),
    }
}

/// Run a `board pane` command in the folder `cwd`.
fn board_pane(action: BoardPaneAction, cwd: &Path) -> Result<()> {
    use loopness::board::pane;
    match action {
        BoardPaneAction::Open => pane::open(cwd),
        BoardPaneAction::Close => pane::close(cwd),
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
