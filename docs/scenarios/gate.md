# Scenarios: the gate

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/gate.rs`. SC200 runs on each system. The other tests run on Linux and macOS: their profile commands are `sh` commands that print a fixed output.

- `loopness gate SERVICE [--base REF] [--only CHECKS] [--out DIR] [--json]` runs the tool checks of a review, with no AI (decision D11). The checks are the commands `lint`, `format`, `types` and `tests` of the service profile. The coverage check comes in S10.
- Each check runs as `sh -c '<command>'`, in the place of the exec mode of the service (`docs/scenarios/exec.md`). The checks run at the same time.
- **The changed lines:** the lines that `git diff -U0` adds or changes in the service folder, against the merge base of `<base>` and `HEAD`, and each line of a file that git does not track and does not ignore. The default base is `HEAD`. A change of the base branch after the start of the work is not a change of the work. A moved file keeps its old lines.
- **A location:** a file of the service and a line, in the output of a check. The forms are in SC200. A path names a file of the service in these cases:
  - its path from the service folder, or from the root of the repository;
  - on this computer, an absolute path in the service folder;
  - in a container (`docker-exec` or `compose-run`), an absolute path whose end is the path of the file.
- **A finding** is the file, the line and the text of the output line. When the output line has only the location, the text is the line before it, as in ` --> path:line:col`.
- **The status of a check:**
  - `fail`: a location on a changed line, or a file with no line that is new. For the tests: an exit code that is not 0.
  - `error`: the time limit, or an exit code that is not 0 with no location in the output: the tool stopped.
  - `missing`: exit 127 with 1 line of output: the shell did not find the tool.
  - `skip`: no command; or no changed file and no deleted file (not for the tests).
  - `pass`: the other cases.
- **The lists for the reviewer:** they do not make the gate red.
  - A location on an other line of a changed file, or a file with no line that is not new, goes to "other lines of the changed files".
  - A location in an other file goes to "other files". It can be old code, or an effect of the change, for example a caller of a changed function.
- **The verdict:** `red` (exit 3) when a check is `fail`, else `incomplete` (exit 4) when a check is `error`, else `green` (exit 0). When the gate cannot run, the exit code is 2.
- **The time limit:** 1800 seconds for each check. The checks run at the same time, and a check can wait for a lock of an other check. A test gives a smaller limit with `LOOPNESS_GATE_TIMEOUT`.
- **After the end of a check,** the gate stops each process that the check left in its process group. It reads the rest of the output for 2 seconds at most.
- **The limits:**
  - In a container, the time limit stops the `docker` program on this computer, not the process in the container.
  - When a person or a CLI stops the gate, the checks continue to their end.
  - A path with a space is not a location.

## Scenarios

### SC198 — A green gate

Given the service `api` with a committed file `old.py` and a changed file `calc.py`, the lint command that reports `old.py:2:1: E1 old problem` with exit 1, and a tests command that passes
When the person runs `loopness gate api`
Then the exit code is 0, and the report says `GREEN`
And lint is `pass` with 1 location in other files, and the tests are `pass`
And the list "other files" has `old.py:2: E1 old problem`

### SC199 — A problem on a changed line

Given the service `api` with a change of line 3 of `calc.py`, a move of `old.py` to `pkg/old.py` with no other change, and a change of lines 1 and 5 of `notes.txt`, where the new line 1 is `++ counter`
And the lint command reports `calc.py:3:1: E1 new problem`, `calc.py:1:1: E2 near problem`, `pkg/old.py:2:1: E3 moved problem` and `notes.txt:5:1: E4 line five`
When the person runs `loopness gate api`
Then the exit code is 3, and the report says `RED`
And the findings of lint have `calc.py:3: E1 new problem` and `notes.txt:5: E4 line five`: the file, the line, and the text of the output line without the location at its start
And `calc.py:1` is in the list for the reviewer, not in the findings
And `pkg/old.py:2` is not a finding: a moved file keeps its old lines

### SC200 — The forms of a location

Given the real output of each check tool of the 5 language packs, in `tests/fixtures/gate/` (`docs/pack-checks.md` gives the versions)
When the gate reads each output, in a folder with the files of that output
Then each output gives its files and its lines:
- `path:line:col` and `path:line:` (ruff in concise form, mypy, go vet, go build);
- ` --> path:line:col` (ruff check, cargo clippy, cargo check), and the first hunk of each file of `ruff format --check`;
- `path(line,col)` (tsc), and `path:[line,col]` (Maven), each error 1 time;
- a line with only a path, then rows `line:col` (ESLint);
- `Diff in path:line:` with a diff below it: the `-` lines of the diff (cargo fmt);
- a unified diff: the `-` lines of each hunk (`ruff format --diff`, `gofmt -d`);
- a short line that ends with a path, with no line (prettier, gofmt -l), but only when the output gives no line for that file
And a `(` in a path, as in `app/(auth)/page.tsx(2,5)` and `src/file(1).py:3:1`, does not stop the read
And on this computer, an absolute path out of the service folder is not a location; in a container, the end of the path names the file
And a path from the root of the repository names the file of a service in a subfolder
And a version, a URL, a folder and a path that is not a file of the service are not a location

### SC201 — A file with no line

Given the service `api` with a change of `calc.py` and a new file `new.py`, and the format command that prints `[warn] calc.py` and `[warn] new.py` with exit 1
When the person runs `loopness gate api`
Then the exit code is 3: `new.py` is a finding of format
And `calc.py` is in the list for the reviewer

### SC202 — The tests fail

Given the service `api` with a change, and the tests command that prints 50 lines, then `1 failed, 4 passed`, with exit 1
When the person runs `loopness gate api`
Then the exit code is 3, and tests is `fail` with the summary `1 failed, 4 passed`
And the report has the last 40 lines of the output

### SC203 — An incomplete gate

Given the service `api` with a change, the types command that prints `internal error` with exit 2, and the lint command `nosuchtool .`
When the person runs `loopness gate api`
Then the exit code is 4, and the report says `INCOMPLETE`
And types is `error`, and lint is `missing`
And with `LOOPNESS_GATE_TIMEOUT=1`, a tests command that runs 30 seconds is `error` after about 1 second, and its process stops
And a tests command that prints a test result, then runs a script that is not there (exit 127), is `fail`
And a tests command that leaves a process with the output open, in its process group or in a group of its own, ends in less than 6 seconds

### SC204 — Skip

Given the service `api` with no format command and with no change
When the person runs `loopness gate api`
Then format is `skip`: no command, and lint and types are `skip`: no changed file
And the tests run
And `--only tests` runs only the tests, and `--only nothing` fails with the exit code 2 and names the checks
And when the change only deletes a file, lint runs

### SC205 — The report files and the base

Given the service `api` with 2 commits, and the lint command that reports a problem on a line that the last commit changed
When the person runs `loopness gate api --base HEAD~1 --out DIR`
Then the exit code is 3, and the output is 1 line with the verdict and the path of `DIR/gate.md`
And `DIR/gate.md` has the report, and `DIR/gate.json` has the verdict, the changed files and each check
And `loopness gate api --json` prints the same data
And with a base branch that changed `old.py` after the start of the work, `--base` that branch gives no finding in `old.py`

### SC206 — The exec mode

Given the service `worker` with `exec = "docker-exec"` and `container = "jobs"`, a fake `docker` program, and a change of `calc.py`
When the person runs `loopness gate worker`
Then docker gets `exec jobs sh -c` with the command of each check
And the location `/srv/app/calc.py:2:1` of the container matches the changed line 2 of `calc.py`

### SC207 — The gate cannot run

Given a project with the services `api`, `docs` with no git repository, and `worker` with a container that does not run
When the person runs `loopness gate nothing`, `loopness gate docs` and `loopness gate worker`
Then each run fails with the exit code 2
And the errors name the services, the folder with no git repository, and the container that does not run
