//! The works of a project (`docs/scenarios/works.md`): a second session for 1 task, with a git
//! worktree for each repository.
//!
//! A work `<name>` has its folder in `.loopness/works/<name>/`: its state in `state/`, and its code
//! root in `tree/`. The worktree of the repository at `<root>/<R>` is `tree/<R>`, so the folder of
//! a service in a work is `tree/<service path>`. A skill has no absolute path (decision D8), so a
//! worktree needs no changed copy of a file: git sees each file of a worktree.

use crate::config::{Service, WORKS};
use crate::messaging::log;
use crate::mux::Mux;
use crate::project::service_folder;
use crate::session::Project;
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};

/// The variable of each pane of the session of a work: the name of the work.
pub const ENV: &str = "LOOPNESS_WORK";
/// The session option of the work, for the buttons of the title lines.
pub const OPTION: &str = "@loopness-work";
/// The start of the branch of each worktree: `work/<name>`.
pub const BRANCH: &str = "work/";
/// The state folder of the main session.
const MAIN_STATE: &str = ".loopness/state";

/// The folder of the work `name`.
pub fn folder(root: &Path, name: &str) -> PathBuf {
    root.join(WORKS).join(name)
}

/// The code root of the work `name`.
pub fn tree(root: &Path, name: &str) -> PathBuf {
    folder(root, name).join("tree")
}

/// The state folder of the main session, or of the work `work`.
pub fn state(root: &Path, work: Option<&str>) -> PathBuf {
    match work {
        Some(work) => folder(root, work).join("state"),
        None => root.join(MAIN_STATE),
    }
}

/// Stop when `name` is not a work name: lower case letters, digits, `-` and `_`, 32 characters or
/// fewer, with a letter or a digit first.
pub fn check_name(name: &str) -> Result<()> {
    let mut chars = name.chars();
    let first = chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    let rest = chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if !first || !rest || name.len() > 32 {
        bail!(
            "`{name}` is not a work name. Use lower case letters, digits, `-` and `_`, 32 characters or fewer."
        );
    }
    Ok(())
}

/// The names of the works of the project, in name order.
pub fn names(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(root.join(WORKS))
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|entry| entry.path().is_dir())
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// `git -C <folder> ARGS`: its output, or an error with the last line of git.
fn git(folder: &Path, args: &[&str]) -> Result<String> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .context("cannot start git")?;
    if !output.status.success() {
        // git writes some causes to the output: `CONFLICT …` of a merge.
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        bail!("{}", last_line(&text));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// The last line of a text of git with no `hint:` line and no period at its end: the cause of a
/// failure.
fn last_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty() && !line.starts_with("hint:"))
        .unwrap_or("git failed")
        .trim_end_matches('.')
        .to_string()
}

/// The top folder of the git repository of `folder`, with no symbolic link.
fn top(folder: &Path) -> Option<PathBuf> {
    git(folder, &["rev-parse", "--show-toplevel"])
        .ok()
        .map(PathBuf::from)
}

/// True when `path` is the top folder of a git worktree.
fn is_worktree(path: &Path) -> bool {
    path.is_dir() && top(path).is_some_and(|found| std::fs::canonicalize(path).ok() == Some(found))
}

/// True when the folder of `service` in the work `name` is in a worktree of the work. A folder of
/// the code root that is in no worktree (`tree/` with the worktree of a nested repository in it) is
/// in the ignored part of the main repository.
pub fn has(root: &Path, name: &str, service: &Service) -> bool {
    let folder = service_folder(&tree(root, name), service);
    let Ok(tree) = std::fs::canonicalize(tree(root, name)) else {
        return false;
    };
    folder.is_dir() && top(&folder).is_some_and(|top| top.starts_with(&tree))
}

/// A worktree of a work: the repository in the main folder, the worktree, and the services of the
/// config in it.
pub struct Worktree {
    pub main: PathBuf,
    pub path: PathBuf,
    pub services: Vec<String>,
}

