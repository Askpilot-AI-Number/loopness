//! The quality bar of loopness (S13a, `docs/quality.md`, `docs/scenarios/quality.md`). Each
//! function of `src/` has 100% line coverage and a CRAP of 10 or less, or it is in
//! `tests/quality.toml`. The check reuses the CRAP code of the gate.

mod common;

use loopness::catalog;
use loopness::review::crap::{self, Change, Row};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

/// The highest CRAP of the bar.
const LIMIT: f64 = 10.0;

/// The list `tests/quality.toml`.
#[derive(Deserialize, Default)]
struct List {
    #[serde(default)]
    exception: Vec<Exception>,
    #[serde(default)]
    debt: Vec<Debt>,
}

/// A function that no test can reach.
#[derive(Deserialize)]
struct Exception {
    function: String,
    #[serde(default)]
    reason: String,
}

/// A function that was under the bar when S13a started, with its CC. Its CC must not get higher.
/// Its coverage is not in the list: the coverage of a function changes with the system, the
/// version of Rust and the timing of the tests.
#[derive(Deserialize)]
struct Debt {
    function: String,
    cc: i64,
}

/// The rows in the order of the files, each with its key: `<file> <name>`, and ` #n` for the n-th
/// function with that name in the file.
fn keyed(rows: &[Row]) -> Vec<(String, &Row)> {
    let mut rows: Vec<&Row> = rows.iter().collect();
    rows.sort_by(|a, b| (&a.file, a.line, &a.name).cmp(&(&b.file, b.line, &b.name)));
    let mut seen: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    rows.into_iter()
        .map(|row| {
            let count = seen.entry((&row.file, &row.name)).or_default();
            *count += 1;
            let key = match *count {
                1 => format!("{} {}", row.file, row.name),
                n => format!("{} {} #{n}", row.file, row.name),
            };
            (key, row)
        })
        .collect()
}

/// The result of the check.
struct Report {
    /// Each problem fails the check.
    problems: Vec<String>,
    /// A listed function that meets the bar. It does not fail the check: in some functions, the
    /// lines that run depend on the timing of a test (`docs/quality.md`).
    notes: Vec<String>,
    summary: String,
}

/// The name of a key with no ` #n`: a new function with the same name earlier in the file changes
/// the number of a key.
fn group(key: &str) -> &str {
    match key.rsplit_once(" #") {
        Some((group, number)) if number.parse::<usize>().is_ok() => group,
        _ => key,
    }
}

/// The debt entries of each name with no ` #n`: their number and their highest CC.
fn debt_groups(list: &List) -> BTreeMap<&str, (usize, i64)> {
    let mut groups = BTreeMap::new();
    for debt in &list.debt {
        let entry = groups.entry(group(&debt.function)).or_insert((0, i64::MIN));
        entry.0 += 1;
        entry.1 = entry.1.max(debt.cc);
    }
    groups
}

/// The check of the rows against the bar and the list. `base`: the list at the start of the
/// branch, when it has one. The debt list must not grow after it.
fn check(rows: &[Row], list: &List, base: Option<&List>) -> Report {
    let exceptions: BTreeSet<&str> = list.exception.iter().map(|e| e.function.as_str()).collect();
    let debts: BTreeMap<&str, &Debt> = list.debt.iter().map(|d| (d.function.as_str(), d)).collect();
    let rows = keyed(rows);
    let (mut problems, mut notes) = (Vec::new(), Vec::new());
    let (mut excepted, mut owed, mut no_lines) = (0, 0, 0);
    for (key, row) in &rows {
        let (Some(cov), Some(crap)) = (row.cov, row.crap) else {
            no_lines += 1;
            continue;
        };
        let numbers = format!(
            "line {}, CC {}, coverage {cov:.1}%, CRAP {crap:.1}",
            row.line, row.cc
        );
        let listed = exceptions.contains(key.as_str()) || debts.contains_key(key.as_str());
        if cov >= 100.0 && crap <= LIMIT {
            if listed {
                notes.push(format!(
                    "\"{key}\" meets the bar now: remove it from the list"
                ));
            }
        } else if exceptions.contains(key.as_str()) {
            excepted += 1;
        } else if let Some(debt) = debts.get(key.as_str()) {
            owed += 1;
            if row.cc > debt.cc {
                problems.push(format!(
                    "\"{key}\" has a higher CC than its debt entry ({}): {numbers}",
                    debt.cc
                ));
            }
        } else {
            problems.push(format!("\"{key}\" is under the bar: {numbers}"));
        }
    }
    for exception in &list.exception {
        if exception.reason.trim().is_empty() {
            problems.push(format!(
                "\"{}\": an exception needs a reason",
                exception.function
            ));
        }
    }
    let keys: BTreeSet<&str> = rows.iter().map(|(key, _)| key.as_str()).collect();
    for function in exceptions.iter().chain(debts.keys()) {
        if !keys.contains(function) {
            problems.push(format!(
                "\"{function}\" names no function: remove it from the list"
            ));
        }
    }
    if let Some(base) = base {
        let before = debt_groups(base);
        for (name, (count, cc)) in debt_groups(list) {
            let (count_before, cc_before) = before.get(name).copied().unwrap_or((0, i64::MIN));
            if count > count_before {
                problems.push(format!(
                    "\"{name}\" has more debt entries than the list of the base: a new function \
                     meets the bar"
                ));
            } else if cc > cc_before {
                problems.push(format!(
                    "\"{name}\" has a higher CC in the debt list than in the list of the base \
                     ({cc_before})"
                ));
            }
        }
        let known: BTreeSet<&str> = base.exception.iter().map(|e| e.function.as_str()).collect();
        for exception in &list.exception {
            if !known.contains(exception.function.as_str()) {
                notes.push(format!(
                    "\"{}\" is a new exception: {}",
                    exception.function, exception.reason
                ));
            }
        }
    }
    let summary = format!(
        "Functions: {}. Exceptions: {excepted}. Debts: {owed}. No coverage line: {no_lines}. \
         Notes: {}. Problems: {}.",
        rows.len(),
        notes.len(),
        problems.len()
    );
    Report {
        problems,
        notes,
        summary,
    }
}

