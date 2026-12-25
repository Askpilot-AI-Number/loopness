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
- **A calculated count can be too low.** rustc counts only some places of a function, and it calculates the other counts by subtraction. When tmux stops a program in the middle of a function, the entry of the function counts, but the code after that place does not. A calculated count can then be 1 lower for each such stop. So a line that the tests run 4 times can have the count 0. An example is the note line of `round` in `src/board/pull.rs` (2026-12-22): its test in `tests/ship.rs` writes 500 notes, and a full run starts about 415 boards.

## The commands

- **The coverage and the CRAP:** `sh scripts/quality.sh`. It needs cargo-llvm-cov 0.9.4 and tmux 3.7c: with a different version of tmux, some functions have a different coverage. rustup installs Rust 1.100.1 and its `llvm-tools-preview` component from `rust-toolchain.toml`. The check takes about 2 minutes.
  - The script runs all tests with `cargo llvm-cov`, and writes the report to `target/quality/lcov.info`.
  - Then it runs the check (the test of SC296). The check prints the base of the list, each note and each problem, and then the summary line.
  - A problem names the key of the function, for example `"src/main.rs run"`, with its line, its CC, its coverage and its CRAP.
  - To see the lines with no coverage, run `cargo llvm-cov report --html` after the script, and open `target/llvm-cov/html/index.html`.
- **The mutants of your change:** the CI job `mutants` runs them for each pull request. On Linux, you can run them before, with the memory limit of the next section: `git add -N .`, then `cargo mutants --in-diff <(git diff main) -- --no-fail-fast` in bash or zsh. `git diff` shows a new file only after `git add -N`. It needs cargo-mutants 27.1.0.
  - **Do not run the mutants on macOS:** a mutant can stop the computer (the next section).
  - `.cargo/mutants.toml` has the config: the copy of the `.git` folder, which SC286 needs, and the excluded files and mutants, each with its reason. A mutant of code that only Windows builds is excluded: no test runs on Windows.

## The mutants of a full file

A pull request runs only the mutants of its changed code. This is the method for all the mutants of a file.

**A mutant can fill the memory of the computer, and macOS has no hard memory limit for a process. The computer then stops, and the open work of the person is lost. Do not run the mutants on macOS.** 2 local runs stopped macOS:

- In S13d2, 2 test processes used 147 GB. A mutant of `events` made an endless loop that adds to a list.
- In S13d3, 6 tmux servers of the tests used 395 GB, 3 minutes after the start. The mutants of that time changed the sizes of the layout. A guard that stops a mutated process above 2 GB ran, but tmux is not a mutated process. Each server needed only some seconds, so a guard that looks at the processes is too slow.

1. **The workflow.** Put a temporary workflow on your branch, and delete it before the merge. It starts on a push of your branch. Copy the job `mutants-baseline` of `.github/workflows/ci.yml`, with no `if`. For the shards, use the `needs` of the job `mutants`, and its steps for the checkout, the tools and the results. Do not copy its `if`, the `ref` of its checkout and its step "The changed code": they need a pull request or the merge commit of one.
2. **The number of shards.** With all tests, 1 mutant takes about 4.4 minutes on `ubuntu-latest` with 2 CPUs. GitHub stops a job after 6 hours, so a shard can run about 80 mutants. `cargo mutants --list -f <file>` gives the number of mutants. It runs no mutant, so it is safe on macOS.
3. **The memory limit and the run.** Linux stops a process when the processes of a control group use more than the limit of the group. The limit of 5 GB is for a computer with 8 GB. Put these steps in place of the step "The mutants" of `ci.yml`:

   ```yaml
   - name: Make the memory limit
     run: |
       group=/sys/fs/cgroup/mutants
       sudo mkdir "$group"
       echo 5G | sudo tee "$group/memory.max"
       echo 0 | sudo tee "$group/memory.swap.max"
   # A process that takes 6 GB must stop, and the shell must continue.
   - name: Prove the memory limit
     run: |
       group=/sys/fs/cgroup/mutants
       echo $$ | sudo tee "$group/cgroup.procs"
       code=0
       python3 -c "x = b'1' * (6 * 2**30)" || code=$?
       test "$code" -eq 137
       grep -qx 'oom_kill 1' "$group/memory.events"
   # A missed mutant fails the job, as in ci.yml. The log and the results have the names.
   - name: The mutants
     run: |
       group=/sys/fs/cgroup/mutants
       echo $$ | sudo tee "$group/cgroup.procs"
       code=0
       cargo mutants -f <file> --sharding round-robin --shard ${{ matrix.shard }}/8 \
         --baseline=skip --timeout 600 --output "$RUNNER_TEMP" -- --no-fail-fast || code=$?
       cat "$group/memory.events"
       sh scripts/mutants-result.sh "$code" "$RUNNER_TEMP/mutants.out"
   ```

   - The job is red when a mutant survives, also with a timeout in the same shard. Keep `fail-fast: false` of the job `mutants`, so that the other shards continue. The log names each missed mutant and each timeout, and `missed.txt` and `timeout.txt` in the results have the same names.
   - When `oom_kill` is more than 1 at the end, the limit stopped a process of a mutant.
   - Without `--no-fail-fast`, `cargo test` stops at the first test program that fails. Then a test that fails under the load can hide the real catch.
