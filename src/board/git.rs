//! The git state of the services for the board: the git columns, the GIT section and the fetch
//! (`docs/scenarios/board.md`).

use crate::board::frame::GitLine;
use crate::config::{Config, Service};
use crate::session::Project;
use crate::vcs::git::{output, uncommitted};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The longest time of 1 fetch: 60 seconds, or `LOOPNESS_FETCH_TIMEOUT` seconds.
pub fn fetch_timeout() -> Duration {
    std::env::var("LOOPNESS_FETCH_TIMEOUT")
        .ok()
        .and_then(|text| text.parse::<f64>().ok())
        .filter(|seconds| *seconds > 0.0)
        .map_or(Duration::from_secs(60), Duration::from_secs_f64)
}
/// The repositories that fetch at the same time.
const FETCH_WORKERS: usize = 4;

/// The git state of 1 service.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    /// The value of each branch column: the commits that only the first side has, and the commits
    /// that only the second side has. None: a branch is not there.
    pub branches: Vec<Option<(usize, usize)>>,
    /// The uncommitted files of the service folder. None: git cannot read it.
    pub files: Option<usize>,
    /// The last fetch of the repository is good.
    pub fetched: bool,
    /// The branch of the folder (`branch`). None: git cannot read the folder.
    pub branch: Option<String>,
}

/// The titles of the git columns of the git flow: the branch columns, then `files`.
pub fn titles(config: &Config) -> Vec<String> {
    let mut titles = Vec::new();
    if let Some(integration) = &config.git.integration {
        titles.push(integration.clone());
    }
    titles.push(config.git.release.clone());
    titles.push("files".to_string());
    titles
}

/// The top folder of the repository of `folder`, or None when it is not in a repository.
pub fn repository(folder: &Path) -> Option<PathBuf> {
    let text = output(folder, &["rev-parse", "--show-toplevel"])?;
    let top = text.trim();
    (!top.is_empty()).then(|| PathBuf::from(top))
}

/// The branch of `folder` for the board: its name, or `detached at <short commit>` for a checkout
/// of a commit. None when git cannot read the folder. Checked with git 2.54.0: `branch
/// --show-current` gives an empty line for a checkout of a commit, and the branch in a repository
/// with no commit.
pub fn branch(folder: &Path) -> Option<String> {
    let name = output(folder, &["branch", "--show-current"])?;
    let name = name.trim();
    if !name.is_empty() {
        return Some(name.to_string());
    }
    let commit = output(folder, &["rev-parse", "--short", "HEAD"])?;
    Some(format!("detached at {}", commit.trim()))
}

/// The commits that only `left` has, and the commits that only `right` has.
fn apart(folder: &Path, left: &str, right: &str) -> Option<(usize, usize)> {
    if left == right {
        return Some((0, 0));
    }
    let text = output(
        folder,
        &[
            "rev-list",
            "--left-right",
            "--count",
            &format!("{left}...{right}"),
        ],
    )?;
    let mut numbers = text.split_whitespace().map(str::parse::<usize>);
    Some((numbers.next()?.ok()?, numbers.next()?.ok()?))
}

/// The commits of `branch` that `base` does not have. A merged pull request counts as 1 commit
/// (`--first-parent`), so the merge commits of the releases do not count.
fn not_in(folder: &Path, base: &str, branch: &str) -> Option<usize> {
    output(
        folder,
        &[
            "rev-list",
            "--count",
            "--first-parent",
            &format!("{base}..{branch}"),
        ],
    )?
    .trim()
    .parse()
    .ok()
}

/// The commit of the local branch and of the branch on origin, for each branch name.
fn refs(folder: &Path, branches: &[&str]) -> BTreeMap<String, String> {
    let mut names = Vec::new();
    for branch in branches {
        names.push(format!("refs/heads/{branch}"));
        names.push(format!("refs/remotes/origin/{branch}"));
    }
    let mut args = vec!["for-each-ref", "--format=%(refname) %(objectname)"];
    args.extend(names.iter().map(String::as_str));
    output(folder, &args)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_once(' '))
        .map(|(name, commit)| (name.to_string(), commit.to_string()))
        .collect()
}

