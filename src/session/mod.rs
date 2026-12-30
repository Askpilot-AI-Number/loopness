//! The session of a project: the launcher, the panes, the layout, the positions and the grid
//! (`docs/scenarios/session.md`, `panes.md`, `layout.md`).
//!
//! loopness runs its own tmux server (decision D4). The session of a project has the name of the
//! project and 1 window. Each pane runs the AI agent CLI of its agent as its pane command.

pub mod grid;
pub mod layout;
pub mod panes;
pub mod position;
pub mod restore;
pub mod reviewer;
pub mod work;
pub mod workspace;

use crate::access::{ENV_PROGRAM, MARK};
use crate::agentcli::label::pane_label;
use crate::agentcli::screen::{InputState, Typed, input_state_escaped, plain};
use crate::agentcli::start::{StartCommand, resume_command, start_command};
use crate::agentcli::{AGENT, CLI, MODEL, TITLE};
use crate::catalog::{self, Cli, Clis};
use crate::config::registry::{self, Registry};
use crate::config::{self, Config, Ship};
use crate::detect::program::version_at_least;
use crate::init::ask;
use crate::messaging::{log, send};
use crate::mux::{Mux, PaneId, PaneInfo, PaneSpec, Scope, Tmux};
use crate::output::{self, result};
use crate::project::agent_folder;
use crate::ui;
use crate::ui::form::Choice;
use anyhow::{Context, Result, bail};
use clap::ValueEnum;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The name of the window of the agents.
pub const WINDOW: &str = "agents";
/// The oldest tmux version that the session works with (`docs/scenarios/session.md`, SC99).
pub const MIN_TMUX: &str = "3.2";
/// The session option of the ship way of `loopness --ship` (`docs/scenarios/ship.md`).
pub const SHIP: &str = "@loopness-ship";
/// The file that `/loopness-init` writes when it ran (session S7c).
pub const INITIALIZED: &str = ".loopness/state/initialized";
/// The seconds that the first run waits for the input line of the Architect. A test gives a
/// shorter time with the variable `LOOPNESS_FIRST_RUN_TIMEOUT`.
const FIRST_RUN_TIMEOUT: f64 = 600.0;
const ENV_FIRST_RUN_TIMEOUT: &str = "LOOPNESS_FIRST_RUN_TIMEOUT";

/// The title line of each pane with a tmux older than 3.7: its title and the label of its model.
const BORDER_FORMAT: &str =
    "#[bold] #{@loopness-title}#[nobold]#{?@loopness-model, (#{@loopness-model}),} ";

/// A project with its root and its config, in its main session or in the session of a work
/// (`docs/scenarios/works.md`).
pub struct Project {
    pub root: PathBuf,
    pub config: Config,
    /// The work of the session, or None for the main session.
    pub work: Option<String>,
    session: String,
}

impl Project {
    pub fn new(root: PathBuf, config: Config, work: Option<String>) -> Project {
        let session = match &work {
            Some(work) => format!("{}-{work}", config.project.name),
            None => config.project.name.clone(),
        };
        Project {
            root,
            config,
            work,
            session,
        }
    }

    /// The name of the tmux session: `<project>`, or `<project>-<work>`.
    pub fn session(&self) -> &str {
        &self.session
    }

    /// The ship way of the session that runs, from `loopness --ship`. None: no session of this
    /// project runs, or its start had no `--ship`. Then the key `ship` of loopness.toml applies.
    pub fn session_ship(&self) -> Option<Ship> {
        let tmux = Tmux::loopness();
        if !owns(&tmux, &self.session, &self.root) {
            return None;
        }
        let target = format!("={}:", self.session);
        let text = tmux.display(&target, &format!("#{{{SHIP}}}")).ok()?;
        Ship::from_str(text.trim(), false).ok()
    }

    /// The state folder of the session: its board, its loop log, its grid and its send lock.
    pub fn state(&self) -> PathBuf {
        work::state(&self.root, self.work.as_deref())
    }

    /// The folder of the code: the root, or the `tree/` of the work. A service folder is the code
    /// root and the path of the service.
    pub fn code_root(&self) -> PathBuf {
        match &self.work {
            Some(work) => work::tree(&self.root, work),
            None => self.root.clone(),
        }
    }

