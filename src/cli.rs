//! The command line of loopness.

use crate::board::Status;
use crate::config::Ship;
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
    /// Stop the session of the project, or of the work.
    #[arg(long)]
    pub stop: bool,
    /// Start the session of the work NAME, or attach to it: a git worktree for each repository.
    /// The work opens first: `loopness work open NAME`.
    #[arg(long, value_name = "NAME")]
    pub work: Option<String>,
    /// Close the work: `loopness work close NAME`.
    #[arg(long, requires = "work", conflicts_with_all = ["stop", "no_attach"])]
    pub close: bool,
    /// Start a new session with only the Architect and the board, and forget the workspace of the
    /// session before. With no `--new`, a start restores the workspace.
    #[arg(long, conflicts_with_all = ["stop", "close"])]
    pub new: bool,
    /// Give the session its own ship way: who commits and merges after SHIP. loopness.toml does not
    /// change.
    #[arg(long, value_enum, value_name = "WAY", conflicts_with_all = ["stop", "close"])]
    pub ship: Option<Ship>,
}

/// The commands of loopness, in 5 groups. The help shows the commands of each group as commands
/// of loopness, in the order of the groups.
#[derive(Debug, Subcommand)]
pub enum Command {
    #[command(flatten)]
    Setup(SetupCommand),
    #[command(flatten)]
    Project(ProjectCommand),
    #[command(flatten)]
    Session(SessionCommand),
    #[command(flatten)]
    Message(MessageCommand),
    #[command(flatten)]
    Loop(LoopCommand),
}

/// The commands of the setup: check the system, make, change or update the project, list the
/// projects, and update loopness.
#[derive(Debug, Subcommand)]
pub enum SetupCommand {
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
        /// Record that /loopness-init ran: the next session does not type it. Change nothing else.
        #[arg(long, conflicts_with_all = ["answers", "dry_run"])]
        done: bool,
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
    /// Install the newest release of loopness with its installer. A program of Homebrew or of
    /// cargo gets its update command.
    SelfUpdate,
}

