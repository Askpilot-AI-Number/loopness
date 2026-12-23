//! The pack `release-status`: `loopness release status` (`docs/scenarios/packs.md`). It gives the
//! changes of each service that wait for a release, in the form of the devkit script `pending.sh`:
//!
//! - in the integration flow, the commits of `origin/<integration>` that `origin/<release>` does
//!   not have;
//! - in the trunk flow, the commits of `origin/<release>` after the newest version tag.
//!
//! Only the folder of the service counts, with no `.loopness/`. Each repository fetches 1 time,
//! and the repositories and the services run at the same time, with the quiet git of the board
//! and its time limit.

use crate::board::git::{fetch_timeout, quiet, stop};
use crate::catalog::{self, Pack};
use crate::config::{self, Config, Flow, Service};
use crate::output::bold;
use crate::process;
use crate::review::complexity::matches;
use crate::say;
use anyhow::Result;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The key of the pack of this command in `packs.toml`.
const PACK: &str = "release-status";
/// The paths of a service: its folder, with no files of loopness (a service at the root of the
/// project has `.loopness/` in its folder).
const PATHS: [&str; 2] = [".", ":(exclude).loopness"];
/// The most time to try a fetch again while an other fetch (the board) locks a ref.
const LOCK_WAIT: Duration = Duration::from_secs(10);

/// `loopness release status`.
pub fn status(cwd: &Path) -> Result<()> {
    let root = config::require_root(cwd)?;
    let config = config::load(&root)?;
    let packs = catalog::packs()?;
    // The catalog of loopness has this pack (SC263).
    let pack = packs
        .get(PACK)
        .expect("the catalog has the pack release-status");
    let chosen: Option<Vec<&str>> = config
        .packs
        .get(PACK)
        .and_then(|table| table.get("services"))
        .and_then(toml::Value::as_array)
        .map(|items| items.iter().filter_map(toml::Value::as_str).collect());
    let services: Vec<&Service> = config
        .services
        .iter()
        .filter(|service| {
            chosen
                .as_ref()
                .is_none_or(|names| names.contains(&service.name.as_str()))
        })
        .collect();
    // The folder of each service, and its repository: 2 fetches of 1 repository at the same time
    // fail on the lock of a ref, so each repository fetches 1 time.
    let folders: Vec<(PathBuf, Option<PathBuf>)> = services
        .iter()
        .map(|service| {
            let folder = crate::project::service_folder(&root, service);
            let top = folder
                .is_dir()
                .then(|| git(&folder, &["rev-parse", "--show-toplevel"]))
                .flatten()
                .map(|text| PathBuf::from(text.trim()));
            (folder, top)
        })
        .collect();
    let mut repositories: Vec<&PathBuf> =
        folders.iter().filter_map(|(_, top)| top.as_ref()).collect();
    repositories.sort();
    repositories.dedup();
    let args = fetch_args(&config);
    let fetched: BTreeMap<&PathBuf, std::result::Result<(), String>> =
        std::thread::scope(|scope| {
            let jobs: Vec<_> = repositories
                .iter()
                .map(|top| {
                    let args = &args;
                    (*top, scope.spawn(move || fetch_again(top, args)))
                })
                .collect();
            jobs.into_iter()
                .map(|(top, job)| {
                    // A thread that panics stops the program: the release profile has
                    // `panic = "abort"`.
                    (top, job.join().expect("a fetch thread gives its result"))
                })
                .collect()
        });
    let parts: Vec<String> = std::thread::scope(|scope| {
        let jobs: Vec<_> = folders
            .iter()
            .map(|(folder, top)| {
                let (config, pack, fetched) = (&config, pack, &fetched);
                scope.spawn(move || {
                    if !folder.is_dir() {
                        return "STATUS: no folder".to_string();
                    }
                    let Some(top) = top else {
                        return "STATUS: not a git repository".to_string();
                    };
                    match fetched.get(top) {
                        Some(Err(line)) => format!("STATUS: fetch failed: {line}"),
                        _ => report(folder, config, pack)
                            .unwrap_or_else(|line| format!("STATUS: git failed: {line}")),
                    }
                })
            })
            .collect();
        // A thread that panics stops the program: the release profile has `panic = "abort"`.
        jobs.into_iter()
            .map(|job| job.join().expect("a check thread gives its text"))
            .collect()
    });
    for (service, part) in services.iter().zip(parts) {
        say!("{}", bold(&format!("=== {}", service.name)));
        say!("{part}");
    }
    Ok(())
}

