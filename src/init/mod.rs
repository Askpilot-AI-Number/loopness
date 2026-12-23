//! `loopness init`: make or change the project in the current folder.
//!
//! The steps: the tools, the project name, the git flow, the GitHub owner, the services, the exec
//! mode of each service, the AI agent CLI, the plan, and the apply step. With an answers file, init
//! asks no question: a key that the file does not have gets its default. With no answers file, a
//! person answers in a form in the terminal (`questions.rs`), and the answers become the data of an
//! answers file. With no terminal, each question gets its default.
//!
//! init changes nothing before the plan: the installs, the new folders, the GitHub repositories and
//! the files are steps of the apply step, after init checks the new config.

pub mod ask;
pub mod managed;
mod questions;
pub mod update;

use crate::assets::sync;
use crate::catalog::{self, Docker, Manager, Program};
use crate::config::lock::Lock;
use crate::config::registry::{self, Registry};
use crate::config::{self, CONFIG_FILE, Config, Exec, Flow, Git, Host, Service, Ship, Vcs, edit};
use crate::detect::program::{self, Found};
use crate::output::{dim, end, field, gap, line, result, section, step};
use crate::process;
use crate::ui::form::{Form, Head};
use crate::vcs::github::GitHub;
use crate::vcs::{self, Account, VcsHost, Visibility};
use crate::{say, ui};
use anyhow::{Context, Result, bail};
use ask::Asker;
use questions::Facts;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The question of the writing rule (decision D17).
const STE_QUESTION: &str = "Do the agents write in Simplified Technical English (ASD-STE100)?";

/// The question of the ship way (`docs/scenarios/ship.md`).
pub(crate) const SHIP_QUESTION: &str = "Who commits and merges after SHIP?";

/// The 3 ship ways, with the text of each option of the question.
pub(crate) const SHIP_OPTIONS: [(Ship, &str); 3] = [
    (Ship::Person, "person: you commit and merge"),
    (Ship::Ask, "ask: the Architect asks you after each SHIP"),
    (
        Ship::Auto,
        "auto: the agents commit and merge through a pull request",
    ),
];

/// The 2 agent folders of each project, relative to the project root.
pub const AGENT_FOLDERS: [&str; 2] = [".loopness/the-architect", ".loopness/codereview"];

/// The options of `loopness init`.
pub struct Options {
    pub answers: Option<PathBuf>,
    pub dry_run: bool,
}

/// The answers file: the keys of `loopness.toml` that the person gives, and an `[init]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Answers {
    /// A full config can be an answers file: its schema has no question.
    #[allow(dead_code)]
    schema: Option<i64>,
    #[serde(default)]
    project: AnswerProject,
    #[serde(default)]
    git: AnswerGit,
    #[serde(default)]
    vcs: AnswerVcs,
    #[serde(default)]
    agents: AnswerAgents,
    services: Option<Vec<Service>>,
    #[serde(default)]
    init: AnswerInit,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnswerProject {
    name: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnswerGit {
    flow: Option<Flow>,
    release: Option<String>,
    integration: Option<String>,
    ship: Option<Ship>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnswerVcs {
    #[allow(dead_code)]
    host: Option<Host>,
    owner: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnswerAgents {
    cli: Option<String>,
    model: Option<String>,
    effort: Option<String>,
    ste: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnswerInit {
    /// The keys of the tools and the CLIs to install.
    install: Option<Vec<String>>,
    /// The services to make.
    new_services: Option<Vec<AnswerNewService>>,
    /// Make a GitHub repository for each new service with no `github` of its own.
    github: Option<bool>,
    visibility: Option<Visibility>,
}

/// An item of `new_services`: only the name, or a table that can have its own GitHub answer.
#[derive(Debug, Deserialize)]
#[serde(
    untagged,
    deny_unknown_fields,
    expecting = "give a name, or a table with `name` and `github` (\"no\", \"private\" or \"public\")"
)]
enum AnswerNewService {
    Name(String),
    Table {
        name: String,
        github: Option<GithubAnswer>,
    },
}

/// The GitHub answer for 1 new service.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum GithubAnswer {
    No,
    Private,
    Public,
}

impl GithubAnswer {
    /// The repository that init makes, or None for no repository.
    fn visibility(self) -> Option<Visibility> {
        match self {
            GithubAnswer::No => None,
            GithubAnswer::Private => Some(Visibility::Private),
            GithubAnswer::Public => Some(Visibility::Public),
        }
    }
}

/// A service that init makes: a new folder with `git init`, and maybe a GitHub repository.
struct NewService {
    name: String,
    github: Option<Visibility>,
}

/// A program that init installs in the apply step.
struct Install<'a> {
    program: &'a Program,
    command: String,
}

