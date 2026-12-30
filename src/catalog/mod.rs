//! The data catalogs in `assets/catalog/`: the AI agent CLIs, the tools and the languages.
//!
//! A fact about a CLI, a tool or a language is data in these files, not code.

use anyhow::{Context, Result};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// A program that loopness looks for on the `PATH`: a tool or an AI agent CLI.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Program {
    pub key: String,
    pub label: String,
    pub program: String,
    pub version_args: Vec<String>,
    /// Only the tools have it. An AI agent CLI is optional, but loopness needs 1 of them.
    #[serde(default)]
    pub need: Need,
    pub url: String,
    /// The oldest version that loopness works with.
    pub min_version: Option<String>,
    /// The install command for each package manager key, and `script` for an installer that works
    /// on macOS and Linux.
    #[serde(default)]
    pub install: BTreeMap<String, String>,
    pub ready: Option<Ready>,
}

/// Does loopness work with no such tool?
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Need {
    Required,
    #[default]
    Optional,
}

/// A command that tells if a tool can do its work now, for example if its server runs.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ready {
    pub args: Vec<String>,
    /// The text when the exit code is 0.
    pub ok: String,
    /// The text when the exit code is not 0.
    pub fail: String,
}

/// A package manager.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manager {
    pub key: String,
    pub program: String,
}

/// `tools.toml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tools {
    pub docker: Docker,
    /// In the order of the search.
    pub managers: Vec<Manager>,
    pub tools: Vec<Program>,
}

/// The files that tell that a service folder uses Docker.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Docker {
    pub compose_files: Vec<String>,
    pub dockerfiles: Vec<String>,
}

/// `clis.toml`: the AI agent CLIs. The comment at the start of the file tells each key.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clis {
    /// The folder of an agent folder that holds the skills (decision D16).
    pub skills_home: String,
    /// The features that the skills name with a neutral word: the rows of the CLI table.
    #[serde(default)]
    pub features: Vec<Feature>,
    pub commands: Commands,
    pub tools: ToolRules,
    pub clis: Vec<Cli>,
}

/// `[commands]`: the commands of loopness, 1 time for all CLIs.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Commands {
    /// The commands that run with no question, for each agent.
    pub allow: Vec<String>,
    /// The commands that also run with no question, for the Architect only.
    pub allow_architect: Vec<String>,
    /// The commands before which the CLI asks the person.
    pub ask: Vec<String>,
}

impl Commands {
    /// The commands that run with no question for an agent, or for the Architect.
    pub fn allowed(&self, architect: bool) -> Vec<String> {
        let own = self.allow_architect.iter().filter(|_| architect);
        self.allow.iter().chain(own).cloned().collect()
    }
}

/// `[tools]`: the tools of the loop that run with no question, 1 time for all CLIs.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolRules {
    /// The commands of a CLI with the form [`ToolForm::Wide`].
    pub allow: Vec<String>,
    /// The commands before which such a CLI asks the person: they win over `allow`.
    pub ask: Vec<String>,
    /// The commands of a CLI with the form [`ToolForm::Named`]: none of them covers a command of
    /// `ask`.
    pub named: Vec<String>,
}

/// The form of the rules for the tools that a CLI gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolForm {
    /// Each tool, and the CLI asks before a command of `ask`.
    Wide,
    /// Only named subcommands: loopness cannot give the CLI a rule that asks before a command.
    Named,
}

/// A feature that the skills name with a neutral word.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Feature {
    pub key: String,
    pub title: String,
}

/// 1 AI agent CLI.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cli {
    pub key: String,
    pub label: String,
    pub program: String,
    pub version_args: Vec<String>,
    pub url: String,
    #[serde(default)]
    pub install: BTreeMap<String, String>,
    /// The models that are valid in a config. After [`Clis::with_model_caches`], the models of the
    /// cache come first.
    pub models: Vec<Model>,
    pub model_cache: Option<ModelCache>,
    pub model_command: Option<ModelCommand>,
    pub efforts: Vec<String>,
    pub default_model: String,
    pub default_effort: String,
    pub skills_dir: String,
    pub skill_call: String,
    /// True when a second Enter is safe: `send` presses Enter again when the text stays in the
    /// input line. In a CLI with no such check, a second Enter can change or stop a running turn.
    #[serde(default)]
    pub second_enter: bool,
    /// The wait before the Enter of a message, in milliseconds: a base time, a time for each 1000
    /// characters of the message, and a most time. The CLI must read the paste first.
    pub paste_wait_ms: [u64; 3],
    /// The lists of [`Clis::commands`]. The load of the catalog fills them.
    #[serde(skip)]
    pub commands: Commands,
    /// The table of [`Clis::tools`]. The load of the catalog fills it.
    #[serde(skip)]
    pub tool_rules: ToolRules,
    /// The form of the rules for the tools. None: the CLI gets no rule for a tool.
    pub tools: Option<ToolForm>,
    /// The tools of [`ToolForm::Named`] that the CLI does not get.
    #[serde(default)]
    pub no_tools: Vec<String>,
    /// The texts of the permission rules of 1 command: `<command>` is the command, and `<exact>` is
    /// the command with its last character in brackets.
    #[serde(default)]
    pub rule_forms: Vec<String>,
    pub start: Start,
    pub settings: Option<Settings>,
    /// The rules file of a CLI that reads its permission rules from a file in the agent folder.
    pub rules: Option<Rules>,
    /// How loopness answers when the CLI asks for an approval. None: the person answers.
    pub approval: Option<Approval>,
    pub hooks: Hooks,
    pub statusline: Option<StatusLine>,
    pub screen: Screen,
    /// How the CLI does each feature: a text for each key of [`Clis::features`].
    #[serde(default)]
    pub capabilities: BTreeMap<String, String>,
    /// The instruction file of a CLI that does not read `AGENTS.md`.
    pub instructions: Option<Instructions>,
    /// How the CLI resumes a CLI session (`docs/scenarios/workspace.md`). None: the CLI gives no
    /// session ID, and it cannot resume.
    pub resume: Option<Resume>,
}

