# The checks of the language packs

This file holds each fact about a tool that a language pack (`assets/packs/`) uses, with the version of the tool, the date and the source. A tool changes: check a fact again before you change a pack (rule 6 of `AGENTS.md`).

Session S7c checked each fact on 2026-12-12, with a small project of 1 function and 1 test for each language:

- **Rust:** the local toolchain.
- **Python:** `uvx` (uv 0.12.11), with Python 3.9.6.
- **TypeScript, Go and Java:** the official Docker images, with `docker run --rm` (the decision of the maintainer).

## Python

| Fact | Version | Source |
|---|---|---|
| `ruff check .` gives exit 0 for clean code. `ruff format --check .` changes no file and reports "already formatted". | ruff 0.17.7 | uvx |
| `mypy .` checks the types of the folder. | mypy 2.4.1 | uvx |
| `pytest tests/test_calc.py` runs 1 file, and `pytest -k sc1` runs the tests whose name has `sc1`. | pytest 9.2.0 | uvx |
| `-k sc1` also selects `test_sc10_…`. `-k "sc1_"` selects only `test_sc1_…`. `pytest "tests/test_calc.py::test_sc1_…"` runs 1 test. | pytest 9.2.0 | live (a project of uv) |
| With no `pytest-cov`, `pytest --cov=.` fails: "unrecognized arguments: --cov=.". | pytest 9.2.0 | live |
| `uv sync` makes an editable install of the project: `.venv` has a `.pth` file with the path of the source. In a copy with that `.venv`, a mutant had no effect (2 passed). With `PYTHONPATH="$d/src"`, the tests of the copy imported the copy, and the mutant was caught (1 failed). | uv 0.12.11, pytest 9.2.0 | live |
| `pytest --cov=. --cov-report=xml` (the package `pytest-cov`) writes `coverage.xml` in the Cobertura format. | coverage 7.18.0 | uvx |
| The block of a package in `uv.lock` starts with `[[package]]` and `name = "<pkg>"`. `awk '/^\[\[package\]\]/{p=0} /^name = "<pkg>"$/{p=1} p' uv.lock` prints its resolved version. | uv 0.12.11 | live |
| `python3 -m pip show <pkg>` and `uv pip show <pkg>` print the installed version of a package. | pip 26.0.1, uv 0.12.11 | live |
| `uv run <tool>` runs a tool in the environment of the project (`uv run --with pytest pytest` ran the tests). | uv 0.12.11 | live |
| `ruff format --check .` also checks the Python code blocks of Markdown files. The example of the pack was not in its format, so a repository with the installed pack failed the check. `[tool.ruff] extend-exclude = [".claude"]` in `pyproject.toml` leaves out the skills of Loopness. | ruff 0.17.7 | live (the manual run of S7c) |

## TypeScript and JavaScript

| Fact | Version | Source |
|---|---|---|
| `node_modules/.bin/tsc --noEmit` checks the types and writes no file. | TypeScript 6.0.3, Node v26.15.0, npm 11.21.3 | image `node:lts` |
| `node_modules/.bin/eslint .` with a flat config `eslint.config.js`. | ESLint 10.17.0 | image `node:lts` |
| `node_modules/.bin/prettier --check .` changes no file. It gives exit 1 and names each file that is not formatted. | Prettier 3.10.2 | image `node:lts` |
| `vitest run` runs the tests 1 time. `vitest run <file>` runs 1 file, and `vitest run -t "sc1"` runs the tests whose name has `sc1`. | Vitest 5.1.2 | image `node:lts` |
| `-t "sc1"` also selects a test `sc10 …`. `-t "sc1 "` (with a space) selects only the tests whose name starts with `sc1 `. | Vitest 5.1.2 | image `node:lts` |
| `npx --help`: "Run a command from a local or remote npm package": `npx` can get a package that is not in `node_modules`. `npm install` has `--save-dev`. | npm 11.21.3 | image `node:lts` |
| With a terminal, `vitest` with no `run` waits in its watch mode: it did not end. With no terminal, it ran 1 time and ended. | Vitest 5.1.2 | image `node:lts` (`docker run -t`) |
| `vitest run --coverage --coverage.reporter=lcov` (the package `@vitest/coverage-v8`) writes `coverage/lcov.info`. | Vitest 5.1.2 | image `node:lts` |
| Jest has `--coverage`, `--coverageReporters`, `--runTestsByPath` and `-t` (`--testNamePattern`). | Jest 30.5.2 | image `node:lts` (`jest --help`) |
| `prettier --check .` also checks Markdown files: it named 6 skills of Loopness and `AGENTS.md`. A `.prettierignore` with `.claude/`, `AGENTS.md` and `CLAUDE.md` leaves them out. | Prettier 3.10.2 | image `node:lts` |
| `npm ls <pkg>` prints the installed version of a package. | npm 11.21.3 | image `node:lts` |
| The image has `perl`: `perl -pi -e 's/2 \* n/n/' <file>` changes 1 line. | | image `node:lts` |
| A mutant copy with no `node_modules`: `tar --exclude=./node_modules -cf - . \| tar -xf - -C "$d"`, then `ln -s "$PWD/node_modules" "$d/node_modules"`. `vitest run` in the copy caught the mutant (`TESTS-EXIT 1`), and the working tree did not change. | Vitest 5.1.2 | image `node:lts` |

