//! `loopness hook <cli>`: the hook command of an AI agent CLI in an agent pane.
//!
//! The CLI runs it at its hook events, with the event as JSON on the input. The action of the event
//! changes the pane options of the pane (`docs/scenarios/agentcli.md`), and the pane keeps the ID of
//! the CLI session (`docs/scenarios/workspace.md`). The command runs on each tool
//! call of the CLI, so it loads no project config, and it makes 1 tmux call (rule 11). Only a question
//! of a CLI with `[clis.approval]` can need a second call.
//!
//! It prints only the answer that permits a command with an `allow` rule
//! (`src/agentcli/approval.rs`). In each other case it prints nothing. Its exit code is always 0: a
//! failure here must not show in the CLI or stop a tool.

use crate::agentcli::approval;
use crate::agentcli::statusline::text_at;
use crate::agentcli::{CLI_SESSION, ENV_CLI, IDLE_SINCE, PROMPTS, STATE, WAITING, is_cli_session};
use crate::catalog::{self, Action, Cli, Hooks};
use crate::mux::{Mux, PaneId, PaneOption, Tmux};
use crate::output;
use crate::review::parts::now;
use serde_json::{Map, Value};
use std::env;
use std::io::Read;
use std::path::PathBuf;

/// The tmux format of the number of prompts plus 1.
const NEXT_PROMPT: &str = "#{e|+:#{?@loopness-prompts,#{@loopness-prompts},0},1}";

/// True for an event with a key of `ignore_null` equal to null: an event of a different thread of
/// the CLI.
fn ignored(hooks: &Hooks, data: &Map<String, Value>) -> bool {
    hooks
        .ignore_null
        .iter()
        .any(|key| data.get(key).is_some_and(Value::is_null))
}

/// The action of the hook input `input` of a CLI.
pub fn action(hooks: &Hooks, input: &Value) -> Action {
    let Some(data) = input.as_object() else {
        return Action::None;
    };
    if ignored(hooks, data) {
        return Action::None;
    }
    let Some(event) = data.get(&hooks.event_key).and_then(Value::as_str) else {
        return Action::None;
    };
    for rule in hooks.rules.iter().filter(|rule| rule.event == event) {
        let Some(field) = &rule.field else {
            return rule.action;
        };
        let value = match data.get(field) {
            Some(Value::String(text)) => text.clone(),
            Some(Value::Number(number)) => number.to_string(),
            Some(Value::Bool(flag)) => flag.to_string(),
            _ => continue,
        };
        if rule.values.contains(&value) {
            return rule.action;
        }
    }
    hooks.events.get(event).copied().unwrap_or_default()
}

/// The changes of the pane options for an action.
pub fn changes(action: Action) -> Vec<PaneOption> {
    match action {
        Action::Prompt => vec![
            PaneOption::Set(STATE, "busy".to_string()),
            PaneOption::Format(PROMPTS, NEXT_PROMPT.to_string()),
            PaneOption::Unset(WAITING),
        ],
        Action::Busy => vec![
            PaneOption::Set(STATE, "busy".to_string()),
            PaneOption::Unset(WAITING),
        ],
        Action::Idle => vec![
            PaneOption::Set(STATE, "idle".to_string()),
            PaneOption::Set(IDLE_SINCE, now().to_string()),
            PaneOption::Unset(WAITING),
        ],
        Action::Wait => vec![PaneOption::Set(WAITING, "1".to_string())],
        Action::Clear => vec![PaneOption::Unset(WAITING)],
        Action::None => Vec::new(),
    }
}

/// The ID of the CLI session in the hook input `input`, at the key of `[clis.resume]`. None for an
/// event of a different thread or of a subagent: the pane keeps the ID of its main session. None
/// also for a text that is not a session ID.
fn session_id(cli: &Cli, input: &Value) -> Option<String> {
    let resume = cli.resume.as_ref()?;
    let data = input.as_object()?;
    let child = |key: &String| data.get(key).is_some_and(|value| !value.is_null());
    if ignored(&cli.hooks, data) || resume.child_key.as_ref().is_some_and(child) {
        return None;
    }
    text_at(input, &resume.session_key).filter(|id| is_cli_session(id))
}

/// The input of the CLI, the pane and the catalog entry of the CLI `cli`. None outside an agent pane
/// of that CLI: with no `$TMUX_PANE`, or with a `$LOOPNESS_CLI` of a different CLI.
pub fn context(cli: Option<&str>) -> Option<(String, PaneId, Cli)> {
    // Read the full input first: the CLI writes to a pipe, and a pipe with no reader fails.
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    let cli = cli?;
    if env::var(ENV_CLI).ok().as_deref() != Some(cli) {
        return None;
    }
    let pane = env::var("TMUX_PANE")
        .ok()
        .filter(|pane| pane.starts_with('%'))?;
    let entry = catalog::clis_without_caches().ok()?.get(cli)?.clone();
    Some((input, PaneId(pane), entry))
}

/// Run `loopness hook <cli>`.
pub fn run(cli: Option<&str>) {
    let Some((input, pane, entry)) = context(cli) else {
        return;
    };
    let Ok(value) = serde_json::from_str::<Value>(&input) else {
        return;
    };
    let tmux = Tmux::current();
    // The folder of the agent, not the folder of the tool call: the agent selects that one.
    let folder = || {
        let folder = tmux.display(&pane.0, "#{pane_start_path}").ok();
        folder.filter(|path| !path.is_empty()).map(PathBuf::from)
    };
    let answer = match value.as_object() {
        Some(data) if !ignored(&entry.hooks, data) => approval::answer(&entry, &value, folder),
        _ => None,
    };
    // With an answer, the CLI does not wait for a person: it goes on with the tool.
    let action = answer.map_or_else(|| action(&entry.hooks, &value), |_| Action::Busy);
    let mut changes = changes(action);
    // The same tmux call keeps the ID of the CLI session (rule 11).
    if let Some(id) = session_id(&entry, &value) {
        changes.push(PaneOption::Set(CLI_SESSION, id));
    }
    let changed = tmux.update_pane_options(&pane, &changes);
    if let (Some(answer), Ok(())) = (answer, changed) {
        output::say(answer);
    }
}