/// The answers of the file `path`. With no file, no answer.
fn answers_file(path: Option<&Path>) -> Result<Answers> {
    let Some(path) = path else {
        return Ok(Answers::default());
    };
    let text =
        fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    toml::from_str(&text).with_context(|| format!("{} is not a valid answers file", path.display()))
}

/// True when a person answers in the form. A terminal that cannot show the form gives an error.
fn asks_person(options: &Options) -> Result<bool> {
    let person = options.answers.is_none() && std::io::stdin().is_terminal();
    if person && !ask::terminal() {
        bail!(
            "this terminal cannot show the questions of init. Give the answers in a file: `loopness init --answers FILE`"
        );
    }
    Ok(person)
}

/// Run `loopness init` in the folder `cwd`. The folder becomes the project root (decision D6).
pub fn run(cwd: &Path, options: &Options) -> Result<()> {
    let root = cwd.to_path_buf();
    let answers = answers_file(options.answers.as_deref())?;
    let person = asks_person(options)?;
    let ask = Asker::new(person);
    let current = if root.join(CONFIG_FILE).is_file() {
        Some(config::load(&root)?)
    } else {
        None
    };
    let tools = catalog::tools()?;
    let catalog = catalog::clis()?;
    let clis: Vec<Program> = catalog.clis.iter().map(catalog::Cli::program).collect();
    let registry_path = registry::path()?;
    let mut registry = Registry::load(&registry_path)?;
    say!(
        "{}",
        dim(&format!(
            "loopness {}: init in {}",
            crate::VERSION,
            root.display()
        ))
    );

    let found = probe(&tools);
    let account = found.get("gh").map(|gh| {
        GitHub {
            gh: gh.path.clone(),
        }
        .account()
    });
    let answers = match person {
        true => {
            let programs = Programs {
                tools: &tools,
                clis: &clis,
                catalog: &catalog,
                found: &found,
            };
            ask_person(
                &root,
                current.as_ref(),
                &registry,
                &programs,
                account.as_ref(),
            )?
        }
        false => answers,
    };

    section("Tools");
    let (mut found, installs, usable) =
        tools_section(&tools, &clis, found, answers.init.install.as_deref(), &ask);

    ask.section("Project");
    let name = project_name(
        &root,
        answers.project.name.as_deref(),
        current.as_ref(),
        &ask,
    );
    registry.check(&name, &root)?;
    let git = git_flow(&answers.git, current.as_ref().map(|c| &c.git), &ask);
    let vcs = owner(
        &answers.vcs,
        current.as_ref().and_then(|c| c.vcs.as_ref()),
        account.as_ref(),
        &ask,
    );
    let can_make_repository = matches!(account, Some(Account::SignedIn { .. })) && vcs.is_some();

    ask.section("Services");
    let (mut services, new_services) = services(
        &root,
        &name,
        &answers,
        current.as_ref(),
        can_make_repository,
        &tools.docker,
        &ask,
    )?;
    let languages = catalog::languages()?;
    add_languages(
        &root,
        &mut services,
        current.as_ref(),
        found.get("git").map(|git| git.path.as_path()),
        &languages,
    );

    ask.section("Agents");
    let cli = agent_cli(
        &answers.agents.cli,
        current.as_ref(),
        &usable,
        &clis[0],
        &ask,
    );
    let Some(entry) = catalog.get(&cli) else {
        bail!(
            "[agents] cli: `{cli}` is not in the CLI catalog. The CLIs: {}",
            catalog.keys().join(", ")
        );
    };
    let (model, effort) = model_and_effort(
        &answers.agents,
        current.as_ref().map(|c| &c.agents),
        entry,
        &ask,
    );
    let ste = writing_rule(answers.agents.ste, current.as_ref(), &ask);

    // The new config, checked before any change.
    let mut document = edit::open(&root)?;
    edit::set_project(&mut document, &name);
    edit::set_git(&mut document, &git);
    edit::set_vcs(&mut document, vcs.as_ref());
    edit::set_agents(&mut document, &cli, &model, &effort, ste);
    let mut all = services.clone();
    all.extend(
        new_services
            .iter()
            .map(|new| Service::new(new.name.clone(), PathBuf::from(&new.name), Exec::Host, None)),
    );
    edit::set_services(&mut document, &all)?;
    let text = document.to_string();
    let config = config::parse(&text, Path::new("the new config"))?;
    check_git(&new_services, &found, &installs)?;

    section("Plan");
    plan_head(&root, &installs, &text);
    let mut lock = Lock::load(&root)?;
    // The managed files come from the CLI catalog of loopness only (`managed.rs`).
    let embedded = crate::catalog::clis_with(None)?;
    let package = managed::package(&root, &config, &embedded, &lock)?;
    let mut steps = sync::plan(&root, &package.managed, &lock)?;
    managed::keep(&mut steps, &package);
    update::print_plan(&package, &steps);
    let folders: Vec<&str> = AGENT_FOLDERS
        .into_iter()
        .filter(|folder| !root.join(folder).is_dir())
        .collect();
    plan_tail(&root, &name, &folders, &new_services, &config);
    if options.dry_run {
        end("note", "Dry run: no change.");
        return Ok(());
    }
    if person && !ui::confirm("Apply this plan?")? {
        end("note", "No change.");
        return Ok(());
    }

    section("Apply");
    install_tools(&installs, &mut found);
    for new in &new_services {
        make_service(&root, new, &config, &found)?;
    }
    edit::save(&root, &document)?;
    line("ok", CONFIG_FILE);
    update::install(
        &root,
        &config,
        &embedded,
        &mut lock,
        &package.renames,
        None,
        &ask,
    )?;
    line("ok", "the managed files");
    // `update::install` wrote the managed files of the agents: each agent folder exists now.
    for folder in folders {
        line("ok", folder);
    }
    update::install_hook_files(&root, &config)?;
    registry.register(&name, &root)?;
    registry.save(&registry_path)?;
    line("ok", &format!("registry: {}", registry_path.display()));
    gap();
    end("ok", "Done. `loopness doctor` checks the project.");
    Ok(())
}

