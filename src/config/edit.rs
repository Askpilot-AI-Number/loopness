//! Write the project config. The project owns the file (decision D9), so loopness changes only the
//! values that it sets. The comments and the order of the person stay.

use crate::config::{CONFIG_FILE, Git, Service, Vcs};
use anyhow::{Context, Result, bail};
use std::fs;
use std::path::Path;
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, Value};

/// The start of a new config.
const NEW_FILE: &str = "\
# The project config of loopness. The project owns this file. loopness changes only the values
# that `loopness init` and `loopness service` set, and it keeps your comments.
schema = 1
";

/// The config of the project at `root`, ready for a change. A project with no config gets a new one.
pub fn open(root: &Path) -> Result<DocumentMut> {
    let path = root.join(CONFIG_FILE);
    let text = if path.is_file() {
        fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?
    } else {
        NEW_FILE.to_string()
    };
    let document: DocumentMut = text
        .parse()
        .with_context(|| format!("{} is not valid TOML", path.display()))?;
    // loopness changes only `[[services]]` tables. It does not write the other form of the same
    // list, `services = [{ ... }]`: a change of it can lose a service or a comment.
    if document
        .get("services")
        .is_some_and(|item| !item.is_array_of_tables())
    {
        bail!(
            "{} has `services = [...]`. Write each service as a `[[services]]` table, then run loopness again.",
            path.display()
        );
    }
    // The same for a table in 1 line, for example `agents = { cli = "claude" }`: a change of it can
    // lose a value or a comment.
    let agents = document.get("agents").and_then(Item::as_table);
    let inline = ["project", "git", "vcs", "agents"]
        .into_iter()
        .find(|key| document.get(key).is_some_and(|item| !item.is_table()))
        .map(str::to_string)
        .or_else(|| {
            ["architect", "codereview"]
                .into_iter()
                .find(|key| {
                    agents
                        .and_then(|table| table.get(key))
                        .is_some_and(|item| !item.is_table())
                })
                .map(|key| format!("agents.{key}"))
        });
    if let Some(key) = inline {
        bail!(
            "{} has `{key}` in 1 line. Write it as a `[{key}]` table, then run loopness again.",
            path.display()
        );
    }
    Ok(document)
}

/// Write the config of the project at `root`.
pub fn save(root: &Path, document: &DocumentMut) -> Result<()> {
    let path = root.join(CONFIG_FILE);
    // The config is a file of the folder `.loopness`: it has a parent folder.
    let folder = path.parent().expect("the config is in a folder");
    fs::create_dir_all(folder)
        .with_context(|| format!("cannot make the folder {}", folder.display()))?;
    fs::write(&path, document.to_string())
        .with_context(|| format!("cannot write {}", path.display()))
}

pub fn set_project(document: &mut DocumentMut, name: &str) {
    set(table(document, "project", None), "name", Some(name));
}

pub fn set_git(document: &mut DocumentMut, git: &Git) {
    let table = table(
        document,
        "git",
        Some(
            "The git flow: \"trunk\" (1 branch) or \"integration\" (an integration branch, then a release branch).",
        ),
    );
    set(table, "flow", Some(git.flow.as_str()));
    set(table, "release", Some(&git.release));
    set(table, "integration", git.integration.as_deref());
    set(table, "ship", Some(git.ship.as_str()));
}

pub fn set_vcs(document: &mut DocumentMut, vcs: Option<&Vcs>) {
    let Some(vcs) = vcs else {
        document.remove("vcs");
        return;
    };
    let table = table(
        document,
        "vcs",
        Some("The account or the organization of a new repository."),
    );
    set(table, "host", Some("github"));
    set(table, "owner", Some(&vcs.owner));
}

/// The default CLI, model and effort of the agents.
pub fn set_agents(document: &mut DocumentMut, cli: &str, model: &str, effort: &str, ste: bool) {
    let table = table(
        document,
        "agents",
        Some("The AI agent CLI, the model and the effort of each agent that has none of its own."),
    );
    set(table, "cli", Some(cli));
    set(table, "model", Some(model));
    set(table, "effort", Some(effort));
    match table.get_mut("ste").and_then(Item::as_value_mut) {
        Some(old) if old.as_bool() == Some(ste) => {}
        Some(old) => {
            let decor = old.decor().clone();
            *old = Value::from(ste);
            *old.decor_mut() = decor;
        }
        None => {
            table.insert("ste", toml_edit::value(ste));
        }
    }
}

