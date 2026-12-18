//! `loopness doctor`: check the system, the tools, the git user, the GitHub account, the AI agent
//! CLIs and the project. It changes nothing.

use crate::catalog::{self, Need};
use crate::config::{self, lock};
use crate::detect::git;
use crate::detect::program::{self, Found};
use crate::output::{self, line};
use crate::vcs::github::GitHub;
use crate::vcs::{Account, VcsHost};
use anyhow::Result;
use std::collections::BTreeMap;
use std::path::Path;
use std::thread;

/// The lines of the report. Each line goes to the output at once, so a person sees the progress.
#[derive(Default)]
struct Report {
    problems: usize,
}

impl Report {
    fn section(&self, title: &str) {
        output::section(title);
    }

    fn ok(&self, text: &str) {
        line("ok", text);
    }

    fn note(&self, text: &str) {
        line("note", text);
    }

    fn fail(&mut self, text: &str) {
        self.problems += 1;
        line("fail", text);
    }
}

/// Run the checks in the folder `cwd`. The result is the exit code: 0 with no problem, else 1.
pub fn run(cwd: &Path) -> Result<u8> {
    let tools = catalog::tools()?;
    let clis = catalog::clis()?;
    let languages = catalog::languages()?;
    let mut report = Report::default();
    output::plain(&format!("loopness {}", crate::VERSION));
    // The GitHub check goes through the network, and it takes the most time. So it runs in a second
    // thread, at the same time as the other checks.
    let account = tools
        .tools
        .iter()
        .find(|tool| tool.key == "gh")
        .and_then(|tool| program::find(&tool.program))
        .map(|gh| thread::spawn(move || GitHub { gh }.account()));

    report.section("System");
    report.ok(&format!(
        "{} {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    let managers: Vec<_> = tools
        .managers
        .iter()
        .filter(|manager| program::find(&manager.program).is_some())
        .collect();
    match managers.first() {
        Some(manager) => report.ok(&format!("package manager: {}", manager.key)),
        None => {
            let names: Vec<_> = tools
                .managers
                .iter()
                .map(|manager| manager.program.as_str())
                .collect();
            report.note(&format!("no package manager found ({})", names.join(", ")));
        }
    }

    report.section("Tools");
    let found = tools_section(&mut report, &tools, &managers);

    report.section("Git and GitHub");
    git_section(&mut report, found.get("git"), account);

    report.section("AI agent CLIs");
    clis_section(&mut report, &clis, &managers);

    report.section("Project");
    match config::find_root(cwd) {
        None => report.note(&format!(
            "no project: no {} in this folder or a parent folder",
            config::CONFIG_FILE
        )),
        Some(root) => project(&mut report, &root, found.get("git"), &languages),
    }

    output::gap();
    match report.problems {
        0 => output::end("ok", "No problem."),
        1 => output::end("fail", "1 problem."),
        count => output::end("fail", &format!("{count} problems.")),
    }
    Ok(if report.problems == 0 { 0 } else { 1 })
}

/// The lines of the tools of the catalog. The result is the tools that the PATH has.
fn tools_section<'a>(
    report: &mut Report,
    tools: &'a catalog::Tools,
    managers: &[&catalog::Manager],
) -> BTreeMap<&'a str, Found> {
    let mut found: BTreeMap<&str, Found> = BTreeMap::new();
    for tool in &tools.tools {
        let Some(item) = program::probe(tool) else {
            let text = format!(
                "{}: not found. {}",
                tool.label,
                program::install_hint(tool, managers)
            );
            match tool.need {
                Need::Required => report.fail(&text),
                Need::Optional => report.note(&format!("{text} It is optional.")),
            }
            continue;
        };
        let line = format!(
            "{} {}",
            tool.label,
            item.version.as_deref().unwrap_or("(version unknown)")
        );
        let old = match (&tool.min_version, &item.version) {
            (Some(min), Some(version)) if !program::version_at_least(version, min) => Some(min),
            _ => None,
        };
        match &tool.ready {
            _ if old.is_some() => report.fail(&format!(
                "{line}: loopness needs {} or newer. {}",
                old.map(String::as_str).unwrap_or_default(),
                program::install_hint(tool, managers)
            )),
            Some(ready) if program::ready(&item.path, ready) => {
                report.ok(&format!("{line}: {}", ready.ok))
            }
            Some(ready) => report.note(&format!("{line}: {}", ready.fail)),
            None => report.ok(&line),
        }
        found.insert(&tool.key, item);
    }
    found
}