/// `[clis.resume]`: the session ID in the hook input, and the start command of a resume.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resume {
    /// The JSON path of the session ID in the hook input (keys with `.` between them).
    pub session_key: String,
    /// The key that has a value only in the hook input of a subagent with a session ID of its own.
    pub child_key: Option<String>,
    /// The resume arguments, with the part `<session>`. Empty: the CLI cannot resume.
    #[serde(default)]
    pub args: Vec<String>,
    /// True when the resume arguments come before the other arguments.
    #[serde(default)]
    pub first: bool,
    /// The templates of the start command of a resume, in place of `[clis.start]`.
    pub start: Option<Start>,
    /// Where the CLI keeps the writable roots of the person: the part `<roots-toml>`.
    pub roots: Option<Roots>,
    /// A text on the screen that shows that the resume failed.
    #[serde(default)]
    pub failed_marks: Vec<String>,
}

impl Resume {
    /// True when the screen `screen` shows that the resume failed.
    pub fn failed(&self, screen: &str) -> bool {
        self.failed_marks
            .iter()
            .any(|mark| screen.contains(mark.as_str()))
    }
}

/// `[clis.resume.roots]`: the list of the writable roots in the TOML config files of the CLI.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Roots {
    /// The config files. The last file that has the list wins, as in the CLI.
    pub files: Vec<String>,
    /// The path of the list in a file (keys with `.` between them).
    pub key: String,
}

impl Roots {
    /// The writable roots of the person for an agent in `folder`. A relative path starts at the
    /// folder of its file. Empty with no list.
    pub fn read(&self, home: Option<&Path>, folder: &Path) -> Vec<String> {
        self.files
            .iter()
            .rev()
            .find_map(|file| {
                let path = match file.strip_prefix("~/") {
                    Some(path) => home?.join(path),
                    None => folder.join(file),
                };
                self.list(&path)
            })
            .unwrap_or_default()
    }

    /// The list of the file `path`. None with no file, with no list, or with no valid TOML.
    fn list(&self, path: &Path) -> Option<Vec<String>> {
        let table: toml::Value = toml::from_str(&fs::read_to_string(path).ok()?).ok()?;
        let list = self
            .key
            .split('.')
            .try_fold(&table, |value, key| value.get(key))?;
        let full = |root: &str| match root.starts_with('~') {
            true => root.to_string(),
            false => path.with_file_name(root).display().to_string(),
        };
        let roots = list.as_array()?.iter().filter_map(toml::Value::as_str);
        Some(roots.map(full).collect())
    }
}

/// The instruction file that a CLI reads in place of `AGENTS.md`, and its 1 line that loads
/// `AGENTS.md`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instructions {
    pub file: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub id: String,
    /// The efforts of the model. None: the efforts of the CLI.
    pub efforts: Option<Vec<String>>,
    /// The model is valid in a config, but the CLI does not list it for the account.
    #[serde(skip)]
    pub hidden: bool,
}

/// `[clis.model_cache]`: the JSON file in which the CLI keeps the model list of the account of the
/// person, and the keys of the file. A key can be a path, with `.` between the keys.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelCache {
    /// The path. `~` is the home folder of the person.
    pub file: String,
    /// The file has 1 entry for each account, and the entry with the highest number at this key
    /// counts. None: the file has 1 list.
    pub newest: Option<String>,
    /// The key of the models: a list, or an object with 1 key for each model.
    pub models: String,
    /// The key of the ID of a model. None: the ID is the key of the model in the object.
    pub id: Option<String>,
    /// The key of the list of the efforts of a model.
    pub efforts: String,
    /// The key of the name of an effort. None: an effort is a text.
    pub effort: Option<String>,
    /// The CLI lists a model when this key has this text. None: each model is listed.
    pub listed: Option<[String; 2]>,
    /// The CLI hides a model when this key has a value other than `false` and null.
    pub hidden: Option<String>,
    /// A number key: the models go from the low to the high number. None: the order of the file.
    pub order: Option<String>,
    pub filter: Option<ModelFilter>,
}