/// Write the table `[reviewers.parts.<part>]` with the CLI, the model and the effort `values`. None
/// removes the table: the part then takes the values of the lead.
pub fn set_part(document: &mut DocumentMut, part: &str, values: Option<[&str; 3]>) {
    let Some(values) = values else {
        if let Some(parts) = document
            .get_mut("reviewers")
            .and_then(Item::as_table_mut)
            .and_then(|reviewers| reviewers.get_mut("parts"))
            .and_then(Item::as_table_mut)
        {
            parts.remove(part);
        }
        return;
    };
    let reviewers = table(document, "reviewers", None);
    if !reviewers.contains_table("parts") {
        let mut parts = Table::new();
        parts.set_implicit(true);
        reviewers.insert("parts", Item::Table(parts));
    }
    let parts = reviewers["parts"]
        .as_table_mut()
        .expect("the key is a table");
    if !parts.contains_table(part) {
        parts.insert(part, Item::Table(Table::new()));
    }
    let own = parts[part].as_table_mut().expect("the key is a table");
    for (key, value) in ["cli", "model", "effort"].into_iter().zip(values) {
        set(own, key, Some(value));
    }
}

/// The values that `loopness model` sets for 1 agent. A value that is None does not change. A CLI
/// that is not the CLI of the agent now removes the own model and effort that the change does not
/// give: they belong to the old CLI.
pub struct AgentChange<'a> {
    pub cli: Option<&'a str>,
    pub model: Option<&'a str>,
    pub effort: Option<&'a str>,
}

/// Set the CLI, the model and the effort of `agent`: in `[agents.architect]`, in
/// `[agents.codereview]`, or in the table of the service. False if the config has no such service.
pub fn set_agent(
    document: &mut DocumentMut,
    agent: &str,
    change: &AgentChange,
    cli_now: &str,
) -> bool {
    let Some(table) = agent_table(document, agent) else {
        return false;
    };
    if let Some(cli) = change.cli {
        set(table, "cli", Some(cli));
    }
    if change.cli.is_some_and(|cli| cli != cli_now) {
        if change.model.is_none() {
            table.remove("model");
        }
        if change.effort.is_none() {
            table.remove("effort");
        }
    }
    if change.model.is_some() {
        set(table, "model", change.model);
    }
    if change.effort.is_some() {
        set(table, "effort", change.effort);
    }
    true
}

/// The table of `agent` in the config: `[reviewers.parts.<part>]` or `[agents.<agent>]`, made when
/// it is missing, or the table of the service. None if the config has no such service.
fn agent_table<'a>(document: &'a mut DocumentMut, agent: &str) -> Option<&'a mut Table> {
    match agent {
        _ if agent.starts_with(crate::config::PART_KEY) => {
            let part = &agent[crate::config::PART_KEY.len()..];
            let reviewers = table(document, "reviewers", None);
            if !reviewers.contains_table("parts") {
                let mut parts = Table::new();
                parts.set_implicit(true);
                reviewers.insert("parts", Item::Table(parts));
            }
            let parts = reviewers["parts"]
                .as_table_mut()
                .expect("the key is a table");
            if !parts.contains_table(part) {
                parts.insert(part, Item::Table(Table::new()));
            }
            Some(parts[part].as_table_mut().expect("the key is a table"))
        }
        "architect" | "codereview" => {
            let agents = table(document, "agents", None);
            if !agents.contains_table(agent) {
                agents.insert(agent, Item::Table(Table::new()));
            }
            Some(agents[agent].as_table_mut().expect("the key is a table"))
        }
        _ => document
            .get_mut("services")
            .and_then(Item::as_array_of_tables_mut)?
            .iter_mut()
            .find(|table| table.get("name").and_then(Item::as_str) == Some(agent)),
    }
}

/// Make the services of the config equal to `services`. A table of a service that stays keeps its
/// comments.
pub fn set_services(document: &mut DocumentMut, services: &[Service]) -> Result<()> {
    let old = document
        .get("services")
        .and_then(Item::as_array_of_tables)
        .cloned()
        .unwrap_or_default();
    let mut new = ArrayOfTables::new();
    for service in services {
        let mut table = old
            .iter()
            .find(|table| table.get("name").and_then(Item::as_str) == Some(service.name.as_str()))
            .cloned()
            .unwrap_or_default();
        fill(&mut table, service)?;
        new.push(table);
    }
    put_services(document, new);
    Ok(())
}