/// The tools of the catalog that are on the `PATH`.
fn probe(tools: &catalog::Tools) -> BTreeMap<String, Found> {
    tools
        .tools
        .iter()
        .filter_map(|tool| Some((tool.key.clone(), program::probe(tool)?)))
        .collect()
}

/// The programs of the catalogs, and the tools on the `PATH`.
struct Programs<'a> {
    tools: &'a catalog::Tools,
    clis: &'a [Program],
    catalog: &'a catalog::Clis,
    found: &'a BTreeMap<String, Found>,
}

/// Let the person answer in the form, and show the answers. The result is the data of an answers
/// file. Ctrl-C gives an error, and nothing changed.
fn ask_person(
    root: &Path,
    current: Option<&Config>,
    registry: &Registry,
    programs: &Programs,
    account: Option<&Account>,
) -> Result<Answers> {
    let managers = managers(programs.tools);
    let on_path = on_path(programs.clis);
    // With no CLI on the PATH, init offers each CLI, as in `tools_section`.
    let missing = programs
        .tools
        .tools
        .iter()
        .filter(|tool| !programs.found.contains_key(&tool.key))
        .chain(programs.clis.iter().filter(|_| on_path.is_empty()));
    let offers = missing
        .filter_map(|missing| {
            let command = program::install_command(missing, &managers)?;
            Some((missing, command.to_string()))
        })
        .collect();
    let project = default_name(root, current);
    let facts = Facts {
        root,
        registry,
        offers,
        on_path,
        clis: programs.catalog,
        owners: owners(current.and_then(|config| config.vcs.as_ref()), account),
        signed_in: matches!(account, Some(Account::SignedIn { .. })),
        candidates: candidates(root, &project, current)?,
        docker: &programs.tools.docker,
        selected_clis: Default::default(),
        current,
        project,
    };
    let head = Head {
        title: "Set up a project".to_string(),
        detail: short(root),
        text: "Your project, your services and your agents. Nothing changes before the last step."
            .to_string(),
    };
    let mut form = Form::new(head, Box::new(|given| facts.questions(given)));
    if !ui::fill_in(&mut form, true)? {
        bail!("you stopped init. Nothing changed.");
    }
    section("Your answers");
    // The longest title gives the column of the answers.
    let answers = form.summary();
    let sizes = answers.iter().map(|(title, _)| title.chars().count());
    let size = sizes.max().unwrap_or(0);
    for (title, text) in &answers {
        field(&format!("{title:<size$}"), text);
    }
    Ok(facts.answers(form.given()))
}

/// `folder` for a person: `~` in place of the home folder.
fn short(folder: &Path) -> String {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let home = home.filter(|home| !home.as_os_str().is_empty());
    match home.and_then(|home| folder.strip_prefix(home).ok().map(Path::to_path_buf)) {
        Some(rest) => format!("~/{}", rest.display()),
        None => folder.display().to_string(),
    }
}

fn managers(tools: &catalog::Tools) -> Vec<&Manager> {
    tools
        .managers
        .iter()
        .filter(|manager| program::find(&manager.program).is_some())
        .collect()
}