/// The fetch of the flow, with the settings of the board fetch: no garbage collection and no
/// maintenance in the time limit.
fn fetch_args(config: &Config) -> Vec<String> {
    let mut args: Vec<String> = [
        "-c",
        "gc.auto=0",
        "-c",
        "maintenance.auto=false",
        "fetch",
        "--quiet",
    ]
    .map(String::from)
    .to_vec();
    match (config.git.flow, config.git.integration.as_deref()) {
        (Flow::Integration, Some(integration)) => {
            args.extend([
                "origin".into(),
                config.git.release.clone(),
                integration.into(),
            ]);
        }
        _ => args.extend(["--tags".into(), "origin".into(), config.git.release.clone()]),
    }
    args
}

/// The fetch of 1 repository. While an other fetch locks a ref (`cannot lock ref`, git 2.54.0),
/// try again for `LOCK_WAIT` from the first lock. The error is the line of the lock, else the
/// first `fatal:` or `error:` line of git, else its last line: a hint of git comes after the
/// error, on more than 1 line.
fn fetch_again(top: &Path, args: &[String]) -> std::result::Result<(), String> {
    let mut first_lock: Option<Instant> = None;
    loop {
        let text = match fetch(top, args) {
            Ok(()) => return Ok(()),
            Err(text) => text,
        };
        let lines: Vec<&str> = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect();
        let lock = lines.iter().find(|line| line.contains("cannot lock ref"));
        let since = first_lock.get_or_insert_with(Instant::now);
        match lock {
            Some(_) if since.elapsed() < LOCK_WAIT => {
                std::thread::sleep(Duration::from_millis(300));
            }
            Some(line) => return Err(line.to_string()),
            None => {
                let line = lines
                    .iter()
                    .find(|line| line.starts_with("fatal:") || line.starts_with("error:"))
                    .or(lines.last())
                    .copied()
                    .unwrap_or("git gave no text");
                return Err(line.to_string());
            }
        }
    }
}

/// The text of 1 service after the fetch of its repository. An error is the last line of a git
/// command that failed.
fn report(folder: &Path, config: &Config, pack: &Pack) -> std::result::Result<String, String> {
    let release = config.git.release.as_str();
    let has = |name: &str| {
        git(
            folder,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("{name}^{{commit}}"),
            ],
        )
        .is_some()
    };
    let target = format!("origin/{release}");
    if !has(&target) {
        return Ok(format!("STATUS: no {target}"));
    }
    let (from, to) = match (config.git.flow, config.git.integration.as_deref()) {
        (Flow::Integration, Some(integration)) => {
            let to = format!("origin/{integration}");
            if !has(&to) {
                return Ok(format!("STATUS: no {to}"));
            }
            (target, to)
        }
        _ => match newest_tag(folder) {
            Some(tag) => (tag, target),
            None => return Ok("STATUS: no version tag".to_string()),
        },
    };
    let range = format!("{from}..{to}");
    let since_base = format!("{from}...{to}");
    let in_folder = |args: &[&str]| {
        let mut all = args.to_vec();
        all.push("--");
        all.extend(PATHS);
        run(folder, &all)
    };
    let commits = in_folder(&["rev-list", "--count", "--no-merges", &range])?
        .trim()
        .parse::<usize>()
        .unwrap_or(0);
    let files: Vec<String> = in_folder(&["diff", "--name-only", "--relative", &since_base])?
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();
    if commits == 0 && files.is_empty() {
        return Ok(format!("STATUS: up to date\nRANGE: {range}"));
    }
    let runtime: Vec<&String> = files
        .iter()
        .filter(|file| !pack.ignore.iter().any(|pattern| on_path(pattern, file)))
        .collect();
    let mut lines = vec![
        "STATUS: pending".to_string(),
        format!("RANGE: {range}"),
        format!("COMMITS (no merges): {commits}"),
        format!(
            "FILES CHANGED: {} (runtime: {}, other: {})",
            files.len(),
            runtime.len(),
            files.len() - runtime.len()
        ),
        format!(
            "DIFFSTAT: {}",
            in_folder(&["diff", "--shortstat", "--relative", &since_base])?.trim()
        ),
        "--- commit subjects".to_string(),
    ];
    let subjects = in_folder(&["log", "--no-merges", "--format=  %h %as %an: %s", &range])?;
    lines.extend(subjects.lines().map(str::to_string));
    lines.push("--- merged pull requests".to_string());
    // The merges into the branch that change the folder: with a path and no `--first-parent`,
    // git leaves out a merge that is equal to 1 of its parents.
    let merges = in_folder(&[
        "log",
        "--merges",
        "--first-parent",
        "--format=%s%x00%b%x1e",
        &range,
    ])?;
    for merge in merges
        .split('\u{1e}')
        .map(str::trim)
        .filter(|merge| !merge.is_empty())
    {
        let (subject, body) = merge.split_once('\0').unwrap_or((merge, ""));
        lines.push(format!("  {}", subject.trim()));
        lines.extend(
            body.lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(|line| format!("    {line}")),
        );
    }
    lines.extend(file_lines(&runtime, &files, pack));
    Ok(lines.join("\n"))
}

