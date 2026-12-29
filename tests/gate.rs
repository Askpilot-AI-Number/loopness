//! The scenarios of `docs/scenarios/gate.md`.

mod common;

use loopness::review::forms::{Place, locations, plain};
use std::fs;
use std::path::Path;
use tempfile::TempDir;

/// A folder with the empty files `files`.
fn folder_with(files: &[&str]) -> TempDir {
    let folder = TempDir::new().unwrap();
    for file in files {
        let path = folder.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "").unwrap();
    }
    folder
}

/// The files and the lines of each location in `output`.
fn read_in(
    output: &str,
    folder: &Path,
    prefix: &str,
    container: bool,
) -> Vec<(String, Vec<usize>)> {
    let place = Place {
        folder,
        prefix,
        container,
    };
    locations(output, &place)
        .into_iter()
        .map(|location| (location.file, location.lines))
        .collect()
}

/// The files and the lines that the gate reads in the fixture `name`, in a folder with `files`.
/// The fixtures come from containers, or from a folder that `/srv/forms` replaces.
fn found(name: &str, files: &[&str]) -> Vec<(String, Vec<usize>)> {
    let text = fs::read_to_string(format!(
        "{}/tests/fixtures/gate/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("the fixture exists");
    let folder = folder_with(files);
    read_in(&text, folder.path(), "", true)
}

fn at(file: &str, lines: &[usize]) -> (String, Vec<usize>) {
    (file.to_string(), lines.to_vec())
}

#[test]
fn sc200_the_forms_of_a_location() {
    let calc = ["src/calc.py"];
    assert_eq!(
        found("ruff-check-concise.txt", &calc),
        [at("src/calc.py", &[1])]
    );
    assert_eq!(found("mypy.txt", &calc), [at("src/calc.py", &[8])]);
    assert_eq!(found("go-vet.txt", &["a.go"]), [at("a.go", &[6])]);
    assert_eq!(found("go-build.txt", &["a.go"]), [at("a.go", &[4])]);

    assert_eq!(
        found("ruff-check-full.txt", &calc),
        [at("src/calc.py", &[1])]
    );
    assert_eq!(
        found("ruff-format-check.txt", &["src/style.py"]),
        [at("src/style.py", &[1])]
    );
    assert_eq!(
        found("cargo-clippy.txt", &["src/lib.rs"]),
        [at("src/lib.rs", &[1]), at("src/lib.rs", &[2])]
    );
    assert_eq!(
        found("cargo-check.txt", &["src/lib.rs"]),
        [at("src/lib.rs", &[2])]
    );

    assert_eq!(found("tsc.txt", &["src/a.ts"]), [at("src/a.ts", &[2])]);
    let java = "src/main/java/forms/One.java";
    assert_eq!(found("mvn-compile.txt", &[java]), [at(java, &[5])]);
    assert_eq!(found("eslint.txt", &["src/a.ts"]), [at("src/a.ts", &[2])]);
    assert_eq!(
        found("cargo-fmt-check.txt", &["src/lib.rs"]),
        [at("src/lib.rs", &[5])]
    );
    // A unified diff: each line that the formatter changes, in each hunk. The file has no
    // location with no line, also when an other line of the output names only the file.
    assert_eq!(
        found("ruff-format-diff.txt", &["style.py"]),
        [at("style.py", &[1, 2, 9, 10])]
    );
    assert_eq!(found("gofmt-diff.txt", &["a.go"]), [at("a.go", &[3, 9])]);
    assert_eq!(
        found(
            "prettier-check.txt",
            &["eslint.config.js", "package.json", "src/b.js"]
        ),
        [
            at("eslint.config.js", &[]),
            at("package.json", &[]),
            at("src/b.js", &[])
        ]
    );
    assert_eq!(found("gofmt-list.txt", &["a.go"]), [at("a.go", &[])]);

    // A `(` in a path, and a word with no form.
    let folder = folder_with(&["app/(auth)/page.tsx", "src/file(1).py", "src/calc.py"]);
    assert_eq!(
        read_in(
            "app/(auth)/page.tsx(2,5): error TS2322: bad\nsrc/file(1).py:3:1: E1 bad\nx(12 y\n",
            folder.path(),
            "",
            false
        ),
        [at("app/(auth)/page.tsx", &[2]), at("src/file(1).py", &[3])]
    );
    // On this computer: an absolute path in the service folder is a location, and an absolute
    // path out of it is not, also when its end is a file of the service.
    let output = format!(
        "{}/src/calc.py:3:1: E1 bad\n/deps/registry/pkg/src/calc.py:400:5: E2 not here\n",
        folder.path().display()
    );
    assert_eq!(
        read_in(&output, folder.path(), "", false),
        [at("src/calc.py", &[3])]
    );
    // In a container, the end of the path is the file of the service.
    assert_eq!(
        read_in(
            "/srv/app/src/calc.py:7:1: E1 bad\n",
            folder.path(),
            "",
            true
        ),
        [at("src/calc.py", &[7])]
    );
    // A service in a subfolder of its repository: a tool can give the path from the root of the
    // repository.
    assert_eq!(
        read_in(
            "crates/foo/src/calc.py:2:5: E1 bad\n",
            folder.path(),
            "crates/foo/",
            false
        ),
        [at("src/calc.py", &[2])]
    );

    // The text of a finding: the line before ` --> path`, and the text after a location. A
    // location after a different word gets the full line.
    let texts: Vec<String> = locations(
        "F401 `os` imported but unused\n --> src/calc.py:1:8\nsrc/calc.py:3: error: bad type\nwarning src/calc.py:5 bad name\n",
        &Place {
            folder: folder.path(),
            prefix: "",
            container: false,
        },
    )
    .into_iter()
    .map(|location| location.text)
    .collect();
    assert_eq!(
        texts,
        [
            "F401 `os` imported but unused",
            "error: bad type",
            "warning src/calc.py:5 bad name"
        ]
    );
    // A version, a URL, a folder and a path that is not a file of the service.
    let nothing = read_in(
        "cargo 1.99.1 (5f94df478 2026-08-27)\nsee https://example.org/src/calc.py:3\nsrc:3: a folder\nnope.py:3: not a file\n12:30:45 a time\n",
        folder.path(),
        "",
        true,
    );
    assert_eq!(nothing, []);
}

#[test]
fn sc322_the_edges_of_the_forms() {
    let folder = folder_with(&["src/calc.py"]);
    let read = |output: &str, container: bool| read_in(output, folder.path(), "", container);
    // An escape with no `[`, `(` or `)` after it goes with its next character.
    assert_eq!(plain("a\x1b7b\x1b"), "ab");
    // A character set, `ESC ( B` of `tput sgr0` (ncurses 6.0), goes with its 3 characters.
    assert_eq!(plain("a\x1b(Bb"), "ab");
    // A line 0 is not a line.
    assert_eq!(read("src/calc.py:0:1: E902 a file error\n", false), []);
    // A path of a container whose end is no file of the service.
    assert_eq!(read("/app/missing.py:3: an error", true), []);
    // A path line with rows `line:col` below it: a row of an other form ends the rows.
    assert_eq!(
        read("src/calc.py\n3:5 a bad name\nnote:here more text\n", false),
        [at("src/calc.py", &[3])]
    );
    assert_eq!(
        read("src/calc.py\n3:5 a bad name\n4:x more text\n", false),
        [at("src/calc.py", &[3])]
    );
    // `path:line:` with a diff below it: a `+` line with no `-` line before it, a `-` line, and a
    // line of an other form after the diff.
    assert_eq!(
        read(
            "src/calc.py:3:\n+added\n context\n-removed\nmore text\n",
            false
        ),
        [at("src/calc.py", &[3, 4])]
    );
    // 2 `-` lines one after the other give 2 lines.
    assert_eq!(
        read("src/calc.py:3:\n-one\n-two\n", false),
        [at("src/calc.py", &[3, 4])]
    );
    // `path:line:` with no diff below it.
    assert_eq!(
        read("src/calc.py:7:\nplain text\n", false),
        [at("src/calc.py", &[7])]
    );
    // Only `path:line:` at the end of a line starts a diff: not a location with text after it,
    // and not a location with no `:` after it.
    assert_eq!(
        read("src/calc.py:3: a list:\n-one\n-two\n", false),
        [at("src/calc.py", &[3])]
    );
    assert_eq!(
        read(" --> src/calc.py:3:1\n-one\n-two\n", false),
        [at("src/calc.py", &[3])]
    );
    // A unified diff: a hunk with no count, and a hunk that only adds.
    let diff = |hunk: &str| format!("--- a/src/calc.py\n+++ b/src/calc.py\n{hunk}");
    assert_eq!(
        read(&diff("@@ -3 +3 @@\n-old\n+new\n"), false),
        [at("src/calc.py", &[3])]
    );
    assert_eq!(
        read(&diff("@@ -3,0 +3,1 @@\n+added\n"), false),
        [at("src/calc.py", &[3])]
    );
    // A unified diff with 2 hunks gives the line of each hunk.
    assert_eq!(
        read(
            &diff("@@ -3 +3 @@\n-old\n+new\n@@ -9 +9 @@\n-old\n+new\n"),
            false
        ),
        [at("src/calc.py", &[3, 9])]
    );
    // A unified diff with no hunk, or with a hunk header that is not valid: no location.
    assert_eq!(read(&diff("not a hunk\n"), false), []);
    assert_eq!(read(&diff("@@ -x +y @@\n-old\n"), false), []);
    // A line of more than 3 words that ends with a file and has no line: no location.
    assert_eq!(read("the tool did not like src/calc.py", false), []);
}

#[cfg(unix)]
mod unix {
    use crate::common::{Sandbox, UNTIL_GO, WAIT, read, write};
    use loopness::review::crap;
    use std::process::Output;
    use std::time::{Duration, Instant};

    /// The project `shop` with the service `api`: a git repository with 1 commit of `files`, and
    /// the commands `checks` of its profile.
    fn shop(files: &[(&str, &str)], checks: &[(&str, &str)]) -> Sandbox {
        let sandbox = Sandbox::complete();
        // The shell of the tests check prints the coverage report with `cat`, and the coverage
        // commands of the tests copy a report with `cp`.
        sandbox.link("cat");
        sandbox.link("cp");
        sandbox.project("shop", &["api"]);
        commit(&sandbox, "api", files);
        set(&sandbox, "api", checks);
        sandbox
    }

    fn commit(sandbox: &Sandbox, service: &str, files: &[(&str, &str)]) {
        let folder = format!("work/shop/{service}");
        if !sandbox.path(&format!("{folder}/.git")).exists() {
            sandbox.git(&folder, &["init", "--quiet"]);
        }
        for (path, text) in files {
            write(&sandbox.path(&format!("{folder}/{path}")), text);
        }
        sandbox.git(&folder, &["add", "-A"]);
        sandbox.git(&folder, &["commit", "--quiet", "-m", "a change"]);
    }

    fn set(sandbox: &Sandbox, service: &str, checks: &[(&str, &str)]) {
        for (check, command) in checks {
            let output = loopness::process::output(
                sandbox
                    .command(env!("CARGO_BIN_EXE_loopness"))
                    .current_dir(sandbox.path("work/shop"))
                    .args(["service", "set", service, &format!("--{check}"), command]),
            )
            .unwrap();
            assert!(output.status.success(), "{output:?}");
        }
    }

    /// Change the file `path` of `api`, with no commit.
    fn change(sandbox: &Sandbox, path: &str, text: &str) {
        write(&sandbox.path(&format!("work/shop/api/{path}")), text);
    }

    fn gate(sandbox: &Sandbox, args: &[&str]) -> (i32, String, String) {
        gate_with(sandbox, &[], args)
    }

    fn gate_with(sandbox: &Sandbox, env: &[(&str, &str)], args: &[&str]) -> (i32, String, String) {
        let mut command = sandbox.command(env!("CARGO_BIN_EXE_loopness"));
        command
            .current_dir(sandbox.path("work/shop"))
            .env("LOOPNESS_AGENT", "codereview-api")
            .arg("gate")
            .args(args);
        for (key, value) in env {
            command.env(key, value);
        }
        let output: Output = loopness::process::output(&mut command).unwrap();
        (
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    }

    /// The text of a part `## <title>` of the report, up to the next part.
    fn part<'a>(report: &'a str, title: &str) -> &'a str {
        report
            .split(&format!("## {title}"))
            .nth(1)
            .map_or("", |rest| rest.split("\n## ").next().unwrap_or(""))
    }

    const FILES: [(&str, &str); 2] = [("old.py", "a\nb\n"), ("calc.py", "1\n2\n3\n")];

    #[test]
    fn sc198_a_green_gate() {
        let sandbox = shop(
            &FILES,
            &[
                ("lint", "printf 'old.py:2:1: E1 old problem\\n'; exit 1"),
                ("tests", "echo '5 passed'"),
            ],
        );
        change(&sandbox, "calc.py", "1\n2\nthree\n");

        let (code, report, error) = gate(&sandbox, &["api"]);

        assert_eq!(code, 0, "{report}{error}");
        assert!(report.starts_with("# Gate: api — GREEN"), "{report}");
        assert!(
            report.contains(
                "| lint | pass | 0 | 0 on the changed lines, 0 on other lines of the changed files, 1 in other files |"
            ),
            "{report}"
        );
        assert!(
            report.contains("| tests | pass | 0 | 5 passed |"),
            "{report}"
        );
        let other = part(&report, "lint: other files");
        assert!(other.contains("- old.py:2: E1 old problem"), "{report}");
    }

    #[test]
    fn sc199_a_problem_on_a_changed_line() {
        let sandbox = shop(
            &[
                ("old.py", "a\nb\n"),
                ("calc.py", "1\n2\n3\n"),
                ("notes.txt", "a\nb\nc\nd\ne\n"),
            ],
            &[(
                "lint",
                "printf 'calc.py:3:1: E1 new problem\\ncalc.py:1:1: E2 near problem\\npkg/old.py:2:1: E3 moved problem\\nnotes.txt:5:1: E4 line five\\n'; exit 1",
            )],
        );
        change(&sandbox, "calc.py", "1\n2\nthree\n");
        std::fs::create_dir_all(sandbox.path("work/shop/api/pkg")).unwrap();
        sandbox.git("work/shop/api", &["mv", "old.py", "pkg/old.py"]);
        change(&sandbox, "notes.txt", "++ counter\nb\nc\nd\nE\n");

        let (code, report, _) = gate(&sandbox, &["api"]);

        assert_eq!(code, 3, "{report}");
        assert!(report.starts_with("# Gate: api — RED"), "{report}");
        let findings = part(&report, "lint: the findings on the changed lines");
        assert!(findings.contains("- calc.py:3: E1 new problem"), "{report}");
        assert!(findings.contains("- notes.txt:5: E4 line five"), "{report}");
        assert!(!findings.contains("E2"), "{report}");
        assert!(!findings.contains("E3"), "{report}");
        let near = part(&report, "lint: other lines of the changed files");
        assert!(near.contains("- calc.py:1: E2 near problem"), "{report}");
        // The list for the reviewer has its note before the items.
        assert!(
            near.contains("\n\nA problem here can be an effect of the change, for example an import that is now unused.\n\n- calc.py:1"),
            "{report}"
        );
    }

    #[test]
    fn sc201_a_file_with_no_line() {
        let sandbox = shop(
            &FILES,
            &[(
                "format",
                "printf '[warn] calc.py\\n[warn] new.py\\n'; exit 1",
            )],
        );
        change(&sandbox, "calc.py", "1\n2\nthree\n");
        change(&sandbox, "new.py", "x\n");

        let (code, report, _) = gate(&sandbox, &["api"]);

        assert_eq!(code, 3, "{report}");
        let findings = part(&report, "format: the findings on the changed lines");
        assert!(findings.contains("- new.py: [warn] new.py"), "{report}");
        assert!(!findings.contains("calc.py"), "{report}");
        let near = part(&report, "format: other lines of the changed files");
        assert!(near.contains("- calc.py: [warn] calc.py"), "{report}");
    }

    #[test]
    fn sc202_the_tests_fail() {
        let sandbox = shop(
            &FILES,
            &[(
                "tests",
                "i=0; while [ $i -lt 50 ]; do echo \"line $i\"; i=$((i+1)); done; echo '1 failed, 4 passed'; exit 1",
            )],
        );
        change(&sandbox, "calc.py", "1\n2\nthree\n");

        let (code, report, _) = gate(&sandbox, &["api"]);

        assert_eq!(code, 3, "{report}");
        assert!(
            report.contains("| tests | fail | 0 | 1 failed, 4 passed |"),
            "{report}"
        );
        let output = part(&report, "tests: the last lines of the output");
        assert!(output.contains("line 11\n"), "{report}");
        assert!(!output.contains("line 10\n"), "{report}");
        assert!(output.contains("1 failed, 4 passed"), "{report}");
    }

    #[test]
    fn sc203_an_incomplete_gate() {
        let sandbox = shop(
            &FILES,
            &[
                ("types", "echo 'internal error'; exit 2"),
                ("lint", "nosuchtool ."),
                ("tests", "sleep 30 & echo $! > ../sleep.pid; wait"),
            ],
        );
        sandbox.link("sleep");
        change(&sandbox, "calc.py", "1\n2\nthree\n");

        let (code, report, _) = gate(&sandbox, &["api", "--only", "lint,types"]);

        assert_eq!(code, 4, "{report}");
        assert!(report.starts_with("# Gate: api — INCOMPLETE"), "{report}");
        assert!(report.contains("| types | error |"), "{report}");
        assert!(report.contains("| lint | missing |"), "{report}");
        // A signal stops the tool: it has no exit code.
        set(&sandbox, "api", &[("types", "kill -9 $$")]);
        let (code, report, _) = gate(&sandbox, &["api", "--only", "types"]);
        assert_eq!(code, 4, "{report}");
        assert!(
            report.contains("| types | error | 0 | the tool stopped with exit -1, and its output names no file of the service |"),
            "{report}"
        );
        let start = Instant::now();
        let (code, report, _) = gate_with(
            &sandbox,
            &[("LOOPNESS_GATE_TIMEOUT", "1")],
            &["api", "--only", "tests"],
        );
        assert!(start.elapsed() < Duration::from_secs(10));
        assert_eq!(code, 4, "{report}");
        assert!(report.contains("| tests | error |"), "{report}");
        let pid = read(&sandbox.path("work/shop/sleep.pid"));
        // Right after the KILL, the process can still be there for a short time: a KILL that the
        // system has not done yet, or a zombie until its new parent reaps it. `kill -0` finds a
        // zombie too (CI failed 1 time, 2026-12-13). So wait for the end, and a zombie is stopped.
        sandbox.link("ps");
        let stopped = || {
            let alive = loopness::process::status(
                sandbox
                    .command(sandbox.path("bin/sh"))
                    .args(["-c", &format!("kill -0 {} 2>/dev/null", pid.trim())]),
            )
            .unwrap()
            .success();
            let state = loopness::process::output(sandbox.command(sandbox.path("bin/ps")).args([
                "-o",
                "stat=",
                "-p",
                pid.trim(),
            ]))
            .unwrap();
            !alive
                || String::from_utf8_lossy(&state.stdout)
                    .trim()
                    .starts_with('Z')
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        while !stopped() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(stopped(), "the sleep of the tests still runs");

        // Exit 127 after the output of a tool: a step of the tests is not there.
        set(
            &sandbox,
            "api",
            &[("tests", "echo 'test_calc.py F....'; ./scripts/missing.sh")],
        );
        let (code, report, _) = gate(&sandbox, &["api", "--only", "tests"]);
        assert_eq!(code, 3, "{report}");
        assert!(report.contains("| tests | fail |"), "{report}");
        // A process that keeps the output open after the end of the check: in the group of the
        // check, and in a group of its own. The gate reads the output of the 2 seconds after the
        // end: the process of its own group prints `6 passed` after 0.5 seconds. The check waits for
        // that group: at its end, the gate stops each process that is still in the group of the
        // check (CI failed 1 time, 2026-12-18).
        sandbox.link("perl");
        for (command, summary) in [
            ("(sleep 8 &); echo '5 passed'", "5 passed"),
            (
                "perl -e 'setpgrp(0,0); mkdir \"../own-group\"; exec @ARGV' sh -c 'sleep 0.5; echo 6 passed; sleep 8' & \
                 until [ -d ../own-group ]; do sleep 0.05; done; echo '5 passed'",
                "6 passed",
            ),
        ] {
            set(&sandbox, "api", &[("tests", command)]);
            let start = Instant::now();
            let (code, report, _) = gate(&sandbox, &["api", "--only", "tests"]);
            assert!(start.elapsed() < Duration::from_secs(6), "{command}");
            assert_eq!(code, 0, "{report}");
            assert!(report.contains(&format!(" | {summary} |")), "{report}");
        }
    }

    #[test]
    fn sc204_skip() {
        let sandbox = shop(
            &FILES,
            &[
                ("lint", "echo lint"),
                ("types", "echo types"),
                ("tests", "echo '2 passed'"),
            ],
        );

        let (code, report, _) = gate(&sandbox, &["api"]);

        assert_eq!(code, 0, "{report}");
        assert!(
            report.contains("| format | skip | 0 | no command in the service profile |"),
            "{report}"
        );
        assert!(
            report.contains("| lint | skip | 0 | no changed file |"),
            "{report}"
        );
        assert!(
            report.contains("| types | skip | 0 | no changed file |"),
            "{report}"
        );
        assert!(
            report.contains("| tests | pass | 0 | 2 passed |"),
            "{report}"
        );
        let (code, report, _) = gate(&sandbox, &["api", "--only", "tests"]);
        assert_eq!(code, 0, "{report}");
        assert!(report.contains("| tests |"), "{report}");
        assert!(!report.contains("| lint |"), "{report}");
        let (code, _, error) = gate(&sandbox, &["api", "--only", "nothing"]);
        assert_eq!(code, 2);
        assert!(error.contains("lint, format, types, tests"), "{error}");
        std::fs::remove_file(sandbox.path("work/shop/api/calc.py")).unwrap();
        let (_, report, _) = gate(&sandbox, &["api"]);
        assert!(report.contains("| lint | pass |"), "{report}");
    }

    #[test]
    fn sc205_the_report_files_and_the_base() {
        let sandbox = shop(
            &FILES,
            &[(
                "lint",
                "sleep 0.3; printf 'calc.py:2:1: E1 problem\\nold.py:1:1: E2 side problem\\n'; exit 1",
            )],
        );
        sandbox.link("sleep");
        commit(&sandbox, "api", &[("calc.py", "1\ntwo\n3\n")]);
        let out = sandbox.path("report");

        let (code, line, error) = gate(
            &sandbox,
            &["api", "--base", "HEAD~1", "--out", out.to_str().unwrap()],
        );

        assert_eq!(code, 3, "{line}{error}");
        assert_eq!(
            line,
            format!(
                "loopness gate api: RED (lint fail, format skip, types skip, tests skip, crap skip). Report: {}\n",
                out.join("gate.md").display()
            )
        );
        assert!(read(&out.join("gate.md")).starts_with("# Gate: api — RED"));
        let data: serde_json::Value = serde_json::from_str(&read(&out.join("gate.json"))).unwrap();
        assert_eq!(data["verdict"], "red");
        assert_eq!(data["changed_files"], serde_json::json!(["calc.py"]));
        assert_eq!(data["checks"].as_array().unwrap().len(), 5);
        // The time of each check in seconds, with 1 decimal: lint runs 0.3 seconds or more.
        let lint = &data["checks"][0];
        assert_eq!(lint["check"], "lint");
        let seconds = lint["seconds"].to_string();
        assert!(
            lint["seconds"].as_f64().is_some_and(|time| time >= 0.3)
                && seconds
                    .split('.')
                    .nth(1)
                    .is_some_and(|digits| digits.len() == 1),
            "{lint}"
        );
        let (code, text, _) = gate(&sandbox, &["api", "--base", "HEAD~1", "--json"]);
        assert_eq!(code, 3);
        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
        for key in ["verdict", "changed_files", "base", "folder"] {
            assert_eq!(json[key], data[key], "{key}");
        }
        for (check, from_file) in json["checks"]
            .as_array()
            .unwrap()
            .iter()
            .zip(data["checks"].as_array().unwrap())
        {
            for key in ["check", "status", "summary", "findings", "near", "other"] {
                assert_eq!(check[key], from_file[key], "{key}");
            }
        }
        assert_eq!(
            json["checks"][0]["findings"],
            serde_json::json!(["calc.py:2: E1 problem"])
        );
        let (code, report, _) = gate(&sandbox, &["api"]);
        assert_eq!(code, 0, "{report}");
        // A base branch with its own change: the gate compares with the merge base, so the change
        // of the base branch is not a change of the work.
        let api = "work/shop/api";
        sandbox.git(api, &["switch", "--quiet", "-c", "side", "HEAD~1"]);
        commit(&sandbox, "api", &[("old.py", "A\nb\n")]);
        sandbox.git(api, &["switch", "--quiet", "-"]);
        let (code, report, _) = gate(&sandbox, &["api", "--base", "side"]);
        assert_eq!(code, 3, "{report}");
        let findings = part(&report, "lint: the findings on the changed lines");
        assert!(findings.contains("- calc.py:2: E1 problem"), "{report}");
        assert!(!findings.contains("E2"), "{report}");
    }

    #[test]
    fn sc206_the_exec_mode() {
        let sandbox = Sandbox::complete();
        sandbox.project("shop", &["worker"]);
        let config = sandbox.path("work/shop/.loopness/loopness.toml");
        write(
            &config,
            &read(&config).replace(
                "exec = \"host\"",
                "exec = \"docker-exec\"\ncontainer = \"jobs\"",
            ),
        );
        // The fake docker: `inspect` says that the container runs, and `exec jobs CMD` runs CMD.
        sandbox.recorder(
            "docker",
            "if [ \"$1\" = inspect ]; then echo true; exit 0; fi\nshift 2\nexec \"$@\"",
        );
        commit(&sandbox, "worker", &[("calc.py", "1\n2\n")]);
        set(
            &sandbox,
            "worker",
            &[(
                "lint",
                "printf '/srv/app/calc.py:2:1: E1 container problem\\n'; exit 1",
            )],
        );
        write(&sandbox.path("work/shop/worker/calc.py"), "1\ntwo\n");

        let (code, report, error) = gate(&sandbox, &["worker"]);

        assert_eq!(code, 3, "{report}{error}");
        assert!(
            part(&report, "lint: the findings on the changed lines")
                .contains("- calc.py:2: E1 container problem"),
            "{report}"
        );
        let calls = sandbox.calls("docker").join("\n");
        assert!(
            calls.contains("inspect -f {{.State.Running}} jobs"),
            "{calls}"
        );
        assert!(
            calls.contains("exec jobs sh -c { printf '/srv/app/calc.py"),
            "{calls}"
        );
    }

    #[test]
    fn sc324_the_edges_of_the_gate_command() {
        let long = "x".repeat(300);
        let sandbox = shop(
            &[("calc.py", "a\nb")],
            &[(
                "lint",
                &format!(
                    "printf 'calc.py:3:1: E1 twice\\ncalc.py:3:1: E1 twice\\ncalc.py:3:1: {long} A\\ncalc.py:3:1: {long} B\\n'; exit 1"
                ),
            )],
        );
        // A file with no newline at its end gets 2 lines: the diff has a `\ No newline` mark in
        // its hunk. The same finding 2 times shows 1 time.
        change(&sandbox, "calc.py", "a\nb\nc\n");
        let (code, report, _) = gate(&sandbox, &["api"]);
        assert_eq!(code, 3, "{report}");
        let findings = part(&report, "lint: the findings on the changed lines");
        assert_eq!(
            findings.matches("- calc.py:3: E1 twice").count(),
            1,
            "{report}"
        );
        // The report keeps 300 characters of a text: 2 texts that differ after them show 1 time.
        assert_eq!(
            findings.matches(&format!("- calc.py:3: {long}")).count(),
            1,
            "{report}"
        );

        let fails = |args: &[&str], text: &str| {
            let (code, report, error) = gate(&sandbox, args);
            assert_eq!(code, 2, "{report}{error}");
            assert!(error.contains(text), "{error}");
        };
        fails(&["api", "--only", ","], "--only names no check");
        fails(&["api", "--base", "nope"], "`nope` is not a commit");
        // A commit with no history in common with HEAD.
        let output = loopness::process::output(
            sandbox
                .command(sandbox.path("bin/git"))
                .current_dir(sandbox.path("work/shop/api"))
                .args(["commit-tree", "HEAD^{tree}", "-m", "other"]),
        )
        .unwrap();
        let other = String::from_utf8_lossy(&output.stdout).trim().to_string();
        fails(
            &["api", "--base", &other],
            &format!("git merge-base {other} HEAD failed"),
        );
        // A report folder that Loopness cannot make or write.
        write(&sandbox.path("file"), "");
        let out = |path: &str| sandbox.path(path).display().to_string();
        fails(
            &["api", "--out", &out("file/report")],
            "cannot make the folder",
        );
        std::fs::create_dir_all(sandbox.path("report/gate.md")).unwrap();
        fails(&["api", "--out", &out("report")], "gate.md");
        std::fs::remove_dir(sandbox.path("report/gate.md")).unwrap();
        std::fs::create_dir_all(sandbox.path("report/gate.json")).unwrap();
        fails(&["api", "--out", &out("report")], "gate.json");
        // The shell of the checks is not on the PATH.
        std::fs::remove_file(sandbox.path("bin/sh")).unwrap();
        fails(&["api"], "cannot start `sh`");
        sandbox.link("sh");
    }

    #[test]
    fn sc607_the_report_of_the_gate() {
        let sandbox = shop(&[("calc.py", "a\n")], &[("lint", "echo ok")]);
        change(&sandbox, "calc.py", "b\n");
        let report = sandbox.path("report");
        std::fs::create_dir_all(&report).unwrap();
        let targets = ["gate.md", "gate.json"].map(|name| {
            let target = sandbox.path(&format!("outside/{name}"));
            write(&target, "a text of a person\n");
            std::os::unix::fs::symlink(&target, report.join(name)).unwrap();
            target
        });

        let (code, _, error) = gate(&sandbox, &["api", "--out", &report.display().to_string()]);

        assert_eq!(code, 0, "{error}");
        for target in targets {
            assert_eq!(read(&target), "a text of a person\n");
        }
        assert!(read(&report.join("gate.md")).contains("lint"));
        let data: serde_json::Value =
            serde_json::from_str(&read(&report.join("gate.json"))).unwrap();
        assert_eq!(data["verdict"], "green");
    }

    /// The folder of the report is relative to the folder of codereview, as `lead.md` gives it.
    #[test]
    fn sc607_a_relative_report_folder() {
        let sandbox = shop(&[("calc.py", "a\n")], &[("lint", "echo ok")]);
        change(&sandbox, "calc.py", "b\n");
        let codereview = sandbox.path("work/shop/.loopness/codereview");
        let target = sandbox.path("outside/notes.txt");
        write(&target, "a text of a person\n");
        for out in [
            "tasks/r1/gate-api",
            "../codereview/tasks/r2/gate-api",
            "../../report",
        ] {
            let folder = codereview.join(out);
            std::fs::create_dir_all(&folder).unwrap();
            for name in ["gate.md", "gate.json"] {
                std::os::unix::fs::symlink(&target, folder.join(name)).unwrap();
            }

            let output = sandbox.loopness_as(
                "work/shop/.loopness/codereview",
                "codereview-api",
                &["gate", "api", "--out", out],
            );

            assert!(output.status.success(), "{output:?}");
            assert!(read(&folder.join("gate.md")).contains("lint"));
        }

        assert_eq!(read(&target), "a text of a person\n");
        let log = std::fs::read_to_string(sandbox.path("work/shop/.loopness/state/loop.log"));
        let log = log.unwrap_or_default();
        for name in ["gate.md", "gate.json"] {
            for review in ["r1", "r2"] {
                let line = format!(
                    "removed a symbolic link: `.loopness/codereview/tasks/{review}/gate-api/{name}` is a file of loopness"
                );
                assert_eq!(log.matches(&line).count(), 1, "{line}\n{log}");
            }
        }
        // The report outside `.loopness` has no line.
        assert_eq!(log.matches("removed a symbolic link").count(), 4, "{log}");
    }

    #[test]
    fn sc325_the_crap_check_with_no_row() {
        let sandbox = covered();
        let folder = sandbox.path("work/shop/api");
        write(&sandbox.path("work/shop/report.xml"), &cobertura(&folder));
        // A change with no file that has complexity rules: `crap` is `skip`.
        change(&sandbox, "notes.md", "a note\n");
        let (code, report, error) = gate(&sandbox, &["api"]);
        assert_eq!(code, 0, "{report}{error}");
        assert!(
            report.contains("| crap | skip | 0 | no changed file with complexity rules |"),
            "{report}"
        );
        // A changed file with no function: `crap` passes with no table.
        change(&sandbox, "calc.py", "X = 1\n");
        let (code, report, error) = gate(&sandbox, &["api"]);
        assert_eq!(code, 0, "{report}{error}");
        assert!(report.contains("| crap | pass |"), "{report}");
        assert!(
            !report.contains("## crap: the changed functions"),
            "{report}"
        );
    }

    #[test]
    fn sc207_the_gate_cannot_run() {
        let sandbox = Sandbox::complete();
        sandbox.project("shop", &["api", "docs", "worker"]);
        let config = sandbox.path("work/shop/.loopness/loopness.toml");
        let text = read(&config);
        let at = text.find("name = \"worker\"").unwrap();
        let (head, tail) = text.split_at(at);
        write(
            &config,
            &format!(
                "{head}{}",
                tail.replace(
                    "exec = \"host\"",
                    "exec = \"docker-exec\"\ncontainer = \"jobs\""
                )
            ),
        );
        sandbox.recorder("docker", "echo false");
        commit(&sandbox, "api", &[("calc.py", "1\n")]);
        commit(&sandbox, "worker", &[("calc.py", "1\n")]);

        let (code, _, error) = gate(&sandbox, &["nothing"]);
        assert_eq!(code, 2);
        assert!(error.contains("The services: api, docs, worker"), "{error}");
        let (code, _, error) = gate(&sandbox, &["docs"]);
        assert_eq!(code, 2);
        assert!(
            error.contains("shop/docs is not in a git repository"),
            "{error}"
        );
        let (code, _, error) = gate(&sandbox, &["worker"]);
        assert_eq!(code, 2);
        assert!(
            error.contains("the container `jobs` of `worker` does not run"),
            "{error}"
        );
    }

    #[test]
    fn sc279_a_sandbox_blocks_docker() {
        let sandbox = Sandbox::complete();
        sandbox.project("shop", &["worker"]);
        let config = sandbox.path("work/shop/.loopness/loopness.toml");
        write(
            &config,
            &read(&config).replace(
                "exec = \"host\"",
                "exec = \"docker-exec\"\ncontainer = \"jobs\"",
            ),
        );
        sandbox.recorder(
            "docker",
            "echo 'permission denied while trying to connect to the docker API at unix:///srv/docker.sock' >&2; exit 1",
        );
        commit(&sandbox, "worker", &[("calc.py", "1\n")]);

        let (code, _, error) = gate(&sandbox, &["worker"]);

        assert_eq!(code, 2, "{error}");
        assert!(
            error.contains(
                "permission denied while trying to connect to the docker API at unix:///srv/docker.sock"
            ),
            "{error}"
        );
        assert!(!error.contains("does not run"), "{error}");

        sandbox.recorder("docker", "echo 'Error: no such object: jobs' >&2; exit 1");
        let (code, _, error) = gate(&sandbox, &["worker"]);
        assert_eq!(code, 2, "{error}");
        assert!(
            error.contains("the container `jobs` of `worker` does not run"),
            "{error}"
        );
    }

    /// A Cobertura report of `calc.py` in the service folder `folder`: lines 1 to 6 ran with each
    /// branch, and lines 9 to 18 did not run.
    fn cobertura(folder: &std::path::Path) -> String {
        let mut lines = String::new();
        for number in [1, 3, 5, 6, 9] {
            lines.push_str(&format!("<line number=\"{number}\" hits=\"1\"/>\n"));
        }
        for number in [2, 4] {
            lines.push_str(&format!(
                "<line number=\"{number}\" hits=\"1\" branch=\"true\" condition-coverage=\"100% (2/2)\"/>\n"
            ));
        }
        for number in [11, 13, 15, 17, 18] {
            lines.push_str(&format!("<line number=\"{number}\" hits=\"0\"/>\n"));
        }
        for number in [10, 12, 14, 16] {
            lines.push_str(&format!(
                "<line number=\"{number}\" hits=\"0\" branch=\"true\" condition-coverage=\"0% (0/2)\"/>\n"
            ));
        }
        format!(
            "<?xml version=\"1.0\" ?>\n<coverage version=\"7.18.0\">\n<sources><source>{}</source></sources>\n<packages><package name=\".\"><classes>\n<class name=\"calc.py\" filename=\"calc.py\"><lines>\n{lines}</lines></class>\n</classes></package></packages>\n</coverage>\n",
            folder.display()
        )
    }

    /// At the base: `grade` (CC 2), `same` (CC 1) and `keep` (CC 3).
    const GRADE: &str = "def grade(score):\n    if score >= 90:\n        return \"A\"\n    return \"B\"\n\n\ndef same(x):\n    return x\n\n\ndef keep(x):\n    if x:\n        return 1\n    if x > 1:\n        return 2\n    return 0\n";

    /// `grade` with 1 more `if` (CC 3), the new function `risky` (CC 6) on lines 9 to 18, `same`
    /// with a changed line and the same CC, and `keep` with 1 `if` less (CC 2). The report has no
    /// line of `same` and `keep`.
    const CHANGED: &str = "def grade(score):\n    if score >= 90:\n        return \"A\"\n    if score >= 80:\n        return \"B\"\n    return \"C\"\n\n\ndef risky(a, b, c):\n    if a:\n        return 1\n    if b:\n        return 2\n    if c and a:\n        return 3\n    while c:\n        c -= 1\n    return 0\n\n\ndef same(x):\n    return x + 1\n\n\ndef keep(x):\n    if x:\n        return 1\n    y = x + 1\n    return y\n";

    /// The getter (CC 2) and the setter (CC 1) of a property: 2 functions with the name
    /// `Shape.size`.
    const SHAPE: &str = "class Shape:\n    @property\n    def size(self):\n        if self.full:\n            return 2\n        return 1\n\n    @size.setter\n    def size(self, value):\n        self.value = value\n";

    /// The service `api` with `calc.py`, a `coverage` command that copies `work/shop/report.xml`
    /// to `coverage.xml`, and a `tests` command that fails: so a pass shows that the gate ran the
    /// `coverage` command. git does not ignore `coverage.xml`.
    fn covered() -> Sandbox {
        shop(
            &[("calc.py", GRADE)],
            &[
                ("tests", "echo 'the tests command ran'; exit 1"),
                (
                    "coverage",
                    "cp ../report.xml coverage.xml && echo 'coverage: 3 passed'",
                ),
                ("coverage-report", "coverage.xml"),
            ],
        )
    }

    #[test]
    fn sc257_the_crap_check_of_the_gate() {
        let sandbox = covered();
        let folder = sandbox.path("work/shop/api");
        write(&sandbox.path("work/shop/report.xml"), &cobertura(&folder));
        change(&sandbox, "calc.py", CHANGED);
        let out = sandbox.path("report");

        let (code, line, error) = gate(&sandbox, &["api", "--out", out.to_str().unwrap()]);

        assert_eq!(code, 0, "{line}{error}");
        let report = read(&out.join("gate.md"));
        assert!(report.starts_with("# Gate: api — GREEN"), "{report}");
        assert!(
            report.contains("| tests | pass | 0 | coverage: 3 passed |"),
            "{report}"
        );
        let summary = "4 changed functions. Above 10: 1. No coverage data: 2. CC above 10 and new or increased: 0.";
        assert!(
            report.contains(&format!("| crap | pass | 0 | {summary} |")),
            "{report}"
        );
        let table = part(
            &report,
            "crap: the changed functions (for the reviewer, not red)",
        );
        assert!(
            table.contains(&format!(
                "   CRAP   CC  ΔCC    COV%  LOCATION  NAME\n   42.0!   6  new     0.0  calc.py:9  risky\n    3.0    3   +1   100.0  calc.py:1  grade\n    n/a    2   -1     n/a  calc.py:25  keep  (no coverage lines)\n    n/a    1    0     n/a  calc.py:21  same  (no coverage lines)\n{summary}\n"
            )),
            "{report}"
        );
        let data: serde_json::Value = serde_json::from_str(&read(&out.join("gate.json"))).unwrap();
        assert_eq!(data["checks"][4]["check"], "crap");
        assert_eq!(
            data["checks"][4]["rows"][0],
            serde_json::json!({"file": "calc.py", "line": 9, "name": "risky", "cc": 6, "cc_base": null, "cov": 0.0, "crap": 42.0})
        );
        assert_eq!(
            data["checks"][4]["rows"][1],
            serde_json::json!({"file": "calc.py", "line": 1, "name": "grade", "cc": 3, "cc_base": 2, "cov": 100.0, "crap": 3.0})
        );
        // The report of the gate is not a change: git does not ignore it, and the next gate does
        // not count it.
        assert!(folder.join("coverage.xml").is_file());
        let (code, text, _) = gate(&sandbox, &["api", "--json"]);
        assert_eq!(code, 0, "{text}");
        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(json["changed_files"], serde_json::json!(["calc.py"]));

        // 2 functions with the same name: the getter and the setter of a property. The setter
        // gets 1 more `if`, and its ΔCC comes from the setter at the base, not from the getter.
        commit(&sandbox, "api", &[("shape.py", SHAPE)]);
        change(
            &sandbox,
            "shape.py",
            &SHAPE.replace(
                "        self.value = value\n",
                "        if value:\n            self.value = value\n",
            ),
        );
        write(
            &sandbox.path("work/shop/report.xml"),
            &format!(
                "<?xml version=\"1.0\" ?>\n<coverage>\n<sources><source>{}</source></sources>\n<packages><package name=\".\"><classes>\n<class name=\"shape.py\" filename=\"shape.py\"><lines>\n<line number=\"10\" hits=\"1\"/>\n<line number=\"11\" hits=\"1\"/>\n</lines></class>\n</classes></package></packages>\n</coverage>\n",
                folder.display()
            ),
        );
        let (code, report, _) = gate(&sandbox, &["api"]);
        assert_eq!(code, 0, "{report}");
        assert!(
            report.contains("    2.0    2   +1   100.0  shape.py:9  Shape.size\n"),
            "{report}"
        );
    }

    #[test]
    fn sc258_the_files_of_the_table() {
        let sandbox = shop(
            &[
                ("app/calc.py", "def first():\n    return 1\n"),
                (
                    "app/tests/test_calc.py",
                    "def test_first():\n    assert True\n",
                ),
                ("scripts/tool.py", "def tool():\n    return 1\n"),
                // A file with the same name as `app/calc.py`: the `<source>` of the report
                // selects the file.
                ("scripts/calc.py", "def other():\n    return 1\n"),
                (".gitignore", "coverage.xml\n"),
            ],
            &[
                (
                    "coverage",
                    "cp ../report.xml coverage.xml && echo 'coverage: 1 passed'",
                ),
                ("coverage-report", "coverage.xml"),
            ],
        );
        // coverage.py 7.18.0 with `--cov=app`: the `<source>` is the folder `app`, and the file
        // name is from there.
        let report = format!(
            "<?xml version=\"1.0\" ?>\n<coverage><sources><source>{}/app</source></sources><packages><package name=\".\"><classes>\n<class name=\"calc.py\" filename=\"calc.py\"><lines>\n<line number=\"2\" hits=\"1\"/>\n<line number=\"5\" hits=\"0\"/>\n</lines></class>\n</classes></package></packages></coverage>\n",
            sandbox.path("work/shop/api").display()
        );
        write(&sandbox.path("work/shop/report.xml"), &report);
        change(
            &sandbox,
            "app/calc.py",
            "def first():\n    return 1\n\ndef second():\n    return 2\n",
        );
        change(
            &sandbox,
            "app/tests/test_calc.py",
            "def test_first():\n    assert 1\n",
        );
        change(&sandbox, "scripts/tool.py", "def tool():\n    return 2\n");
        change(&sandbox, "app/extra.py", "def extra():\n    return 3\n");
        // A migration of Django is not a test, and the report does not list it.
        change(
            &sandbox,
            "app/migrations/0002_data.py",
            "def forwards():\n    return 1\n",
        );
        // 55 new functions that the report does not list: the table has the 50 highest rows.
        let many: String = (0..55)
            .map(|index| format!("def f{index}():\n    return {index}\n\n\n"))
            .collect();
        change(&sandbox, "app/many.py", &many);

        let (code, report, error) = gate(&sandbox, &["api"]);

        assert_eq!(code, 0, "{report}{error}");
        let table = part(
            &report,
            "crap: the changed functions (for the reviewer, not red)",
        );
        assert!(
            table.contains("    2.0    1  new     0.0  app/calc.py:4  second\n"),
            "{report}"
        );
        assert!(
            table.contains(
                "    n/a    1  new     n/a  app/extra.py:1  extra  (not in the coverage report)\n"
            ),
            "{report}"
        );
        assert!(!table.contains("app/calc.py:1"), "{report}");
        assert!(!table.contains("test_calc.py"), "{report}");
        assert!(!table.contains("tool.py"), "{report}");
        assert!(!table.contains("migrations"), "{report}");
        let rows = table.lines().filter(|line| line.contains(".py:")).count();
        assert_eq!(rows, 50, "{report}");
        assert!(
            table.contains("app/many.py:189  f47  (not in the coverage report)\n7 more rows are not in the table.\n"),
            "{report}"
        );
        assert!(
            table.contains("57 changed functions. Above 10: 0. No coverage data: 56."),
            "{report}"
        );
        // A table of exactly 50 rows has no line of more rows.
        let rows: Vec<crap::Row> = (0..50)
            .map(|index| crap::Row {
                file: "many.py".to_string(),
                line: index + 1,
                name: format!("f{index}"),
                cc: 1,
                cc_base: None,
                cov: None,
                crap: None,
                note: None,
            })
            .collect();
        let table = crap::table(&rows, 10.0);
        assert!(!table.contains("more rows"), "{table}");
    }

    #[test]
    fn sc259_the_skips_and_the_error_of_crap() {
        // No `coverage_report`: the tests check runs the `tests` command.
        let sandbox = shop(
            &[("calc.py", GRADE)],
            &[("tests", "echo '2 passed'"), ("coverage", "exit 1")],
        );
        change(&sandbox, "calc.py", CHANGED);
        let (code, report, _) = gate(&sandbox, &["api"]);
        assert_eq!(code, 0, "{report}");
        assert!(
            report.contains("| tests | pass | 0 | 2 passed |"),
            "{report}"
        );
        assert!(
            report.contains(
                "| crap | skip | 0 | no `coverage` command or no `coverage_report` in the service profile |"
            ),
            "{report}"
        );
        // With no report, a line of the output like the mark line does not cut the output.
        set(
            &sandbox,
            "api",
            &[(
                "tests",
                "printf 'x\\nloopness-gate: the coverage report\\n3 passed\\n'",
            )],
        );
        let (code, report, _) = gate(&sandbox, &["api"]);
        assert_eq!(code, 0, "{report}");
        assert!(
            report.contains("| tests | pass | 0 | 3 passed |"),
            "{report}"
        );

        // The tests fail.
        let sandbox = covered();
        change(&sandbox, "calc.py", CHANGED);
        set(&sandbox, "api", &[("coverage", "echo '1 failed'; exit 1")]);
        let (code, report, _) = gate(&sandbox, &["api"]);
        assert_eq!(code, 3, "{report}");
        assert!(
            report.contains("| crap | skip | 0 | the tests did not pass |"),
            "{report}"
        );

        // `--only crap`: the tests check does not run.
        let (code, report, _) = gate(&sandbox, &["api", "--only", "crap"]);
        assert_eq!(code, 0, "{report}");
        assert!(
            report.contains("| crap | skip | 0 | the tests check did not run |"),
            "{report}"
        );
        assert!(!report.contains("| tests |"), "{report}");

        // A `cd` in the command does not change the folder of the report.
        sandbox.link("mkdir");
        let folder = sandbox.path("work/shop/api");
        write(&sandbox.path("work/shop/report.xml"), &cobertura(&folder));
        set(
            &sandbox,
            "api",
            &[
                (
                    "coverage",
                    "mkdir -p sub && cd sub && cp ../../report.xml coverage.xml && echo '1 passed'",
                ),
                ("coverage-report", "sub/coverage.xml"),
            ],
        );
        let (code, report, _) = gate(&sandbox, &["api"]);
        assert_eq!(code, 0, "{report}");
        assert!(report.contains("| crap | pass |"), "{report}");

        // A report that names no file of the service.
        write(
            &sandbox.path("work/shop/report.xml"),
            "<?xml version=\"1.0\" ?>\n<coverage><sources><source>/elsewhere</source></sources><packages><package name=\".\"><classes><class name=\"other.py\" filename=\"other.py\"><lines><line number=\"1\" hits=\"1\"/></lines></class></classes></package></packages></coverage>\n",
        );
        let (code, report, _) = gate(&sandbox, &["api"]);
        assert_eq!(code, 4, "{report}");
        assert!(
            report.contains("| crap | error | 0 | the coverage report names no file of the service. Its first path: /elsewhere/other.py |"),
            "{report}"
        );

        // No report file.
        set(
            &sandbox,
            "api",
            &[
                ("coverage", "echo '2 passed'"),
                ("coverage-report", "coverage.xml"),
            ],
        );
        let (code, report, _) = gate(&sandbox, &["api"]);
        assert_eq!(code, 4, "{report}");
        assert!(report.starts_with("# Gate: api — INCOMPLETE"), "{report}");
        assert!(
            report.contains("| crap | error | 0 | the coverage report is not LCOV, Cobertura XML, JaCoCo XML or a Go profile. Its first line: cat: coverage.xml:"),
            "{report}"
        );
    }

    #[test]
    fn sc260_the_limit_and_the_profile() {
        let sandbox = covered();
        let folder = sandbox.path("work/shop/api");
        write(&sandbox.path("work/shop/report.xml"), &cobertura(&folder));
        change(&sandbox, "calc.py", CHANGED);
        let config = sandbox.path("work/shop/.loopness/loopness.toml");
        write(&config, &format!("{}\n[crap]\nlimit = 42\n", read(&config)));

        let (code, report, _) = gate(&sandbox, &["api"]);

        assert_eq!(code, 0, "{report}");
        assert!(
            report.contains("   42.0    6  new     0.0  calc.py:9  risky\n"),
            "{report}"
        );
        assert!(
            report.contains("4 changed functions. Above 42: 0. No coverage data: 2. CC above 42 and new or increased: 0."),
            "{report}"
        );
        let text = read(&config);
        let checks = text.split("[services.checks]").nth(1).unwrap_or("");
        assert!(
            checks.contains("coverage_report = \"coverage.xml\""),
            "{text}"
        );
        let output = loopness::process::output(
            sandbox
                .command(env!("CARGO_BIN_EXE_loopness"))
                .current_dir(sandbox.path("work/shop"))
                .arg("info"),
        )
        .unwrap();
        let info = String::from_utf8_lossy(&output.stdout);
        assert!(info.contains("CRAP limit: 42\n"), "{info}");
        assert!(info.contains("  coverage_report: coverage.xml\n"), "{info}");

        // A CC above the limit counts when the function is new or its CC grew.
        let grew = |cc: i64, cc_base: Option<i64>| {
            let row = crap::Row {
                file: "calc.py".to_string(),
                line: 1,
                name: "f".to_string(),
                cc,
                cc_base,
                cov: Some(100.0),
                crap: Some(cc as f64),
                note: None,
            };
            let summary = crap::summary(&[row], 10.0);
            summary.rsplit(": ").next().unwrap_or_default().to_string()
        };
        assert_eq!(grew(11, None), "1.");
        assert_eq!(grew(10, None), "0.");
        assert_eq!(grew(12, Some(11)), "1.");
        assert_eq!(grew(12, Some(12)), "0.");
    }

    /// Wait until `check` is true.
    fn until(what: &str, check: impl Fn() -> bool) {
        let start = Instant::now();
        while !check() {
            assert!(start.elapsed() < WAIT, "no {what}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The project `shop` with a changed file and the tests command [`UNTIL_GO`].
    fn queue(gate_limit: usize) -> Sandbox {
        let sandbox = shop(&FILES, &[("lint", "echo ok"), ("tests", UNTIL_GO)]);
        sandbox.link("sleep");
        change(&sandbox, "calc.py", "one\n2\n3\n");
        let extra = format!("[reviewers]\ngate_limit = {gate_limit}\n");
        sandbox.add_config("shop", &extra);
        sandbox
    }

    #[test]
    fn sc637_a_gate_that_is_killed() {
        let sandbox = queue(1);
        let start = |go: &str| sandbox.start_gate("work/shop", &[("GO", go)], &["api"]);
        let first = start("first");
        until("the first gate", || sandbox.starts("shop") == 1);
        let mut second = start("second");
        let line = "loopness: gate api: waits for a free place. 1 gate runs on this computer.\n";
        assert_eq!(second.line(), line);
        std::thread::sleep(Duration::from_secs(2));
        assert_eq!(sandbox.starts("shop"), 1);

        first.kill();

        // The test process of the first gate still runs: it does not have the place.
        until("the second gate", || sandbox.starts("shop") == 2);
        assert!(!sandbox.path("work/shop/first").exists());
        write(&sandbox.path("work/shop/second"), "");
        let (code, report, errors) = second.end();
        assert_eq!((code, errors.as_str()), (0, ""), "{report}");
        write(&sandbox.path("work/shop/first"), "");
    }

    #[test]
    fn sc639_a_gate_that_does_not_wait() {
        let sandbox = queue(1);
        sandbox.blog("[reviewers]\ngate_limit = 0\n");
        let first = sandbox.start_gate("work/shop", &[], &["api"]);
        until("the first gate", || sandbox.starts("shop") == 1);

        // No check `tests`, and a service with no tests command.
        let (code, report, errors) = gate(&sandbox, &["api", "--only", "lint"]);
        assert_eq!((code, errors.as_str()), (0, ""), "{report}");
        let config = sandbox.path("work/shop/.loopness/loopness.toml");
        let text = read(&config);
        let no_tests: Vec<&str> = text
            .lines()
            .filter(|l| !l.starts_with("tests = "))
            .collect();
        assert_eq!(no_tests.len() + 1, text.lines().count(), "{text}");
        let no_tests = no_tests.join("\n");
        // The gate runs a `coverage` command only with its `coverage_report`.
        let coverage = "[services.checks]\ncoverage = \"exit 1\"";
        for text in [
            no_tests.clone(),
            no_tests.replace("[services.checks]", coverage),
        ] {
            write(&config, &text);
            let (code, report, errors) = gate(&sandbox, &["api"]);
            assert_eq!((code, errors.as_str()), (0, ""), "{report}");
            assert!(report.contains("| tests | skip |"), "{report}");
        }
        assert_eq!(sandbox.starts("shop"), 1);

        // The limit 0: no wait, but the gate counts.
        let blog = sandbox.start_gate("work/blog", &[], &["db"]);
        until("the gate of blog", || sandbox.starts("blog") == 1);
        write(&config, &text.replace("gate_limit = 1", "gate_limit = 2"));
        let mut third = sandbox.start_gate("work/shop", &[], &["api"]);
        let line = "loopness: gate api: waits for a free place. 2 gates run on this computer.\n";
        assert_eq!(third.line(), line);
        write(&sandbox.path("work/blog/go"), "");
        assert_eq!(blog.end().0, 0);
        until("the third gate", || sandbox.starts("shop") == 2);
        write(&sandbox.path("work/shop/go"), "");
        assert_eq!(third.end().0, 0);
        assert_eq!(first.end().0, 0);
    }

    #[test]
    fn sc641_no_lock_folder() {
        let sandbox = queue(1);
        write(&sandbox.path("work/shop/go"), "");
        // A file in the place of the folder: no user can write in it, and root cannot too.
        write(&sandbox.path("home/.config/loopness/gates"), "");

        let (code, report, errors) = gate(&sandbox, &["api"]);

        assert_eq!(code, 0, "{report}");
        assert_eq!(sandbox.starts("shop"), 1);
        assert_eq!(errors.lines().count(), 1, "{errors}");
        let note = "loopness: gate api: runs with no wait for a free place: ";
        assert!(errors.starts_with(note), "{errors}");
        assert!(errors.contains("gates"), "the cause: {errors}");
    }

    #[test]
    fn sc644_a_process_keeps_the_lock_of_the_queue() {
        let sandbox = queue(1);
        sandbox.blog("[reviewers]\ngate_limit = 0\n");
        write(&sandbox.path("work/shop/go"), "");
        write(&sandbox.path("work/blog/go"), "");
        let folder = sandbox.path("home/.config/loopness/gates");
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("turn.lock");
        let turn = std::fs::File::create(&path).unwrap();
        turn.lock().unwrap();

        // The lock goes also when a gate blocks: then the test fails and does not hang.
        let release = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(8));
            drop(turn);
        });

        let mut gate = sandbox.start_gate("work/shop", &[], &["api"]);
        let blog = sandbox.start_gate("work/blog", &[], &["db"]);

        // No limit: the gate does not need the lock.
        let (code, report, errors) = blog.end();
        assert_eq!((code, errors.as_str()), (0, ""), "{report}");
        assert!(!release.is_finished(), "the gate of blog waited");
        let line = format!(
            "loopness: gate api: waits for a free place. A different process has the lock {}.\n",
            path.display()
        );
        assert_eq!(gate.line(), line);
        assert_eq!(sandbox.starts("shop"), 0);
        release.join().unwrap();
        let (code, report, errors) = gate.end();
        assert_eq!((code, errors.as_str()), (0, ""), "{report}");
        assert_eq!(sandbox.starts("shop"), 1);
    }
}
