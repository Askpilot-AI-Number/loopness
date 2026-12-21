//! The ship rules (`docs/scenarios/ship.md`): who can send a ship dispatch, which skills only a person
//! starts, and which task can get the status `pr`.

use crate::board::git::repository;
use crate::board::{Item, Status, pull};
use crate::catalog::Clis;
use crate::config::{Service, Ship};
use crate::messaging::log;
use crate::session::Project;
use anyhow::{Result, bail};

/// The skill of a ship dispatch.
const SHIP: &str = "shiploop";
/// The git skills that only a person starts.
const PERSON: [&str; 4] = ["gitpush", "gitbranchpush", "gitpr", "gitbranchpr"];

/// True when the first word of `text` is the call of the skill `name`, in the form of a CLI of the
/// catalog: for example `/<name>`, or `$<name>` for Codex.
fn calls(clis: &Clis, text: &str, name: &str) -> bool {
    let first = text.split_whitespace().next();
    clis.clis
        .iter()
        .any(|cli| first == Some(cli.skill_call.replace("<skill>", name).as_str()))
}

/// The cause when `text` starts a git skill of the person.
fn of_person(clis: &Clis, text: &str) -> Option<String> {
    PERSON
        .iter()
        .find(|name| calls(clis, text, name))
        .map(|name| format!("only a person starts `{name}`"))
}

/// The cause when the ship rules refuse the message `text` to all the agents.
pub fn broadcast_refusal(clis: &Clis, text: &str) -> Option<String> {
    if calls(clis, text, SHIP) {
        return Some("a ship dispatch goes to 1 service, with `loopness send`".to_string());
    }
    of_person(clis, text)
}

/// The cause when the ship rules refuse the message `text` of `sender` to `agent`.
pub fn refusal(
    project: &Project,
    clis: &Clis,
    sender: &str,
    agent: &str,
    text: &str,
) -> Result<Option<String>> {
    if let Some(cause) = of_person(clis, text) {
        return Ok(Some(cause));
    }
    if !calls(clis, text, SHIP) {
        return Ok(None);
    }
    if let Some(cause) = no_way(project, sender, agent) {
        return Ok(Some(cause));
    }
    let ships = pull::has(&project.state(), agent, Status::Ship)?;
    Ok((!ships).then(|| format!("no task of `{agent}` has the status `ship`")))
}

/// The step after a message with the exit code `code`: when the CLI of `agent` took a ship dispatch,
/// its `ship` tasks get the status `pr`.
pub fn after(project: &Project, clis: &Clis, agent: &str, text: &str, code: u8) -> Result<()> {
    if code == 0 && calls(clis, text, SHIP) {
        pull::shipped(&project.state(), agent)?;
    }
    Ok(())
}

/// The error of a status `pr` that does not come from `ship`.
pub const ONLY_FROM_SHIP: &str = "only a task with the status `ship` can get `pr`";

/// An error when the caller cannot give `item` the status `pr` by hand: the conditions are the same
/// as for a ship dispatch.
pub fn check_pr(project: &Project, item: &Item) -> Result<()> {
    if item.status != Status::Ship {
        bail!(
            "{ONLY_FROM_SHIP}: {} has the status `{}`",
            item.id,
            item.status.name()
        );
    }
    if let Some(cause) = no_way(project, &log::sender(), &item.service) {
        bail!("{} cannot get `pr`: {cause}", item.id);
    }
    Ok(())
}

/// The cause when the sender, the key `ship`, the recipient or its place permits no ship dispatch.
fn no_way(project: &Project, sender: &str, agent: &str) -> Option<String> {
    if sender != "architect" {
        return Some("only the Architect sends a ship dispatch".to_string());
    }
    if let Some(cause) = person(project, "commits") {
        return Some(cause);
    }
    match project.config.service(agent) {
        Some(service) => place(project, service),
        None => Some(format!("`{agent}` is not a service")),
    }
}

/// The cause when the ship way of the session is `person`: then the person does `act`. The value
/// of `loopness --ship` comes first, else the key `ship` of loopness.toml.
pub fn person(project: &Project, act: &str) -> Option<String> {
    let session = project.session_ship();
    match session.unwrap_or(project.config.git.ship) {
        Ship::Person if session.is_some() => Some(format!(
            "the ship way of the session is `person`: the person {act}"
        )),
        Ship::Person => Some(format!(
            "`ship` is `person` in loopness.toml: the person {act}"
        )),
        Ship::Ask | Ship::Auto => None,
    }
}

/// The cause when the ship loop cannot run for `service` in this session: the worktree of a work
/// cannot go to the target branch, and a new branch changes the checkout of each service of the
/// repository.
pub fn place(project: &Project, service: &Service) -> Option<String> {
    if project.work.is_some() {
        return Some("the ship loop does not run in a work".to_string());
    }
    let top = |service: &Service| repository(&project.folder(&service.name)?);
    let Some(own) = top(service) else {
        return Some(format!(
            "the folder of `{}` is not in a git repository",
            service.name
        ));
    };
    let names: Vec<String> = project
        .config
        .services
        .iter()
        .filter(|other| top(other).as_ref() == Some(&own))
        .map(|other| format!("`{}`", other.name))
        .collect();
    (names.len() > 1).then(|| format!("{} are in 1 repository", names.join(" and ")))
}
