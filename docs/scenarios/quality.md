# Scenarios: the quality bar of Loopness (S13a)

The quality bar is for the code of Loopness itself, not for the projects that Loopness manages. `docs/quality.md` has the bar, the commands and the numbers.

- **The bar:** each function of `src/` has 100% line coverage and a CRAP of 10 or less. CRAP = CC² × (1 − cov)³ + CC, as in the gate (`docs/scenarios/gate.md`). So a function with a CC above 10 is always above the bar.
- **The list** `tests/quality.toml` has 2 kinds of entries:
  - `[[exception]]`: a function that no test can reach, with its reason.
  - `[[debt]]`: a function that was under the bar when S13a started, with its CC. Its CC must not get higher. The debt list only gets shorter.
- **The coverage changes:** the coverage of a function changes with the system, the version of Rust and the timing of the tests. For example, the lines of a loop that waits run only when the test is slow. So a debt entry has the CC, which comes from the text of the code, and not the coverage. The debt list has each function that was under the bar in 5 runs on macOS, in 3 runs on Linux arm64, or in the first run of the CI job `quality` (Linux x86_64). A listed function that meets the bar gives a note, not a problem.
- **The key** of a function in the list is its file and its name, as in the CRAP table: `src/main.rs run`. The second function with the same name in the same file has the key `<file> <name> #2`, the third `#3`, and so on, in the order of the file.
- **The base:** `sh scripts/quality.sh` gives the check the start of the branch on `origin/main`. The debt list must not grow after it. A new function earlier in a file can change the `#n` of a key, so the check compares the entries of the same name with no `#n`: their number and their highest CC must not grow. A new exception gives a note with its reason.
- **The check** reuses the CRAP code of the gate, and each file of `src/` counts as a new file. `sh scripts/quality.sh` makes the coverage report with `cargo llvm-cov`, and then runs the check.

The tests of SC291 to SC294 and SC297 are in `tests/quality.rs`, and they run on each system. The test of SC295 runs only in a coverage build, so only in `sh scripts/quality.sh` and in the CI job `quality`. The test of SC296 is the check itself: it has `#[ignore]`, because it needs the coverage report. The tests of SC401 to SC403 and SC513 to SC516 and SC570 to SC573 are there too, and they run on Linux and macOS.

### SC291 — A function under the bar

Given the rows of 3 functions: 100% coverage and CC 10, 90% coverage and CC 2, and 100% coverage and CC 11
When the check runs with an empty list
Then the first function meets the bar: its CRAP is 10
And the check fails for the other 2 functions, and names each with its key, its line, its CC, its coverage and its CRAP
And 2 functions with the same name in a file get the keys `<file> <name>` and `<file> <name> #2`

### SC292 — An exception

Given a function under the bar, and an exception for its key with a reason
When the check runs
Then the check passes, and the summary counts 1 exception
And with an exception that has no reason, the check fails and says that the exception needs a reason

### SC293 — The debt

Given a function under the bar with the CC 11 and the coverage 80%, and a debt entry for its key with the CC 11
When the check runs
Then the check passes, and the summary counts 1 debt
And with a coverage of 10%, the check passes too
And with the CC 12, the check fails and says that the function has a higher CC than its debt entry
And when the function meets the bar, the check passes with a note: remove it from the list. The same is true for an exception
And with an entry whose key names no function, the check fails and says: remove it from the list

### SC294 — A function with no coverage line

Given a function with no coverage line: code of another system behind `cfg`, or no line that runs
When the check runs
Then the function passes, and the summary counts it as a function with no coverage line

### SC295 — A program that tmux stops keeps its coverage

Given a coverage build of Loopness
When tmux stops `loopness init` while it waits for an answer, with SIGHUP
Then the program writes its coverage before it ends
And the program ends with the signal, as in a normal build: a popup gives tmux the number of the signal
And when `loopness` attaches a terminal to its session, it writes its coverage before it replaces itself with `tmux attach-session`

### SC296 — The quality bar of Loopness

Given the coverage report of all tests, from `sh scripts/quality.sh`
When the check runs on each function of `src/` with the list `tests/quality.toml`
Then each function meets the bar, is an exception, or has no higher CC than its debt entry
And the debt list did not grow after the base (SC297)
And the output gives the notes and the problems, and ends with the summary line: the number of functions, of exceptions, of debts, of functions with no coverage line, of notes and of problems

