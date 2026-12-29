//! `loopness gate SERVICE`: the tool checks of a review, with no AI (decision D11,
//! `docs/scenarios/gate.md`).
//!
//! The gate runs the commands `lint`, `format`, `types` and `tests` of the service profile at the
//! same time, in the place of the exec mode of the service. It reads the locations in their output
//! (`forms.rs`), and a location counts only on a line that the change adds or changes. So old
//! problems of a repository do not stop the review of a small change. After the tests, the CRAP
//! check reads the coverage report of the tests check (`crap.rs`, S10a).

use super::crap::{self, Change};
use super::forms::{self, Location, Place};
use super::queue;
use crate::catalog;
use crate::config::{Exec, Service};
use crate::exec;
use crate::output;
use crate::process;
use crate::session::{self, Project};
use crate::statefile;
use anyhow::{Context, Result, bail};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

/// The checks of the gate, in the order of the report.
pub const CHECKS: [&str; 5] = ["lint", "format", "types", "tests", "crap"];
/// The line between the output of the tests and the coverage report, in the output of the tests
/// check.
const REPORT_MARK: &str = "loopness-gate: the coverage report";
/// The time limit of each check, in seconds. The checks run at the same time, and a check can
/// wait for a lock of an other check (for example the build folder), so each has the same limit.
const LIMIT: f64 = 1800.0;
/// A test gives a smaller time limit, in seconds.
const ENV_TIMEOUT: &str = "LOOPNESS_GATE_TIMEOUT";
/// A file whose presence stops each check: the runner of parts mode gives its stop file, so the
/// gate of a stopped review ends too (`src/review/parts.rs`).
const ENV_STOP: &str = crate::review::parts::ENV_GATE_STOP;
/// After the end of a check, the time to read the rest of its output. A process that the check
/// started in a group of its own can keep the output open.
const READ_WAIT: Duration = Duration::from_secs(2);
/// The exit code of `sh` for a command that is not there. `sh` then prints 1 line.
const NOT_FOUND: i32 = 127;
/// The last lines of the output in the report.
const TAIL_LINES: usize = 40;
/// The most items of 1 list in the report.
const MAX_ITEMS: usize = 50;

/// The exit code of each verdict. An error of the gate is 2, as each error of loopness.
pub const GREEN: u8 = 0;
pub const RED: u8 = 3;
pub const INCOMPLETE: u8 = 4;

/// The changed lines of each changed file. `None`: a new file, so each line.
type Changed = BTreeMap<String, Option<BTreeSet<usize>>>;

#[derive(Serialize)]
struct CheckResult {
    check: &'static str,
    status: &'static str,
    summary: String,
    seconds: f64,
    findings: Vec<String>,
    near: Vec<String>,
    other: usize,
    others: Vec<String>,
    tail: String,
    /// The rows of the CRAP check.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    rows: Vec<crap::Row>,
    /// The table of the CRAP check, for `gate.md`.
    #[serde(skip)]
    table: String,
    /// The coverage report that the tests check printed.
    #[serde(skip)]
    report: Option<String>,
}

#[derive(Serialize)]
struct Report {
    service: String,
    folder: String,
    base: String,
    verdict: &'static str,
    seconds: f64,
    changed_files: Vec<String>,
    checks: Vec<CheckResult>,
}

/// The data that each check of 1 gate reads.
struct Work {
    root: PathBuf,
    /// The code root: the project root, or the code root of a work.
    code: PathBuf,
    service: Service,
    folder: PathBuf,
    /// The path of the service folder from the root of its repository (`git rev-parse
    /// --show-prefix`).
    prefix: String,
    /// The commit of the merge base.
    start: String,
    changed: Changed,
    new: BTreeSet<String>,
    /// True when the change deletes a file.
    deleted: bool,
}

/// The result of 1 command.
struct Run {
    code: Option<i32>,
    output: String,
    seconds: f64,
    timeout: bool,
    /// The review stopped: the check stopped before its end.
    stopped: bool,
}

/// The place in the queue of a gate with the checks `selected` (`queue::place`). None: the gate runs no
/// tests of `service`.
fn place(project: &Project, service: &Service, selected: &[&str]) -> Result<Option<File>> {
    let checks = &service.checks;
    let coverage = checks.coverage.is_some() && checks.coverage_report.is_some();
    if !selected.contains(&"tests") || (checks.tests.is_none() && !coverage) {
        return Ok(None);
    }
    queue::place(project, &service.name)
}