/// The AI agent CLIs that are on the `PATH`.
fn on_path(clis: &[Program]) -> Vec<&Program> {
    clis.iter()
        .filter(|cli| program::find(&cli.program).is_some())
        .collect()
}

/// The tools and the AI agent CLIs on the PATH, with an install offer for each missing tool. The
/// result: the tools on the PATH, the installs of the plan, and the CLIs that init can use.
fn tools_section<'a>(
    tools: &'a catalog::Tools,
    clis: &'a [Program],
    found: BTreeMap<String, Found>,
    install: Option<&[String]>,
    ask: &Asker,
) -> (BTreeMap<String, Found>, Vec<Install<'a>>, Vec<&'a Program>) {
    let managers = managers(tools);
    let mut installs: Vec<Install> = Vec::new();
    for tool in &tools.tools {
        match found.get(&tool.key) {
            Some(item) => {
                let version = item.version.as_deref().unwrap_or("(version unknown)");
                line("ok", &format!("{} {version}", tool.label));
            }
            None => installs.extend(offer(tool, &managers, install, ask)),
        }
    }
    let on_path = on_path(clis);
    for cli in &on_path {
        line("ok", &cli.label);
    }
    // With no CLI on the PATH, init offers each CLI. Else only the CLIs of the answers file.
    for cli in clis
        .iter()
        .filter(|cli| !on_path.iter().any(|p| p.key == cli.key))
    {
        if on_path.is_empty() || install.is_some_and(|keys| keys.contains(&cli.key)) {
            installs.extend(offer(cli, &managers, install, ask));
        }
    }
    let usable: Vec<&Program> = clis
        .iter()
        .filter(|cli| {
            on_path.iter().any(|p| p.key == cli.key)
                || installs.iter().any(|i| i.program.key == cli.key)
        })
        .collect();
    (found, installs, usable)
}

/// The name of the project: from the answers file, or the answer to the question. The default is
/// the name in the config, else a name from the folder of the root.
fn project_name(
    root: &Path,
    answer: Option<&str>,
    current: Option<&Config>,
    ask: &Asker,
) -> String {
    match answer {
        Some(name) => {
            ask.answered("Project name?", name);
            name.to_string()
        }
        None => ask.text("Project name?", &default_name(root, current)),
    }
}

/// The name in the config, else a name from the folder of the root.
fn default_name(root: &Path, current: Option<&Config>) -> String {
    match current {
        Some(config) => config.project.name.clone(),
        None => config::name_from(
            &root
                .file_name()
                .map(|n| n.to_string_lossy())
                .unwrap_or_default(),
        ),
    }
}

/// The language of each service with no language. The language of a service of the config stays
/// as the config has it, also no language: it is a value of the person. An answers file can give a
/// new value. A new service gets the main language of its files.
fn add_languages(
    root: &Path,
    services: &mut [Service],
    current: Option<&Config>,
    git: Option<&Path>,
    languages: &catalog::Languages,
) {
    for service in services
        .iter_mut()
        .filter(|service| service.language.is_none())
    {
        match current.and_then(|config| config.service(&service.name)) {
            Some(old) => service.language = old.language.clone(),
            None => {
                service.language = detect_language(git, &root.join(&service.path), languages);
            }
        }
    }
}

/// The writing rule of the agents (decision D17): from the answers file, or the answer to the
/// question. The default is the value of the config, else yes.
fn writing_rule(answer: Option<bool>, current: Option<&Config>, ask: &Asker) -> bool {
    match answer {
        Some(ste) => {
            ask.answered(STE_QUESTION, if ste { "yes" } else { "no" });
            ste
        }
        None => ask.yes_no(STE_QUESTION, current.is_none_or(|config| config.agents.ste)),
    }
}

/// An error when a new service needs git, and git is not on the PATH and not in the installs of
/// the plan.
fn check_git(
    new_services: &[NewService],
    found: &BTreeMap<String, Found>,
    installs: &[Install],
) -> Result<()> {
    let git_after = found.contains_key("git") || installs.iter().any(|i| i.program.key == "git");
    if !new_services.is_empty() && !git_after {
        bail!("a new service needs git, and git is not on the PATH");
    }
    Ok(())
}

/// The first lines of the plan: the installs, and the state of the config file with the new text
/// `text`.
fn plan_head(root: &Path, installs: &[Install], text: &str) {
    for install in installs {
        step(
            "install",
            &format!("{}: {}", install.program.label, install.command),
        );
    }
    let state = match fs::read_to_string(root.join(CONFIG_FILE)) {
        Ok(old) if old == text => "no change",
        Ok(_) => "changed",
        Err(_) => "new",
    };
    step("config", &format!("{CONFIG_FILE} ({state})"));
}

