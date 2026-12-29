# Scenarios: the session of a project

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/session.rs`. They run on Linux and macOS, with tmux 3.2 or newer.

- Loopness runs its own tmux server: `tmux -L loopness` (decision D4). The server reads the `~/.tmux.conf` of the person, then Loopness sets its own options.
- `LOOPNESS_TMUX_SOCKET` and `LOOPNESS_TMUX_CONFIG` give a different server name and a different config file. Each test uses them for a private server with no config.
- A fake AI agent CLI (`tests/fixtures/fake-claude.sh`) takes the place of Claude Code: a local CLI catalog in the HOME of the test points `claude` to it. It draws the input box of Claude Code and shows `got: <line>` for each line.
- `--no-attach` makes the session, and does not attach to it.

## Scenarios

### SC93 — The session of a project

Given a project `shop` with the Architect on Claude Code
When a person runs `loopness --no-attach` in the project
Then the server has the session `shop` with 1 window `agents` and 2 panes: the Architect, and the board at its right (`docs/scenarios/board.md`)
And the pane of the Architect runs the start command of the Architect in `.loopness/the-architect`, with `LOOPNESS_CLI=claude` and `LOOPNESS_AGENT=architect`
And the pane has `@loopness-agent = architect` and `@loopness-model = Opus 5.6 / high`
And the session has `mouse on` and `status off`, and the window has the title line on top and `remain-on-exit on`

### SC94 — The session runs already

Given the session `shop` runs
When a person runs `loopness --no-attach` again
Then the server still has 1 session `shop` with the same 2 panes

### SC95 — The project from the registry

Given the projects `shop` and `blog` in the registry
When a person runs `loopness --project blog --no-attach` in a folder with no project
Then the server has the session `blog`
And with no `--project` and no terminal, the error names `shop` and `blog`

### SC96 — The first run

`/loopness-init` (session S7c) reads the repositories of the project. Until it ran, the project has no `.loopness/state/initialized`.

Given a project with no `.loopness/state/initialized`
When a person runs `loopness --no-attach`
Then the Architect pane gets the text `/loopness-init` and Enter, after its input line shows
And while the pane shows a dialog (for example the trust question), Loopness types nothing
And with `.loopness/state/initialized`, the Architect pane gets no text

### SC97 — Stop the session

Given the session `shop` runs
When a person runs `loopness --stop` in the project
Then the server has no session `shop`

### SC574 — A stop directly after a start

A start makes the tmux session first, and then it sets the options and opens the board. The session has the mark of its project (`@loopness-root`), and in a work the mark of the work, from its first moment.

Given a start of the session `shop` that made the tmux session, and did not open its board yet
When a person runs `loopness --stop`
Then the session stops, and the exit code is 0
And a second `loopness --no-attach` in that moment says that the session runs, with no error
And `loopness pane list` and `loopness send` in that moment do not say that the session is of a different project
And the session of the work `fix` gives the same results
And when the start restores a workspace, the stop does not change that workspace: the next start opens each pane

### SC98 — 2 projects

Given the session `shop` runs
When a person runs `loopness --no-attach` in the project `blog`
Then the server has the 2 sessions `shop` and `blog`

### SC99 — An old tmux

Given a tmux that gives `tmux 3.1` for `tmux -V`
When a person runs `loopness --no-attach` in a project
Then the error names the version 3.2 that Loopness needs, and the exit code is 2
And `loopness doctor` shows a `fail` line for tmux with the version 3.2
And a tmux that gives `tmux next-3.3` (a build of the git source of tmux) works

### SC290 — The first run with a suggestion

The first run types `/loopness-init` only into an empty input line. A new account of Claude Code 2.1.346 shows a suggestion in dim text there (SC288).

Given a new project whose Architect CLI shows a suggestion in dim text in its empty input line (the fake Claude Code with a file `.fake-suggestion`)
When the session starts
Then the first run types `/loopness-init` into the Architect pane

### SC304 — The edges of the session

Given a project `shop` with the services `api` and `web`, and no session
When a person runs Loopness at its limits
Then `--stop` tells that the session does not run, and `pane list` gives an error: `loopness` starts the session
And `--project` with a name that is not in the registry gives an error with the projects of the registry
And when the board pane does not open, the session starts, and Loopness tells how to open the board
And when the session ends while Loopness checks that it is of the project, Loopness gives an error
And the hidden command `first-run` gives an error for a CLI that is not in the catalog, ends with no error for a pane that is gone, and ends after its time (`LOOPNESS_FIRST_RUN_TIMEOUT`) for a pane with no input line
And with no Architect pane, a new pane gets its place, and with no agent pane, `pane list` gives an error
And `pane open` for an agent whose folder is gone gives an error that names the folder
And `loopness` in a folder with no project asks for the project in a terminal, and starts its session
And Ctrl-C at this question starts no session, and Loopness tells that the person selected no project
And a terminal that cannot show the question gives an error with the projects of the registry

### SC364 — A session with no tmux config of loopness

Given a project with no session
When a person starts `loopness` in a terminal with no `LOOPNESS_TMUX_CONFIG`
Then the terminal shows the session, and the session has no `LOOPNESS_TMUX_CONFIG`
And `loopness` in a pane of its own server changes the session of the client, and it starts no nested client
And that `loopness` ends with the exit code 0

### SC632 — The old limits of the reviewers

A `loopness.toml` of version 0.7.1 or earlier can have `limit` and `part_limit` in `[reviewers]`. They have no effect now.

Given `limit = 1` and `part_limit = 1` in `[reviewers]`
When a person starts the session with `loopness`
Then the session starts with the exit code 0, and the output has 1 note: `` `limit` and `part_limit` of [reviewers] in loopness.toml have no effect now. You can remove them. ``
And with only 1 of the keys, the note names only that key: `` `limit` of [reviewers] in loopness.toml has no effect now. You can remove it. ``
And reviewers for 2 services open
And a second `loopness` that attaches to the session, `loopness --stop` and `loopness reviewer list` give no note
And the start of a session that comes back gives the note too
