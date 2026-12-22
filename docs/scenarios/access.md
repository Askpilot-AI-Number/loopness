# Scenarios: who can run a command

Some commands are only for the agents and for the programs of Loopness. `src/access.rs` has the check. A person who types such a command gets an error, and the command changes nothing.

| Class | Commands | Who can run them |
|---|---|---|
| Person | `loopness` and its options, `doctor`, `init` (`--answers`, `--dry-run`), `update`, `diff`, `projects`, `self-update`, `service *`, `pack *`, `info`, `model`, `where`, `review numbers`, `log` (print, `--popup`), `work *` | Each caller |
| Agent | `send`, `broadcast`, `capture`, `focus`, `reviewer open\|list\|close`, `review start\|wait-gate\|status\|stop\|index`, `board *` (but not `board watch`), `pane *`, `position`, `grid *`, `release status`, `gate`, `exec`, `pr status\|merge`, `log TEXT`, `init --done` | An agent, or a program of Loopness |
| Program | `button`, `tooltip`, `popup`, `first-run`, `restored`, `workspace-watch`, `model-check`, `board watch`, `reviewer close-when-idle`, `review run`, `review box`, `work sync --events`, `hook`, `statusline` | A program of Loopness |

- **An agent** has a value in `LOOPNESS_AGENT`. An empty value is a person.
- **A program of Loopness** has the mark `LOOPNESS_PROGRAM=1`. Loopness gives it only to the command that it starts, and the command removes it from its environment. So no pane of an agent and no shell of a person has it.
- `hook` and `statusline` get no mark: the hook files of the CLIs have their command line. They give the error only when their input is a terminal.
- The check stops a mistake of a person. It is not a security border: a person can set a variable by hand.

The tests are in `tests/access.rs` (Linux and macOS).

## Scenarios

### SC404 — A person types a program command

Given a terminal of a person
When the person runs `loopness board watch`
Then the error output has `` `loopness board watch` is an internal command of Loopness ``
And the exit code is 2, and no board program starts
And the result is the same for `button`, `tooltip`, `popup`, `first-run`, `restored`, `workspace-watch`, `model-check`, `reviewer close-when-idle`, `review run` and `review box`
And an agent gets the same error

### SC405 — Loopness starts a program command

Given a session of the sample project
When the session starts, and a person clicks a button of a title line
Then the board pane shows the board, and the click does its action
And the popups, the first run, the review box, the runner of parts mode and the scheduled close work as before
And the environment of the tmux server and of the agent panes does not have the mark

### SC406 — A person types an agent command

Given a session with the pane `api`, and a terminal with no `LOOPNESS_AGENT`
When the person runs `loopness send api "hi"`
Then the error output has `` `loopness send` is an internal command of Loopness ``
And the exit code is 2, the pane `api` gets no text, and the loop log gets no line
And the result is the same for each agent command of the table, for example `loopness board list`, `loopness pane open api`, `loopness gate api` and `loopness exec ls`

### SC407 — An agent runs an agent command

Given the same session, and `LOOPNESS_AGENT=architect`
When the agent runs `loopness send api "hi"`
Then the pane `api` gets the message, and the exit code is 0

### SC408 — The board sends a message

Given a task with the status `ship`, and its commit in a clean folder
When the board pane sees the commit
Then the Architect pane gets the `COMMITTED` message

### SC409 — A click in the board opens a pane

Given a session with no pane of `api`
When a person clicks `api` in the board
Then the pane of `api` opens

### SC410 — The runner runs the gate

Given a review of `api` in parts mode
When the runner starts
Then the review folder gets the gate report of `api`
And the commands of the gate do not have the mark in their environment

### SC411 — An agent in a standalone session

Given no session, a project with the service `api` (exec mode `host`), and no `LOOPNESS_AGENT`
When the agent runs `LOOPNESS_AGENT=api loopness exec sh -c 'echo ok'`
Then the output is `ok`, and the exit code is 0
And `loopness exec --agent api sh -c 'echo ok'` with no variable gives the error of SC406