4. **The check of the catches.** Read the failed tests in the log of each caught mutant. A catch is real when a failed test runs the mutated code and its panic comes from the change.
   - A catch only by a test that fails under the load is doubtful. Run that mutant again, or give it a result as a survivor. These tests are SC160, SC168, SC190, SC314, SC319, SC320 and SC329.
   - A timeout is a catch when its log names a test of the mutated code that runs for minutes. With no mutant, each test file takes 65 seconds or less.
   - A process that the memory limit stopped is a catch, as a timeout is: its test runs the mutated code.
5. **The survivors.** A mutant that no test catches gets 1 of 4 results:
   - a new case in the test of its scenario;
   - a fix, when the mutant shows a defect;
   - a simpler line with no mutant, when a part of the line has no effect;
   - an exclusion in `.cargo/mutants.toml`, with its reason.
6. **The proof.** Run each survivor again with only the test file of its new case: `-F` with its place, and `-- --test <file>`. Its log must name the new case.
   - `-F` takes a regular expression, so escape the characters such as `+` and `(`.
   - cargo-mutants 27.1.0 does not apply `-F` or `-E` to a mutant that deletes a field of a struct expression.

## A line with no coverage

Each line with no coverage gets 1 of 3 results:

1. **A test.** A test of an error checks the message of the error.
   - `Sandbox::tmux_before` in `tests/common/mod.rs` puts a tmux into the sandbox that changes the session before 1 call of Loopness: a race of a person or of an other command, for example a pane that opens between 2 tmux commands.
   - A fake `git` in the sandbox can fail 1 command, or be slow.
   - A folder with the mode 0o555 is a folder that Loopness cannot write. The test gives it its mode back.
2. **The removal of the code,** when the case cannot occur: for example, a branch for an error of a function that cannot fail (AGENTS.md rule 8). The comment of the code tells why.
3. **An exception** in `tests/quality.toml`, with its reason: only for code that no test can reach with no change of the program for the test.

## A test that fails some of the time

2 causes from 2026-12-22, which look like a load of the computer:

- **An ignored SIGINT:** a script that starts the tests with `&` gives them an ignored SIGINT, and each program of a test inherits it. `kill -INT` then does nothing. `tests/common/mod.rs` sets the default action of SIGINT before `main` of each test program.
- **A pipe with a second owner, on macOS:** macOS has `pipe2` since version 27.0, but Rust 1.100.1 does not use it there. It makes a pipe in 2 steps. A process that an other thread starts between the 2 steps gets a copy of the pipe. `Command::output` then waits until that process ends, for example the tmux server of a different test, and its text is old. So a wait of a test fails only after a check that started after its limit, as the waits of `Terminal` in `tests/common/mod.rs` do. Loopness itself starts each process through `src/process.rs`, 1 thread at a time (SC579).

## A process that stays after its test

Each test stops its programs. But a process can stay: a person stops the test program, or a program has a defect. Such a process uses memory and processor time until somebody finds it.

**The check:** run `sh scripts/leftovers.sh` after `cargo test --locked`. It works on macOS and Linux.

