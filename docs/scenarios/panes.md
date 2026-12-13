# Scenarios: the panes of a session

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/panes.rs`. They run on Linux and macOS, with a private tmux server, the fake AI agent CLI of `docs/scenarios/session.md`, and a window size that the test sets.

- The Architect opens the pane of a service when it needs it, with `loopness pane open` (decision D7). A pane runs its AI agent CLI as its pane command.
- A saved grid is the layout of a window with agent names in place of the panes, in `.loopness/state/grid.json`. When each agent with a pane is in the saved grid, `pane open` and `pane close` give the window the saved grid of these agents. Else the rules of `docs/scenarios/layout.md` apply.
- These scenarios check the rules with no board: the tests close the board pane first, except SC115. SC157 of `docs/scenarios/board.md` checks the rules with the board.

## Scenarios

### SC104 — A new column

Given the session of a project in a window of 200 x 50, with only the Architect pane
When a person runs `loopness pane open api`
Then the window has 2 columns: the Architect, then `api` at the right with the full height
And the pane of `api` runs the CLI of `api` in the folder of `api`, with `@loopness-agent = api`

### SC105 — No width for a column

Given the session in a window of 200 x 50 with the panes of the Architect, `api` and `web` in 3 columns
And a 4th column leaves fewer than 60 characters for each column
When a person runs `loopness pane open worker`
Then `worker` goes to the bottom of the column of `api`, the column with the fewest panes that is not the column of the Architect
And in a window of 100 x 50 with only the Architect, `pane open api web` puts the 2 panes under the Architect, and the 3 panes have the same height

### SC106 — A pane that is there

Given the session with a pane of `api`
When a person runs `loopness pane open api`
Then the window has the same panes
And when the CLI of `api` ended, `loopness pane open api` starts it again in the same pane

### SC107 — The CLI asks a question

Given the session, and the fake CLI of `api` that shows a trust question at its start
When a person runs `loopness pane open api`
Then the output tells that the CLI of `api` asks a question in its pane
And loopness typed nothing into the pane

### SC275 — A question after the input line (S11a)

Evidence: Codex 0.172.0 showed its input line about 400 ms after its start, and its question "Hooks need review" about 1 second later (the live check of S11a). `loopness reviewer open` said "Codex is ready", and Codex then waited for a person.

Given the session, and the fake CLI of `api` with `settle_ms = 2000` in `[clis.screen]` of its catalog entry, which shows its input line 1.5 seconds after its start, then a trust question 1 second later: the wait counts from the input line, not from the start
When a person runs `loopness pane open api`
Then the output tells that the CLI of `api` asks a question in its pane, not that it is ready
And loopness typed nothing into the pane

### SC108 — Close a pane

Given the session with the Architect, `api` and `web` in 3 columns
When a person runs `loopness pane close web`
Then the window has 2 columns, and the Architect and `api` keep the ratio of their widths
And `loopness pane close architect` gives an error that names `loopness --stop`
And for a busy pane, `pane close` gives an error, and `pane close --force` closes it
And a pane whose CLI ended closes with no `--force`, also when its last state is busy

### SC109 — The list of the panes

Given the session with the panes of the Architect and `api`, and the service `web` with no pane
When a person runs `loopness pane list`
Then the output has 1 line for each agent, with its pane, its CLI and its state, and `web` has no pane

### SC110 — The grid

Given the session with the Architect, `api` and `web`
When a person runs `loopness position`
Then the output has 1 line for each pane: its column, its row and its agent

### SC111 — Swap 2 panes

Given the Architect in column 1, `api` in column 2 and `web` in column 3
When a person runs `loopness position api web`
Then `web` is in column 2 and `api` in column 3

### SC112 — Move 1 pane

Given the Architect in column 1, `api` in column 2 and `web` in column 3
When a person runs `loopness position web 2 2`
Then `web` is at the bottom of column 2, and the window has 2 columns
And `loopness position web 3 1` puts `web` into a new column 3 again

### SC113 — A position that is not possible

Given the Architect in column 1 and `api` in column 2
When a person runs `loopness position api 5 5`
Then the command fails, and the error gives the number of rows of each column and the positions that are possible

### SC114 — Save the grid

Given the session with the Architect, `api` and `web`
When a person runs `loopness grid save`, then `loopness grid show`
Then `.loopness/state/grid.json` has the layout with the agent names
And the output of `grid show` names each agent with its size

### SC115 — A new session gets the saved grid

Given a saved grid with the Architect at the bottom of column 1 and `api` at the top, and `web` in a narrower column 2
When a new session opens the panes of `web` and `api`
Then the window has the saved positions of the 3 panes, and the ratios of the saved grid
And the board of the new session goes to the right of the Architect: the saved grid has no board

### SC116 — An agent that is not in the saved grid

Given a saved grid with the Architect and `api` only
When a new session opens the panes of `web` and `api`
Then the window has the layout of the rules, not of the saved grid
And with a saved grid that loopness cannot read, `pane open` tells it, and the rules place the pane

### SC117 — Undo a save

Given a saved grid A, and a second save of a grid B
When a person runs `loopness grid undo`
Then the saved grid is A, and a second `grid undo` makes B the saved grid again