impl Worktree {
    /// The services of the worktree, or its folder when the config has none of them.
    fn label(&self) -> String {
        if self.services.is_empty() {
            self.path.display().to_string()
        } else {
            self.services.join(", ")
        }
    }
}

/// The worktrees of the work `name`: each folder of its code root with the `.git` file of a
/// worktree. They come from the folders, not from the config, so a worktree of a service that the
/// config does not have any more is in the list too.
pub fn worktrees(project: &Project, name: &str) -> Vec<Worktree> {
    let mut folders = Vec::new();
    find_worktrees(&tree(&project.root, name), &mut folders);
    folders
        .into_iter()
        .filter_map(|folder| {
            let path = std::fs::canonicalize(&folder).ok()?;
            let common = git(
                &path,
                &["rev-parse", "--path-format=absolute", "--git-common-dir"],
            )
            .ok()?;
            let main = Path::new(&common).parent()?.to_path_buf();
            let services = project
                .config
                .services
                .iter()
                .filter(|service| {
                    let folder = service_folder(&tree(&project.root, name), service);
                    folder.is_dir() && top(&folder).as_ref() == Some(&path)
                })
                .map(|service| service.name.clone())
                .collect();
            Some(Worktree {
                main,
                path,
                services,
            })
        })
        .collect()
}

/// Add each folder under `folder` with a `.git` file (a worktree) to `found`. A link is not
/// followed, and a `.git` folder is not read.
fn find_worktrees(folder: &Path, found: &mut Vec<PathBuf>) {
    if folder.join(".git").is_file() {
        found.push(folder.to_path_buf());
    }
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let mut folders: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|entry| {
            entry.file_type().is_ok_and(|kind| kind.is_dir()) && entry.file_name() != ".git"
        })
        .map(|entry| entry.path())
        .collect();
    folders.sort();
    for child in folders {
        find_worktrees(&child, found);
    }
}

/// The work of `project`, with a check of its name and its folder.
fn existing(project: &Project, name: &str) -> Result<()> {
    check_name(name)?;
    if !folder(&project.root, name).is_dir() {
        let names = names(&project.root);
        bail!(
            "no work `{name}`. The works: {}",
            if names.is_empty() {
                "none".to_string()
            } else {
                names.join(", ")
            }
        );
    }
    Ok(())
}

/// The worktree that `work open` makes or keeps for 1 repository.
struct Planned {
    main: PathBuf,
    path: PathBuf,
    services: Vec<String>,
    exists: bool,
}

