//! `loopness reviewer open|list|close` (`docs/scenarios/reviewers.md`): 1 reviewer of the agent
//! `codereview` for 1 review, with a clean context.
//!
//! The name of a reviewer is `codereview-<service>`, or `codereview-<NAME>`. The reviewer has 2
//! panes with that name: the lead, which runs the AI agent CLI of `codereview` in the folder of
//! `codereview` (`LOOPNESS_AGENT` = its name) in a hidden window, and the review box in the window
//! of the agents (`src/review/boxes.rs`). A service reports FIXED to `codereview`, and `send` gives
//! the message to the reviewer of that service. A reviewer reports REVIEW COMPLETE to the
//! Architect, and `send` marks its lead pane.

use crate::agentcli::TITLE;
use crate::agentcli::start::start_command;
use crate::catalog::{self, Clis};
use crate::messaging::log;
use crate::mux::{Mux, PaneId, PaneInfo, PaneSpec, Tmux};
use crate::output::result;
use crate::project::agent_folder;
use crate::review::numbers::{self, Event};
use crate::say;
use crate::session::panes::{self, number, pane_of};
use crate::session::{
    self, BOX, Project, agent_window, apply_tree, layout, named_panes, set_agent_options,
};
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The pane option of a reviewer pane: the services of its review, with a space between.
pub const REVIEW: &str = "@loopness-review";
/// The pane option with the time of the open, in seconds since 1970.
pub const OPENED: &str = "@loopness-review-opened";
/// The pane option that `send` sets when the reviewer sends REVIEW COMPLETE to the Architect.
pub const COMPLETE: &str = "@loopness-review-complete";
/// The pane option of a scheduled close: the start time of its job.
pub const SCHEDULED: &str = "@loopness-review-close";
/// The pane options of a part pane (`src/review/parts.rs`): its part, and the name of its lead.
pub const PART: &str = "@loopness-review-part";
pub const LEAD: &str = "@loopness-review-lead";
/// The pane options of a lead pane that `loopness review start` sets: the mode, its cause, and the
/// review folder of parts mode. The review box reads them.
pub const MODE: &str = "@loopness-review-mode";
pub const CAUSE: &str = "@loopness-review-cause";
pub const FOLDER: &str = "@loopness-review-folder";
/// The pane option of a part that worked at the stop of the session, until the runner tells it to
/// continue (`src/review/parts.rs`): `1`, or `new` when its CLI session did not resume.
pub const CONTINUE: &str = "@loopness-review-continue";
/// The pane options of a lead and of a part that a restore gives back with their value of before.
pub const KEPT: [&str; 8] = [REVIEW, OPENED, COMPLETE, PART, LEAD, MODE, CAUSE, FOLDER];
/// The start of the name of each reviewer.
pub const PREFIX: &str = crate::config::REVIEWER_PREFIX;
/// The text that starts the report of a reviewer to the Architect.
const REPORT: &str = "REVIEW COMPLETE";
/// The step and the limit of a scheduled close, in seconds. A test gives smaller values.
const ENV_STEP: &str = "LOOPNESS_REVIEW_CLOSE_STEP";
const ENV_LIMIT: &str = "LOOPNESS_REVIEW_CLOSE_LIMIT";
const STEP: f64 = 10.0;
const LIMIT: f64 = 1800.0;

/// A reviewer pane and the services of its review.
struct Reviewer<'a> {
    pane: &'a PaneInfo,
    services: Vec<String>,
}

fn name_of(pane: &PaneInfo) -> &str {
    pane.options.first().map_or("", String::as_str)
}

/// The services of the review of `pane`. Empty: the pane is not a reviewer pane.
fn services_of(tmux: &Tmux, pane: &PaneInfo) -> Vec<String> {
    tmux.pane_option(&pane.id, REVIEW)
        .ok()
        .flatten()
        .map(|text| text.split_whitespace().map(str::to_string).collect())
        .unwrap_or_default()
}

fn reviewers<'a>(tmux: &Tmux, panes: &'a [PaneInfo]) -> Vec<Reviewer<'a>> {
    panes
        .iter()
        .filter(|pane| name_of(pane).starts_with(PREFIX))
        .map(|pane| Reviewer {
            pane,
            services: services_of(tmux, pane),
        })
        .filter(|reviewer| !reviewer.services.is_empty())
        .collect()
}

