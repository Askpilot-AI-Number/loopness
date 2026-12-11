//! The render: put the values of a project into the text of an asset.
//!
//! A token is `{{loopness:name}}`. The render replaces it with the value of `name`. Other text in
//! braces, for example `{{name}}` in an example of a different tool, stays as it is.

use anyhow::{Result, bail};
use std::collections::BTreeMap;

const START: &str = "{{loopness:";
const END: &str = "}}";

/// The text with each token replaced. `source` names the asset in an error.
///
/// A token with no value is an error: an installed file must not keep a token.
pub fn render(text: &str, values: &BTreeMap<String, String>, source: &str) -> Result<String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(START) {
        out.push_str(&rest[..at]);
        let after = &rest[at + START.len()..];
        let Some(end) = after.find(END) else {
            bail!(
                "{source}: the token at `{}` has no `{END}`",
                first_line(&rest[at..])
            );
        };
        let name = &after[..end];
        match values.get(name) {
            Some(value) => out.push_str(value),
            None => bail!("{source}: unknown token {START}{name}{END}"),
        }
        rest = &after[end + END.len()..];
    }
    out.push_str(rest);
    Ok(out)
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or(text)
}