/// `loopness work open NAME [SERVICE…]`: make the work, and give it the worktree of the repository
/// of each service. Each check comes before a change, so a failure makes no half work. The result
/// is the lines for the person.
pub fn open(project: &Project, name: &str, services: &[String]) -> Result<Vec<String>> {
    check_name(name)?;
    let (root, config) = (&project.root, &project.config);
    for wanted in services {
        if config.service(wanted).is_none() {
            let names: Vec<&str> = config.services.iter().map(|s| s.name.as_str()).collect();
            bail!("no service `{wanted}`. The services: {}", names.join(", "));
        }
    }
    let tree = tree(root, name);
    let real_root =
        std::fs::canonicalize(root).with_context(|| format!("cannot read {}", root.display()))?;
    let mut plan: Vec<Planned> = Vec::new();
    for service in config
        .services
        .iter()
        .filter(|s| services.contains(&s.name))
    {
        let main = service_folder(root, service);
        let Some(main_top) = top(&main) else {
            bail!(
                "{}: {} is not in a git repository, so it cannot have a worktree",
                service.name,
                main.display()
            );
        };
        if plan.iter().any(|planned| planned.main == main_top) {
            continue;
        }
        let inside = main_top.strip_prefix(&real_root).with_context(|| {
            format!(
                "{}: its repository {} is not in the project",
                service.name,
                main_top.display()
            )
        })?;
        let path = tree.join(inside);
        let names: Vec<String> = config
            .services
            .iter()
            .filter(|other| top(&service_folder(root, other)).as_ref() == Some(&main_top))
            .map(|other| other.name.clone())
            .collect();
        let exists = is_worktree(&path);
        if !exists && std::fs::read_dir(&path).is_ok_and(|mut entries| entries.next().is_some()) {
            bail!(
                "{}: the folder {} exists and is not a worktree of {}. Move it away, then try again.",
                names.join(", "),
                path.display(),
                main_top.display()
            );
        }
        plan.push(Planned {
            main: main_top,
            path,
            services: names,
            exists,
        });
    }
    let state = state(root, Some(name));
    std::fs::create_dir_all(&state).with_context(|| format!("cannot make {}", state.display()))?;
    let branch = format!("{BRANCH}{name}");
    let mut lines = Vec::new();
    let mut made = Vec::new();
    for planned in &plan {
        let label = planned.services.join(", ");
        if planned.exists {
            lines.push(format!("worktree exists: {label}"));
            continue;
        }
        lines.push(add_worktree(planned, &branch)?);
        let dirty = git(&planned.main, &["status", "--porcelain"])
            .map(|text| text.lines().count())
            .unwrap_or(0);
        if dirty > 0 {
            lines.push(format!(
                "{label}: the main folder has {} that the worktree does not have",
                files(dirty, "uncommitted file")
            ));
        }
        for other in config
            .services
            .iter()
            .filter(|s| planned.services.contains(&s.name))
        {
            for copy in &other.work_copy {
                let source = service_folder(root, other).join(copy);
                let target = service_folder(&tree, other).join(copy);
                if source.exists() && !target.exists() {
                    copy_path(&source, &target)?;
                    lines.push(format!(
                        "{}: copied {} from the main folder",
                        other.name,
                        copy.display()
                    ));
                }
            }
        }
        made.extend(planned.services.iter().cloned());
    }
    // Each open writes the files of the agents again: a link that a person removed comes back.
    let all: Vec<String> = plan
        .iter()
        .flat_map(|planned| planned.services.clone())
        .collect();
    if !all.is_empty() {
        lines.extend(agent_files(project, name, &all));
    }
    if !made.is_empty() {
        log::write(
            &state,
            &format!("work {name}: worktree of {}", made.join(", ")),
        );
    }
    Ok(lines)
}

/// Make the planned worktree: it continues the branch of the work, or a new branch starts from the
/// current branch of the main folder. A worktree folder that a person deleted stays in the list of
/// git, so a prune comes first (the devkit, 2026-12-01). The result is the line for the person.
fn add_worktree(planned: &Planned, branch: &str) -> Result<String> {
    let label = planned.services.join(", ");
    git(&planned.main, &["worktree", "prune"])?;
    if let Some(parent) = planned.path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("cannot make {}", parent.display()))?;
    }
    let target = planned.path.to_string_lossy().into_owned();
    let has_branch = git(
        &planned.main,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
    )
    .is_ok();
    let note = if has_branch {
        git(&planned.main, &["worktree", "add", &target, branch])
            .with_context(|| format!("{label}: git worktree add"))?;
        format!("the branch {branch} exists: the worktree continues it")
    } else {
        let base = git(&planned.main, &["branch", "--show-current"])
            .ok()
            .filter(|base| !base.is_empty())
            .unwrap_or_else(|| "HEAD".to_string());
        git(
            &planned.main,
            &["worktree", "add", "-b", branch, &target, &base],
        )
        .with_context(|| format!("{label}: git worktree add"))?;
        format!("new branch {branch} from {base}")
    };
    Ok(format!("worktree made: {label} ({note})"))
}