/// `loopness gate SERVICE [--base REF] [--only CHECKS] [--out DIR] [--json]`. The result is the
/// exit code of the verdict.
pub fn run(
    cwd: &Path,
    name: &str,
    base: &str,
    only: Option<&str>,
    out: Option<&Path>,
    json: bool,
) -> Result<u8> {
    let project = session::project(cwd, None)?;
    let Some(service) = project.config.service(name) else {
        let names: Vec<&str> = project
            .config
            .services
            .iter()
            .map(|service| service.name.as_str())
            .collect();
        bail!(
            "`{name}` is not a service of the project. The services: {}",
            names.join(", ")
        );
    };
    let selected = selected(only)?;
    let folder = project.service_folder(service)?;
    let (start, prefix) = git_ready(&folder, base)?;
    container_runs(service)?;
    // The place stays until the end of the gate. The wait for it is not in the time of the gate.
    let _place = place(&project, service, &selected)?;
    let clock = Instant::now();
    let (changed, new, deleted) =
        changed(&folder, &start, service.checks.coverage_report.as_deref())?;
    let work = Arc::new(Work {
        root: project.root.clone(),
        code: project.code_root(),
        service: service.clone(),
        folder: folder.clone(),
        prefix,
        start,
        changed,
        new,
        deleted,
    });
    let limit = std::env::var(ENV_TIMEOUT)
        .ok()
        .and_then(|text| text.parse::<f64>().ok())
        .filter(|seconds| *seconds > 0.0)
        .unwrap_or(LIMIT);

    // With `coverage` and `coverage_report`, the tests check runs the coverage command and prints
    // the report for the CRAP check: the tests run 1 time.
    let report = match (&service.checks.coverage, &service.checks.coverage_report) {
        (Some(_), Some(file)) => Some(file.clone()),
        _ => None,
    };
    let jobs: Vec<std::thread::JoinHandle<Result<CheckResult>>> = selected
        .iter()
        .copied()
        .filter(|check| *check != "crap")
        .map(|check| {
            let tests = check == "tests";
            let key = if tests && report.is_some() {
                "coverage"
            } else {
                check
            };
            let command = service
                .checks
                .set()
                .into_iter()
                .find(|(name, _)| *name == key)
                .map(|(_, command)| command.to_string());
            let report = report.clone().filter(|_| tests);
            let work = Arc::clone(&work);
            std::thread::spawn(move || {
                check_one(check, command.as_deref(), report.as_deref(), &work, limit)
            })
        })
        .collect();
    let mut checks = Vec::new();
    for job in jobs {
        // A check thread that panics stops the program: the release profile has
        // `panic = "abort"`.
        let result = job.join().expect("a check thread gives its result")?;
        checks.push(result);
    }
    if selected.contains(&"crap") {
        let result = crap_check(&work, &checks, report.is_some(), project.config.crap.limit)?;
        checks.push(result);
    }
    let verdict = if checks.iter().any(|check| check.status == "fail") {
        "red"
    } else if checks.iter().any(|check| check.status == "error") {
        "incomplete"
    } else {
        "green"
    };
    let report = Report {
        service: service.name.clone(),
        folder: folder.to_string_lossy().into_owned(),
        base: base.to_string(),
        verdict,
        seconds: round(clock.elapsed().as_secs_f64()),
        changed_files: work.changed.keys().cloned().collect(),
        checks,
    };
    let (code, mark) = match verdict {
        "red" => (RED, "fail"),
        "incomplete" => (INCOMPLETE, "note"),
        _ => (GREEN, "ok"),
    };
    if let Some(out) = out {
        std::fs::create_dir_all(out)
            .with_context(|| format!("cannot make the folder {}", out.display()))?;
        let text = out.join("gate.md");
        statefile::replace(&text, markdown(&report))?;
        let data = serde_json::to_string_pretty(&report)? + "\n";
        statefile::replace(&out.join("gate.json"), data)?;
        output::result(
            mark,
            &format!("{}. Report: {}", one_line(&report), text.display()),
        );
    } else if json {
        output::put(&serde_json::to_string_pretty(&report)?);
    } else {
        output::text(&markdown(&report));
    }
    Ok(code)
}

