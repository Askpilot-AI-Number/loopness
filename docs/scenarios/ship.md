# Scenarios: the ship loop

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/ship.rs` (Linux and macOS). They use real git repositories with a local bare repository as `origin`, and a `gh` program of the test: no test goes to GitHub.

The ship loop is: commit, pull request, GitHub checks, fix tasks, merge. The key `ship` of `[git]` selects the way (SC438):

| Value | The way |
|---|---|
| `person` | The person commits and merges. This is the default. |
| `ask` | After a review verdict SHIP, the Architect asks the person. A "yes" starts the ship loop for that task. |
| `auto` | After a review verdict SHIP, the Architect starts the ship loop at once. |

For Loopness, `ask` and `auto` are the same: it cannot see a "yes" in the chat.

- **The ship dispatch** is a message to a service whose first word is the skill call of `shiploop`, in the form of each CLI of the catalog: `/shiploop`, or `$shiploop` for Codex (SC462). SC439 to SC445 of `docs/scenarios/messaging.md` have its rules. A broadcast cannot have it (SC459). It sets the `ship` tasks of the service to `pr`. `loopness board set <id> pr` has the same conditions (SC460).
- **The watch** of the board reads the pull request of each `pr` task, 1 time in 30 seconds at the most. SC446 to SC451, SC457 and SC463 of `docs/scenarios/board.md` have its messages, and SC464 has its time.
- **The target branch** is the integration branch of the git flow, else the release branch.
- **The pull request of a service** is the pull request of the branch of its folder: the open one, else the newest. gh 2.100.0 gives it (checked on 2026-12-20).
- `LOOPNESS_PR_PERIOD` gives a different time between 2 reads, and `LOOPNESS_PR_CHECKS_WAIT` gives a different time for a pull request with no check, in seconds. The tests use them.

## Scenarios

### SC452 — The merge

Given `ship = "ask"`, B1 of `api` with the status `pr`, and the open pull request 12 from `feat/x` into `main` with each check passed
And the folder of `api` is on `feat/x` at the head commit of the pull request, with no uncommitted file
When the Architect runs `loopness pr merge api`
Then the exit code is 0, and `gh` merges the pull request 12 with a merge commit and deletes the branch
And the folder of `api` is on `main` at the merge commit, and the local branch `feat/x` is gone
And B1 is `done`, with the note `merged <commit>, pull request 12`
And the loop log has 1 line, and the output names the merge commit
And in the integration flow, the base is the integration branch, and B1 is `integrated`
And a pull request with no check (SC449) merges too
And for a pull request that a person merged (SC450), the command does only the local steps, and B1 is `done`

### SC453 — The merge refuses

Given the state of SC452, with 1 difference in each case
When the Architect runs `loopness pr merge api`
Then the exit code is 2, no merge runs, B1 keeps the status `pr`, and the error gives the cause
And the cases are: a check failed, a check still runs, `ship` is `person`, the caller is the agent `api`, `api` has no `pr` task, the folder of `api` has an uncommitted file, GitHub reports a conflict

### SC454 — `pr status`

Given B1 of `api` with the status `pr`, and the pull request 12 with the checks `tests` (failure) and `lint` (success)
When the Architect runs `loopness pr status api`
Then the output has the number and the URL of the pull request, its head commit, each check with its result, and if GitHub can merge it
And the exit code is 0
And a check name with a newline stays in 1 line
And with no pull request for the branch, the exit code is 2, and the error names the branch
And with no service in the command, the output has each service with a `pr` task, and the exit code is 0, also when a branch has no pull request
And with no `pr` task, the output says so, and the exit code is 0

### SC456 — The edges of the merge

Given the state of SC452, with 1 difference in each case
When the Architect runs `loopness pr merge api`
Then the command refuses with the exit code 2, and no merge runs, in these cases: the branch has no pull request, a person closed the pull request, its base is not the target branch, the HEAD of the folder is not its head commit, it has 0 checks and the 120 seconds did not pass, the config has no such service
And it refuses a pull request that cannot have the work of a `pr` task (SC457), also when a person merged that pull request and the folder is clean, and the task keeps the status `pr`
And when `gh` refuses the merge, the exit code is 2, the error has the text of `gh`, and B1 keeps the status `pr`
And when `gh` merges and then fails, the command does the local steps, and B1 is `done`
And when a local step fails after the merge, the exit code is 2, and the error says that the pull request is merged
And a second run, also with the folder on `main` already, does the steps that stay, and B1 is `done`
And a task whose folder had no commit at the status `ship` merges too
And the board does not send `MERGED` for a merge of the command

### SC461 — The merge in a work and in a shared repository

Given the repository `backend` with the services `api` and `worker`, and a board file in which B1 of `api` has the status `pr`
When the Architect runs `loopness pr merge api`
Then the exit code is 2, no merge runs, `gh` gets no call, the checkout does not change, and the error says that `api` and `worker` are in 1 repository
And in the session of a work, the exit code is 2, and the error says that the ship loop does not run in a work

### SC465 — The merge with the folder on an other branch

Given the state of SC452, after the board read the pull request 12 of `feat/x`
And the folder of `api` is on the branch `feat/y` at the same commit, and `feat/y` has no pull request
When the Architect runs `loopness pr merge api`
Then the exit code is 2, and `gh` gets no merge call
And the error says that the branch `feat/y` of `api` has no pull request
And B1 keeps the status `pr`

## The ship way of 1 session

`loopness --ship <person|ask|auto>` gives the session its own ship way. It goes with `--project`, `--no-attach` and `--new`, and not with `--stop`, `--close` and `--work`. loopness keeps the value in the session option `@loopness-ship`, and `loopness.toml` does not change. While the session runs, `loopness info`, a ship dispatch, `loopness board set <id> pr` and `loopness pr merge` use the value of the session. A stop removes the value: a start with no `--ship` has the key `ship` of `loopness.toml`, also a restore and `--new`.

### SC549 — The flag at a start

Given the project `shop` with `ship = "person"`, and no session
When the person runs `loopness --ship ask --no-attach`
Then the output has `The ship way of the session shop is ask.`
And `loopness info` in the pane of the Architect has `ship: ask` and `ship of loopness.toml: person`
And `loopness.toml` does not change
And with a `ship` task of `api`, `loopness send api "/shiploop tasks/x/"` of the Architect gives the exit code 0, and the task gets the status `pr`
And `loopness info` in a terminal outside the session gives the same 2 lines

### SC550 — The flag turns the loop off for a session

Given the project `shop` with `ship = "auto"`, and no session
When the person runs `loopness --ship person --no-attach`
Then `loopness info` in the pane of the Architect has `ship: person` and `ship of loopness.toml: auto`
And `loopness send api "/shiploop"` of the Architect gives the exit code 7
And `loopness pr merge api` gives the exit code 2

### SC551 — The flag with a session that runs

Given the session `shop` that runs, with the way `person` of the config
When the person runs `loopness --ship auto --no-attach`
Then the output has `The ship way of the session shop is auto.`, and the panes of the session do not change
And `loopness info` in the pane of the Architect has `ship: auto`
And a second `loopness --ship person --no-attach` gives the way `person` again

### SC552 — A start with no flag

Given the session `shop` that got the way `auto` from the flag, with `ship = "person"` in the config
When the person runs `loopness --stop`, and then `loopness --no-attach`
Then the session comes back from its workspace, and `loopness info` has `ship: person` and no second line
And after the stop, with no session, `loopness info` has `ship: person` and no second line

### SC553 — The flag in a work

Given the project `shop` with the work `fix`
When the person runs `loopness --work fix --ship ask`
Then the exit code is 2, the error says that the ship loop does not run in a work, and no session starts or changes

### SC554 — A ship way that is not correct

Given the project `shop`
When the person runs `loopness --ship yes`
Then the exit code is 2, the error names the 3 values, and no session starts or changes

### SC555 — A session of a different project

Given the session `shop` of a project with `ship = "ask"`, that got the way `auto` from the flag
And a second project in a different folder, with the project name `shop` and `ship = "person"`
When the person runs `loopness info` in the second project
Then the output has `ship: person`, and no line `ship of loopness.toml`
