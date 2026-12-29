//! The restore of a session from its workspace (`docs/scenarios/workspace.md`): each pane at its
//! place, and each AI agent CLI in its CLI session.

use crate::agentcli::screen::{InputState, input_state};
use crate::agentcli::{CLI_SESSION, IDLE_SINCE, MODEL, STATE, TITLE};
use crate::catalog::{self, Cli, Clis};
use crate::config::Runtime;
use crate::messaging::log;
use crate::mux::{Mux, PaneId, PaneSpec, Tmux};
use crate::output::result;
use crate::review::parts::{self, State};
use crate::session::panes::{self, HEIGHT};
use crate::session::reviewer::{self, CONTINUE, FOLDER, LEAD, PART, REVIEW, SCHEDULED};
use crate::session::workspace::{self, Kind, Pane, WORKED, Workspace};
use crate::session::{
    Project, agent_window, apply_tree, board_of, grid, hidden_window, keyed_pane, layout, make,
    resume_pane, set_agent_options, start_first_run, start_job,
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

/// A pane with an AI agent CLI that came back: an agent, or the lead or a part of a reviewer.
struct Opened<'a> {
    name: String,
    pane: PaneId,
    cli: &'a Cli,
    runtime: Runtime,
    saved: Option<&'a Pane>,
    /// The program with no resume arguments, while the pane resumes a CLI session.
    fresh: Option<PaneSpec>,
    /// The title of a lead or of a part.
    title: Option<String>,
    /// A part that the runner of its review tells to continue.
    continues: bool,
}

/// A review box that came back. Its program starts after the layout.
struct ReviewBox<'a> {
    pane: PaneId,
    saved: &'a Pane,
}

impl Opened<'_> {
    /// The value of the pane option `name` at the stop, or an empty text.
    fn option(&self, name: &str) -> &str {
        self.saved.map_or("", |saved| saved.option(name))
    }

    /// Set the options of the agent of the pane: its name, its CLI, its title and its model.
    fn set_agent(&self, tmux: &Tmux) -> Result<()> {
        set_agent_options(tmux, &self.pane, &self.name, &self.runtime, self.cli)?;
        self.title.as_ref().map_or(Ok(()), |title| {
            tmux.set_pane_option(&self.pane, TITLE, title)
        })
    }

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

/// The name of the reviewer of a lead, a box or a part.
fn reviewer_of(saved: &Pane) -> &str {
    match saved.kind {
        Kind::Part => saved.option(LEAD),
        _ => &saved.name,
    }
}

/// The title of the lead `saved`. An error when it is not the lead of a review: a person can
/// change the workspace, and `reviewer close` closes only a reviewer.
fn lead_title(saved: &Pane, cli: &Cli) -> Result<String> {
    if !reviewer::is_name(&saved.name) {
        bail!("it is not the name of a reviewer");
    }
    let services: Vec<&str> = saved.option(REVIEW).split_whitespace().collect();
    if services.is_empty() {
        bail!("the workspace does not have the services of its review");
    }
    Ok(reviewer::title_of(&services, &cli.label))
}

/// The title of the part `saved`. An error when it does not have the name of a part of its lead: a
/// message goes to the first pane with a name, and a part must not get the messages of a service.
fn part_title(saved: &Pane) -> Result<String> {
    let (lead, part) = (saved.option(LEAD), saved.option(PART));
    if saved.name != format!("{lead}-{part}") {
        bail!("it is not the name of a part");
    }
    Ok(parts::part_title(part, lead))
}

