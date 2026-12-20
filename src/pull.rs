//! `loopness pr status` and `loopness pr merge` (`docs/scenarios/ship.md`).

use crate::board::git::quiet;
use crate::board::{Status, load, pull};
use crate::config::{Service, Ship};
use crate::messaging::{log, ship};
use crate::output::{field, result};
use crate::session::{self, Project};
use crate::vcs::git::{output, uncommitted};
use crate::vcs::github::GitHub;
use crate::vcs::{Checks, PullRequest, PullState, VcsHost};
use anyhow::{Context, Result, bail};
use std::path::Path;

/// `loopness pr status [SERVICE]`. With no service: each service with a `pr` task.
pub fn status(cwd: &Path, service: Option<&str>) -> Result<()> {
    let project = session::project_here(cwd)?;
    if let Some(service) = service {
        let (branch, pull) = pull::read(&project, service)?;
        let pull = pull.with_context(|| no_pull(service, &branch))?;
        show(service, &branch, &pull);
        return Ok(());
    }
    let services = pull::services(&load(&project.state())?);
    if services.is_empty() {
        result("note", "No task has the status `pr`.");
    }
    for service in services {
        match pull::read(&project, &service)? {
            (branch, Some(pull)) => show(&service, &branch, &pull),
            (branch, None) => result("note", &no_pull(&service, &branch)),
        }
    }
    Ok(())
}

fn no_pull(service: &str, branch: &str) -> String {
    format!("the branch `{branch}` of `{service}` has no pull request")
}

fn show(service: &str, branch: &str, pull: &PullRequest) {
    field(
        &format!("service {service}"),
        &format!("pull request {}", pull.number),
    );
    field("  URL", &pull.url);
    field("  branch", &format!("{branch} into {}", pull.base));
    field("  head commit", &pull.head);
    for check in &pull.checks {
        field(&format!("  check {}", check.name), check.outcome.as_str());
    }
    if pull.checks.is_empty() {
        field("  checks", "none");
    }
    field("  merge", merge_text(pull));
}

/// If GitHub can merge the pull request, in words.
fn merge_text(pull: &PullRequest) -> &'static str {
    match (pull.state, pull.mergeable) {
        (PullState::Merged, _) => "merged already",
        (PullState::Closed, _) => "no: the pull request is closed",
        (PullState::Open, Some(true)) => "GitHub can merge it",
        (PullState::Open, Some(false)) => "no: GitHub reports a conflict",
        (PullState::Open, None) => "GitHub did not tell it yet",
    }
}

/// `loopness pr merge SERVICE`. Each step after the merge on GitHub is safe to run again.
pub fn merge(cwd: &Path, service: &str) -> Result<()> {
    let project = session::project_here(cwd)?;
    let state = project.state();
    let found = project
        .config
        .service(service)
        .with_context(|| format!("the project has no service {service}"))?;
    allowed(&project, found)?;
    let folder = project.service_folder(found)?;
    match uncommitted(&project.code_root(), &project.config.services, found) {
        Some(0) => {}
        Some(count) => bail!("`{service}` has {count} uncommitted files"),
        None => bail!("git failed in {}", folder.display()),
    }
    let (branch, pull) = find(&project, service, &folder)?;
    let newer = pull::newer_tasks(&project, service, &pull)?;
    if !newer.is_empty() {
        bail!(
            "pull request {} does not have the work of {}: its head commit is older than the work",
            pull.number,
            newer.join(", ")
        );
    }
    let target = project.config.git.target();
    let since = pull::record(&state, service, &branch, &pull)?;
    ready(&folder, target, &pull, &since)?;
    let pull = if pull.state == PullState::Merged {
        pull
    } else {
        merge_on_github(&state, service, &folder, &branch, &pull)?
    };
    let commit = pull.merge_commit.as_deref().unwrap_or(&pull.head);
    let short: String = commit.chars().take(7).collect();
    let number = pull.number;
    let (ids, status) = go_to_target(&folder, target, &branch, &pull.head)
        .and_then(|()| {
            let note = format!("merged {short}, pull request {number}");
            pull::finish(&project, service, &note)
        })
        .with_context(|| {
            format!(
                "pull request {number} is merged ({short}), but a step after the merge failed. Correct the cause, then run the command again"
            )
        })?;
    let status = status.name();
    log::write(
        &state,
        &format!("merged: {service} {short}, pull request {number}, item {ids} {status}"),
    );
    result(
        "ok",
        &format!(
            "Pull request {number} of {service} is merged into {target}: {short}. {ids} {status}."
        ),
    );
    Ok(())
}

