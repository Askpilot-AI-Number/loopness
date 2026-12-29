# Scenarios: the panes of a session

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/panes.rs`. They run on Linux and macOS, with a private tmux server, the fake AI agent CLI of `docs/scenarios/session.md`, and a window size that the test sets.

- The Architect opens the pane of a service when it needs it, with `loopness pane open` (decision D7). A pane runs its AI agent CLI as its pane command.
- A saved grid is the layout of a window with agent names in place of the panes, in `.loopness/state/grid.json`. When each agent with a pane is in the saved grid, `pane open` and `pane close` give the window the saved grid of these agents. Else the rules of `docs/scenarios/layout.md` apply.
- These scenarios check the rules with no board: the tests close the board pane first, except SC115. SC157 of `docs/scenarios/board.md` checks the rules with the board.

## Scenarios

### SC104 — A new column

Given the session of a project in a window of 200 x 50, with only the Architect pane
When the Architect runs `loopness pane open api`
Then the window has 2 columns: the Architect, then `api` at the right with the full height
And the pane of `api` runs the CLI of `api` in the folder of `api`, with `@loopness-agent = api`

### SC105 — No width for a column

Given the session in a window of 200 x 50 with the panes of the Architect, `api` and `web` in 3 columns
And a 4th column leaves fewer than 60 characters for each column
When the Architect runs `loopness pane open worker`
Then `worker` goes to the bottom of the column of `api`, the column with the fewest panes that is not the column of the Architect
And in a window of 100 x 50 with only the Architect, `pane open api web` puts the 2 panes under the Architect, and the 3 panes have the same height

### SC106 — A pane that is there

Given the session with a pane of `api`
When the Architect runs `loopness pane open api`
Then the window has the same panes
And when the CLI of `api` ended, `loopness pane open api` starts it again in the same pane

### SC107 — The CLI asks a question

Given the session, and the fake CLI of `api` that shows a trust question at its start
When the Architect runs `loopness pane open api`
Then the output tells that the CLI of `api` asks a question in its pane
And Loopness typed nothing into the pane

### SC275 — A question after the input line (S11a)

Evidence: Codex 0.172.0 showed its input line about 400 ms after its start, and its question "Hooks need review" about 1 second later (the live check of S11a). `loopness reviewer open` said "Codex is ready", and Codex then waited for a person.

Given the session, and the fake CLI of `api` with `settle_ms = 2000` in `[clis.screen]` of its catalog entry, which shows its input line 1.5 seconds after its start, then a trust question 1 second later: the wait counts from the input line, not from the start
When the Architect runs `loopness pane open api`
Then the output tells that the CLI of `api` asks a question in its pane, not that it is ready
And Loopness typed nothing into the pane

### SC614 — The start does not wait for the end of the dots

Given the CLI Codex of `api`, whose empty input line shows dots for 16 seconds (SC612)
When the Architect runs `loopness pane open api`, or the runner of a review starts a part on that CLI
Then the pane is ready after `settle_ms` (2 seconds), not after 16 seconds
And the first message arrives with the exit code 0

The test of the runner is in `tests/reviewers.rs`. The dots of the fake CLI never go away.

### SC615 — A text starts the time again

Given the CLI of `api` with `settle_ms = 2000`, whose input line is empty for 1 second, then has a text, then is empty again
When the Architect runs `loopness pane open api`
Then `api: Codex is ready.` comes only after the input line is empty for the full 2 seconds again

### SC616 — The other ends of the wait

Given the CLI of `api`, whose input line has a text for 30 seconds
When the Architect runs `loopness pane open api`
Then the output is `api: Codex did not show its input line in 30 seconds.`
And a dialog and a pane that closed give the texts of SC107 and SC302
And with a dim suggestion in the input line of Claude Code (SC288), the pane is ready

### SC108 — Close a pane

Given the session with the Architect, `api` and `web` in 3 columns
When the Architect runs `loopness pane close web`
Then the window has 2 columns, and the Architect and `api` keep the ratio of their widths
And `loopness pane close architect` gives an error that names `loopness --stop`
And for a busy pane, `pane close` gives an error, and `pane close --force` closes it
And a pane whose CLI ended closes with no `--force`, also when its last state is busy

### SC109 — The list of the panes

Given the session with the panes of the Architect and `api`, and the service `web` with no pane
When the Architect runs `loopness pane list`
Then the output has 1 line for each agent, with its pane, its CLI and its state, and `web` has no pane

### SC110 — The grid

Given the session with the Architect, `api` and `web`
When the Architect runs `loopness position`
Then the output has 1 line for each pane: its column, its row and its agent

### SC111 — Swap 2 panes

Given the Architect in column 1, `api` in column 2 and `web` in column 3
When the Architect runs `loopness position api web`
Then `web` is in column 2 and `api` in column 3

### SC112 — Move 1 pane

Given the Architect in column 1, `api` in column 2 and `web` in column 3
When the Architect runs `loopness position web 2 2`
Then `web` is at the bottom of column 2, and the window has 2 columns
And `loopness position web 3 1` puts `web` into a new column 3 again

### SC113 — A position that is not possible

Given the Architect in column 1 and `api` in column 2
When the Architect runs `loopness position api 5 5`
Then the command fails, and the error gives the number of rows of each column and the positions that are possible

### SC114 — Save the grid

Given the session with the Architect, `api` and `web`
When the Architect runs `loopness grid save`, then `loopness grid show`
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
And with a saved grid that Loopness cannot read, `pane open` tells it, and the rules place the pane

### SC117 — Undo a save

Given a saved grid A, and a second save of a grid B
When the Architect runs `loopness grid undo`
Then the saved grid is A, and a second `grid undo` makes B the saved grid again

### SC301 — The edges of the grid

Given a session with no saved grid
When the Architect runs `grid show`, `grid apply` and `grid undo`
Then `grid show` gives an error that names the file and tells that `grid save` saves it, and `grid apply` has nothing to do
And `grid undo` with no grid from before gives an error that names its file
And when only the grid from before exists, `grid undo` makes it the saved grid
And when the panes of a column of the saved grid closed, `grid apply` gives the other panes their places
And with the board and no Architect pane, `grid apply` has nothing to do
And when a pane opens between the 2 tmux commands of `grid save`, the save gives an error: the pane has no agent
And when Loopness cannot make the folder of the grid, the save gives an error that names the folder

### SC302 — The edges of the panes

Given a session with the panes of `api` and `web`
When a person runs the pane commands at their limits
Then `pane close`, `pane minimize` and `pane zoom` of an agent with no pane give an error that names the agent
And `pane list` shows the state of a pane, and `ended` for a pane whose CLI ended
And `pane close` with a saved grid that Loopness cannot read closes the pane, and tells that it did not use the saved grid
And `pane close` with a saved grid that applies gives the other panes their places from the grid
And when a pane opens while Loopness places a new pane, `pane open` tells that the new pane did not get its place, and `loopness position` can move it
And when the new pane closes before its CLI is ready, `pane open` tells it
And in a window with no space for 1 more pane, `pane open` gives an error: make the terminal window larger

### SC303 — The edges of position

Given a session with the Architect, `api` and `web`, each in its own column
When the Architect runs `loopness position` at its limits
Then an agent with no pane gives an error with the agents that have a pane
And a column or a row that is not a number, 4 arguments, and a row that does not exist each give an error with a hint
And a column that does not exist gives an error with the columns that are possible
And a swap of a pane with itself, and a move to the place where the pane is, have nothing to do
And a move in its own column moves the pane 1 row at a time
And a move of the last pane of a column to the bottom of that column, and of a pane alone in the last column to a new column, have nothing to do
And after a move to a new column, the columns have the same width
And a pane alone in its column can go to a new column at the right
And with the board, a pane can go to a new column when the board keeps its 24 characters
And in a window of 220 characters, the board keeps exactly 24. In a window of 219, it gets 23, and the move gives an error
And when each column then gets fewer than 40 characters, the move gives an error
And with exactly 40 characters for each column, in a window of 122 characters, the move works

### SC365 — Answers of tmux with the wrong form

Given the session of `shop` with a client, and a tmux that gives a layout and a size of a client with the wrong form
When the Architect runs `loopness pane open api`
Then the command fails with `tmux gave no layout for the window`
And `loopness log --popup` fails with `tmux gave no size for the client`
