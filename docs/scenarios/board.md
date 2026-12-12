# Scenarios: the board

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/board.rs` (Linux and macOS). SC150 and SC151 use no tmux and no sandbox: they run on each system.

- The board is the task list of the Architect. The file is `.loopness/state/board.json`, and the archive is `.loopness/state/board-archive.jsonl`. Git ignores `state/`: a tracked board file makes a service with the path `.` dirty, and the commit check needs a clean folder.
- A task has an ID (`B1`, `B2`, ...), a service, a title, a description, a status, a bundle and a note.
- The statuses, from the top of the board:

| Section | Status | Label | Color |
|---|---|---|---|
| DONE | `done` | done | green |
| READY | `integrated` | integrated, not released | yellow |
| READY | `ship` | SHIP, commit | yellow |
| IN WORK | `build` | in build | yellow |
| IN WORK | `review` | in review | yellow |
| IN WORK | `fix` | fix round | yellow |
| PLANNED | `planned` | planned | red |
| BLOCKED | `blocked` | blocked | red |
| WAITS FOR YOU | `you` | waits for you | red |

- The board keeps the 3 newest done tasks. An older done task goes to the archive.
- The commands and the board pane change the board file 1 at a time: they take the lock `.loopness/state/board.lock`.
- The board pane is a side pane at the right of the Architect pane. It has no agent: the messages and `pane list` do not see it. The Architect and the board are 1 cell of the layout.
- The service list is at the bottom of the board pane. The git columns of each service come from the git flow of the project:
  - The integration flow, column `<integration>`: the local integration branch against the branch on origin. `✓` is the same commit. `↑N` is the commits that only the local branch has, and `↓N` the commits that only origin has.
  - The integration flow, column `<release>`: the commits of `origin/<integration>` that `origin/<release>` does not have. A repository with no `origin/<integration>` compares its local release branch with `origin/<release>`.
  - The trunk flow: `<release>` is the local release branch against `origin/<release>`.
  - `files` is the number of uncommitted files in the service folder. A service folder that holds a different service does not count its files. A service with the path `.` does not count the files of `.loopness/`: the Architect writes its task bundles there.
- The board pane fetches each repository each 120 seconds. The fetch changes only the `origin/...` refs, and it asks no question. A value is grey when the last fetch of its repository failed.
- A SHIP task: the board records the HEAD of the service folder at the status `ship`. When the folder has no uncommitted file and its HEAD is a different commit, the person committed the work. The board pane checks each 30 seconds. `loopness board check` checks at once.

## Scenarios

### SC145 — Add a task

Given a project with the service `api`
When the Architect runs `loopness board add api "Add login"`
Then the output is `B1`, and the task has the status `planned`
And a second task gets `B2`
And the loop log has the line `board: B1 api added (planned): Add login`
And a service that the project does not have gives the exit code 2 and the list of the services
And a status that is not known gives the exit code 2 and the list of the statuses
And 20 adds at the same time give 20 tasks, each with its own ID

### SC146 — Change the status

Given the task B1 of `api`
When the Architect runs `loopness board set B1 build -n "round 1"`
Then the task has the status `build` and the note `round 1`
And the loop log has the line `board: B1 api planned → build`
And `loopness board set B1 ship` records the HEAD of the folder of `api` in the task
And a second `set B1 ship` after a commit keeps the HEAD of the first: the commit stays new

### SC147 — Edit and remove a task

Given the task B1 with a title and a description
When the Architect runs `loopness board edit B1 -t "New title"`
Then the title changes, and the description stays
And `loopness board rm B1` removes the task, and the loop log has the line `board: B1 removed`
And an ID that the board does not have gives the exit code 2
And a SHIP task that gets a different service records the HEAD of the folder of the new service

### SC148 — The done tasks and the archive

Given 3 tasks with the status `done`
When the Architect sets 1 more task to `done`
Then the board keeps the 3 newest done tasks, and the archive gets the oldest one
And `loopness board clear` moves each task to the archive
And the next task after the clear gets the next ID, not `B1`

### SC149 — The board as text

Given tasks in each section
When a person runs `loopness board list`
Then the first row is `BOARD <n> open` with the time, and the sections come in the order of the table, with DONE
And `loopness board list --json` gives the board file
And `loopness board show` gives the board with no DONE section, and the service list with the git columns

### SC150 — The frame of the task list

Given tasks in each section
When the board pane draws the task list
Then the list has no DONE section and no head row
And the ID and the title have the color of the status, the service is white, and the status label is grey
And the first line of each task has the red close cell at its right end
And a board with more lines than the pane shows the lines from the scroll position, and its last row is `lines: <n> above, <m> below`

### SC151 — The frame of the service list

Given the services `api`, `web` and `worker`
And `api` waits for a person, `web` has a pane, and `worker` has no pane
When the board pane draws the service list
Then the cell before `api` is red, before `web` green, and before `worker` dark grey
And below a dark grey line come `architect` and `codereview`, with no cell and no git columns
And a wide pane shows the titles of the git columns, a narrower pane the short titles, and a very narrow pane no columns
And a file count with no room shows the biggest number that has room and `+`, for example `99+`
And the last row is the loopness version in grey, or a message of the pane in black on green

### SC152 — The git state of a service

Given repositories with an origin
When the board reads the git state
Then the integration flow gives `↑1` for a local commit that is not on origin
And it gives `↑2` for 2 commits of `origin/develop` that are not on `origin/main`
And the trunk flow gives `✓` for a release branch at the commit of origin
And `files` of a service counts only its own folder, also in a repository with 2 services
And `files` of a service with the path `.` does not count the files of `.loopness/`

### SC153 — The fetch

Given a repository whose origin has a new commit and a new tag
When the board fetches the repository
Then `origin/main` gets the new commit, and the local branch, the tags and `FETCH_HEAD` do not change
And an origin that fails gives the values of the repository in grey
And a fetch over ssh gives ssh `BatchMode`, so ssh asks no question

### SC154 — The GIT section

Given a service with uncommitted files, a service with commits that are not released, and a clean service
When the board draws the task list
Then the GIT section has a line for the first 2 services, and no line for the clean service

### SC155 — The commit of a SHIP task

Given the session with the Architect pane, and the task B1 of `api` with the status `ship`
When the person commits the work in the folder of `api`, and the Architect runs `loopness board check`
Then B1 has the status `done` and the note `committed <short> <subject>`
And the loop log has the line `commit seen: api <short>, item B1 done`
And the Architect pane gets `COMMITTED api: <short> <subject>. Board item B1 is done.`
And a task whose folder has uncommitted files, or has the same HEAD, does not change
And a task whose folder git cannot read gets 1 loop log line, and a second check writes no second line

### SC156 — The board pane

Given a project with the services `api` and `web`
When a person starts the session
Then the board pane is at the right of the Architect pane, with the title `BOARD`
And the board pane shows the services
And `pane list` and `broadcast` do not see the board pane
And `loopness board pane close` closes it, and the Architect gets its width
And `loopness board pane open` opens it again

### SC157 — The layout with the board

Given the session with the board pane
When the Architect opens the pane of `api`
Then `api` gets a new column at the right of the board
And a pane that goes below the Architect gets the width of the Architect and the board
And the board is not a place of the move map
And a move in the column of the Architect keeps the board at the right of the Architect
And a new column that gives the board fewer than 24 characters is refused
And `loopness position architect api` refuses: the board stays at the right of the Architect
And `loopness grid save` then `loopness grid apply` keep the board at the right of the Architect

### SC158 — A click on a service

Given the board pane, and `api` has no pane
When the person clicks `api` in the board
Then the pane of `api` opens
And a click on `api` again makes its pane the active pane
And a click on the `architect` row opens no pane

### SC159 — The close cell of a task

Given the task B1 on the board pane
When the person clicks the close cell of B1
Then a popup asks `Remove B1 from the board?`
And No keeps the task
And Yes removes it

### SC160 — The wheel

Given a board with more tasks than the rows of the pane
When the person turns the wheel down on the board pane
Then the task list moves, and the row `lines: <n> above, <m> below` changes
And the service list does not move

### SC161 — The buttons of the board

Given the session with tmux 3.7 or newer
When the person clicks the red button of the board title line
Then a popup asks for a confirmation, and Yes moves each task to the archive
And the magenta button shows the loop log in a popup
And with a tmux older than 3.7, the title line of the board shows `BOARD` and no button