/// `[clis.model_cache.filter]`: a second JSON file, with a feature that hides models of the list.
/// The value of the feature is the forced value of its first rule that has one, else its default. It
/// is an object, or a text that holds the JSON of the object.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelFilter {
    /// The path. `~` is the home folder of the person.
    pub file: String,
    /// As in [`ModelCache::newest`].
    pub newest: Option<String>,
    /// The key of the list of the rules.
    pub rules: String,
    /// The key of the forced value of a rule.
    pub force: String,
    /// The key of the default value.
    pub default: String,
    /// The key of the list of the hidden model IDs in the value.
    pub hide: String,
}

/// `[clis.model_command]`: the command of a CLI that prints the model list of the account of the
/// person, and the form of a line of its output: `<model><effort><an effort><end><other text>`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelCommand {
    /// The arguments of the program of the CLI.
    pub args: Vec<String>,
    /// The text after the ID. A line with no such text is an ID.
    pub end: String,
    /// The text between the model and the effort in an ID.
    pub effort: String,
}

/// The argument templates of the start command.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Start {
    pub model: Option<Vec<String>>,
    pub effort: Option<Vec<String>>,
    pub name: Option<Vec<String>>,
    pub trust: Option<Vec<String>>,
    /// The arguments of 1 permission rule, `<rule>`. They repeat for each rule.
    #[serde(default)]
    pub allow: Vec<String>,
    #[serde(default)]
    pub args: Vec<String>,
    /// The environment variables of the CLI: `<rules-json>` is the JSON list of the rules.
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

/// The JSON of the `<settings>` part of the start command.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    #[serde(default)]
    pub hooks: bool,
    #[serde(default)]
    pub status_line: bool,
    pub trust_key: Option<String>,
    /// True: `permissions.allow` has the rules of the CLI ([`Cli::rules_of`]).
    #[serde(default)]
    pub permissions: bool,
    /// The JSON settings file of the person, whose permission rules go into the settings too.
    pub person_settings: Option<String>,
    /// Own rules for each agent, in place of the rules of the CLI (version 0.7.1).
    pub allow: Option<Vec<String>>,
    /// Own rules for the Architect only.
    pub allow_architect: Option<Vec<String>>,
}

impl Settings {
    /// The own rules of the table. None: the table has no list.
    pub fn own_rules(&self, architect: bool) -> Option<Vec<String>> {
        own_list(&self.allow, &self.allow_architect, architect)
    }

    /// The rules of the person in the list `list` (`allow`, `ask` or `deny`) of `permissions` of
    /// `person_settings`. Empty with no list.
    pub fn person_rules(&self, home: Option<&Path>, list: &str) -> Vec<String> {
        let file = self.person_settings.as_ref();
        let file = file.and_then(|file| json_of(file, home));
        let rules = file.as_ref().and_then(|file| file.get("permissions"));
        let rules = rules.and_then(|rules| rules.get(list)?.as_array());
        let rules = rules.into_iter().flatten().filter_map(Value::as_str);
        rules.map(str::to_string).collect()
    }
}

/// The entries of `allow`, and for the Architect also of `allow_architect`. None with no list.
fn own_list(
    allow: &Option<Vec<String>>,
    allow_architect: &Option<Vec<String>>,
    architect: bool,
) -> Option<Vec<String>> {
    allow.as_ref().or(allow_architect.as_ref())?;
    let own = allow_architect.iter().filter(|_| architect);
    Some(allow.iter().chain(own).flatten().cloned().collect())
}

/// The permission rules of loopness in a file of the agent folder (`docs/scenarios/agentcli.md`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// The path of the file in the agent folder.
    pub file: String,
    /// The line of 1 command: `<words>` is the list of its words, each in quotes.
    pub line: String,
    /// The line of 1 command before which the CLI asks the person, in the form of `line`. None: the
    /// file gets no rule for a tool.
    pub ask_line: Option<String>,
    /// Own commands for each agent, in place of the common lists (version 0.7.1).
    pub allow: Option<Vec<String>>,
    /// Own commands for the Architect only.
    pub allow_architect: Option<Vec<String>>,
}

impl Rules {
    /// The own commands of the table. None: the table has no list.
    pub fn own_commands(&self, architect: bool) -> Option<Vec<String>> {
        own_list(&self.allow, &self.allow_architect, architect)
    }
}

