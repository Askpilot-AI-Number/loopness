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
    Ok(document)
}

/// Write the config of the project at `root`.
pub fn save(root: &Path, document: &DocumentMut) -> Result<()> {
    let path = root.join(CONFIG_FILE);
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)
            .with_context(|| format!("cannot make the folder {}", folder.display()))?;
    }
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

pub fn set_agents(document: &mut DocumentMut, cli: &str) {
    let table = table(
        document,
        "agents",
        Some("The AI agent CLI of each agent that has no CLI of its own."),
    );
    set(table, "cli", Some(cli));
}

/// Make the services of the config equal to `services`. A table of a service that stays keeps its
/// comments.
pub fn set_services(document: &mut DocumentMut, services: &[Service]) {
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
        fill(&mut table, service);
        new.push(table);
    }
    put_services(document, new);
}

/// Add `service` after the last service.
pub fn add_service(document: &mut DocumentMut, service: &Service) {
    let mut services = document
        .get("services")
        .and_then(Item::as_array_of_tables)
        .cloned()
        .unwrap_or_default();
    let mut table = Table::new();
    fill(&mut table, service);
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

fn fill(table: &mut Table, service: &Service) {
    set(table, "name", Some(&service.name));
    set(table, "path", Some(&service.path_text()));
    set(table, "exec", Some(service.exec.as_str()));
    set(table, "container", service.container.as_deref());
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
