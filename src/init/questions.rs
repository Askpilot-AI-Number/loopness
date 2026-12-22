//! The questions of `loopness init` in a terminal (`docs/scenarios/init.md`). The form
//! (`src/ui/form.rs`) asks them. The answers become the same data as an answers file, so init then
//! runs in the same way for both.

use super::{
    AnswerNewService, Answers, GithubAnswer, SHIP_OPTIONS, SHIP_QUESTION, folder_in, service_name,
};
use crate::agentcli::label::model_label;
use crate::board::models;
use crate::catalog::{Cli, Clis, Docker, Program};
use crate::config::registry::Registry;
use crate::config::{self, Config, Exec, Flow, Service, Ship};
use crate::init::docker_exec;
use crate::ui::form::{Choice, Given, Kind, Question};
use clap::ValueEnum;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;

const TOOLS: &str = "Tools";
const PROJECT: &str = "Project";
const SERVICES: &str = "Services";
const AGENTS: &str = "Agents";
const NAME_ERROR: &str =
    "A name has only lower case letters, digits and `-`, and it starts with a letter or a digit.";

/// The facts of the computer and of the project, before the first question.
pub struct Facts<'a> {
    pub root: &'a Path,
    /// The projects of the person: a name in it is not free.
    pub registry: &'a Registry,
    pub project: String,
    pub current: Option<&'a Config>,
    /// The missing programs that init can install, with the command.
    pub offers: Vec<(&'a Program, String)>,
    /// The AI agent CLIs on the `PATH`.
    pub on_path: Vec<&'a Program>,
    pub clis: &'a Clis,
    /// The GitHub owners that the person can select.
    pub owners: Vec<String>,
    /// gh is signed in: init can make a repository.
    pub signed_in: bool,
    /// The services of the config, and the git folders that init found.
    pub candidates: Vec<Service>,
    pub docker: &'a Docker,
    /// The CLIs that the person selected, each with the model list of the account. The model command
    /// of a CLI runs 1 time.
    pub selected_clis: RefCell<BTreeMap<String, Cli>>,
}

fn choice(value: &str, label: &str, detail: &str) -> Choice {
    Choice {
        value: value.to_string(),
        label: label.to_string(),
        detail: detail.to_string(),
    }
}

/// The value of a question with 1 answer, or `default` when it has no answer yet.
fn value<'g>(given: &'g Given, id: &str, default: &'g str) -> &'g str {
    given
        .get(id)
        .and_then(|values| values.first())
        .map_or(default, String::as_str)
}

