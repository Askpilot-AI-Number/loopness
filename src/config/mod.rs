//! The project config `.loopness/loopness.toml`.
//!
//! The project root is the folder that holds `.loopness/`. The project owns this file: a person can
//! change it, and loopness keeps the comments of the person when it writes it (see [`edit`]).

pub mod edit;
pub mod lock;
pub mod registry;

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde::de::IgnoredAny;
use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::str::FromStr;

/// The path of the config, relative to the project root.
pub const CONFIG_FILE: &str = ".loopness/loopness.toml";
/// The folder of the works of a project (`docs/scenarios/works.md`). A work `<name>` has its state
/// in `<name>/state/` and its worktrees in `<name>/tree/`.
pub const WORKS: &str = ".loopness/works";

/// The newest format of the config that this version can read.
pub const SCHEMA: i64 = 1;

/// The names of the 2 agents that each project has. A service cannot have these names.
pub const AGENTS: [&str; 2] = ["architect", "codereview"];
/// The parts of a review in parts mode (`docs/scenarios/reviewers.md`), in the order of the box.
pub const REVIEW_PARTS: [&str; 4] = ["correctness", "scenarios", "tests", "security"];
/// The start of the key of a part: `codereview.tests`. No reviewer and no service has a `.`.
pub const PART_KEY: &str = "codereview.";

/// True when `key` is the runtime key of a part of a review, for example `codereview.tests`.
pub fn is_part_key(key: &str) -> bool {
    key.strip_prefix(PART_KEY)
        .is_some_and(|part| REVIEW_PARTS.contains(&part))
}
/// The start of the name of each reviewer pane (`docs/scenarios/reviewers.md`). No service has it.
pub const REVIEWER_PREFIX: &str = "codereview-";

/// The project config.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// The format of the file. A newer loopness can write a higher number.
    pub schema: i64,
    pub project: Project,
    pub git: Git,
    /// None when the person has no GitHub account in gh.
    pub vcs: Option<Vcs>,
    pub agents: Agents,
    /// The services, in the order of the file.
    #[serde(default)]
    pub services: Vec<Service>,
    /// The reviewer panes of a session.
    #[serde(default)]
    pub reviewers: Reviewers,
    /// The CRAP check of the gate (S10a).
    #[serde(default)]
    pub crap: Crap,
    /// The optional packs (S10b): `[packs.<pack>]` with `on` and the values of the pack.
    /// `crate::packs::check` checks them with the catalog of the packs.
    #[serde(default)]
    pub packs: BTreeMap<String, toml::Table>,
}

/// `[crap]`: the CRAP check of the gate (`docs/scenarios/gate.md`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Crap {
    /// A function with a CRAP score above the limit gets the mark `!` (the maintainer, 2026-12-13).
    #[serde(default = "ten")]
    pub limit: f64,
}

impl Default for Crap {
    fn default() -> Self {
        Crap { limit: ten() }
    }
}

fn ten() -> f64 {
    10.0
}

/// `[reviewers]`: the reviewer panes of a session (`loopness reviewer`) and the mode of a review
/// (`loopness review start`, `docs/scenarios/reviewers.md`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reviewers {
    /// The keys `limit` and `part_limit` of version 0.7.1 and earlier. They have no effect: each
    /// value is good, and `loopness` tells the person at the start of a session.
    #[serde(default)]
    pub limit: Option<IgnoredAny>,
    #[serde(default)]
    pub part_limit: Option<IgnoredAny>,
    /// The mode of a review: 1 session does the 4 parts, or 4 part sessions run at the same time.
    #[serde(default)]
    pub mode: ReviewMode,
    /// A change with fewer changed lines gets solo mode: 4 sessions cost more than its review.
    #[serde(default = "eighty")]
    pub small_diff_lines: usize,
    /// The most gates of the computer that run their tests at the same time. 0: no limit.
    #[serde(default = "two")]
    pub gate_limit: usize,
    /// The most time of a part, in minutes.
    #[serde(default = "sixty")]
    pub part_timeout_minutes: f64,
    /// The minutes that a reviewer with no report is idle before the Architect gets
    /// `REVIEWER IDLE`. 0: no message.
    #[serde(default = "thirty")]
    pub idle_minutes: u64,
    /// The CLI, the model and the effort of each part: `[reviewers.parts.<part>]`. A value that
    /// is not there comes from `[agents.codereview]`.
    #[serde(default)]
    pub parts: BTreeMap<String, AgentSettings>,
}