/// A row of the CRAP table, with the CRAP of `cc` and `cov`.
fn row(file: &str, line: usize, name: &str, cc: i64, cov: Option<f64>) -> Row {
    Row {
        file: file.to_string(),
        line,
        name: name.to_string(),
        cc,
        cc_base: None,
        cov,
        crap: cov.map(|cov| crap::score(cc, cov)),
        note: None,
    }
}

fn list(text: &str) -> List {
    toml::from_str(text).expect("a list")
}

#[test]
fn sc291_a_function_under_the_bar() {
    let rows = [
        row("src/a.rs", 1, "ten", 10, Some(100.0)),
        row("src/a.rs", 20, "half", 2, Some(90.0)),
        row("src/a.rs", 40, "eleven", 11, Some(100.0)),
    ];

    let report = check(&rows, &List::default(), None);

    assert_eq!(rows[0].crap, Some(10.0));
    assert_eq!(
        report.problems,
        [
            "\"src/a.rs half\" is under the bar: line 20, CC 2, coverage 90.0%, CRAP 2.0",
            "\"src/a.rs eleven\" is under the bar: line 40, CC 11, coverage 100.0%, CRAP 11.0",
        ]
    );
    assert_eq!(
        report.summary,
        "Functions: 3. Exceptions: 0. Debts: 0. No coverage line: 0. Notes: 0. Problems: 2."
    );
    // 2 functions with the same name in a file: the order of the file, not of the rows.
    let rows = [
        row("src/b.rs", 9, "x.<anonymous>", 1, Some(50.0)),
        row("src/b.rs", 5, "x.<anonymous>", 1, Some(0.0)),
    ];
    assert_eq!(
        check(&rows, &List::default(), None).problems,
        [
            "\"src/b.rs x.<anonymous>\" is under the bar: line 5, CC 1, coverage 0.0%, CRAP 2.0",
            "\"src/b.rs x.<anonymous> #2\" is under the bar: line 9, CC 1, coverage 50.0%, CRAP 1.1",
        ]
    );
}

#[test]
fn sc292_an_exception() {
    let rows = [row("src/a.rs", 3, "attach", 6, Some(0.0))];

    let report = check(
        &rows,
        &list("[[exception]]\nfunction = \"src/a.rs attach\"\nreason = \"a real terminal\"\n"),
        None,
    );

    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert_eq!(
        report.summary,
        "Functions: 1. Exceptions: 1. Debts: 0. No coverage line: 0. Notes: 0. Problems: 0."
    );
    let report = check(
        &rows,
        &list("[[exception]]\nfunction = \"src/a.rs attach\"\nreason = \" \"\n"),
        None,
    );
    assert_eq!(
        report.problems,
        ["\"src/a.rs attach\": an exception needs a reason"]
    );
}

#[test]
fn sc293_the_debt() {
    let debt = list("[[debt]]\nfunction = \"src/a.rs run\"\ncc = 11\n");
    let owed = row("src/a.rs", 7, "run", 11, Some(80.0));

    let report = check(std::slice::from_ref(&owed), &debt, None);

    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert_eq!(
        report.summary,
        "Functions: 1. Exceptions: 0. Debts: 1. No coverage line: 0. Notes: 0. Problems: 0."
    );
    // The coverage of a debt function does not count.
    let less = row("src/a.rs", 7, "run", 11, Some(10.0));
    assert!(check(&[less], &debt, None).problems.is_empty());
    let higher = row("src/a.rs", 7, "run", 12, Some(80.0));
    assert_eq!(
        check(&[higher], &debt, None).problems,
        [
            "\"src/a.rs run\" has a higher CC than its debt entry (11): line 7, CC 12, \
             coverage 80.0%, CRAP 13.2"
        ]
    );
    // A function that meets the bar: a note, also with an exception.
    let good = row("src/a.rs", 7, "run", 3, Some(100.0));
    let exception = list("[[exception]]\nfunction = \"src/a.rs run\"\nreason = \"r\"\n");
    for list in [&debt, &exception] {
        let report = check(std::slice::from_ref(&good), list, None);
        assert!(report.problems.is_empty(), "{:?}", report.problems);
        assert_eq!(
            report.notes,
            ["\"src/a.rs run\" meets the bar now: remove it from the list"]
        );
        assert!(report.summary.ends_with("Notes: 1. Problems: 0."));
    }
    // An entry that names no function.
    let other = row("src/a.rs", 7, "start", 3, Some(100.0));
    for list in [&debt, &exception] {
        assert_eq!(
            check(std::slice::from_ref(&other), list, None).problems,
            ["\"src/a.rs run\" names no function: remove it from the list"]
        );
    }
}