    /// The folder of an agent: the Architect and codereview have their main folders also in a work,
    /// and a service has its folder in the code root.
    pub fn folder(&self, agent: &str) -> Option<PathBuf> {
        match self.config.service(agent) {
            Some(service) => Some(crate::project::service_folder(&self.code_root(), service)),
            None => agent_folder(&self.root, &self.config, agent),
        }
    }

    /// The variables of each pane and job of the session: the tmux server, and the work. The main
    /// session has an empty work: tmux 3.7c gives a `run-shell` job the environment of a session,
    /// and that can be the session of a work.
    pub fn environment(&self, tmux: &Tmux) -> Vec<(String, String)> {
        let mut env = tmux.pane_environment();
        env.push((work::ENV.to_string(), self.work.clone().unwrap_or_default()));
        env
    }

    /// `environment`, and the mark of a command that only a program of Loopness starts.
    pub fn program_environment(&self, tmux: &Tmux) -> Vec<(String, String)> {
        let mut env = self.environment(tmux);
        env.push((ENV_PROGRAM.to_string(), MARK.to_string()));
        env
    }

    /// True when the service `service` has its folder in the session: always in the main session,
    /// and in a work when its folder is in a worktree of the work.
    pub fn has(&self, service: &config::Service) -> bool {
        match &self.work {
            Some(work) => work::has(&self.root, work, service),
            None => true,
        }
    }

    /// The folder of `service` in the session, or an error in a work with no worktree of it.
    pub fn service_folder(&self, service: &config::Service) -> Result<PathBuf> {
        if !self.has(service) {
            bail!(
                "the work {} has no worktree of {}. Click {} in the board of the work, or tell the Architect: the worktree comes with the pane.",
                self.work.as_deref().unwrap_or_default(),
                service.name,
                service.name
            );
        }
        Ok(crate::project::service_folder(&self.code_root(), service))
    }
}

/// The project of the folder `cwd`, or the project `name` of the registry. With neither, a choice
/// from the registry in a terminal, else an error with the list of the projects. The work comes
/// from `LOOPNESS_WORK` (a pane of a work), else from a folder in the code root of a work. It
/// applies only when the project has that work.
pub fn project(cwd: &Path, name: Option<&str>) -> Result<Project> {
    let root = match name {
        Some(name) => registry_root(name)?,
        None => match config::find_root(cwd) {
            Some(root) => root,
            None => choose_project(cwd)?,
        },
    };
    with_work(root, cwd)
}

/// The project of the folder `cwd`, with no choice from the registry: an error outside a project.
pub fn project_here(cwd: &Path) -> Result<Project> {
    with_work(config::require_root(cwd)?, cwd)
}

fn with_work(root: PathBuf, cwd: &Path) -> Result<Project> {
    let config = config::load(&root)?;
    let work = std::env::var(work::ENV)
        .ok()
        .filter(|work| !work.is_empty())
        .or_else(|| config::work_of(cwd).map(|(_, work)| work))
        .filter(|work| work::folder(&root, work).is_dir());
    Ok(Project::new(root, config, work))
}

/// True when the running session `session` is of the project at `root`: its option
/// `@loopness-root`. The session of a work `<project>-<work>` can have the name of the main
/// session of a different project.
pub fn owns(tmux: &Tmux, session: &str, root: &Path) -> bool {
    let Ok(text) = tmux.display(
        &format!("={session}:"),
        &format!("#{{{}}}", ui::buttons::ROOT),
    ) else {
        return false;
    };
    let real = |path: &Path| std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    real(Path::new(text.trim())) == real(root)
}

fn registry_root(name: &str) -> Result<PathBuf> {
    let registry = Registry::load(&registry::path()?)?;
    match registry.projects.iter().find(|entry| entry.name == name) {
        Some(entry) => Ok(entry.root.clone()),
        None => {
            let names: Vec<_> = registry
                .projects
                .iter()
                .map(|entry| entry.name.as_str())
                .collect();
            bail!(
                "no project `{name}` in the registry. The projects: {}",
                list_or_none(&names)
            )
        }
    }
}