/// The mode of a review.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReviewMode {
    #[default]
    Solo,
    Parts,
}

impl Default for Reviewers {
    fn default() -> Reviewers {
        Reviewers {
            limit: None,
            part_limit: None,
            mode: ReviewMode::Solo,
            small_diff_lines: eighty(),
            gate_limit: two(),
            part_timeout_minutes: sixty(),
            idle_minutes: thirty(),
            parts: BTreeMap::new(),
        }
    }
}

fn two() -> usize {
    2
}

fn eighty() -> usize {
    80
}

fn sixty() -> f64 {
    60.0
}

fn thirty() -> u64 {
    30
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub name: String,
}

/// The git flow of the project (decision D13).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Git {
    pub flow: Flow,
    /// The release branch. In the trunk flow, it is the only branch.
    pub release: String,
    /// The branch that gets the work before a release. Only in the integration flow.
    pub integration: Option<String>,
    /// Who ships the work after a review verdict SHIP (`docs/scenarios/ship.md`).
    #[serde(default)]
    pub ship: Ship,
}

impl Git {
    /// The branch that gets a pull request of the work: the integration branch, else the release
    /// branch.
    pub fn target(&self) -> &str {
        self.integration.as_deref().unwrap_or(&self.release)
    }
}

/// The way of the work after a review verdict SHIP. For loopness, `ask` and `auto` are the same: the
/// question of `ask` is a rule of the Architect.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Ship {
    /// The person commits and merges.
    #[default]
    Person,
    /// The Architect asks the person after each SHIP.
    Ask,
    /// The agents commit and merge through a pull request.
    Auto,
}

impl Ship {
    pub fn as_str(self) -> &'static str {
        match self {
            Ship::Person => "person",
            Ship::Ask => "ask",
            Ship::Auto => "auto",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Flow {
    Trunk,
    Integration,
}

/// The VCS host of the new repositories (decision D14).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vcs {
    pub host: Host,
    /// The account or the organization of a new repository.
    pub owner: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Host {
    Github,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Agents {
    /// The AI agent CLI of each agent that has no CLI of its own: a key of the CLI catalog.
    pub cli: String,
    /// The model of an agent that has no model of its own and uses `cli`.
    pub model: Option<String>,
    /// The effort of an agent that has no effort of its own and uses `cli`.
    pub effort: Option<String>,
    /// The values of the Architect.
    pub architect: Option<AgentSettings>,
    /// The values of the reviewers.
    pub codereview: Option<AgentSettings>,
    /// The agents write in Simplified Technical English (decision D17). The default is true.
    #[serde(default = "on")]
    pub ste: bool,
}

fn on() -> bool {
    true
}

/// The CLI, the model and the effort of 1 agent. A value that is not there comes from `[agents]`.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentSettings {
    pub cli: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
}

/// The runtime of an agent: its CLI, its model and its effort, each with the key that gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Runtime {
    pub cli: String,
    pub model: String,
    pub effort: String,
    /// The key that gave the CLI, the model and the effort: for example `services[0].cli`,
    /// `agents.model`, or `the catalog`.
    pub sources: [String; 3],
}

/// A folder with code that 1 service agent works in.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Service {
    pub name: String,
    /// The folder of the service, relative to the project root. `.` is the project root.
    pub path: PathBuf,
    /// Where the agents run the commands of the service (decision D12).
    pub exec: Exec,
    /// The container (`docker-exec`) or the compose service (`compose-run`).
    pub container: Option<String>,
    /// The main language: a key of `assets/catalog/languages.toml`. It selects the language pack.
    pub language: Option<String>,
    /// The AI agent CLI, the model and the effort of the agent of the service.
    pub cli: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// The service profile: the commands of the checks (decision D11).
    #[serde(default)]
    pub checks: Checks,
    /// The files that git ignores and that a new worktree of a work needs, relative to the service
    /// folder (`docs/scenarios/works.md`).
    #[serde(default)]
    pub work_copy: Vec<PathBuf>,
}

