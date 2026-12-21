//! The restore of a session from its workspace (`docs/scenarios/workspace.md`): each pane at its
//! place, and each AI agent CLI in its CLI session.

use crate::agentcli::screen::{InputState, input_state};
use crate::agentcli::{CLI_SESSION, MODEL, STATE};
use crate::catalog::{self, Cli, Clis};
use crate::config::Runtime;
use crate::messaging::log;
use crate::mux::{Mux, PaneId, PaneSpec, Tmux};
use crate::output::result;
use crate::session::panes::{self, HEIGHT};
use crate::session::workspace::{self, Kind, Pane, WORKED, Workspace};
use crate::session::{
    Project, agent_pane, agent_window, apply_tree, board_of, grid, layout, make, resume_pane,
    set_agent_options, start_first_run, start_job,
};
use anyhow::{Context, Result, bail};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

/// The time that the restore waits for the input line of each CLI that resumes a CLI session.
const RESUME_TIMEOUT: Duration = Duration::from_secs(30);
/// The same time for a pane with fewer rows than `INPUT_ROWS`, for example a minimized pane: it
/// cannot show its input line. A CLI that does not have the CLI session ends in less than 3 seconds
/// (`docs/cli-checks.md`).
const SMALL_TIMEOUT: Duration = Duration::from_secs(5);
/// The rows of an input line in its box.
const INPUT_ROWS: usize = 3;
/// The cause of the note of a reviewer: this slice does not restore it.
const REVIEWER_CAUSE: &str = "slice B restores the reviewers";

/// An agent pane that came back.
struct Opened<'a> {
    name: String,
    pane: PaneId,
    cli: &'a Cli,
    runtime: Runtime,
    saved: Option<&'a Pane>,
    /// The program with no resume arguments, while the pane resumes a CLI session.
    fresh: Option<PaneSpec>,
}

impl Opened<'_> {
    /// The label of the model that the CLI uses. A CLI that takes no model on a resume keeps the
    /// model of its CLI session: the label of the workspace. None: the label of the config.
    fn label(&self) -> Option<&str> {
        let resume = self.cli.resume.as_ref()?;
        let start = resume.start.as_ref().unwrap_or(&self.cli.start);
        if self.fresh.is_none() || start.model.is_some() {
            return None;
        }
        let label = self.saved.and_then(|saved| saved.options.get(MODEL));
        Some(label.map_or("", String::as_str))
    }
}

/// The state of a pane that resumes a CLI session.
#[derive(Debug, PartialEq, Eq)]
enum Resume {
    Waiting,
    Ready,
    Failed,
}

struct Restore<'a> {
    tmux: &'a Tmux,
    project: &'a Project,
    clis: &'a Clis,
    workspace: &'a Workspace,
    opened: Vec<Opened<'a>>,
    notes: Vec<String>,
}

/// Restore the session of `project` from `workspace`. No session of the project runs.
pub fn run(tmux: &Tmux, project: &Project, workspace: &Workspace) -> Result<()> {
    let clis = catalog::clis()?;
    let mut restore = Restore {
        tmux,
        project,
        clis: &clis,
        workspace,
        opened: Vec::new(),
        notes: Vec::new(),
    };
    restore.architect()?;
    restore.panes();
    // The job of the message comes before each step that can stop the restore.
    restore.message()?;
    restore.board()?;
    // The layout finds each pane by its agent name: the options come first.
    restore.options()?;
    if let Err(error) = restore.places() {
        let note = format!("the layout did not come back: {error:#}.");
        restore.notes.push(note);
    }
    workspace::set_ready(tmux, project)?;
    restore.check();
    let architect = &restore.opened[0];
    if architect.fresh.is_none() {
        start_first_run(tmux, project, &architect.pane, architect.cli)?;
    }
    restore.finish();
    Ok(())
}