/// The reviewer of `service`, for a message of that service to `codereview`.
pub fn reviewer_for(tmux: &Tmux, panes: &[PaneInfo], service: &str) -> Option<String> {
    reviewers(tmux, panes)
        .into_iter()
        .find(|reviewer| reviewer.services.iter().any(|name| name == service))
        .map(|reviewer| name_of(reviewer.pane).to_string())
}

/// True when `pane` is a reviewer pane.
pub fn is_reviewer(tmux: &Tmux, pane: &PaneInfo) -> bool {
    name_of(pane).starts_with(PREFIX) && !services_of(tmux, pane).is_empty()
}

/// The names of the reviewers with `service` in their review.
pub fn reviewers_of(tmux: &Tmux, panes: &[PaneInfo], service: &str) -> Vec<String> {
    reviewers(tmux, panes)
        .iter()
        .filter(|reviewer| reviewer.services.iter().any(|s| s == service))
        .map(|reviewer| name_of(reviewer.pane).to_string())
        .collect()
}

/// True when the reviewer `name` has `service` in its review.
pub fn reviews(tmux: &Tmux, panes: &[PaneInfo], name: &str, service: &str) -> bool {
    reviewers(tmux, panes).iter().any(|reviewer| {
        name_of(reviewer.pane) == name && reviewer.services.iter().any(|s| s == service)
    })
}

/// True when `text` is a REVIEW COMPLETE report: it starts with the words of the report, also
/// after a sign such as `[codereview-api]`.
pub fn is_report(text: &str) -> bool {
    unsigned(text).starts_with(REPORT)
}

/// `text` with no sign such as `[api]` at its start: the skills tell an agent to sign a message.
fn unsigned(text: &str) -> &str {
    let text = text.trim_start();
    text.strip_prefix('[')
        .and_then(|rest| rest.split_once(']'))
        .map_or(text, |(_, rest)| rest.trim_start())
}

/// Mark the pane of `sender` when it is a reviewer: it sent its REVIEW COMPLETE report `text`.
/// The `report` event has its findings and its verdict.
pub fn mark_report(
    project: &Project,
    tmux: &Tmux,
    panes: &[PaneInfo],
    sender: &str,
    text: &str,
) -> Result<()> {
    if let Some(pane) = pane_of(panes, sender).filter(|pane| is_reviewer(tmux, pane)) {
        tmux.set_pane_option(&pane.id, COMPLETE, "1")?;
        let mut event = Event::new("report", sender);
        (event.findings, event.verdict) = numbers::report_values(text);
        numbers::record(project, &event);
    }
    Ok(())
}

/// The event of a message that a reviewer got: its review (the call of the skill `codereview`, not the
/// prompt of a part) or a fix round of its service (`FIXED`).
pub fn record_message(
    project: &Project,
    tmux: &Tmux,
    clis: &Clis,
    recipient: &PaneInfo,
    text: &str,
) {
    if !is_reviewer(tmux, recipient) {
        return;
    }
    let text = unsigned(text);
    let review = clis.skill_calls(text).contains(&"codereview");
    let event = if review && text.split_whitespace().nth(1) != Some("part") {
        "dispatch"
    } else if text.starts_with("FIXED") {
        "fixed"
    } else {
        return;
    };
    numbers::record(project, &Event::new(event, name_of(recipient)));
}