/// The commands of the checks of a service: `[services.checks]`. A check with no command is not
/// set.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checks {
    pub lint: Option<String>,
    pub format: Option<String>,
    pub types: Option<String>,
    pub tests: Option<String>,
    pub coverage: Option<String>,
    /// The file that the `coverage` command writes, relative to the place where the command runs.
    /// The CRAP check of the gate reads it (S10a).
    pub coverage_report: Option<String>,
}

impl Checks {
    /// The name of each key, in the order of the config.
    pub const NAMES: [&str; 6] = [
        "lint",
        "format",
        "types",
        "tests",
        "coverage",
        "coverage_report",
    ];

    /// Each key that has a value: its name and its value.
    pub fn set(&self) -> Vec<(&'static str, &str)> {
        let commands = [
            &self.lint,
            &self.format,
            &self.types,
            &self.tests,
            &self.coverage,
            &self.coverage_report,
        ];
        Self::NAMES
            .into_iter()
            .zip(commands)
            .filter_map(|(name, command)| command.as_deref().map(|command| (name, command)))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Exec {
    /// On the computer of the person.
    Host,
    /// In a container that runs: `docker exec`.
    DockerExec,
    /// In a new container of a compose service: `docker compose run`.
    ComposeRun,
}

impl Exec {
    pub const ALL: [Exec; 3] = [Exec::Host, Exec::DockerExec, Exec::ComposeRun];

    pub fn as_str(self) -> &'static str {
        match self {
            Exec::Host => "host",
            Exec::DockerExec => "docker-exec",
            Exec::ComposeRun => "compose-run",
        }
    }
}

impl fmt::Display for Exec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Exec {
    type Err = anyhow::Error;

    fn from_str(text: &str) -> Result<Exec> {
        match Exec::ALL.into_iter().find(|exec| exec.as_str() == text) {
            Some(exec) => Ok(exec),
            None => bail!("the exec mode `{text}` is not 1 of host, docker-exec, compose-run"),
        }
    }
}

impl Flow {
    pub fn as_str(self) -> &'static str {
        match self {
            Flow::Trunk => "trunk",
            Flow::Integration => "integration",
        }
    }
}

impl Service {
    /// A service with no CLI, model or effort of its own.
    pub fn new(name: String, path: PathBuf, exec: Exec, container: Option<String>) -> Service {
        Service {
            name,
            path,
            exec,
            container,
            language: None,
            cli: None,
            model: None,
            effort: None,
            checks: Checks::default(),
            work_copy: Vec::new(),
        }
    }

    /// The path with `/`, as the config has it.
    pub fn path_text(&self) -> String {
        path_text(&self.path)
    }
}

/// `path` with `/` between its parts.
pub fn path_text(path: &Path) -> String {
    let parts: Vec<_> = path.iter().map(|part| part.to_string_lossy()).collect();
    parts.join("/")
}

/// True for a name of a project or a service: lower case letters, digits and `-`, and the first
/// character is a letter or a digit.
pub fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// `text` as a valid name: lower case, and `-` for each other character.
pub fn name_from(text: &str) -> String {
    let name: String = text
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let name = name.trim_matches('-');
    if name.is_empty() {
        "project".to_string()
    } else {
        name.to_string()
    }
}

