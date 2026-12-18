//! The optional packs (decision D22, `docs/scenarios/packs.md`): `loopness pack
//! list|show|on|off|set`, the check of `[packs.<pack>]`, and the services of a pack. `update`
//! installs the skills of each pack that is on (`init/managed.rs`). `release.rs` is the command
//! of the pack `release-status`.

pub mod release;

use crate::catalog::{self, Pack, Packs, ValueKind};
use crate::config::{self, CONFIG_FILE, Config, edit};
use crate::output::{field, result};
use crate::say;
use anyhow::{Context, Result, bail};
use std::path::Path;

/// Check `[packs]` of a config with the catalog of the packs: each pack, each key and the kind of
/// each value. Each error names its key. A service name that the project no longer has is not an
/// error: then each command still runs, `pack show` marks the name, and `update` skips it.
pub fn check(config: &Config) -> Result<()> {
    if config.packs.is_empty() {
        return Ok(());
    }
    let packs = catalog::packs()?;
    for (key, table) in &config.packs {
        let Some(pack) = packs.get(key) else {
            bail!(
                "packs.{key}: no pack `{key}`. The packs: {}",
                packs.keys().join(", ")
            );
        };
        for (name, value) in table {
            let at = format!("packs.{key}.{name}");
            if name == "on" {
                if !value.is_bool() {
                    bail!("{at}: `on` is true or false");
                }
                continue;
            }
            let Some(kind) = pack.value(name).map(|value| value.kind) else {
                bail!(
                    "{at}: the pack `{key}` has no value `{name}`. Its values: {}",
                    value_keys(pack)
                );
            };
            check_kind(&at, name, kind, value)?;
        }
    }
    Ok(())
}

/// Check that the value `value` of `name` at the key `at` has the kind `kind`.
fn check_kind(at: &str, name: &str, kind: ValueKind, value: &toml::Value) -> Result<()> {
    match kind {
        ValueKind::Text if value.is_str() => {}
        ValueKind::Text => bail!("{at}: the value is a text"),
        ValueKind::ServiceList => {
            if !value
                .as_array()
                .is_some_and(|items| items.iter().all(toml::Value::is_str))
            {
                bail!("{at}: the value is a list of services");
            }
        }
        ValueKind::ServiceTable => {
            let Some(services) = value.as_table() else {
                bail!("{at}: the value is a table: `{name}.<service>.<environment>`");
            };
            for (name, environments) in services {
                let at = format!("{at}.{name}");
                if !environments
                    .as_table()
                    .is_some_and(|table| table.values().all(toml::Value::is_str))
                {
                    bail!("{at}: the value is a table of a text for each environment");
                }
            }
        }
    }
    Ok(())
}

/// An error when `name` is not a service of the project.
fn service(config: &Config, at: &str, name: &str) -> Result<()> {
    if config.service(name).is_none() {
        let names: Vec<&str> = config.services.iter().map(|s| s.name.as_str()).collect();
        bail!(
            "{at}: `{name}` is not a service of the project. The services: {}",
            names.join(", ")
        );
    }
    Ok(())
}