/// True when the reviewer sent its REVIEW COMPLETE report: `send` marks the pane only when the
/// CLI of the Architect took the report. A command line on the screen is not a report: `send` can
/// refuse it, for example when the pane of the Architect waits for a person.
fn report_sent(tmux: &Tmux, pane: &PaneInfo) -> bool {
    tmux.pane_option(&pane.id, COMPLETE)
        .ok()
        .flatten()
        .as_deref()
        == Some("1")
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

/// An error when the reviewer `name` of the services `wanted` cannot open. The causes: a service
/// has a reviewer, or a pane has the name. `panes` are the panes of the agent window.
fn check_room(
    tmux: &Tmux,
    project: &Project,
    panes: &[PaneInfo],
    wanted: &[&str],
    name: &str,
) -> Result<()> {
    let named = named_panes(tmux, project.session())?;
    for reviewer in reviewers(tmux, &named) {
        let taken: Vec<&str> = wanted
            .iter()
            .copied()
            .filter(|service| reviewer.services.iter().any(|name| name == service))
            .collect();
        if !taken.is_empty() {
            bail!(
                "{} has the reviewer `{}` already. 1 service has 1 review at a time.",
                taken.join(", "),
                name_of(reviewer.pane)
            );
        }
    }
    if pane_of(&named, name).is_some() || pane_of(panes, name).is_some() {
        bail!("a pane with the name `{name}` exists. Give a different --name, or close it first.");
    }
    Ok(())
}

/// True when `name` is a name that `open` can give a reviewer.
pub fn is_name(name: &str) -> bool {
    name.starts_with(PREFIX)
        && name.len() <= 48
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// `loopness reviewer open SERVICE… [--name NAME]`.
pub fn open(cwd: &Path, services: &[String], name: Option<&str>) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let mut wanted: Vec<&str> = Vec::new();
    for service in services {
        if project.config.service(service).is_none() {
            let names: Vec<&str> = project
                .config
                .services
                .iter()
                .map(|service| service.name.as_str())
                .collect();
            bail!(
                "`{service}` is not a service of the project. The services: {}",
                names.join(", ")
            );
        }
        if !wanted.contains(&service.as_str()) {
            wanted.push(service);
        }
    }
    let name = format!("{PREFIX}{}", name.unwrap_or(&wanted.join("-")));
    if !is_name(&name) {
        bail!(
            "`{name}` is not a name of a pane. Use lower case letters, digits and `-`, 48 characters or fewer. Give a short --name."
        );
    }
    let (window, panes) = agent_window(&tmux, project.session())?;
    check_room(&tmux, &project, &panes, &wanted, &name)?;
    let clis = catalog::clis()?;
    let runtime = project.config.runtime("codereview", &clis)?;
    let cli = clis
        .get(&runtime.cli)
        .context("the runtime has a CLI of the catalog")?;
    let folder = agent_folder(&project.root, &project.config, "codereview")
        .context("the project has the agent codereview")?;
    if !folder.is_dir() {
        bail!(
            "the folder of `codereview` does not exist: {}. `loopness update` makes it.",
            folder.display()
        );
    }
    let tasks = crate::project::tasks_folder(&project.root);
    let home = crate::config::registry::home();
    let start = start_command(cli, &runtime, &folder, &tasks, &name, None, home.as_deref());
    let mut env = start.env;
    env.extend(project.environment(&tmux));
    let mut command = vec![start.program];
    command.extend(start.args);
    let spec = PaneSpec {
        dir: folder,
        command,
        env,
    };
    // The lead: in a hidden window, so the window of the person does not change.
    let lead = tmux.new_window(project.session(), &name, &spec)?;
    set_agent_options(&tmux, &lead, &name, &runtime, cli)?;
    session::hidden_window(&tmux, &lead)?;
    let title = title_of(&wanted, &cli.label);
    tmux.set_pane_option(&lead, TITLE, &title)?;
    tmux.set_pane_option(&lead, REVIEW, &wanted.join(" "))?;
    tmux.set_pane_option(&lead, OPENED, &now().to_string())?;
    // The box: the place of the reviewer in the grid, with its name.
    let before = tmux.layout(&window)?;
    let review_box = panes::add(&tmux, &panes, &box_program(&project, &tmux, &name)?).ok();
    if let Some(pane) = &review_box {
        set_box_options(&tmux, pane, &name, &title)?;
    }
    log::write(
        &project.state(),
        &format!("reviewer opened: {name} for {}", wanted.join(", ")),
    );
    let mut event = Event::new("opened", &name);
    event.services = wanted.iter().map(|service| service.to_string()).collect();
    numbers::record(&project, &event);
    result(
        "ok",
        &format!("Opened: the reviewer `{name}` for {}.", wanted.join(", ")),
    );
    match review_box {
        Some(pane) => {
            let at = (window.as_str(), &panes[..], before);
            place_box(&tmux, &project, at, &wanted, &pane, &name);
        }
        None => result("note", &no_box(&name)),
    }
    say!("The lead is in the hidden window {name}: `loopness focus {name}` shows it.");
    say!("{}", panes::wait(&tmux, &lead, &name, cli));
    // `send` changes `/codereview` into the skill call of the CLI. A skill call such as
    // `$codereview` in double quotes is a variable of the shell.
    say!("Send the review with: loopness send {name} \"/codereview …\"");
    Ok(())
}

/// Give the review box `pane` of the reviewer `name` its place, and print it. `at`: the window, with its
/// panes and its layout from before the box.
fn place_box(
    tmux: &Tmux,
    project: &Project,
    at: (&str, &[PaneInfo], (String, usize, usize)),
    services: &[&str],
    pane: &PaneId,
    name: &str,
) {
    let (window, panes, before) = at;
    let home = services
        .iter()
        .find_map(|service| pane_of(panes, service).filter(|pane| !pane.dead));
    let placed = match home {
        Some(home) => below(tmux, window, panes, before, home, pane).map(|()| {
            format!(
                "The review box is directly below the pane of {}.",
                name_of(home)
            )
        }),
        None => panes::place(tmux, project, window, panes, before, pane, name).map(|()| {
            format!(
                "No pane of {} is open: the review box has the place of a new pane.",
                services.join(", ")
            )
        }),
    };
    match placed {
        Ok(text) => say!("{text}"),
        Err(error) => result(
            "note",
            &format!(
                "{name}: the box did not get its place ({error:#}). `loopness position` can move it."
            ),
        ),
    }
}

/// The note of the reviewer `name` when the window has no space for its box.
pub fn no_box(name: &str) -> String {
    format!("{name}: the window has no space for the review box. The review works with no box.")
}

/// The title of the lead and of the review box: the services of the review and the CLI of the lead.
pub fn title_of(services: &[&str], cli: &str) -> String {
    let titles: Vec<String> = services
        .iter()
        .map(|service| service.to_uppercase())
        .collect();
    format!("REVIEW: {} · {cli}", titles.join(" + "))
}

/// The program of the review box of the reviewer `name`.
pub fn box_program(project: &Project, tmux: &Tmux, name: &str) -> Result<PaneSpec> {
    let program = std::env::current_exe().context("cannot find the loopness program")?;
    Ok(PaneSpec {
        dir: project.root.clone(),
        command: vec![
            program.to_string_lossy().into_owned(),
            "review".to_string(),
            "box".to_string(),
            name.to_string(),
        ],
        env: project.program_environment(tmux),
    })
}

/// Set the pane options of the review box `pane` of the reviewer `name`.
pub fn set_box_options(tmux: &Tmux, pane: &PaneId, name: &str, title: &str) -> Result<()> {
    tmux.set_pane_option(pane, crate::agentcli::AGENT, name)?;
    tmux.set_pane_option(pane, BOX, "1")?;
    tmux.set_pane_option(pane, TITLE, title)
}

/// Put the new pane directly below `home`, in its column. A pane below `home` goes down 1 row.
fn below(
    tmux: &Tmux,
    window: &str,
    panes: &[PaneInfo],
    before: (String, usize, usize),
    home: &PaneInfo,
    pane: &PaneId,
) -> Result<()> {
    let (text, width, height) = before;
    let tree = session::grouped(layout::parse(&text)?, panes);
    let mut tree = layout::stack_cell(
        tree,
        &session::cell_of(panes, number(&home.id)),
        number(pane),
        true,
    )?;
    apply_tree(tmux, window, &mut tree, width, height)
}

/// `loopness reviewer list`.
pub fn list(cwd: &Path) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let panes = named_panes(&tmux, project.session())?;
    let open_now = reviewers(&tmux, &panes);
    say!("Reviewers: {}", open_now.len());
    for reviewer in open_now {
        let pane = reviewer.pane;
        let state = match pane.options.get(1).map(String::as_str) {
            _ if pane.dead => "ended",
            Some("") | None => "-",
            Some(state) => state,
        };
        let minutes = tmux
            .pane_option(&pane.id, OPENED)
            .ok()
            .flatten()
            .and_then(|text| text.parse::<u64>().ok())
            .map_or("?".to_string(), |opened| {
                format!("{} min", now().saturating_sub(opened) / 60)
            });
        let mut done = if report_sent(&tmux, pane) {
            "REVIEW COMPLETE sent".to_string()
        } else {
            "review in work".to_string()
        };
        if scheduled(&tmux, pane).is_some() {
            done.push_str("  close scheduled");
        }
        say!(
            "  {}  services: {}  state: {state}  open: {minutes}  {done}",
            name_of(pane),
            reviewer.services.join(" ")
        );
    }
    Ok(())
}

