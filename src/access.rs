//! Who can run a command (`docs/scenarios/access.md`). Some commands are only for the agents, and
//! some are only for the programs of Loopness. A person who types such a command gets an error.
//!
//! The check stops a mistake of a person. It is not a security border.

use crate::agentcli::ENV_AGENT;
use crate::cli::Cli;
use clap::error::{ContextKind, ContextValue};
use clap::{Command, CommandFactory};

/// The mark of a command that a program of Loopness starts. Only that command gets it: no pane of
/// an agent, and not the environment of the tmux server.
pub const ENV_PROGRAM: &str = "LOOPNESS_PROGRAM";
/// The value of the mark.
pub const MARK: &str = "1";

/// The commands of the agents. The name of a group is each command of it. A program command is
/// hidden in `src/cli.rs`, so it is not in this list.
const AGENT: [&str; 18] = [
    "send",
    "broadcast",
    "capture",
    "focus",
    "reviewer",
    "review start",
    "review wait-gate",
    "review status",
    "review stop",
    "review index",
    "board",
    "pane",
    "position",
    "grid",
    "release",
    "gate",
    "exec",
    "pr",
];
/// The commands of the fast path of `main`: the command line of clap does not have them.
const FAST: [&str; 2] = ["hook", "statusline"];

/// The caller of a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Caller {
    Person,
    Agent,
    Program,
}

/// The caller of this process. It removes the mark from the environment, so no child gets it: for
/// example the tests of a service, which the gate runs.
///
/// Call it at the start of `main`, before a thread starts.
pub fn caller() -> Caller {
    let set = |name: &str| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    let program = set(ENV_PROGRAM);
    // SAFETY: the process has 1 thread at the start of `main`.
    unsafe { std::env::remove_var(ENV_PROGRAM) };
    if program {
        Caller::Program
    } else if set(ENV_AGENT) {
        Caller::Agent
    } else {
        Caller::Person
    }
}

/// The text of the error of the internal command `command`.
pub fn error(command: &str) -> String {
    format!(
        "`loopness {command}` is an internal command of Loopness. Only Loopness and its agents run it."
    )
}

/// The name of the internal command in the words `words` of the command line, when `caller` cannot
/// run it. The check comes before clap reads the words, so the help of the command and a command
/// with a missing argument give the same result.
pub fn refused(caller: Caller, words: &[String]) -> Option<String> {
    if caller == Caller::Program {
        return None;
    }
    let (path, hidden, rest) = path(words);
    let path = path.join(" ");
    let agent = AGENT
        .iter()
        .any(|name| path == *name || path.starts_with(&format!("{name} ")));
    if hidden || (agent && caller == Caller::Person) {
        return Some(path);
    }
    part(caller, &path, rest).map(str::to_string)
}

/// The name of the internal part of the person command `path` in the words `rest` after it, when
/// `caller` cannot use it.
fn part(caller: Caller, path: &str, rest: &[String]) -> Option<&'static str> {
    // An option can have a value: `--done=1`. clap refuses it, but its error names the option.
    let has = |option: &str| {
        rest.iter()
            .any(|word| word.split('=').next() == Some(option))
    };
    let (name, used, program) = match path {
        "work sync" => ("work sync --events", has("--events"), true),
        "init" => ("init --done", has("--done"), false),
        "log" => ("log TEXT", has_text(rest), false),
        _ => return None,
    };
    (used && (program || caller == Caller::Person)).then_some(name)
}

/// True when the arguments of `log` have a text: each word that is not an option of `log` starts it.
fn has_text(words: &[String]) -> bool {
    words
        .iter()
        .any(|word| !["--popup", "-h", "--help"].contains(&word.as_str()))
}