#[test]
fn sc294_a_function_with_no_coverage_line() {
    let rows = [
        row("src/w.rs", 1, "windows_only", 12, None),
        row("src/a.rs", 1, "short", 1, Some(100.0)),
    ];

    let report = check(&rows, &List::default(), None);

    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert_eq!(
        report.summary,
        "Functions: 2. Exceptions: 0. Debts: 0. No coverage line: 1. Notes: 0. Problems: 0."
    );
}

#[test]
fn sc297_the_list_does_not_grow() {
    let base = list(
        "[[debt]]\nfunction = \"src/a.rs run\"\ncc = 11\n\n\
         [[debt]]\nfunction = \"src/a.rs f.<anonymous>\"\ncc = 1\n\n\
         [[debt]]\nfunction = \"src/a.rs f.<anonymous> #2\"\ncc = 2\n",
    );
    // A new closure at the start of `f`: the 2 old closures get the numbers 2 and 3.
    let rows = [
        row("src/a.rs", 1, "run", 11, Some(50.0)),
        row("src/a.rs", 5, "f.<anonymous>", 1, Some(100.0)),
        row("src/a.rs", 6, "f.<anonymous>", 1, Some(0.0)),
        row("src/a.rs", 7, "f.<anonymous>", 2, Some(0.0)),
        row("src/a.rs", 9, "new", 3, Some(0.0)),
    ];
    let moved = "[[debt]]\nfunction = \"src/a.rs run\"\ncc = 11\n\n\
                 [[debt]]\nfunction = \"src/a.rs f.<anonymous> #2\"\ncc = 1\n\n\
                 [[debt]]\nfunction = \"src/a.rs f.<anonymous> #3\"\ncc = 2\n";
    let grown = list(&format!(
        "{moved}\n[[debt]]\nfunction = \"src/a.rs new\"\ncc = 3\n"
    ));

    let report = check(&rows, &grown, Some(&base));

    assert_eq!(
        report.problems,
        [
            "\"src/a.rs new\" has more debt entries than the list of the base: a new function \
             meets the bar"
        ]
    );
    // The first list has no base.
    assert!(check(&rows, &grown, None).problems.is_empty());
    // Other numbers of the same name, and an entry less.
    let report = check(&rows[..4], &list(moved), Some(&base));
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    let mut done = rows[..4].to_vec();
    done[0] = row("src/a.rs", 1, "run", 3, Some(100.0));
    let shorter = list(&moved.replace("[[debt]]\nfunction = \"src/a.rs run\"\ncc = 11\n\n", ""));
    assert!(check(&done, &shorter, Some(&base)).problems.is_empty());
    // A higher CC in the list.
    let mut higher = rows[..4].to_vec();
    higher[0].cc = 12;
    let raised = list(&moved.replace("cc = 11", "cc = 12"));
    assert_eq!(
        check(&higher, &raised, Some(&base)).problems,
        ["\"src/a.rs run\" has a higher CC in the debt list than in the list of the base (11)"]
    );
    // A new exception: a note with its reason.
    let excepted = list(&format!(
        "{moved}\n[[exception]]\nfunction = \"src/a.rs new\"\nreason = \"a real terminal\"\n"
    ));
    let report = check(&rows, &excepted, Some(&base));
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert_eq!(
        report.notes,
        ["\"src/a.rs new\" is a new exception: a real terminal"]
    );
}

/// Run `scripts/coverage-badge.sh` on the report at `path`. The result is the output, the error output
/// and the exit code.
#[cfg(unix)]
fn badge(path: &Path) -> (String, String, Option<i32>) {
    let output = loopness::process::output(
        Command::new("sh")
            .arg(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/scripts/coverage-badge.sh"
            ))
            .arg(path),
    )
    .expect("run the script");
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
        output.status.code(),
    )
}

/// The JSON of the badge for an LCOV report with the files `files`: the covered lines and the lines.
#[cfg(unix)]
fn badge_of(files: &[(u32, u32)]) -> String {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("lcov.info");
    let records: String = files
        .iter()
        .map(|(hit, lines)| {
            format!(
                "SF:src/a.rs\nFNF:9\nFNH:1\nDA:1,0\nBRF:0\nBRH:0\nLF:{lines}\nLH:{hit}\nend_of_record\n"
            )
        })
        .collect();
    common::write(&path, &records);
    let (json, error, code) = badge(&path);
    assert_eq!((error.as_str(), code), ("", Some(0)));
    json
}

#[cfg(unix)]
#[test]
fn sc401_the_data_of_the_coverage_badge() {
    assert_eq!(
        badge_of(&[(600, 600), (396, 400)]),
        "{\"schemaVersion\":1,\"label\":\"coverage\",\"message\":\"99.6%\",\"color\":\"28c840\"}\n"
    );
}