/// `[clis.approval]`: the hook event of a CLI that asks for an approval, and the answer of loopness
/// (`docs/scenarios/agentcli.md`). A key of the hook input is a path, with `.` between the keys.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Approval {
    /// The name of the event.
    pub event: String,
    /// The key of the tool, and the tool that runs a command.
    pub tool: [String; 2],
    /// The key of the text of the command.
    pub command: String,
    /// A key, and the start of its text in a question that is not about the command.
    pub not: [String; 2],
    /// The text that permits the command.
    pub answer: String,
    /// The variable with the config folder of the CLI, and its folder when nobody set the variable.
    pub home: [String; 2],
    /// The folders of the rules files. `<home>` is the folder of `home`. A relative folder is in the
    /// agent folder and in each folder above it.
    pub folders: Vec<String>,
    /// The end of the name of a rules file.
    pub extension: String,
    /// The words of a rule that does not permit a command.
    pub stop: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hooks {
    pub delivery: Delivery,
    pub file: Option<String>,
    pub event_key: String,
    #[serde(default)]
    pub events: BTreeMap<String, Action>,
    #[serde(default)]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub ignore_null: Vec<String>,
    #[serde(default)]
    pub matcher_events: Vec<String>,
}

/// How a CLI gets the hooks of loopness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Delivery {
    /// In the `<settings>` JSON of the start command.
    Settings,
    /// In the `<hooks-toml>` part of the start command.
    Config,
    /// A file of loopness in the form of the Claude Code hooks.
    ClaudeJson,
    /// The `[[hooks]]` of a TOML file, merged with the hooks of the person.
    VibeToml,
    /// The `loopness` entry of a JSON file, merged with the entries of the person.
    AntigravityJson,
}

/// What a hook event changes in the pane options (`docs/scenarios/agentcli.md`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Prompt,
    Busy,
    Idle,
    Wait,
    Clear,
    #[default]
    None,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub event: String,
    pub field: Option<String>,
    #[serde(default)]
    pub values: Vec<String>,
    pub action: Action,
}

/// The JSON paths of the model and the effort in the status line input, with `.` between the keys.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusLine {
    pub model: String,
    pub effort: Option<String>,
}

/// The marks of the screen of a pane.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Screen {
    pub input: Input,
    pub prompt_mark: String,
    #[serde(default = "rule")]
    pub rule_char: String,
    #[serde(default = "rule")]
    pub box_top: String,
    #[serde(default = "rule")]
    pub box_bottom: String,
    pub border: Option<String>,
    #[serde(default)]
    pub placeholders: Vec<String>,
    /// The characters that the CLI draws as a decoration in its empty input line.
    #[serde(default)]
    pub decoration: String,
    /// True when the CLI draws a suggestion of its own in dim text (SGR 2) in its empty input line.
    #[serde(default)]
    pub dim_suggestions: bool,
    #[serde(default = "rule_min")]
    pub rule_min: usize,
    #[serde(default)]
    pub busy_marks: Vec<String>,
    #[serde(default)]
    pub trust_marks: Vec<String>,
    #[serde(default)]
    pub dialog_marks: Vec<String>,
    /// After its input line shows, the time in milliseconds in which the CLI can still show a
    /// question at its start. 0: no such time.
    #[serde(default)]
    pub settle_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Input {
    Box,
    Line,
}

fn rule() -> String {
    "─".to_string()
}

fn rule_min() -> usize {
    10
}

impl Clis {
    /// This catalog, with its lists of the commands and of the tools in each CLI.
    fn with_commands(mut self) -> Clis {
        for cli in &mut self.clis {
            cli.commands = self.commands.clone();
            cli.tool_rules = self.tools.clone();
        }
        self
    }

    /// The CLI with the key `key`.
    pub fn get(&self, key: &str) -> Option<&Cli> {
        self.clis.iter().find(|cli| cli.key == key)
    }

    /// The names of the skills that the first word of `text` can call: 1 name for each CLI whose form
    /// (`skill_call`) the word has. For example, `/teamwork` and `$teamwork` give `teamwork`.
    pub fn skill_calls<'a>(&self, text: &'a str) -> Vec<&'a str> {
        let word = text.split_whitespace().next().unwrap_or_default();
        self.clis
            .iter()
            .filter_map(|cli| cli.skill_call.split_once("<skill>"))
            .filter_map(|(before, after)| word.strip_prefix(before)?.strip_suffix(after))
            .filter(|name| !name.is_empty())
            .collect()
    }

    /// The keys of the CLIs, in the catalog order.
    pub fn keys(&self) -> Vec<&str> {
        self.clis.iter().map(|cli| cli.key.as_str()).collect()
    }

    /// This catalog with the model cache of each CLI in the home folder `home`. With a usable cache,
    /// the models of the CLI are the listed models of the cache, then its hidden models, then the
    /// models of the catalog that the cache does not have. With no usable cache, the models do not
    /// change.
    pub fn with_model_caches(&self, home: Option<&Path>) -> Clis {
        let mut clis = self.clone();
        for cli in &mut clis.clis {
            let cache = cli.model_cache.as_ref();
            if let Some(models) = cache.and_then(|cache| cache.read(home, &cli.efforts)) {
                cli.offer(models);
            }
        }
        clis
    }

    /// This catalog with the kept list in `folder` of each CLI with a model command.
    pub fn with_kept_lists(&self, folder: &Path) -> Clis {
        let mut clis = self.clone();
        for cli in &mut clis.clis {
            *cli = cli.with_kept_list(folder);
        }
        clis
    }

    /// This catalog with the model list of the account of the person for each CLI that has one.
    pub fn with_account_lists(&self) -> Clis {
        let clis = self.with_model_caches(crate::config::registry::home().as_deref());
        let folder = crate::config::registry::model_lists();
        clis.with_kept_lists(&folder.expect("the local catalog has a folder too"))
    }
}