fn choose_project(cwd: &Path) -> Result<PathBuf> {
    let registry = Registry::load(&registry::path()?)?;
    let names: Vec<String> = registry
        .projects
        .iter()
        .map(|entry| entry.name.clone())
        .collect();
    let message = format!(
        "no project: no {} in {} or a parent folder. The projects: {}. Give 1 with `loopness --project NAME`.",
        config::CONFIG_FILE,
        cwd.display(),
        list_or_none(&names.iter().map(String::as_str).collect::<Vec<_>>())
    );
    if names.is_empty() || !std::io::stdin().is_terminal() {
        bail!(message);
    }
    output::start("session");
    if !ask::terminal() {
        bail!(message);
    }
    let choices: Vec<Choice> = registry
        .projects
        .iter()
        .map(|entry| Choice {
            value: entry.name.clone(),
            label: entry.name.clone(),
            detail: entry.root.display().to_string(),
        })
        .collect();
    let help = "This folder has no project. Select a project of your list.";
    match ask::select("Which project?", help, &choices) {
        Some(name) => registry_root(&name),
        None => bail!("you selected no project"),
    }
}

fn list_or_none(names: &[&str]) -> String {
    if names.is_empty() {
        "none".to_string()
    } else {
        names.join(", ")
    }
}

/// The loopness tmux server, after a check of its version.
pub fn server() -> Result<Tmux> {
    let tmux = Tmux::loopness();
    let version = tmux.version()?;
    if !version_at_least(&version, MIN_TMUX) {
        bail!("tmux {version} is too old: loopness needs tmux {MIN_TMUX} or newer");
    }
    Ok(tmux)
}

/// The program of the pane of `agent`, with its runtime and its CLI.
pub fn agent_pane<'a>(
    tmux: &Tmux,
    project: &Project,
    clis: &'a Clis,
    agent: &str,
) -> Result<(PaneSpec, config::Runtime, &'a Cli)> {
    keyed_pane(tmux, project, clis, agent, agent, agent)
}

/// The program of the pane `name` with the runtime of the key `key`, in the folder of the agent
/// `agent`, with its runtime and its CLI. A part has 3 different values: `codereview-api-tests`,
/// `codereview.tests` and `codereview`.
pub fn keyed_pane<'a>(
    tmux: &Tmux,
    project: &Project,
    clis: &'a Clis,
    name: &str,
    key: &str,
    agent: &str,
) -> Result<(PaneSpec, config::Runtime, &'a Cli)> {
    let Some(folder) = project.folder(agent) else {
        bail!(
            "no agent `{agent}`. The agents: {}",
            agent_names(&project.config).join(", ")
        );
    };
    if !folder.is_dir() {
        bail!(
            "the folder of `{agent}` does not exist: {}",
            folder.display()
        );
    }
    let runtime = project.config.runtime(key, clis)?;
    let cli = clis
        .get(&runtime.cli)
        .context("the runtime has a CLI of the catalog")?;
    let tasks = crate::project::tasks_folder(&project.root);
    let home = registry::home();
    let start = start_command(cli, &runtime, &folder, &tasks, name, None, home.as_deref());
    Ok((pane_spec(tmux, project, folder, start), runtime, cli))
}

/// The program of the pane of `agent` in `folder` that resumes the CLI session `session`
/// (`docs/scenarios/workspace.md`). None when the CLI has no resume arguments.
pub fn resume_pane(
    tmux: &Tmux,
    project: &Project,
    (cli, runtime): (&Cli, &config::Runtime),
    folder: &Path,
    agent: &str,
    session: &str,
) -> Option<PaneSpec> {
    let tasks = crate::project::tasks_folder(&project.root);
    let home = registry::home();
    let start = resume_command(
        cli,
        runtime,
        folder,
        &tasks,
        agent,
        session,
        home.as_deref(),
    )?;
    Some(pane_spec(tmux, project, folder.to_path_buf(), start))
}

/// The program of a pane in `folder` with the start command `start`, and the variables of the
/// session.
fn pane_spec(tmux: &Tmux, project: &Project, folder: PathBuf, start: StartCommand) -> PaneSpec {
    let mut env = start.env;
    env.extend(project.environment(tmux));
    let mut command = vec![start.program];
    command.extend(start.args);
    PaneSpec {
        dir: folder,
        command,
        env,
    }
}

/// The names of the agents of the config: the Architect, the reviewers, then the services.
pub fn agent_names(config: &Config) -> Vec<&str> {
    let mut names: Vec<&str> = config::AGENTS.to_vec();
    names.extend(config.services.iter().map(|service| service.name.as_str()));
    names
}

/// Set the pane options of the pane of `agent`.
pub fn set_agent_options(
    tmux: &Tmux,
    pane: &PaneId,
    agent: &str,
    runtime: &config::Runtime,
    cli: &Cli,
) -> Result<()> {
    tmux.set_pane_option(pane, AGENT, agent)?;
    tmux.set_pane_option(pane, CLI, &cli.key)?;
    tmux.set_pane_option(pane, TITLE, &format!("{agent} · {}", cli.label))?;
    tmux.set_pane_option(pane, MODEL, &pane_label(&runtime.model, &runtime.effort))
}