/// The number of changed lines of the service folder `folder` against the merge base of `base`
/// and `HEAD`: the changed lines of the gate. Each line of a new file counts. `report` is the
/// coverage report of the gate: it is not a change. `loopness review start` compares the number
/// with the small-diff limit.
pub fn changed_line_count(folder: &Path, base: &str, report: Option<&str>) -> Result<usize> {
    let (start, _) = git_ready(folder, base)?;
    let (changed, _, _) = changed(folder, &start, report)?;
    Ok(changed
        .iter()
        .map(|(path, lines)| match lines {
            Some(lines) => lines.len(),
            None => std::fs::read(folder.join(path))
                .map(|bytes| bytes.iter().filter(|byte| **byte == b'\n').count())
                .unwrap_or(0),
        })
        .sum())
}

/// The checks of `--only`, in the order of `CHECKS`. With no `--only`, each check.
fn selected(only: Option<&str>) -> Result<Vec<&'static str>> {
    let Some(list) = only else {
        return Ok(CHECKS.to_vec());
    };
    let mut named = Vec::new();
    for word in list
        .split(',')
        .map(str::trim)
        .filter(|word| !word.is_empty())
    {
        if !CHECKS.contains(&word) {
            bail!(
                "`{word}` is not a check of the gate. The checks: {}",
                CHECKS.join(", ")
            );
        }
        named.push(word);
    }
    if named.is_empty() {
        bail!("--only names no check. The checks: {}", CHECKS.join(", "));
    }
    Ok(CHECKS
        .into_iter()
        .filter(|check| named.contains(check))
        .collect())
}

fn round(seconds: f64) -> f64 {
    (seconds * 10.0).round() / 10.0
}

fn git(folder: &Path, args: &[&str]) -> Result<std::process::Output> {
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(folder)
        .args(["-c", "core.quotePath=false"])
        .args(args);
    process::output(&mut command).context("cannot run git")
}