/// The JSON of the file `file` of a CLI. `~` is the home folder `home`. None with no home folder,
/// with no file, or with no valid JSON.
fn json_of(file: &str, home: Option<&Path>) -> Option<Value> {
    let path = match file.strip_prefix("~/") {
        Some(path) => home?.join(path),
        None => PathBuf::from(file),
    };
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

/// The value of `value` at `key`: 1 key, or a path with `.` between the keys. A null value is no
/// value.
fn at<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    let path = || key.split('.').try_fold(value, |value, key| value.get(key));
    value
        .get(key)
        .or_else(path)
        .filter(|value| !value.is_null())
}

/// The entry of `file` with the highest number at `key`. With no `key`, the file has no entries: it
/// is the full file.
fn newest<'a>(file: &'a Value, key: Option<&str>) -> Option<&'a Value> {
    let Some(key) = key else {
        return Some(file);
    };
    file.as_object()?
        .values()
        .filter_map(|entry| Some((at(entry, key)?.as_f64()?, entry)))
        .max_by(|(a, _), (b, _)| a.total_cmp(b))
        .map(|(_, entry)| entry)
}

impl ModelCache {
    /// The models of the cache: the listed models, then the hidden models. `efforts` is the effort
    /// list of the CLI. None for a cache that is not usable: no home folder, no file, no JSON, no
    /// models, or no listed model.
    fn read(&self, home: Option<&Path>, efforts: &[String]) -> Option<Vec<Model>> {
        let file = json_of(&self.file, home)?;
        let mut entries = self.entries(newest(&file, self.newest.as_deref())?);
        if let Some(key) = &self.order {
            let number = |entry: &Value| at(entry, key).and_then(Value::as_f64);
            let number = |entry: &Value| number(entry).unwrap_or(f64::INFINITY);
            entries.sort_by(|(_, a), (_, b)| number(a).total_cmp(&number(b)));
        }
        let filter = self.filter.as_ref();
        let hide = filter.and_then(|filter| filter.read(home));
        let hide = hide.unwrap_or_default();
        let mut models: Vec<Model> = entries
            .into_iter()
            .filter_map(|(key, entry)| self.model(key, entry, efforts))
            .map(|model| Model {
                hidden: model.hidden || hide.contains(&model.id),
                ..model
            })
            .collect();
        models.sort_by_key(|model| model.hidden);
        models
            .first()
            .is_some_and(|model| !model.hidden)
            .then_some(models)
    }

