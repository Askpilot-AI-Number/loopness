# The quality bar of loopness

This bar is for the code of loopness itself (decision D25). The gate of loopness checks the projects that loopness manages (`docs/scenarios/gate.md`), and it has its own rules. The scenarios of the bar are in `docs/scenarios/quality.md`.

## The bar

- **Coverage:** each function of `src/` has 100% line coverage from the tests.
- **CRAP:** each function of `src/` has a CRAP of 10 or less. CRAP = CC² × (1 − cov)³ + CC. CC is the cyclomatic complexity, from the Rust rules of `assets/catalog/languages.toml`. So a function with a CC above 10 is always above the bar.
- **Mutants:** no mutant of the changed code of a pull request survives. cargo-mutants changes the code, for example it replaces `+` with `-`. A test must then fail.
- **The list** `tests/quality.toml` has 2 kinds of entries:
  - `[[exception]]`: a function that no test can reach, with its reason. The list of exceptions stays short.
  - `[[debt]]`: a function that was under the bar on 2026-12-14, when S13a started, with its CC. Its CC must not get higher. When it meets the bar, the check gives a note: remove its entry. Do not add a debt entry: a new function meets the bar.
  - **The list does not grow:** the check compares it with the list at the start of the branch on `origin/main`. A new debt entry or a higher CC fails the check. A new exception gives a note: name it and its reason in the pull request.
- **The coverage changes** with the system, the version of Rust and the timing of the tests. In 5 runs on macOS, 6 functions changed their coverage: the lines of a loop that waits run only when a test is slow. On Linux, about 240 functions had a lower coverage than on macOS, or were under the bar only there. So a debt entry has the CC, which comes from the text of the code. The debt list has each function that was under the bar in 5 runs on macOS (Rust 1.99.1), in 3 runs on Linux arm64 (Rust 1.100.1), or in the first run of the CI job `quality` (Linux x86_64).

## The commands

- **The coverage and the CRAP:** `sh scripts/quality.sh`. It needs cargo-llvm-cov 0.9.1 and the `llvm-tools-preview` component of rustup. It takes about 2 minutes.
  - The script runs all tests with `cargo llvm-cov`, and writes the report to `target/quality/lcov.info`.
  - Then it runs the check (the test of SC296). The check prints the base of the list, each note and each problem, and then the summary line.
  - A problem names the key of the function, for example `"src/main.rs run"`, with its line, its CC, its coverage and its CRAP.
  - To see the lines with no coverage, run `cargo llvm-cov report --html` after the script, and open `target/llvm-cov/html/index.html`.
- **The mutants of your change:** `git add -N .`, then `cargo mutants --in-diff <(git diff main)` in bash or zsh. `git diff` shows a new file only after `git add -N`. It needs cargo-mutants 27.1.0. Each mutant runs all tests, so a mutant takes about 1.5 minutes. `-j 4` runs 4 mutants at a time.
  - `.cargo/mutants.toml` has the config: the copy of the `.git` folder, which SC286 needs, and the excluded files, each with its reason.

## The coverage build

cargo-llvm-cov builds loopness with `--cfg coverage`. The profiler runtime writes the coverage of a program when the program exits. 2 cases lost the coverage before S13a:

- **The environment:** some tests clear the environment of loopness. They now give `LLVM_PROFILE_FILE` on: `Sandbox::command`, `Sandbox::terminal_with` and `profile_variable` in `tests/common/mod.rs`.
- **The stop:** tmux stops a long program with SIGHUP, for example the board loop. `Tmux.attach` replaces its process with `tmux attach-session`. In a coverage build, `src/coverage.rs` writes the coverage first (SC295). A normal build has none of this code.

## CI

- **The job `quality`** runs `sh scripts/quality.sh` on Linux, on each push to `main` and on each pull request.
- **The job `mutants`** runs on each pull request, in 8 shards. Each shard runs its part of the mutants of the changed code: `cargo mutants --in-diff`.
  - A surviving mutant fails the job. A timeout passes: the mutant made a test hang, so the tests did not pass.
  - cargo-mutants does not read `cfg`. So a mutant of code behind `cfg(windows)` or `cfg(not(unix))` survives on Linux, and the job fails. If your change has such code, add an exclusion with its reason to `.cargo/mutants.toml`, and name it in the pull request.
  - The shards skip the test run with no mutant, because the job `checks` does it.
  - The results are in the artifacts `mutants-0` to `mutants-7`.

## The numbers of 2026-12-14

The start of S13a, with the 2 coverage fixes. The coverage is of 1 run on macOS:

| Measure | Value |
|---|---|
| Line coverage | 93.9% (before the fixes, `cargo llvm-cov` showed 32.8%) |
| Function coverage | 92.4% |
| Functions of `src/` | 2,021: 457 debts (345 in the first run on macOS), 42 with no coverage line on macOS |
| CC above 10 | 46 functions |
| Mutants of all the code | 4,492. A sample of 8 mutants in `src/assets/render.rs`: 2 survived |

## The parts of S13

1. **S13a:** the measurement, the check, the list and the 2 CI jobs.
2. **S13b:** 100% coverage. Tests for the debt functions with less than 100%, and the named exceptions.
3. **S13c:** CRAP 10. Split the 46 functions with a CC above 10. The full coverage of S13b protects each split.
4. **S13d:** all 4,492 mutants, and a test for each mutant that survives.

## The limits

- The coverage is by line. The branch coverage of cargo-llvm-cov needs a nightly Rust.
- The coverage comes from Linux in CI and from macOS on the computer of the maintainer. Code behind `cfg(windows)` has no coverage line, so it passes the check.
- The signal handler of a coverage build writes a file. If the signal comes in a call of `malloc`, the write can wait for ever. Only a coverage build has this handler.
- cargo-mutants does not change the files of `tests/`. So hand mutants prove the check itself (SC291 to SC294 and SC297).
