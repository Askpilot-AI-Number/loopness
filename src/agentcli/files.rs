//! The hook files of the AI agent CLIs that read their hooks from a file in the agent folder
//! (`[clis.hooks] delivery` = a file format). `loopness init` and `loopness update` write them.
//! A file of the person keeps the hooks of the person. loopness adds each hook file to
//! `.git/info/exclude`. A hook file that git tracks already shows the change in `git status`.

use crate::agentcli::hook_command;
use crate::agentcli::start::claude_hooks;
use crate::catalog::{Cli, Clis, Delivery};
use crate::config::{AGENTS, Config};
use crate::detect::program;
use crate::project::agent_folder;
use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table};

/// The prefix of the name of a loopness hook in a TOML hook file.
const NAME_PREFIX: &str = "loopness-";
/// The key of the loopness entry in a JSON hook file.
const ENTRY: &str = "loopness";
/// The comment before the patterns of loopness in `.git/info/exclude`.
const EXCLUDE_COMMENT: &str = "# loopness: the hook files of the AI agent CLIs";

/// Write the hook file of each agent whose CLI needs one. The result has the path of each file that
/// changed, relative to the project root.
pub fn install(root: &Path, config: &Config, clis: &Clis) -> Result<Vec<String>> {
    let mut changed = Vec::new();
    // A part of a review can have its own CLI, in the folder of `codereview`.
    let parts: Vec<String> = config
        .reviewers
        .parts
        .keys()
        .map(|part| format!("{}{part}", crate::config::PART_KEY))
        .collect();
    let agents = AGENTS
        .iter()
        .copied()
        .chain(parts.iter().map(String::as_str))
        .chain(config.services.iter().map(|s| s.name.as_str()));
    for agent in agents {
        let runtime = config.runtime(agent, clis)?;
        let cli = clis
            .get(&runtime.cli)
            .context("the runtime has a CLI of the catalog")?;
        // A part of a review works in the folder of `codereview`.
        let owner = if crate::config::is_part_key(agent) {
            "codereview"
        } else {
            agent
        };
        let (Some(file), Some(folder)) = (&cli.hooks.file, agent_folder(root, config, owner))
        else {
            continue;
        };
        if !folder.is_dir() {
            continue;
        }
        let path = folder.join(file);
        let old = match fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => {
                return Err(error).with_context(|| format!("cannot read {}", path.display()));
            }
        };
        let new = text(cli, old.as_deref())
            .with_context(|| format!("cannot add the loopness hooks to {}", path.display()))?;
        if old.as_deref() != Some(new.as_str()) {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)
                    .with_context(|| format!("cannot make the folder {}", parent.display()))?;
            }
            fs::write(&path, &new).with_context(|| format!("cannot write {}", path.display()))?;
            let relative = path.strip_prefix(root).unwrap_or(&path);
            changed.push(crate::config::path_text(relative));
        }
        exclude(&folder, file, EXCLUDE_COMMENT)?;
    }
    Ok(changed)
}

/// The text of the hook file of `cli`, from the text of the file now (None: no file).
pub fn text(cli: &Cli, old: Option<&str>) -> Result<String> {
    match cli.hooks.delivery {
        Delivery::ClaudeJson => Ok(pretty(&json!({ "hooks": claude_hooks(cli) }))),
        Delivery::VibeToml => vibe_toml(cli, old.unwrap_or_default()),
        Delivery::AntigravityJson => antigravity_json(cli, old),
        Delivery::Settings | Delivery::Config => {
            bail!("{} gets its hooks in its start command", cli.label)
        }
    }
}

/// The `[[hooks]]` of the person, then 1 loopness hook for each event.
fn vibe_toml(cli: &Cli, old: &str) -> Result<String> {
    let mut document: DocumentMut = old.parse().context("the file is not valid TOML")?;
    let mut hooks = match document.remove("hooks") {
        None => ArrayOfTables::new(),
        Some(Item::ArrayOfTables(hooks)) => hooks,
        Some(_) => bail!("`hooks` is not a list of `[[hooks]]` tables"),
    };
    hooks.retain(|table| {
        !table
            .get("name")
            .and_then(Item::as_str)
            .is_some_and(|name| name.starts_with(NAME_PREFIX))
    });
    let command = hook_command(&cli.key);
    for event in cli.hook_events() {
        let mut table = Table::new();
        table.insert("name", toml_edit::value(format!("{NAME_PREFIX}{event}")));
        table.insert("type", toml_edit::value(event));
        table.insert("command", toml_edit::value(command.as_str()));
        table.insert("timeout", toml_edit::value(10));
        hooks.push(table);
    }
    document.insert("hooks", Item::ArrayOfTables(hooks));
    Ok(document.to_string())
}

/// The entries of the person, and the `loopness` entry. A tool event has a matcher list.
fn antigravity_json(cli: &Cli, old: Option<&str>) -> Result<String> {
    let mut entries = match old.filter(|text| !text.trim().is_empty()) {
        None => Map::new(),
        Some(text) => {
            match serde_json::from_str::<Value>(text).context("the file is not valid JSON")? {
                Value::Object(entries) => entries,
                _ => bail!("the file is not a JSON object"),
            }
        }
    };
    let handler = json!({ "type": "command", "command": hook_command(&cli.key), "timeout": 10 });
    let mut entry = Map::new();
    entry.insert("enabled".to_string(), Value::Bool(true));
    for event in cli.hook_events() {
        let value = if cli.hooks.matcher_events.iter().any(|name| name == event) {
            json!([{ "matcher": "*", "hooks": [handler] }])
        } else {
            json!([handler])
        };
        entry.insert(event.to_string(), value);
    }
    entries.insert(ENTRY.to_string(), Value::Object(entry));
    Ok(pretty(&Value::Object(entries)))
}

fn pretty(value: &Value) -> String {
    let mut text = serde_json::to_string_pretty(value).expect("a JSON value has a text form");
    text.push('\n');
    text
}

/// Add the path `file` of `folder` to `.git/info/exclude` of its repository. The line `comment`
/// comes before the first path of its kind. A folder that is not in a git repository: no change.
pub fn exclude(folder: &Path, file: &str, comment: &str) -> Result<()> {
    let Some(git) = program::find("git") else {
        return Ok(());
    };
    let ask = |args: &[&str]| {
        Command::new(&git)
            .arg("-C")
            .arg(folder)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| {
                String::from_utf8_lossy(&output.stdout)
                    .trim_end_matches('\n')
                    .to_string()
            })
    };
    // `--path-format=absolute`: git 2.31 or newer (checked with git 2.54.0).
    let (Some(common), Some(prefix)) = (
        ask(&["rev-parse", "--path-format=absolute", "--git-common-dir"]),
        ask(&["rev-parse", "--show-prefix"]),
    ) else {
        return Ok(());
    };
    let path = Path::new(&common).join("info").join("exclude");
    let pattern = format!("/{prefix}{file}");
    let text = fs::read_to_string(&path).unwrap_or_default();
    if text.lines().any(|line| line == pattern) {
        return Ok(());
    }
    let mut text = text;
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    if !text.lines().any(|line| line == comment) {
        text.push_str(comment);
        text.push('\n');
    }
    text.push_str(&pattern);
    text.push('\n');
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("cannot make the folder {}", parent.display()))?;
    }
    fs::write(&path, text).with_context(|| format!("cannot write {}", path.display()))
}