    /// The entries of the models of `cache`. An entry of an object comes with its key.
    fn entries<'a>(&self, cache: &'a Value) -> Vec<(Option<&'a str>, &'a Value)> {
        match at(cache, &self.models) {
            Some(Value::Array(list)) => list.iter().map(|entry| (None, entry)).collect(),
            Some(Value::Object(table)) => table
                .iter()
                .map(|(key, entry)| (Some(key.as_str()), entry))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The model of the entry `entry` with the key `key`. None for an entry with no ID or with no
    /// effort: a model with no effort cannot be in a valid config. Its efforts have the order of
    /// `order`, and the efforts that `order` does not have come after them.
    fn model(&self, key: Option<&str>, entry: &Value, order: &[String]) -> Option<Model> {
        let id = match &self.id {
            Some(id) => at(entry, id)?.as_str()?,
            None => key?,
        };
        let mut efforts: Vec<String> = at(entry, &self.efforts)?
            .as_array()?
            .iter()
            .filter_map(|effort| match &self.effort {
                Some(key) => at(effort, key)?.as_str(),
                None => effort.as_str(),
            })
            .map(str::to_string)
            .collect();
        efforts.sort_by_key(|effort| {
            let place = order.iter().position(|known| known == effort);
            place.unwrap_or(order.len())
        });
        let listed = self.listed.as_ref().is_none_or(|[key, text]| {
            at(entry, key).and_then(Value::as_str) == Some(text.as_str())
        });
        let hidden = self.hidden.as_ref().and_then(|key| at(entry, key));
        (!efforts.is_empty()).then_some(Model {
            id: id.to_string(),
            efforts: Some(efforts),
            hidden: !listed || hidden.is_some_and(|value| *value != Value::Bool(false)),
        })
    }
}

impl ModelFilter {
    /// The IDs of the models that the filter hides. None for a filter that is not usable: it then
    /// hides no model.
    fn read(&self, home: Option<&Path>) -> Option<Vec<String>> {
        let file = json_of(&self.file, home)?;
        let entry = newest(&file, self.newest.as_deref())?;
        let rules = at(entry, &self.rules).and_then(Value::as_array);
        let mut rules = rules.into_iter().flatten();
        let value = rules
            .find_map(|rule| at(rule, &self.force))
            .or_else(|| at(entry, &self.default))?;
        // The value can be a text that holds the JSON.
        let text = value.as_str();
        let parsed: Option<Value> = text.and_then(|text| serde_json::from_str(text).ok());
        let value = parsed.as_ref().unwrap_or(value);
        let hide = at(value, &self.hide)?.as_array()?.iter();
        Some(hide.filter_map(Value::as_str).map(str::to_string).collect())
    }
}

impl ModelCommand {
    /// The models of the output `text` of the command, in the order of the lines, each with its
    /// efforts. `efforts` is the effort list of the CLI. A line with no model or with no effort of
    /// this list does not count.
    pub fn models(&self, text: &str, efforts: &[String]) -> Vec<Model> {
        let mut models: Vec<Model> = Vec::new();
        // The place of each ID in `models`, so a long output needs no search for each line.
        let mut places: BTreeMap<&str, usize> = BTreeMap::new();
        for line in text.lines() {
            let id = line.split(&self.end).next().unwrap_or_default().trim();
            let parts = efforts.iter().find_map(|effort| {
                let model = id.strip_suffix(effort)?.strip_suffix(&self.effort)?;
                (!model.is_empty()).then_some((model, effort))
            });
            let Some((id, effort)) = parts else {
                continue;
            };
            let place = *places.entry(id).or_insert(models.len());
            if place == models.len() {
                models.push(Model {
                    id: id.to_string(),
                    efforts: Some(Vec::new()),
                    hidden: false,
                });
            }
            let efforts = &mut models[place].efforts;
            efforts.get_or_insert_default().push(effort.clone());
        }
        models
    }
}

impl Cli {
    /// The tools that run with no question on this CLI, as commands.
    pub fn allowed_tools(&self) -> Vec<String> {
        let gets = |command: &&String| {
            let program = command.split(' ').next();
            !self.no_tools.iter().any(|tool| program == Some(tool))
        };
        match self.tools {
            Some(ToolForm::Wide) => self.tool_rules.allow.clone(),
            Some(ToolForm::Named) => self.tool_rules.named.iter().filter(gets).cloned().collect(),
            None => Vec::new(),
        }
    }

    /// The commands of the tools before which this CLI asks the person.
    pub fn asked_tools(&self) -> &[String] {
        match self.tools {
            Some(ToolForm::Wide) => &self.tool_rules.ask,
            _ => &[],
        }
    }

    /// The permission rules of the commands and of the tools that run with no question, in the forms
    /// of the CLI. The Architect also gets the rules of its own commands.
    pub fn rules_of(&self, architect: bool) -> Vec<String> {
        let commands = [self.commands.allowed(architect), self.allowed_tools()];
        self.in_forms(&commands.concat())
    }

    /// The permission rules of `commands` in the forms of the CLI.
    pub fn in_forms(&self, commands: &[String]) -> Vec<String> {
        let mut rules = Vec::new();
        for command in commands {
            let mut exact = command.clone();
            let last = exact.pop().map(|last| format!("[{last}]"));
            exact.extend(last);
            let rule = |form: &String| {
                form.replace("<command>", command)
                    .replace("<exact>", &exact)
            };
            rules.extend(self.rule_forms.iter().map(rule));
        }
        rules
    }

    /// Offer `models`, the model list of the account. The other models of the CLI stay valid, but
    /// they are hidden.
    fn offer(&mut self, mut models: Vec<Model>) {
        for model in self.models.drain(..) {
            if !models.iter().any(|known| known.id == model.id) {
                models.push(Model {
                    hidden: true,
                    ..model
                });
            }
        }
        self.models = models;
    }

    /// The file of the kept list in `folder`: the models that the model command gave
    /// (`src/board/models.rs`).
    pub fn kept_list(&self, folder: &Path) -> PathBuf {
        folder.join(format!("{}.json", self.key))
    }

    /// This CLI with its kept list in `folder`. A CLI with no model command, or with no usable list,
    /// does not change.
    pub fn with_kept_list(&self, folder: &Path) -> Cli {
        let mut cli = self.clone();
        let text = |text: &str| text.to_string();
        // The rules of a model cache apply to the kept list.
        let list = ModelCache {
            file: self.kept_list(folder).display().to_string(),
            newest: None,
            models: text("models"),
            id: Some(text("id")),
            efforts: text("efforts"),
            effort: None,
            listed: None,
            hidden: None,
            order: None,
            filter: None,
        };
        let command = self.model_command.as_ref();
        if let Some(models) = command.and_then(|_| list.read(None, &self.efforts)) {
            cli.offer(models);
        }
        cli
    }

    /// The CLI as a program to find on the PATH and to install.
    pub fn program(&self) -> Program {
        Program {
            key: self.key.clone(),
            label: self.label.clone(),
            program: self.program.clone(),
            version_args: self.version_args.clone(),
            need: Need::Optional,
            url: self.url.clone(),
            min_version: None,
            install: self.install.clone(),
            ready: None,
        }
    }

    pub fn model(&self, id: &str) -> Option<&Model> {
        self.models.iter().find(|model| model.id == id)
    }

    /// The models that a person can select: the models that are not hidden.
    pub fn offered(&self) -> impl Iterator<Item = &Model> {
        self.models.iter().filter(|model| !model.hidden)
    }

    /// The efforts of the model `id`: its own efforts, else the efforts of the CLI.
    pub fn efforts_of(&self, id: &str) -> &[String] {
        self.model(id)
            .and_then(|model| model.efforts.as_deref())
            .unwrap_or(&self.efforts)
    }

    /// The events that the hooks of loopness listen to: the events of `events` and of the rules.
    pub fn hook_events(&self) -> Vec<&str> {
        let mut events: Vec<&str> = self.hooks.events.keys().map(String::as_str).collect();
        for rule in &self.hooks.rules {
            if !events.contains(&rule.event.as_str()) {
                events.push(&rule.event);
            }
        }
        events
    }
}

/// `languages.toml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Languages {
    pub languages: Vec<Language>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Language {
    pub key: String,
    pub label: String,
    /// In lower case, with no dot.
    pub extensions: Vec<String>,
    /// The language pack of the language: a folder of `assets/packs/`. None: no curated pack.
    pub pack: Option<String>,
    /// The rules of the CC of the CRAP check. None: the CRAP check skips the files of the language.
    pub complexity: Option<Complexity>,
}

/// `[languages.complexity]`: the rules of the cyclomatic complexity of a language (S10a).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Complexity {
    /// The grammar of each extension.
    pub grammars: BTreeMap<String, String>,
    /// The node kinds of a function.
    pub functions: Vec<String>,
    /// The node kinds whose name comes before the names of the functions in them.
    #[serde(default)]
    pub scopes: Vec<String>,
    /// The weight of each node kind in the CC.
    pub decisions: BTreeMap<String, i64>,
    /// The names of the files with no rows (test files), with `*`.
    #[serde(default)]
    pub skip_files: Vec<String>,
    /// The names of the folders with no rows (test folders, migrations).
    #[serde(default)]
    pub skip_folders: Vec<String>,
}

