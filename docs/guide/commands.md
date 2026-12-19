# All CLI commands and options

[← README](../../README.md)

These are the commands of version 0.3.1. Each command and each subcommand has `-h, --help`: it shows the arguments and the options. `loopness help COMMAND` shows the same text.

In a terminal, a command shows the Loopness banner and few colors: green `✓` is OK, yellow `•` is a note, and red `✗` is a problem. `NO_COLOR=1` gives the same output with no color. With a pipe, and in the pane of an agent, the output is plain text: use it in a script. `--json`, `exec` and `capture` give only their data, also in a terminal.

In a usage line, `<NAME>` is a value that you must give, and `[NAME]` is a value that you can give. `...` tells that you can give more than 1. A command with no table has no argument and no option of its own.

The exit code is 0 when the command is OK, and 2 for an error. The section of a command tells its other exit codes.

## The commands

| Command | What it does |
|---|---|
| [`loopness`](#loopness) | Start the session of the project or of a work, or attach to it. Its options stop the session and close the work. |
| [`loopness doctor`](#loopness-doctor) | Check the system, the tools, the AI agent CLIs and the project. |
| [`loopness init`](#loopness-init) | Make or change the project in the current folder. |
| [`loopness update`](#loopness-update) | Bring the skills and the rules of the installed version into the project. |
| [`loopness diff`](#loopness-diff) | Show the difference between each managed file that you changed and its managed version. |
| [`loopness projects`](#loopness-projects) | List the projects on this computer. |
| [`loopness self-update`](#loopness-self-update) | Install the newest release of Loopness. |
| [`loopness service`](#loopness-service) | Add, list, set or remove the services of the project. |
| [`loopness pack`](#loopness-pack) | List the optional packs, turn them on or off, and set their values. |
| [`loopness release`](#loopness-release) | Show the changes that wait for a release. |
| [`loopness info`](#loopness-info) | Show the facts of the project. |
| [`loopness model`](#loopness-model) | Show or set the CLI, the model and the effort level of an agent. |
| [`loopness where`](#loopness-where) | Show the folder of an agent. |
| [`loopness pane`](#loopness-pane) | Open, close, list, minimize or zoom the panes of the agents. |
| [`loopness reviewer`](#loopness-reviewer) | Open, close or list the reviewer panes. |
| [`loopness review`](#loopness-review) | Select the mode of a review, run parts mode, and show the numbers of the reviews. |
| [`loopness position`](#loopness-position) | Show the grid of the panes, swap 2 panes, or move 1 pane. |
| [`loopness grid`](#loopness-grid) | Save, show, apply or undo your grid of the panes. |
| [`loopness send`](#loopness-send) | Send a message to the pane of an agent. |
| [`loopness broadcast`](#loopness-broadcast) | Send a message to each agent pane except your own. |
| [`loopness capture`](#loopness-capture) | Print the last lines of the pane of an agent. |
| [`loopness focus`](#loopness-focus) | Make the pane of an agent the active pane. |
| [`loopness board`](#loopness-board) | Add, change and show the tasks of the board, and open or close the board pane. |
| [`loopness log`](#loopness-log) | Print the loop log, add a line to it, or show it in a popup. |
| [`loopness gate`](#loopness-gate) | Run the tool checks of a review, with no AI. |
| [`loopness work`](#loopness-work) | Open, close, sync or list the works. |
| [`loopness exec`](#loopness-exec) | Run a command for a service: in its container, or on your computer. |

## `loopness`

Start the session of the project, or attach to it. These options go only with no command.

```text
loopness [OPTIONS]
```

| Option | What it does |
|---|---|
| `--project <NAME>` | Use the project NAME of `loopness projects`. Use it in a folder that is not in that project. |
| `--no-attach` | Make the session, and do not attach to it. |
| `--stop` | Stop the session of the project. With `--work`, stop the session of the work. |
| `--work <NAME>` | Start the session of the work NAME, or attach to it. If the work does not exist, Loopness makes it first, as `loopness work open NAME` does. |
| `--close` | Close the work, as `loopness work close NAME` does. It needs `--work`. It does not go with `--stop` or `--no-attach`. |
| `-V, --version` | Print the version. |

[Works](works.md) tells more about `--work`.

## `loopness doctor`

Check the system, the tools, the AI agent CLIs and the project. It changes nothing. The exit code is 1 when it finds a problem.

```text
loopness doctor
```

## `loopness init`

Make or change the project in the current folder: the folder that holds your repositories.

```text
loopness init [OPTIONS]
```

| Option | What it does |
|---|---|
| `--answers <FILE>` | Read the answers from a TOML file, and ask no questions. |
| `--dry-run` | Show the plan, and change nothing. |
| `--done` | Record that `/loopness-init` ran: the next session does not type it. It changes nothing else. It does not go with the 2 other options. |

## `loopness update`

Bring the managed files of the installed version into the project: the skills and the rules. It does not install a new version of the program: [`loopness self-update`](#loopness-self-update) does that.

```text
loopness update [OPTIONS]
```

| Option | What it does |
|---|---|
| `--dry-run` | Show the steps, and change nothing. |
| `--on-conflict <ON_CONFLICT>` | The decision for each managed file that you changed, with no question. The possible values are `keep` (keep your text) and `replace` (write the managed text). |

With no `--on-conflict`, the command asks you for each file in a terminal. With no terminal, your text stays.

## `loopness diff`

Show the difference between each managed file that you changed and its managed version.

```text
loopness diff
```

## `loopness projects`

List the projects on this computer.

```text
loopness projects
```

## `loopness self-update`

Install the newest release of Loopness with its installer. For a program of Homebrew or of cargo, it shows the command that updates it.

```text
loopness self-update
```

Then run [`loopness update`](#loopness-update) in the folder of each project.

## `loopness service`

Change the services of the project.

```text
loopness service <COMMAND>
```

### `loopness service add`

Add a folder of the project as a service. Then run `loopness update`: it installs the files of the service.

```text
loopness service add [OPTIONS] <PATH>
```

| Argument or option | What it does |
|---|---|
| `<PATH>` | The folder of the service. |
| `--name <NAME>` | The name of the service. The default is the name of the folder. |
| `--exec <EXEC>` | The place where the agents run the commands. The possible values are `host`, `docker-exec` and `compose-run`. The default comes from the Docker files of the folder. |
| `--container <CONTAINER>` | The container (`docker-exec`) or the compose service (`compose-run`). The default is the name of the service. |

### `loopness service list`

List the services.

```text
loopness service list
```

### `loopness service set`

Set the language and the commands of the checks of a service: [the service profile](skills.md#the-service-profile). Each command is a line for `sh -c`. An empty value removes the language or a command.

```text
loopness service set [OPTIONS] <NAME>
```

| Argument or option | What it does |
|---|---|
| `<NAME>` | The name of the service. |
| `--language <LANGUAGE>` | The main language: a key of the language catalog, for example `rust`. It selects the language pack. |
| `--lint <LINT>` | The command of the lint check. |
| `--format <FORMAT>` | The command of the format check. It changes no file. |
| `--types <TYPES>` | The command of the type check. |
| `--tests <TESTS>` | The command of the tests. |
| `--coverage <COVERAGE>` | The command of the tests with the coverage report. |
| `--coverage-report <COVERAGE_REPORT>` | The file that the coverage command writes, from the place where it runs. |

### `loopness service remove`

Remove a service from the config. Its folder stays.

```text
loopness service remove <NAME>
```

| Argument | What it does |
|---|---|
| `<NAME>` | The name of the service. |

## `loopness pack`

Show and change the [optional packs](packs.md): `sentry`, `langsmith`, `linear` and `release-status`.

```text
loopness pack <COMMAND>
```

### `loopness pack list`

Show each pack: on or off, and what it does.

```text
loopness pack list
```

### `loopness pack show`

Show a pack: on or off, the MCP server of its vendor and its values.

```text
loopness pack show <NAME>
```

| Argument | What it does |
|---|---|
| `<NAME>` | The name of the pack. |

### `loopness pack on`

Turn a pack on. `loopness update` then installs its skills.

```text
loopness pack on <NAME>
```

| Argument | What it does |
|---|---|
| `<NAME>` | The name of the pack. |

### `loopness pack off`

Turn a pack off. `loopness update` then removes its skills.

```text
loopness pack off <NAME>
```

| Argument | What it does |
|---|---|
| `<NAME>` | The name of the pack. |

### `loopness pack set`

Set a value of a pack. With no value, remove the value.

```text
loopness pack set <NAME> <KEY> [VALUE]
```

| Argument | What it does |
|---|---|
| `<NAME>` | The name of the pack. |
| `<KEY>` | The key of the value, for example `organization` or `projects.api.prod`. |
| `[VALUE]` | The value. A list of services takes commas: `api,worker`. |

## `loopness release`

Show the changes that wait for a release. It is the command of the pack `release-status`.

```text
loopness release <COMMAND>
```

### `loopness release status`

Show the changes of each service that wait for a release: the commits, the files and the signals of the deploy order.

```text
loopness release status
```

## `loopness info`

Show the facts of the project. The agents read them.

```text
loopness info
```

## `loopness model`

Show the AI agent CLI, the model and the effort level of an agent. With an option, set them. A pane gets a new value at its next start.

```text
loopness model [OPTIONS] <AGENT>
```

| Argument or option | What it does |
|---|---|
| `<AGENT>` | The name of the agent: `architect`, `codereview` or a service. |
| `--cli <CLI>` | The key of the CLI: `claude`, `codex`, `grok`, `vibe` or `antigravity`. A different CLI removes the model and the effort level of the agent that you do not give. |
| `--model <MODEL>` | The model. |
| `--effort <EFFORT>` | The effort level. |

## `loopness where`

Show the folder of an agent.

```text
loopness where <AGENT>
```

| Argument | What it does |
|---|---|
| `<AGENT>` | The name of the agent: `architect`, `codereview` or a service. |

## `loopness pane`

Open, close, list, minimize or zoom the panes of the agents in the session.

```text
loopness pane <COMMAND>
```

### `loopness pane open`

Open the pane of each agent, and start its AI agent CLI. In a work, a service with no worktree gets its worktree first.

```text
loopness pane open <AGENTS>...
```

| Argument | What it does |
|---|---|
| `<AGENTS>...` | The names of 1 or more agents. |

### `loopness pane close`

Close the pane of an agent.

```text
loopness pane close [OPTIONS] <AGENT>
```

| Argument or option | What it does |
|---|---|
| `<AGENT>` | The name of the agent. |
| `--force` | Close the pane also when its agent works now. |

### `loopness pane list`

List the agents and their panes.

```text
loopness pane list
```

### `loopness pane minimize`

Give the pane of an agent 1 row. Do it again to give the pane its height from before.

```text
loopness pane minimize <AGENT>
```

| Argument | What it does |
|---|---|
| `<AGENT>` | The name of the agent. |

### `loopness pane zoom`

Make the pane of an agent fill the window. Do it again to end the zoom.

```text
loopness pane zoom <AGENT>
```

| Argument | What it does |
|---|---|
| `<AGENT>` | The name of the agent. |

## `loopness reviewer`

Open, close or list the reviewer panes: 1 pane of `codereview` for 1 review. [The code review](code-review.md#the-reviewer) tells more.

```text
loopness reviewer <COMMAND>
```

### `loopness reviewer open`

Open 1 reviewer pane for 1 review, and start the AI agent CLI of `codereview` in it.

```text
loopness reviewer open [OPTIONS] <SERVICES>...
```

| Argument or option | What it does |
|---|---|
| `<SERVICES>...` | The service of the review. Give more than 1 when the services depend on each other. |
| `--name <NAME>` | The name after `codereview-`. The default is the names of the services. |

### `loopness reviewer list`

List the reviewer panes.

```text
loopness reviewer list
```

### `loopness reviewer close`

Close a reviewer pane after its `REVIEW COMPLETE` report. A busy reviewer closes later.

```text
loopness reviewer close [OPTIONS] <NAME>
```

| Argument or option | What it does |
|---|---|
| `<NAME>` | The name of the reviewer, for example `codereview-api`. |
| `--force` | Close the reviewer also when it is busy or when it sent no `REVIEW COMPLETE`. |

## `loopness review`

Select the mode of a review, and run parts mode: the gate and 4 part sessions at the same time. The lead reviewer runs it. [Solo mode and parts mode](code-review.md#solo-mode-and-parts-mode) tells more.

```text
loopness review <COMMAND>
```

### `loopness review start`

Select the mode of the review of the lead in this pane. In parts mode, start the runner.

```text
loopness review start [OPTIONS] --folder <FOLDER> <SERVICES>...
```

| Argument or option | What it does |
|---|---|
| `<SERVICES>...` | The services of the review. |
| `--folder <FOLDER>` | The review folder: a name under `tasks/` of the codereview folder, or a path. You must give it. |
| `--bundle <BUNDLE>` | The task bundle of the Architect. Its `scenarios.md` starts the scenarios part. |
| `--plan <PLAN>` | The plan of a service. Give the option more than 1 time for more services. |
| `--skip <SKIP>` | The parts that do not apply, with a comma between them. The possible values are `correctness`, `scenarios`, `tests` and `security`. |
| `--base <BASE>` | Find the changed lines against this git commit. The default is `HEAD`. |
| `--parts` | Use parts mode, also when `loopness.toml` says solo. A small change and a service with no check command still get solo mode. |
| `--solo` | Use solo mode. It does not go with `--parts`. |

### `loopness review wait-gate`

Wait for the gate of a review. A part runs it.

```text
loopness review wait-gate [OPTIONS] <FOLDER>
```

| Argument or option | What it does |
|---|---|
| `<FOLDER>` | The review folder. |
| `--seconds <SECONDS>` | The longest wait, in seconds. The default is `100`. |

| Exit code | What it tells |
|---|---|
| 0 | The gate is green or incomplete. |
| 3 | The gate is red, or it cannot run. |
| 5 | The gate still runs. |

### `loopness review status`

Show the state of the gate and of each part of a review.

```text
loopness review status <FOLDER>
```

| Argument | What it does |
|---|---|
| `<FOLDER>` | The review folder. |

### `loopness review stop`

Stop the runner of a review, and close its part windows.

```text
loopness review stop <FOLDER>
```

| Argument | What it does |
|---|---|
| `<FOLDER>` | The review folder. |

### `loopness review numbers`

Show the numbers of the reviews: the time, the fix rounds, the findings and the verdict.

```text
loopness review numbers [OPTIONS]
```

| Option | What it does |
|---|---|
| `--since <SINCE>` | Show only the reviews from this date (`YYYY-MM-DD`, UTC). |
| `--json` | Print the numbers as JSON. |

### `loopness review index`

Write `tasks/INDEX.md` of the codereview folder: 1 line for each past review.

```text
loopness review index
```

## `loopness position`

Show the grid of the panes, swap 2 panes, or move 1 pane.

```text
loopness position [ARGS]...
```

| Argument | What it does |
|---|---|
| `[ARGS]...` | With no argument, show the grid. With 2 agents, swap their panes. With an agent, a column and a row, move the pane of the agent. The columns and the rows start from 1. |

For example, `loopness position api web` swaps 2 panes, and `loopness position api 2 1` moves 1 pane.

## `loopness grid`

Save your grid of the panes. Each new session then uses it.

```text
loopness grid <COMMAND>
```

### `loopness grid save`

Save the grid of the session as your grid.

```text
loopness grid save
```

### `loopness grid show`

Show your saved grid.

```text
loopness grid show
```

### `loopness grid apply`

Give the session your saved grid.

```text
loopness grid apply
```

### `loopness grid undo`

Make the grid from before the last save your grid again.

```text
loopness grid undo
```

## `loopness send`

Send a message to the pane of an agent, and make sure that its CLI took it.

```text
loopness send [OPTIONS] <AGENT> <TEXT>...
```

| Argument or option | What it does |
|---|---|
| `<AGENT>` | The name of the agent. |
| `<TEXT>...` | The message. |
| `--allow-dirty` | Send a `/teamwork` message also when the service has uncommitted files. Write it before the agent. |

| Exit code | What it tells |
|---|---|
| 0 | The CLI took the message. |
| 2 | An error. |
| 3 | The text is still in the input line. |
| 4 | The command typed nothing: the pane waits for a person, or its input line has text. |
| 5 | The command typed nothing: it is a `/teamwork` message to a service with uncommitted files. |
| 6 | The command typed nothing: the CLI of the pane ended. |

## `loopness broadcast`

Send a message to each agent pane except your own.

```text
loopness broadcast <TEXT>...
```

| Argument | What it does |
|---|---|
| `<TEXT>...` | The message. |

The exit code is 3 when the text is still in the input line of a pane. It is 4 when a pane did not get the text.

## `loopness capture`

Print the last lines of the pane of an agent. It types nothing.

```text
loopness capture <AGENT> [LINES]
```

| Argument | What it does |
|---|---|
| `<AGENT>` | The name of the agent. |
| `[LINES]` | The number of lines. The default is `200`. |

## `loopness focus`

Make the pane of an agent the active pane.

```text
loopness focus <AGENT>
```

| Argument | What it does |
|---|---|
| `<AGENT>` | The name of the agent. |

## `loopness board`

Add, change and show the tasks of [the board](board.md), and open or close the board pane.

```text
loopness board <COMMAND>
```

A task has 1 of these statuses:

| Status | What it tells |
|---|---|
| `done` | The task is done. |
| `integrated` | The work is integrated, but not released. |
| `ship` | The verdict is `SHIP`: the work waits for your commit. |
| `build` | The service agent builds the task. |
| `review` | The task is in review. |
| `fix` | The task is in a fix round. |
| `planned` | The task is planned. |
| `blocked` | The task is blocked. |
| `you` | The task waits for you. |

### `loopness board add`

Add a task. The output is its ID.

```text
loopness board add [OPTIONS] <SERVICE> <TITLE>
```

| Argument or option | What it does |
|---|---|
| `<SERVICE>` | The service of the task. |
| `<TITLE>` | The title of the task. |
| `-d, --desc <DESC>` | The description. |
| `-s, --status <STATUS>` | The status. The default is `planned`. The possible values are `done`, `integrated`, `ship`, `build`, `review`, `fix`, `planned`, `blocked` and `you`. |
| `-b, --bundle <BUNDLE>` | The folder of the task bundle. |
| `-n, --note <NOTE>` | The note of the task. |

### `loopness board set`

Change the status of a task.

```text
loopness board set [OPTIONS] <ID> <STATUS>
```

| Argument or option | What it does |
|---|---|
| `<ID>` | The ID of the task, for example `B1`. |
| `<STATUS>` | The new status. The possible values are `done`, `integrated`, `ship`, `build`, `review`, `fix`, `planned`, `blocked` and `you`. |
| `-n, --note <NOTE>` | The new note of the task. |

### `loopness board edit`

Change the text of a task. Only the given fields change.

```text
loopness board edit [OPTIONS] <ID>
```

| Argument or option | What it does |
|---|---|
| `<ID>` | The ID of the task. |
| `-t, --title <TITLE>` | The new title. |
| `-d, --desc <DESC>` | The new description. |
| `--service <SERVICE>` | The new service of the task. |
| `-b, --bundle <BUNDLE>` | The new folder of the task bundle. |
| `-n, --note <NOTE>` | The new note. |

### `loopness board rm`

Remove a task.

```text
loopness board rm <ID>
```

| Argument | What it does |
|---|---|
| `<ID>` | The ID of the task. |

### `loopness board clear`

Move each task to the archive.

```text
loopness board clear
```

### `loopness board list`

Print the board as text.

```text
loopness board list [OPTIONS]
```

| Option | What it does |
|---|---|
| `--json` | Print the board file. |

### `loopness board show`

Show the board and the service list 1 time.

```text
loopness board show
```

### `loopness board check`

Look for the commit of each `SHIP` task now. The board pane does this check each 30 seconds.

```text
loopness board check
```

### `loopness board pane`

Open or close the board pane.

```text
loopness board pane [ACTION]
```

| Argument | What it does |
|---|---|
| `[ACTION]` | The possible values are `open` and `close`. The default is `open`. |

## `loopness log`

Print the last 50 lines of the loop log. With a text, add a line to the log.

```text
loopness log [OPTIONS] [TEXT]...
```

| Argument or option | What it does |
|---|---|
| `[TEXT]...` | The line to add to the log. |
| `--popup` | Show the log in a popup in the terminal of the session. Write it before the text. |

## `loopness gate`

Run the tool checks of a review, with no AI: lint, format, types, tests and the CRAP check. The commands come from the service profile. For lint, format and types, only a problem on a changed line makes the gate red. [The gate](code-review.md#the-gate) tells more.

```text
loopness gate [OPTIONS] <SERVICE>
```

| Argument or option | What it does |
|---|---|
| `<SERVICE>` | The name of the service. |
| `--base <BASE>` | Find the changed lines against this git commit. The default is `HEAD`. |
| `--only <ONLY>` | Run only these checks, with a comma between them. The possible values are `lint`, `format`, `types` and `tests`. |
| `--out <OUT>` | Write `gate.md` and `gate.json` into this folder, and print 1 line. |
| `--json` | Print the report as JSON. It does not go with `--out`. |

| Exit code | What it tells |
|---|---|
| 0 | Green. |
| 2 | An error: the gate cannot run. |
| 3 | Red: a problem on a changed line, or a test that fails. |
| 4 | Incomplete: a tool stopped. |

## `loopness work`

Open, close, sync or list the [works](works.md). A work is a second session for 1 task, with a git worktree for each repository.

```text
loopness work <COMMAND>
```

### `loopness work open`

Make the work, and give it the worktree of the repository of each service.

```text
loopness work open <NAME> [SERVICES]...
```

| Argument | What it does |
|---|---|
| `<NAME>` | The name of the work: lower case letters, digits, `-` and `_`. |
| `[SERVICES]...` | The services. `loopness pane open SERVICE` in the work adds a service later. |

### `loopness work close`

Stop the session of the work, and remove each worktree that holds no work. The exit code is 1 when a worktree stays.

```text
loopness work close <NAME>
```

| Argument | What it does |
|---|---|
| `<NAME>` | The name of the work. |

### `loopness work remove`

Close the panes of the worktree of a service, and remove the worktree. The exit code is 1 when the worktree stays.

```text
loopness work remove <NAME> <SERVICE>
```

| Argument | What it does |
|---|---|
| `<NAME>` | The name of the work. |
| `<SERVICE>` | The service of the worktree. |

### `loopness work sync`

Bring the branch of each worktree forward to the base branch on `origin`: a fast-forward only. The exit code is 1 when a worktree did not get the base branch.

```text
loopness work sync [OPTIONS] <NAME> [SERVICES]...
```

| Argument or option | What it does |
|---|---|
| `<NAME>` | The name of the work. |
| `[SERVICES]...` | Sync only the worktrees of these services. |
| `--merge` | Make a merge commit when a fast-forward is not possible. |
| `--events` | Print 1 JSON line for each event of the sync. The sync popup of the board reads them. |

### `loopness work list`

List the works, their sessions and their worktrees.

```text
loopness work list
```

## `loopness exec`

Run a command for a service: on this computer or in Docker, as its exec mode says. The exit code is the exit code of the command.

```text
loopness exec [OPTIONS] <COMMAND>...
```

| Argument or option | What it does |
|---|---|
| `<COMMAND>...` | The command and its arguments. |
| `--agent <AGENT>` | The service. The default is the service of this pane. Write it before the command. |
| `--print` | Print the command, and do not run it. Write it before the command. |