## Rust

| Fact | Version | Source |
|---|---|---|
| `cargo clippy --all-targets -- -D warnings`, `cargo fmt --all --check` (it changes no file), and `cargo check --all-targets`. | cargo 1.99.1, clippy 0.1.99, rustfmt 1.10.0 | live |
| `cargo test sc1_` runs the tests whose name has `sc1_`. | cargo 1.99.1 | live |
| `cargo test sc1_` does not run a test `sc10_…`. `cargo test` has `--locked`: "Assert that `Cargo.lock` will remain unchanged". | cargo 1.99.1 | live |
| `cargo llvm-cov --lcov --output-path lcov.info` writes an LCOV report. | cargo-llvm-cov 0.9.1 | live |
| `cargo tree -i <crate> --depth 0` prints the resolved version of a crate. | cargo 1.99.1 | live |
| `cargo test --workspace` and `cargo test --test <name>` exist. `cargo test sc1_` with a compile error in a different test target stops with that error. | cargo 1.99.1 | live (`--help`, and a test file with an error) |
| In a copy, `perl -pi -e 's/2 \* n/n/' src/lib.rs` made 1 test fail: the mutant was caught. | | live |
| `tar --exclude=./target -cf - . \| tar -xf - -C "$d"` makes a copy with no `target` folder (bsdtar of macOS). | | live |

## Go

| Fact | Version | Source |
|---|---|---|
| `go vet ./...`, `go build ./...` and `go test ./...`. | go 1.27.5 | image `golang:latest` |
| `test -z "$(gofmt -l .)"` gives exit 0 when each file is formatted. `gofmt -l` only lists files. | go 1.27.5 | image `golang:latest` |
| `go test -run 'TestSC1' ./...` runs the tests whose name matches. | go 1.27.5 | image `golang:latest` |
| `go test -run 'TestSC1_' ./billing` runs only `TestSC1_…`, not `TestSC10_…`. `go test ./billing` runs 1 package. | go 1.27.5 | image `golang:latest` |
| A copy with `cp -a . "$d"`: a mutant in the copy made `go test` fail (`TESTS-EXIT 1`), and the working tree did not change. | go 1.27.5 | image `golang:latest` |
| `go vet ./...` stops at a compile error: "declared and not used: x" for an unused variable. | go 1.27.5 | image `golang:latest` |
| `go test -coverprofile=coverage.out ./...` writes the Go coverage format (the first line is `mode: set`). | go 1.27.5 | image `golang:latest` |
| `go list -m all` lists the modules with their versions. The image has `perl`. | go 1.27.5 | image `golang:latest` |
| An unused import is a compile error: `go build ./...` and `go test -run TestSC1 ./...` both stop with `"fmt" imported and not used`. | go 1.27.5 | image `golang:latest` |
| With a file that is not formatted, `test -z "$(gofmt -l .)"` gives exit 1, and `gofmt -l` names the file. | go 1.27.5 | image `golang:latest` |

## Java

