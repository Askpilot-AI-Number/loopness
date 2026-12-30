//! The start command of an AI agent CLI in the pane of an agent.

use crate::agentcli::{ENV_AGENT, ENV_CLI, hook_command, statusline_command};
use crate::catalog::{Cli, Settings, Start};
use crate::config::Runtime;
use serde_json::{Map, Value, json};
use std::path::Path;

/// The program, its arguments and its environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartCommand {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

/// The start command of `cli` for the agent `agent` in the folder `folder`, with the model and the
/// effort of `runtime`. `tasks` is the folder of the task bundles of the Architect. `name` is the
/// session name, for a CLI that has a name flag. `home` is the home folder of the person, for the
/// permission rules of the person. The arguments come from the templates of `[clis.start]`, in this
/// order: model, effort, name, trust, allow, args.
pub fn start_command(
    cli: &Cli,
    runtime: &Runtime,
    folder: &Path,
    tasks: &Path,
    agent: &str,
    name: Option<&str>,
    home: Option<&Path>,
) -> StartCommand {
    let start = (cli, &cli.start, "[]");
    command_of(start, runtime, folder, tasks, agent, name, home)
}

/// The start command of `cli` that resumes the CLI session `session`, as `start_command` with no
/// name. `[clis.resume]` gives the resume arguments and the templates. `home` also gives the part
/// `<roots-toml>`. None when the CLI has no resume arguments.
pub fn resume_command(
    cli: &Cli,
    runtime: &Runtime,
    folder: &Path,
    tasks: &Path,
    agent: &str,
    session: &str,
    home: Option<&Path>,
) -> Option<StartCommand> {
    let resume = cli
        .resume
        .as_ref()
        .filter(|resume| !resume.args.is_empty())?;
    let start = resume.start.as_ref().unwrap_or(&cli.start);
    let mut roots = resume
        .roots
        .as_ref()
        .map_or_else(Vec::new, |roots| roots.read(home, folder));
    roots.push(tasks.to_string_lossy().into_owned());
    let roots: Vec<String> = roots.iter().map(|root| toml_string(root)).collect();
    let roots = format!("[{}]", roots.join(", "));
    let start = (cli, start, roots.as_str());
    let mut command = command_of(start, runtime, folder, tasks, agent, None, home);
    let args = resume
        .args
        .iter()
        .map(|arg| arg.replace("<session>", session));
    let at = if resume.first { 0 } else { command.args.len() };
    command.args.splice(at..at, args);
    Some(command)
}

/// The start command with the templates of `start`. `roots` is the part `<roots-toml>`.
fn command_of(
    (cli, start, roots): (&Cli, &Start, &str),
    runtime: &Runtime,
    folder: &Path,
    tasks: &Path,
    agent: &str,
    name: Option<&str>,
    home: Option<&Path>,
) -> StartCommand {
    let rules = cli.rules_of(agent == "architect");
    let folder_text = folder.to_string_lossy().into_owned();
    let parts = [
        ("<model>", runtime.model.clone()),
        ("<effort>", runtime.effort.clone()),
        ("<name>", name.unwrap_or_default().to_string()),
        ("<folder>", folder_text.clone()),
        ("<folder-toml>", toml_string(&folder_text)),
        ("<hooks-toml>", hooks_toml(cli)),
        ("<tasks>", tasks.to_string_lossy().into_owned()),
        ("<rules-json>", json!(rules).to_string()),
        ("<roots-toml>", roots.to_string()),
        ("<settings>", settings(cli, &folder_text, agent, home)),
    ];
    let fill = |template: &String| fill(template, &parts);
    let name_args = if name.is_some() {
        start.name.as_ref()
    } else {
        None
    };
    let allow = rules
        .iter()
        .flat_map(|rule| start.allow.iter().map(|arg| arg.replace("<rule>", rule)));
    let args = [
        start.model.as_ref(),
        start.effort.as_ref(),
        name_args,
        start.trust.as_ref(),
    ]
    .into_iter()
    .flatten()
    .flatten()
    .map(fill)
    .chain(allow)
    .chain(start.args.iter().map(fill))
    .collect();
    let mut env = vec![
        (ENV_CLI.to_string(), cli.key.clone()),
        (ENV_AGENT.to_string(), agent.to_string()),
    ];
    let own = start.env.iter();
    env.extend(own.map(|(name, value)| (name.clone(), fill(value))));
    StartCommand {
        program: cli.program.clone(),
        args,
        env,
    }
}