/// The lines of the git user and of the GitHub account. `account` is the thread of the GitHub
/// check: None when gh is not on the PATH.
fn git_section(
    report: &mut Report,
    git: Option<&Found>,
    account: Option<thread::JoinHandle<Account>>,
) {
    if let Some(git) = git {
        let user = git::user(&git.path);
        match (&user.name, &user.email) {
            (Some(name), Some(email)) => report.ok(&format!("git user: {name} <{email}>")),
            _ => {
                let missing: Vec<_> = [("user.name", &user.name), ("user.email", &user.email)]
                    .into_iter()
                    .filter(|(_, value)| value.is_none())
                    .map(|(key, _)| key)
                    .collect();
                report.fail(&format!(
                    "git user: the git config has no {}. Set it with: git config --global <key> <value>",
                    missing.join(" and no ")
                ));
            }
        }
    }
    if let Some(account) = account {
        match account.join().expect("the GitHub check does not panic") {
            Account::SignedIn {
                login,
                organizations,
            } if organizations.is_empty() => {
                report.ok(&format!("GitHub account: {login} (no organization)"));
            }
            Account::SignedIn {
                login,
                organizations,
            } => {
                report.ok(&format!(
                    "GitHub account: {login} (organizations: {})",
                    organizations.join(", ")
                ));
            }
            Account::SignedOut => report.note("GitHub: gh is not signed in. Run: gh auth login"),
            Account::Error(error) => report.note(&format!("GitHub: gh failed: {error}")),
        }
    }
}

/// The lines of the AI agent CLIs of the catalog. No CLI on the PATH is a problem.
fn clis_section(report: &mut Report, clis: &catalog::Clis, managers: &[&catalog::Manager]) {
    let mut count = 0;
    for cli in clis.clis.iter().map(catalog::Cli::program) {
        match program::probe(&cli) {
            Some(item) => {
                count += 1;
                report.ok(&format!(
                    "{} {}",
                    cli.label,
                    item.version.as_deref().unwrap_or("(version unknown)")
                ));
            }
            None => report.note(&format!(
                "{} ({}): not found. {}",
                cli.label,
                cli.program,
                program::install_hint(&cli, managers)
            )),
        }
    }
    if count == 0 {
        report.fail("no AI agent CLI found. loopness needs 1 or more.");
    }
}

fn project(report: &mut Report, root: &Path, git: Option<&Found>, languages: &catalog::Languages) {
    let config = match config::load(root) {
        Ok(config) => config,
        Err(error) => return report.fail(&format!("{error:#}")),
    };
    report.ok(&format!(
        "project {}: {}",
        config.project.name,
        root.display()
    ));
    if root.join(lock::LOCK_FILE).is_file() {
        match lock::Lock::load(root) {
            Ok(lock) => report.ok(&format!(
                "lock file: {} files and {} blocks",
                lock.files.len(),
                lock.blocks.len()
            )),
            Err(error) => report.fail(&format!("{error:#}")),
        }
    }
    for service in &config.services {
        let folder = root.join(&service.path);
        let name = format!("service {} ({})", service.name, service.path.display());
        if !folder.is_dir() {
            report.fail(&format!("{name}: the folder does not exist"));
            continue;
        }
        let Some(git) = git else {
            report.ok(&name);
            continue;
        };
        match git::languages(&git.path, &folder, languages) {
            Ok(found) => match found.first() {
                Some((language, _)) => report.ok(&format!("{name}: {}", language.label)),
                None => report.note(&format!("{name}: no language found")),
            },
            Err(error) => report.note(&format!("{name}: no language: {error:#}")),
        }
    }
}