/// The sections of the report from the changed files: the runtime files by their first 2 folders,
/// and the signals of the deploy order.
fn file_lines(runtime: &[&String], files: &[String], pack: &Pack) -> Vec<String> {
    let mut lines = vec!["--- runtime files by their first 2 folders".to_string()];
    let mut groups: BTreeMap<String, usize> = BTreeMap::new();
    for file in runtime {
        let parts: Vec<&str> = file.split('/').collect();
        let group = if parts.len() > 2 {
            parts[..2].join("/")
        } else {
            file.to_string()
        };
        *groups.entry(group).or_default() += 1;
    }
    let mut groups: Vec<(String, usize)> = groups.into_iter().collect();
    groups.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    lines.extend(
        groups
            .iter()
            .take(15)
            .map(|(group, count)| format!("  {count} {group}")),
    );
    lines.push("--- signals of the deploy order".to_string());
    for signal in &pack.signals {
        for file in files {
            if signal.patterns.iter().any(|pattern| on_path(pattern, file)) {
                lines.push(format!("  {}: {file}", signal.label));
            }
        }
    }
    lines
}

/// True when `pattern` names `path`: a name with `/` at its end is a folder of the path, and other
/// names are file names with `*`.
fn on_path(pattern: &str, path: &str) -> bool {
    let mut parts: Vec<&str> = path.split('/').collect();
    let name = parts.pop().unwrap_or(path);
    match pattern.strip_suffix('/') {
        Some(folder) => parts.contains(&folder),
        None => matches(pattern, name),
    }
}

/// The newest version tag `vX.Y.Z` of the repository, by its numbers.
fn newest_tag(folder: &Path) -> Option<String> {
    git(folder, &["tag", "--list", "v*"])?
        .lines()
        .filter_map(|tag| {
            let tag = tag.trim();
            crate::board::version::numbers(tag.strip_prefix('v')?).map(|key| (key, tag))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, tag)| tag.to_string())
}

/// git in `folder`: the output, or the last line of the error output.
fn run(folder: &Path, args: &[&str]) -> std::result::Result<String, String> {
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(folder)
        .args(["-c", "core.quotePath=false"])
        .args(args);
    let output =
        process::output(&mut command).map_err(|error| format!("cannot start git: {error}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let error = String::from_utf8_lossy(&output.stderr);
    Err(error
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())
        .unwrap_or("git gave no text")
        .to_string())
}

/// The output of git in `folder` when it ends with the exit code 0.
fn git(folder: &Path, args: &[&str]) -> Option<String> {
    run(folder, args).ok()
}

/// A fetch with the quiet git of the board and its time limit. The error is the error output of
/// git.
fn fetch(folder: &Path, args: &[String]) -> std::result::Result<(), String> {
    let mut command = quiet(Some(folder));
    command
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child =
        process::start(&mut command).map_err(|error| format!("cannot start git: {error}"))?;
    let mut stderr = child.stderr.take().expect("the error output is piped");
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });
    let limit = fetch_timeout();
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let text = reader.join().unwrap_or_default();
                return if status.success() { Ok(()) } else { Err(text) };
            }
            Ok(None) if start.elapsed() < limit => std::thread::sleep(Duration::from_millis(100)),
            _ => break,
        }
    }
    stop(&mut child);
    Err(format!(
        "no answer in {} seconds",
        limit.as_secs_f64().round()
    ))
}