/// The text of a git command that must succeed.
fn git_text(folder: &Path, args: &[&str]) -> Result<String> {
    let output = git(folder, args)?;
    if !output.status.success() {
        bail!(
            "git {} failed in {}: {}",
            args.join(" "),
            folder.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The commit to compare with, and the path of the service folder in its repository. The commit
/// is the merge base of `base` and `HEAD`: a change of the base branch after the start of the
/// work is not a change of the work. For `HEAD`, it is `HEAD`.
fn git_ready(folder: &Path, base: &str) -> Result<(String, String)> {
    if !git(folder, &["rev-parse", "--show-toplevel"])?
        .status
        .success()
    {
        bail!(
            "{} is not in a git repository: the gate finds the changed lines with git",
            folder.display()
        );
    }
    let commit = format!("{base}^{{commit}}");
    if !git(folder, &["rev-parse", "--verify", "--quiet", &commit])?
        .status
        .success()
    {
        bail!(
            "`{base}` is not a commit of the repository of {}",
            folder.display()
        );
    }
    let start = git_text(folder, &["merge-base", base, "HEAD"])?;
    let prefix = git_text(folder, &["rev-parse", "--show-prefix"])?;
    Ok((start.trim().to_string(), prefix.trim().to_string()))
}

/// A `docker-exec` service needs its container: `docker exec` cannot start it.
fn container_runs(service: &Service) -> Result<()> {
    if service.exec != Exec::DockerExec {
        return Ok(());
    }
    // The config check refuses a Docker mode with no container (`docs/scenarios/config.md`).
    let container = service
        .container
        .as_deref()
        .expect("a docker-exec service has a container");
    let mut inspect = Command::new("docker");
    inspect.args(["inspect", "-f", "{{.State.Running}}", container]);
    let output = process::output(&mut inspect).context("cannot run docker")?;
    // Docker 29.8.0: "no such object: <name>" for a container that does not exist, and
    // "permission denied while trying to connect to the docker API" in a sandbox (S11b).
    let error = String::from_utf8_lossy(&output.stderr);
    let error = error.trim();
    if !output.status.success() && !error.to_lowercase().contains("no such object") {
        bail!(
            "docker cannot check the container `{container}` of `{}`: {error}. A sandbox of an \
             AI agent CLI can block Docker: run the gate outside the sandbox",
            service.name
        );
    }
    if String::from_utf8_lossy(&output.stdout).trim() != "true" {
        bail!(
            "the container `{container}` of `{}` does not run. Start it, then run the gate again.",
            service.name
        );
    }
    Ok(())
}

/// The paths of a git command that gives them with NUL between them.
fn paths(folder: &Path, args: &[&str]) -> Result<Vec<String>> {
    Ok(git_text(folder, args)?
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(str::to_string)
        .collect())
}

/// The changed files and their changed lines, the new files (the files that git does not track,
/// and the files that the change adds), and true when the change deletes a file. A moved file
/// keeps its old lines. The paths are relative to the service folder. The coverage report of the
/// gate (`report`) is not a change: git can see it, because the gate writes it.
fn changed(
    folder: &Path,
    start: &str,
    report: Option<&str>,
) -> Result<(Changed, BTreeSet<String>, bool)> {
    let names = |filter: &str| -> Result<Vec<String>> {
        let filter = format!("--diff-filter={filter}");
        paths(
            folder,
            &[
                "diff",
                "--find-renames",
                "--relative",
                "-z",
                "--name-only",
                &filter,
                start,
                "--",
            ],
        )
    };
    let mut changed = Changed::new();
    for path in names("d")? {
        changed.insert(path, Some(BTreeSet::new()));
    }
    let mut new: BTreeSet<String> = names("A")?.into_iter().collect();
    let deleted = !names("D")?.is_empty();
    for path in paths(
        folder,
        &["ls-files", "-z", "--others", "--exclude-standard"],
    )? {
        new.insert(path.clone());
        changed.insert(path, None);
    }
    changed.retain(|path, _| folder.join(path).is_file());
    if let Some(report) = report {
        let report = report.trim_start_matches("./");
        changed.remove(report);
        new.remove(report);
    }
    let diff = git_text(
        folder,
        &[
            "diff",
            "--find-renames",
            "--relative",
            "--no-color",
            "--no-ext-diff",
            "-U0",
            "--src-prefix=a/",
            "--dst-prefix=b/",
            start,
            "--",
        ],
    )?;
    // With -U0, a hunk `@@ -a,b +c,d @@` has b `-` lines and d `+` lines, and no other line. The
    // gate skips them by their count, so a changed line that starts with `++ ` is not a header.
    let mut current: Option<String> = None;
    let mut lines = diff.lines();
    while let Some(line) = lines.next() {
        if let Some(target) = line.strip_prefix("+++ ") {
            let target = target.split('\t').next().unwrap_or(target);
            current = target.strip_prefix("b/").map(str::to_string);
            continue;
        }
        let Some(hunk) = line.strip_prefix("@@ ") else {
            continue;
        };
        let side = |sign: char| -> (usize, usize) {
            let part = hunk
                .split_whitespace()
                .find(|part| part.starts_with(sign))
                .map_or("", |part| &part[1..]);
            match part.split_once(',') {
                Some((first, count)) => (first.parse().unwrap_or(0), count.parse().unwrap_or(0)),
                None => (part.parse().unwrap_or(0), 1),
            }
        };
        let (_, removed) = side('-');
        let (first, added) = side('+');
        if let Some(Some(lines)) = current.as_ref().and_then(|file| changed.get_mut(file)) {
            lines.extend(first..first + added);
        }
        let mut left = removed + added;
        while left > 0 {
            let Some(body) = lines.next() else { break };
            // `\ No newline at end of file` is not a line of the hunk.
            if !body.starts_with('\\') {
                left -= 1;
            }
        }
    }
    Ok((changed, new, deleted))
}

/// Run 1 command, and keep its output. At the time limit, stop the command and each process that
/// it started. After the end of the command, stop the processes that it left, and read the rest
/// of the output for `READ_WAIT` at most.
fn run_command(mut command: Command, limit: f64) -> Result<Run> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let start = Instant::now();
    let program = command.get_program().to_string_lossy().into_owned();
    let mut child =
        process::start(&mut command).with_context(|| format!("cannot start `{program}`"))?;
    let output = Arc::new(Mutex::new(Vec::new()));
    let (done, ended) = mpsc::channel();
    let pipes: Vec<Box<dyn Read + Send>> = [
        child
            .stdout
            .take()
            .map(|pipe| Box::new(pipe) as Box<dyn Read + Send>),
        child
            .stderr
            .take()
            .map(|pipe| Box::new(pipe) as Box<dyn Read + Send>),
    ]
    .into_iter()
    .flatten()
    .collect();
    let readers = pipes.len();
    for mut pipe in pipes {
        let (output, done) = (Arc::clone(&output), done.clone());
        std::thread::spawn(move || {
            let mut buffer = [0u8; 8192];
            while let Ok(count) = pipe.read(&mut buffer) {
                if count == 0 {
                    break;
                }
                // No thread panics while it holds the lock: the release profile has
                // `panic = "abort"`.
                output
                    .lock()
                    .expect("the output of the check")
                    .extend_from_slice(&buffer[..count]);
            }
            let _ = done.send(());
        });
    }
    let stop_file = std::env::var_os(ENV_STOP).map(PathBuf::from);
    let mut timeout = false;
    let mut stopped = false;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed().as_secs_f64() >= limit {
            timeout = true;
            stop(&mut child);
            break child.wait()?;
        }
        if stop_file.as_ref().is_some_and(|file| file.exists()) {
            stopped = true;
            stop(&mut child);
            break child.wait()?;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    stop(&mut child);
    let wait_end = Instant::now() + READ_WAIT;
    for _ in 0..readers {
        let left = wait_end.saturating_duration_since(Instant::now());
        if ended.recv_timeout(left).is_err() {
            break;
        }
    }
    let output = output
        .lock()
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    Ok(Run {
        code: status.code(),
        output,
        seconds: round(start.elapsed().as_secs_f64()),
        timeout,
        stopped,
    })
}

/// Stop a command and each process of its group. The `kill` of `sh` stops a group: the gate
/// needs `sh` already, and a `kill` program is not on each `PATH`.
fn stop(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        let _ = process::status(
            Command::new("sh")
                .args(["-c", &format!("kill -KILL -{}", child.id())])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null()),
        );
    }
    let _ = child.kill();
}

/// The last lines of `text`.
fn tail(text: &str) -> String {
    let plain = forms::plain(text);
    let lines: Vec<&str> = plain.trim_end().lines().collect();
    lines[lines.len().saturating_sub(TAIL_LINES)..].join("\n")
}

/// An empty result of a check.
fn result(check: &'static str, status: &'static str, summary: String) -> CheckResult {
    CheckResult {
        check,
        status,
        summary,
        seconds: 0.0,
        findings: Vec::new(),
        near: Vec::new(),
        other: 0,
        others: Vec::new(),
        tail: String::new(),
        rows: Vec::new(),
        table: String::new(),
        report: None,
    }
}

/// The CRAP check: the rows of the changed functions, from the coverage report of the tests check.
/// `ready`: the profile has `coverage` and `coverage_report`. It is never `fail`.
fn crap_check(work: &Work, checks: &[CheckResult], ready: bool, limit: f64) -> Result<CheckResult> {
    let skip = |summary: &str| Ok(result("crap", "skip", summary.to_string()));
    if !ready {
        return skip("no `coverage` command or no `coverage_report` in the service profile");
    }
    let Some(tests) = checks.iter().find(|check| check.check == "tests") else {
        return skip("the tests check did not run");
    };
    if tests.status != "pass" {
        return skip("the tests did not pass");
    }
    let clock = Instant::now();
    let languages = catalog::languages()?;
    // The files of the service, for the paths of the report.
    let files: BTreeSet<String> = paths(
        &work.folder,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
    )?
    .into_iter()
    .collect();
    let change = Change {
        folder: &work.folder,
        changed: &work.changed,
        files: &files,
        start: &work.start,
        prefix: &work.prefix,
    };
    if crap::files(&languages, &change).is_empty() {
        return skip("no changed file with complexity rules");
    }
    let mut found = result("crap", "pass", String::new());
    match crap::rows(&languages, &change, tests.report.as_deref().unwrap_or("")) {
        Ok(rows) => {
            found.summary = crap::summary(&rows, limit);
            if !rows.is_empty() {
                found.table = crap::table(&rows, limit);
            }
            found.rows = rows.into_iter().take(crap::MAX_ROWS).collect();
        }
        Err(error) => {
            found.status = "error";
            found.summary = format!("{error:#}");
        }
    }
    found.seconds = round(clock.elapsed().as_secs_f64());
    Ok(found)
}

/// Run 1 check. `report`: the coverage report that the command writes; the shell prints it after
/// the mark line when the command ends with exit 0.
fn check_one(
    check: &'static str,
    command: Option<&str>,
    report: Option<&str>,
    work: &Work,
    limit: f64,
) -> Result<CheckResult> {
    let result = |status: &'static str, summary: String| result(check, status, summary);
    let Some(command) = command else {
        return Ok(result("skip", "no command in the service profile".into()));
    };
    let tests = check == "tests";
    if !tests && work.changed.is_empty() && !work.deleted {
        return Ok(result("skip", "no changed file".into()));
    }
    let shell = [
        "sh".to_string(),
        "-c".to_string(),
        shell_line(command, report),
    ];
    let mut done = run_command(
        exec::command(&work.root, &work.code, &work.service, &shell)?,
        limit,
    )?;
    let printed = take_report(&mut done.output, report);
    let mut found = result("pass", String::new());
    found.seconds = done.seconds;
    let code = done.code.unwrap_or(-1);
    if ended_early(&mut found, &done, code, limit) {
        return Ok(found);
    }
    if tests {
        tests_result(&mut found, &done, code, printed);
        return Ok(found);
    }
    let place = Place {
        folder: &work.folder,
        prefix: &work.prefix,
        container: work.service.exec != Exec::Host,
    };
    let locations = forms::locations(&done.output, &place);
    sort_locations(&mut found, &locations, work);
    let (mine, near) = (found.findings.len(), found.near.len());
    found.findings.truncate(MAX_ITEMS);
    found.near.truncate(MAX_ITEMS);
    found.others.truncate(MAX_ITEMS);
    if mine > 0 {
        found.status = "fail";
    } else if code != 0 && locations.is_empty() {
        found.status = "error";
        found.summary = format!(
            "the tool stopped with exit {code}, and its output names no file of the service"
        );
        found.tail = tail(&done.output);
        return Ok(found);
    }
    found.summary = format!(
        "{mine} on the changed lines, {near} on other lines of the changed files, {} in other files",
        found.other
    );
    Ok(found)
}

/// The shell line of a check. The newline ends a comment at the end of the command. `2>&1` keeps
/// the order of the output. With a report, the command runs in a subshell: a `cd` or an `exit` in
/// it does not change the shell that prints the report.
fn shell_line(command: &str, report: Option<&str>) -> String {
    match report {
        None => format!("{{ {command}\n}} 2>&1"),
        Some(file) => format!(
            "( {command}\n) 2>&1 && {{ printf '\\n%s\\n' '{REPORT_MARK}'; cat -- {} 2>&1; true; }}",
            exec::quote(file)
        ),
    }
}

/// The report that the shell printed after the mark line, cut from `output`. None with no report.
fn take_report(output: &mut String, report: Option<&str>) -> Option<String> {
    let mark = format!("\n{REPORT_MARK}\n");
    match output.rfind(&mark) {
        Some(index) if report.is_some() => {
            let text = output[index + mark.len()..].to_string();
            output.truncate(index);
            Some(text)
        }
        _ => None,
    }
}

/// The result of a check that ended before its findings: the review stopped, the time limit came,
/// or the tool is not there. True when `found` is that result.
fn ended_early(found: &mut CheckResult, done: &Run, code: i32, limit: f64) -> bool {
    if done.stopped {
        found.status = "error";
        found.summary = "the review stopped: the check stopped".into();
        return true;
    }
    if done.timeout {
        found.status = "error";
        found.summary = format!("the time limit of {limit:.0} seconds: the check stopped");
        found.tail = tail(&done.output);
        return true;
    }
    let output_lines = done
        .output
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count();
    if code == NOT_FOUND && output_lines == 1 {
        found.status = "missing";
        found.summary = "exit 127: the tool is not there".into();
        found.tail = tail(&done.output);
        return true;
    }
    false
}

/// The result of the tests check: its last line of output, and the coverage report it printed.
fn tests_result(found: &mut CheckResult, done: &Run, code: i32, printed: Option<String>) {
    let last = forms::plain(&done.output)
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(|line| line.chars().take(200).collect::<String>());
    if code == 0 {
        found.summary = last.unwrap_or_else(|| "the tests passed".into());
        found.report = printed;
    } else {
        found.status = "fail";
        found.summary = last.unwrap_or_else(|| format!("the tests stopped with exit {code}"));
        found.tail = tail(&done.output);
    }
}

/// Put the item of each location into a list of `found`, 1 time each:
/// - a finding: a changed line, or a file that the change makes;
/// - a near item: a different line of a changed file;
/// - an other item: a file with no change. `other` counts each of these locations.
fn sort_locations(found: &mut CheckResult, locations: &[Location], work: &Work) {
    for location in locations {
        let item = item(location);
        let list = match work.changed.get(&location.file) {
            None => {
                found.other += 1;
                &mut found.others
            }
            Some(lines) => {
                let mine = match (lines, location.lines.is_empty()) {
                    (None, _) => true,
                    (Some(_), true) => work.new.contains(&location.file),
                    (Some(lines), false) => location.lines.iter().any(|line| lines.contains(line)),
                };
                if mine {
                    &mut found.findings
                } else {
                    &mut found.near
                }
            }
        };
        if !list.contains(&item) {
            list.push(item);
        }
    }
}

/// The text of a location in the report: the file, the first line, and the text.
fn item(location: &Location) -> String {
    let text: String = location.text.chars().take(300).collect();
    match location.lines.first() {
        Some(line) => format!("{}:{line}: {text}", location.file),
        None => format!("{}: {text}", location.file),
    }
}

fn one_line(report: &Report) -> String {
    let parts: Vec<String> = report
        .checks
        .iter()
        .map(|check| format!("{} {}", check.check, check.status))
        .collect();
    format!(
        "loopness gate {}: {} ({})",
        report.service,
        report.verdict.to_uppercase(),
        parts.join(", ")
    )
}

/// A part of the report with a list. Plain text items: the text of a tool can have a backtick.
fn list(lines: &mut Vec<String>, title: String, note: &str, items: &[String]) {
    if items.is_empty() {
        return;
    }
    lines.push(String::new());
    lines.push(title);
    lines.push(String::new());
    if !note.is_empty() {
        lines.push(note.to_string());
        lines.push(String::new());
    }
    lines.extend(items.iter().map(|item| format!("- {item}")));
}

fn markdown(report: &Report) -> String {
    let mut lines = vec![
        format!(
            "# Gate: {} — {}",
            report.service,
            report.verdict.to_uppercase()
        ),
        String::new(),
        format!("- Folder: `{}`", report.folder),
        format!(
            "- Base: `{}`. Changed files: {}.",
            report.base,
            report.changed_files.len()
        ),
        format!("- Time: {:.0} seconds.", report.seconds),
        String::new(),
        "| Check | Status | Seconds | Result |".to_string(),
        "|---|---|---|---|".to_string(),
    ];
    for check in &report.checks {
        lines.push(format!(
            "| {} | {} | {:.0} | {} |",
            check.check, check.status, check.seconds, check.summary
        ));
    }
    for check in &report.checks {
        list(
            &mut lines,
            format!("## {}: the findings on the changed lines", check.check),
            "",
            &check.findings,
        );
        list(
            &mut lines,
            format!(
                "## {}: other lines of the changed files (for the reviewer, not red)",
                check.check
            ),
            "A problem here can be an effect of the change, for example an import that is now unused.",
            &check.near,
        );
        list(
            &mut lines,
            format!(
                "## {}: other files (for the reviewer, not red)",
                check.check
            ),
            "A problem here can be an effect of the change, for example a caller of a changed function. An old problem is not a finding of the change.",
            &check.others,
        );
        if !check.table.is_empty() {
            lines.push(String::new());
            lines.push(format!(
                "## {}: the changed functions (for the reviewer, not red)",
                check.check
            ));
            lines.push(String::new());
            lines.push("```text".to_string());
            lines.push(check.table.clone());
            lines.push("```".to_string());
        }
        if !check.tail.is_empty() {
            lines.push(String::new());
            lines.push(format!("## {}: the last lines of the output", check.check));
            lines.push(String::new());
            lines.push("```text".to_string());
            lines.push(check.tail.clone());
            lines.push("```".to_string());
        }
    }
    lines.join("\n") + "\n"
}
