//! `loopness statusline <cli>`: the status line command of an AI agent CLI in an agent pane.
//!
//! The CLI runs it with the state of its session as JSON on the input, also after a change of the
//! model or the effort. It sets `@loopness-model` of its pane, so the title line shows the model
//! and the effort that the session uses now. It prints nothing: the CLI shows no status line text.
//! Its exit code is always 0. It loads no project config, and it makes 1 tmux call (rule 11).

use crate::agentcli::MODEL;
use crate::agentcli::hook::context;
use crate::agentcli::label::pane_label;
use crate::catalog::StatusLine;
use crate::mux::{Mux, PaneOption, Tmux};
use serde_json::Value;

/// The label of the model and the effort in the status line input, or None.
pub fn label_of(keys: &StatusLine, input: &Value) -> Option<String> {
    let model = text_at(input, &keys.model)?;
    let effort = keys
        .effort
        .as_deref()
        .and_then(|path| text_at(input, path))
        .unwrap_or_default();
    Some(pane_label(&model, &effort))
}

/// The text at the JSON path `path` (keys with `.` between them). None for an empty text.
pub(crate) fn text_at(input: &Value, path: &str) -> Option<String> {
    let value = path
        .split('.')
        .try_fold(input, |value, key| value.get(key))?;
    value
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

/// Run `loopness statusline <cli>`.
pub fn run(cli: Option<&str>) {
    let Some((input, pane, entry)) = context(cli) else {
        return;
    };
    let (Some(keys), Ok(value)) = (&entry.statusline, serde_json::from_str::<Value>(&input)) else {
        return;
    };
    if let Some(label) = label_of(keys, &value) {
        let _ = Tmux::current().update_pane_options(&pane, &[PaneOption::Set(MODEL, label)]);
    }
}