#[cfg(unix)]
#[test]
fn sc402_the_number_is_rounded_down() {
    for (hit, lines, message) in [
        (9_999, 10_000, "99.9%"),
        (10_000, 10_000, "100%"),
        (17_731, 17_791, "99.6%"),
        (90, 100, "90.0%"),
    ] {
        let json = badge_of(&[(hit, lines)]);
        let part = format!("\"message\":\"{message}\"");
        assert!(json.contains(&part), "{part}: {json}");
    }
}

#[cfg(unix)]
#[test]
fn sc403_a_report_with_no_lines() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("lcov.info");

    let (json, error, code) = badge(&path);

    let start = "coverage-badge: ";
    assert_eq!((json.as_str(), code), ("", Some(1)));
    assert_eq!(
        error,
        format!("{start}there is no report {}\n", path.display())
    );
    for text in ["", "SF:src/a.rs\nLF:0\nLH:0\nend_of_record\n"] {
        common::write(&path, text);
        let (json, error, code) = badge(&path);
        assert_eq!((json.as_str(), code), ("", Some(1)), "{text:?}");
        assert_eq!(
            error,
            format!("{start}{} has no line data\n", path.display())
        );
    }
}

/// The CI workflow.
#[cfg(unix)]
const CI: &str = include_str!("../.github/workflows/ci.yml");

/// The lines of the job `id` of the workflow with the text `workflow`.
#[cfg(unix)]
fn job_of<'a>(workflow: &'a str, id: &str) -> Vec<&'a str> {
    workflow
        .lines()
        .skip_while(|line| *line != format!("  {id}:"))
        .skip(1)
        .take_while(|line| line.is_empty() || line.starts_with("   "))
        .collect()
}

/// The lines of the job `id` of the CI workflow.
#[cfg(unix)]
fn ci_job(id: &str) -> Vec<&'static str> {
    job_of(CI, id)
}

/// The commands of the step `name` of the job with the lines `job`.
#[cfg(unix)]
fn commands_of(job: &[&str], name: &str) -> String {
    let step: Vec<&str> = job
        .iter()
        .copied()
        .skip_while(|line| *line != format!("      - name: {name}"))
        .skip(1)
        .take_while(|line| line.starts_with("       "))
        .skip_while(|line| !line.starts_with("        run: "))
        .collect();
    let (first, rest) = step.split_first().expect("the step has commands");
    match first.trim_start_matches("        run: ") {
        "|" => rest.join("\n"),
        command => command.to_string(),
    }
}

/// bash as GitHub starts it for a step.
#[cfg(unix)]
fn step_shell(script: &str) -> Command {
    let mut command = Command::new("bash");
    command
        .args(["--noprofile", "--norc", "-e", "-o", "pipefail", "-c"])
        .arg(script);
    command
}

/// Run the step "The mutants" of the CI job `mutants` as GitHub does. cargo-mutants gives the exit
/// code `code`, and its result files have the lines `lists`: the missed mutants and the timeouts.
/// With no `lists`, it makes no result files. The result is the log and the exit code of the step.
#[cfg(unix)]
fn mutants_step(code: i32, lists: Option<[&str; 2]>) -> (String, Option<i32>) {
    let folder = tempfile::tempdir().unwrap();
    if let Some([missed, timeouts]) = lists {
        common::write(&folder.path().join("mutants.out/missed.txt"), missed);
        common::write(&folder.path().join("mutants.out/timeout.txt"), timeouts);
    }
    let step = commands_of(&ci_job("mutants"), "The mutants").replace("${{ matrix.shard }}", "4");
    // The function takes the place of cargo: no test runs cargo-mutants.
    let script = format!("cargo() {{ return {code}; }}\n{step}\n");
    let output = loopness::process::output(
        step_shell(&script)
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .env("RUNNER_TEMP", folder.path()),
    )
    .expect("run the step");
    let log = [output.stdout, output.stderr].concat();
    (
        String::from_utf8_lossy(&log).into_owned(),
        output.status.code(),
    )
}

/// 3 lines of the result files of cargo-mutants 27.1.0, from the CI run 50726832968.
#[cfg(unix)]
const MUTANTS: [&str; 3] = [
    "src/session/restore.rs:308:63: replace < with <= in Restore<'a>::resume_state",
    "src/session/restore.rs:316:23: replace >= with < in Restore<'a>::resume_state",
    "src/session/restore.rs:316:13: replace || with && in Restore<'a>::resume_state",
];

#[cfg(unix)]
#[test]
fn sc513_missed_mutants_and_a_timeout() {
    let [first, second, timeout] = MUTANTS;

    let (log, code) = mutants_step(
        3,
        Some([&format!("{first}\n{second}\n"), &format!("{timeout}\n")]),
    );

    assert_eq!(code, Some(2), "{log}");
    for line in [
        format!("MISSED {first}\n"),
        format!("MISSED {second}\n"),
        format!("TIMEOUT {timeout}\n"),
    ] {
        assert!(log.contains(&line), "{line}: {log}");
    }
}