/// The flags of `loopness` with no command.
pub struct Start<'a> {
    /// The work of the session (`--work`).
    pub work: Option<&'a str>,
    pub attach: bool,
    pub stop: bool,
    /// Close the work (`--work NAME --close`).
    pub close: bool,
    /// Start a new session, and forget the workspace (`--new`).
    pub new: bool,
    /// The ship way of the session (`--ship`).
    pub ship: Option<Ship>,
}

/// `loopness`: start the session of the project or of a work, or attach to it. `stop` stops it.
/// The result is the exit code.
pub fn start(cwd: &Path, name: Option<&str>, flags: &Start) -> Result<u8> {
    refuse_ship_in_work(flags)?;
    let mut project = project(cwd, name)?;
    if let Some(name) = flags.work {
        if flags.close {
            return work::close(&project, name);
        }
        work::check_name(name)?;
        if !flags.stop {
            // With no service, `open` makes only the folder of the work: it has no line to show.
            work::open(&project, name, &[])?;
        }
        project = Project::new(project.root, project.config, Some(name.to_string()));
    }
    let tmux = server()?;
    let session = project.session().to_string();
    let runs = runs(&tmux, &project)?;
    if flags.stop {
        return stop(&tmux, &project, &session, runs);
    }
    refuse_new(&session, runs, flags.new)?;
    if !runs && !launch(&tmux, &project, flags)? {
        return Ok(0);
    }
    set_ship(&tmux, &session, flags.ship)?;
    if !flags.attach {
        result(
            "ok",
            &format!("The session {session} runs. `loopness` in the project attaches to it."),
        );
        return Ok(0);
    }
    tmux.attach(&session).map(|()| 0)
}

/// The error of `--ship` with `--work`: the session does not start or change.
fn refuse_ship_in_work(flags: &Start) -> Result<()> {
    if flags.ship.is_some() && flags.work.is_some() {
        bail!("the ship loop does not run in a work: `--ship` does not go with `--work`");
    }
    Ok(())
}

/// Give the session `session` the ship way `ship` of `--ship`. The panes and loopness.toml do not
/// change.
fn set_ship(tmux: &Tmux, session: &str, ship: Option<Ship>) -> Result<()> {
    let Some(ship) = ship else {
        return Ok(());
    };
    tmux.set_option(Scope::Session(session), SHIP, ship.as_str())?;
    result(
        "ok",
        &format!(
            "The ship way of the session {session} is {}.",
            ship.as_str()
        ),
    );
    Ok(())
}

/// True when the session of the project runs. An error when a different project has a session with
/// that name.
fn runs(tmux: &Tmux, project: &Project) -> Result<bool> {
    let session = project.session();
    let runs = tmux.has_session(session)?;
    if runs && !owns(tmux, session, &project.root) {
        bail!("the session {session} is the session of a different project");
    }
    Ok(runs)
}

/// Start the session that does not run. A start that attaches offers a newer version of loopness
/// first. False: the person does not start the session.
fn launch(tmux: &Tmux, project: &Project, flags: &Start) -> Result<bool> {
    // On Windows, loopness runs in WSL: the offer comes there.
    #[cfg(not(windows))]
    if flags.attach {
        if !crate::offer::run() {
            return Ok(false);
        }
        // The question has no time limit: a different terminal can start the session in that time.
        if runs(tmux, project)? {
            refuse_new(project.session(), true, flags.new)?;
            return Ok(true);
        }
    }
    if let Some(work) = &project.work {
        work::sync_at_start(project, work);
    }
    begin(tmux, project, flags.new)?;
    Ok(true)
}

/// The error of `loopness --new` when the session `session` runs: the session does not change.
fn refuse_new(session: &str, runs: bool, new: bool) -> Result<()> {
    if runs && new {
        bail!(
            "the session {session} runs. `loopness --new` starts a new session only when no session runs: `loopness --stop` stops it first"
        );
    }
    Ok(())
}