/// Change the checks of the service `name` (`[services.checks]`). For each check: None keeps it,
/// an empty text removes it, and a text sets it. False if the config has no such service. An error
/// for an inline table `checks = { ... }`: loopness cannot keep its form. A table with no check
/// stays, so a comment of the person in it stays.
pub fn set_checks(
    document: &mut DocumentMut,
    name: &str,
    changes: &[(&str, Option<&str>)],
) -> anyhow::Result<bool> {
    let Some(service) = document
        .get_mut("services")
        .and_then(Item::as_array_of_tables_mut)
        .and_then(|services| {
            services
                .iter_mut()
                .find(|table| table.get("name").and_then(Item::as_str) == Some(name))
        })
    else {
        return Ok(false);
    };
    if !service.contains_key("checks") {
        let mut checks = Table::new();
        checks
            .decor_mut()
            .set_prefix("\n# The service profile: the commands of the checks of this service.\n");
        service.insert("checks", Item::Table(checks));
    }
    let Some(checks) = service.get_mut("checks").and_then(Item::as_table_mut) else {
        anyhow::bail!(
            "the checks of `{name}` are an inline table. Write them as a `[services.checks]` table, then run the command again"
        );
    };
    for (key, change) in changes {
        match change {
            None => {}
            Some("") => {
                checks.remove(key);
            }
            Some(command) => set(checks, key, Some(command)),
        }
    }
    Ok(true)
}

/// Set the language of the service `name`. None keeps it, and an empty text removes it. False if
/// the config has no such service.
pub fn set_language(document: &mut DocumentMut, name: &str, language: Option<&str>) -> bool {
    let Some(service) = document
        .get_mut("services")
        .and_then(Item::as_array_of_tables_mut)
        .and_then(|services| {
            services
                .iter_mut()
                .find(|table| table.get("name").and_then(Item::as_str) == Some(name))
        })
    else {
        return false;
    };
    match language {
        None => {}
        Some("") => {
            service.remove("language");
        }
        Some(key) => set(service, "language", Some(key)),
    }
    true
}

/// Add `service` after the last service.
pub fn add_service(document: &mut DocumentMut, service: &Service) {
    let mut services = document
        .get("services")
        .and_then(Item::as_array_of_tables)
        .cloned()
        .unwrap_or_default();
    let mut table = Table::new();
    // A new table has no checks table in 1 line.
    fill(&mut table, service).expect("a new table takes the checks");
    services.push(table);
    put_services(document, services);
}

/// Remove the service `name`. False if the config has no such service.
pub fn remove_service(document: &mut DocumentMut, name: &str) -> bool {
    let Some(services) = document
        .get_mut("services")
        .and_then(Item::as_array_of_tables_mut)
    else {
        return false;
    };
    let Some(index) = services
        .iter()
        .position(|table| table.get("name").and_then(Item::as_str) == Some(name))
    else {
        return false;
    };
    services.remove(index);
    let empty = services.is_empty();
    if empty {
        document.remove("services");
    }
    true
}

fn put_services(document: &mut DocumentMut, services: ArrayOfTables) {
    if services.is_empty() {
        document.remove("services");
    } else {
        document.insert("services", Item::ArrayOfTables(services));
    }
}

/// Write the checks that `service` gives into the checks table of `table`.
fn put_checks(table: &mut Table, service: &Service) -> Result<()> {
    let checks = service.checks.set();
    if checks.is_empty() {
        return Ok(());
    }
    let item = table
        .entry("checks")
        .or_insert_with(|| Item::Table(Table::new()));
    if let Some(checks_table) = item.as_table_mut() {
        for (key, value) in checks {
            set(checks_table, key, Some(value));
        }
        return Ok(());
    }
    // A table in 1 line stays when it has each value already: `init` gives the checks of the
    // config again. A change of it can lose a value or a comment.
    let same = checks
        .iter()
        .all(|(key, value)| item.get(key).and_then(Item::as_str) == Some(value));
    if same {
        return Ok(());
    }
    bail!(
        "the checks of `{}` are an inline table. Write them as a `[services.checks]` table, then run the command again",
        service.name
    )
}

fn fill(table: &mut Table, service: &Service) -> Result<()> {
    set(table, "name", Some(&service.name));
    set(table, "path", Some(&service.path_text()));
    set(table, "exec", Some(service.exec.as_str()));
    set(table, "container", service.container.as_deref());
    set(table, "language", service.language.as_deref());
    set(table, "cli", service.cli.as_deref());
    set(table, "model", service.model.as_deref());
    set(table, "effort", service.effort.as_deref());
    // The checks and the work copy that the service gives, for example in an answers file. A value
    // that it does not give stays.
    put_checks(table, service)?;
    if !service.work_copy.is_empty() {
        let paths: Vec<String> = service
            .work_copy
            .iter()
            .map(|path| path.to_string_lossy().replace('\\', "/"))
            .collect();
        // The same values: the array stays, with the comments of the person in it.
        let same = table
            .get("work_copy")
            .and_then(Item::as_array)
            .is_some_and(|old| {
                old.iter()
                    .map(|value| value.as_str())
                    .eq(paths.iter().map(|path| Some(path.as_str())))
            });
        if !same {
            table.insert(
                "work_copy",
                toml_edit::value(paths.into_iter().collect::<toml_edit::Array>()),
            );
        }
    }
    Ok(())
}