### SC297 — The debt list does not grow

Given a base list with the debts `src/a.rs run` (CC 11), `src/a.rs f.<anonymous>` (CC 1) and `src/a.rs f.<anonymous> #2` (CC 2)
When a new closure at the start of `f` changes the keys of the 2 closures to `#2` and `#3`, and the list has the same 2 entries with the new keys
Then the check passes
And with an entry less, the check passes
And with a new debt entry `src/a.rs new`, the check fails and says that a new function meets the bar
And with the CC 12 for `src/a.rs run` in the list, the check fails and says that the CC is higher than in the list of the base
And with a new exception, the check passes with a note that names the exception and its reason
And with no list at the base, the check does not compare

### SC401 — The data of the coverage badge

Given a coverage report in LCOV with 2 files: 600 of 600 lines, and 396 of 400 lines
When `scripts/coverage-badge.sh` reads it
Then its output is the JSON of a shields.io endpoint badge: `schemaVersion` is 1, `label` is `coverage` and `message` is `99.6%`

### SC402 — The number of the badge is rounded down

Given a report with 9,999 of 10,000 lines
When `scripts/coverage-badge.sh` reads it
Then the message is `99.9%`
And with 10,000 of 10,000 lines, the message is `100%`

### SC403 — A report with no lines

Given a report that does not exist, or that has no line data
When `scripts/coverage-badge.sh` reads it
Then it fails with the cause on the error output, and it prints no JSON

## The mutants of a pull request

The CI job `mutants` runs the mutants of the changed code (`docs/quality.md`). The tests of SC513 to SC515 run the step "The mutants" of `.github/workflows/ci.yml` with result files of the test, and with a `cargo` that only gives an exit code. No test runs cargo-mutants.

### SC513 — Missed mutants and a timeout in 1 job

Given the results of a `mutants` job with 2 missed mutants and 1 timeout: cargo-mutants gives the exit code 3
When the step "The mutants" ends
Then the job fails
And its log names each missed mutant and the timeout

### SC514 — Only timeouts

Given the results of a `mutants` job with 0 missed mutants and 1 timeout
When the step "The mutants" ends
Then the job passes, and its log names the timeout

### SC515 — Only missed mutants, and no mutant at all

Given the results of a `mutants` job with 1 missed mutant and 0 timeouts
When the step "The mutants" ends
Then the job fails, and its log names the missed mutant
And with 0 missed mutants and 0 timeouts, the job passes
And with no mutant in the diff, cargo-mutants makes no result files, and the job passes
And when cargo-mutants gives an other error code, the job fails with that code

### SC516 — The tests fail with no mutant

Given a pull request whose tests fail on Ubuntu with no mutant
When the CI runs
Then no `mutants` job reports success: the jobs `mutants` wait for the job `mutants-baseline`, which runs all the tests with the tmux of the jobs `mutants`, and GitHub skips them when it fails

### SC570 — A merge before the shards start

The tests of SC570 to SC573 run the step "The changed code" of the CI job `mutants` on a git repository of the test. No test can run a workflow, so SC573 also reads the text of the workflows.

Given a pull request that changes 3 lines of `src/`, and its test merge commit
When `main` gets the change before the step "The changed code" runs
Then the diff has the 3 lines, the same as before the merge

### SC571 — More commits in main

Given a pull request that changes `src/a.rs`, and its test merge commit
When `main` gets a change of `src/b.rs` from an other pull request before the step "The changed code" runs
Then the diff has the lines of `src/a.rs`, and no line of `src/b.rs`

### SC572 — An empty diff

Given a commit with no change against its first parent, or a commit that is not a merge commit
When the step "The changed code" runs for a pull request
Then the step fails, and its text gives the cause
And a pull request that changes only a document has a diff that is not empty: the step passes, and the job passes with 0 mutants

### SC573 — The mutants of a merged change

Given the merge commit of a pull request that is in `main`
When a person starts the workflow `mutants.yml` by hand with that commit
Then the shards test the mutants of the change of that commit, with the code of that commit, also when the commit is older than the workflow
And a text that is not a commit ID of 40 characters stops the workflow with an error, and no part of the text runs as a command