/// `loopness --stop`: stop the session `session` of the project, if it runs. The result is the exit
/// code.
fn stop(tmux: &Tmux, project: &Project, session: &str, runs: bool) -> Result<u8> {
    if runs {
        // The watcher writes no workspace after the stop. A lock that does not come stops no stop.
        let _lock = workspace::lock(&project.state());
        // The workspace comes first: the next start restores it.
        if let Err(error) = workspace::save(tmux, project) {
            output::error(
                "note",
                &format!("the workspace of the session was not saved ({error:#})."),
            );
        }
        tmux.kill_session(session)?;
        log::write(&project.state(), &format!("the session {session} stopped"));
        result(
            "ok",
            &format!(
                "The session {session} stopped. `loopness` restores it, and `loopness --new` starts a new session."
            ),
        );
    } else {
        result("note", &format!("The session {session} does not run."));
    }
    Ok(0)
}

/// Start the session with no session that runs (`docs/scenarios/workspace.md`): restore the
/// workspace, or make a new session. `new` forgets the workspace first.
fn begin(tmux: &Tmux, project: &Project, new: bool) -> Result<()> {
    if let Some(text) = old_limits(&project.config.reviewers) {
        result("note", &text);
    }
    if new {
        workspace::forget(project)?;
    }
    match workspace::load(project) {
        workspace::Loaded::Ready(saved) => restore::run(tmux, project, &saved)?,
        loaded => {
            if let workspace::Loaded::Unreadable(cause) = loaded {
                let kept = workspace::keep(project)?;
                let show = |path: &Path| {
                    path.strip_prefix(&project.root)
                        .unwrap_or(path)
                        .display()
                        .to_string()
                };
                result(
                    "note",
                    &format!(
                        "the workspace {} cannot be read: {cause}. A new session started, and the old file is {}.",
                        show(&workspace::path(project)),
                        show(&kept)
                    ),
                );
            }
            let clis = catalog::clis()?;
            let (spec, runtime, cli) = agent_pane(tmux, project, &clis, "architect")?;
            let pane = make(tmux, project, &spec, &runtime, cli)?;
            workspace::set_ready(tmux, project)?;
            start_first_run(tmux, project, &pane, cli)?;
            let session = project.session();
            log::write(&project.state(), &format!("the session {session} started"));
        }
    }
    Ok(())
}

/// The note about the old keys `limit` and `part_limit` in the config. None: the config does not have
/// them.
fn old_limits(reviewers: &config::Reviewers) -> Option<String> {
    let (keys, end) = match (&reviewers.limit, &reviewers.part_limit) {
        (None, None) => return None,
        (Some(_), Some(_)) => (
            "`limit` and `part_limit`",
            "have no effect now. You can remove them.",
        ),
        (Some(_), None) => ("`limit`", "has no effect now. You can remove it."),
        (None, Some(_)) => ("`part_limit`", "has no effect now. You can remove it."),
    };
    Some(format!("{keys} of [reviewers] in loopness.toml {end}"))
}

/// Start loopness with the arguments `args` as a job of the tmux server, with the mark of a program
/// command.
fn start_job(tmux: &Tmux, args: &[&str]) -> Result<()> {
    let program = std::env::current_exe().context("cannot find the loopness program")?;
    let words: Vec<String> = args.iter().map(|arg| shell_quote(arg)).collect();
    let command = format!(
        "{ENV_PROGRAM}={MARK} {} {}",
        shell_quote(&program.to_string_lossy()),
        words.join(" ")
    );
    // tmux reads `#` in the command of a job as the start of a format.
    tmux.run_background(&command.replace('#', "##"))
}

/// Start the watcher of the workspace of the session.
fn start_watcher(tmux: &Tmux, project: &Project) -> Result<()> {
    let root = project.root.to_string_lossy();
    let mut args = vec!["workspace-watch", "--root", &root];
    if let Some(work) = &project.work {
        args.extend(["--work", work]);
    }
    start_job(tmux, &args)
}

/// Start the first run in the new CLI session of the Architect pane `pane`, when no
/// `/loopness-init` ran. A work comes after the first run of the main session: it types nothing.
fn start_first_run(tmux: &Tmux, project: &Project, pane: &PaneId, cli: &Cli) -> Result<()> {
    if project.work.is_some() || project.root.join(INITIALIZED).is_file() {
        return Ok(());
    }
    start_job(tmux, &["first-run", "--pane", &pane.0, "--cli", &cli.key])
}