/// "1 file", "3 files".
fn files(count: usize, word: &str) -> String {
    if count == 1 {
        format!("1 {word}")
    } else {
        format!("{count} {word}s")
    }
}

/// Copy the file or the folder `source` to `target`.
fn copy_path(source: &Path, target: &Path) -> Result<()> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if source.is_dir() {
        for entry in std::fs::read_dir(source)? {
            let entry = entry?;
            copy_path(&entry.path(), &target.join(entry.file_name()))?;
        }
        return Ok(());
    }
    std::fs::copy(source, target)
        .with_context(|| format!("cannot copy {} to {}", source.display(), target.display()))?;
    Ok(())
}

/// The files of the agents in the new worktrees of `services`: the hook files of the CLIs and the
/// skills links, which git does not see. The result names the managed files of the lock file that
/// the branch does not have: the person commits them in the main folder.
fn agent_files(project: &Project, name: &str, services: &[String]) -> Vec<String> {
    let (root, config) = (&project.root, &project.config);
    let tree = tree(root, name);
    let mut lines = Vec::new();
    match crate::catalog::clis() {
        Ok(clis) => {
            if let Err(error) = crate::agentcli::files::install(&tree, config, &clis) {
                lines.push(format!("the hook files were not written: {error:#}"));
            }
        }
        Err(error) => lines.push(format!("the hook files were not written: {error:#}")),
    }
    let paths: Vec<String> = config
        .services
        .iter()
        .filter(|service| services.contains(&service.name))
        .map(|service| service.path_text())
        .collect();
    let lock = crate::config::lock::Lock::load(root).unwrap_or_default();
    let links = crate::catalog::clis_with(None)
        .and_then(|clis| crate::init::managed::package(&tree, config, &clis, &lock));
    match links {
        Ok(package) => {
            let links: Vec<_> = package
                .links
                .into_iter()
                .filter(|link| paths.contains(&folder_text(&link.folder)))
                .collect();
            match crate::init::managed::make_links(&tree, &links) {
                Ok(notes) => lines.extend(notes),
                Err(error) => lines.push(format!("the skills links were not made: {error:#}")),
            }
        }
        Err(error) => lines.push(format!("the skills links were not made: {error:#}")),
    }
    let mut missing: Vec<&String> = lock
        .files
        .keys()
        .chain(lock.blocks.keys())
        .filter(|path| owner(path, &paths).is_some() && !tree.join(path.as_str()).exists())
        .collect();
    missing.sort();
    missing.dedup();
    if !missing.is_empty() {
        let shown: Vec<&str> = missing.iter().take(3).map(|path| path.as_str()).collect();
        let more = if missing.len() > shown.len() {
            format!(" and {} more", missing.len() - shown.len())
        } else {
            String::new()
        };
        lines.push(format!(
            "the branch {BRANCH}{name} does not have {} of loopness: {}{more}. The agents of the work do not get them: commit them in the main folder.",
            files(missing.len(), "managed file"),
            shown.join(", ")
        ));
    }
    lines
}

/// The path of a service folder as the config writes it: `.` for the root.
fn folder_text(folder: &str) -> String {
    if folder.is_empty() {
        ".".to_string()
    } else {
        folder.to_string()
    }
}

/// The path of the service of `paths` that has the file `path` of the lock file: the longest path
/// that holds it. `.loopness/` is of no service.
fn owner<'a>(path: &str, paths: &'a [String]) -> Option<&'a String> {
    if path.starts_with(".loopness/") {
        return None;
    }
    paths
        .iter()
        .filter(|folder| *folder == "." || path.starts_with(&format!("{folder}/")))
        .max_by_key(|folder| if *folder == "." { 0 } else { folder.len() })
}