| Fact | Version | Source |
|---|---|---|
| Maven: `mvn -q compile`, `mvn -q test`, and `mvn -q test -Dtest='CalcTest#sc1*'` (1 class, and the methods whose name starts with `sc1`). | Maven 3.10.2, Temurin 21 | image `maven:3-eclipse-temurin-21` |
| With the methods `sc1_…` and `sc10_…`, `mvn -q test -Dtest='CalcTest#sc1_*'` ran 1 test. `mvn -q` printed no line for a run that passed. The image has `perl`. | Maven 3.10.2 | image `maven:3-eclipse-temurin-21` |
| A copy with `tar --exclude=./target --exclude=./build -cf - . \| tar -xf - -C "$d"` has no `target` folder. A mutant in the copy made `mvn -q test` fail (`TESTS-EXIT 1`). | Maven 3.10.2 | image `maven:3-eclipse-temurin-21` |
| Maven with the plugin `jacoco-maven-plugin` (goals `prepare-agent` and `report`): `mvn -q verify` writes `target/site/jacoco/jacoco.xml`. Surefire writes JUnit XML in `target/surefire-reports/`. | jacoco 0.8.12, surefire 3.5.2 | image `maven:3-eclipse-temurin-21` |
| Gradle: `gradle compileJava`, `gradle check`, and `gradle test --tests 'calc.CalcTest.sc1*'`. | Gradle 9.9.4, JDK 21 | image `gradle:jdk21` |
| `gradle test --tests 'calc.CalcTest.sc1_*'` ran 1 test of `sc1_…` and `sc10_…`. The image has `perl`. | Gradle 9.9.4 | image `gradle:jdk21` |
| Gradle with the plugin `jacoco` and `xml.required = true`: `gradle test jacocoTestReport` writes `build/reports/jacoco/test/jacocoTestReport.xml`. | Gradle 9.9.4 | image `gradle:jdk21` |
| A JUnit 5 test method can have the name `sc1TwiceOf4Is8`. | junit-jupiter 5.11.4 | image `maven:3-eclipse-temurin-21` |

## git: the old code of a review (S8a, 2026-12-12)

| Fact | Version | Source |
|---|---|---|
| `git archive HEAD \| tar -x -C "$d"` writes the files of `HEAD` into a temporary folder, and it changes no file of the working tree. With the test file of the change copied into that folder, the test of a bug scenario failed on the old code. | git 2.54.0 | live |

## The output of the checks: the forms that `loopness gate` reads (S8b, 2026-12-12)

The outputs are in `tests/fixtures/gate/`. Each fixture has the real output of the tool, except that `/srv/forms` replaces the folder of the check.

| Fact | Version | Source |
|---|---|---|
| `ruff check` gives the message line, then ` --> path:line:col`. With `--output-format concise`, it gives `path:line:col: CODE message`. | ruff 0.17.7 | live (uvx) |
| `ruff format --check` gives ` --> path:line:col` at the first line that the formatter changes, and exit 1. It gives 1 location for each file: the next hunks of the file come after a line of `-` with no location. | ruff 0.17.7 | live (uvx) |
| `ruff format --diff` prints a unified diff (`--- path`, `+++ path`, `@@ -a,b +c,d @@`) with each hunk, gives exit 1, and changes no file. | ruff 0.17.7 | live (uvx) |
| `mypy` gives `path:line: error: message`. | mypy 2.4.1 | live (uvx) |
| `cargo clippy` and `cargo check` give the message line, then ` --> path:line:col`. | cargo 1.99.1 | live |
| `cargo fmt --check` gives `Diff in <absolute path>:<line>:`, then a diff with color codes, also when the output is not a terminal. The line is the first line of context: the changed lines are the `-` lines below it. | cargo 1.99.1 | live |
| ESLint gives the absolute path of the file on its own line, then 1 row `line:col  error  message  rule` for each problem. | ESLint 9.39.5 | image `node:lts` |
| `prettier --check` gives `[warn] path` for each file that is not formatted. | Prettier 3.10.2 | image `node:lts` |
| `tsc --noEmit` gives `path(line,col): error TS<code>: message` when the output is not a terminal. | TypeScript 7.0.2 | image `node:lts` |
| `go vet` and `go build` give `path:line:col: message` (`go build` writes `./path`). | go 1.27.5 | image `golang:latest` |
| `out=$(gofmt -d .); printf '%s\n' "$out"; test -z "$out"` prints `diff a.go.orig a.go`, then a unified diff of each file that is not formatted, and gives exit 1. | go 1.27.5 | image `golang:latest` |
| `test -z "$(gofmt -l .)"` prints nothing. `out=$(gofmt -l .); printf '%s\n' "$out"; test -z "$out"` prints each file that is not formatted, and gives exit 1. | go 1.27.5 | image `golang:latest` |
| `mvn -q compile` gives `[ERROR] <absolute path>:[line,col] message`, and it gives each error 2 times. | Maven 3.10.2, Temurin 21 | image `maven:3-eclipse-temurin-21` |

## The CRAP check (S10a)

