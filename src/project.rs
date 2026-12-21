//! The commands that read or change the project: `info`, `where`, `projects` and `service`.
//!
//! An agent gets the facts and the paths of the project at run time from `info` and `where`
//! (decision D8). The root comes from the current folder, so a moved project gives its new paths.

use crate::catalog;
use crate::config::registry::{self, Registry};
use crate::config::{self, AGENTS, CONFIG_FILE, Config, Exec, Flow, Service, edit};
use crate::init;
use crate::output::{dim, field, result};
use crate::say;
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};

/// The folder of an agent: `architect`, `codereview` or a service.
pub fn agent_folder(root: &Path, config: &Config, agent: &str) -> Option<PathBuf> {
    match agent {
        "architect" => Some(root.join(init::AGENT_FOLDERS[0])),
        "codereview" => Some(root.join(init::AGENT_FOLDERS[1])),
        _ => config
            .service(agent)
            .map(|service| service_folder(root, service)),
    }
}

/// The folder of the task bundles of the Architect, in the project root `root`. A work has no own
/// task folder: its Architect uses this folder.
pub fn tasks_folder(root: &Path) -> PathBuf {
    root.join(init::AGENT_FOLDERS[0]).join("tasks")
}

/// The folder of `service` under `root`: the project root, or the code root of a work.
pub fn service_folder(root: &Path, service: &Service) -> PathBuf {
    if service.path == Path::new(".") {
        root.to_path_buf()
    } else {
        root.join(&service.path)
    }
}

/// `loopness info`: the facts of the project, 1 for each line. In a work, the folder of a service
/// is its worktree.
pub fn info(cwd: &Path) -> Result<()> {
    let project = crate::session::project_here(cwd)?;
    let (root, config) = (&project.root, &project.config);
    field("project", &config.project.name);
    field("root", &root.display().to_string());
    if let Some(work) = &project.work {
        field("work", &format!("{work} (session {})", project.session()));
    }
    match (config.git.flow, &config.git.integration) {
        (Flow::Integration, Some(integration)) => field(
            "git flow",
            &format!(
                "integration (integration branch: {integration}, release branch: {})",
                config.git.release
            ),
        ),
        _ => field(
            "git flow",
            &format!("trunk (branch: {})", config.git.release),
        ),
    }
    let session = project.session_ship();
    field("ship", session.unwrap_or(config.git.ship).as_str());
    if session.is_some() {
        field("ship of loopness.toml", config.git.ship.as_str());
    }
    let owner = config.vcs.as_ref().map_or("none", |vcs| vcs.owner.as_str());
    field("GitHub owner", owner);
    field("AI agent CLI", &config.agents.cli);
    field("CRAP limit", &config.crap.limit.to_string());
    let languages = catalog::languages()?;
    for service in &config.services {
        let folder = match project.has(service) {
            true => service_folder(&project.code_root(), service)
                .display()
                .to_string(),
            false => "no worktree in the work".to_string(),
        };
        field(
            &format!("service {}", service.name),
            &format!("{folder} ({})", exec_text(service)),
        );
        if let Some(language) = &service.language {
            let label = languages
                .get(language)
                .map_or(language.as_str(), |language| language.label.as_str());
            field("  language", &format!("{language} ({label})"));
        }
        for (check, command) in service.checks.set() {
            field(&format!("  {check}"), command);
        }
    }
    Ok(())
}

fn exec_text(service: &Service) -> String {
    match &service.container {
        Some(container) => format!("exec: {}, container: {container}", service.exec),
        None => format!("exec: {}", service.exec),
    }
}

/// `loopness where AGENT`: the absolute folder of the agent. In a work, a service has its folder in
/// the worktree.
pub fn where_agent(cwd: &Path, agent: &str) -> Result<()> {
    let project = crate::session::project_here(cwd)?;
    if let Some(service) = project.config.service(agent) {
        say!("{}", project.service_folder(service)?.display());
        return Ok(());
    }
    match project.folder(agent) {
        Some(folder) => {
            say!("{}", folder.display());
            Ok(())
        }
        None => {
            let mut names: Vec<&str> = AGENTS.to_vec();
            names.extend(
                project
                    .config
                    .services
                    .iter()
                    .map(|service| service.name.as_str()),
            );
            bail!("no agent `{agent}`. The agents: {}", names.join(", "))
        }
    }
}

/// `loopness projects`: the projects of the registry.
pub fn projects() -> Result<()> {
    let registry = Registry::load(&registry::path()?)?;
    if registry.projects.is_empty() {
        result(
            "note",
            "No project. Run `loopness init` in the folder that holds your repositories.",
        );
    }
    let width = registry
        .projects
        .iter()
        .map(|entry| entry.name.len())
        .max()
        .unwrap_or(0);
    for entry in &registry.projects {
        let missing = if entry.root.join(CONFIG_FILE).is_file() {
            ""
        } else {
            "  missing"
        };
        say!(
            "{:<width$}  {}{missing}",
            entry.name,
            dim(&entry.root.display().to_string())
        );
    }
    Ok(())
}

