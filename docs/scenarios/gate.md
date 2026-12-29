# Scenarios: the gate

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/gate.rs`. SC200 runs on each system. The other tests run on Linux and macOS: their profile commands are `sh` commands that print a fixed output.

- `loopness gate SERVICE [--base REF] [--only CHECKS] [--out DIR] [--json]` runs the tool checks of a review, with no AI (decision D11). The checks are the commands `lint`, `format`, `types` and `tests` of the service profile, and the CRAP check of S10a ("The CRAP check (S10a)" below).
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
- **The queue:** a gate that runs tests can wait before its first check ("The queue of the gates" below).
- **The limits:**
  - In a container, the time limit stops the `docker` program on this computer, not the process in the container.
  - When a person or a CLI stops the gate, the checks continue to their end.
  - A path with a space is not a location.

## Scenarios

### SC198 — A green gate

Given the service `api` with a committed file `old.py` and a changed file `calc.py`, the lint command that reports `old.py:2:1: E1 old problem` with exit 1, and a tests command that passes
When the reviewer runs `loopness gate api`
Then the exit code is 0, and the report says `GREEN`
And lint is `pass` with 1 location in other files, and the tests are `pass`
And the list "other files" has `old.py:2: E1 old problem`

### SC199 — A problem on a changed line

Given the service `api` with a change of line 3 of `calc.py`, a move of `old.py` to `pkg/old.py` with no other change, and a change of lines 1 and 5 of `notes.txt`, where the new line 1 is `++ counter`
And the lint command reports `calc.py:3:1: E1 new problem`, `calc.py:1:1: E2 near problem`, `pkg/old.py:2:1: E3 moved problem` and `notes.txt:5:1: E4 line five`
When the reviewer runs `loopness gate api`
Then the exit code is 3, and the report says `RED`
And the findings of lint have `calc.py:3: E1 new problem` and `notes.txt:5: E4 line five`: the file, the line, and the text of the output line without the location at its start
And `calc.py:1` is in the list for the reviewer, not in the findings
And the list for the reviewer has its note before the items: a problem there can be an effect of the change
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
And the text of a location is the text after it, or the line before ` --> path`
And a location after a first word that is not `-->` gets the full line as its text

### SC201 — A file with no line

Given the service `api` with a change of `calc.py` and a new file `new.py`, and the format command that prints `[warn] calc.py` and `[warn] new.py` with exit 1
When the reviewer runs `loopness gate api`
Then the exit code is 3: `new.py` is a finding of format
And `calc.py` is in the list for the reviewer

### SC202 — The tests fail

Given the service `api` with a change, and the tests command that prints 50 lines, then `1 failed, 4 passed`, with exit 1
When the reviewer runs `loopness gate api`
Then the exit code is 3, and tests is `fail` with the summary `1 failed, 4 passed`
And the report has the last 40 lines of the output

### SC203 — An incomplete gate

Given the service `api` with a change, the types command that prints `internal error` with exit 2, and the lint command `nosuchtool .`
When the reviewer runs `loopness gate api`
Then the exit code is 4, and the report says `INCOMPLETE`
And types is `error`, and lint is `missing`
And a types command that a signal stops is `error`: "the tool stopped with exit -1"
And with `LOOPNESS_GATE_TIMEOUT=1`, a tests command that runs 30 seconds is `error` after about 1 second, and its process stops in 5 seconds at most (a zombie that waits for its new parent is stopped)
And a tests command that prints a test result, then runs a script that is not there (exit 127), is `fail`
And a tests command that leaves a process with the output open, in its process group or in a group of its own, ends in less than 6 seconds
And the gate reads the output for 2 seconds after the end of the check
And so `6 passed`, which the process of its own group prints 0.5 seconds after the end, is the result

### SC204 — Skip

Given the service `api` with no format command and with no change
When the reviewer runs `loopness gate api`
Then format is `skip`: no command, and lint and types are `skip`: no changed file
And the tests run
And `--only tests` runs only the tests, and `--only nothing` fails with the exit code 2 and names the checks
And when the change only deletes a file, lint runs

### SC205 — The report files and the base

Given the service `api` with 2 commits, and a lint command of 0.3 seconds with a problem on a line that the last commit changed
When the reviewer runs `loopness gate api --base HEAD~1 --out DIR`
Then the exit code is 3, and the output is 1 line with the verdict and the path of `DIR/gate.md`
And `DIR/gate.md` has the report, and `DIR/gate.json` has the verdict, the changed files and each check
And `DIR/gate.json` has the time of each check in seconds with 1 decimal: 0.3 or more for lint
And `loopness gate api --json` prints the same data
And with a base branch that changed `old.py` after the start of the work, `--base` that branch gives no finding in `old.py`

### SC206 — The exec mode

Given the service `worker` with `exec = "docker-exec"` and `container = "jobs"`, a fake `docker` program, and a change of `calc.py`
When the reviewer runs `loopness gate worker`
Then docker gets `exec jobs sh -c` with the command of each check
And the location `/srv/app/calc.py:2:1` of the container matches the changed line 2 of `calc.py`

### SC207 — The gate cannot run

Given a project with the services `api`, `docs` with no git repository, and `worker` with a container that does not run
When the reviewer runs `loopness gate nothing`, `loopness gate docs` and `loopness gate worker`
Then each run fails with the exit code 2
And the errors name the services, the folder with no git repository, and the container that does not run

## The CRAP check (S10a)

The tests of SC255 and SC256 are in `tests/crap.rs`, and they run on each system. The tests of SC257 to SC260 are in `tests/gate.rs`.

- **CRAP** = CC² × (1 − cov)³ + CC, for each function. CC is the cyclomatic complexity, and cov is the coverage of the function, from 0 to 1. A function above the limit gets the mark `!`. The limit is `[crap] limit` in `loopness.toml`, with the default 10.
- **The CC** comes from the rules of `[languages.complexity]` in `assets/catalog/languages.toml`. Loopness reads the file with tree-sitter. CC = 1 + the sum of the weights of the decision nodes in the function. The nodes of a nested function count only for that function.
- **The name** of a function is its `name` field. Else the function is the `value` or the `right` field of a node, and the `name`, `key`, `left` or `pattern` field of that node names it: `const price = (item) => ...`. A list of 1 value can be between them (Go: `price := func...`). Else the name is `<anonymous>`: a function in the arguments of a call has no name. The names of the scopes and of the functions around it come first, with a `.`: `Cart.add`, `total.price`. These field names are the same in each grammar of Loopness.
- **The coverage** comes from the coverage report of the tests check. Loopness finds the format from the content: LCOV, Cobertura XML, JaCoCo XML or the Go profile.
  - Each line of the report is 1 unit, and each branch is 1 unit. A block of the Go profile is its number of statements, as the percent of `go test`. The coverage of a function is its covered units divided by all its units.
  - A unit belongs to the innermost function whose body contains it. The body starts at the `body` field of the function: so the `def` line of Python, which runs at import, is not a line of the function.
  - A function with no unit is `n/a`.
- **A path of the report names a file of the service** (`git ls-files` of the service folder, with the files that git does not track and does not ignore):
  - An absolute path of a file in the service folder on this computer names that file. Then the report is of this computer, and no other path counts.
  - Else 1 run of a tool has 1 base: the start of each path. A path is the base, then the path of a file from the service folder (a relative path, a container path, a Go module path), or from the root of its repository (the report of a tool in the root of a repository with more than 1 service). A JaCoCo package path is the end of the path of a file, and the start of that file path is the base.
  - Each path votes for each base with which it names a file of the service. The base with the most votes wins. For the same number of votes, a base with the path of the service in its repository wins, then the longer base.
- **The tests check and the report:**
  - When the profile has `coverage` and `coverage_report`, the tests check runs the `coverage` command, not the `tests` command. So the tests run 1 time.
  - The command runs in a subshell. After exit 0, the shell prints a mark line and the content of `coverage_report`, from the folder where the command started: a `cd` in the command does not change it. This works in each exec mode: a `compose-run` container ends after the command.
  - The tests check reads only the output before the mark.
  - The file `coverage_report` is not a changed file of the gate, also when git does not ignore it: the gate writes it. `loopness review start` does not count its lines.
- **The rows:**
  - Each function of a changed file that has a changed line gets a row. Each function of a new file gets a row.
  - A file of `skip_files` or `skip_folders` (a test file, a migration) gets no row.
  - A changed file that the report does not list gets `n/a` rows "not in the coverage report", but only when a folder above it, below the service folder, has a file of the report.
- **ΔCC** compares the CC with the CC of the same function at the merge base: `new`, `+n`, `0` or `-n`. The same name and the same number of earlier functions with that name make the same function. A moved file has `new` rows.
- **The status of `crap`:**
  - `skip`: no `coverage` command or no `coverage_report`; the tests check did not run; the tests did not pass; or no changed file with complexity rules.
  - `error`: the report is not there, its format is not known, it lists no file, or it names no file of the service.
  - `pass`: the table. `crap` is never `fail`: the no-growth rule is a judgment of the reviewer.
- **The table** has the highest CRAP first, and the `n/a` rows last. It has 50 rows at most, and then the line `<n> more rows are not in the table.` Its summary line counts each row: `<n> changed functions. Above <limit>: <n>. No coverage data: <n>. CC above <limit> and new or increased: <n>.` `gate.json` has the same 50 rows.
- **The limits:**
  - The coverage is by line: a unit on the line where the body of a function starts belongs to that function, the innermost. Only the Go profile gives the column of a block, so in Go the unit belongs to the function whose body contains its column.
  - So a Python function on 1 line, or a lambda in a variable of a module, gets the line that runs at import: it looks covered.
  - A Python `match` with no `case _` arm gets 1 less than McCabe. The rule "arms - 1" needs a default arm. A guard of a Rust match arm counts only its operators.
  - The rows of a Rust test module in a source file are rows.
  - A function that only loses lines has no changed line, so it gets no row.

### SC255 — The CC of each language

Given a source file of each grammar (python, typescript, tsx, javascript, rust, go and java) in `tests/fixtures/crap/`, with a plain function, a nested function, a method, a function in a variable and a multi-way branch
When Loopness reads each file with the rules of `languages.toml`
Then each function has its name, its first line, its last line and its CC: for example `grade` 3, `Cart.kind` 3 and `total.price` 2 in Python
And a declaration with no body, for example an abstract method, is not a function
And a Java lambda in the arguments of `forEach` is `<anonymous>`, not `forEach`
And each node kind of the rules is a node kind of its grammar

### SC256 — The coverage of each function

Given the real reports of `tests/fixtures/crap/` with their source files: Cobertura of coverage.py, LCOV of vitest and of cargo llvm-cov, the Go profile and JaCoCo XML
When Loopness reads each report for the files of the service
Then each function has its coverage: for example `grade` 77.8% and `unused` 0% in Python, and in Go `Apply` 80% (4 of 5 statements) and `Apply.double` 0%, where the block `double := func...` that ran and the body of `double` that did not run are on 1 line
And the container path `/srv/calc/src/calc.rs`, the Go path `example.com/calc/calc.go` and the JaCoCo path `com/example/Calc.java` name the files of the service
And in an LCOV report of the root of a repository with `packages/api/src/index.ts` (100%) and `packages/web/src/index.ts` (0%), the file `src/index.ts` of the service `packages/api` gets 100%
And in a report of this computer, the absolute path in the service folder names the file
And the paths out of the service folder do not count, also when 2 of them have 1 base
And in a report of a container with `/app/main.py` and `/app/app/main.py`, `/app/main.py` is `main.py` of the service, not `app/main.py`
And a report of an unknown format is an error with its first line, and a report with no file is an error

### SC257 — The CRAP check of the gate

Given the service `api` with the commands `tests` and `coverage`, and `coverage_report = "coverage.xml"`, where `coverage` writes a Cobertura report
And a change that adds the function `risky` with CC 6 and no coverage, adds 1 `if` to the function `grade`, changes a line of `same` with no change of its CC, and removes 1 `if` from `keep`, where the report has no line of `same` and `keep`
When the reviewer runs `loopness gate api --out DIR`
Then the exit code is 0, and the report says `GREEN`: `crap` never makes the gate red
And `crap` is `pass`, and the tests check ran the `coverage` command, not the `tests` command
And `DIR/gate.md` has the table in this order: `risky` with the mark `!` and `new`, `grade` with `+1`, then the `n/a` rows "no coverage lines" `keep` with `-1` and `same` with `0`, and the summary line
And `DIR/gate.json` has the rows of `crap`
And git does not ignore `coverage.xml`, but the next gate has only `calc.py` in its changed files
And the getter and the setter of a property have the same name `Shape.size`
And when the setter gets 1 more `if`, its ΔCC is `+1`: it compares with the setter at the merge base

### SC258 — The files of the table

Given the service `api` with `app/calc.py` and `scripts/calc.py`, where the report of coverage.py with `--cov=app` lists `app/calc.py` as `calc.py` in the `<source>` folder `app`
And a change of `app/calc.py`, of the test file `app/tests/test_calc.py` and of `scripts/tool.py`, and a new file `app/extra.py` that the report does not list
When the reviewer runs `loopness gate api`
Then `app/calc.py` has rows, and the test file has no row
And `app/extra.py` has an `n/a` row with "not in the coverage report"
And `scripts/tool.py` has no row: no file of the report is in a folder above it
And the migration `app/migrations/0002_data.py` has no row
And with 55 more new functions in `app/many.py`, the table has 50 rows and the line `7 more rows are not in the table.`, and the summary counts 57 functions
And a table of exactly 50 rows has no line of more rows

### SC259 — The skips and the error of crap

Given the service `api` with a change of `calc.py`
When the profile has no `coverage_report`
Then `crap` is `skip`, and the tests check runs the `tests` command
And with no `coverage_report`, a line of the output like the mark line of the report does not cut the output
And when the tests fail, `crap` is `skip`
And `loopness gate api --only crap` gives `crap` `skip`: the tests check did not run
And a `coverage` command with `cd sub` and `coverage_report = "sub/coverage.xml"` gives `crap` `pass`
And a report that names no file of the service gives `crap` `error` with its first path
And when the `coverage` command writes no report file, `crap` is `error`, and the verdict is `INCOMPLETE`

### SC260 — The limit and the profile

Given the service `api` with the function `risky` of CRAP 42
When the project has `[crap] limit = 42`
Then the function has no mark: its CRAP is not above the limit, and the summary says `Above 42: 0`
And `CC above <limit> and new or increased` counts a function that is new or whose CC grew
And with the limit 10, it counts a new CC 11 and a CC from 11 to 12
And it does not count a new CC 10 or a CC from 12 to 12
And `loopness service set api --coverage-report coverage.xml` writes `coverage_report` in `[services.checks]`
And `loopness info` shows the coverage report of `api` and the CRAP limit

### SC279 — A sandbox blocks Docker

In the loop of S11b, the sandbox of Codex blocked Docker, and `loopness gate` said that the container does not run. Docker 29.8.0 gives "permission denied while trying to connect to the docker API at <socket>" for a blocked socket, and "no such object: <name>" for a container that does not exist.

Given the service `worker` with `exec = "docker-exec"` and `container = "jobs"`, and a `docker` that gives "permission denied while trying to connect to the docker API at unix:///srv/docker.sock"
When the reviewer runs `loopness gate worker`
Then the gate fails with the exit code 2, and the error has the text of docker
And the error does not say that the container does not run
And with a `docker` that gives "Error: no such object: jobs", the error says that the container `jobs` of `worker` does not run

### SC322 — The edges of the forms

Given a service with the file `src/calc.py`
When the gate reads the output of a tool at the limits of its forms
Then an escape sequence with no `[`, `(` or `)` goes from the text with its next character
And the character set `ESC ( B` of `tput sgr0` goes from the text
And a line 0 is not a line: `src/calc.py:0:1:` gives no location
And a path of a container whose end is no file of the service gives no location
And below a path line, a row of a different form ends the rows `line:col`: also `4:x`, with a column that is not a number
And `path:line:` with a diff below it gives the line of each `-` line and of a `+` line with no `-` line before it
And 2 `-` lines one after the other give 2 lines
And `path:line:` with no diff below it gives its line
And `-` lines below a location with text after it, or below a location with no `:` after it, are not a diff
And a unified diff with a hunk with no count, or with a hunk that only adds, gives its line
And a unified diff with 2 hunks gives the line of each hunk
And a unified diff with no hunk, or with a hunk header that is not valid, gives no location
And a line of more than 3 words that ends with a file and has no line gives no location

### SC323 — The edges of the reports and the rules

Given the coverage reports and the complexity rules at their limits
When Loopness reads them
Then an XML text that is not Cobertura or JaCoCo is not a report
And an LCOV `DA` line or `BRDA` line that is not valid counts nothing
And a line of a Go profile that is not valid counts nothing
And Cobertura with 2 sources keeps the paths of the report
And in Cobertura with 1 source and a new line after `</source>`, a relative path starts at the source, and an absolute path stays
And a JaCoCo class of the default package has no folder
And the path of a JaCoCo class of a package is the package and the file name
And a grammar that Loopness does not have gives an error
And the skip pattern `*.test.*` skips `src/calc.test.ts`, not `src/calc.ts`
And the skip pattern `conftest.py` skips only that name
And a changed file that is not UTF-8 gets no CRAP row

### SC324 — The edges of the gate command

Given the service `api` with a `lint` command
When the reviewer runs `loopness gate api` at its limits
Then a change of a file with no newline at its end gives its new lines
And the same finding 2 times shows 1 time
And the report keeps 300 characters of a text: 2 findings whose texts differ after them show 1 time
And `--only ,` and a base that is not a commit each give an error with the exit code 2
And a base with no history in common with `HEAD` gives an error with the exit code 2
And a report folder that Loopness cannot make, or a `gate.md` or `gate.json` that it cannot write, gives an error
And when `sh` is not on the `PATH`, the gate tells that it cannot start `sh`

### SC325 — The CRAP check with no row

Given the service `api` with a coverage report
When a change has no file with complexity rules
Then `crap` is `skip` with the cause "no changed file with complexity rules"
And when the changed file has no function, `crap` passes with no table

## The queue of the gates

More reviews at the same time start more full test suites at the same time, and they can use all the memory of the computer. So the test runs of the gates wait for each other. A review never waits, only its gate. SC637, SC639, SC641 and SC644 have their tests in `tests/gate.rs`, and SC636, SC640, SC642, SC643 and SC644 in `tests/reviewers.rs`. SC638 has its tests in `tests/reviewers.rs`, `tests/board.rs` and `tests/ship.rs`.

- **`[reviewers] gate_limit`** (default 2) is the most gates of the computer that run their tests at the same time. 0: no limit.
- **Who takes a place:** each `loopness gate` that runs the check `tests`. A gate with `--only` and no `tests`, or a service with no tests command, takes no place.
- **The count:** the gates of the user account on this computer that have a place, of each project and each session. A gate waits while the count is `gate_limit` of its own project or more. A gate with `gate_limit = 0` does not wait, but it has a place and it counts.
- **The place** is a lock of the system on a file `place-<n>.lock` in the folder `gates/` beside the project registry. The system releases it at the end of the process, also after `kill -9`. The checks of the gate do not get it. The lock of `turn.lock` lets only 1 gate at a time count and take a place. When a different process has it for more than 1 second, the gate waits as for a place. A gate with `gate_limit = 0` does not use `turn.lock`.
- **An error of a lock** is not a taken place. Then the gate runs with no wait, as with no lock folder (SC641).
- **The time of the wait** is before the first check and before the clock of the gate.
- **The waiting gate** prints 1 line on stderr, and it looks for a free place each second. Which gate gets the place is not fixed when more than 1 gate waits.
- **In parts mode,** the runner gives the gate a file name in `LOOPNESS_GATE_WAIT`: the file is there while the gate waits. The step `gate` of `state.json` keeps the status `running`, and its `detail` is `waits for a free place`. A new status word would end `review wait-gate` with the exit code 0, as for a green gate.
- **The end of the wait with no place:** the stop file of the runner (`LOOPNESS_GATE_STOP`), or the end of the pane of the agent that started the gate itself. The gate asks tmux for that pane each second. An error of tmux is no answer, and the gate waits on. After 10 errors in a row, the server is gone, and the wait ends. A gate of the runner uses no pane.
- **The reviewer that started the gate itself** gets the time of the wait into the pane option `@loopness-gate-waited`, each second. The board reads it (`docs/scenarios/board.md`, "A stuck reviewer").

### SC636 — A third gate waits

Given the default `gate_limit`, and 2 gates that run their tests: 1 in this project and 1 in a different project
When the gate of a third review starts
Then it prints 1 line on stderr: `gate api: waits for a free place. 2 gates run on this computer.`
And the output of `--json` is only JSON
And the gate row of the review box and `loopness review status` show `waits for a free place`
And `loopness review wait-gate` says it too, and gives the exit code 5
And when 1 of the 2 gates ends, the third gate runs and gives its verdict

### SC637 — A gate that is killed

Given `gate_limit = 1`, a gate that runs, and a gate that waits
When a person kills the process of the first gate with `kill -9`
Then the second gate runs, with no other step of a person, also while the test process of the first gate still runs

### SC638 — The wait costs no time

Given a gate that waits longer than `part_timeout_minutes` and `idle_minutes`
When it gets its place and runs
Then no part of its review has the status `timeout`
And the Architect got no `REVIEWER IDLE`, in parts mode and in solo mode, and the idle time starts again at the end of the wait
And the time of the gate in `gate.json` and in the box does not have the wait in it

### SC639 — A gate that does not wait

Given `gate_limit = 1` and a gate that runs its tests
When `loopness gate api --only lint` starts, or a gate of a project with `gate_limit = 0`, or a gate of a service with no tests command
Then it runs at once
And the gate with `gate_limit = 0` counts: a gate of a project with `gate_limit = 2` waits for a place

### SC640 — A stop during the wait

Given a review whose gate waits
When the reviewer closes, the lead runs `loopness review stop`, or the session stops
Then the gate ends, no check of it starts, and no process stays
And a gate that the reviewer started itself in solo mode ends too, when the pane of the reviewer is gone

### SC641 — No lock folder

A sandbox of an AI agent CLI can give no write access to the home folder.

Given a config folder of Loopness in which the gate cannot write
When a gate starts
Then it runs with no wait, and it gives 1 note on stderr with the cause

### SC642 — A short error of tmux during the wait

Given a gate that the reviewer started itself, and that waits
When tmux gives an error for 3 seconds, and then works again
Then the gate still waits, and the time in `@loopness-gate-waited` goes on
And when the session stops and its tmux server ends, the gate ends with the exit code 2

### SC643 — A gate of the runner uses no pane

A job of tmux 3.7c has the environment of a session, so the runner has `LOOPNESS_AGENT=architect`.

Given a review in parts mode whose gate waits
When the pane of the Architect closes
Then the gate still waits, and the pane of the Architect never had the option `@loopness-gate-waited`

### SC644 — A process keeps the lock of the queue

A process that stopped in the middle of its work, for example after Ctrl-Z, can keep `turn.lock`.

Given a process that has `turn.lock`
When a gate starts
Then it prints 1 line on stderr: `gate api: waits for a free place. A different process has the lock <path of turn.lock>.`
And when the process gives the lock back, the gate runs
And a gate with `gate_limit = 0` runs at once
And in parts mode, the step `gate` has the detail `waits for a free place`, and `loopness review stop` ends the gate