/// `loopness reviewer close NAME [--force]`.
pub fn close(cwd: &Path, name: &str, force: bool) -> Result<()> {
    result("ok", &close_in(cwd, name, force)?);
    Ok(())
}

/// The close of a reviewer, for the command and for the close button of its box. The result is
/// the text for the person.
pub fn close_in(cwd: &Path, name: &str, force: bool) -> Result<String> {
    let (project, tmux) = session::running(cwd)?;
    let panes = named_panes(&tmux, project.session())?;
    let (_, grid) = agent_window(&tmux, project.session())?;
    if pane_of(&panes, name).is_none()
        && pane_of(&grid, name).is_some_and(|pane| is_box(&tmux, pane))
    {
        // The lead is gone, and its box stays: close the box.
        panes::close_pane(&project, &tmux, name, None)?;
        log::write(
            &project.state(),
            &format!("reviewer closed: {name} (its lead was gone)"),
        );
        closed(&project, name, true);
        return Ok(format!(
            "Closed: the box of the reviewer `{name}`. Its lead was gone."
        ));
    }
    let Some(pane) = pane_of(&panes, name) else {
        let names: Vec<&str> = reviewers(&tmux, &panes)
            .iter()
            .map(|reviewer| name_of(reviewer.pane))
            .collect();
        let names = if names.is_empty() {
            "none".to_string()
        } else {
            names.join(", ")
        };
        bail!("no pane with the name `{name}`. The reviewers: {names}");
    };
    if !is_reviewer(&tmux, pane) {
        bail!(
            "`{name}` is not a reviewer pane. `loopness reviewer close` closes only a pane that `loopness reviewer open` made."
        );
    }
    if !force {
        let busy = pane.options.get(1).map(String::as_str) == Some("busy") && !pane.dead;
        if !report_sent(&tmux, pane) {
            if busy {
                bail!(
                    "`{name}` is busy and sent no REVIEW COMPLETE report to the Architect: its review is in work. Use --force only to stop a review."
                );
            }
            bail!(
                "`{name}` sent no REVIEW COMPLETE report to the Architect: `loopness send` did not deliver one. See its pane with: loopness capture {name} 60. Use --force to close it with no report."
            );
        }
        if busy {
            schedule(&project, &tmux, pane, name)?;
            return Ok(format!(
                "Scheduled: the reviewer {name} closes when it is idle."
            ));
        }
    }
    close_all(&project, &tmux, pane, name)?;
    log::write(
        &project.state(),
        &format!(
            "reviewer closed: {name}{}",
            if force { " (forced)" } else { "" }
        ),
    );
    closed(&project, name, force);
    Ok(format!("Closed: the reviewer `{name}`."))
}