/// The table `key` of the document. A new table gets `comment` on the line before it.
fn table<'a>(document: &'a mut DocumentMut, key: &str, comment: Option<&str>) -> &'a mut Table {
    if !document.contains_table(key) {
        let mut table = Table::new();
        let prefix = match comment {
            Some(comment) => format!("\n# {comment}\n"),
            None => "\n".to_string(),
        };
        table.decor_mut().set_prefix(prefix);
        document.insert(key, Item::Table(table));
    }
    document[key].as_table_mut().expect("the key is a table")
}

/// Set the text value `key` of `table`. None removes the key. A value that changes keeps the text
/// around it, for example a comment at the end of its line.
fn set(table: &mut Table, key: &str, new: Option<&str>) {
    let Some(text) = new else {
        table.remove(key);
        return;
    };
    if let Some(old) = table.get_mut(key).and_then(Item::as_value_mut) {
        if old.as_str() == Some(text) {
            return;
        }
        let decor = old.decor().clone();
        *old = Value::from(text);
        *old.decor_mut() = decor;
        return;
    }
    table.insert(key, toml_edit::value(text));
}

/// The table `[packs.<pack>]`, made when it is not there.
fn pack_table<'a>(document: &'a mut DocumentMut, pack: &str) -> Result<&'a mut Table> {
    let packs = document.entry("packs").or_insert_with(|| {
        let mut table = Table::new();
        table.set_implicit(true);
        Item::Table(table)
    });
    let Some(packs) = packs.as_table_mut() else {
        bail!(
            "`packs` is not a table. Write it as `[packs.<pack>]` tables, then run the command again"
        );
    };
    let table = packs
        .entry(pack)
        .or_insert_with(|| Item::Table(Table::new()));
    match table.as_table_mut() {
        Some(table) => Ok(table),
        None => bail!(
            "`packs.{pack}` is an inline table. Write it as a `[packs.{pack}]` table, then run the command again"
        ),
    }
}

/// Turn the pack `pack` on or off: `on` in `[packs.<pack>]`.
pub fn set_pack_on(document: &mut DocumentMut, pack: &str, on: bool) -> Result<()> {
    let table = pack_table(document, pack)?;
    match table.get_mut("on").and_then(Item::as_value_mut) {
        Some(old) => {
            let decor = old.decor().clone();
            *old = Value::from(on);
            *old.decor_mut() = decor;
        }
        None => {
            table.insert("on", toml_edit::value(on));
        }
    }
    Ok(())
}

/// Set the value at `path` in `[packs.<pack>]`: `organization`, or `projects.api.prod` in a table
/// of each part. None removes the value, and then each table of the path that is empty.
pub fn set_pack_value(
    document: &mut DocumentMut,
    pack: &str,
    path: &[&str],
    value: Option<Value>,
) -> Result<()> {
    // `pack set` splits the key at each `.`: the path has 1 part or more.
    let (last, tables) = path.split_last().expect("a key has 1 part or more");
    // A removal from a pack with no table changes nothing.
    if value.is_none()
        && document
            .get("packs")
            .and_then(|packs| packs.get(pack))
            .is_none()
    {
        return Ok(());
    }
    let mut table = pack_table(document, pack)?;
    for (index, part) in tables.iter().enumerate() {
        if value.is_none() && !table.contains_key(part) {
            return Ok(());
        }
        let item = table.entry(part).or_insert_with(|| {
            let mut new = Table::new();
            new.set_implicit(index + 1 < tables.len());
            Item::Table(new)
        });
        let Some(next) = item.as_table_mut() else {
            bail!(
                "`packs.{pack}.{}` is not a table. Write it as a table, then run the command again",
                path[..=index].join(".")
            );
        };
        table = next;
    }
    match value {
        Some(value) => {
            table.insert(last, Item::Value(value));
        }
        None => {
            table.remove(last);
        }
    }
    // Remove the tables of the path that are now empty, from the inner table out.
    for depth in (1..path.len()).rev() {
        let mut table = pack_table(document, pack)?;
        // The change walked these tables, and the removals of this loop are deeper.
        for part in &path[..depth - 1] {
            table = table
                .get_mut(part)
                .and_then(Item::as_table_mut)
                .expect("a table of the path");
        }
        let part = path[depth - 1];
        if table
            .get(part)
            .and_then(Item::as_table)
            .is_some_and(Table::is_empty)
        {
            table.remove(part);
        }
    }
    Ok(())
}