impl Facts<'_> {
    /// The questions for the answers until now.
    pub fn questions(&self, given: &Given) -> Vec<Question<'_>> {
        let mut questions = self.tools();
        questions.extend(self.project(given));
        questions.extend(self.services(given));
        questions.extend(self.agents(given));
        questions
    }

    fn tools(&self) -> Vec<Question<'_>> {
        if self.offers.is_empty() {
            return Vec::new();
        }
        let choices = self
            .offers
            .iter()
            .map(|(program, command)| choice(&program.key, &program.label, command))
            .collect();
        vec![Question {
            id: "install".to_string(),
            step: TOOLS,
            title: "Missing tools".to_string(),
            help: "These programs are not on the PATH. Which ones does init install?".to_string(),
            kind: Kind::Many(choices),
            default: Vec::new(),
        }]
    }

    fn project(&self, given: &Given) -> Vec<Question<'_>> {
        let git = self.current.map(|config| &config.git);
        let flow = match git.map(|git| git.flow) {
            Some(Flow::Integration) => Flow::Integration.as_str(),
            _ => Flow::Trunk.as_str(),
        };
        let branch = |id: &str, title: &str, help: &str, default: &str| Question {
            id: id.to_string(),
            step: PROJECT,
            title: title.to_string(),
            help: help.to_string(),
            kind: Kind::Text(Box::new(|text| {
                text.is_empty()
                    .then(|| "Give the name of a branch.".to_string())
            })),
            default: vec![default.to_string()],
        };
        let mut questions = vec![
            Question {
                id: "name".to_string(),
                step: PROJECT,
                title: "Project name".to_string(),
                help: "The name of the project in your list, and of its session.".to_string(),
                kind: Kind::Text(Box::new(|text| {
                    if !config::valid_name(text) {
                        return Some(NAME_ERROR.to_string());
                    }
                    let free = self.registry.check(text, self.root);
                    free.err().map(|error| format!("{error:#}"))
                })),
                default: vec![self.project.clone()],
            },
            Question {
                id: "flow".to_string(),
                step: PROJECT,
                title: "Git flow".to_string(),
                help: "How does a change go to a release?".to_string(),
                kind: Kind::One(vec![
                    choice(Flow::Trunk.as_str(), "Trunk", "1 branch for all the work"),
                    choice(
                        Flow::Integration.as_str(),
                        "Integration",
                        "an integration branch, then a release branch",
                    ),
                ]),
                default: vec![flow.to_string()],
            },
            branch(
                "release",
                "Release branch",
                "The branch that has the released code.",
                git.map_or("main", |git| git.release.as_str()),
            ),
        ];
        if value(given, "flow", flow) == Flow::Integration.as_str() {
            questions.push(branch(
                "integration",
                "Integration branch",
                "The branch that gets each change first.",
                git.and_then(|git| git.integration.as_deref())
                    .unwrap_or("develop"),
            ));
        }
        let ship = git.map(|git| git.ship).unwrap_or_default();
        questions.push(Question {
            id: "ship".to_string(),
            step: PROJECT,
            title: "Ship way".to_string(),
            help: SHIP_QUESTION.to_string(),
            kind: Kind::One(
                SHIP_OPTIONS
                    .iter()
                    .map(|(ship, text)| choice(ship.as_str(), text, ""))
                    .collect(),
            ),
            default: vec![ship.as_str().to_string()],
        });
        if self.owners.len() > 1 {
            questions.push(Question {
                id: "owner".to_string(),
                step: PROJECT,
                title: "GitHub owner".to_string(),
                help: "The account or the organization of a new repository.".to_string(),
                kind: Kind::One(
                    self.owners
                        .iter()
                        .map(|owner| choice(owner, owner, ""))
                        .collect(),
                ),
                default: Vec::new(),
            });
        }
        questions
    }

    /// The services that a person can select. The repository in the project folder has the name of the
    /// project, also after the person changed this name.
    fn services_to_select(&self, given: &Given) -> Vec<Service> {
        let mut services = self.candidates.clone();
        for service in &mut services {
            if service.path == Path::new(".") && !self.is_current(service) {
                service.name = value(given, "name", &self.project).to_string();
            }
        }
        services
    }

    /// The services that the person selected, and the folders that the person gave.
    fn selected(&self, given: &Given) -> Vec<Service> {
        let paths = given.get("services").cloned();
        let paths = paths.unwrap_or_else(|| self.default_services());
        let mut services = self.services_to_select(given);
        services.retain(|service| paths.contains(&service.path_text()));
        let folders = given.get("folders").into_iter().flatten();
        let paths = folders.filter_map(|folder| folder_in(self.root, Path::new(folder)));
        services.extend(paths.map(|path| {
            let name = service_name(&path, value(given, "name", &self.project));
            Service::new(name, path, Exec::Host, None)
        }));
        services
    }

    /// The paths of the services of the config, or of each candidate.
    fn default_services(&self) -> Vec<String> {
        let services = self
            .current
            .map_or(self.candidates.as_slice(), |config| &config.services);
        services.iter().map(Service::path_text).collect()
    }

    /// The project folder has a file or a folder: then a folder of it can be a service.
    fn has_files(&self) -> bool {
        let entries = std::fs::read_dir(self.root).into_iter().flatten().flatten();
        entries
            .map(|entry| entry.file_name())
            .any(|name| name != ".loopness")
    }

    fn services(&self, given: &Given) -> Vec<Question<'_>> {
        let question = |id: &str, title: &str, help: &str, kind, default| Question {
            id: id.to_string(),
            step: SERVICES,
            title: title.to_string(),
            help: help.to_string(),
            kind,
            default,
        };
        let mut questions = Vec::new();
        if !self.candidates.is_empty() {
            let choices = self
                .services_to_select(given)
                .iter()
                .map(|service| {
                    let path = service.path_text();
                    let detail = match path.as_str() {
                        "." => "this folder".to_string(),
                        path => format!("{path}/"),
                    };
                    choice(&path, &service.name, &detail)
                })
                .collect();
            questions.push(question(
                "services",
                "Services",
                "Which folders are services of this project?",
                Kind::Many(choices),
                self.default_services(),
            ));
        }
        if self.has_files() {
            let root = self.root;
            questions.push(question(
                "folders",
                "More folders",
                "Give the path of each other folder that is a service. Leave it empty to go on.",
                Kind::List(Box::new(move |text| {
                    folder_in(root, Path::new(text))
                        .is_none()
                        .then(|| format!("{text} is not a folder of the project."))
                })),
                Vec::new(),
            ));
        }
        questions.extend(self.exec_modes(given));
        let root = self.root;
        let names: Vec<String> = self
            .selected(given)
            .into_iter()
            .map(|service| service.name)
            .collect();
        questions.push(question(
            "new",
            "New services",
            "init makes a folder with a git repository for each name. Leave it empty to go on.",
            Kind::List(Box::new(move |text| {
                if !config::valid_name(text) {
                    return Some(NAME_ERROR.to_string());
                }
                (root.join(text).exists() || names.iter().any(|name| name == text))
                    .then(|| format!("The project has the folder or the service `{text}` already."))
            })),
            Vec::new(),
        ));
        let names = given.get("new").into_iter().flatten();
        questions.extend(names.filter(|_| self.signed_in).map(|name| {
            question(
                &format!("github {name}"),
                &format!("GitHub of {name}"),
                &format!("Does init make a repository on GitHub for {name}?"),
                Kind::One(vec![
                    choice("no", "No", "only the folder with its git repository"),
                    choice("private", "Yes, private", ""),
                    choice("public", "Yes, public", "each person can read the code"),
                ]),
                Vec::new(),
            )
        }));
        questions
    }

    /// The exec mode of each new service with a Docker file, and its container.
    fn exec_modes(&self, given: &Given) -> Vec<Question<'_>> {
        let mut questions = Vec::new();
        for service in self.selected(given) {
            let found = docker_exec(&self.root.join(&service.path), self.docker);
            if found == Exec::Host || self.is_current(&service) {
                continue;
            }
            let name = &service.name;
            let id = format!("exec {name}");
            let mode = value(given, &id, found.as_str()).to_string();
            questions.push(Question {
                id,
                step: SERVICES,
                title: format!("Commands of {name}"),
                help: format!(
                    "init found a Docker file in {}. Where do the commands run?",
                    service.path_text()
                ),
                kind: Kind::One(vec![
                    choice(Exec::Host.as_str(), "On this computer", ""),
                    choice(
                        Exec::DockerExec.as_str(),
                        "docker exec",
                        "in a container that runs",
                    ),
                    choice(
                        Exec::ComposeRun.as_str(),
                        "docker compose run",
                        "in a new container of a compose service",
                    ),
                ]),
                default: vec![found.as_str().to_string()],
            });
            if mode != Exec::Host.as_str() {
                questions.push(Question {
                    id: format!("container {name}"),
                    step: SERVICES,
                    title: format!("Container of {name}"),
                    help: "Its name in Docker: the container, or the compose service.".to_string(),
                    kind: Kind::Text(Box::new(|text| {
                        text.is_empty().then(|| "Give the name.".to_string())
                    })),
                    default: vec![name.clone()],
                });
            }
        }
        questions
    }

    fn is_current(&self, service: &Service) -> bool {
        self.current
            .is_some_and(|config| config.service(&service.name) == Some(service))
    }

    /// The AI agent CLIs that the person can select: the CLI of the config, the CLIs on the `PATH`,
    /// and the CLIs that init installs.
    fn usable(&self, given: &Given) -> Vec<&Cli> {
        let installs = given.get("install").map(Vec::as_slice).unwrap_or_default();
        let now = self.current.map(|config| config.agents.cli.as_str());
        let is_now = |cli: &&Cli| Some(cli.key.as_str()) == now;
        let can_run = |cli: &&Cli| {
            self.on_path.iter().any(|program| program.key == cli.key) || installs.contains(&cli.key)
        };
        let all = self.clis.clis.iter();
        let mut usable: Vec<&Cli> = all.clone().filter(is_now).collect();
        usable.extend(all.filter(|cli| !is_now(cli)).filter(can_run));
        usable
    }

    /// The question of the CLI and its answer. Its ID has the CLIs, so other CLIs give a question with
    /// no answer. With no usable CLI, the first CLI of the catalog.
    fn cli(&self, given: &Given) -> (String, &Cli) {
        let usable = self.usable(given);
        let keys: Vec<&str> = usable.iter().map(|cli| cli.key.as_str()).collect();
        let id = format!("cli {}", keys.join(" "));
        let key = value(given, &id, "");
        let cli = usable.iter().find(|cli| cli.key == key).or(usable.first());
        let cli = cli.copied().unwrap_or(&self.clis.clis[0]);
        (id, cli)
    }

    /// `cli` with the model list of its model command, after the answer that selects it: the question
    /// of the CLI, or with 1 usable CLI, the last question before the agents.
    fn with_models(&self, cli: &Cli, id: &str, given: &Given) -> Cli {
        let id = if self.usable(given).len() > 1 {
            id
        } else {
            "new"
        };
        if !given.contains_key(id) {
            return cli.clone();
        }
        let mut selected = self.selected_clis.borrow_mut();
        let listed = || models::listed(cli).unwrap_or_else(|_| cli.clone());
        let cli = selected.entry(cli.key.clone()).or_insert_with(listed);
        cli.clone()
    }

    fn agents(&self, given: &Given) -> Vec<Question<'_>> {
        let question = |id: String, title: &str, help: &str, choices, default: &str| Question {
            id,
            step: AGENTS,
            title: title.to_string(),
            help: help.to_string(),
            kind: Kind::One(choices),
            default: vec![default.to_string()],
        };
        let mut questions = Vec::new();
        let usable = self.usable(given);
        let (id, cli) = self.cli(given);
        let cli = self.with_models(cli, &id, given);
        if usable.len() > 1 {
            let choices = usable
                .iter()
                .map(|cli| choice(&cli.key, &cli.label, ""))
                .collect();
            let help = "The CLI of each agent. You can give an agent a different CLI later.";
            questions.push(question(id, "AI agent CLI", help, choices, &cli.key));
        }
        let now = self
            .current
            .map(|config| &config.agents)
            .filter(|agents| agents.cli == cli.key);
        let default = now
            .and_then(|agents| agents.model.as_deref())
            .unwrap_or(&cli.default_model);
        let id = format!("model {}", cli.key);
        let model = value(given, &id, default).to_string();
        let models = cli
            .offered()
            .map(|model| choice(&model.id, &model_label(&model.id), &model.id));
        questions.push(question(
            id,
            "Model",
            "The model of each agent.",
            models.collect(),
            default,
        ));
        let efforts = cli
            .efforts_of(&model)
            .iter()
            .map(|effort| choice(effort, effort, ""));
        let default = now
            .and_then(|agents| agents.effort.as_deref())
            .unwrap_or(&cli.default_effort);
        let help = "More effort: the agents think longer, and they use more tokens.";
        questions.push(question(
            format!("effort {model}"),
            "Effort",
            help,
            efforts.collect(),
            default,
        ));
        let ste = self.current.is_none_or(|config| config.agents.ste);
        questions.push(question(
            "ste".to_string(),
            "Writing rule",
            "How do the agents write? A simple text is easy to check.",
            vec![
                choice(
                    "yes",
                    "Simplified Technical English",
                    "short sentences and simple words (ASD-STE100)",
                ),
                choice("no", "No rule", ""),
            ],
            if ste { "yes" } else { "no" },
        ));
        questions
    }

    /// The answers of the form as the data of an answers file.
    pub fn answers(&self, given: &Given) -> Answers {
        let first = |id: &str| given.get(id).and_then(|values| values.first()).cloned();
        let mut answers = Answers::default();
        answers.init.install = Some(given.get("install").cloned().unwrap_or_default());
        answers.project.name = first("name");
        answers.git.flow = first("flow").map(|flow| match flow == Flow::Integration.as_str() {
            true => Flow::Integration,
            false => Flow::Trunk,
        });
        answers.git.release = first("release");
        answers.git.integration =
            first("integration").filter(|_| answers.git.flow == Some(Flow::Integration));
        answers.git.ship = first("ship").and_then(|ship| Ship::from_str(&ship, false).ok());
        answers.vcs.owner = first("owner");
        let mut services = self.selected(given);
        for service in &mut services {
            let Some(mode) = first(&format!("exec {}", service.name)) else {
                continue;
            };
            let exec = Exec::ALL.into_iter().find(|exec| exec.as_str() == mode);
            service.exec = exec.unwrap_or(Exec::Host);
            service.container = first(&format!("container {}", service.name))
                .filter(|_| service.exec != Exec::Host);
        }
        answers.services = Some(services);
        // Only the names of the list: the form keeps the answer of a name that the person removed.
        let names = given.get("new").into_iter().flatten();
        let new_services = names.map(|name| AnswerNewService::Table {
            name: name.clone(),
            github: first(&format!("github {name}")).map(|answer| match answer.as_str() {
                "private" => GithubAnswer::Private,
                "public" => GithubAnswer::Public,
                _ => GithubAnswer::No,
            }),
        });
        answers.init.new_services = Some(new_services.collect());
        let (_, cli) = self.cli(given);
        answers.agents.model = first(&format!("model {}", cli.key));
        let model = answers.agents.model.clone().unwrap_or_default();
        answers.agents.effort = first(&format!("effort {model}"));
        // With no usable CLI, init takes the first one too, and tells the person to install it.
        answers.agents.cli = (!self.usable(given).is_empty()).then(|| cli.key.clone());
        answers.agents.ste = first("ste").map(|answer| answer == "yes");
        answers
    }
}
