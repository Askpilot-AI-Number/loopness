//! The answer of loopness when an AI agent CLI asks for an approval of a command (`[clis.approval]`,
//! `docs/scenarios/agentcli.md`). The CLI can ask also for a command with an `allow` rule, when it
//! cannot read the words of the command. The answer permits a command only when the rules file of
//! loopness permits each command of its text. In each other case there is no answer, and the person
//! decides: a wrong answer is worse than a question.

use crate::agentcli::shell::{self, Command, Word};
use crate::catalog::{Approval, Cli, Rules};
use crate::config::registry;
use serde_json::Value;
use std::env;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The rules of a rules file: the words at the start of a command, for each decision.
#[derive(Default)]
struct Patterns {
    allow: Vec<Vec<String>>,
    ask: Vec<Vec<String>>,
}

/// The answer to the hook input `input` of `cli`, or None. `folder` gives the folder of the agent: it
/// runs only for a command that the reader accepts.
pub fn answer<'a>(
    cli: &'a Cli,
    input: &Value,
    folder: impl FnOnce() -> Option<PathBuf>,
) -> Option<&'a str> {
    let approval = cli.approval.as_ref()?;
    let rules = cli.rules.as_ref()?;
    let commands = shell::read(command_of(cli, approval, input)?)?;
    // A relative path is a different folder for each process.
    let folder = folder().filter(|folder| folder.is_absolute())?;
    let real = fs::canonicalize(&folder).ok()?;
    let file = real.join(&rules.file);
    // With a link in the path, the file can be the rules file of a different agent.
    if fs::canonicalize(&file).ok()? != file {
        return None;
    }
    let patterns = patterns(rules, &text_of(&file)?)?;
    let permitted = commands.iter().all(|command| patterns.permit(command))
        && !person_stops(approval, rules, &[&folder, &real], &commands)?;
    permitted.then_some(&approval.answer)
}

/// The text of the rules file `path`. None for a file that is not a regular file: a read of a named
/// pipe can wait with no end.
fn text_of(path: &Path) -> Option<String> {
    let regular = fs::metadata(path).ok()?.is_file();
    regular.then(|| fs::read_to_string(path).ok())?
}

/// The text of the command in `input`, when `input` is a question for a command.
fn command_of<'a>(cli: &Cli, approval: &Approval, input: &'a Value) -> Option<&'a str> {
    let text = |key: &str| at(input, key).and_then(Value::as_str);
    let [tool, name] = &approval.tool;
    let [other, start] = &approval.not;
    // An input with the text of a path as 1 key has 2 meanings.
    let double = |key: &String| key.contains('.') && input.get(key).is_some();
    if [tool, other, &approval.command].into_iter().any(double) {
        return None;
    }
    let event = text(&cli.hooks.event_key) == Some(&approval.event);
    // A value that is not a text is not certain.
    let command = at(input, other).is_none_or(|value| {
        value.is_null() || value.as_str().is_some_and(|it| !it.starts_with(start))
    });
    if !event || text(tool) != Some(name) || !command {
        return None;
    }
    text(&approval.command)
}

/// The value of `input` at the path `path`, with `.` between the keys.
fn at<'a>(input: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(input, |value, key| value.get(key))
}

/// The rules of `text`, the rules file of loopness. None for a line that is not a comment and not a
/// rule in the form of loopness.
fn patterns(rules: &Rules, text: &str) -> Option<Patterns> {
    let mut patterns = Patterns::default();
    let ask_line = rules.ask_line.as_deref();
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(words) = words(line, &rules.line) {
            patterns.allow.push(words);
        } else {
            patterns.ask.push(words(line, ask_line?)?);
        }
    }
    Some(patterns)
}

