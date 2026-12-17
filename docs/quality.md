# The quality bar of Loopness

This bar is for the code of Loopness itself (decision D25). The gate of Loopness checks the projects that Loopness manages (`docs/scenarios/gate.md`), and it has its own rules. The scenarios of the bar are in `docs/scenarios/quality.md`.

## The bar

- **Coverage:** each function of `src/` has 100% line coverage from the tests.
- **CRAP:** each function of `src/` has a CRAP of 10 or less. CRAP = CC² × (1 − cov)³ + CC. CC is the cyclomatic complexity, from the Rust rules of `assets/catalog/languages.toml`. So a function with a CC above 10 is always above the bar.
- **Mutants:** no mutant of the changed code of a pull request survives. cargo-mutants changes the code, for example it replaces `+` with `-`. A test must then fail.
- **The list** `tests/quality.toml` has 2 kinds of entries:
  - `[[exception]]`: a function that no test can reach, with its reason. The list of exceptions stays short.
  - `[[debt]]`: a function that was under the bar on 2026-12-14, when S13a started, with its CC. Its CC must not get higher. When it meets the bar, the check gives a note: remove its entry. Do not add a debt entry: a new function meets the bar.
  - **The list does not grow:** the check compares it with the list at the start of the branch on `origin/main`. A new debt entry or a higher CC fails the check. A new exception gives a note: name it and its reason in the pull request.
- **The coverage changes** with the version of Rust, the version of tmux and the timing of the tests. So a debt entry has the CC, which comes from the text of the code. The debt list of S13a has each function that was under the bar in 5 runs on macOS (Rust 1.99.1), in 3 runs on Linux arm64 (Rust 1.100.1), or in the first run of the CI job `quality` (Linux x86_64).
- **The same tools on each system** (S13b1): the repository pins Rust 1.100.1 (`rust-toolchain.toml`, decision D26), the check needs cargo-llvm-cov 0.9.4, and the CI job `quality` builds tmux 3.7c. The causes of the differences of S13a:
  - cargo-llvm-cov 0.9.1 gave wrong counts with Cargo 1.100: a line of a function that ran 2,737 times had the count 0. Version 0.9.3 fixed the folder layout of Cargo 1.100. The Linux runs of S13a had Rust 1.100.1 and cargo-llvm-cov 0.9.1.
  - The buttons of the title line need tmux 3.7. Ubuntu has tmux 3.4, so on Linux that code did not run, and on macOS the code for an older tmux did not run. A test of the code for an older tmux gives Loopness a tmux that tells an older version.
  - In some functions, the lines that run depend on the timing of a test, for example a loop that waits. Their tests make each path run at each run.

## The commands

- **The coverage and the CRAP:** `sh scripts/quality.sh`. It needs cargo-llvm-cov 0.9.4 and tmux 3.7c: with a different version of tmux, some functions have a different coverage. rustup installs Rust 1.100.1 and its `llvm-tools-preview` component from `rust-toolchain.toml`. The check takes about 2 minutes.
  - The script runs all tests with `cargo llvm-cov`, and writes the report to `target/quality/lcov.info`.
  - Then it runs the check (the test of SC296). The check prints the base of the list, each note and each problem, and then the summary line.
  - A problem names the key of the function, for example `"src/main.rs run"`, with its line, its CC, its coverage and its CRAP.
  - To see the lines with no coverage, run `cargo llvm-cov report --html` after the script, and open `target/llvm-cov/html/index.html`.
- **The mutants of your change:** `git add -N .`, then `cargo mutants --in-diff <(git diff main) -- --no-fail-fast` in bash or zsh. `git diff` shows a new file only after `git add -N`. It needs cargo-mutants 27.1.0. Each mutant runs all tests, so a mutant takes about 1.5 minutes. `-j 4` runs 4 mutants at a time.
  - `.cargo/mutants.toml` has the config: the copy of the `.git` folder, which SC286 needs, and the excluded files and mutants, each with its reason. A mutant of code that only Windows builds is excluded: no test runs on Windows.

## A line with no coverage

Each line with no coverage gets 1 of 3 results:

1. **A test.** A test of an error checks the message of the error.
   - `Sandbox::tmux_before` in `tests/common/mod.rs` puts a tmux into the sandbox that changes the session before 1 call of Loopness: a race of a person or of an other command, for example a pane that opens between 2 tmux commands.
   - A fake `git` in the sandbox can fail 1 command, or be slow.
   - A folder with the mode 0o555 is a folder that Loopness cannot write. The test gives it its mode back.
2. **The removal of the code,** when the case cannot occur: for example, a branch for an error of a function that cannot fail (AGENTS.md rule 8). The comment of the code tells why.
3. **An exception** in `tests/quality.toml`, with its reason: only for code that no test can reach with no change of the program for the test.