/// Close each pane of the reviewer `name`: stop its runner and its parts, close the window of the
/// lead, then the box. The column of the box gets its rows back.
fn close_all(project: &Project, tmux: &Tmux, lead: &PaneInfo, name: &str) -> Result<()> {
    let folder = tmux
        .pane_option(&lead.id, FOLDER)
        .ok()
        .flatten()
        .filter(|text| !text.is_empty())
        .map(PathBuf::from);
    crate::review::parts::stop(project, tmux, name, folder.as_deref())?;
    let (window, grid) = agent_window(tmux, project.session())?;
    if lead.window == window {
        // A reviewer pane of the window of the agents, as before the box (S8a): close the pane,
        // not the window of each agent.
        panes::close_pane(project, tmux, name, None)?;
        return Ok(());
    }
    tmux.kill_window(&lead.id)?;
    // A person can close the box by hand: then only the hidden windows close.
    if pane_of(&grid, name).is_some() {
        panes::close_pane(project, tmux, name, None)?;
    }
    Ok(())
}

/// The end of a review: its `closed` event, and the task index. A failure of the index stops no
/// close.
fn closed(project: &Project, name: &str, forced: bool) {
    let mut event = Event::new("closed", name);
    event.forced = forced;
    numbers::record(project, &event);
    let _ = crate::review::index::write(project);
}

/// True when `pane` is a review box.
fn is_box(tmux: &Tmux, pane: &PaneInfo) -> bool {
    tmux.pane_option(&pane.id, BOX).ok().flatten().as_deref() == Some("1")
}

/// The start time of the job of a scheduled close of `pane`, if it has one.
fn scheduled(tmux: &Tmux, pane: &PaneInfo) -> Option<f64> {
    tmux.pane_option(&pane.id, SCHEDULED)
        .ok()
        .flatten()
        .and_then(|text| text.parse().ok())
}

/// The limit of a scheduled close for a person: minutes from 60 seconds, else seconds.
pub fn limit_text(limit: f64) -> String {
    if limit >= 60.0 {
        format!("{} minutes", limit / 60.0)
    } else {
        format!("{limit} seconds")
    }
}

/// The seconds in the variable `variable`, or `default`. A test gives a shorter time with it.
pub(crate) fn seconds(variable: &str, default: f64) -> f64 {
    std::env::var(variable)
        .ok()
        .and_then(|text| text.parse::<f64>().ok())
        .filter(|value| *value > 0.0)
        .unwrap_or(default)
}