/// The git state of the service: the branch columns of the git flow, the uncommitted files, and
/// the branch.
pub fn state(root: &Path, config: &Config, service: &Service, fetched: bool) -> State {
    let folder = root.join(&service.path);
    State {
        branches: columns(&folder, config, None),
        files: uncommitted(root, &config.services, service),
        fetched,
        branch: branch(&folder),
    }
}

/// The branch columns of the git flow in `folder`. With no `head`, the columns of the main folder:
/// each local branch against its branch on origin, and the integration branch on origin against
/// the release branch on origin. With the `head` of a worktree, that commit is the left side of
/// each column.
fn columns(folder: &Path, config: &Config, head: Option<&str>) -> Vec<Option<(usize, usize)>> {
    let release = config.git.release.as_str();
    let integration = config.git.integration.as_deref();
    let mut branches_of = vec![release];
    branches_of.extend(integration);
    let refs = refs(folder, &branches_of);
    let local = |branch: &str| {
        head.map(str::to_string)
            .or_else(|| refs.get(&format!("refs/heads/{branch}")).cloned())
    };
    let origin = |branch: &str| refs.get(&format!("refs/remotes/origin/{branch}")).cloned();
    let pair = |branch: &str| match (local(branch), origin(branch)) {
        (Some(local), Some(origin)) => apart(folder, &local, &origin),
        _ => None,
    };
    match integration {
        Some(integration) => {
            let first = pair(integration);
            // The work of the main folder is the integration branch on origin; the work of a
            // worktree is its HEAD.
            let work = head.map(str::to_string).or_else(|| origin(integration));
            let second = match (origin(integration), work, origin(release)) {
                (Some(_), Some(work), Some(released)) => {
                    not_in(folder, &released, &work).map(|count| (count, 0))
                }
                // A repository with no integration branch on origin: its work is on the release
                // branch.
                (None, _, Some(_)) => pair(release),
                _ => None,
            };
            vec![first, second]
        }
        None => vec![pair(release)],
    }
}

/// The git state of the worktree of each service of the work of `project`: the branch columns of
/// its HEAD, its uncommitted files, and its branch. A worktree shares the refs of its repository, so the fetch
/// of the main folder is its fetch too. Empty in the main session.
pub fn worktree_states(
    project: &Project,
    fetched: &BTreeMap<String, bool>,
) -> BTreeMap<String, State> {
    if project.work.is_none() {
        return BTreeMap::new();
    }
    let code = project.code_root();
    project
        .config
        .services
        .iter()
        .filter(|service| project.has(service))
        .filter_map(|service| {
            let folder = project.service_folder(service).ok()?;
            let head = output(&folder, &["rev-parse", "--verify", "--quiet", "HEAD"])?;
            let state = State {
                branches: columns(&folder, &project.config, Some(head.trim())),
                files: uncommitted(&code, &project.config.services, service),
                fetched: fetched.get(&service.name).copied().unwrap_or(false),
                branch: branch(&folder),
            };
            Some((service.name.clone(), state))
        })
        .collect()
}

/// The lines of the GIT section: each service with uncommitted files, or with commits on
/// `origin/<integration>` that are not on `origin/<release>`.
pub fn lines(root: &Path, config: &Config) -> Vec<GitLine> {
    let mut lines = Vec::new();
    for service in &config.services {
        let folder = root.join(&service.path);
        if repository(&folder).is_none() {
            continue;
        }
        let mut parts = Vec::new();
        let dirty = uncommitted(root, &config.services, service).unwrap_or(0);
        if dirty > 0 {
            parts.push(format!("{dirty} not committed"));
        }
        if let Some(integration) = &config.git.integration {
            let base = format!("origin/{}", config.git.release);
            let work = format!("origin/{integration}");
            if let Some(count) = not_in(&folder, &base, &work).filter(|count| *count > 0) {
                parts.push(format!("{integration} +{count}"));
            }
        }
        if !parts.is_empty() {
            lines.push((service.name.clone(), parts.join(", "), dirty > 0));
        }
    }
    lines
}

