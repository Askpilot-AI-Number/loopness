//! `loopness update` and `loopness diff`: the managed files of the installed loopness, in the
//! project.

use crate::assets::sync::{self, Action, Decision, Step};
use crate::catalog::{self, Clis};
use crate::config::{self, Config, lock::Lock};
use crate::init::ask::{self, Asker};
use crate::init::managed::{self, Package};
use crate::output::{self, end, line, result};
use crate::say;
use crate::ui::form::Choice;
use crate::vcs::git;
use anyhow::{Context, Result};
use std::fs;
use std::path::Path;

/// Install the managed files into the project of `cwd`. With `dry_run`, show the steps only.
/// `on_conflict` is the decision for each changed file; with none, a person decides in a terminal,
/// and with no terminal the change of the person stays.
pub fn update(cwd: &Path, dry_run: bool, on_conflict: Option<Decision>) -> Result<()> {
    let root = config::require_root(cwd)?;
    let config = config::load(&root)?;
    let clis = catalog::clis_with(None)?;
    let mut lock = Lock::load(&root)?;
    let package = managed::package(&root, &config, &clis, &lock)?;
    let mut steps = sync::plan(&root, &package.managed, &lock)?;
    managed::keep(&mut steps, &package);
    print_plan(&package, &steps);
    if dry_run {
        end("note", "Dry run: no change.");
        return Ok(());
    }
    install(
        &root,
        &config,
        &clis,
        &mut lock,
        &package.renames,
        on_conflict,
        &Asker::new(ask::terminal()),
    )?;
    install_hook_files(&root, &config)?;
    end("ok", "Update done.");
    Ok(())
}

/// Write the hook file and the rules file of each agent whose AI agent CLI needs one, and show
/// each changed file.
pub fn install_hook_files(root: &Path, config: &config::Config) -> Result<()> {
    for path in crate::agentcli::files::install_all(root, config, &crate::catalog::clis()?)? {
        output::step("cli file", &path);
    }
    Ok(())
}

/// Show each rename, each step that changes something, each link and each note.
pub fn print_plan(package: &Package, steps: &[Step]) {
    let mut shown = false;
    for (from, to) in &package.renames {
        output::step("rename", &format!("{from} → {to}"));
        // The rename makes the place of the 1-line instruction file free.
        output::step("add", from);
        shown = true;
    }
    for step in steps {
        // A step with no change has no word: the plan does not show it.
        if let Some(word) = word(step.action) {
            output::step(word, &step.path);
            shown = true;
        }
    }
    for link in &package.links {
        let path = if link.folder.is_empty() {
            link.path.clone()
        } else {
            format!("{}/{}", link.folder, link.path)
        };
        output::step("link", &format!("{path} → {}", link.target));
        shown = true;
    }
    if !shown {
        say!("  The managed files are up to date.");
    }
    for note in &package.notes {
        line("note", note);
    }
}