struct Restore<'a> {
    tmux: &'a Tmux,
    project: &'a Project,
    clis: &'a Clis,
    workspace: &'a Workspace,
    opened: Vec<Opened<'a>>,
    boxes: Vec<ReviewBox<'a>>,
    /// The review of each lead whose runner did not end before the stop.
    reviews: BTreeMap<&'a str, State>,
    /// The leads whose review folder has a problem: no review continues, and the lead does not get
    /// the option of the folder. The review box and the close of the reviewer use the option.
    refused: BTreeSet<&'a str>,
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
        boxes: Vec::new(),
        reviews: BTreeMap::new(),
        refused: BTreeSet::new(),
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
    restore.start_boxes()?;
    // The jobs of the reviews come before the wait for the CLIs, which a person can stop.
    restore.start_reviews()?;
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

    /// The program of the pane `name` with the runtime `key`, in the folder of `agent`: with the resume arguments
    /// when the saved pane has a CLI session of the same CLI. Then the second program is the program
    /// with no resume arguments.
    fn program(
        &self,
        name: &str,
        (key, agent): (&str, &str),
        saved: Option<&Pane>,
    ) -> Result<(PaneSpec, Runtime, &'a Cli, Option<PaneSpec>)> {
        let (spec, runtime, cli) =
            keyed_pane(self.tmux, self.project, self.clis, name, key, agent)?;
        let resumed = saved
            .filter(|saved| saved.cli == cli.key)
            .and_then(|saved| saved.session.as_deref())
            .and_then(|id| {
                resume_pane(
                    self.tmux,
                    self.project,
                    (cli, &runtime),
                    &spec.dir,
                    name,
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
        let (spec, runtime, cli, fresh) =
            self.program("architect", ("architect", "architect"), saved)?;
        let pane = make(self.tmux, self.project, &spec, &runtime, cli)?;
        self.mark(&pane, saved)?;
        self.opened.push(Opened {
            name: "architect".to_string(),
            pane,
            cli,
            runtime,
            saved,
            fresh,
            title: None,
            continues: false,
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

    /// Open each other pane of the workspace, first the leads: a box and a part come back only with
    /// their lead. A pane that cannot come back gets a note, and a reviewer gets 1 note.
    fn panes(&mut self) {
        let workspace = self.workspace;
        let (leads, others): (Vec<_>, Vec<_>) = workspace
            .panes
            .iter()
            .filter(|pane| pane.kind != Kind::Board && pane.name != "architect")
            .partition(|pane| pane.kind == Kind::Lead);
        let mut noted = BTreeSet::new();
        for saved in leads.into_iter().chain(others) {
            if let Err(error) = self.open(saved) {
                let name = if self.has_lead(saved) {
                    saved.name.as_str()
                } else {
                    reviewer_of(saved)
                };
                if noted.insert(name) {
                    let note = format!("{name}: its pane did not come back: {error:#}.");
                    self.notes.push(note);
                }
            }
        }
    }

    /// False for a box or a part whose lead did not come back.
    fn has_lead(&self, saved: &Pane) -> bool {
        !matches!(saved.kind, Kind::Box | Kind::Part) || self.lead(reviewer_of(saved)).is_some()
    }

    /// The lead of the reviewer `name` that came back.
    fn lead(&self, name: &str) -> Option<&Opened<'a>> {
        self.opened.iter().find(|opened| {
            opened.name == name && opened.saved.is_some_and(|saved| saved.kind == Kind::Lead)
        })
    }

    /// Open the saved pane `saved`.
    fn open(&mut self, saved: &'a Pane) -> Result<()> {
        if !self.has_lead(saved) {
            bail!("the workspace does not have its lead");
        }
        match saved.kind {
            Kind::Box => self.open_box(saved),
            Kind::Part if self.waits(saved) => Ok(()),
            _ => self.open_cli(saved),
        }
    }

    /// True for a part that waited at the stop: its start was not complete. The runner starts it.
    fn waits(&self, saved: &Pane) -> bool {
        self.reviews
            .get(saved.option(LEAD))
            .is_some_and(|state| parts::step_status(state, saved.option(PART)) == "waiting")
    }

    /// Open the pane of the review box `saved` with an empty program. The box gives its pane the
    /// height of its rows at its start, and that would change the layout during the restore. So its
    /// program starts after the layout.
    fn open_box(&mut self, saved: &'a Pane) -> Result<()> {
        let empty = PaneSpec {
            dir: self.project.root.clone(),
            command: ["sh", "-c", ":"].map(str::to_string).to_vec(),
            env: Vec::new(),
        };
        let (_, panes) = agent_window(self.tmux, self.project.session())?;
        let Ok(pane) = panes::add(self.tmux, &panes, &empty) else {
            self.notes.push(reviewer::no_box(&saved.name));
            return Ok(());
        };
        let title = self.lead(&saved.name).and_then(|lead| lead.title.as_ref());
        let title = title.map_or("", String::as_str);
        reviewer::set_box_options(self.tmux, &pane, &saved.name, title)?;
        self.tmux
            .set_pane_option(&pane, HEIGHT, saved.option(HEIGHT))?;
        self.boxes.push(ReviewBox { pane, saved });
        Ok(())
    }

    /// Start the program of each review box.
    fn start_boxes(&self) -> Result<()> {
        for review_box in &self.boxes {
            let name = &review_box.saved.name;
            let spec = reviewer::box_program(self.project, self.tmux, name)?;
            self.tmux.respawn(&review_box.pane, &spec)?;
        }
        Ok(())
    }

    /// Open the saved pane `saved` with its AI agent CLI: an agent in the window of the agents, and a
    /// lead or a part in a hidden window.
    fn open_cli(&mut self, saved: &'a Pane) -> Result<()> {
        let (spec, runtime, cli, fresh) =
            self.program(&saved.name, (&saved.key(), saved.agent()), Some(saved))?;
        let title = match saved.kind {
            Kind::Lead => Some(lead_title(saved, cli)?),
            Kind::Part => Some(part_title(saved)?),
            _ => None,
        };
        let session = self.project.session();
        let pane = if title.is_some() {
            let pane = self.tmux.new_window(session, &saved.name, &spec)?;
            hidden_window(self.tmux, &pane)?;
            pane
        } else {
            let (_, panes) = agent_window(self.tmux, session)?;
            panes::add(self.tmux, &panes, &spec)?
        };
        self.mark(&pane, Some(saved))?;
        self.review(saved);
        self.opened.push(Opened {
            name: saved.name.clone(),
            pane,
            cli,
            runtime,
            saved: Some(saved),
            fresh,
            title,
            continues: false,
        });
        Ok(())
    }

    /// Keep the review of the lead `saved` when its runner did not end before the stop. A review that
    /// cannot continue gets a note. A pane of a different kind has no folder of a review.
    fn review(&mut self, saved: &'a Pane) {
        match parts::unfinished(self.project, &saved.name, saved.option(FOLDER)) {
            Ok(Some(state)) => {
                self.reviews.insert(&saved.name, state);
            }
            Ok(None) => {}
            Err(error) => {
                self.refused.insert(&saved.name);
                let note = format!("{}: its review did not continue: {error:#}.", saved.name);
                self.notes.push(note);
            }
        }
    }

    /// Start the runner of each review that did not end before the stop, and each scheduled close.
    fn start_reviews(&mut self) -> Result<()> {
        for opened in &mut self.opened {
            let running = self
                .reviews
                .get(opened.option(LEAD))
                .map(|state| parts::step_status(state, opened.option(PART)));
            if running == Some("running") {
                // A part whose CLI session is new, now or at the restore before.
                let new = opened.fresh.is_none() || opened.option(CONTINUE) == "new";
                let mark = if new { "new" } else { "1" };
                self.tmux.set_pane_option(&opened.pane, CONTINUE, mark)?;
                opened.continues = true;
            }
        }
        for opened in &self.opened {
            if self.reviews.contains_key(opened.name.as_str()) {
                let folder = opened.option(FOLDER);
                parts::start_runner(self.project, self.tmux, folder)?;
            }
            if !opened.option(SCHEDULED).is_empty() {
                reviewer::start_close(self.project, self.tmux, &opened.pane, &opened.name)?;
            }
        }
        Ok(())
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

    /// The pane options of each pane with a CLI: its title and model, the state `idle` from now, the
    /// options of its review, its height from before a minimize, and the ID of the CLI session that
    /// it resumes.
    fn options(&self) -> Result<()> {
        for opened in &self.opened {
            let pane = &opened.pane;
            opened.set_agent(self.tmux)?;
            if let Some(label) = opened.label() {
                self.tmux.set_pane_option(pane, MODEL, label)?;
            }
            self.tmux.set_pane_option(pane, STATE, "idle")?;
            // The idle time of a reviewer starts again (`src/board/idle.rs`).
            let now = crate::review::parts::now().to_string();
            self.tmux.set_pane_option(pane, IDLE_SINCE, &now)?;
            for name in reviewer::KEPT.into_iter().chain([HEIGHT]) {
                let refused = name == FOLDER && self.refused.contains(opened.name.as_str());
                if !refused && !opened.option(name).is_empty() {
                    self.tmux.set_pane_option(pane, name, opened.option(name))?;
                }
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
        // A pane that is gone gives no facts (tmux 3.7c: 1 space): its review closed it, or a person.
        if facts.trim().is_empty() {
            return Resume::Ready;
        }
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
        let _ = opened.set_agent(self.tmux);
        if opened.continues {
            // The runner gives the new CLI session the prompt of the part.
            let _ = self.tmux.set_pane_option(pane, CONTINUE, "new");
        }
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