#[cfg(unix)]
#[test]
fn sc514_only_timeouts() {
    let timeout = MUTANTS[2];

    let (log, code) = mutants_step(3, Some(["", &format!("{timeout}\n")]));

    assert_eq!(code, Some(0), "{log}");
    assert!(log.contains(&format!("TIMEOUT {timeout}\n")), "{log}");
    assert!(!log.contains("MISSED"), "{log}");
}

#[cfg(unix)]
#[test]
fn sc515_only_missed_mutants_and_no_mutant() {
    let missed = MUTANTS[0];

    let (log, code) = mutants_step(2, Some([&format!("{missed}\n"), ""]));

    assert_eq!(code, Some(2), "{log}");
    assert!(log.contains(&format!("MISSED {missed}\n")), "{log}");
    assert!(!log.contains("TIMEOUT"), "{log}");
    for lists in [Some(["", ""]), None] {
        let (log, code) = mutants_step(0, lists);
        assert_eq!(code, Some(0), "{lists:?}: {log}");
    }
    for error in [1, 4, 5, 6, 70] {
        let (log, code) = mutants_step(error, None);
        assert_eq!(code, Some(error), "{log}");
    }
}

/// No test can run the workflow, so this test reads its text.
#[cfg(unix)]
#[test]
fn sc516_the_tests_fail_with_no_mutant() {
    let mutants = ci_job("mutants");
    let baseline = ci_job("mutants-baseline");

    // GitHub skips a job when a job of its `needs` failed. A status function in its `if`, for
    // example `always()`, turns that off.
    assert!(mutants.contains(&"    needs: mutants-baseline"));
    // A pull request, or a start by hand with mutants.yml.
    let condition = "    if: github.event_name != 'push'";
    for (job, lines) in [("mutants", &mutants), ("mutants-baseline", &baseline)] {
        assert!(lines.contains(&condition), "{job}");
        // The same system and the same tmux.
        assert!(lines.contains(&"    runs-on: ubuntu-latest"), "{job}");
        assert!(
            lines.contains(&"        run: sh scripts/install-tmux.sh"),
            "{job}"
        );
    }
    assert!(baseline.contains(&"        run: cargo test --locked"));
    assert!(
        !baseline
            .iter()
            .any(|line| line.contains("continue-on-error"))
    );
}

/// A git repository with the pull requests of a test. `RUNNER_TEMP` of its steps is its parent folder.
#[cfg(unix)]
struct Merges {
    folder: tempfile::TempDir,
}

#[cfg(unix)]
impl Merges {
    /// `main` has 1 commit: `src/a.rs` and `src/b.rs`, and `scripts/` of loopness when `scripts` is
    /// true.
    fn new(scripts: bool) -> Merges {
        let merges = Merges {
            folder: tempfile::tempdir().unwrap(),
        };
        std::fs::create_dir(merges.path("repo")).unwrap();
        merges.git(&["init", "--quiet", "--initial-branch=main"]);
        common::write(&merges.path("repo/src/a.rs"), "1\n2\n3\n4\n5\n");
        common::write(&merges.path("repo/src/b.rs"), "1\n");
        if scripts {
            merges.add_scripts();
        }
        merges.commit("start");
        merges
    }

    fn path(&self, relative: &str) -> std::path::PathBuf {
        self.folder.path().join(relative)
    }

    fn git(&self, args: &[&str]) -> String {
        let output = self.with_git_config(Command::new("git").args(args));
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    }

    /// Run `command` in the repository, with no git config of the person.
    fn with_git_config(&self, command: &mut Command) -> std::process::Output {
        loopness::process::output(
            command
                .current_dir(self.path("repo"))
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .envs([("GIT_AUTHOR_NAME", "a"), ("GIT_AUTHOR_EMAIL", "a@b.c")])
                .envs([
                    ("GIT_COMMITTER_NAME", "a"),
                    ("GIT_COMMITTER_EMAIL", "a@b.c"),
                ]),
        )
        .expect("run the command")
    }

    fn add_scripts(&self) {
        let status = loopness::process::status(
            Command::new("cp")
                .args(["-R", concat!(env!("CARGO_MANIFEST_DIR"), "/scripts")])
                .arg(self.path("repo/scripts")),
        );
        assert!(status.expect("run cp").success());
    }

    /// Commit all the files. The result is the ID of the commit.
    fn commit(&self, message: &str) -> String {
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--message", message]);
        self.git(&["rev-parse", "HEAD"])
    }

    /// A branch from `main` that writes `text` into `file`.
    fn branch(&self, name: &str, file: &str, text: &str) {
        self.git(&["checkout", "--quiet", "-b", name, "main"]);
        common::write(&self.path("repo").join(file), text);
        self.commit(name);
    }

    /// The test merge commit of the branch `name`: GitHub makes it from `main` and the branch.
    fn test_merge(&self, name: &str) -> String {
        self.git(&["checkout", "--quiet", "--detach", "main"]);
        self.git(&["merge", "--quiet", "--no-ff", "--message", "test", name]);
        self.git(&["rev-parse", "HEAD"])
    }