/// The files of a worktree that are not committed.
fn uncommitted(worktree: &Path) -> Vec<String> {
    git(worktree, &["status", "--porcelain"])
        .map(|text| {
            text.lines()
                .filter_map(|line| line.get(3..))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// The commits of the HEAD of the worktree and of the branch `branch` that no other branch and no
/// remote has (git 2.54.0). A detached HEAD can have commits that no ref holds. None when git
/// cannot count them: then the worktree stays.
fn own_commits(worktree: &Path, branch: &str) -> Option<usize> {
    let mut args = vec![
        "rev-list".to_string(),
        "--count".to_string(),
        "HEAD".to_string(),
    ];
    if git(
        worktree,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
    )
    .is_ok()
    {
        args.push(branch.to_string());
    }
    args.extend([
        "--not".to_string(),
        format!("--exclude={branch}"),
        "--branches".to_string(),
        "--remotes".to_string(),
    ]);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    git(worktree, &args).ok()?.parse().ok()
}

/// What a remove of the worktree would lose: its uncommitted files and its own commits. Empty when
/// the remove loses nothing.
fn work_of_person(worktree: &Worktree, branch: &str) -> Vec<String> {
    let mut causes = Vec::new();
    let changed = uncommitted(&worktree.path);
    if !changed.is_empty() {
        causes.push(format!(
            "{} not committed ({})",
            files(changed.len(), "file"),
            changed.join(", ")
        ));
    }
    match own_commits(&worktree.path, branch) {
        Some(0) => {}
        Some(own) => causes.push(format!(
            "{} only on the branch {branch} or its HEAD",
            files(own, "commit")
        )),
        None => causes.push("git cannot count the commits of its HEAD".to_string()),
    }
    causes
}

/// Remove the worktree, and its branch. The caller checked that the worktree holds no work of a
/// person, so each commit of the branch is on a different branch or on a remote, and the delete
/// loses nothing. `git branch -d` refuses such a branch after a sync: the local base branch is
/// older. The result is a note on the branch.
fn remove_worktree(worktree: &Worktree, branch: &str) -> Result<String> {
    git(
        &worktree.main,
        &["worktree", "remove", &worktree.path.to_string_lossy()],
    )
    .with_context(|| format!("{}: git worktree remove", worktree.label()))?;
    Ok(match git(&worktree.main, &["branch", "-D", branch]) {
        Ok(_) => format!("the branch {branch} had no commit of its own, and it is deleted"),
        Err(error) => format!("the branch {branch} stays: {error}"),
    })
}

/// The tmux server when it runs the session `session` of the project at `root`. A session of a
/// different project can have the same name: its option `@loopness-root` is a different folder.
fn session_server(session: &str, root: &Path) -> Option<crate::mux::Tmux> {
    let tmux = crate::mux::Tmux::loopness();
    (tmux.has_session(session).ok()? && crate::session::owns(&tmux, session, root)).then_some(tmux)
}

/// `loopness work close NAME`: stop the session of the work, and remove each worktree that holds no
/// work of a person. The result is the exit code: 1 when a worktree stays.
pub fn close(project: &Project, name: &str) -> Result<u8> {
    existing(project, name)?;
    let work = Project::new(
        project.root.clone(),
        project.config.clone(),
        Some(name.to_string()),
    );
    if let Some(tmux) = session_server(work.session(), &project.root) {
        tmux.kill_session(work.session())?;
        println!("The session {} stopped.", work.session());
    }
    let branch = format!("{BRANCH}{name}");
    let mut kept = 0;
    for worktree in worktrees(project, name) {
        let causes = work_of_person(&worktree, &branch);
        if !causes.is_empty() {
            println!(
                "worktree kept: {}: {} ({})",
                worktree.label(),
                causes.join(" and "),
                worktree.path.display()
            );
            kept += 1;
            continue;
        }
        let note = remove_worktree(&worktree, &branch)?;
        println!("worktree removed: {} ({note})", worktree.label());
    }
    if kept > 0 {
        println!(
            "The work {name} stays, because a worktree holds work. Commit and push it, or remove the changes, then close the work again."
        );
        return Ok(1);
    }
    let folder = folder(&project.root, name);
    std::fs::remove_dir_all(&folder)
        .with_context(|| format!("cannot remove {}", folder.display()))?;
    // The main loop log: the work has no folder now.
    log::write(&state(&project.root, None), &format!("work closed: {name}"));
    println!("The work {name} is closed.");
    Ok(0)
}

/// `loopness work remove NAME SERVICE`: close the panes of the worktree of SERVICE, and remove the
/// worktree. The other services of its repository leave the work too. The result is the exit code: 1
/// when the worktree stays.
pub fn remove(project: &Project, name: &str, service: &str) -> Result<u8> {
    existing(project, name)?;
    let Some(worktree) = worktrees(project, name)
        .into_iter()
        .find(|worktree| worktree.services.iter().any(|s| s == service))
    else {
        bail!("the work {name} has no worktree of {service}");
    };
    let work = Project::new(
        project.root.clone(),
        project.config.clone(),
        Some(name.to_string()),
    );
    let tmux = session_server(work.session(), &project.root);
    if let Some(tmux) = &tmux {
        let panes = crate::session::named_panes(tmux, work.session())?;
        let reviewers: Vec<String> = worktree
            .services
            .iter()
            .flat_map(|s| crate::session::reviewer::reviewers_of(tmux, &panes, s))
            .collect();
        if !reviewers.is_empty() {
            println!(
                "worktree kept: {}: a review runs now ({}). Remove the worktree after its REVIEW COMPLETE.",
                worktree.label(),
                reviewers.join(", ")
            );
            return Ok(1);
        }
    }
    let changed = uncommitted(&worktree.path);
    if !changed.is_empty() {
        println!(
            "worktree kept: {}: {} not committed ({}). Commit them or remove them, then remove the worktree again.",
            worktree.label(),
            files(changed.len(), "file"),
            changed.join(", ")
        );
        return Ok(1);
    }
    if let Some(tmux) = &tmux {
        let (_, panes) = crate::session::agent_window(tmux, work.session())?;
        for agent in &worktree.services {
            if crate::session::panes::pane_of(&panes, agent).is_some() {
                println!(
                    "{}",
                    crate::session::panes::close_pane(&work, tmux, agent, true)?
                );
            }
        }
    }
    let branch = format!("{BRANCH}{name}");
    // A commit of its own keeps the branch: the remove of a worktree loses no commit.
    let note = match own_commits(&worktree.path, &branch) {
        Some(0) => remove_worktree(&worktree, &branch)?,
        own => {
            git(
                &worktree.main,
                &["worktree", "remove", &worktree.path.to_string_lossy()],
            )
            .with_context(|| format!("{}: git worktree remove", worktree.label()))?;
            match own {
                Some(own) => format!(
                    "{} only on the branch {branch}: the branch stays in {}",
                    files(own, "commit"),
                    worktree.main.display()
                ),
                None => format!("the branch {branch} stays in {}", worktree.main.display()),
            }
        }
    };
    println!("worktree removed: {} ({note})", worktree.label());
    log::write(
        &work.state(),
        &format!("work {name}: worktree of {} removed", worktree.label()),
    );
    Ok(0)
}

/// The branch that a work follows on `origin`: the integration branch, else the release branch.
fn base(project: &Project) -> String {
    project
        .config
        .git
        .integration
        .clone()
        .filter(|_| project.config.git.flow == crate::config::Flow::Integration)
        .unwrap_or_else(|| project.config.git.release.clone())
}

/// `loopness work sync NAME [SERVICE…] [--merge]`: bring the branch of each worktree forward to the
/// base branch on `origin`. With no `merge`, only a fast-forward. The result is the exit code: 1 when
/// a worktree did not get the base.
pub fn sync(project: &Project, name: &str, services: &[String], merge: bool) -> Result<u8> {
    existing(project, name)?;
    let all = worktrees(project, name);
    for wanted in services {
        if !all
            .iter()
            .any(|worktree| worktree.services.contains(wanted))
        {
            bail!("the work {name} has no worktree of {wanted}");
        }
    }
    let state = state(&project.root, Some(name));
    let base = base(project);
    let target = format!("origin/{base}");
    let branch = format!("{BRANCH}{name}");
    let mut code = 0;
    for worktree in all.iter().filter(|worktree| {
        services.is_empty() || worktree.services.iter().any(|s| services.contains(s))
    }) {
        let (ok, text) = sync_one(&worktree.path, &branch, &base, &target, merge);
        let line = format!("{}: {text}", worktree.label());
        log::write(&state, &format!("work sync {line}"));
        println!("{line}");
        if !ok {
            code = 1;
        }
    }
    Ok(code)
}

/// The sync of 1 worktree: true when it has the base, and the text of the result.
fn sync_one(path: &Path, branch: &str, base: &str, target: &str, merge: bool) -> (bool, String) {
    let unchanged = "Nothing changed.";
    let current = git(path, &["branch", "--show-current"]).unwrap_or_default();
    if current != branch {
        return (
            false,
            format!("the worktree is on the branch {current}, not {branch}. {unchanged}"),
        );
    }
    if let Err(error) = git(path, &["fetch", "origin", base]) {
        return (
            false,
            format!("git fetch origin {base} failed: {error}. {unchanged}"),
        );
    }
    let count = |range: &str| -> usize {
        git(path, &["rev-list", "--count", range])
            .ok()
            .and_then(|count| count.parse().ok())
            .unwrap_or(0)
    };
    let incoming = count(&format!("HEAD..{target}"));
    let mode = if merge { "--no-edit" } else { "--ff-only" };
    if let Err(error) = git(path, &["merge", mode, target]) {
        let conflicts = git(path, &["diff", "--name-only", "--diff-filter=U"]).unwrap_or_default();
        if !conflicts.is_empty() {
            return (
                false,
                format!(
                    "git merge {target} stopped with conflicts in {}. Resolve them, then commit.",
                    conflicts.lines().collect::<Vec<_>>().join(", ")
                ),
            );
        }
        let merge = if merge { "merge" } else { "merge --ff-only" };
        return (
            false,
            format!("git {merge} {target} failed: {error}. {unchanged}"),
        );
    }
    let new = if incoming == 0 {
        "no new commits".to_string()
    } else {
        files(incoming, "new commit")
    };
    match count(&format!("{target}..HEAD")) {
        0 => (true, format!("HEAD = {target} · {new}")),
        own => (
            true,
            format!(
                "HEAD has {target} and {} of its own · {new}",
                files(own, "commit")
            ),
        ),
    }
}

/// `loopness work list`: each work, its session, and the state of each worktree.
pub fn list(project: &Project) -> Result<()> {
    let names = names(&project.root);
    if names.is_empty() {
        println!("No work. `loopness work open NAME` makes one.");
        return Ok(());
    }
    for name in names {
        let work = Project::new(
            project.root.clone(),
            project.config.clone(),
            Some(name.clone()),
        );
        let runs = if session_server(work.session(), &project.root).is_some() {
            "runs"
        } else {
            "does not run"
        };
        println!("{name}  (session {}: {runs})", work.session());
        let worktrees = worktrees(project, &name);
        if worktrees.is_empty() {
            println!("  no worktree");
        }
        let branch = format!("{BRANCH}{name}");
        for worktree in worktrees {
            let own = own_commits(&worktree.path, &branch)
                .map_or("an unknown number of commits".to_string(), |own| {
                    files(own, "commit")
                });
            println!(
                "  {}  {}: {} not committed, {own} only on {branch}",
                worktree.label(),
                worktree.path.display(),
                files(uncommitted(&worktree.path).len(), "file"),
            );
        }
    }
    Ok(())
}
