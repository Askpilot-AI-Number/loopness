# All CLI commands and options

[← README](../../README.md)

These are the commands of version 0.7.0. Each command and each subcommand has `-h, --help`: it shows the arguments and the options. `loopness help COMMAND` shows the same text.

In a terminal, a command shows the Loopness banner and few colors: green `✓` is OK, yellow `•` is a note, and red `✗` is a problem. `NO_COLOR=1` gives the same output with no color. With a pipe, and in the pane of an agent, the output is plain text: use it in a script. `--json` gives only the data, also in a terminal.

In a usage line, `<NAME>` is a value that you must give, and `[NAME]` is a value that you can give. `...` tells that you can give more than 1. A command with no table has no argument and no option of its own.

The exit code is 0 when the command is OK, and 2 for an error. The section of a command tells its other exit codes. A closed output, for example with `| head -1`, does not stop a command and does not change its exit code. When a command cannot write its output, for example to a full disk, it does its work, tells the error, and gives the exit code 2.

## The main commands

You use these commands for each usual task: install, start, update, check, and a second task.

| Command | What it does |
|---|---|
| [`loopness`](#loopness) | Start the session of the project or of a work, or attach to it. Its options stop the session and close the work. |
| [`loopness init`](#loopness-init) | Make or change the project in the current folder. |
| [`loopness update`](#loopness-update) | Bring the skills and the rules of the installed version into the project. |
| [`loopness self-update`](#loopness-self-update) | Install the newest release of Loopness. |
| [`loopness doctor`](#loopness-doctor) | Check the system, the tools, the AI agent CLIs and the project. |
| [`loopness work`](#loopness-work) | Open, close, sync or list the works. |

### `loopness`

Start the session of the project, or attach to it. With no session that runs, `loopness` restores the stopped session ([The session](session.md#stop-and-restore)). Before it starts a session in a terminal, it offers a newer version of Loopness ([The update offer](session.md#the-update-offer)). These options go only with no command.

```text
loopness [OPTIONS]
```

| Option | What it does |
|---|---|
| `--project <NAME>` | Use the project NAME of `loopness projects`. Use it in a folder that is not in that project. |
| `--no-attach` | Make the session, and do not attach to it. |
| `--stop` | Stop the session of the project. With `--work`, stop the session of the work. The next `loopness` restores the session. |
| `--new` | Start a new session with only the Architect and the board, and forget the state of the session before. With no session that runs only: else the exit code is 2. It goes with `--work` and `--project`, and not with `--stop` or `--close`. |
| `--work <NAME>` | Start the session of the work NAME, or attach to it. If the work does not exist, Loopness makes it first, as `loopness work open NAME` does. |
| `--close` | Close the work, as `loopness work close NAME` does. It needs `--work`. It does not go with `--stop` or `--no-attach`. |
| `--ship <WAY>` | Give the session its own ship way: `person`, `ask` or `auto`. It works at a start, at a restore, and with a session that runs: the panes do not change. The output is `The ship way of the session <session> is <value>.` `loopness.toml` does not change, and a stop removes the value. It goes with `--project`, `--no-attach` and `--new`, and not with `--stop` or `--close`. With `--work`, the exit code is 2: the ship loop does not run in a work. [The project](project.md#the-ship-way) tells more. |
| `-V, --version` | Print the version. |

[Works](works.md) tells more about `--work`.

### `loopness init`

Make or change the project in the current folder: the folder that holds your repositories.

```text
loopness init [OPTIONS]
```

| Option | What it does |
|---|---|
| `--answers <FILE>` | Read the answers from a TOML file, and ask no questions. |
| `--dry-run` | Show the plan, and change nothing. |

After the questions of the git flow, init asks `Who commits and merges after SHIP?`: `person`, `ask` or `auto`. An answers file gives it as `ship` in `[git]` ([The ship way](project.md#the-ship-way)).

### `loopness update`

Bring the managed files of the installed version into the project: the skills and the rules. It does not install a new version of the program: [`loopness self-update`](#loopness-self-update) does that.

```text
loopness update [OPTIONS]
```

| Option | What it does |
|---|---|
| `--dry-run` | Show the steps, and change nothing. |
| `--on-conflict <ON_CONFLICT>` | The decision for each managed file that you changed, with no question. The possible values are `keep` (keep your text) and `replace` (write the managed text). |

With no `--on-conflict`, the command asks you for each file in a terminal. With no terminal, your text stays.

### `loopness self-update`

Install the newest release of Loopness with its installer. For a program of Homebrew or of cargo, it shows the command that updates it.

```text
loopness self-update
```

Then run [`loopness update`](#loopness-update) in the folder of each project.

`loopness` offers the same update when it starts a session: [The update offer](session.md#the-update-offer) tells more.

### `loopness doctor`

Check the system, the tools, the AI agent CLIs and the project. It changes nothing. The exit code is 1 when it finds a problem.

```text
loopness doctor
```

### `loopness work`

Open, close, sync or list the [works](works.md). A work is a second session for 1 task, with a git worktree for each repository.

```text
loopness work <COMMAND>
```

#### `loopness work open`

Make the work, and give it the worktree of the repository of each service.

```text
loopness work open <NAME> [SERVICES]...
```

| Argument | What it does |
|---|---|
| `<NAME>` | The name of the work: lower case letters, digits, `-` and `_`. |
| `[SERVICES]...` | The services. A click on a service in the board of the work adds it later. |

#### `loopness work close`

Stop the session of the work, and remove each worktree that holds no work. The exit code is 1 when a worktree stays.

```text
loopness work close <NAME>
```

| Argument | What it does |
|---|---|
| `<NAME>` | The name of the work. |

#### `loopness work remove`

Close the panes of the worktree of a service, and remove the worktree. The exit code is 1 when the worktree stays.

```text
loopness work remove <NAME> <SERVICE>
```

| Argument | What it does |
|---|---|
| `<NAME>` | The name of the work. |
| `<SERVICE>` | The service of the worktree. |

#### `loopness work sync`

Bring the branch of each worktree forward to the base branch on `origin`: a fast-forward only. The exit code is 1 when a worktree did not get the base branch.

```text
loopness work sync [OPTIONS] <NAME> [SERVICES]...
```

| Argument or option | What it does |
|---|---|
| `<NAME>` | The name of the work. |
| `[SERVICES]...` | Sync only the worktrees of these services. |
| `--merge` | Make a merge commit when a fast-forward is not possible. |

#### `loopness work list`

List the works, their sessions and their worktrees.

```text
loopness work list
```

## The helper commands

You use these commands at times: to set up a service or a pack, or to read a fact.

| Command | What it does |
|---|---|
| [`loopness service`](#loopness-service) | Add, list, set or remove the services of the project. |
| [`loopness pack`](#loopness-pack) | List the optional packs, turn them on or off, and set their values. |
| [`loopness model`](#loopness-model) | Show or set the CLI, the model and the effort level of an agent. |
| [`loopness projects`](#loopness-projects) | List the projects on this computer. |
| [`loopness diff`](#loopness-diff) | Show the difference between each managed file that you changed and its managed version. |
| [`loopness info`](#loopness-info) | Show the facts of the project. |
| [`loopness where`](#loopness-where) | Show the folder of an agent. |
| [`loopness log`](#loopness-log) | Print the loop log, or show it in a popup. |
| [`loopness review`](#loopness-review) | Show the numbers of the reviews. |

### `loopness service`

Change the services of the project.

```text
loopness service <COMMAND>
```

#### `loopness service add`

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

#### `loopness service list`

List the services.

```text
loopness service list
```

#### `loopness service set`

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

#### `loopness service remove`

Remove a service from the config. Its folder stays.

```text
loopness service remove <NAME>
```

| Argument | What it does |
|---|---|
| `<NAME>` | The name of the service. |

### `loopness pack`

Show and change the [optional packs](packs.md): `sentry`, `langsmith`, `linear` and `release-status`.

```text
loopness pack <COMMAND>
```

#### `loopness pack list`

Show each pack: on or off, and what it does.

```text
loopness pack list
```

#### `loopness pack show`

Show a pack: on or off, the MCP server of its vendor and its values.

```text
loopness pack show <NAME>
```

| Argument | What it does |
|---|---|
| `<NAME>` | The name of the pack. |

#### `loopness pack on`

Turn a pack on. `loopness update` then installs its skills.

```text
loopness pack on <NAME>
```

| Argument | What it does |
|---|---|
| `<NAME>` | The name of the pack. |

#### `loopness pack off`

Turn a pack off. `loopness update` then removes its skills.

```text
loopness pack off <NAME>
```

| Argument | What it does |
|---|---|
| `<NAME>` | The name of the pack. |

#### `loopness pack set`

Set a value of a pack. With no value, remove the value.

```text
loopness pack set <NAME> <KEY> [VALUE]
```

| Argument | What it does |
|---|---|
| `<NAME>` | The name of the pack. |
| `<KEY>` | The key of the value, for example `organization` or `projects.api.prod`. |
| `[VALUE]` | The value. A list of services takes commas: `api,worker`. |

### `loopness model`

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

### `loopness projects`

List the projects on this computer.

```text
loopness projects
```

### `loopness diff`

Show the difference between each managed file that you changed and its managed version.

```text
loopness diff
```

### `loopness info`

Show the facts of the project. The agents read them.

```text
loopness info
```

The line `ship:` has the ship way. When the session got a way from `loopness --ship`, the line has that way, and 1 more line `ship of loopness.toml:` has the key of the file.

### `loopness where`

Show the folder of an agent.

```text
loopness where <AGENT>
```

| Argument | What it does |
|---|---|
| `<AGENT>` | The name of the agent: `architect`, `codereview` or a service. |

### `loopness log`

Print the last 50 lines of the loop log.

```text
loopness log [OPTIONS]
```

| Option | What it does |
|---|---|
| `--popup` | Show the log in a popup in the terminal of the session. |

### `loopness review`

Show the numbers of the reviews. [The code review](code-review.md#the-findings-and-the-verdict) tells more.

```text
loopness review <COMMAND>
```

#### `loopness review numbers`

Show the numbers of the reviews: the time, the fix rounds, the findings and the verdict.

```text
loopness review numbers [OPTIONS]
```

| Option | What it does |
|---|---|
| `--since <SINCE>` | Show only the reviews from this date (`YYYY-MM-DD`, UTC). |
| `--json` | Print the numbers as JSON. |