    /// Merge the pull request of the branch `name` into `main`. The result is the merge commit.
    fn merge(&self, name: &str) -> String {
        self.git(&["checkout", "--quiet", "main"]);
        self.git(&["merge", "--quiet", "--no-ff", "--message", "merge", name]);
        self.git(&["rev-parse", "HEAD"])
    }

    /// Run the step "The changed code" of the job `mutants` for `commit`, after the checkout of
    /// `commit`. `run` is the commit of the workflow run. The result is the diff, the error output
    /// and the exit code.
    fn changed_code(&self, commit: &str, run: &str) -> (String, String, Option<i32>) {
        self.git(&["update-ref", "refs/remotes/origin/main", "main"]);
        self.git(&["checkout", "--quiet", "--detach", commit]);
        let step = commands_of(&ci_job("mutants"), "The changed code")
            // The step before SC570 compared with this branch: the test shows that defect there.
            .replace("${{ github.base_ref }}", "main");
        let (_, error, code) = self.step(&step, commit, run);
        (common::read(&self.path("pr.diff")), error, code)
    }

    /// Run the commands `step` with the text `commit` in `COMMIT`. The result is the output, the
    /// error output and the exit code.
    fn step(&self, step: &str, commit: &str, run: &str) -> (String, String, Option<i32>) {
        let output = self.with_git_config(
            step_shell(step)
                .env("RUNNER_TEMP", self.folder.path())
                .env("GITHUB_SHA", run)
                .env("COMMIT", commit),
        );
        (
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
            output.status.code(),
        )
    }
}

/// The added and the removed lines of a diff, with no file names.
#[cfg(unix)]
fn changed_lines(diff: &str) -> Vec<&str> {
    diff.lines()
        .filter(|line| line.starts_with(['+', '-']))
        .filter(|line| !line.starts_with("+++") && !line.starts_with("---"))
        .collect()
}

#[cfg(unix)]
#[test]
fn sc570_a_merge_before_the_shards_start() {
    let merges = Merges::new(true);
    merges.branch("topic", "src/a.rs", "1\n2\n3\n4\n5\nx\ny\nz\n");
    let commit = merges.test_merge("topic");
    let before = merges.changed_code(&commit, &commit);

    merges.merge("topic");
    let after = merges.changed_code(&commit, &commit);

    assert_eq!(changed_lines(&after.0), ["+x", "+y", "+z"]);
    assert_eq!((after.1.as_str(), after.2), ("", Some(0)));
    assert_eq!(after, before);
}

#[cfg(unix)]
#[test]
fn sc571_more_commits_in_main() {
    let merges = Merges::new(true);
    merges.branch("topic", "src/a.rs", "1\n2\n3\n4\n5\nx\n");
    merges.branch("other", "src/b.rs", "1\nother\n");
    let commit = merges.test_merge("topic");

    merges.merge("other");
    let (diff, error, code) = merges.changed_code(&commit, &commit);

    assert_eq!((error.as_str(), code), ("", Some(0)));
    assert_eq!(changed_lines(&diff), ["+x"]);
    assert!(diff.contains("+++ b/src/a.rs"), "{diff}");
    assert!(!diff.contains("src/b.rs"), "{diff}");
}

#[cfg(unix)]
#[test]
fn sc572_an_empty_diff() {
    let merges = Merges::new(true);
    merges.branch("topic", "src/a.rs", "x\n");
    // A merge commit with the files of its first parent.
    merges.git(&["checkout", "--quiet", "--detach", "main"]);
    let ours = ["merge", "--quiet", "--strategy=ours", "--no-ff"];
    merges.git(&[&ours[..], &["--message", "empty", "topic"]].concat());
    let empty = merges.git(&["rev-parse", "HEAD"]);
    let no_merge = merges.git(&["rev-parse", "topic"]);

    for (commit, cause) in [
        (&empty, "has no change against its first parent"),
        (&no_merge, "is not a merge commit of this repository"),
    ] {
        let (diff, error, code) = merges.changed_code(commit, commit);
        assert_eq!((diff.as_str(), code), ("", Some(1)), "{error}");
        let start = format!("mutants-diff: {commit} {cause}");
        assert!(error.starts_with(&start), "{start}: {error}");
    }

    merges.branch("document", "README.md", "text\n");
    let commit = merges.test_merge("document");
    let (diff, error, code) = merges.changed_code(&commit, &commit);
    assert_eq!((error.as_str(), code), ("", Some(0)));
    assert_eq!(changed_lines(&diff), ["+text"]);
    // cargo-mutants gives 0 and makes no result files for a diff with no mutant.
    let (log, code) = mutants_step(0, None);
    assert_eq!(code, Some(0), "{log}");
}