/// The project root: the first folder from `start` upward that has `.loopness/loopness.toml`.
pub fn find_root(start: &Path) -> Option<PathBuf> {
    // A worktree of the root repository has its own copy of the config: the project is the root of
    // the work.
    if let Some((root, _)) = work_of(start).filter(|(root, _)| root.join(CONFIG_FILE).is_file()) {
        return Some(root);
    }
    start
        .ancestors()
        .find(|folder| folder.join(CONFIG_FILE).is_file())
        .map(Path::to_path_buf)
}

/// The project root and the work of a folder in the code root of a work:
/// `<root>/.loopness/works/<name>/tree/…`.
pub fn work_of(path: &Path) -> Option<(PathBuf, String)> {
    let parts: Vec<Component> = path.components().collect();
    parts
        .windows(4)
        .position(|window| {
            window[0].as_os_str() == ".loopness"
                && window[1].as_os_str() == "works"
                && window[3].as_os_str() == "tree"
        })
        .map(|at| {
            let root: PathBuf = parts[..at].iter().collect();
            (
                root,
                parts[at + 2].as_os_str().to_string_lossy().into_owned(),
            )
        })
}

/// The project root of the folder `cwd`, or an error for a person.
pub fn require_root(cwd: &Path) -> Result<PathBuf> {
    match find_root(cwd) {
        Some(root) => Ok(root),
        None => bail!(
            "no project: no {CONFIG_FILE} in {} or a parent folder. Run `loopness init` in the folder that holds your repositories.",
            cwd.display()
        ),
    }
}

/// Read the config of the project at `root`.
pub fn load(root: &Path) -> Result<Config> {
    let path = root.join(CONFIG_FILE);
    let text =
        fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
    parse(&text, &path)
}

/// Read the config from `text`. `path` names the file in an error.
pub fn parse(text: &str, path: &Path) -> Result<Config> {
    // Read the schema first: a config of a newer loopness can have keys that this version does
    // not know, and then the person must update loopness.
    let table: toml::Table = text
        .parse()
        .with_context(|| format!("{} is not valid TOML", path.display()))?;
    if let Some(schema) = table.get("schema").and_then(toml::Value::as_integer)
        && schema > SCHEMA
    {
        bail!(
            "{} has the schema {schema}, and this loopness reads the schema {SCHEMA} or lower. Update loopness.",
            path.display()
        );
    }
    let config: Config = toml::from_str(text)
        .with_context(|| format!("{} is not a valid loopness config", path.display()))?;
    config
        .check()
        .with_context(|| format!("{} is not a valid loopness config", path.display()))?;
    Ok(config)
}

impl Config {
    /// The checks that the TOML types cannot do. Each error names its key.
    pub fn check(&self) -> Result<()> {
        check_name("project.name", &self.project.name)?;
        crate::packs::check(self)?;
        match (self.git.flow, &self.git.integration) {
            (Flow::Trunk, Some(_)) => {
                bail!("git.integration: only the flow `integration` has an integration branch")
            }
            (Flow::Integration, None) => {
                bail!(
                    "git.integration: the flow `integration` needs the name of its integration branch"
                )
            }
            _ => {}
        }
        let clis = crate::catalog::clis()?;
        // The defaults, then each agent: each runtime must be valid.
        self.runtime_of(&AgentSettings::default(), "agents", &clis)?;
        for agent in AGENTS
            .iter()
            .copied()
            .chain(self.services.iter().map(|s| s.name.as_str()))
        {
            self.runtime(agent, &clis)?;
        }
        for part in self.reviewers.parts.keys() {
            if !REVIEW_PARTS.contains(&part.as_str()) {
                bail!(
                    "reviewers.parts.{part}: `{part}` is not a part of a review. The parts: {}",
                    REVIEW_PARTS.join(", ")
                );
            }
            self.runtime(&format!("{PART_KEY}{part}"), &clis)?;
        }
        let mut names = HashSet::new();
        let languages = crate::catalog::languages()?;
        for (index, service) in self.services.iter().enumerate() {
            check_service(
                &format!("services[{index}]"),
                service,
                &mut names,
                &languages,
            )?;
        }
        Ok(())
    }