/// Make the session of the project with the Architect pane `spec`. The result is the Architect pane.
/// The watcher of the workspace starts first: a session that runs has it, also when the start stops
/// early.
fn make(
    tmux: &Tmux,
    project: &Project,
    spec: &PaneSpec,
    runtime: &config::Runtime,
    cli: &Cli,
) -> Result<PaneId> {
    let session = project.session();
    // The size of the terminal of the person: a window that grows at the attach gives each pane
    // the same part of the new width (tmux 3.7c), and the board then is too wide.
    let root = project.root.to_string_lossy();
    // Each command that finds the session must know its project, also before the start is complete.
    let mut marks = vec![(ui::buttons::ROOT, root.as_ref())];
    if let Some(work) = &project.work {
        marks.push((work::OPTION, work));
    }
    let pane = tmux.create_session(session, WINDOW, ui::terminal_size(), spec, &marks)?;
    start_watcher(tmux, project)?;
    let window = format!("={session}:{WINDOW}");
    tmux.set_option(Scope::Session(session), "mouse", "on")?;
    tmux.set_option(Scope::Session(session), "status", "off")?;
    tmux.set_option(Scope::Window(&window), "pane-border-status", "top")?;
    tmux.set_option(Scope::Window(&window), "pane-border-lines", "double")?;
    // The buttons of the title line need tmux 3.7 (`docs/scenarios/buttons.md`).
    let buttons = version_at_least(&tmux.version()?, ui::buttons::MIN_TMUX);
    let format = if buttons {
        ui::buttons::border_format()
    } else {
        BORDER_FORMAT.to_string()
    };
    tmux.set_option(Scope::Window(&window), "pane-border-format", &format)?;
    if buttons {
        ui::buttons::bind(tmux)?;
    }
    // Shift+Enter makes a new line in an AI agent CLI only with extended keys on (tmux 3.2).
    tmux.set_option(Scope::Server, "extended-keys", "on")?;
    set_agent_options(tmux, &pane, "architect", runtime, cli)?;
    // A board pane that does not open does not stop the session.
    if let Err(error) = crate::board::pane::place(tmux, project, &pane) {
        output::error(
            "note",
            &format!(
                "the board pane did not open ({error:#}). Tell the Architect to open the board."
            ),
        );
    }
    Ok(pane)
}

/// `text` in single quotes for `sh`.
pub(crate) fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// The hidden command `first-run`: wait until the input line of the CLI of `pane` shows, then
/// type the call of `/loopness-init`. Type nothing while a dialog shows. Stop when the pane ends.
pub fn first_run(pane: &str, cli: &str) -> Result<()> {
    type_when_ready(pane, cli, None).map(drop)
}

/// The hidden command `restored`: type `text` into the Architect pane `pane` as `first-run` does,
/// then remove the marks of the agents that worked at the stop, and write the loop log line in the
/// state folder `state` (`docs/scenarios/workspace.md`).
pub fn restored(pane: &str, cli: &str, state: &Path, text: &str) -> Result<()> {
    if type_when_ready(pane, cli, Some(text))? {
        workspace::clear_worked(&Tmux::loopness(), pane)?;
        log::write(state, &format!("{text} The text went to the Architect."));
    }
    Ok(())
}

/// True when a text can go into the pane with the screen `escaped`: an empty input line, no dialog,
/// and no failed resume.
pub(crate) fn takes_text(cli: &Cli, escaped: &str) -> bool {
    let screen = plain(escaped, false);
    !cli.resume
        .as_ref()
        .is_some_and(|resume| resume.failed(&screen))
        && input_state_escaped(&cli.screen, escaped) == InputState::Submitted
}

/// True when the pane with the screen `escaped` takes a text for the full `settle_ms` of its CLI: after
/// its input line, a CLI can still ask a question. `since` has the time of the first such screen. A
/// screen that does not take a text starts the time again.
pub(crate) fn settled(cli: &Cli, escaped: &str, since: &mut Option<Instant>) -> bool {
    if !takes_text(cli, escaped) {
        *since = None;
        return false;
    }
    let start = since.get_or_insert_with(Instant::now);
    start.elapsed() >= Duration::from_millis(cli.screen.settle_ms)
}