/// `template` with the value of each part of `parts`. A value does not change: a rule of the person
/// in it can have the text of a part.
fn fill(template: &str, parts: &[(&str, String)]) -> String {
    let first = parts
        .iter()
        .filter_map(|(part, value)| Some((template.find(part)?, part.len(), value)))
        .min_by_key(|(at, _, _)| *at);
    match first {
        Some((at, length, value)) => {
            let rest = fill(&template[at + length..], parts);
            format!("{}{value}{rest}", &template[..at])
        }
        None => template.to_string(),
    }
}

/// The hooks of loopness in the form of Claude Code: each event runs `loopness hook <key>`.
pub fn claude_hooks(cli: &Cli) -> Value {
    let command = hook_command(&cli.key);
    let events: Map<String, Value> = cli
        .hook_events()
        .into_iter()
        .map(|event| {
            (
                event.to_string(),
                json!([{ "hooks": [{ "type": "command", "command": command }] }]),
            )
        })
        .collect();
    Value::Object(events)
}

/// The JSON of `<settings>`: the hooks, the status line, the trusted folder and the permission
/// rules that `[clis.settings]` asks for.
fn settings(cli: &Cli, folder: &str, agent: &str, home: Option<&Path>) -> String {
    let mut map = Map::new();
    if let Some(settings) = &cli.settings {
        if settings.hooks {
            map.insert("hooks".to_string(), claude_hooks(cli));
        }
        if settings.status_line {
            let command = statusline_command(&cli.key);
            map.insert(
                "statusLine".to_string(),
                json!({ "type": "command", "command": command }),
            );
        }
        if let Some(key) = &settings.trust_key {
            map.insert(key.clone(), json!([folder]));
        }
        let permissions = permissions(cli, settings, agent == "architect", home);
        if !permissions.is_empty() {
            map.insert("permissions".to_string(), Value::Object(permissions));
        }
    }
    Value::Object(map).to_string()
}

/// The lists of `permissions` in the settings: the rules of the person, then in `allow` and `ask` the
/// rules of loopness, with no rule 2 times. The own rules of `[clis.settings]` replace both lists of
/// loopness. An empty list is not there. Claude Code 2.1.346 adds the rules of its settings to the
/// rules of the person (docs/cli-checks.md).
fn permissions(
    cli: &Cli,
    settings: &Settings,
    architect: bool,
    home: Option<&Path>,
) -> Map<String, Value> {
    let common = || match settings.permissions {
        true => (cli.rules_of(architect), cli.in_forms(cli.asked_tools())),
        false => Default::default(),
    };
    let own = settings.own_rules(architect);
    let (allow, ask) = own.map_or_else(common, |allow| (allow, Vec::new()));
    let mut lists = Map::new();
    for (name, own) in [("allow", allow), ("ask", ask), ("deny", Vec::new())] {
        let mut rules: Vec<String> = Vec::new();
        for rule in settings.person_rules(home, name).into_iter().chain(own) {
            if !rules.contains(&rule) {
                rules.push(rule);
            }
        }
        if !rules.is_empty() {
            lists.insert(name.to_string(), json!(rules));
        }
    }
    lists
}

/// The hooks of loopness as a TOML inline table, in the form of the Codex hooks.
fn hooks_toml(cli: &Cli) -> String {
    let command = toml_string(&hook_command(&cli.key));
    let events: Vec<String> = cli
        .hook_events()
        .into_iter()
        .map(|event| format!("{event}=[{{hooks=[{{type=\"command\",command={command}}}]}}]"))
        .collect();
    format!("{{{}}}", events.join(","))
}

/// `text` as a TOML basic string, which is valid as a value and as a key. A literal string cannot
/// hold `'`, and the toml crate writes a text with `'` and `"` as a multi-line string, which is not
/// valid as a key.
fn toml_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