#[cfg(unix)]
#[test]
fn sc573_the_mutants_of_a_merged_change() {
    let workflow = common::read(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/.github/workflows/mutants.yml"
    )));
    let check = commands_of(&job_of(&workflow, "commit"), "The changed code");
    // The merged change is older than the script.
    let merges = Merges::new(false);
    merges.branch("topic", "src/a.rs", "1\n2\n3\n4\n5\nx\n");
    let commit = merges.merge("topic");
    merges.add_scripts();
    common::write(&merges.path("repo/src/b.rs"), "1\nlater\n");
    let run = merges.commit("later");

    let (_, error, code) = merges.step(&check, &commit, &run);
    assert_eq!((error.as_str(), code), ("", Some(0)));
    let (diff, error, code) = merges.changed_code(&commit, &run);

    assert_eq!((error.as_str(), code), ("", Some(0)));
    assert_eq!(changed_lines(&diff), ["+x"]);
    assert!(diff.contains("+++ b/src/a.rs"), "{diff}");

    // A text that is not a commit ID: an error with no part of the text, and nothing runs.
    merges.git(&["checkout", "--quiet", "main"]);
    let marker = merges.path("marker");
    let command = format!("touch {}", marker.display());
    for text in [
        "",
        "HEAD",
        "main",
        "--output=marker",
        &commit[..39],
        &format!("{commit}0"),
        &commit
            .to_uppercase()
            .replace(|c: char| c.is_ascii_digit(), "A"),
        &format!("{commit}\n{command}"),
        &format!("{commit}; {command}"),
        &format!("$({command})"),
        &format!("`{command}`"),
        &format!("\"; {command}; \""),
    ] {
        let (output, error, code) = merges.step(&check, text, &run);
        assert_eq!((output.as_str(), code), ("", Some(1)), "{text:?}: {error}");
        assert_eq!(
            error, "mutants-diff: COMMIT is not a commit ID: 40 characters 0-9 and a-f\n",
            "{text:?}"
        );
        assert!(!marker.exists(), "{text:?}");
    }
    // A commit ID that the repository does not have.
    let (_, error, code) = merges.step(&check, &"0".repeat(40), &run);
    assert_eq!(code, Some(1));
    assert!(
        error.contains("is not a merge commit of this repository"),
        "{error}"
    );

    // The input is never in a command: GitHub puts the value into the text of a command.
    let inputs = |text: &str| -> Vec<String> {
        text.lines()
            .filter(|line| line.contains("${{") && line.contains("inputs"))
            .map(|line| line.trim().to_string())
            .collect()
    };
    assert_eq!(
        inputs(&workflow),
        [
            "COMMIT: ${{ inputs.commit }}",
            "commit: ${{ inputs.commit }}"
        ]
    );
    assert_eq!(
        inputs(CI),
        [
            "group: ci-${{ github.ref }}-${{ inputs.commit }}",
            "ref: ${{ inputs.commit }}",
            "ref: ${{ inputs.commit }}",
            "COMMIT: ${{ inputs.commit || github.sha }}",
        ]
    );
    // The tests with no mutant and the shards have the code of the commit.
    for id in ["mutants-baseline", "mutants"] {
        assert!(
            ci_job(id).contains(&"          ref: ${{ inputs.commit }}"),
            "{id}"
        );
    }
    // A person starts the workflow. A bad input stops it before the jobs of the CI workflow.
    assert!(workflow.contains("\non:\n  workflow_dispatch:\n    inputs:\n      commit:\n"));
    let call = job_of(&workflow, "mutants");
    assert!(call.contains(&"    needs: commit"));
    assert!(call.contains(&"    uses: ./.github/workflows/ci.yml"));
    // Only read permissions.
    assert!(workflow.contains("\npermissions:\n  contents: read\n"));
    assert!(!workflow.contains("write"), "{workflow}");
}

/// SC295 needs the coverage build of `cargo llvm-cov`: `sh scripts/quality.sh`.
#[cfg(all(coverage, unix))]
mod stopped {
    use super::common::{Sandbox, Terminal, TmuxServer, profile_variable, wait_for, write};
    use loopness::mux::{Mux, PaneId};
    use std::path::Path;
    use std::time::{Duration, Instant};