/// The words of `line`, a line in the form `form`. None for a different form, and with no word.
fn words(line: &str, form: &str) -> Option<Vec<String>> {
    let (start, end) = form.split_once("<words>")?;
    let list = line.strip_prefix(start)?.strip_suffix(end)?;
    // An escape can have a different meaning in the language of the CLI and in JSON.
    let list = Some(list).filter(|list| !list.contains('\\'))?;
    let words: Vec<String> = serde_json::from_str(&format!("[{list}]")).ok()?;
    (!words.is_empty()).then_some(words)
}

impl Patterns {
    /// True when an `allow` rule covers `command`, and no rule that asks covers it. A command that only
    /// prints a text of the command line needs no `allow` rule. The text of an unknown word can be each
    /// text: it is no word of an `allow` rule, and it is each word of a rule that asks.
    fn permit(&self, command: &Command) -> bool {
        let words = &command.words;
        let covers = |pattern: &Vec<String>, unknown: bool| {
            let same =
                |(word, rule): (&Word, &String)| word.as_ref().map_or(unknown, |word| word == rule);
            pattern.len() <= words.len() && words.iter().zip(pattern).all(same)
        };
        let allowed = command.prints || self.allow.iter().any(|pattern| covers(pattern, false));
        allowed && !self.ask.iter().any(|pattern| covers(pattern, true))
    }
}

/// True when a rules file of the person can stop 1 of `commands`: it has a word of `stop` and the
/// quoted program of the command. This check of the text also stops some commands with no such rule.
/// `folders` has the folder of the agent and its real path. None for a file or a folder that loopness
/// cannot read.
fn person_stops(
    approval: &Approval,
    rules: &Rules,
    folders: &[&Path],
    commands: &[Command],
) -> Option<bool> {
    let programs = commands
        .iter()
        .filter_map(|command| command.words.first()?.as_ref());
    let quoted: Vec<String> = programs
        .flat_map(|name| [format!("\"{name}\""), format!("'{name}'")])
        .collect();
    let above = |file: &str| -> Vec<PathBuf> {
        let folders = folders.iter().flat_map(|folder| folder.ancestors());
        folders.map(|folder| folder.join(file)).collect()
    };
    // The rules file of loopness in a folder above is of an other agent: a service can be the root of
    // the project.
    let own = above(&rules.file);
    for place in places(approval, above)? {
        for path in files(&place, &approval.extension)? {
            if own.contains(&path) {
                continue;
            }
            let text = text_of(&path)?;
            let stops = approval.stop.iter().any(|word| text.contains(word));
            if stops && quoted.iter().any(|name| text.contains(name)) {
                return Some(true);
            }
        }
    }
    Some(false)
}

/// The folders of the rules files, each 1 time. `above` gives the path of a relative folder in the
/// agent folder and in each folder above it. None with no home folder, and with a relative one.
fn places(approval: &Approval, above: impl Fn(&str) -> Vec<PathBuf>) -> Option<Vec<PathBuf>> {
    let [variable, default] = &approval.home;
    let home = match env::var_os(variable).filter(|value| !value.is_empty()) {
        Some(home) => PathBuf::from(home),
        None => registry::home()?.join(default.trim_start_matches("~/")),
    };
    let home = Some(home).filter(|home| home.is_absolute())?;
    let mut places = Vec::new();
    for place in &approval.folders {
        // `join` with an absolute folder gives that folder each time.
        let found = match place.strip_prefix("<home>/") {
            Some(place) => vec![home.join(place)],
            None => above(place),
        };
        for place in found {
            if !places.contains(&place) {
                places.push(place);
            }
        }
    }
    Some(places)
}

/// The files of the folder `place` whose name ends with `extension`. A folder that does not exist has
/// no file. None for a folder that loopness cannot read.
fn files(place: &Path, extension: &str) -> Option<Vec<PathBuf>> {
    let entries = match fs::read_dir(place) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Some(Vec::new()),
        entries => entries.ok()?,
    };
    // An entry with an error stays in the list as None: then the full result is None.
    let rules = |path: &Option<PathBuf>| {
        path.as_ref()
            .is_none_or(|path| path.to_string_lossy().ends_with(extension))
    };
    entries
        .map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(rules)
        .collect()
}