/// The names of the command in `words`, true when it is a program command, and the words after it.
/// A command of the fast path gives no words after it: no caller reads them.
/// `help` before a name asks for the help of that command.
fn path(words: &[String]) -> (Vec<&str>, bool, &[String]) {
    let mut command = Cli::command();
    let mut names = Vec::new();
    let mut hidden = false;
    for (index, word) in words.iter().enumerate() {
        if word == "help" && command.has_subcommands() {
            continue;
        }
        if names.is_empty() && FAST.contains(&word.as_str()) {
            return (vec![word], true, &[]);
        }
        let Some(next) = command.find_subcommand(word).cloned() else {
            return (names, hidden, &words[index..]);
        };
        names.push(word);
        hidden |= next.is_hide_set();
        command = next;
    }
    (names, hidden, &[])
}

/// The command line with the help for `caller`: a person does not see the commands of the agents.
pub fn command(caller: Caller) -> Command {
    let command = Cli::command();
    if caller != Caller::Person {
        return command;
    }
    AGENT
        .iter()
        .fold(command, |command, path| hide(command, path))
        .mut_subcommand("init", |init| init.mut_arg("done", |arg| arg.hide(true)))
        .mut_subcommand("log", |log| log.mut_arg("text", |arg| arg.hide(true)))
}

fn hide(command: Command, path: &str) -> Command {
    match path.split_once(' ') {
        Some((group, name)) => command.mut_subcommand(group, |group| hide(group, name)),
        None => command.mut_subcommand(path, |command| command.hide(true)),
    }
}

/// Remove each internal command from the tips of `error`: clap also suggests a hidden name (clap
/// 4.6.10).
pub fn clean(caller: Caller, words: &[String], error: &mut clap::Error) {
    let (path, _, _) = path(words);
    let open = |name: &str| {
        let words: Vec<String> = path
            .iter()
            .copied()
            .chain(name.split(' '))
            .map(str::to_string)
            .collect();
        refused(caller, &words).is_none()
    };
    for kind in [ContextKind::SuggestedSubcommand, ContextKind::SuggestedArg] {
        let mut names = match error.remove(kind) {
            Some(ContextValue::Strings(names)) => names,
            Some(ContextValue::String(name)) => vec![name],
            _ => continue,
        };
        names.retain(|name| open(name));
        if !names.is_empty() {
            error.insert(kind, ContextValue::Strings(names));
        }
    }
    // The other tips are sentences with each name in quotes, for example `subcommand 'send' exists`.
    if let Some(ContextValue::StyledStrs(mut tips)) = error.remove(ContextKind::Suggested) {
        tips.retain(|tip| tip.to_string().split('\'').skip(1).step_by(2).all(open));
        if !tips.is_empty() {
            error.insert(ContextKind::Suggested, ContextValue::StyledStrs(tips));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Caller, refused};

    /// The result of `refused` for a person, an agent and a program.
    fn all(line: &str) -> [Option<String>; 3] {
        let words: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        [Caller::Person, Caller::Agent, Caller::Program].map(|caller| refused(caller, &words))
    }

    #[test]
    fn the_class_of_a_command() {
        let name = |text: &str| Some(text.to_string());
        for (line, command) in [
            ("send", "send"),
            ("send --help", "send"),
            ("help send", "send"),
            ("send help help", "send"),
            ("board", "board"),
            ("board list --json", "board list"),
            ("review help start", "review start"),
            ("release status", "release status"),
            ("init --dry-run --done", "init --done"),
            ("log --popup note", "log TEXT"),
        ] {
            assert_eq!(all(line), [name(command), None, None], "{line}");
        }
        for (line, command) in [
            ("board watch", "board watch"),
            ("review box codereview-api", "review box"),
            ("help popup", "popup"),
            ("help hook", "hook"),
            ("work sync fix --events", "work sync --events"),
        ] {
            assert_eq!(all(line), [name(command), name(command), None], "{line}");
        }
        for line in [
            "",
            "help",
            "--help",
            "--work send",
            "nothing send",
            "review",
            "review numbers",
            "work sync fix send",
            "where hook",
            "init --dry-run",
            "log",
            "log --popup",
            "log --help",
            "log -h",
        ] {
            assert_eq!(all(line), [None, None, None], "{line}");
        }
    }
}
