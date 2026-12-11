//! `loopness update` and `loopness diff`: the managed files of the installed loopness, in the
//! project.

use crate::assets::sync::{self, Action, Decision, Step};
use crate::config::{self, lock::Lock};
use crate::init::ask::{self, Asker};
use crate::init::managed;
use anyhow::Result;
use std::path::Path;

/// Install the managed files into the project of `cwd`. With `dry_run`, show the steps only.
/// `on_conflict` is the decision for each changed file; with none, a person decides in a terminal,
/// and with no terminal the change of the person stays.
pub fn update(cwd: &Path, dry_run: bool, on_conflict: Option<Decision>) -> Result<()> {
    let root = config::require_root(cwd)?;
    let config = config::load(&root)?;
    let mut lock = Lock::load(&root)?;
    let steps = sync::plan(&root, &managed::files(), &lock)?;
    print_steps(&steps);
    if dry_run {
        println!("Dry run: no change.");
        return Ok(());
    }
    apply(
        &root,
        &steps,
        &mut lock,
        on_conflict,
        &Asker::new(ask::terminal()),
    )?;
    install_hook_files(&root, &config)?;
    println!("Update done.");
    Ok(())
}

/// Write the hook file of each agent whose AI agent CLI needs one, and show each changed file.
pub fn install_hook_files(root: &Path, config: &config::Config) -> Result<()> {
    for path in crate::agentcli::files::install(root, config, &crate::catalog::clis()?)? {
        println!("  {:<9}{path}", "hook");
    }
    Ok(())
}

/// Show each step that changes something.
pub fn print_steps(steps: &[Step]) {
    let mut shown = false;
    for step in steps.iter().filter(|step| step.action != Action::Same) {
        println!("  {:<9}{}", word(step.action), step.path);
        shown = true;
    }
    if !shown {
        println!("  The managed files are up to date.");
    }
}

/// Do the steps, and write the lock file.
pub fn apply(
    root: &Path,
    steps: &[Step],
    lock: &mut Lock,
    on_conflict: Option<Decision>,
    ask: &Asker,
) -> Result<()> {
    sync::apply(root, steps, lock, |step| decide(step, on_conflict, ask))?;
    lock.save(root)
}

/// The decision for a file that a person changed.
fn decide(step: &Step, on_conflict: Option<Decision>, ask: &Asker) -> Decision {
    if let Some(decision) = on_conflict {
        return decision;
    }
    if !ask.interactive() {
        println!(
            "  keep     {}: your change stays. `loopness diff` shows it.",
            step.path
        );
        return Decision::Keep;
    }
    let options = [
        "keep".to_string(),
        "replace".to_string(),
        "diff".to_string(),
    ];
    loop {
        let question = format!(
            "{} has a change of yours. Keep it, replace it with the managed version, or show the difference?",
            step.path
        );
        match ask.choice(&question, &options, 0) {
            0 => return Decision::Keep,
            1 => return Decision::Replace,
            _ => print!("{}", unified(step)),
        }
    }
}

/// Show the difference of each file that a person changed.
pub fn diff(cwd: &Path) -> Result<()> {
    let root = config::require_root(cwd)?;
    config::load(&root)?;
    let lock = Lock::load(&root)?;
    let steps = sync::plan(&root, &managed::files(), &lock)?;
    let changed: Vec<_> = steps
        .iter()
        .filter(|step| step.action == Action::Changed)
        .collect();
    if changed.is_empty() {
        println!("No local change.");
    }
    for step in changed {
        print!("{}", unified(step));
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

fn word(action: Action) -> &'static str {
    match action {
        Action::Add => "add",
        Action::Same => "same",
        Action::Adopt => "adopt",
        Action::Update => "update",
        Action::Changed => "changed",
        Action::Delete => "delete",
        Action::Forget => "forget",
    }
}