impl Languages {
    /// The language with the key `key`.
    pub fn get(&self, key: &str) -> Option<&Language> {
        self.languages.iter().find(|language| language.key == key)
    }
}

/// `packs.toml`: the optional packs (decision D22, `docs/scenarios/packs.md`).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Packs {
    pub packs: Vec<Pack>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pack {
    pub key: String,
    pub label: String,
    pub description: String,
    /// The URL of the MCP server of the vendor.
    pub mcp: Option<String>,
    /// The skills of the Architect: folders of `skills/packs/<key>/architect/`.
    #[serde(default)]
    pub architect: Vec<String>,
    /// The skills of a service: folders of `skills/packs/<key>/service/`.
    #[serde(default)]
    pub service: Vec<String>,
    /// The value that gives the services of the pack.
    pub services: Option<String>,
    #[serde(default)]
    pub values: Vec<PackValue>,
    /// The paths that are not runtime (release-status).
    #[serde(default)]
    pub ignore: Vec<String>,
    /// The signals of the deploy order (release-status).
    #[serde(default)]
    pub signals: Vec<Signal>,
}

/// A value of a pack in `[packs.<key>]`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackValue {
    pub key: String,
    pub kind: ValueKind,
    pub text: String,
    #[serde(default)]
    pub optional: bool,
}

/// The kind of a value of a pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ValueKind {
    /// 1 text.
    Text,
    /// A list of services of the project.
    ServiceList,
    /// A text for each service and environment: `<key>.<service>.<environment>`.
    ServiceTable,
}

/// A signal of the deploy order of release-status: a changed file with 1 of the patterns.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Signal {
    pub label: String,
    pub patterns: Vec<String>,
}

impl Packs {
    /// The pack with the key `key`.
    pub fn get(&self, key: &str) -> Option<&Pack> {
        self.packs.iter().find(|pack| pack.key == key)
    }