/// Install the package: do the renames, then plan the sync again and apply it, then make the
/// links. Write the lock file. A dispatch refuses a service with uncommitted files, so the end
/// tells the person which services have new files.
pub fn install(
    root: &Path,
    config: &Config,
    clis: &Clis,
    lock: &mut Lock,
    renames: &[(String, String)],
    on_conflict: Option<Decision>,
    ask: &Asker,
) -> Result<()> {
    for (from, to) in renames {
        fs::rename(root.join(from), root.join(to))
            .with_context(|| format!("cannot rename {from} to {to}"))?;
    }
    let package = managed::package(root, config, clis, lock)?;
    let mut steps = sync::plan(root, &package.managed, lock)?;
    managed::keep(&mut steps, &package);
    let mut written: Vec<String> = renames.iter().map(|(_, to)| to.clone()).collect();
    sync::apply(root, &steps, lock, |step| {
        let decision = decide(step, on_conflict, ask);
        if decision == Decision::Replace {
            written.push(step.path.clone());
        }
        decision
    })?;
    written.extend(
        steps
            .iter()
            .filter(|step| matches!(step.action, Action::Add | Action::Update))
            .map(|step| step.path.clone()),
    );
    lock.save(root)?;
    let notes = managed::make_links(root, &package.links)?;
    // Only a system with no symbolic links gives a note (`managed::make_link`).
    #[cfg(not(unix))]
    for note in notes {
        line("note", &note);
    }
    #[cfg(unix)]
    let _ = notes;
    // A service with path `.` does not count the files of `.loopness/` (as `send` and the board).
    let services: Vec<&str> = package
        .services
        .iter()
        .filter(|(name, folder)| {
            let wrote = written.iter().any(|path| match folder.as_str() {
                "" => !path.starts_with(".loopness/"),
                folder => path.starts_with(&format!("{folder}/")),
            });
            wrote
                && config.service(name).is_some_and(|service| {
                    git::uncommitted(root, &config.services, service).is_some_and(|count| count > 0)
                })
        })
        .map(|(name, _)| name.as_str())
        .collect();
    if !services.is_empty() {
        line(
            "note",
            &format!(
                "commit the new loopness files of {}: a /teamwork dispatch refuses a service with uncommitted files, and the board sees the commit of a SHIP task only in a clean folder",
                services.join(", ")
            ),
        );
    }
    Ok(())
}

/// The decision for a file that a person changed.
fn decide(step: &Step, on_conflict: Option<Decision>, ask: &Asker) -> Decision {
    if let Some(decision) = on_conflict {
        return decision;
    }
    if !ask.interactive() {
        output::step(
            "keep",
            &format!(
                "{}: your change stays. `loopness diff` shows it.",
                step.path
            ),
        );
        return Decision::Keep;
    }
    let choice = |value: &str, label: &str, detail: &str| Choice {
        value: value.to_string(),
        label: label.to_string(),
        detail: detail.to_string(),
    };
    let choices = [
        choice("keep", "Keep your change", "the file stays as it is"),
        choice("replace", "Replace it", "you lose your change"),
        choice(
            "diff",
            "Show the difference",
            "then this question comes again",
        ),
    ];
    let title = format!("{} has a change of yours", step.path);
    let help = "loopness has a managed version of this file.";
    loop {
        match ask::select(&title, help, &choices).as_deref() {
            Some("replace") => return Decision::Replace,
            Some("diff") => output::text(&unified(step)),
            // Ctrl-C keeps the change too.
            _ => return Decision::Keep,
        }
    }
}

/// Show the difference of each file that a person changed.
pub fn diff(cwd: &Path) -> Result<()> {
    let root = config::require_root(cwd)?;
    let config = config::load(&root)?;
    let lock = Lock::load(&root)?;
    let package = managed::package(&root, &config, &catalog::clis_with(None)?, &lock)?;
    let steps = sync::plan(&root, &package.managed, &lock)?;
    let changed: Vec<_> = steps
        .iter()
        .filter(|step| step.action == Action::Changed)
        .collect();
    if changed.is_empty() {
        result("ok", "No local change.");
    }
    for step in changed {
        output::text(&unified(step));
    }
    Ok(())
}

/// The unified diff from the text of the person to the managed text.
fn unified(step: &Step) -> String {
    let local = String::from_utf8_lossy(step.local.as_deref().unwrap_or_default());
    let new = String::from_utf8_lossy(step.new.as_deref().unwrap_or_default());
    similar::TextDiff::from_lines(local.as_ref(), new.as_ref())
        .unified_diff()
        .header(
            &format!("{} (yours)", step.path),
            &format!("{} (managed)", step.path),
        )
        .to_string()
}

fn word(action: Action) -> Option<&'static str> {
    Some(match action {
        Action::Add => "add",
        Action::Same => return None,
        Action::Adopt => "adopt",
        Action::Update => "update",
        Action::Changed => "changed",
        Action::Delete => "delete",
        Action::Forget => "forget",
    })
}