## The coverage build

cargo-llvm-cov builds Loopness with `--cfg coverage`. The profiler runtime writes the coverage of a program when the program exits. 2 cases lost the coverage before S13a:

- **The environment:** some tests clear the environment of Loopness. They now give `LLVM_PROFILE_FILE` on: `Sandbox::command`, `Sandbox::terminal_with` and `profile_variable` in `tests/common/mod.rs`.
- **The stop:** tmux stops a long program with SIGHUP, for example the board loop. `Tmux.attach` replaces its process with `tmux attach-session`. In a coverage build, `src/coverage.rs` writes the coverage first (SC295). A normal build has none of this code.

## CI

- **The job `quality`** runs `sh scripts/quality.sh` on Linux, on each push to `main` and on each pull request. It has its own workflow, `.github/workflows/quality.yml`, so the README can show its state with the badge of GitHub.
- **The job `mutants`** runs on each pull request, in 8 shards. Each shard runs its part of the mutants of the changed code: `cargo mutants --in-diff`.
  - A surviving mutant fails the job. A timeout passes: the mutant made a test hang, so the tests did not pass.
  - cargo-mutants does not read `cfg`. So a mutant of code behind `cfg(windows)` or `cfg(not(unix))` survives on Linux, and the job fails. If your change has such code, add an exclusion with its reason to `.cargo/mutants.toml`, and name it in the pull request.
  - The shards skip the test run with no mutant, because the job `checks` does it.
  - The results are in the artifacts `mutants-0` to `mutants-7`.

## The numbers

**2026-12-14, the start of S13a,** with the 2 coverage fixes. The coverage is of 1 run on macOS:

| Measure | Value |
|---|---|
| Line coverage | 93.9% (before the fixes, `cargo llvm-cov` showed 32.8%) |
| Function coverage | 92.4% |
| Functions of `src/` | 2,021: 457 debts (345 in the first run on macOS), 42 with no coverage line on macOS |
| CC above 10 | 46 functions |
| Mutants of all the code | 4,492. A sample of 8 mutants in `src/assets/render.rs`: 2 survived |

**2026-12-14, the end of S13b1,** on macOS with Rust 1.100.1, cargo-llvm-cov 0.9.4 and tmux 3.7c. The lines of the table are the line records of the LCOV report:

| Measure | Value |
|---|---|
| Line coverage | 94.9% (`cargo llvm-cov`), 689 lines with no coverage |
| `session/` | 0 lines with no coverage |
| The debt list | 338 entries. The 6 entries of `session/` have 100% coverage and a CC above 10 (S13c) |
| The most lines with no coverage | `review/` 154, `board/` 134, `ui/` 96, `init/` 64, `packs/` 46 |

**2026-12-14, the end of S13b2a,** on macOS:

| Measure | Value |
|---|---|
| Line coverage | 95.8% (`cargo llvm-cov`) |
| `board/` | 0 lines with no coverage. The end of the loop of `watch` when the terminal of the pane closes has coverage in some runs only. `watch` stays in the debt list for its CC (S13c) |
| The debt list | 286 entries |

**2026-12-14, the end of S13b2b,** on macOS:

| Measure | Value |
|---|---|
| Line coverage | 97.4% (`cargo llvm-cov`) |
| `review/` | 1 line with no coverage: the error of a grammar that tree-sitter cannot load. It has the first named exception (`complexity.rs parser_of`) |
| The debt list | 208 entries and 1 exception |

**2026-12-15, the end of S13b3a,** on macOS:

| Measure | Value |
|---|---|
| Line coverage | 98.0% (`cargo llvm-cov`) |
| `ui/` | 0 lines with no coverage |
| The debt list | 174 entries and 1 exception |

**2026-12-15, the end of S13b3b,** on macOS:

| Measure | Value |
|---|---|
| Line coverage | 98.6% (`cargo llvm-cov`), 216 lines with no coverage |
| `init/`, `agentcli/` and `packs/` | 0 lines with no coverage |
| The debt list | 113 entries and 1 exception |

**2026-12-15, the end of S13b4 and of S13b,** on macOS:

| Measure | Value |
|---|---|
| The line records of the LCOV report | 1 line with no coverage: the line of the named exception (`complexity.rs parser_of`) |
| Line coverage of `cargo llvm-cov` | 99.6%. It also counts a line with a part that does not run, for example the error path of a `?` |
| The debt list | 45 entries and 1 exception. Each entry has 100% coverage and a CC above 10 (S13c) |

**2026-12-16, the end of S13c1,** on macOS:

| Measure | Value |
|---|---|
| `review/` | Each function has a CC of 10 or less |
| The debt list | 36 entries and 1 exception |
| The mutants of the moved code | 204. 19 survived: 17 on macOS, and 2 more in CI. Each has a test now, or a simpler line with no mutant |

**2026-12-16, the end of S13c2,** on macOS:

| Measure | Value |
|---|---|
| `ui/`, `agentcli/` and `assets/` | Each function has a CC of 10 or less |
| The debt list | 26 entries and 1 exception |
| The mutants of the moved code | 174. 23 survived: 22 missed, and 1 that only a test that failed under the load caught. Each has a test now |

**2026-12-16, the end of S13c3,** on macOS:

| Measure | Value |
|---|---|
| `board/` and `messaging/` | Each function has a CC of 10 or less |
| The debt list | 18 entries and 1 exception |
| The mutants of the moved code | 133. 13 survived: 11 missed, and 2 that only a test that failed under the load caught. The review removed `board_head`, with 2 of the missed mutants. Each other survivor has a test now |

**2026-12-16, the end of S13c4 and of S13c,** on macOS:

| Measure | Value |
|---|---|
| `init/`, `session/`, `main.rs`, `config/`, `packs/` and `detect/` | Each function has a CC of 10 or less |
| The debt list | 0 entries and 1 exception |
| The mutants of the moved code | 215. 20 survived: 17 missed on macOS, 2 that only a test that failed under the load caught, and 1 more in CI. Each has a test now |

A local run of the mutants with 4 jobs can count a mutant as caught when it is not. The cause is a test that fails under the load, for example SC168, SC190 or SC320. So check the failed test in the log of each caught mutant, or wait for the CI job `mutants`. `cargo test` stops at the first test program that fails. So run the mutants with `-- --no-fail-fast`: then the log has each test that failed.

**The defects that the tests of S13b found.** The pull request after S13b2b fixed the first 4, and S13b4 fixed the 5th, each with a scenario and a test (SC334 to SC337, SC371):

1. `work open` with a `work_copy` file that Loopness cannot read stops after `git worktree add`, and leaves half a work (S13b1).
2. A click on the board in the 2 seconds after a change of the layout uses the rows of the old frame (S13b2a). The board reads its size only at the start of a pass.
3. A click on the gate row of the review box opens the log view, and the log view reads `gate.md` as a loop log: it shows "The loop log has no lines yet." (S13b2b).
4. `review numbers --since` checks only the form of the date: `2026-13-45` is a date for it (S13b2b).
5. `init --answers` does not write a check into a checks table in 1 line, and it says nothing (S13b4).

## The parts of S13

1. **S13a:** the measurement, the check, the list and the 2 CI jobs.
2. **S13b:** 100% coverage, in 4 parts by module. It is done: each function of `src/` has 100% line coverage, with 1 named exception.
   - **S13b1:** the same tools on each system, the helpers for the tests of errors and races, and `session/`.
   - **S13b2a:** `board/`. **S13b2b:** `review/`.
   - **S13b3a:** `ui/`. **S13b3b:** `init/`, `agentcli/` and `packs/`.
   - **S13b4:** the other modules, the named exceptions, and the numbers.
3. **S13c:** CRAP 10. Split the 45 functions with a CC above 10. It is done: the debt list is empty. The full coverage of S13b protects each split. A split moves code, so the CI job `mutants` runs the mutants of the moved code: each survivor gets a test, or a simpler line with no mutant. 4 parts by module:
   - **S13c1:** `review/` (9 functions).
   - **S13c2:** `ui/`, `agentcli/` and `assets/` (10). **S13c3:** `board/` and `messaging/` (8).
   - **S13c4:** `init/`, `session/`, `main.rs`, `config/`, `packs/` and `detect/` (18).
4. **S13d:** all 4,492 mutants, and a test for each mutant that survives.

## The limits

- The coverage is by line. The branch coverage of cargo-llvm-cov needs a nightly Rust.
- The coverage comes from Linux in CI and from macOS on the computer of the maintainer. Code behind `cfg(windows)` has no coverage line, so it passes the check.
- The CI job `quality` has tmux 3.7c, and the job `checks` has the tmux of Ubuntu (3.4): the tests of the job `checks` run the code for an older tmux with a real older tmux.
- The tests with a folder or a file that Loopness cannot read or write (SC301, SC307, SC308, SC319, SC334, SC345, SC350, SC352, SC353, SC362) fail when the tests run as root: root can write each file.
- The signal handler of a coverage build writes a file. If the signal comes in a call of `malloc`, the write can wait for ever. Only a coverage build has this handler.
- cargo-mutants does not change the files of `tests/`. So hand mutants prove the check itself (SC291 to SC294 and SC297).