    /// The runtime of the agent `agent`: `architect`, `codereview` or a service. The CLI is the
    /// agent's own CLI, else `[agents] cli`. The model and the effort come from the agent, then from
    /// `[agents]` only if it has the same CLI, then from the defaults of the CLI in the catalog.
    pub fn runtime(&self, agent: &str, clis: &crate::catalog::Clis) -> Result<Runtime> {
        if let Some(part) = agent.strip_prefix(PART_KEY) {
            return self.part_runtime(part, clis);
        }
        let (settings, key) = match agent {
            "architect" | "codereview" => {
                let settings = if agent == "architect" {
                    &self.agents.architect
                } else {
                    &self.agents.codereview
                };
                (
                    settings.clone().unwrap_or_default(),
                    format!("agents.{agent}"),
                )
            }
            _ => {
                let Some(index) = self
                    .services
                    .iter()
                    .position(|service| service.name == agent)
                else {
                    bail!("no agent `{agent}`");
                };
                let service = &self.services[index];
                let settings = AgentSettings {
                    cli: service.cli.clone(),
                    model: service.model.clone(),
                    effort: service.effort.clone(),
                };
                (settings, format!("services[{index}]"))
            }
        };
        self.runtime_of(&settings, &key, clis)
    }

    /// The runtime of a part: each value of `[reviewers.parts.<part>]`, else of
    /// `[agents.codereview]`, else of `[agents]`. A part with its own CLI takes no model and no
    /// effort of the lead: they belong to the CLI of the lead.
    fn part_runtime(&self, part: &str, clis: &crate::catalog::Clis) -> Result<Runtime> {
        if !REVIEW_PARTS.contains(&part) {
            bail!("no part `{part}`. The parts: {}", REVIEW_PARTS.join(", "));
        }
        let own = self.reviewers.parts.get(part).cloned().unwrap_or_default();
        let lead = self.agents.codereview.clone().unwrap_or_default();
        // The CLIs that the lead and the part run: the model of the lead fits only its own CLI.
        let lead_cli = lead.cli.clone().unwrap_or_else(|| self.agents.cli.clone());
        let same_cli = own.cli.as_ref().is_none_or(|cli| *cli == lead_cli);
        let inherited = |mine: &Option<String>, theirs: &Option<String>| {
            mine.is_none() && theirs.is_some() && same_cli
        };
        let from_lead = [
            own.cli.is_none() && lead.cli.is_some(),
            inherited(&own.model, &lead.model),
            inherited(&own.effort, &lead.effort),
        ];
        let merged = AgentSettings {
            cli: own.cli.clone().or(lead.cli.clone()),
            model: own
                .model
                .clone()
                .or(if same_cli { lead.model.clone() } else { None }),
            effort: own
                .effort
                .clone()
                .or(if same_cli { lead.effort.clone() } else { None }),
        };
        let mut runtime = self.runtime_of(&merged, &format!("reviewers.parts.{part}"), clis)?;
        for (index, name) in ["cli", "model", "effort"].iter().enumerate() {
            if from_lead[index] {
                runtime.sources[index] = format!("agents.codereview.{name}");
            }
        }
        Ok(runtime)
    }