/// Wait until the input line of the CLI `cli` of `pane` shows, then type `text`, or the call of
/// `/loopness-init` with no `text`. Type nothing while a dialog shows. After its input line, a CLI
/// can still ask a question for `settle_ms` of its screen: type only after that time. Stop when the
/// pane ends. True when it typed the text and pressed Enter.
fn type_when_ready(pane: &str, cli: &str, text: Option<&str>) -> Result<bool> {
    let tmux = Tmux::loopness();
    let clis = catalog::clis()?;
    let Some(entry) = clis.get(cli) else {
        bail!("no CLI `{cli}` in the catalog");
    };
    let pane = PaneId(pane.to_string());
    let text = text.map_or_else(
        || entry.skill_call.replace("<skill>", "loopness-init"),
        str::to_string,
    );
    let limit = reviewer::seconds(ENV_FIRST_RUN_TIMEOUT, FIRST_RUN_TIMEOUT);
    let start = Instant::now();
    let mut since = None;
    while start.elapsed().as_secs_f64() < limit {
        std::thread::sleep(Duration::from_millis(500));
        let Ok(escaped) = tmux.capture_escaped(&pane) else {
            return Ok(false);
        };
        if settled(entry, &escaped, &mut since) {
            let old_mark = send::waits(&tmux, &pane)?;
            tmux.send_text(&pane, &text)?;
            let typed = Typed::new(&entry.screen, &plain(&escaped, false), text);
            let left = || limit - start.elapsed().as_secs_f64();
            return enter_when_free(&tmux, &pane, entry, &typed, old_mark, left);
        }
    }
    Ok(false)
}

/// Press Enter after the text `typed` in the pane `pane`. While the pane waits for a person, press
/// nothing and look again, as long as `left` gives a time in seconds. After a dialog, the input
/// line must have the full text and no other text: the person can change it. `old_mark`: the pane
/// had the waiting mark before the text. True when it pressed Enter.
fn enter_when_free(
    tmux: &Tmux,
    pane: &PaneId,
    cli: &Cli,
    typed: &Typed,
    old_mark: bool,
    left: impl Fn() -> f64,
) -> Result<bool> {
    let mut asked = false;
    loop {
        std::thread::sleep(Duration::from_secs_f64(left().clamp(0.0, 0.3)));
        let look = send::look(tmux, pane, cli, typed, old_mark)?;
        // Also after a slow look: no Enter comes after the time limit.
        if left() <= 0.0 {
            return Ok(false);
        }
        if !look.stops && (!asked || look.whole) {
            tmux.send_enter(pane)?;
            return Ok(true);
        }
        asked = true;
    }
}

/// The pane option of the board pane (`docs/scenarios/board.md`).
pub const BOARD: &str = "@loopness-board";
/// The position of `BOARD` in the pane options of `agent_window`.
const BOARD_AT: usize = 4;

/// The window of the agents of a session, and the panes in it, in the order of the window. The
/// options of each pane: the agent, the state, the waiting mark, the CLI and the board mark.
pub fn agent_window(tmux: &Tmux, session: &str) -> Result<(String, Vec<PaneInfo>)> {
    let panes = tmux.panes(
        session,
        &[
            AGENT,
            crate::agentcli::STATE,
            crate::agentcli::WAITING,
            CLI,
            BOARD,
        ],
    )?;
    let Some(window) = panes
        .iter()
        .find(|pane| !pane.options[0].is_empty())
        .map(|pane| pane.window.clone())
    else {
        bail!("the session {session} has no agent pane");
    };
    let panes = panes
        .into_iter()
        .filter(|pane| pane.window == window)
        .collect();
    Ok((window, panes))
}

/// The pane option of a review box (`docs/scenarios/reviewers.md`): the box has the name of its
/// reviewer, and the AI agent CLI of the reviewer is in a hidden window.
pub const BOX: &str = "@loopness-box";

/// Each agent pane of each window of the session, with the options of `agent_window`. A review
/// box is not in the list, so a name gives the pane of the AI agent CLI: in the window of the
/// agents, or in a hidden window (a reviewer and its parts).
pub fn named_panes(tmux: &Tmux, session: &str) -> Result<Vec<PaneInfo>> {
    let mut panes = tmux.panes(
        session,
        &[
            AGENT,
            crate::agentcli::STATE,
            crate::agentcli::WAITING,
            CLI,
            BOARD,
            BOX,
        ],
    )?;
    panes.retain(|pane| !pane.options[0].is_empty() && pane.options[BOARD_AT + 1] != "1");
    for pane in &mut panes {
        pane.options.truncate(BOARD_AT + 1);
    }
    Ok(panes)
}

/// The panes of `named_panes` that wait for a person: the pane has the waiting mark, and its program
/// runs.
pub fn waiting_panes(tmux: &Tmux, session: &str) -> Result<Vec<PaneInfo>> {
    let mut panes = named_panes(tmux, session)?;
    panes.retain(|pane| pane.options[2] == "1" && !pane.dead);
    Ok(panes)
}