impl<'a> Restore<'a> {
    /// The saved agent pane `name`.
    fn saved(&self, name: &str) -> Option<&'a Pane> {
        self.workspace
            .panes
            .iter()
            .find(|pane| pane.kind == Kind::Agent && pane.name == name)
    }

    /// The program of the pane of `agent`: with the resume arguments when the saved pane has a CLI
    /// session of the same CLI. Then the second program is the program with no resume arguments.
    fn program(
        &self,
        agent: &str,
        saved: Option<&Pane>,
    ) -> Result<(PaneSpec, Runtime, &'a Cli, Option<PaneSpec>)> {
        let (spec, runtime, cli) = agent_pane(self.tmux, self.project, self.clis, agent)?;
        let resumed = saved
            .filter(|saved| saved.cli == cli.key)
            .and_then(|saved| saved.session.as_deref())
            .and_then(|id| {
                resume_pane(
                    self.tmux,
                    self.project,
                    (cli, &runtime),
                    &spec.dir,
                    agent,
                    id,
                )
            });
        Ok(match resumed {
            Some(resumed) => (resumed, runtime, cli, Some(spec)),
            None => (spec, runtime, cli, None),
        })
    }

    /// Make the session with the pane of the Architect.
    fn architect(&mut self) -> Result<()> {
        let saved = self.saved("architect");
        let (spec, runtime, cli, fresh) = self.program("architect", saved)?;
        let pane = make(self.tmux, self.project, &spec, &runtime, cli)?;
        self.mark(&pane, saved)?;
        self.opened.push(Opened {
            name: "architect".to_string(),
            pane,
            cli,
            runtime,
            saved,
            fresh,
        });
        Ok(())
    }

    /// Mark the pane of an agent that worked at the stop, until the Architect gets the message.
    fn mark(&self, pane: &PaneId, saved: Option<&Pane>) -> Result<()> {
        if saved.is_some_and(Pane::worked) {
            self.tmux.set_pane_option(pane, WORKED, "1")?;
        }
        Ok(())
    }

    /// Start the job that types the message `RESTORED` into the Architect pane, when an agent worked
    /// at the stop.
    fn message(&self) -> Result<()> {
        let worked = self.workspace.worked();
        if worked.is_empty() {
            return Ok(());
        }
        // The Architect is the first pane: `run` opens it first.
        let architect = &self.opened[0];
        let state = self.project.state();
        let text = format!(
            "RESTORED {}: {} worked at the stop.",
            self.project.session(),
            worked.join(", ")
        );
        let args = [
            "restored",
            "--pane",
            &architect.pane.0,
            "--cli",
            &architect.cli.key,
            "--state",
            &state.to_string_lossy(),
            &text,
        ];
        start_job(self.tmux, &args)
    }

    /// Open the pane of each other agent of the workspace. A reviewer and a pane that cannot come
    /// back get a note.
    fn panes(&mut self) {
        let mut reviewers = BTreeSet::new();
        let workspace = self.workspace;
        for saved in &workspace.panes {
            let reviewer = match saved.kind {
                Kind::Agent if saved.name != "architect" => {
                    match self.open(saved) {
                        Ok(opened) => self.opened.push(opened),
                        Err(error) => self.notes.push(format!(
                            "{}: its pane did not come back: {error:#}.",
                            saved.name
                        )),
                    }
                    continue;
                }
                Kind::Box | Kind::Lead => saved.name.clone(),
                Kind::Part => saved
                    .options
                    .get(crate::session::reviewer::LEAD)
                    .cloned()
                    .unwrap_or_else(|| saved.name.clone()),
                Kind::Agent | Kind::Board => continue,
            };
            if reviewers.insert(reviewer.clone()) {
                self.notes.push(format!(
                    "{reviewer}: its pane did not come back: {REVIEWER_CAUSE}."
                ));
            }
        }
    }

    /// Open the pane of the saved agent pane `saved`.
    fn open(&self, saved: &'a Pane) -> Result<Opened<'a>> {
        let (spec, runtime, cli, fresh) = self.program(&saved.name, Some(saved))?;
        let (_, panes) = agent_window(self.tmux, self.project.session())?;
        let pane = panes::add(self.tmux, &panes, &spec)?;
        self.mark(&pane, Some(saved))?;
        Ok(Opened {
            name: saved.name.clone(),
            pane,
            cli,
            runtime,
            saved: Some(saved),
            fresh,
        })
    }

    /// Close the board pane that `make` opened when the workspace has no board.
    fn board(&self) -> Result<()> {
        if self
            .workspace
            .panes
            .iter()
            .any(|pane| pane.kind == Kind::Board)
        {
            return Ok(());
        }
        let (_, panes) = agent_window(self.tmux, self.project.session())?;
        board_of(&panes).map_or(Ok(()), |board| self.tmux.kill_pane(&board.id))
    }

    /// Give the window the layout of the workspace. The workspace can have no place for the
    /// Architect: its pane was closed, and a restore always opens it.
    fn arrange(&self, window: &str, numbers: &BTreeMap<String, u32>) -> Result<()> {
        let cell = &self.workspace.layout;
        let mut tree = grid::node_of(cell, numbers).context("the workspace has no pane")?;
        let placed = layout::panes(&tree);
        let missing: Vec<&str> = numbers
            .iter()
            .filter(|(_, number)| !placed.contains(number))
            .map(|(name, _)| name.as_str())
            .collect();
        if !missing.is_empty() {
            bail!("the workspace has no place for {}", missing.join(", "));
        }
        let (_, width, height) = self.tmux.layout(window)?;
        apply_tree(self.tmux, window, &mut tree, width, height)
    }

    /// Give the window the layout of the workspace, then the focus and the zoom, also with no
    /// layout: the panes then stay where they opened.
    fn places(&self) -> Result<()> {
        let (window, panes) = agent_window(self.tmux, self.project.session())?;
        let numbers: BTreeMap<String, u32> = panes
            .iter()
            .map(|pane| (grid::name(pane, &panes), panes::number(&pane.id)))
            .collect();
        let arranged = self.arrange(&window, &numbers);
        let pane_of = |name: &Option<String>| {
            name.as_ref()
                .and_then(|name| numbers.get(name))
                .map(|number| PaneId(format!("%{number}")))
        };
        pane_of(&self.workspace.focus).map_or(Ok(()), |pane| self.tmux.focus(&pane))?;
        pane_of(&self.workspace.zoom).map_or(Ok(()), |pane| self.tmux.zoom(&pane))?;
        arranged
    }

    /// The pane options of each agent pane: its title and model, the state `idle`, its height from
    /// before a minimize, and the ID of the CLI session that it resumes.
    fn options(&self) -> Result<()> {
        for opened in &self.opened {
            let pane = &opened.pane;
            set_agent_options(self.tmux, pane, &opened.name, &opened.runtime, opened.cli)?;
            if let Some(label) = opened.label() {
                self.tmux.set_pane_option(pane, MODEL, label)?;
            }
            self.tmux.set_pane_option(pane, STATE, "idle")?;
            let saved = opened.saved.map(|saved| &saved.options);
            if let Some(height) = saved.and_then(|options| options.get(HEIGHT)) {
                self.tmux.set_pane_option(pane, HEIGHT, height)?;
            }
            let session = opened.saved.and_then(|saved| saved.session.as_deref());
            if let (Some(_), Some(id)) = (&opened.fresh, session) {
                self.tmux.set_pane_option(pane, CLI_SESSION, id)?;
            }
        }
        Ok(())
    }

    /// The state of the pane of `opened`, which resumes a CLI session for the time `waited`.
    fn resume_state(&self, opened: &Opened, waited: Duration) -> Resume {
        let format = "#{pane_dead} #{pane_height}";
        let facts = self
            .tmux
            .display(&opened.pane.0, format)
            .unwrap_or_default();
        // A pane that is gone gives no facts.
        let Some(rows) = facts.strip_prefix("0 ") else {
            return Resume::Failed;
        };
        let small = rows.parse().is_ok_and(|rows: usize| rows < INPUT_ROWS);
        let limit = if small { SMALL_TIMEOUT } else { RESUME_TIMEOUT };
        let screen = self.tmux.capture(&opened.pane).unwrap_or_default();
        let resume = opened.cli.resume.as_ref();
        if resume.is_some_and(|resume| resume.failed(&screen)) {
            Resume::Failed
        } else if input_state(&opened.cli.screen, &screen) != InputState::Unknown || waited >= limit
        {
            Resume::Ready
        } else {
            Resume::Waiting
        }
    }

    /// Wait until each pane that resumes a CLI session shows its input line or a dialog. A pane
    /// whose CLI ended or shows that the resume failed starts again with a new CLI session.
    fn check(&mut self) {
        let start = Instant::now();
        let mut waiting: Vec<usize> = (0..self.opened.len())
            .filter(|index| self.opened[*index].fresh.is_some())
            .collect();
        while !waiting.is_empty() {
            std::thread::sleep(Duration::from_millis(250));
            let mut still = Vec::new();
            for index in waiting {
                match self.resume_state(&self.opened[index], start.elapsed()) {
                    Resume::Waiting => still.push(index),
                    Resume::Ready => {}
                    Resume::Failed => self.fresh_start(index),
                }
            }
            waiting = still;
        }
    }

    /// Start the CLI of the pane `index` again with a new CLI session, and with the model of the
    /// config.
    fn fresh_start(&mut self, index: usize) {
        let opened = &mut self.opened[index];
        let fresh = opened.fresh.take();
        let pane = &opened.pane;
        // The old ID goes first: the new CLI gives the ID of its new session.
        let _ = workspace::clear(self.tmux, pane, CLI_SESSION);
        let _ = set_agent_options(self.tmux, pane, &opened.name, &opened.runtime, opened.cli);
        let _ = fresh.map(|fresh| self.tmux.respawn(pane, &fresh));
    }

    /// The notes, the output and the loop log line of the restore.
    fn finish(self) {
        let session = self.project.session();
        for opened in self.opened.iter().filter(|opened| opened.fresh.is_none()) {
            result(
                "note",
                &format!(
                    "{}: its CLI session did not resume. A new CLI session started.",
                    opened.name
                ),
            );
        }
        for note in &self.notes {
            result("note", note);
        }
        let count = self.opened.len();
        result(
            "ok",
            &format!("The session {session} is restored: {count} agents."),
        );
        log::write(
            &self.project.state(),
            &format!("the session {session} is restored: {count} agents"),
        );
    }
}