/// The commands of the services, the packs, the facts and the agents of the project.
#[derive(Debug, Subcommand)]
pub enum ProjectCommand {
    /// Add, list or remove the services of the project.
    Service {
        #[command(subcommand)]
        action: ServiceAction,
    },
    /// The optional packs: list them, turn them on or off, and set their values.
    Pack {
        #[command(subcommand)]
        action: PackAction,
    },
    /// The changes that wait for a release (the pack `release-status`).
    Release {
        #[command(subcommand)]
        action: ReleaseAction,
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

/// The commands of the panes and the reviews in the session.
#[derive(Debug, Subcommand)]
pub enum SessionCommand {
    /// Open, close or list the panes of the agents in the session.
    Pane {
        #[command(subcommand)]
        action: PaneAction,
    },
    /// Open, close or list the reviewer panes: 1 pane of codereview for 1 review.
    Reviewer {
        #[command(subcommand)]
        action: ReviewerAction,
    },
    /// Show the numbers of the reviews. The agents also run their reviews with it.
    Review {
        #[command(subcommand)]
        action: ReviewAction,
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
}

/// The commands of the messages, the board and the loop log.
#[derive(Debug, Subcommand)]
pub enum MessageCommand {
    /// Send a message to the pane of an agent, and make sure that its CLI took it.
    ///
    /// Exit codes: 0 = submitted, 3 = the text is still in the input line, or a dialog came after
    /// the text and `send` pressed no Enter in it, 4 = nothing typed: the pane waits for a
    /// person or its input line has text, 5 = nothing typed: a /teamwork message to a service with
    /// uncommitted files, 6 = nothing typed: the CLI of the pane ended, 7 = nothing typed: the
    /// ship rules refuse the message, 2 = an error.
    Send {
        /// Send a /teamwork message also when the service has uncommitted files.
        #[arg(long)]
        allow_dirty: bool,
        /// The agent.
        agent: String,
        /// The message.
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        text: Vec<String>,
    },
    /// Send a message to each agent pane except your own.
    ///
    /// Exit codes: 0 = submitted, 3 = a text is still in an input line, or a dialog came after a
    /// text and `broadcast` pressed no Enter in it, 4 = a pane got no text, 7 = nothing typed: the
    /// ship rules refuse the message, 2 = an error.
    Broadcast {
        /// The message.
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        text: Vec<String>,
    },
    /// Print the last lines of the pane of an agent. It types nothing.
    Capture {
        /// The agent.
        agent: String,
        /// The number of lines.
        #[arg(default_value_t = 200)]
        lines: usize,
    },
    /// Make the pane of an agent the active pane.
    Focus {
        /// The agent.
        agent: String,
    },
    /// Add, change and show the tasks of the board, and open or close the board pane.
    Board {
        #[command(subcommand)]
        action: BoardAction,
    },
    /// Show or merge the pull request of a service in the ship loop.
    Pr {
        #[command(subcommand)]
        action: PrAction,
    },
    /// Print the loop log, or show it in a popup.
    Log {
        /// Show the log in a popup in the terminal of the session.
        #[arg(long)]
        popup: bool,
        /// A line to add to the log.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        text: Vec<String>,
    },
}

/// The commands of the gate, the works and exec. Also the hidden commands of the buttons of a title
/// line, of the popups and of the first run.
#[derive(Debug, Subcommand)]
pub enum LoopCommand {
    /// Run the tool checks of a review, with no AI: lint, format, types and tests of the service
    /// profile. Only a problem on a changed line makes the gate red.
    Gate {
        /// The service.
        service: String,
        /// The changed lines against this git commit.
        #[arg(long, default_value = "HEAD")]
        base: String,
        /// Only these checks, with a comma between them: lint, format, types, tests.
        #[arg(long)]
        only: Option<String>,
        /// Write gate.md and gate.json into this folder, and print 1 line.
        #[arg(long)]
        out: Option<std::path::PathBuf>,
        /// Print the report as JSON.
        #[arg(long, conflicts_with = "out")]
        json: bool,
    },
    /// Open, close, sync or list the works: a second session for 1 task, with a git worktree for each
    /// repository.
    Work {
        #[command(subcommand)]
        action: WorkAction,
    },
    /// Run a command for a service: on this computer or in Docker, as its exec mode says.
    Exec {
        /// The service. The default is the service of this pane.
        #[arg(long)]
        agent: Option<String>,
        /// Print the command, and do not run it.
        #[arg(long)]
        print: bool,
        /// The command and its arguments.
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        command: Vec<String>,
    },
    /// A click on a button of a title line.
    #[command(hide = true)]
    Button {
        action: crate::ui::buttons::Action,
        pane: String,
        client: String,
    },
    /// A right-click on a button of a title line: its tooltip.
    #[command(hide = true)]
    Tooltip {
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
    /// The watcher of the workspace of a session: it writes the workspace when it changed.
    #[command(hide = true)]
    WorkspaceWatch {
        #[arg(long)]
        root: PathBuf,
        #[arg(long)]
        work: Option<String>,
    },
    /// 1 run of the model command of a CLI, for its kept model list.
    #[command(hide = true)]
    ModelCheck {
        cli: String,
        /// The limit in milliseconds.
        limit: u64,
        /// The time of the last run that the caller saw.
        seen: u64,
    },
    /// After a restore: type the message RESTORED into the Architect pane.
    #[command(hide = true)]
    Restored {
        #[arg(long)]
        pane: String,
        #[arg(long)]
        cli: String,
        #[arg(long)]
        state: PathBuf,
        text: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum PrAction {
    /// Show the pull request of the branch of a service: its head commit, its checks, and if GitHub
    /// can merge it.
    Status {
        /// The service. The default is each service with a task of the status `pr`.
        service: Option<String>,
    },
    /// Merge the pull request of a service, and end its tasks of the status `pr`. Only the Architect
    /// runs it.
    ///
    /// Exit codes: 0 = merged, 2 = the command refused or failed. A second run is safe.
    Merge {
        /// The service.
        service: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum BoardAction {
    /// Add a task. The output is its ID.
    Add {
        /// The service of the task.
        service: String,
        title: String,
        /// The description.
        #[arg(short, long)]
        desc: Option<String>,
        #[arg(short, long, value_enum, default_value = "planned")]
        status: Status,
        /// The folder of the task bundle.
        #[arg(short, long)]
        bundle: Option<String>,
        #[arg(short, long)]
        note: Option<String>,
    },
    /// Change the status of a task. Only a task with the status `ship` can get `pr`, with the
    /// conditions of a ship dispatch.
    Set {
        id: String,
        #[arg(value_enum)]
        status: Status,
        #[arg(short, long)]
        note: Option<String>,
    },
    /// Change the text of a task. Only the given fields change.
    Edit {
        id: String,
        #[arg(short, long)]
        title: Option<String>,
        #[arg(short, long)]
        desc: Option<String>,
        #[arg(long)]
        service: Option<String>,
        #[arg(short, long)]
        bundle: Option<String>,
        #[arg(short, long)]
        note: Option<String>,
    },
    /// Remove a task.
    Rm { id: String },
    /// Move each task to the archive.
    Clear,
    /// Print the board as text.
    List {
        /// Print the board file.
        #[arg(long)]
        json: bool,
    },
    /// Show the board and the service list 1 time.
    Show,
    /// Check the SHIP tasks for their commit now. The board pane checks each 30 seconds.
    Check,
    /// Open or close the board pane.
    Pane {
        #[arg(value_enum, default_value = "open")]
        action: BoardPaneAction,
    },
    /// The program of the board pane.
    #[command(hide = true)]
    Watch,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum BoardPaneAction {
    Open,
    Close,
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
pub enum ReviewerAction {
    /// Open a reviewer pane for 1 review, and start the AI agent CLI of codereview in it.
    Open {
        /// The service of the review. Give more than 1 when the services depend on each other.
        #[arg(required = true)]
        services: Vec<String>,
        /// The name after `codereview-`. The default is the names of the services.
        #[arg(long)]
        name: Option<String>,
    },
    /// List the reviewer panes.
    List,
    /// Close a reviewer pane after its REVIEW COMPLETE report. A busy reviewer closes later.
    Close {
        /// The name of the reviewer, for example codereview-api.
        name: String,
        /// Close a reviewer that is busy or that sent no REVIEW COMPLETE.
        #[arg(long)]
        force: bool,
    },
    /// The job of a scheduled close.
    #[command(hide = true)]
    CloseWhenIdle { name: String },
}

#[derive(Debug, Subcommand)]
pub enum ReviewAction {
    /// Select the mode of the review of the lead in this pane. In parts mode, start the runner.
    Start {
        /// The services of the review.
        #[arg(required = true)]
        services: Vec<String>,
        /// The review folder: a name under tasks/ of the codereview folder, or a path.
        #[arg(long)]
        folder: String,
        /// The task bundle of the Architect. Its scenarios.md starts the scenarios part.
        #[arg(long)]
        bundle: Option<std::path::PathBuf>,
        /// The plan of a service. Give it more than 1 time for more services.
        #[arg(long)]
        plan: Vec<std::path::PathBuf>,
        /// The parts that do not apply, with a comma between them: correctness, scenarios, tests, security.
        #[arg(long)]
        skip: Option<String>,
        /// The changed lines against this git commit.
        #[arg(long, default_value = "HEAD")]
        base: String,
        /// Parts mode, also when loopness.toml says solo.
        #[arg(long, conflicts_with = "solo")]
        parts: bool,
        /// Solo mode.
        #[arg(long)]
        solo: bool,
    },
    /// Wait for the gate of a review, for a part. Exit 0: green or incomplete, 3: red, 5: it still runs.
    WaitGate {
        /// The review folder.
        folder: String,
        /// The longest wait, in seconds.
        #[arg(long, default_value_t = 100)]
        seconds: u64,
    },
    /// Show the state of the gate and of each part of a review.
    Status {
        /// The review folder.
        folder: String,
    },
    /// Stop the runner of a review, and close its part windows.
    Stop {
        /// The review folder.
        folder: String,
    },
    /// Show the numbers of the reviews: the time, the fix rounds, the findings and the verdict.
    Numbers {
        /// Only the reviews from this date (YYYY-MM-DD, UTC).
        #[arg(long)]
        since: Option<String>,
        /// Print the numbers as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Write tasks/INDEX.md of the codereview folder: 1 line for each past review.
    Index,
    /// The runner of parts mode.
    #[command(hide = true)]
    Run { folder: String },
    /// The program of the review box of a reviewer.
    #[command(hide = true)]
    Box { lead: String },
}

#[derive(Debug, Subcommand)]
pub enum WorkAction {
    /// Make the work, and give it the worktree of the repository of each service.
    Open {
        /// The name of the work: lower case letters, digits, `-` and `_`.
        name: String,
        /// The services. A click on a service in the board of the work adds it later.
        services: Vec<String>,
    },
    /// Stop the session of the work, and remove each worktree that holds no work.
    Close { name: String },
    /// Close the panes of the worktree of a service, and remove the worktree.
    Remove { name: String, service: String },
    /// Bring the branch of each worktree forward to the base branch on origin: a fast-forward only.
    Sync {
        name: String,
        /// Only the worktrees of these services.
        services: Vec<String>,
        /// Make a merge commit when a fast-forward is not possible.
        #[arg(long)]
        merge: bool,
        /// Print 1 JSON line for each event of the sync: the sync popup of the board reads them.
        #[arg(long, hide = true)]
        events: bool,
    },
    /// List the works, their sessions and their worktrees.
    List,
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
pub enum PackAction {
    /// Show each pack: on or off, and what it does.
    List,
    /// Show a pack: on or off, the MCP server of its vendor and its values.
    Show {
        /// The name of the pack.
        name: String,
    },
    /// Turn a pack on. `loopness update` then installs its skills.
    On {
        /// The name of the pack.
        name: String,
    },
    /// Turn a pack off. `loopness update` then removes its skills.
    Off {
        /// The name of the pack.
        name: String,
    },
    /// Set a value of a pack. With no value, remove the value.
    Set {
        /// The name of the pack.
        name: String,
        /// The key of the value, for example `organization` or `projects.api.prod`.
        key: String,
        /// The value. A list of services takes commas: `api,worker`.
        value: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum ReleaseAction {
    /// Show the changes of each service that wait for a release: the commits, the files and the
    /// signals of the deploy order.
    Status,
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
    /// Set the language and the commands of the checks of a service: the service profile. Each
    /// command is a line for `sh -c`. An empty value removes the language or a command.
    Set {
        /// The name of the service.
        name: String,
        /// The main language: a key of the language catalog. It selects the language pack.
        #[arg(long)]
        language: Option<String>,
        /// The command of the lint check.
        #[arg(long)]
        lint: Option<String>,
        /// The command of the format check. It changes no file.
        #[arg(long)]
        format: Option<String>,
        /// The command of the type check.
        #[arg(long)]
        types: Option<String>,
        /// The command of the tests.
        #[arg(long)]
        tests: Option<String>,
        /// The command of the tests with the coverage report.
        #[arg(long)]
        coverage: Option<String>,
        /// The file that the coverage command writes, from the place where it runs.
        #[arg(long)]
        coverage_report: Option<String>,
    },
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