/// The style of the hidden window of the pane `pane`: a title line with the back button, and the
/// pane stays open when its program ends.
pub fn hidden_window(tmux: &Tmux, pane: &PaneId) -> Result<()> {
    let window = Scope::Window(&pane.0);
    tmux.set_option(window, "pane-border-status", "top")?;
    tmux.set_option(window, "pane-border-lines", "double")?;
    let format = if version_at_least(&tmux.version()?, ui::buttons::MIN_TMUX) {
        // A session from before the back button has no binding for it.
        ui::buttons::bind(tmux)?;
        ui::buttons::hidden_format()
    } else {
        // No buttons before tmux 3.7, and the status line is off: the title gives the keys.
        format!("{BORDER_FORMAT} · back: the tmux prefix, then l")
    };
    tmux.set_option(window, "pane-border-format", &format)?;
    tmux.set_option(window, "remain-on-exit", "on")
}

/// The board pane in the panes of `agent_window`.
pub fn board_of(panes: &[PaneInfo]) -> Option<&PaneInfo> {
    panes
        .iter()
        .find(|pane| pane.options.get(BOARD_AT).map(String::as_str) == Some("1"))
}

/// The panes of the layout rules: each pane of `agent_window` except the board. The board is a
/// side pane: it stays at the right of the Architect.
pub fn layout_panes(panes: &[PaneInfo]) -> Vec<PaneInfo> {
    panes
        .iter()
        .filter(|pane| pane.options.get(BOARD_AT).map(String::as_str) != Some("1"))
        .cloned()
        .collect()
}

/// The panes of the cell of the pane `id` in the layout: the pane, or the Architect and the board
/// at its right.
pub fn cell_of(panes: &[PaneInfo], id: u32) -> Vec<u32> {
    let architect = panes::pane_of(panes, "architect").map(|pane| panes::number(&pane.id));
    match board_of(panes) {
        Some(board) if architect == Some(id) => vec![id, panes::number(&board.id)],
        _ => vec![id],
    }
}

/// The tree with the Architect and the board as 1 cell.
pub fn grouped(tree: layout::Node, panes: &[PaneInfo]) -> layout::Node {
    let architect = panes::pane_of(panes, "architect").map(|pane| panes::number(&pane.id));
    match architect {
        Some(architect) => layout::group(tree, &cell_of(panes, architect)),
        None => tree,
    }
}

/// Give the window the layout of `tree`, scaled to the window. The tree must hold each pane of the
/// window. tmux gives the cells to the panes in the order of the window, so the panes get the order
/// of the tree first.
pub fn apply_tree(
    tmux: &Tmux,
    window: &str,
    tree: &mut layout::Node,
    width: usize,
    height: usize,
) -> Result<()> {
    layout::place(tree, 0, 0, width, height)?;
    let order = tmux
        .panes(window, &[])?
        .iter()
        .map(|pane| panes::number(&pane.id))
        .collect();
    for (a, b) in layout::swaps(order, &layout::panes(tree))? {
        tmux.swap(&PaneId(format!("%{a}")), &PaneId(format!("%{b}")))?;
    }
    tmux.select_layout(window, &layout::text(tree))
}

/// The project of `cwd` and the server, with a check that the session runs.
pub fn running(cwd: &Path) -> Result<(Project, Tmux)> {
    let project = project(cwd, None)?;
    let tmux = server_of(&project)?;
    Ok((project, tmux))
}

/// The server of the session of `project`, with a check that the session runs.
pub fn server_of(project: &Project) -> Result<Tmux> {
    let tmux = server()?;
    if !tmux.has_session(project.session())? {
        bail!(
            "the session {} does not run. `loopness` starts it.",
            project.session()
        );
    }
    Ok(tmux)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screen_that_takes_a_text() {
        let clis = catalog::clis_with(None).unwrap();
        let vibe = clis.get("vibe").unwrap();
        let rule = "─".repeat(40);
        let line = format!("{rule}\n> \n{rule}\n");
        assert!(takes_text(vibe, &line));
        assert!(!takes_text(vibe, ""));
        let failed = "Error: Failed to resume session: Session not found";
        assert!(!takes_text(vibe, &format!("{failed}\n{line}")));
        assert!(!takes_text(vibe, &format!("{line}Trust this folder?\n")));
    }
}