Session S10a checked each fact on 2026-12-13. Each language had a project of 1 source file with the same 5 functions, and 1 test file. The real reports and the source files are in `tests/fixtures/crap/`. The tools of Python, TypeScript, Go and Java ran in the official Docker images, in the folder `/srv/calc`. Rust ran on this computer, and its folder in `lcov.info` is now `/srv/calc` (the scan refuses a home folder).

### The coverage reports

| Fact | Version | Source |
|---|---|---|
| `pytest --cov=. --cov-branch --cov-report=xml` writes `coverage.xml`: `<source>/srv/calc</source>`, `<class filename="calc.py">`, and `<line number hits>`. A line with branches has `branch="true" condition-coverage="50% (1/2)"`. The `def` line has `hits="1"` when the module is imported, also when the function never runs. The report also lists the test files. | coverage 7.18.0, pytest-cov 7.1.0, pytest 9.2.0, Python 3.13.16 | image `python:3.13` |
| With `--cov=app`, the `<source>` is the folder `app` (`/srv/shop/app`), and `filename` is the path from that folder (`calc.py`). | coverage 7.18.0 | image `python:3.13` |
| `vitest run --coverage --coverage.reporter=lcov` writes `coverage/lcov.info` with `SF:calc.ts` (a relative path), `FN`, `FNDA`, `DA:<line>,<hits>` and `BRDA:<line>,<block>,<branch>,<taken>`. The line of a function head has no `DA` line. | Vitest 5.1.2, @vitest/coverage-v8 5.1.2, Node v26.15.0 | image `node:lts` |
| `cargo llvm-cov --lcov --output-path lcov.info` writes `SF:<absolute path>`, `DA` lines (the line of `fn` has the count of the calls), and `BRF:0`: no branches with stable Rust. It writes 1 record for the file, also with 2 test binaries. | cargo-llvm-cov 0.9.1, rustc 1.99.1 | live |
| `go test -coverprofile=coverage.out ./...` writes `mode: set`, then `example.com/calc/calc.go:<line>.<column>,<line>.<column> <statements> <count>` for each block: the module path, and a column from 1. A function literal on 1 line (`double := func(n int) int { return n * 2 }`) gives 2 blocks on that line: the statement at column 2, and the body at column 30. | go 1.27.5 | image `golang:latest` |
| `mvn -q verify` with `jacoco-maven-plugin` writes `target/site/jacoco/jacoco.xml` on 1 line, with a `DOCTYPE` that names `report.dtd`. `<package name="com/example">` has `<sourcefile name="Calc.java">` with `<line nr mi ci mb cb>`: the missed and covered instructions and branches. A lambda has its own `<method name="lambda$total$0">`, and its line also has the instructions of the statement around it. | JaCoCo 0.8.12, Maven 3.10.2, Temurin 21 | image `maven:3-eclipse-temurin-21` |

### The CC of the fixtures

The rules of `[languages.complexity]` give the CC of each function of the fixtures. The reference tools gave the same CC, with 2 differences:

| Fact | Version | Source |
|---|---|---|
| lizard gives the same CC for each function of the 7 files, but for 2 cases. A `match` with 3 arms (Python `Cart.kind`, with `case _`) is 4 in lizard and 3 in Loopness: lizard counts each `case`. A Java lambda is part of the method around it in lizard (`Calc::total` 4), and a function of its own in Loopness (`Calc.total` 3, `Calc.total.price` 2). lizard does not list a Python lambda. | lizard 1.26.1 | `uvx lizard` |
| radon gives `grade` 3, `total` 3, `Cart.add` 3, `Cart.kind` 3 and `unused` 2: the same as Loopness. | radon 6.0.1 | `uvx --python 3.13 radon cc -s` |
| cargo-crap gives the same CC for the Rust file, but `Cart::kind` (a `match` with 3 arms) is 4. Its coverage of `grade` (85.7%) and `Cart::kind` (66.7%) is the same as the coverage of Loopness. | cargo-crap 0.9.0 | live |
| JaCoCo gives a COMPLEXITY of 2 for `unused` (`flag \|\| false ? 1 : 0`): javac removes `\|\| false`. Loopness reads the source, and gives 3. | JaCoCo 0.8.12 | image `maven:3-eclipse-temurin-21` |
| The node kinds of the rules are in the `node-types.json` of each grammar crate. The test of SC255 checks each kind with `Language::id_for_node_kind`. | tree-sitter 0.27.2, tree-sitter-python 0.25.0, tree-sitter-typescript 0.23.2, tree-sitter-javascript 0.25.0, tree-sitter-rust 0.24.2, tree-sitter-go 0.25.0, tree-sitter-java 0.23.5 | the crates |