/// The last lines of the plan: the new agent folders, the new services with their GitHub
/// repositories, and the registry.
fn plan_tail(
    root: &Path,
    name: &str,
    folders: &[&str],
    new_services: &[NewService],
    config: &Config,
) {
    for folder in folders {
        step("folder", folder);
    }
    for new in new_services {
        step(
            "service",
            &format!(
                "{}: a new folder with git init -b {}",
                new.name, config.git.release
            ),
        );
        if let (Some(visibility), Some(vcs)) = (new.github, &config.vcs) {
            step(
                "GitHub",
                &format!("{}/{} ({})", vcs.owner, new.name, visibility.as_str()),
            );
        }
    }
    step("registry", &format!("{name}: {}", root.display()));
}

/// Run the installs of the plan. A tool that an install brings goes into `found`. An install that
/// fails gives a note, and init goes on.
fn install_tools(installs: &[Install], found: &mut BTreeMap<String, Found>) {
    for install in installs {
        match process::status(Command::new("sh").arg("-c").arg(&install.command)) {
            Ok(status) if status.success() => {
                line(
                    "ok",
                    &format!("{}: {}", install.program.label, install.command),
                );
                if let Some(item) = program::probe(install.program) {
                    found.insert(install.program.key.clone(), item);
                }
            }
            Ok(status) => line("note", &format!("`{}` failed: {status}", install.command)),
            Err(error) => line(
                "note",
                &format!("cannot start sh for `{}`: {error}", install.command),
            ),
        }
    }
}

/// `loopness init --done`: write the mark that `/loopness-init` ran. Then the first run of a session
/// types no `/loopness-init` (`session::first_run`).
pub fn done(cwd: &Path) -> Result<()> {
    let root = config::require_root(cwd)?;
    let mark = root.join(crate::session::INITIALIZED);
    // The mark is a file of the state folder: it has a parent folder.
    let folder = mark.parent().expect("the mark is in a folder");
    fs::create_dir_all(folder)
        .with_context(|| format!("cannot make the folder {}", folder.display()))?;
    fs::write(&mark, "ok\n").with_context(|| format!("cannot write {}", mark.display()))?;
    result(
        "ok",
        "Done: /loopness-init ran. The next session does not type /loopness-init.",
    );
    Ok(())
}

/// The main language of the files of `folder` that git knows: a key of the language catalog. None
/// with no git, outside a git repository, or with no file of a known language.
pub fn detect_language(
    git: Option<&Path>,
    folder: &Path,
    languages: &catalog::Languages,
) -> Option<String> {
    let found = crate::detect::git::languages(git?, folder, languages).ok()?;
    found.first().map(|(language, _)| language.key.clone())
}

/// Make a new service: its folder with `git init`, and its GitHub repository. If a step fails, the
/// new folder goes, and init stops before it writes the config.
fn make_service(
    root: &Path,
    new: &NewService,
    config: &Config,
    found: &BTreeMap<String, Found>,
) -> Result<()> {
    let folder = root.join(&new.name);
    let git = found.get("git").context("git is not on the PATH")?;
    let result = vcs::git::init(&git.path, &folder, &config.git.release).and_then(|()| {
        line(
            "ok",
            &format!("service {}: git init -b {}", new.name, config.git.release),
        );
        let Some(visibility) = new.github else {
            return Ok(());
        };
        // `run` gives a new service a GitHub repository only with gh, an account that is signed in,
        // and an owner (`can_make_repository`).
        let vcs = config.vcs.as_ref().expect("a GitHub owner");
        let gh = found.get("gh").expect("gh on the PATH");
        GitHub {
            gh: gh.path.clone(),
        }
        .create_repository(&vcs.owner, &new.name, visibility, &folder)?;
        line(
            "ok",
            &format!(
                "GitHub repository {}/{} ({})",
                vcs.owner,
                new.name,
                visibility.as_str()
            ),
        );
        Ok(())
    });
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&folder);
        return Err(error.context(format!(
            "init stopped. It removed the new folder {}, and it wrote no config",
            new.name
        )));
    }
    Ok(())
}

/// Offer to install a missing program. The result is the install step, if the person wants it.
fn offer<'a>(
    program: &'a Program,
    managers: &[&Manager],
    install: Option<&[String]>,
    ask: &Asker,
) -> Option<Install<'a>> {
    let Some(command) = program::install_command(program, managers) else {
        line(
            "note",
            &format!(
                "{}: not found. Install page: {}",
                program.label, program.url
            ),
        );
        return None;
    };
    let question = format!(
        "{} is not on the PATH. Install it with `{command}`?",
        program.label
    );
    let yes = match install {
        Some(keys) => {
            let yes = keys.contains(&program.key);
            ask.answered(&question, if yes { "yes" } else { "no" });
            yes
        }
        None => ask.yes_no(&question, false),
    };
    yes.then(|| Install {
        program,
        command: command.to_string(),
    })
}