    /// The coverage files with content in `folder` whose names start with `start`. The runtime
    /// of the coverage can make an empty file when the program starts.
    fn filled(folder: &Path, start: &str) -> Vec<String> {
        std::fs::read_dir(folder)
            .map(|entries| {
                entries
                    .filter_map(|entry| {
                        let entry = entry.ok()?;
                        let name = entry.file_name().into_string().ok()?;
                        let size = entry.metadata().ok()?.len();
                        (name.starts_with(start) && size > 0).then_some(name)
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Wait for a coverage file with content in `folder` whose name starts with `start`.
    fn wait_filled(folder: &Path, start: &str) {
        let time = Instant::now();
        while filled(folder, start).is_empty() {
            assert!(
                time.elapsed() < Duration::from_secs(10),
                "no coverage file {start}* with content"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    #[test]
    fn sc295_a_program_that_tmux_stops_keeps_its_coverage() {
        assert!(profile_variable().is_some(), "a coverage build");
        let sandbox = Sandbox::complete();
        std::fs::create_dir_all(sandbox.path("work")).unwrap();
        sandbox.link("stty");
        let folder = sandbox.path("profiles");
        let server = TmuxServer::new();
        let extra = [format!(
            "LLVM_PROFILE_FILE={}/init-%p.profraw",
            folder.display()
        )];
        let pane = sandbox.terminal_with(&server, "work", &extra, &["init"]);
        wait_for(&server.tmux, &pane, "Project name");
        assert!(filled(&folder, "init-").is_empty());

        server.tmux.kill_server().unwrap();

        wait_filled(&folder, "init-");

        // The program ends with the signal, as in a normal build: tmux gives the number of the
        // signal to a popup (`src/ui/dialog.rs`). The pane stays, so tmux shows how it ended.
        let server = TmuxServer::new();
        let start = [
            "new-session".to_string(),
            "-d".to_string(),
            "-s".to_string(),
            "s".to_string(),
            "-c".to_string(),
            sandbox.path("work").display().to_string(),
            "/usr/bin/env".to_string(),
            "-i".to_string(),
            format!("PATH={}", sandbox.path("bin").display()),
            format!("HOME={}", sandbox.path("home").display()),
            format!("GIT_CONFIG_GLOBAL={}", sandbox.path("gitconfig").display()),
            "GIT_CONFIG_NOSYSTEM=1".to_string(),
            "TERM=xterm".to_string(),
            format!("LLVM_PROFILE_FILE={}/signal-%p.profraw", folder.display()),
            env!("CARGO_BIN_EXE_loopness").to_string(),
            "init".to_string(),
        ];
        server.raw(&start.iter().map(String::as_str).collect::<Vec<_>>());
        server.raw(&["set-option", "-g", "remain-on-exit", "on"]);
        let show = |format: &str| server.raw(&["display", "-p", "-t", "s", format]);
        let pane = PaneId(show("#{pane_id}"));
        wait_for(&server.tmux, &pane, "Project name");
        // `env` replaces itself with loopness, so the process of the pane is loopness.
        let pid = show("#{pane_pid}");

        loopness::process::status(std::process::Command::new("kill").args(["-HUP", &pid])).unwrap();

        let time = Instant::now();
        while show("#{pane_dead}") != "1" {
            assert!(time.elapsed() < Duration::from_secs(10), "loopness runs");
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(
            show("#{pane_dead_status}"),
            "",
            "an exit code, not a signal"
        );
        assert_ne!(show("#{pane_dead_signal}"), "");
        wait_filled(&folder, &format!("signal-{pid}."));

        // `loopness` with a terminal: its process becomes the tmux client.
        let server = TmuxServer::new();
        sandbox.project("shop", &["api"]);
        write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
        let script = format!(
            "cd '{}' && env -i PATH='{}' HOME='{}' GIT_CONFIG_GLOBAL='{}' GIT_CONFIG_NOSYSTEM=1 \
             TERM=xterm-256color LOOPNESS_TMUX_SOCKET={} LOOPNESS_TMUX_CONFIG=/dev/null \
             LOOPNESS_VERSION_CHECK=0 LLVM_PROFILE_FILE='{}/attach-%p.profraw' '{}'; sleep 600",
            sandbox.path("work/shop").display(),
            sandbox.path("bin").display(),
            sandbox.path("home").display(),
            sandbox.path("gitconfig").display(),
            server.name,
            folder.display(),
            env!("CARGO_BIN_EXE_loopness"),
        );
        let _terminal = Terminal::run(&server, &script, 200, 50);
        let client = server.raw(&["list-clients", "-F", "#{client_pid}"]);

        wait_filled(&folder, &format!("attach-{client}."));
    }
}

#[test]
#[ignore = "it needs the coverage report: run sh scripts/quality.sh"]
fn sc296_the_quality_bar_of_loopness() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let report = std::env::var("LOOPNESS_COVERAGE_REPORT")
        .expect("LOOPNESS_COVERAGE_REPORT: run sh scripts/quality.sh");
    let report = std::fs::read_to_string(report).expect("read the coverage report");
    // The files of git, and the new files that git does not ignore.
    let output = loopness::process::output(Command::new("git").arg("-C").arg(root).args([
        "ls-files",
        "--cached",
        "--others",
        "--exclude-standard",
    ]))
    .expect("run git ls-files");
    let files: BTreeSet<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(String::from)
        .collect();
    let changed = files
        .iter()
        .filter(|file| file.starts_with("src/"))
        .map(|file| (file.clone(), None))
        .collect();
    let change = Change {
        folder: root,
        changed: &changed,
        files: &files,
        start: "HEAD",
        prefix: "",
    };
    let rows = crap::rows(&catalog::languages().unwrap(), &change, &report).unwrap();
    let text = std::fs::read_to_string(root.join("tests/quality.toml")).expect("read the list");
    // The list at the start of the branch, from the script. The first list has no base.
    let commit = std::env::var("LOOPNESS_QUALITY_BASE").unwrap_or_default();
    let base = loopness::process::output(
        Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["show", &format!("{commit}:tests/quality.toml")]),
    )
    .ok()
    .filter(|output| !commit.is_empty() && output.status.success())
    .map(|output| list(&String::from_utf8_lossy(&output.stdout)));
    println!(
        "The base of the list: {}",
        match base {
            Some(_) => commit.as_str(),
            None => "none",
        }
    );

    let report = check(&rows, &list(&text), base.as_ref());

    for line in report.notes.iter().chain(&report.problems) {
        println!("{line}");
    }
    println!("{}", report.summary);
    assert!(report.problems.is_empty(), "{}", report.summary);
}