    fn runtime_of(
        &self,
        own: &AgentSettings,
        key: &str,
        clis: &crate::catalog::Clis,
    ) -> Result<Runtime> {
        let defaults = &self.agents;
        let (cli_key, cli_source) = match &own.cli {
            Some(cli) => (cli.clone(), format!("{key}.cli")),
            None => (defaults.cli.clone(), "agents.cli".to_string()),
        };
        let Some(cli) = clis.get(&cli_key) else {
            bail!(
                "{cli_source}: `{cli_key}` is not in the CLI catalog. The CLIs: {}",
                clis.keys().join(", ")
            );
        };
        let same = defaults.cli == cli_key;
        let pick =
            |mine: &Option<String>, default: &Option<String>, name: &str, catalog: &str| match (
                mine, default,
            ) {
                (Some(value), _) => (value.clone(), format!("{key}.{name}")),
                (None, Some(value)) if same => (value.clone(), format!("agents.{name}")),
                _ => (catalog.to_string(), "the catalog".to_string()),
            };
        let (model, model_source) = pick(&own.model, &defaults.model, "model", &cli.default_model);
        let (effort, effort_source) =
            pick(&own.effort, &defaults.effort, "effort", &cli.default_effort);
        if cli.model(&model).is_none() {
            let models: Vec<_> = cli.models.iter().map(|model| model.id.as_str()).collect();
            bail!(
                "{model_source}: `{model}` is not a model of {}. The models: {}. A local CLI catalog can add a model.",
                cli.key,
                models.join(", ")
            );
        }
        let efforts = cli.efforts_of(&model);
        if !efforts.contains(&effort) {
            bail!(
                "{effort_source}: `{effort}` is not an effort of {model}. The efforts: {}",
                efforts.join(", ")
            );
        }
        Ok(Runtime {
            cli: cli_key,
            model,
            effort,
            sources: [cli_source, model_source, effort_source],
        })
    }

    /// The service with the name `name`.
    pub fn service(&self, name: &str) -> Option<&Service> {
        self.services.iter().find(|service| service.name == name)
    }
}

/// The checks of the service `service` with the key `key` (`services[<index>]`). `names` has the
/// names of the services before it, and it gets the name of this service.
fn check_service<'a>(
    key: &str,
    service: &'a Service,
    names: &mut HashSet<&'a str>,
    languages: &crate::catalog::Languages,
) -> Result<()> {
    check_name(&format!("{key}.name"), &service.name)?;
    if let Some(language) = &service.language
        && languages.get(language).is_none()
    {
        let keys: Vec<&str> = languages
            .languages
            .iter()
            .map(|language| language.key.as_str())
            .collect();
        bail!(
            "{key}.language: `{language}` is not a key of the language catalog. The languages: {}",
            keys.join(", ")
        );
    }
    if AGENTS.contains(&service.name.as_str()) {
        bail!(
            "{key}.name: `{}` is the name of an agent of each project",
            service.name
        );
    }
    if service.name.starts_with(REVIEWER_PREFIX) {
        bail!(
            "{key}.name: `{}` starts with `{REVIEWER_PREFIX}`, as the name of a reviewer pane",
            service.name
        );
    }
    if !names.insert(service.name.as_str()) {
        bail!("{key}.name: 2 services have the name `{}`", service.name);
    }
    if !inside_root(&service.path) {
        bail!(
            "{key}.path: `{}` is not a valid path. Give `.` (the project root), or a relative path with no `.` or `..` part, for example `api`.",
            service.path.display()
        );
    }
    if let Some(path) = service
        .work_copy
        .iter()
        .find(|path| !inside_root(path) || *path == Path::new("."))
    {
        bail!(
            "{key}.work_copy: `{}` is not a valid path. Give a path in the service folder with no `.` or `..` part, for example `.env`.",
            path.display()
        );
    }
    match (service.exec, &service.container) {
        (Exec::Host, Some(_)) => {
            bail!("{key}.container: the exec mode `host` has no container")
        }
        (Exec::DockerExec | Exec::ComposeRun, None) => {
            bail!(
                "{key}.container: the exec mode `{}` needs a container",
                service.exec
            )
        }
        _ => {}
    }
    Ok(())
}

fn check_name(key: &str, name: &str) -> Result<()> {
    if !valid_name(name) {
        bail!(
            "{key}: `{name}` is not a valid name. A name has only lower case letters, digits and `-`, and it starts with a letter or a digit."
        );
    }
    Ok(())
}

/// True for `.`, or for a relative path with no `..` and no root part.
pub fn inside_root(path: &Path) -> bool {
    path == Path::new(".")
        || (path.components().next().is_some()
            && path
                .components()
                .all(|part| matches!(part, Component::Normal(_))))
}