/// Get the branches of origin into the repository. True when the fetch is good.
///
/// The fetch changes only the `origin/...` refs: no local branch, no file and no tag
/// (`--no-tags`). It does not write `FETCH_HEAD`, which a `git merge FETCH_HEAD` of a person can
/// read (`--no-write-fetch-head`, git 2.29; checked with git 2.54.0). It starts no maintenance
/// of the repository.
pub fn fetch(repo: &Path) -> bool {
    let timeout = fetch_timeout();
    let args = [
        "-c",
        "gc.auto=0",
        "-c",
        "maintenance.auto=false",
        "fetch",
        "--quiet",
        "--no-tags",
        "--no-write-fetch-head",
        "origin",
    ];
    timed(Some(repo), &args, timeout).is_some()
}

/// git in `folder` (None: the current folder) that asks no question: no question of git, of a
/// credential manager or of ssh, and its own process group, so `stop` reaches each process of it.
pub fn quiet(folder: Option<&Path>) -> Command {
    let mut command = Command::new("git");
    if let Some(folder) = folder {
        command.arg("-C").arg(folder);
    }
    command
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .stdin(Stdio::null());
    // `GIT_TERMINAL_PROMPT` does not stop a question of ssh (a passphrase, a new host key): ssh
    // reads the terminal, and in the process group of git it then stops until the timeout.
    // BatchMode makes ssh fail at once (git 2.54.0 gives ssh no BatchMode). An ssh command of the
    // person stays.
    let config = match folder {
        Some(folder) => output(folder, &["config", "--get", "core.sshCommand"]),
        None => output(Path::new("."), &["config", "--get", "core.sshCommand"]),
    };
    if std::env::var_os("GIT_SSH_COMMAND").is_none() && config.is_none() {
        command.env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes");
    }
    // Its own process group: the stop reaches git and the ssh that it started.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    command
}

/// Run git with `args` in `folder` (None: the current folder), with no question, and stop it after
/// `timeout`. The output when git ends with the exit code 0, else None.
pub fn timed(folder: Option<&Path>, args: &[&str], timeout: Duration) -> Option<String> {
    let mut command = quiet(folder);
    command
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command.spawn().ok()?;
    // A thread reads the output, so a long output does not stop git.
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = std::io::Read::read_to_string(&mut stdout, &mut text);
        text
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let text = reader.join().unwrap_or_default();
                return status.success().then_some(text);
            }
            Ok(None) if start.elapsed() < timeout => {
                std::thread::sleep(Duration::from_millis(100));
            }
            _ => break,
        }
    }
    stop(&mut child);
    None
}

/// Stop git: SIGTERM first, so git removes its lock files, then SIGKILL. A lock file that stays
/// stops each later fetch.
pub fn stop(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        let group = format!("-{}", child.id());
        for signal in ["-TERM", "-KILL"] {
            let _ = Command::new("kill")
                .args([signal, "--", &group])
                .stderr(Stdio::null())
                .status();
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(5) {
                if let Ok(Some(_)) = child.try_wait() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Fetch each repository of the services 1 time. The result: for each service, true when the
/// fetch of its repository is good.
pub fn fetch_all(root: &Path, config: &Config) -> BTreeMap<String, bool> {
    let mut repos: BTreeMap<PathBuf, Vec<String>> = BTreeMap::new();
    for service in &config.services {
        if let Some(repo) = repository(&root.join(&service.path)) {
            repos.entry(repo).or_default().push(service.name.clone());
        }
    }
    let list: Vec<(PathBuf, Vec<String>)> = repos.into_iter().collect();
    let mut result = BTreeMap::new();
    for chunk in list.chunks(FETCH_WORKERS) {
        let good: Vec<bool> = std::thread::scope(|scope| {
            let handles: Vec<_> = chunk
                .iter()
                .map(|(repo, _)| scope.spawn(move || fetch(repo)))
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().unwrap_or(false))
                .collect()
        });
        for ((_, services), good) in chunk.iter().zip(good) {
            for service in services {
                result.insert(service.clone(), good);
            }
        }
    }
    result
}

/// The git state of each service, with the result of the last fetch.
pub fn states(
    root: &Path,
    config: &Config,
    fetched: &BTreeMap<String, bool>,
) -> BTreeMap<String, State> {
    config
        .services
        .iter()
        .map(|service| {
            let good = fetched.get(&service.name).copied().unwrap_or(false);
            (service.name.clone(), state(root, config, service, good))
        })
        .collect()
}