### SC412 — `log` with a text

Given a terminal with no `LOOPNESS_AGENT`
When the person runs `loopness log "note"`
Then the error of SC406 shows, the exit code is 2, and the loop log gets no line
And `loopness log` prints the last 50 lines, with the exit code 0

### SC413 — `init --done`

Given a project with no mark of the first run, and a terminal with no `LOOPNESS_AGENT`
When the person runs `loopness init --done`
Then the error shows, the exit code is 2, and no mark is written
And with `LOOPNESS_AGENT=architect`, the command writes the mark, with the exit code 0

### SC414 — `work sync --events`

Given the work `fix` with the service `api`, and a terminal of a person
When the person runs `loopness work sync fix api --events`
Then the error shows, the exit code is 2, and no sync starts
And `loopness work sync fix api` does the sync, and the sync popup of the board shows its events

### SC415 — A person types `hook` or `statusline`

Given a terminal: the input of the command is a terminal
When the person runs `loopness hook claude`
Then the error shows at once, and the exit code is 2
And the result is the same for `loopness statusline claude`

### SC416 — A CLI runs the hook outside a session

A CLI in a standalone session reads the same hook file (SC84 of `agentcli.md`).

Given no `LOOPNESS_CLI` and no tmux, and the event `UserPromptSubmit` as JSON on a pipe
When the CLI runs `loopness hook claude`
Then the output is empty, and the exit code is 0

### SC417 — The help in the terminal of a person

Given a terminal with no `LOOPNESS_AGENT`
When the person runs `loopness --help`
Then the commands of the list are `doctor`, `init`, `update`, `diff`, `projects`, `self-update`, `service`, `pack`, `info`, `model`, `where`, `review`, `log`, `work` and `help`
And `loopness review --help` lists only `numbers`
And the help of `init`, `log` and `work sync` shows no `--done`, no `[TEXT]` and no `--events`
And `loopness send --help`, `loopness help send` and `loopness board --help` give the error of SC406
And the error of a wrong command, for example `loopness sned` or `loopness -- send api hi`, suggests no internal command
And an internal option with a value, for example `loopness init --done=1`, gives the error of SC413

### SC418 — The help in an agent pane

Given `LOOPNESS_AGENT=api`
When the agent runs `loopness --help`
Then the list also has each agent command, for example `send`, `board`, `pane`, `gate` and `exec`
And the list has no program command
And `loopness send --help` shows the usage of `send`, with the exit code 0

### SC419 — A text of a person command names no internal command

Given the work `fix` with no worktree of `api`
When the person runs `loopness where api` in the work
Then the error tells that the work `fix` has no worktree of `api`, and it names no internal command
And `loopness work open --help` names no internal command
And the same is true for the popup of the close button, when the agent starts its work while the question is open

### SC420 — The documents

Given the repository
When a reader searches `README.md`, the pages of `docs/guide/`, `docs/ARCHITECTURE.md`, `docs/ROADMAP.md`, `CONTRIBUTING.md` and the rules of `AGENTS.md` (outside the loopness block)
Then no text names an agent command, a program command or an internal option
And `docs/guide/commands.md` has 1 section for each command of the help of SC417, and no other command section
And each of these sections is in 1 of the 2 groups: "The main commands" or "The helper commands"

### SC421 — An argument that is not UTF-8

On Linux, a file name can have each byte. The check of the command reads the arguments before clap.

Given a person, and an argument with a byte that is not UTF-8
When the person runs `loopness where <argument>`
Then the command gives a clear error with the exit code 2, and it does not panic
And `loopness init --dry-run --answers <argument>` gives an error about the file
And `loopness <argument>` gives the error of a wrong command
And `loopness hook <argument>` with a pipe as the input gives no output, and the exit code 0