fn git_flow(answers: &AnswerGit, current: Option<&Git>, ask: &Asker) -> Git {
    // An answers file with an integration branch and no flow means the integration flow.
    let answered = answers
        .flow
        .or_else(|| answers.integration.as_ref().map(|_| Flow::Integration));
    let flow = match answered {
        Some(flow) => {
            ask.answered("Git flow?", flow.as_str());
            flow
        }
        None => {
            let options = [
                "trunk: 1 branch".to_string(),
                "integration: an integration branch, then a release branch".to_string(),
            ];
            let default = usize::from(current.is_some_and(|git| git.flow == Flow::Integration));
            match ask.choice("Git flow?", &options, default) {
                0 => Flow::Trunk,
                _ => Flow::Integration,
            }
        }
    };
    let release = match &answers.release {
        Some(release) => release.clone(),
        None => ask.text(
            "Release branch?",
            current.map_or("main", |git| git.release.as_str()),
        ),
    };
    let integration = match flow {
        Flow::Trunk => None,
        Flow::Integration => Some(match &answers.integration {
            Some(integration) => integration.clone(),
            None => ask.text(
                "Integration branch?",
                current
                    .and_then(|git| git.integration.as_deref())
                    .unwrap_or("develop"),
            ),
        }),
    };
    Git {
        flow,
        release,
        integration,
        ship: ship_way(answers.ship, current, ask),
    }
}

/// The ship way: from the answers file, or the answer to the question. The default is the value of
/// the config, else `person`.
fn ship_way(answer: Option<Ship>, current: Option<&Git>, ask: &Asker) -> Ship {
    if let Some(ship) = answer {
        ask.answered(SHIP_QUESTION, ship.as_str());
        return ship;
    }
    let default = current.map(|git| git.ship).unwrap_or_default();
    let options = SHIP_OPTIONS.map(|(_, text)| text.to_string());
    // `SHIP_OPTIONS` has the order of `Ship`.
    SHIP_OPTIONS[ask.choice(SHIP_QUESTION, &options, default as usize)].0
}

/// The current owner, then the account of gh and its organizations.
fn owners(current: Option<&Vcs>, account: Option<&Account>) -> Vec<String> {
    let mut owners: Vec<String> = current
        .map(|vcs| vec![vcs.owner.clone()])
        .unwrap_or_default();
    if let Some(Account::SignedIn {
        login,
        organizations,
    }) = account
    {
        for owner in std::iter::once(login).chain(organizations) {
            if !owners.contains(owner) {
                owners.push(owner.clone());
            }
        }
    }
    owners
}

/// The GitHub owner of the new repositories: the current owner, the account of gh or 1 of its
/// organizations. The current owner is the default, also if gh does not know it.
fn owner(
    answers: &AnswerVcs,
    current: Option<&Vcs>,
    account: Option<&Account>,
    ask: &Asker,
) -> Option<Vcs> {
    let question = "GitHub owner of a new repository?";
    if let Some(owner) = &answers.owner {
        ask.answered(question, owner);
        return Some(Vcs {
            host: Host::Github,
            owner: owner.clone(),
        });
    }
    match account {
        Some(Account::SignedIn { .. }) => {}
        Some(Account::SignedOut) => line(
            "note",
            "GitHub: gh is not signed in, so init cannot make a GitHub repository. Run `gh auth login`.",
        ),
        Some(Account::Error(error)) => line("note", &format!("GitHub: gh failed: {error}")),
        // No account: gh is not on the PATH (`run`).
        None => line(
            "note",
            "GitHub: gh is not on the PATH, so init cannot make a GitHub repository.",
        ),
    }
    let owners = owners(current, account);
    if owners.is_empty() {
        return None;
    }
    let index = ask.choice(question, &owners, 0);
    Some(Vcs {
        host: Host::Github,
        owner: owners[index].clone(),
    })
}