- With no option, it only lists the leftovers: 1 line for each, with the PID, the start time, the memory and the command. The exit code is 0 with no leftover, and 1 with 1 or more.
- `--stop` stops them, and it lists what it stopped. The exit code is 0 when all are gone.
- `--since 'YYYY-MM-DD HH:MM:SS'` limits both modes to the processes that started at that local time or later. A process below an older leftover belongs to that leftover, so it does not count: if the script stops a new child, the older process can end too.
- A leftover is a tmux server `loopness-test-<pid>-<n>` whose test program `<pid>` does not live, with each program below it. A program of `tests/fixtures/` of this clone is a leftover too, when no living test program and no tmux server is above it.
- An other program that a test started is a leftover when nothing of a living test is above it, and when its command proves the test. `Sandbox` in `tests/common/mod.rs` gives its folder the name `.tmp<inode>-<pid>-XXXXXX`: the inode number of the folder of the clone, and the PID of the test program. The proof is 1 of these:
  - The program or the script is in such a folder, and `<pid>` does not live.
  - The program is in `target/` of this clone, it has a path in such a folder in its arguments, and `<pid>` does not live. An example is `loopness workspace-watch --root <folder>`.
  - The program is in `target/` of this clone, it has a path in a folder `.tmpXXXXXX` in its arguments, and no test program lives on this computer.
- The script does not count a process with no sure proof, for example `loopness board watch` with nothing above it. So a new test uses `Sandbox` for each program that it starts.
- A process gets 5 seconds to end normally. The script does not touch a test run that lives, a different user, or a tmux server with a different name. 1 exception: a program of `tests/fixtures/` that lost its server more than 5 seconds ago counts, also when its test program still lives.
- On a Linux host, the script does not count a process of a container: a PID in its name is a PID of the container. Run the script in the container.
- `sh scripts/quality.sh` runs the check at its end, also when a command failed. It stops the leftovers of its own run, and it only lists the older ones. A leftover does not change its exit code.

**What to do with a result:** a line from your run is a defect of a test or of a fake. Find the cause before you stop the process: its command and its memory help. Then stop it with `--stop --since '<the start of your run>'`. An older line is from a different run: ask the maintainer before you stop it.

**The defect of 2026-12-23:** a fake Claude Code ran for 34 hours after its test. It used 12 hours of processor time and up to 3.8 GB of memory. The cause:

1. Its terminal closed, and a `printf` of the fake failed.
2. `/bin/sh` of macOS (bash 3.2) keeps the text of a failed write in its output buffer. The next `$(...)` writes a copy of that text into its own output.
3. So the fake read its own old text as new input, wrote a longer text, and failed again, with no end.

So a fake that reads and writes in a loop follows 2 rules, as `tests/fixtures/fake-claude.sh` does:

- **It ends when a write fails:** `printf ... || exit 1`.
- **It has a time limit.** The limit of `fake-claude.sh` is 15 minutes. perl sets an alarm, and the alarm stays after `exec`. A child does not get the alarm, so the process that reads the input has its own alarm.

## The coverage build

cargo-llvm-cov builds Loopness with `--cfg coverage`. The profiler runtime writes the coverage of a program when the program exits. 2 cases lost the coverage before S13a:

- **The environment:** some tests clear the environment of Loopness. They now give `LLVM_PROFILE_FILE` on: `Sandbox::command`, `Sandbox::terminal_with` and `profile_variable` in `tests/common/mod.rs`.
- **The stop:** tmux stops a long program with SIGHUP, for example the board loop. `Tmux.attach` replaces its process with `tmux attach-session`. In a coverage build, `src/coverage.rs` writes the coverage first (SC295). A normal build has none of this code.

On SIGHUP and SIGTERM, a thread writes the coverage, and then it ends the program with the signal. The signal handler only keeps the number of the signal and writes 1 byte into a pipe, and the thread waits for that byte. The cause: the profiler runtime calls `malloc`, which is not safe in a signal handler. Until 2026-12-25, the handler wrote the file itself. When the signal came in a call of `malloc`, the handler waited for a lock of its own thread, and the program did not end. Then SC314 failed some of the time in the job `quality`: 13 of 496 runs under load on Linux, and 0 of 774 runs of a normal build.

Before an `exec`, `save` writes the coverage, and no other write starts until the `exec`. From then on, a signal ends the program at once. A signal that came in the write ends the program before the `exec`: else the `exec` stops the thread, and the signal is lost.

## CI

- **The job `quality`** runs `sh scripts/quality.sh` on Linux, on each push to `main` and on each pull request. It has its own workflow, `.github/workflows/quality.yml`, so the README can show its state with the badge of GitHub.
- **The job `coverage-badge`** gives the number of the coverage badge of the README. It runs only after a push to `main`, when the job `quality` passed.
  - `sh scripts/coverage-badge.sh target/quality/lcov.info` makes the JSON of the badge in the job `quality`. The number is the line coverage of all of `src/`: the `LH` records divided by the `LF` records of the report. It is rounded down to 1 decimal, so it is `100%` only when each line has coverage (SC401 to SC403).
  - The job writes the JSON to `coverage.json` on the branch `badges`, and shields.io reads it there. The branch has only this file. The job makes the branch when it does not exist, and it makes no commit when the number did not change. Do not merge the branch, and do not delete it.
  - Only this job has `contents: write`. It runs no code of the repository.