/// An error when the caller, the key `ship`, the place of the service or the board permits no merge.
fn allowed(project: &Project, service: &Service) -> Result<()> {
    if log::sender() != "architect" {
        bail!("only the Architect merges a pull request");
    }
    if project.config.git.ship == Ship::Person {
        bail!("`ship` is `person` in loopness.toml: the person merges");
    }
    if let Some(cause) = ship::place(project, service) {
        bail!(cause);
    }
    let name = &service.name;
    if !pull::has(&project.state(), name, Status::Pr)? {
        bail!("no task of `{name}` has the status `pr`");
    }
    Ok(())
}

/// The branch of the work and its pull request. After a merge, the folder can be on the target branch
/// already: then the `pr` task has the branch.
fn find(project: &Project, service: &str, folder: &Path) -> Result<(String, PullRequest)> {
    let (branch, pull) = pull::read(project, service)?;
    let (branch, pull) = match pull::branch_of(&project.state(), service)? {
        Some(before) if branch == project.config.git.target() => {
            let pull = GitHub::on_path()?.pull_request(folder, &before)?;
            (before, pull)
        }
        _ => (branch, pull),
    };
    let pull = pull
        .filter(|pull| pull.state != PullState::Closed)
        .with_context(|| format!("{}, or a person closed it", no_pull(service, &branch)))?;
    Ok((branch, pull))
}

/// An error when the pull request cannot go into `target` now. `since` is the time of the first read
/// of its head commit.
fn ready(folder: &Path, target: &str, pull: &PullRequest, since: &str) -> Result<()> {
    let number = pull.number;
    if pull.base != target {
        bail!(
            "pull request {number} goes into `{}`, not into `{target}`",
            pull.base
        );
    }
    let commit = |args: &[&str]| output(folder, args).unwrap_or_default().trim().to_string();
    let head = commit(&["rev-parse", "HEAD"]);
    let merged = pull.state == PullState::Merged;
    // After the merge, a folder on the target branch has no commit that the merge can lose.
    if head != pull.head && !(merged && commit(&["branch", "--show-current"]) == target) {
        bail!(
            "the HEAD of the folder ({head}) is not the head commit of pull request {number} ({})",
            pull.head
        );
    }
    if merged {
        return Ok(());
    }
    checked(pull, since)
}

/// An error when the checks or a conflict stop the merge.
fn checked(pull: &PullRequest, since: &str) -> Result<()> {
    let number = pull.number;
    match pull.result() {
        Checks::Passed => {}
        Checks::Running => bail!("a check of pull request {number} still runs"),
        Checks::Failed(names) => bail!(
            "these checks of pull request {number} did not pass: {}",
            names.join(", ")
        ),
        Checks::None => {
            let rest = pull::rest_now(since);
            if rest > 0 {
                bail!(
                    "pull request {number} has no check yet: GitHub can make the checks some seconds after the push. Run the command again in {rest} seconds"
                );
            }
        }
    }
    if pull.mergeable == Some(false) {
        bail!("GitHub reports a conflict of pull request {number}");
    }
    Ok(())
}

/// Merge the pull request on GitHub. The result is the pull request after the merge. The state on
/// GitHub counts, not the exit code of `gh`: `gh` also fails when a step after the merge fails.
fn merge_on_github(
    state: &Path,
    service: &str,
    folder: &Path,
    branch: &str,
    pull: &PullRequest,
) -> Result<PullRequest> {
    let host = GitHub::on_path()?;
    pull::own_merge(state, service, true)?;
    let merge = host.merge(folder, pull);
    let after = host.pull_request(folder, branch);
    if let Ok(Some(after)) = after
        && after.state == PullState::Merged
    {
        return Ok(after);
    }
    if let Err(error) = merge {
        pull::own_merge(state, service, false)?;
        return Err(error);
    }
    bail!(
        "`gh` ended with no error, but GitHub does not show pull request {} as merged. Run the command again",
        pull.number
    )
}

/// Put the folder on the target branch at its commit on origin, and delete the local branch of the
/// pull request. A branch with a commit that the pull request does not have stays.
fn go_to_target(folder: &Path, target: &str, branch: &str, head: &str) -> Result<()> {
    git(folder, &["fetch", "--quiet", "origin", target])?;
    git(folder, &["switch", "--quiet", target])?;
    let origin = format!("origin/{target}");
    git(folder, &["merge", "--quiet", "--ff-only", &origin])?;
    let local = format!("refs/heads/{branch}");
    let tip = output(folder, &["rev-parse", "--verify", "--quiet", &local]);
    if tip.is_some_and(|tip| tip.trim() == head) {
        git(folder, &["branch", "--quiet", "-D", branch])?;
    }
    Ok(())
}

/// Run git with `args` in `folder`, with no question, or give an error with the text of git.
fn git(folder: &Path, args: &[&str]) -> Result<()> {
    let output = quiet(Some(folder))
        .args(args)
        .output()
        .context("cannot start git")?;
    if !output.status.success() {
        bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(())
}