/// `loopness service list`.
pub fn service_list(cwd: &Path) -> Result<()> {
    let root = config::require_root(cwd)?;
    let config = config::load(&root)?;
    if config.services.is_empty() {
        result("note", "No service. `loopness service add PATH` adds one.");
    }
    let width = config
        .services
        .iter()
        .map(|service| service.name.len())
        .max()
        .unwrap_or(0);
    let paths = config
        .services
        .iter()
        .map(|service| service.path_text().len())
        .max()
        .unwrap_or(0);
    for service in &config.services {
        say!(
            "{:<width$}  {:<paths$}  {}",
            service.name,
            service.path_text(),
            dim(&exec_text(service))
        );
    }
    Ok(())
}

/// `loopness service add PATH`: add a folder of the project as a service.
pub fn service_add(
    cwd: &Path,
    path: &Path,
    name: Option<&str>,
    exec: Option<&str>,
    container: Option<&str>,
) -> Result<()> {
    let root = config::require_root(cwd)?;
    let config = config::load(&root)?;
    let target = if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    };
    let Some(relative) = init::folder_in(&root, &target) else {
        bail!(
            "{} is not a folder in the project {}",
            path.display(),
            root.display()
        );
    };
    let name = match name {
        Some(name) => name.to_string(),
        None => init::service_name(&relative, &config.project.name),
    };
    let exec = match exec {
        Some(exec) => exec.parse()?,
        None => init::docker_exec(&root.join(&relative), &catalog::tools()?.docker),
    };
    let container = match (exec, container) {
        (Exec::Host, None) => None,
        (_, Some(container)) => Some(container.to_string()),
        (_, None) => Some(name.clone()),
    };
    let mut service = Service::new(name, relative, exec, container);
    service.language = init::detect_language(
        crate::detect::program::find("git").as_deref(),
        &root.join(&service.path),
        &catalog::languages()?,
    );
    let mut document = edit::open(&root)?;
    edit::add_service(&mut document, &service);
    save_checked(&root, &document)?;
    result(
        "ok",
        &format!(
            "service {}: {} ({})",
            service.name,
            service.path_text(),
            exec_text(&service)
        ),
    );
    say!(
        "Run `loopness update` to install the loopness files of {}: its AGENTS.md block and CLAUDE.md.",
        service.name
    );
    Ok(())
}

/// `loopness service set NAME`: change the language and the commands of the checks of a service.
pub fn service_set(
    cwd: &Path,
    name: &str,
    language: Option<&str>,
    changes: &[(&str, Option<&str>)],
) -> Result<()> {
    let root = config::require_root(cwd)?;
    let config = config::load(&root)?;
    if let Some(key) = language.filter(|key| !key.is_empty()) {
        let languages = catalog::languages()?;
        if languages.get(key).is_none() {
            let keys: Vec<&str> = languages
                .languages
                .iter()
                .map(|language| language.key.as_str())
                .collect();
            bail!("no language `{key}`. The languages: {}", keys.join(", "));
        }
    }
    let mut document = edit::open(&root)?;
    // A change of the language only writes no checks table.
    let checks = changes.iter().any(|(_, change)| change.is_some());
    if (checks && !edit::set_checks(&mut document, name, changes)?)
        || !edit::set_language(&mut document, name, language)
    {
        let names: Vec<_> = config
            .services
            .iter()
            .map(|service| service.name.as_str())
            .collect();
        bail!("no service `{name}`. The services: {}", names.join(", "));
    }
    save_checked(&root, &document)?;
    let config = config::load(&root)?;
    let service = config.service(name);
    if let Some(language) = service.and_then(|service| service.language.as_deref()) {
        result("ok", &format!("service {name}: language = {language}"));
    }
    let checks = service
        .map(|service| service.checks.set())
        .unwrap_or_default();
    if checks.is_empty() {
        result("note", &format!("service {name}: no check has a command"));
    }
    for (check, command) in checks {
        result("ok", &format!("service {name}: {check} = {command}"));
    }
    Ok(())
}

/// `loopness service remove NAME`: remove a service from the config. Its folder stays.
pub fn service_remove(cwd: &Path, name: &str) -> Result<()> {
    let root = config::require_root(cwd)?;
    let config = config::load(&root)?;
    let mut document = edit::open(&root)?;
    if !edit::remove_service(&mut document, name) {
        let names: Vec<_> = config
            .services
            .iter()
            .map(|service| service.name.as_str())
            .collect();
        bail!("no service `{name}`. The services: {}", names.join(", "));
    }
    save_checked(&root, &document)?;
    result(
        "ok",
        &format!("service {name}: removed from {CONFIG_FILE}. Its folder stays."),
    );
    Ok(())
}

/// Check the changed config, then write it.
fn save_checked(root: &Path, document: &toml_edit::DocumentMut) -> Result<()> {
    config::parse(&document.to_string(), &root.join(CONFIG_FILE))
        .context("the change makes the config not valid")?;
    edit::save(root, document)
}