- **The job `mutants`** runs on each pull request, in 8 shards. Each shard runs its part of the mutants of the changed code: `cargo mutants --in-diff`.
  - `scripts/mutants-diff.sh` makes the diff: from the first parent of the test merge commit to that commit. GitHub makes this commit from `main` and the branch, and the run keeps it. So a merge of this or of an other pull request does not change the diff (SC570, SC571).
  - An empty diff fails the job, and so does a commit that is not a merge commit: a pull request always has a change (SC572). A diff with no mutant is not an empty diff, for example a change of only a document: the job passes.
  - Before SC570, the job compared the branch with `main` at the time of its step. Pull request 77 was merged before its shards started. The diff was then empty, and the 8 shards passed with 0 mutants.
  - A surviving mutant fails the job, also when a timeout occurred in the same shard. A timeout alone passes: the mutant made a test hang, so the tests did not pass.
  - `scripts/mutants-result.sh` makes this decision from the exit code of cargo-mutants and its result files. The log names each missed mutant (`MISSED`) and each timeout (`TIMEOUT`) (SC513 to SC515).
  - The exit codes of cargo-mutants 27.1.0 (`src/exit_code.rs` and `src/outcome.rs` of its source):

    | Code | Meaning |
    |---|---|
    | 0 | cargo-mutants missed no mutant, and no timeout occurred. The code is also 0 when the diff or the shard has no mutant, and when the diff is empty |
    | 2 | 1 missed mutant or more, and no timeout |
    | 3 | 1 timeout or more. **The code is also 3 when cargo-mutants missed a mutant** |
    | 4 | The tests failed with no mutant (only with the baseline run of cargo-mutants) |
    | 1, 5, 6, 70 | An error: the arguments, a diff that does not agree with the code, a diff that is not correct, an internal error |

  - The folder `mutants.out` has the files `missed.txt`, `timeout.txt`, `caught.txt` and `unviable.txt`, with 1 mutant on each line. A list with no mutant is an empty file. When the diff has no mutant, there is no folder.
  - cargo-mutants does not read `cfg`. So a mutant of code behind `cfg(windows)` or `cfg(not(unix))` survives on Linux, and the job fails. If your change has such code, add an exclusion with its reason to `.cargo/mutants.toml`, and name it in the pull request.
  - The shards skip the test run with no mutant (`--baseline=skip`), because the job `mutants-baseline` does it 1 time. If a test fails there, GitHub skips the shards (SC516). The cause: a test that fails with no mutant counts as a catch of each mutant.
  - The job `mutants-baseline` has the tmux 3.7c of the shards. The job `checks` has tmux 3.4, so it cannot prove that the tests pass in a shard. The shards start about 6 to 7 minutes later than with no such job.
  - GitHub counts a skipped job as passed for a required check. If a branch rule makes a `mutants` job a required check, make `mutants baseline` a required check too.
  - The results are in the artifacts `mutants-0` to `mutants-7`.
- **The workflow `mutants.yml`** runs the mutants of a change that is in `main` already (SC573). A person starts it by hand with the merge commit of the pull request, for example when the job `mutants` did not end with a result:

  ```sh
  gh pr view <number> --json mergeCommit --jq .mergeCommit.oid
  gh workflow run mutants.yml -f commit=<the 40 characters of the commit>
  gh run list --workflow mutants.yml
  ```

  - The job `the commit` checks the input first. The workflow stops with an error when the text is not a commit ID of 40 characters, when the commit is not a merge commit of a branch or a tag, or when its diff is empty. A pull request that GitHub merged with squash or rebase has no merge commit, so the workflow cannot test it.
  - Then the workflow calls `ci.yml`, so the jobs `mutants-baseline` and `mutants` are 1 time in the repository. They run with the code of the commit, and the jobs `checks` and `leak scan` do not run.
  - The commit can be older than the workflow: `mutants-diff.sh` comes from the commit of the workflow. The other scripts come from the commit that you give, so it must have `scripts/mutants-result.sh` (since 2026-12-21).
  - The workflow has only read permissions. A push to `main` does not stop it. A second start with the same commit stops the first run.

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

**2026-12-17, the end of S13d1,** on macOS with 2 jobs:

| Measure | Value |
|---|---|
| The mutants of `review/` | 906 |
| Pass 1, with the test files of the map | 725 caught, 92 unviable, 25 timeouts and 64 missed, in 2.2 hours. Each timeout is a test of the mutated code that hangs |
| The check of the catches | 4 catches only by a test that fails under the load. Alone, 2 of them were real catches, and 2 were missed |
| Pass 2, with all tests | 61 of the 64 missed again, in 1.9 hours. 3 catches came only from a test of different code |
| The survivors | 66. 59 have a new case, 4 have a simpler line with no mutant, and 3 have an exclusion with its reason |
| The proof | Each new case catches its mutant, with only its test file |

**2026-12-18, the end of S13d2,** on macOS with 2 jobs:

| Measure | Value |
|---|---|
| The mutants of `ui/` | 908 |
| The map by test | 371 tests in 11 minutes. Each test passes alone |
| Pass 1, with the tests of the map | 688 caught, 41 unviable, 48 timeouts and 131 missed, in 30 groups and 5.5 hours. Each timeout is a test of the mutated code that hangs. The guard stopped the tests of 3 mutants for their memory |
| The check of the catches | 7 catches only by a test that fails under the load. Alone, 6 of them were real catches, and 1 was missed |
| Pass 2, with all tests | Only the 7 survivors whose case needs tmux, in 13 minutes. 2 catches came only from a test that fails under the load, in different code |
| The survivors | 132. 119 have a new case, and 11 are gone with 3 simpler changes. 1 moved to `board/` with the code of its line, and 1 has an exclusion with its reason |
| The proof | Each new case catches its mutant, with only its test file. The 94 mutants of the 3 changed functions are caught too |

S13d1 and S13d2 ran each mutant with only the tests that run its lines. A map of the coverage gave these tests: by test file in S13d1, and by test in S13d2. In S13d2, the first run of pass 1 stopped macOS after 4.3 hours. The second run had a guard that stops a process above 2 GB.

**2026-12-18, the end of S13d3,** on Linux in CI (`ubuntu-latest`), with 8 shards and a memory limit of 5 GB:

| Measure | Value |
|---|---|
| The mutants of `src/session/work.rs` | 194 |
| The run, with all tests | 174 caught, 5 unviable, 0 timeouts and 15 missed, in 1.9 hours. The sum of the 8 shards is 855 minutes. The memory limit stopped no mutant |
| The check of the catches | 7 catches only by a test that fails under the load. 5 of them were real catches, and 2 were missed |
| The survivors | 17. 14 have a new case, 2 showed a defect and are gone with its fix, and 1 is gone with a simpler line |
| The proof | Each new case catches its mutant, with only its test file |

**The defects that the mutants found.** The 2,008 mutants of S13d1 to S13d3 showed 1 defect. `work open` of a service in the project root named the managed files of a nested service too (S13d3, SC241).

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
4. **S13d:** the mutants of the code from before the CI job `mutants`, and a test for each mutant that survives. On 2026-12-17, the code has 4,720 mutants (4,492 at S13a). 3 parts ran:
   - **S13d1:** `review/` (906 mutants). **S13d2:** `ui/` (908). **S13d3:** `src/session/work.rs` (194), because it protects the work of a person in a worktree.
   - **Skipped:** the other files of `session/` (642), **S13d4** with `board/` and `messaging/` (928), and **S13d5** with the other modules (1,142). The maintainer decided this on 2026-12-18. The first 2 parts found no defect in 1,814 mutants, and the CI job `mutants` runs the mutants of each change.
   - 1 known mutant stays with no test: `||` to `&&` in `read_input` of `src/board/pane.rs`. With it, the input thread reads a closed terminal again until its program ends.

## The limits

- The coverage is by line. The branch coverage of cargo-llvm-cov needs a nightly Rust.
- The coverage comes from Linux in CI and from macOS on the computer of the maintainer. Code behind `cfg(windows)` has no coverage line, so it passes the check.
- The CI job `quality` has tmux 3.7c, and the job `checks` has the tmux of Ubuntu (3.4): the tests of the job `checks` run the code for an older tmux with a real older tmux.
- The tests with a folder or a file that Loopness cannot read or write (SC301, SC307, SC308, SC319, SC334, SC345, SC350, SC352, SC353, SC362) fail when the tests run as root: root can write each file.
- In a coverage build, a program that gets SIGHUP or SIGTERM runs until its thread wrote the coverage. A normal build ends at once.
- cargo-mutants does not change the files of `tests/`. So hand mutants prove the check itself (SC291 to SC294 and SC297).