    /// The keys of the packs, in the order of the catalog.
    pub fn keys(&self) -> Vec<&str> {
        self.packs.iter().map(|pack| pack.key.as_str()).collect()
    }
}

impl Pack {
    /// The value with the key `key`.
    pub fn value(&self, key: &str) -> Option<&PackValue> {
        self.values.iter().find(|value| value.key == key)
    }
}

/// The packs catalog.
pub fn packs() -> Result<Packs> {
    load("catalog/packs.toml")
}

/// The tools catalog.
pub fn tools() -> Result<Tools> {
    load("catalog/tools.toml")
}

/// The AI agent CLI catalog: the catalog of the binary, with the local catalog of the person and
/// the model list of the account of the person.
pub fn clis() -> Result<Clis> {
    Ok(clis_without_caches()?.with_account_lists())
}

/// The catalog of [`clis`] with no read of a model cache: for the hook program and the status line
/// program, which run on each tool call (rule 11), and for the board, which reads the caches again.
pub fn clis_without_caches() -> Result<Clis> {
    let local = crate::config::registry::path()?.with_file_name("clis.toml");
    clis_with(Some(&local))
}

/// The CLI catalog of the binary, with the local catalog at `local` if the file exists. A local
/// entry with a new key adds a CLI. A local entry with an existing key changes only the values that
/// it gives ([`change`]).
pub fn clis_with(local: Option<&Path>) -> Result<Clis> {
    let path = "catalog/clis.toml";
    let text = asset_text(path)?;
    // The catalog of the binary is valid: each test loads it (`docs/scenarios/catalog.md`).
    let mut base: toml::Table = text.parse().expect("the CLI catalog is valid TOML");
    let Some(local) = local.filter(|local| local.is_file()) else {
        let clis: Clis = toml::Value::Table(base)
            .try_into()
            .expect("the CLI catalog is valid");
        return Ok(clis.with_commands());
    };
    let context = || format!("the local CLI catalog {} is not valid", local.display());
    let text =
        fs::read_to_string(local).with_context(|| format!("cannot read {}", local.display()))?;
    let mine: toml::Table = text.parse().with_context(context)?;
    let entries = base
        .get_mut("clis")
        .and_then(toml::Value::as_array_mut)
        .expect("the CLI catalog has a list of clis");
    for (name, value) in mine {
        if name != "clis" {
            return Err(anyhow::anyhow!(
                "the key `{name}` is not a key of a CLI catalog"
            ))
            .with_context(context);
        }
        let Some(list) = value.as_array().cloned() else {
            return Err(anyhow::anyhow!(
                "`clis` must be a list of `[[clis]]` tables"
            ))
            .with_context(context);
        };
        for entry in list {
            let Some(table) = entry.as_table() else {
                return Err(anyhow::anyhow!("each entry of `clis` must be a table"))
                    .with_context(context);
            };
            let key = table
                .get("key")
                .and_then(toml::Value::as_str)
                .unwrap_or_default();
            match entries
                .iter_mut()
                .filter_map(toml::Value::as_table_mut)
                .find(|base| base.get("key").and_then(toml::Value::as_str) == Some(key))
            {
                Some(base) => change(base, table),
                None => entries.push(entry.clone()),
            }
        }
    }
    let clis: Clis = toml::Value::Table(base).try_into().with_context(context)?;
    Ok(clis.with_commands())
}

/// Change the CLI `base` with the values of its local entry `mine`: a table or a list replaces the
/// whole value. Its `models` turn off the `model_cache` and the `model_command` of the binary. When
/// its `models` do not have the default model of the binary, their first model is the default, so a
/// new default of the binary does not break a local catalog.
fn change(base: &mut toml::Table, mine: &toml::Table) {
    if let Some(models) = mine.get("models") {
        base.remove("model_cache");
        base.remove("model_command");
        let models = models.as_array().into_iter().flatten();
        let ids: Vec<&toml::Value> = models.filter_map(|model| model.get("id")).collect();
        let known = base
            .get("default_model")
            .is_some_and(|id| ids.contains(&id));
        if let (false, Some(first)) = (known, ids.first()) {
            base.insert("default_model".to_string(), (*first).clone());
        }
    }
    base.extend(mine.clone());
}

/// The language catalog.
pub fn languages() -> Result<Languages> {
    load("catalog/languages.toml")
}

fn load<T: DeserializeOwned>(path: &str) -> Result<T> {
    toml::from_str(asset_text(path)?).with_context(|| format!("the asset {path} is not valid"))
}

fn asset_text(path: &str) -> Result<&'static str> {
    let bytes =
        crate::assets::get(path).with_context(|| format!("the binary has no asset {path}"))?;
    std::str::from_utf8(bytes).with_context(|| format!("the asset {path} is not UTF-8"))
}