/// Start the job of a scheduled close in the tmux server (`job`).
fn schedule(project: &Project, tmux: &Tmux, pane: &PaneInfo, name: &str) -> Result<()> {
    let step = seconds(ENV_STEP, STEP);
    let limit = seconds(ENV_LIMIT, LIMIT);
    let time = now() as f64;
    if scheduled(tmux, pane).is_some_and(|start| time - start < limit + 3.0 * step) {
        return Ok(());
    }
    start_close(project, tmux, &pane.id, name)
}

/// Mark the lead pane `pane` of the reviewer `name`, and start the job of its scheduled close. A
/// restore of the session starts it again.
pub fn start_close(project: &Project, tmux: &Tmux, pane: &PaneId, name: &str) -> Result<()> {
    tmux.set_pane_option(pane, SCHEDULED, &now().to_string())?;
    job(
        project,
        tmux,
        &["reviewer", "close-when-idle", name],
        &[ENV_STEP, ENV_LIMIT],
        None,
    )
}

/// Start `loopness ARGS` as a job of the tmux server, in the root of the project. A job of the
/// server continues after this command ends, but it gets the environment of the server, not of
/// this command (tmux 3.7c). So the command line of the job gives the loopness variables, `PATH`,
/// `HOME`, `XDG_CONFIG_HOME`, the mark of a program command and the variables `extra`, as assignments
/// of `sh`: the `PATH` of the server can have no `env` program. The output goes to `output`, or nowhere.
///
/// tmux 3.7c expands the command as a format (`#S`, `#{...}`), so each `#` is doubled. A job that
/// fails or prints shows its end in view mode in a pane, also in the pane of an other project, for
/// example when the session stops while the job waits. So the job prints nothing and ends with 0.
pub(crate) fn job(
    project: &Project,
    tmux: &Tmux,
    args: &[&str],
    extra: &[&str],
    output: Option<&Path>,
) -> Result<()> {
    let program = std::env::current_exe().context("cannot find the loopness program")?;
    let mut variables: Vec<(String, String)> = project.program_environment(tmux);
    for variable in extra
        .iter()
        .copied()
        .chain(["PATH", "HOME", "XDG_CONFIG_HOME"])
    {
        if let Ok(value) = std::env::var(variable) {
            variables.push((variable.to_string(), value));
        }
    }
    let assignments: Vec<String> = variables
        .iter()
        .map(|(key, value)| format!("{key}={}", session::shell_quote(value)))
        .collect();
    let words: Vec<String> = args.iter().map(|arg| session::shell_quote(arg)).collect();
    let output = output.map_or("/dev/null".to_string(), |path| {
        session::shell_quote(&path.to_string_lossy())
    });
    let command = format!(
        "{{ cd {} && {} {} {}; }} >>{output} 2>&1; true",
        session::shell_quote(&project.root.to_string_lossy()),
        assignments.join(" "),
        session::shell_quote(&program.to_string_lossy()),
        words.join(" ")
    );
    tmux.run_background(&command.replace('#', "##"))
}

/// The hidden command `reviewer close-when-idle NAME`: the job of a scheduled close. Wait until the
/// reviewer is not busy, then close it. After the limit, close nothing. Stop at once when the pane
/// or its mark is gone. When the session stops, the job ends with an error that nobody sees.
pub fn close_when_idle(cwd: &Path, name: &str) -> Result<()> {
    let (project, tmux) = session::running(cwd)?;
    let step = seconds(ENV_STEP, STEP);
    let limit = seconds(ENV_LIMIT, LIMIT);
    let start = Instant::now();
    loop {
        let panes = named_panes(&tmux, project.session())?;
        let Some(pane) = pane_of(&panes, name) else {
            return Ok(());
        };
        if scheduled(&tmux, pane).is_none() {
            return Ok(());
        }
        let busy = pane.options.get(1).map(String::as_str) == Some("busy") && !pane.dead;
        if !busy {
            close_all(&project, &tmux, pane, name)?;
            log::write(
                &project.state(),
                &format!("reviewer {name} closed (scheduled)"),
            );
            closed(&project, name, false);
            return Ok(());
        }
        if start.elapsed().as_secs_f64() >= limit {
            tmux.set_pane_option(&pane.id, SCHEDULED, "")?;
            log::write(
                &project.state(),
                &format!(
                    "reviewer {name} still busy after {}; not closed",
                    limit_text(limit)
                ),
            );
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs_f64(step));
    }
}