/// The keys of the values of a pack, for an error.
fn value_keys(pack: &Pack) -> String {
    pack.values
        .iter()
        .map(|value| match value.kind {
            ValueKind::ServiceTable => format!("{}.<service>.<environment>", value.key),
            _ => value.key.clone(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// True when the pack `key` is on.
pub fn is_on(config: &Config, key: &str) -> bool {
    config
        .packs
        .get(key)
        .and_then(|table| table.get("on"))
        .and_then(toml::Value::as_bool)
        .unwrap_or(false)
}

/// The services of a pack: the service names of its `services` value.
pub fn services_of(config: &Config, pack: &Pack) -> Vec<String> {
    let Some(key) = pack.services.as_deref() else {
        return Vec::new();
    };
    let Some(value) = config.packs.get(&pack.key).and_then(|table| table.get(key)) else {
        return Vec::new();
    };
    match value {
        toml::Value::Table(table) => table.keys().cloned().collect(),
        // The check of the config (`check`) gives a table or a list of services here.
        _ => value
            .as_array()
            .expect("a list of services")
            .iter()
            .filter_map(toml::Value::as_str)
            .map(str::to_string)
            .collect(),
    }
}

/// The pack `name` of the catalog, or an error that names the packs.
fn pack<'a>(packs: &'a Packs, name: &str) -> Result<&'a Pack> {
    match packs.get(name) {
        Some(pack) => Ok(pack),
        None => bail!("no pack `{name}`. The packs: {}", packs.keys().join(", ")),
    }
}

/// The lines of the values of a pack: `<key> = <value>`, or `<key>: not set`.
fn value_lines(config: &Config, pack: &Pack) -> Vec<String> {
    let table = config.packs.get(&pack.key);
    let mut lines = Vec::new();
    for value in &pack.values {
        let key = &value.key;
        match table.and_then(|table| table.get(key)) {
            Some(toml::Value::String(text)) => lines.push(format!("{key} = {text}")),
            Some(toml::Value::Array(items)) => {
                let items: Vec<&str> = items.iter().filter_map(toml::Value::as_str).collect();
                let unknown: Vec<&str> = items
                    .iter()
                    .copied()
                    .filter(|name| config.service(name).is_none())
                    .collect();
                lines.push(format!("{key} = {}{}", items.join(", "), marks(&unknown)));
            }
            Some(toml::Value::Table(services)) if !services.is_empty() => {
                for (service, environments) in services {
                    let mark = match config.service(service) {
                        Some(_) => String::new(),
                        None => marks(&[service.as_str()]),
                    };
                    for (environment, text) in environments.as_table().into_iter().flatten() {
                        let text = text.as_str().unwrap_or("");
                        lines.push(format!("{key}.{service}.{environment} = {text}{mark}"));
                    }
                }
            }
            _ if value.optional => lines.push(format!("{key}: not set (optional)")),
            _ => lines.push(format!("{key}: not set")),
        }
    }
    lines
}

/// The mark of the service names that the project does not have.
fn marks(unknown: &[&str]) -> String {
    unknown
        .iter()
        .map(|name| format!(" (`{name}` is not a service of the project)"))
        .collect()
}

/// The values of a pack that it needs and that are not set.
fn missing(config: &Config, pack: &Pack) -> Vec<String> {
    let table = config.packs.get(&pack.key);
    pack.values
        .iter()
        .filter(|value| !value.optional)
        .filter(|value| {
            !table
                .and_then(|table| table.get(&value.key))
                .is_some_and(|value| match value {
                    toml::Value::Table(table) => !table.is_empty(),
                    toml::Value::Array(items) => !items.is_empty(),
                    _ => true,
                })
        })
        .map(|value| value.key.clone())
        .collect()
}

fn state(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

/// `loopness pack list`.
pub fn list(cwd: &Path) -> Result<()> {
    let config = config::load(&config::require_root(cwd)?)?;
    for pack in catalog::packs()?.packs {
        let on = is_on(&config, &pack.key);
        let mut line = format!(
            "{} ({}): {}. {}",
            pack.key,
            state(on),
            pack.label,
            pack.description
        );
        let missing = missing(&config, &pack);
        if on && !missing.is_empty() {
            line.push_str(&format!(" Not set: {}.", missing.join(", ")));
        }
        say!("{line}");
    }
    Ok(())
}

/// `loopness pack show NAME`: the state, the MCP server and the values. The skills of the pack read
/// it.
pub fn show(cwd: &Path, name: &str) -> Result<()> {
    let config = config::load(&config::require_root(cwd)?)?;
    let packs = catalog::packs()?;
    let pack = pack(&packs, name)?;
    field(
        &format!("pack {}", pack.key),
        state(is_on(&config, &pack.key)),
    );
    if let Some(mcp) = &pack.mcp {
        field("mcp server", mcp);
    }
    for line in value_lines(&config, pack) {
        say!("{line}");
    }
    Ok(())
}

/// `loopness pack on NAME` and `loopness pack off NAME`.
pub fn turn(cwd: &Path, name: &str, on: bool) -> Result<()> {
    let root = config::require_root(cwd)?;
    config::load(&root)?;
    let packs = catalog::packs()?;
    let pack = pack(&packs, name)?;
    let mut document = edit::open(&root)?;
    edit::set_pack_on(&mut document, &pack.key, on)?;
    save_checked(&root, &document)?;
    let action = if on {
        "install its skills"
    } else {
        "remove its skills"
    };
    result(
        "ok",
        &format!(
            "pack {}: {}. Run `loopness update` to {action}.",
            pack.key,
            state(on)
        ),
    );
    Ok(())
}

/// `loopness pack set NAME KEY [VALUE]`: write 1 value of a pack. No value or an empty value
/// removes it.
pub fn set(cwd: &Path, name: &str, key: &str, value: Option<&str>) -> Result<()> {
    let root = config::require_root(cwd)?;
    let config = config::load(&root)?;
    let packs = catalog::packs()?;
    let pack = pack(&packs, name)?;
    let path: Vec<&str> = key.split('.').collect();
    let Some(spec) = pack.value(path[0]) else {
        bail!(
            "the pack `{}` has no value `{key}`. Its values: {}",
            pack.key,
            value_keys(pack)
        );
    };
    let value = value.filter(|text| !text.is_empty());
    let new = match spec.kind {
        ValueKind::Text | ValueKind::ServiceList if path.len() != 1 => {
            bail!(
                "the value `{}` of the pack `{}` has no parts: give `{}`",
                spec.key,
                pack.key,
                spec.key
            )
        }
        ValueKind::ServiceTable
            if path.len() != 3 || path[1..].iter().any(|part| part.is_empty()) =>
        {
            bail!(
                "the key of `{}` is `{}.<service>.<environment>`",
                spec.key,
                spec.key
            )
        }
        ValueKind::ServiceTable => {
            service(&config, key, path[1])?;
            value.map(toml_edit::Value::from)
        }
        ValueKind::Text => value.map(toml_edit::Value::from),
        ValueKind::ServiceList => match value {
            Some(text) => {
                let items: Vec<&str> = text
                    .split(',')
                    .map(str::trim)
                    .filter(|item| !item.is_empty())
                    .collect();
                for item in &items {
                    service(&config, key, item)?;
                }
                // No service: the value goes.
                (!items.is_empty()).then(|| toml_edit::Value::Array(items.into_iter().collect()))
            }
            None => None,
        },
    };
    let mut document = edit::open(&root)?;
    edit::set_pack_value(&mut document, &pack.key, &path, new.clone())?;
    save_checked(&root, &document)?;
    let text = match new {
        Some(_) => format!("{key} = {}", value.unwrap_or("")),
        None => format!("{key} is not set"),
    };
    result("ok", &format!("pack {}: {text}", pack.key));
    Ok(())
}

/// Save the config after a check of the new text.
fn save_checked(root: &Path, document: &toml_edit::DocumentMut) -> Result<()> {
    config::parse(&document.to_string(), &root.join(CONFIG_FILE))
        .context("the change makes the config not valid")?;
    edit::save(root, document)
}