/// The services: a folder that init finds or that a person gives, and the new services.
#[allow(clippy::too_many_arguments)]
fn services(
    root: &Path,
    project: &str,
    answers: &Answers,
    current: Option<&Config>,
    can_make_repository: bool,
    docker: &Docker,
    ask: &Asker,
) -> Result<(Vec<Service>, Vec<NewService>)> {
    let services = match &answers.services {
        Some(services) => {
            for service in services {
                ask.answered(
                    "Service?",
                    &format!("{} ({})", service.name, service.path_text()),
                );
            }
            services.clone()
        }
        None => choose_services(root, project, current, docker, ask)?,
    };
    let new_services = new_services(&answers.init);
    let needs_gh = new_services.iter().find(|new| new.github.is_some());
    if let Some(new) = needs_gh.filter(|_| !can_make_repository) {
        bail!(
            "the GitHub repository of the new service `{}` needs gh on the PATH, signed in to GitHub (`gh auth login`), and a GitHub owner",
            new.name
        );
    }
    for new in &new_services {
        ask.answered("New service?", &new.name);
        if root.join(&new.name).exists() {
            bail!(
                "the folder {} exists: give it as a service, not as a new service",
                new.name
            );
        }
    }
    Ok((services, new_services))
}

/// The new services of the answers: a person gives them in the form or in an answers file. The keys
/// `github` and `visibility` of `[init]` apply to each item with no GitHub answer of its own.
fn new_services(init: &AnswerInit) -> Vec<NewService> {
    let visibility = init.visibility.unwrap_or(Visibility::Private);
    let default = init.github.unwrap_or(false).then_some(visibility);
    let items = init.new_services.iter().flatten();
    items
        .map(|item| {
            let (name, github) = match item {
                AnswerNewService::Name(name) => (name, None),
                AnswerNewService::Table { name, github } => (name, *github),
            };
            NewService {
                name: name.clone(),
                github: github.map_or(default, GithubAnswer::visibility),
            }
        })
        .collect()
}

/// The services that a person can select: the current services, then the git folders that init finds.
fn candidates(root: &Path, project: &str, current: Option<&Config>) -> Result<Vec<Service>> {
    let mut candidates: Vec<Service> = current
        .map(|config| config.services.clone())
        .unwrap_or_default();
    for (name, path) in discover(root, project)? {
        if !candidates
            .iter()
            .any(|service| service.path == path || service.name == name)
        {
            candidates.push(Service::new(name, path, Exec::Host, None));
        }
    }
    Ok(candidates)
}

/// The services with no terminal: the current services, else each git folder.
fn choose_services(
    root: &Path,
    project: &str,
    current: Option<&Config>,
    docker: &Docker,
    ask: &Asker,
) -> Result<Vec<Service>> {
    let candidates = candidates(root, project, current)?;
    let default: Vec<usize> = match current {
        Some(config) => (0..config.services.len()).collect(),
        None => (0..candidates.len()).collect(),
    };
    for (index, service) in candidates.iter().enumerate() {
        say!(
            "      {}. {} ({})",
            index + 1,
            service.name,
            service.path_text()
        );
    }
    let picked = if candidates.is_empty() {
        Vec::new()
    } else {
        ask.numbers("Which folders are services?", candidates.len(), &default)
    };
    let mut services: Vec<Service> = picked
        .into_iter()
        .map(|index| candidates[index].clone())
        .collect();
    let is_current = |service: &Service| {
        current.is_some_and(|config| config.service(&service.name) == Some(service))
    };
    for service in services.iter_mut().filter(|service| !is_current(service)) {
        *service = with_exec(root, service.clone(), docker, ask);
    }
    for service in services.iter().filter(|service| is_current(service)) {
        ask.answered(
            &format!("Exec mode of {}?", service.name),
            service.exec.as_str(),
        );
    }
    Ok(services)
}

/// The name of a service in the folder `path` (relative to the root): the folder name, or the
/// project name for the root.
pub fn service_name(path: &Path, project: &str) -> String {
    if path == Path::new(".") {
        return project.to_string();
    }
    config::name_from(
        &path
            .file_name()
            .map(|n| n.to_string_lossy())
            .unwrap_or_default(),
    )
}

