//! The scenarios of `docs/scenarios/gate.md`.

mod common;

use loopness::review::forms::{Place, locations};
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

    // The text of a finding: the line before ` --> path`, and the text after a location.
    let texts: Vec<String> = locations(
        "F401 `os` imported but unused\n --> src/calc.py:1:8\nsrc/calc.py:3: error: bad type\n",
        &Place {
            folder: folder.path(),
            prefix: "",
            container: false,
        },
    )
    .into_iter()
    .map(|location| location.text)
    .collect();
    assert_eq!(texts, ["F401 `os` imported but unused", "error: bad type"]);
    // A version, a URL, a folder and a path that is not a file of the service.
    let nothing = read_in(
        "cargo 1.99.1 (5f94df478 2026-08-27)\nsee https://example.org/src/calc.py:3\nsrc:3: a folder\nnope.py:3: not a file\n12:30:45 a time\n",
        folder.path(),
        "",
        true,
    );
    assert_eq!(nothing, []);
}

#[cfg(unix)]
mod unix {
    use crate::common::{Sandbox, read, write};
    use std::process::Output;
    use std::time::{Duration, Instant};

    /// The project `shop` with the service `api`: a git repository with 1 commit of `files`, and
    /// the commands `checks` of its profile.
    fn shop(files: &[(&str, &str)], checks: &[(&str, &str)]) -> Sandbox {
        let sandbox = Sandbox::complete();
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
            let output = sandbox
                .command(env!("CARGO_BIN_EXE_loopness"))
                .current_dir(sandbox.path("work/shop"))
                .args(["service", "set", service, &format!("--{check}"), command])
                .output()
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
            .arg("gate")
            .args(args);
        for (key, value) in env {
            command.env(key, value);
        }
        let output: Output = command.output().unwrap();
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
        let alive = sandbox
            .command(sandbox.path("bin/sh"))
            .args(["-c", &format!("kill -0 {} 2>/dev/null", pid.trim())])
            .status()
            .unwrap();
        assert!(!alive.success(), "the sleep of the tests still runs");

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
        // check, and in a group of its own.
        sandbox.link("perl");
        for command in [
            "(sleep 8 &); echo '5 passed'",
            "perl -e 'setpgrp(0,0); exec @ARGV' sleep 8 & echo '5 passed'",
        ] {
            set(&sandbox, "api", &[("tests", command)]);
            let start = Instant::now();
            let (code, report, _) = gate(&sandbox, &["api", "--only", "tests"]);
            assert!(start.elapsed() < Duration::from_secs(6), "{command}");
            assert_eq!(code, 0, "{report}");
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
                "printf 'calc.py:2:1: E1 problem\\nold.py:1:1: E2 side problem\\n'; exit 1",
            )],
        );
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
                "loopness gate api: RED (lint fail, format skip, types skip, tests skip). Report: {}\n",
                out.join("gate.md").display()
            )
        );
        assert!(read(&out.join("gate.md")).starts_with("# Gate: api — RED"));
        let data: serde_json::Value = serde_json::from_str(&read(&out.join("gate.json"))).unwrap();
        assert_eq!(data["verdict"], "red");
        assert_eq!(data["changed_files"], serde_json::json!(["calc.py"]));
        assert_eq!(data["checks"].as_array().unwrap().len(), 4);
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
}