/// The git folders of the project: the root (path `.`, with the project name) if it is a git
/// repository, and each folder in the root that is not hidden and is a git repository.
fn discover(root: &Path, project: &str) -> Result<Vec<(String, PathBuf)>> {
    let mut found = Vec::new();
    if root.join(".git").exists() {
        found.push((project.to_string(), PathBuf::from(".")));
    }
    let mut folders: Vec<_> = fs::read_dir(root)
        .with_context(|| format!("cannot read {}", root.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_dir() && path.join(".git").exists())
        .filter_map(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .filter(|name| !name.starts_with('.'))
        .collect();
    folders.sort();
    for folder in folders {
        found.push((config::name_from(&folder), PathBuf::from(folder)));
    }
    Ok(found)
}

/// `path` relative to `root`, if it is a folder in the root. `.` is the root.
pub fn folder_in(root: &Path, path: &Path) -> Option<PathBuf> {
    let full = fs::canonicalize(root.join(path)).ok()?;
    let root = fs::canonicalize(root).ok()?;
    let relative = full.strip_prefix(&root).ok()?;
    if !full.is_dir() {
        return None;
    }
    Some(if relative.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        relative.to_path_buf()
    })
}

/// The exec mode that the Docker files of `folder` suggest: a compose file gives `compose-run`, a
/// Dockerfile gives `docker-exec`, else `host`.
pub fn docker_exec(folder: &Path, docker: &Docker) -> Exec {
    if docker
        .compose_files
        .iter()
        .any(|name| folder.join(name).is_file())
    {
        Exec::ComposeRun
    } else if docker
        .dockerfiles
        .iter()
        .any(|name| folder.join(name).is_file())
    {
        Exec::DockerExec
    } else {
        Exec::Host
    }
}

/// `service` with the exec mode of its Docker files. With no Docker file, the mode is `host`, and
/// the output has no question.
fn with_exec(root: &Path, service: Service, docker: &Docker, ask: &Asker) -> Service {
    // `choose_services` gives only a service that is not in the config: a found folder or a folder
    // of the person. Its mode is `host`, and it has no container.
    let default = docker_exec(&root.join(&service.path), docker);
    if default == Exec::Host {
        return service;
    }
    let options: Vec<String> = Exec::ALL
        .iter()
        .map(|exec| exec.as_str().to_string())
        .collect();
    let index = Exec::ALL
        .iter()
        .position(|exec| *exec == default)
        .unwrap_or(0);
    let exec = Exec::ALL[ask.choice(&format!("Exec mode of {}?", service.name), &options, index)];
    let container = Some(ask.text(
        &format!("Container or compose service of {}?", service.name),
        &service.name,
    ));
    Service {
        exec,
        container,
        ..service
    }
}

/// The AI agent CLI of the agents: the answer, else 1 of the usable CLIs (on the PATH or in the
/// install steps). The current CLI is the default, also if it is not on the PATH.
fn agent_cli(
    answer: &Option<String>,
    current: Option<&Config>,
    usable: &[&Program],
    first: &Program,
    ask: &Asker,
) -> String {
    let question = "AI agent CLI?";
    if let Some(cli) = answer {
        ask.answered(question, cli);
        return cli.clone();
    }
    let mut keys: Vec<String> = current
        .map(|config| vec![config.agents.cli.clone()])
        .unwrap_or_default();
    for cli in usable {
        if !keys.contains(&cli.key) {
            keys.push(cli.key.clone());
        }
    }
    if usable.is_empty() {
        line(
            "note",
            "No AI agent CLI is on the PATH. Install 1 before you start the agents.",
        );
    }
    match keys.as_slice() {
        [] => {
            ask.answered(question, &first.key);
            first.key.clone()
        }
        [only] => {
            ask.answered(question, only);
            only.clone()
        }
        many => many[ask.choice(question, many, 0)].clone(),
    }
}

/// The default model and effort of the agents: the answers, else a choice from the catalog. The
/// current values are the defaults when the CLI did not change.
fn model_and_effort(
    answers: &AnswerAgents,
    current: Option<&config::Agents>,
    cli: &catalog::Cli,
    ask: &Asker,
) -> (String, String) {
    let current = current.filter(|agents| agents.cli == cli.key);
    let model = match &answers.model {
        Some(model) => {
            ask.answered("Model?", model);
            model.clone()
        }
        None => {
            let mut ids: Vec<String> = cli.offered().map(|model| model.id.clone()).collect();
            let now = current.and_then(|agents| agents.model.as_deref());
            let want = now.unwrap_or(&cli.default_model);
            // No person selects here: the model of the config stays, also when the CLI hides it.
            if now.is_some() && !ids.iter().any(|id| id == want) {
                ids.push(want.to_string());
            }
            let default = ids.iter().position(|id| id == want).unwrap_or(0);
            ids[ask.choice("Model?", &ids, default)].clone()
        }
    };
    let effort = match &answers.effort {
        Some(effort) => {
            ask.answered("Effort?", effort);
            effort.clone()
        }
        None => {
            let efforts = cli.efforts_of(&model).to_vec();
            let want = current
                .and_then(|agents| agents.effort.as_deref())
                .unwrap_or(&cli.default_effort);
            let default = efforts
                .iter()
                .position(|effort| effort == want)
                .unwrap_or(0);
            efforts[ask.choice("Effort?", &efforts, default)].clone()
        }
    };
    (model, effort)
}
