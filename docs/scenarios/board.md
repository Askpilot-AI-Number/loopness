# Scenarios: the board

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/board.rs` (Linux and macOS). SC150, SC151, SC165, SC166, SC246, SC247, SC372, SC500, SC501, SC506, SC507, SC509 and SC510, and 1 test of SC505 and of SC508, use no tmux and no sandbox: they run on each system. SC162, SC163, SC220, SC221, SC249, SC250, SC427, SC431, SC433 and SC435 to SC437 are in `tests/dialog.rs`, and they run on each system. SC580 to SC582 also have tests in `src/ui/dialog.rs`, which run on each system, and SC582 has 1 test in `tests/dialog.rs`. SC251, SC252 and SC502 are in `tests/works.rs`, with the git fixture of the works. SC446 to SC451, SC457, SC460, SC463 and SC464 are in `tests/ship.rs`. SC583 to SC594 and SC596 are in `tests/board.rs` and `tests/dialog.rs` (the tests with no tmux) and in `tests/ship.rs` (the tests with a session). SC598 to SC605 are in the same files, and SC598 and SC604 also have 1 test in `src/board/messages.rs`. SC604 also has 1 test in `tests/works.rs`. SC594 also has 1 test in `tests/restore.rs` and 1 in `tests/config.rs`. SC595 is in `tests/instructions.rs`.

- The board is the task list of the Architect. The file is `.loopness/state/board.json`, and the archive is `.loopness/state/board-archive.jsonl`. Git ignores `state/`: a tracked board file makes a service with the path `.` dirty, and the commit check needs a clean folder.
- A task has an ID (`B1`, `B2`, ...), a service, a title, a description, a status, a bundle and a note.
- The statuses, from the top of the board:

| Section | Status | Label | Color |
|---|---|---|---|
| DONE | `done` | done | green |
| READY | `integrated` | integrated, not released | yellow |
| READY | `pr` | pull request | yellow |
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
- The blue cell at the right end of the row of each agent opens the popup for its AI agent CLI, its model and its effort. A new value applies at the next start of the CLI of the pane.
- The hover row: the row below the mouse pointer has a dark grey background. tmux sends no event when the pointer leaves the pane. So the hover row goes 0.4 seconds after a last movement on an edge cell of the pane, and 20 seconds after a movement on a different cell.
- A tooltip takes the place of the last row while the pointer is on a button of the board. tmux runs no command for a pointer on a title line, so a right-click on a title-line button shows its tooltip in the board for 8 seconds.
- The version check: the board pane runs `git ls-remote --tags` of the Loopness repository at its start and each 10 minutes. `LOOPNESS_RELEASES` gives a different repository, and `LOOPNESS_VERSION_CHECK=0` stops the check.
- The model check: the board pane runs the model command of a CLI 1 time a day, for example `agy models`, and it keeps the list. `LOOPNESS_MODEL_CHECK=0` stops the check. The scenarios are SC564 to SC569 of `docs/scenarios/catalog.md`.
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
When the Architect runs `loopness board list`
Then the first row is `BOARD <n> open` with the time, and the sections come in the order of the table, with DONE
And `loopness board list --json` gives the board file
And `loopness board show` gives the board with no DONE section, and the service list with the git columns

### SC150 — The frame of the task list

Given tasks in each section
When the board pane draws the task list
Then the list has no DONE section and no head row
And in a section, the tasks come in the order of their status: an integrated task comes before a ship task
And the ID and the title have the color of the status, the service is white, and the status label is grey
And the first line of each task has the red close cell at its right end
And a board with more lines than the pane shows the lines from the scroll position, and its last row is `lines: <n> above, <m> below`

### SC151 — The frame of the service list

Given the services `api`, `web` and `worker`
And `api` waits for a person, `web` has a pane, and `worker` has no pane
When the board pane draws the service list
Then the cell before `api` is red, before `web` green, and before `worker` dark grey
And below the row of each service come the branch and the path of its main folder (SC500)
And below a dark grey line come `architect` and `codereview`, with no cell and no git columns
And a wide pane shows the titles of the git columns, a narrower pane the short titles, and a very narrow pane no columns
And the titles and the values of the git columns end 1 character before the right edge
And a file count with no room shows the biggest number that has room and `+`, for example `99+`
And the last row is the Loopness version in grey, or a message of the pane in black on green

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

### SC280 — 2 commits in 1 check

In the loop of S11b, the board sent 1 `COMMITTED` message for each commit, all at the same time. The third send found the text of an other send in the input line of the Architect, and the message was lost.

Given the session with the Architect pane, and the tasks B1 of `api` and B2 of `web` with the status `ship`
When the person commits the work in the 2 folders, and the Architect runs `loopness board check`
Then B1 and B2 have the status `done`
And the Architect pane gets 1 message with 2 lines: `COMMITTED api: <short> <subject>. Board item B1 is done.` and the line of `web`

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
And the service list does not move: the wheel moves the list below the pointer (SC508)

### SC161 — The buttons of the board

Given the session with tmux 3.7 or newer
When the person clicks the red button of the board title line
Then a popup asks for a confirmation, and Yes moves each task to the archive
And the magenta button shows the loop log in a popup
And with a tmux older than 3.7, the title line of the board shows `BOARD` and no button

### SC162 — The frame of the CLI, model and effort popup

Given the agent `api` on Claude Code with Opus 5.5 and the effort `high`, in a live pane
And the catalog has a CLI whose program is not on the `PATH`
When the popup draws its frame
Then the heading is `AI agent CLI, model and effort of api`, and the next row is `Now: Claude Code · Opus 5.5 / high`
And the note says that the pane runs now and gets the new values at the next start of its CLI
And the rows of the CLIs, the models and the efforts show the selection in orange
And the CLI that is not installed is grey
And a CLI with a model row that is wider than the CLI row keeps each button in the popup, with its full label
And the popup is 142 x 23 cells, and each button has its exact area, from the left edge of the widest row
And in a popup of 50 cells, the CLI buttons get fewer cells, so that their row fits

### SC163 — The answers of the popup

Given the popup of `api` on Claude Code with Opus 5.5 and `high`
When the person clicks a different CLI
Then the default model and the default effort of that CLI are selected
And a click on Claude Code again selects Opus 5.5 and `high`
And a click on a grey CLI does nothing
And a click on a model with the effort `high` keeps `high`
And a click on the selected CLI keeps the selection
And a click on the first effort selects it, and a click on the third model selects that model
And when the effort of the pane is not an effort of its model, the default effort of the CLI is selected
And Save, or the key `s`, ends the popup with OK
And Cancel, or the key `c`, ends it with Cancel
And Escape and a click outside the buttons do nothing

### SC164 — The blue cell

Given the board pane with the service `api`
And `loopness model api` changed the model of `api` after the start of the board
When the person clicks the blue cell of `api`
Then the popup shows the model of the config now
And after a different model and effort, then Save, the popup writes the selection into its result file, and the board writes it into the table of `api` in `loopness.toml`
And the last row of the board shows the new values, also when the pointer was on the blue cell before the click
And Cancel in the popup of `api` changes nothing
And a click on the blue cell of `codereview` at once after the end of that popup opens the reviewers popup (SC222)

### SC165 — The frame of the hover row and of a tooltip

Given the service list
When the pointer is on the row of `api`
Then the row of `api` has a dark grey background
And a tooltip takes the place of the last row, in grey
And a tooltip that is longer than the row continues on the line above it
And a tooltip with no room in these 2 rows ends with `…`

### SC166 — The tooltip of each button of the board

Given the board pane with the task B1, the service `api` with a pane and `web` with no pane
When the pointer is on a button
Then the close cell of B1 gives `Remove B1 from the board: <title>`
And the blue cell of `api` gives its CLI, model and effort, and `Click to change them.`
And the row of `api` gives `Go to the pane of api.`
And the row of `web` gives `Open the pane of web and start Claude Code in it.`
And the row of `architect` gives no tooltip, but its blue cell does

### SC167 — The hover in the pane

Given the board pane in a terminal
When the pointer moves over the row of `api`
Then the row of `api` has the dark grey background, and the last row shows its tooltip
And after a movement on an edge cell of the pane, the hover row and the tooltip go in less than 2 seconds
And a press of the right button on the row is not a movement: it shows no tooltip

### SC168 — The tooltips of the title-line buttons

Given the session with tmux 3.7 or newer, with the panes of the Architect and `api`
When the person right-clicks the close button of `api`
Then the board shows `Close the pane of api. A question comes first.`, also when the pointer was on the board before
And a right-click on the close button of the Architect shows the text of the full session
And a board pane in copy mode gets no key, and it stays in copy mode
And with no board pane, the message line of the client shows the tooltip

### SC169 — The version check

Given a releases repository with the tag `v99.0.0`, and the installed version 0.1.0
When the Architect runs `loopness board show` with `LOOPNESS_RELEASES` set to that repository
Then the last row is `loopness v0.1.0  new version v99.0.0`, white on red in a terminal
And a repository with only older tags or with a tag that is not `vX.Y.Z`, a repository that fails, or `LOOPNESS_VERSION_CHECK=0` gives the row `loopness v0.1.0`
And with no value in `LOOPNESS_RELEASES`, the check asks the Loopness repository on GitHub

### SC220 — The frame of the reviewers popup

The blue cell of `codereview` opens the reviewers popup: the AI agent CLI, the model and the effort of the lead and of each part of parts mode (`docs/scenarios/reviewers.md`).

Given the lead on Claude Code with Opus 5.5 and `high`, and the tests part with Haiku 5.5 and `low`
When the popup draws its frame
Then the heading is `AI agent CLI, model and effort of each reviewer`, and the note says that a part that runs keeps its model
And the selector row has Lead, Correctness, Scenarios, Tests and Security, with Lead in orange
And the rows of the CLIs, the models and the efforts show the selection of the lead
And the popup is 142 x 25 cells, and the selector row starts at the left edge of the widest row

### SC221 — The answers of the reviewers popup

Given the reviewers popup of SC220
When the person clicks Tests in the selector row
Then the rows show the selection of the tests part: Haiku 5.5 and `low`
And a click on Sonnet 5.5 changes the tests part, and a click on Lead shows Opus 5.5 again
And a click on Codex for the lead also moves each part with the selection of the lead to Codex, and the tests part keeps Sonnet 5.5
And Save, or the key `s`, ends the popup with OK, and the result file has the 5 selections, with Sonnet 5.5 for `codereview.tests`
And Cancel, or the key `c`, ends it with Cancel

### SC222 — The blue cell of codereview

Given the board pane
When the person clicks the blue cell of `codereview`, selects Sonnet 5.5 for the lead and Haiku 5.5 for the tests part, then Save
Then `loopness.toml` has the model of the lead in `[agents.codereview]` and the CLI, the model and the effort of the part in `[reviewers.parts.tests]`
And the last row of the board says `Saved: codereview, codereview.tests.`
And when the person then selects Codex for the lead and Save, the lead runs Codex, the tests part keeps Claude Code with Haiku 5.5, and the security part runs Codex
And the config change of 1 Save is 1 write: all of it, or none

## The board of a work (S9b)

The board pane of the session of a work (`docs/scenarios/works.md`) shows the worktrees of the work. These are the rules of the devkit (2026-11-27 to 2026-12-01):

- **The worktree row:** below the lines of the main folder of each service with a worktree, the branch of the worktree, then a row with the path of the worktree (`~/work/shop/.loopness/works/fix/tree/api`; the end stays when the row has no room) and the git columns of the worktree (SC501). The row is grey. Its key is `worktree:<service>`: it can be the hover row, and a click on its text does nothing.
- **The git columns of a worktree** use its HEAD: the integration column is HEAD against `origin/<integration>`, the release column is the commits of HEAD that `origin/<release>` does not have, and `files` is the uncommitted files of the worktree. In the trunk flow, the 1 branch column is HEAD against `origin/<release>`.
- **The magenta cell** (`#870087`) is on the row of a service with a worktree, with 1 empty cell between it and the blue cell. Each other row of the work has a space in that place, so the git columns end in the same column. The text form is `~`. A click shows the sync popup.
- **The red cell** (`#ff0000`) is on the worktree row, in the column of the magenta cell. The text form is `x`. A click shows the close popup of the worktree.
- **The work rows:** above the version row, a thin line, ` work: <name>` (white on black), and the folder of the work (grey; the end stays when the row has no room).
- The board of the main session has no line of a worktree, no magenta place and no work row.
- **The sync popup:** the heading `WORK SYNC  <service>`, the question, the folder and the branch of the worktree, the new commits, the own commits and the uncommitted files at the last fetch, the rule "Fast-forward only", and a warning when the agent of the service is busy or a review of the service runs. Sync (`y`) or Cancel (`n`). Sync runs `loopness work sync <work> <service> --events`, and the popup shows the live view of `docs/scenarios/works.md`. At the end, Close (Enter). The exit code: 100 when the sync is good, 102 when it is not, 2 for Cancel.
- **The close popup:** the heading `CLOSE WORKTREE  <service>`, the folder and the branch, then the check: the uncommitted files (8 at most, then the number of the others), the commits that only the branch of the work or its HEAD has (the rule of `work remove`), with the files of these commits, a review of a service of the worktree that runs, and a busy agent of a service of the worktree. A repository with more than 1 service has 1 worktree: the popup names each service, because the close removes each of their panes. With an uncommitted file or a review that runs, the close is not possible: only OK (Enter). Else Close (`y`) or Cancel (`n`). Close runs `loopness work remove <work> <service>` and shows its lines, then OK. The exit code: 100 when the worktree is removed, 102 when it is not, 2 for Cancel.

### SC246 — The service list of a work

Given the services `api` and `web`, and the worktree of `api` in the work `fix` with 1 new commit on origin and 1 uncommitted file
When the board pane of the work draws the service list in a pane of 70 cells (the text form)
Then the row of `api` ends with `~ #`, and below it come its 2 lines, the branch of its worktree, and the worktree row `   ~/work/shop/.loopness/works/fix/tree/api` with the values of the worktree and `x` in the column of `~`
And the row of `web` has a space in the place of `~`, and its git columns end in the same column as the columns of `api`
And above the version row are ` work: fix` and the folder of the work
And the service list of the main session has no worktree row, no `~` and no work row

### SC247 — The cells of a worktree

Given the service list of SC246 in a pane of 70 cells
When the pointer is on the magenta cell of `api`, then on the red cell of its worktree row, then on the folder of the worktree row
Then the click areas give the key `api` and the key `worktree:api`, 4 rows below the row of `api`
And the tooltips say "Sync the worktree of api with origin/main: 1 new commit. Fast-forward only.", then "Close the worktree of api: a check of its changes, then a question.", then nothing

### SC249 — The sync popup

Given the sync popup of the worktree of `api` (folder, branch `work/fix`, 2 new commits, 1 own commit, 0 uncommitted files, base `origin/develop`) with the warning that the agent of `api` is busy
When the popup draws its question
Then it has the heading `WORK SYNC  api`, the question "Bring the worktree of api forward to origin/develop?", the line of the commits, "Fast-forward only", the warning, and the buttons Sync and Cancel
And `n` gives Cancel, and `y` starts the sync
And a click on Cancel gives Cancel, and a different key does nothing
And the question comes right after the heading, with 1 empty row between 2 lines
And while the sync runs, the footer says "The sync runs. Close ends the popup after it."
And the live view takes its rows from the `start` event of the sync: the worktree of the services `api` and `worker` is 1 row, `api, worker`
And with the events of a good sync, the live view has that row with a check mark, `100%` and `HEAD = origin/develop · 2 new commits`, the summary `1/1 worktrees`, the end line, and the button Close; Enter gives 100
And then a click on Close also gives 100, and a different key does nothing

### SC250 — The close popup

Given the close popup of the worktree of `api`
When the worktree has 1 uncommitted file `draft.txt`
Then the popup has the heading `CLOSE WORKTREE  api`, the file, the line that the close is not possible, and only the button OK
And when the worktree has no uncommitted file but 1 commit of its own, the popup has the amber line, the commit `1a2b3c4 own` and its file, "The branch keeps them after the close", and the buttons Close and Cancel
And then the popup does not say "No change"
And when the worktree has the services `api` and `worker`, the popup says that the panes of `api` and `worker` close
And with 1 service and no agent that works, the popup says that the pane of `api` closes, and it has no warning
And when a review of `api` runs, the close is not possible
And `y` starts the close, and with the result lines of the close, the popup shows them and OK; Enter gives 100
And after the close, a press on OK also gives 100, and a different key does nothing

### SC251 — The magenta cell in the board

Given the session `shop-fix` of the work `fix` in a terminal, and the worktree of `api` 1 commit behind `origin/main`
When the person clicks the magenta cell of `api`, and presses `y`
Then the popup `WORK SYNC  api` shows the live view, and its end line
And after Enter, the worktree is at `origin/main`, and the last row of the board says "api: the worktree is at origin/main."

### SC252 — The red cell in the board

Given the session `shop-fix` of the work `fix` in a terminal, with the clean worktree of `api`, and a commit of the local `main` that origin does not have
When the person clicks the red cell of the worktree row of `api`
Then the popup `CLOSE WORKTREE  api` says that nothing is lost: the commit is on `main`
And after `y`, it shows "worktree removed: api", and after Enter the popup goes, and the folder of the worktree is gone
And the last row of the board says "api: the worktree is removed."
And the board pane has no worktree row of `api`

### SC309 — The edges of the board file

Given a project with the services `api` and `web`
When a person runs the board commands at their limits
Then a board file with no number of the next task gives the first task the ID B1
And a clear of an empty board makes no archive, and a clear of 1 task tells "1 task"
And the states `integrated` and `review` show with their names and their labels
And a task that is not on the board gives an error with the tasks of the board
And when 2 done tasks are older than the 3 newest, `board set` moves the 2 to the archive
And an archive or a board file that Loopness cannot write or read gives an error
And a board file that is not valid gives an error
And in a project with no service, `board add` gives an error: the services are `none`

### SC310 — The edges of the commit check

Given a SHIP task of `api`
When the commit check runs
Then for a task of a folder with no commit at the state `ship`, only a later commit moves the task to done
And a task that is not SHIP any more when the check writes the board stays as it is
And a task of a service that is not in the project gives 1 line in the loop log
And a task of a folder that does not exist gives 1 line in the loop log
And a task of a work with no worktree of its service gives 1 line in the loop log

### SC311 — The edges of the frame

Given the frames of the board in a pane of each width
When Loopness draws them
Then a task with a note and no description shows the note alone
And the tooltip of the sync cell of a worktree 12 commits behind tells "12 new commits"
And a git cell with no room for its numbers shows the arrows only
And a git cell with just room for its numbers shows them: `↑1↓1` in a cell of 4
And in a pane of 10 characters, the path of a worktree keeps 1 character
And with no git column and no buttons, the row of a worktree has its path only
And with no agent, the service list has no row below the line

### SC312 — The edges of the git state

Given a project with the integration flow, and a repository with no integration branch on origin
When the board reads the git state of its service
Then the second column has the state of the release branch: the work of the service is there

### SC314 — The edges of the board pane commands

Given a session with the board pane
When the Architect runs `board pane open`, `board pane close` and `board show` at their limits
Then `board pane open` tells that the board is open already
And when the program of the board ended, `board pane open` starts it again
And `board show` shows the open pane of `api` while the session runs
And when a list of the panes fails for a moment, `board show` shows no pane
And a second `board pane close` tells that the board is not open
And `board pane open` with no Architect pane gives an error

### SC315 — The folder of a work in the board

Given a work whose folder is in the home folder of the person
When the board pane of the work draws its rows
Then it shows the folder of the work from `~`

### SC316 — The clicks and the messages of the board

Given a session with the board pane, and a pane of `api`
When a person clicks the board, and tmux gives the board other input
Then a click on a row with no service or on the row of the Architect changes nothing
And a key and the release of a button change nothing
And 2 clicks on a service in 1 read open 1 pane
And when the pane of the service closed and the board does not know it yet, the click tells the error of tmux
And when the pane of a service cannot open, the board tells the cause, and the message goes after 30 seconds
And the tooltip of a title-line button shows only for a value with a tab and a time that is not too old
And the tooltip of a title-line button goes after its time

### SC317 — The board with no popup

Given a session with the board pane, and no tmux client
When a person clicks the close cell of a task or a blue cell
Then the board tells that it has no tmux client for the popup
And a config that is not valid keeps the config from before, and a board file that is not valid gives a message
And when the catalog of the board does not have the model of the config, the blue cell tells the error
And the error names the key of the config
And when `pane open` from the board ends with no error text, the board tells that the pane did not open

### SC318 — The program of Loopness is gone

Given a board pane that runs a program of Loopness that an update removed
When a person clicks a service with no pane
Then the board tells that it cannot start loopness

### SC319 — The answers of the popups

Given a session with the board pane, a task, and a terminal
When a person answers the popups of the board
Then a Save with no change changes nothing
And a click on a second blue cell or on a close cell while a popup shows opens no second popup
And a Save of the model popup or of the reviewers popup that cannot write the config tells the error
And Cancel and a Save with no change of the reviewers popup change nothing
And a change of 1 part writes only the table of that part
And the removal of a task that Loopness cannot write tells the error
And when the client goes before the popup shows, the board tells the error of tmux

### SC321 — The board pane tells a new version

Given a session whose tmux server has the version check on, and a repository of the releases with a newer tag
When the board pane runs
Then its last row names the new version
And after a check with no answer, the board pane goes on, and its last row names only the installed version

### SC335 — A click right after a change of the size

The board reads its size at the start of a pass, and an idle pass waits 2 seconds. tmux fits the old frame to a new size at once (tmux 3.7c). Before this fix, a click in that time used a row of the old frame: SC320 found it.

Given a session with the board pane and the services `api` and `web`
When the window gets smaller, and a person clicks at once on the row of `api` of the old frame
Then the board drops the click, and no pane opens
And the board draws the frame of the new size at once
And then a click on the new row of `api` opens its pane

### SC339 — Input with no answer

Given the model popup and the reviewers popup
When a person presses outside each area, or types a key that is not `s` or `c`
Then the popup gives no answer, and the selections do not change

### SC340 — The edges of the sync view and of the close popup

Given the sync view and the close popup of a worktree at their limits
When Loopness draws them and reads their input
Then a sync that does not start shows its error, also with no color
And a worktree whose sync fails with no safe cause gets the red mark
And the close popup lists its first 8 files, then "… and N more". A list of 8 files shows each file, with no "more" line
And the summary bar of the sync view shows the mean of the rows: 1 row at 50% and 1 row at 0% give 25%
And the mark of a row that runs is the frame of the spinner at its time, with a new frame each 80 ms
And in 80 cells, with names of 3 letters, the bar of a row has 21 cells, and the summary bar has 31
And in color, the name is white and bold
And a long failure continues on the next rows, under the name: 8 cells from the left edge for a name of 3 letters
And the end line counts only the worktrees whose sync is good
And when the agent of the service works, the close popup warns that the close stops it
And a press on Close starts the close, and a press outside each area or a different key does nothing
And while the close runs, each input does nothing, and the result shows its notes
And the result comes right after the heading, with 1 empty row before its notes. A good result is green, and a failure is red

### SC370 — The board pane whose terminal goes away

Given the board pane on a terminal, with an output that no program reads
When the board pane draws its first frame
Then the board pane ends with the exit code 0 and no error
And the terminal gets its settings back: `icanon` and `echo`

### SC372 — The time of the next pass

The board pane waits for input between 2 passes. A test cannot control the clock. So the test gives the times to the function that calculates the wait.

Given the board pane after a pass, with a period of 2 seconds
When it waits for the next pass
Then it waits 2 seconds
And after a new size, it waits 0.5 seconds until the time of the full frames ends
And it waits only until the hover row ends, or until the tooltip of a title-line button ends
And it waits 50 ms or more

### SC423 — The popup offers the listed models of the account

Given the test cache of `docs/scenarios/catalog.md` as the model cache of Codex. Codex writes it while the board runs
And the agent `api` on Claude Code
When the person opens the popup of `api` and clicks Codex
Then the model row has `gpt-b`, then `gpt-a`, and no other model
And after a click on `gpt-b`, the effort row has `low`, `medium` and `max`

### SC427 — The popup keeps the model of the agent now

Codex hides a model before it retires it. With no button for that model, Save changes the model with no click.

Given the test cache of `docs/scenarios/catalog.md`, and the agent `api` on Codex with `gpt-c` and the effort `low`
When the popup of `api` draws its frame
Then the model row has `gpt-b`, `gpt-a` and `gpt-c`, and `gpt-c` is the selection
And Save with no click writes `codex`, `gpt-c` and `low`
And the popup of an agent on Codex with `gpt-a` has no button `gpt-c`
And with a `priority` of `gpt-c` between the 2 listed models, `gpt-c` is also the last button

### SC431 — The model row wraps

Given a CLI with 9 models, each with a label of 13 characters
When the popup draws its frame in 100 cells
Then the model buttons are in 2 rows: 5 buttons, then 4
And each button shows its full label and has its exact click area
And no button goes past the right edge, and the effort row is below the last model row
And the popup asks tmux for 1 row more than with 1 model row, also when a CLI with 1 model row is the selection
And in 164 cells or more, the 9 buttons are in 1 row
And the reviewers popup shows the same rows

### SC433 — A part does not follow the lead to a model that it does not have

Given the test cache of `docs/scenarios/catalog.md`, the lead reviewer on Codex with `gpt-c`, and the tests part on Codex with `gpt-a`
When the person selects `gpt-a` for the lead, and then `gpt-c` again
Then the tests part keeps `gpt-a`: its model row has no `gpt-c`
And the security part, which has the values of the lead, follows the lead to `gpt-c`

### SC434 — The model cache goes away while the board runs

The cache is an internal file of the CLI. A new version of the CLI can change its form while the board runs.

Given the test cache of `docs/scenarios/catalog.md`, and a board whose popup offered `gpt-b` and `gpt-a`
When the cache is not usable, and the person opens the popup of `api` and clicks Codex
Then the model row has the models of the catalog, and no `gpt-b`
And with a usable cache again, the model row has `gpt-b` again

### SC435 — An effort button shows its full label

Given a model with the efforts `low`, `medium`, `high`, `xhigh`, `max`, `ultra` and `persistent`
When the popup draws its frame in 100 cells or more
Then the effort row has 7 buttons in 1 row, and the last button shows `persistent`
And each effort button of the row has 12 cells: the longest label and 2 cells
And each button has its exact click area

### SC436 — The effort row wraps

Given the model of SC435
When the popup draws its frame in 78 cells
Then the effort buttons are in 2 rows: 5 buttons, then 2
And each button shows its full label and has its exact click area
And the popup asks tmux for 1 row more than with 1 effort row, also when a model or a CLI with 1 effort row is the selection
And with 2 model rows and 2 effort rows, it asks for 2 rows more than with 1 and 1, also when a CLI with 1 and 1 is the selection
And the reviewers popup shows the same rows

### SC437 — A row of short efforts keeps its buttons

Given a model with the efforts `low`, `medium` and `high`
When the popup draws its frame
Then each effort button has 10 cells
And in a popup of 50 cells, the efforts `low`, `medium`, `high`, `xhigh` and `max` are in 2 rows: 4 buttons of 10 cells, then 1

### SC446 — The commit of a `pr` task

On 2026-12-20, the board set a task to `done` at the commit, and its pull request was still open.

Given B1 of `api` with the status `pr`
When the agent of `api` commits its work on the branch `feat/x`
Then B1 keeps the status `pr`, and the Architect gets no `COMMITTED` message

### SC447 — The checks of a pull request pass

Given B1 of `api` with the status `pr`, the branch `feat/x` with the open pull request 12, and 3 checks that run
When the 3 checks end: 2 with success, and 1 skipped
Then the Architect gets 1 message: `CHECKS PASSED api: pull request 12, 3 checks. Board item B1.`
And the loop log has 1 line for it
And while a check runs, and while the branch has no pull request, the Architect gets no message
And the next reads of the same head commit send no second message, also after a new start of the board pane

### SC448 — A check of a pull request fails

Given the state of SC447
When the checks end: `tests` with a failure, and `lint` with success
Then the Architect gets 1 message: `CHECKS FAILED api: pull request 12: tests. Board item B1.`
And after a new head commit whose 2 checks pass, the Architect gets `CHECKS PASSED api: pull request 12, 2 checks. Board item B1.`

### SC449 — A pull request with no check

GitHub makes the checks some seconds after the push, and a repository with no CI has no check.

Given B1 with the status `pr`, and the open pull request 12 with 0 checks
When 120 seconds pass after the board saw its head commit for the first time
Then the Architect gets 1 message: `CHECKS NONE api: pull request 12 has no check. Board item B1.`
And before the 120 seconds, the Architect gets no message
And when a check comes in that time, SC447 or SC448 applies

### SC450 — A pull request that a person merged

Given B1 with the status `pr`, and a person merged the pull request 12 on GitHub
When the board reads the pull request
Then the Architect gets 1 message: `MERGED api: pull request 12, not by the loop. Board item B1.`
And B1 keeps the status `pr` until `loopness pr merge api` runs (SC452)

### SC451 — `gh` gives an error

Given B1 with the status `pr`, and `gh` gives an error for each call
When the board reads the pull request 3 times
Then the loop log has 1 line with the cause, the Architect gets no message, and the board pane continues

### SC457 — The edges of the watch of the pull requests

Given the tasks B1 and B2 of `api`, and B3 of `web`, with the status `pr`
When the board reads the pull requests
Then the Architect gets 1 message with 1 line for each service, and the line of `api` ends with `Board items B1, B2.`
And when `api` has a pull request and `web` has none, the Architect gets only the line of `api`
And a pull request that a person closed with no merge gives no message
And a folder on a branch of the git flow has no pull request for the board: `gh` gets no call
And a pull request from a fork with the same branch name does not count
And a pull request that cannot have the work of a task gives no message for that task: its head commit is a commit before the HEAD at the status `ship`, or it is that HEAD and the folder had uncommitted files at that time
And the merge by a person of a pull request that has the work gives `MERGED`, also when the board did not see the pull request before
And a service that the config does not have, a folder that git cannot read, and a computer with no `gh` give 1 loop log line for each task

### SC458 — The status `pr` on the board

Given a task of `api` with the status `pr`
When the board draws its frame
Then the task is in the section `READY`, between `integrated` and `ship`, in yellow, with the label `pull request`

### SC460 — The status `pr` by hand

A task gets `pr` only from `ship`. The command is for a ship dispatch that the CLI took after `send` gave the exit code 3.

Given `ship = "auto"`, and B1 of `api` with the status `review`
When the Architect runs `loopness board set B1 pr`
Then the exit code is 2, B1 keeps the status `review`, and the error says that only a task with the status `ship` can get `pr`
And `loopness board add api "x" -s pr` gives the exit code 2, and the board gets no task
And with B1 in the status `ship`, `loopness board set B1 pr` of the Architect gives B1 the status `pr`, when the 5 conditions of a ship dispatch are true
And it gives the exit code 2 with `ship = "person"`, for the agent `api`, in a work, and for a service that shares its repository

### SC463 — The watch in the integration flow

In the trunk flow, the target branch is the release branch. In the integration flow, they are 2 branches.

Given the integration flow with the integration branch `develop` and the release branch `main`, and B1 of `api` with the status `pr`
And the folder of `api` is on `develop`, and `gh` has an open pull request with the head `develop`
When the board reads the pull requests
Then `gh` gets no call for `api`, and the Architect gets no message
And with the folder on `main`, and a pull request with the head `main`, the result is the same

### SC464 — The default time between 2 reads

Given an environment with no `LOOPNESS_PR_PERIOD`
When the board gets the time between 2 reads of a pull request
Then the time is 30 seconds
And with `LOOPNESS_PR_PERIOD=1`, the time is 1 second

## The branch and folder lines (version 0.4.0)

These are the rules of the lines below each service, and of the limit of the service box (2026-12-20):

- **The main folder** of a service is its folder in the project root. **The worktree** of a service is its folder in the `tree/` of a work.
- **Line 1** is the branch of the main folder, and **line 2** is the path of the main folder. Each service has them, in each board.
- In the board of a work, a service with a worktree has 2 more lines: **line 3**, the branch of the worktree, and **line 4**, the worktree row with the path of the worktree.
- The lines 1, 2 and 3 start in the column of the service name. They have no key: no hover row, no click and no tooltip. Their text ends at the last cell of the git columns or before it.
- A path is the full path of the folder, with `~` in place of the home folder. A path or a branch with no room keeps its end: `…`, then the end.
- A branch line shows the result of `git branch --show-current`, `detached at <short commit>` for a checkout of a commit, and `-` in grey when git cannot read the folder. It gets a new value at each read of the git state.
- Line 1 is dark yellow (`38;5;136`) when the main session of the project has a live pane of the service. Line 3 is dark green (`38;5;28`) when the session of the work has a live pane of the service. A pane that waits for a person is a live pane. Else a branch line is grey. A path line is grey.
- In the board of a work, the panes of the main session count only when that session is the session of this project.
- **The limit:** the service box has the rows of the pane divided by 2 at most. Then only the rows of the services scroll, with the rule of the task list, and the area of the services has 2 rows at the least. The wheel moves the list below the pointer. An arrow key moves the task list.

### SC500 — The lines of a service in the main session

Given the main session of the project `~/shop` with the services `api` and `web`, in a pane of 70 cells
And the main folder of `api` on the branch `feat/x` with a live pane, and the main folder of `web` on `main` with no pane
When the board pane draws the service list
Then below the row of `api` come the rows `   feat/x` and `   ~/shop/api`
And below the row of `web` come the rows `   main` and `   ~/shop/web`
And `feat/x` is dark yellow, `main` of `web` is grey, and the 2 path rows are grey
And no service has a worktree line
And the row of each service keeps its cell, its git columns and its blue cell

### SC501 — The lines of a service in a work

Given the session of the work `fix` of the project `~/shop`, with a live pane of `api`, in a pane of 70 cells, and the main session does not run
And the worktree of `api` on the branch `work/fix`, the main folder of `api` on `main`, and `web` with no worktree
When the board pane of the work draws the service list
Then below the row of `api` come `   main`, `   ~/shop/api`, `   work/fix`, and the worktree row `   ~/shop/.loopness/works/fix/tree/api` with its git columns and its red cell
And below the row of `web` come `   main` and `   ~/shop/web` only
And `work/fix` is dark green, and `main` of `api` is grey

### SC502 — Each branch line follows the pane of its session

Given the work of SC501, and the main session runs with a live pane of `api`, and the session of the work has no pane of `api`
When the board pane of the work draws the service list
Then `main` of `api` is dark yellow, and `work/fix` is grey
And a pane of `api` that waits for a person gives the same colors as a live pane
And a session of a different project with the name of the main session gives a grey line 1
And `loopness board show` in a pane of the work gives line 1 the color of the main session too

### SC503 — A new branch shows

Given the board pane, and the main folder of `api` on `main`
When a person runs `git switch -c feat/y` in the folder, and the board reads the git state again
Then line 1 of `api` shows `feat/y`

### SC504 — A folder with no branch

Given the main folder of `api` at a checkout of the commit `1a2b3c4`, and the folder of `web` in no repository
When the board pane draws the service list
Then line 1 of `api` shows `detached at 1a2b3c4`
And line 1 of `web` shows `-` in grey

### SC505 — A path with no room

Given the work `fix` of the project `~/a-long-folder-name-of-40-characters-here/shop`, with the worktree of `api`, in a pane of 40 cells
When the board pane of the work draws the service list
Then line 2 of `api` starts with `   …`, and its path ends with `/shop/api` at the last cell of the git columns
And the worktree row of `api` starts with `   …`, and its path ends with `/tree/api`, 1 cell before its git columns
And a branch with more characters than its row starts with `…` and keeps its end
And a project outside the home folder shows its full path with no `~`

### SC506 — The limit of the service box

Given the main session with 8 services, and a board pane of 40 rows
When the board pane draws its frame
Then the service box is the last 20 rows of the pane, and the task list has the first 20 rows
And the title row, the rows of `architect` and `codereview`, and the version row are on the screen
And the area of the services has 12 rows: the first 11 rows of the services, then the row `lines: 0 above, 13 below`

### SC507 — A box that needs fewer rows

Given the main session with 2 services, and a board pane of 40 rows
When the board pane draws its frame
Then the service box has 14 rows and no `lines:` row, and the task list has 26 rows

### SC508 — The wheel on the service box

Given the frame of SC506
When the person turns the wheel down 1 step with the pointer on the service box
Then the rows of the services move 3 rows, and the last row of the area is `lines: 3 above, 10 below`
And the task list does not move
And at the end of the list the row is `lines: 13 above, 0 below`, and 1 more step changes nothing
And with the pointer on the task list, the wheel moves the task list, and the rows of the services do not move
And an arrow key moves the task list, also with the pointer on the service box, and the rows of the services do not move

### SC509 — The click areas after a scroll

Given the frame of SC508 after 1 wheel step
When the pointer is on the row of a service, then on line 1 of a service, then on the `lines:` row
Then the click areas give the key of that service, then no key, then no key
And in the board of a work, the worktree row gives the key `worktree:<service>` at its row on the screen

### SC510 — A low pane

Given the board pane of a work with 20 rows and 2 services with worktrees
When the board pane draws its frame
Then the title row, the 2 agents, the work rows and the version row show
And the area of the services has 2 rows: the row of the first service, then the row `lines: 0 above, 9 below`

### SC511 — The board as text

Given the project of SC500
When a person runs `loopness board show`
Then the service list has the 2 lines of each service, and no `lines:` row

## The popups in a small terminal

A popup cannot be higher than the terminal. These rules apply to the question, the refusal, the move map, the list of the panes that wait, the CLI popup, the reviewers popup, the sync popup and the close popup. The popup of the loop log has its own scroll (SC140).

- The rows above the buttons scroll. The buttons stay at the bottom.
- The mouse wheel, Page Up, Page Down, Home, End and the arrow keys up and down move the rows.
- The empty row above the buttons shows the number of the lines that are out of view: `lines: 3 above, 9 below`. A side with no line does not show.
- Empty rows at the end of the text need no scroll. A popup in which only these rows have no room shows no mark.
- A terminal with no room for the buttons and 1 row (4 rows or fewer in the border) shows the first row, with no scroll and no mark.
- When the size of the terminal changes, tmux 3.7c gives an open popup the size that fits, and it gives the first size back when there is room. The sync popup draws its frame for the new size in 1 second, and the close popup in 0.2 seconds. Each other popup draws it at the next key or click.

### SC580 — A popup that is too high

Given a terminal of 80 x 24, and a model popup that needs 30 rows
When a person opens the popup
Then Save and Cancel show at the bottom, and a mark shows that more rows are below
And the mouse wheel, Page Down and End move the rows above the buttons, and then a mark shows that more rows are above
And the arrow keys move the rows by 1, Page Up moves them up, and Home shows the first row
And a click on a model or an effort after a scroll selects the button below the mouse
And a row that is out of view has no click area
And the keys `s` and `c` work at each scroll position
And when a click on a CLI gives fewer rows, no empty part shows below the last row
And when a change gives more rows, the scroll position stays

### SC581 — A popup with room

Given a terminal of 200 x 50, and a model popup that needs 30 rows
When a person opens the popup
Then the popup shows each row, with no mark
And the mouse wheel changes nothing

### SC582 — The other popups that are too high

Given a terminal of 80 x 24, and a popup of a question whose text needs more rows than the terminal has
When the popup opens
Then its buttons show, and the text above them scrolls as in SC580
And the question shows its full text: it has no maximum number of lines
And the model, reviewers, sync and close popups scroll in the same way
And a terminal that is too low for the buttons and 1 row shows the first row, with no mark

## What the board waits for

The board waits for events of other systems, and then it tells the Architect: the checks of a pull request, a merge, a commit of the person. The section `WAITS` shows each such wait. These are its rules (2026-12-23):

- **The rows:** 1 row for the messages to the Architect that wait (SC604), then 1 row for each stuck reviewer, then 1 row for each service with a `pr` task, then 1 row for each service with a `ship` task. A row has the loader, the service, a short text and the time of the wait. The row of a stuck reviewer is red. It has no loader, because nothing works there, and its text has the time. With no wait, the section does not show.
- **The place:** directly above the title `SERVICES`. The task list gets fewer rows.
- **The limit:** the section with its title has 1/4 of the rows of the pane at most, and 1 row below its title at least. With more waits, its rows scroll as the rows of the services, and the last row tells the lines above and below. So a low pane shows 1 wait and that row. The wheel moves the list below the pointer.
- **The loader** is the loader of the review box: the same characters, 1 frame each 150 ms. The board writes only the cells of the loaders for a frame. It starts no process and reads nothing for it.
- **The short texts:**

| The state | The short text |
|---|---|
| `pr` task, and its pull request is not there yet, or the board did not read it yet | `the pull request` |
| The pull request has no check yet | `PR 83: no check yet` |
| Checks run | `PR 83: 15 of 21 checks` (each check that ended counts, also a skipped one) |
| A check failed, and other checks run | `PR 83: 15 of 21 checks, 1 failed` |
| The checks ended | `PR 83: passed, the merge is next`, or `PR 83: 2 checks failed` |
| The pull request is merged or closed | `PR 83: merged`, or `PR 83: closed` |
| The board cannot read GitHub | `PR 83: cannot read GitHub`, or `the pull request: cannot read GitHub` before the first good read |
| `ship` task with `ship = person`, or in a work | `your commit` |
| `ship` task with `ask` or `auto` | `the ship dispatch, or your commit` |
| A stuck reviewer | `idle for 34 min` |
| A message to the Architect that the board cannot type | `1 message waits`, or `2 messages wait` |

- **The time** counts from the first read of the head commit, from the status `ship`, or from the status `pr`. In a narrow pane, the time goes away first, then the end of the text.
- **`waits.json`** in the state folder has the result of the last read of each pull request and of each folder with a `ship` task, the stuck reviewers, and the last work of each service with a review. The board pane writes it when a read changed it. At its start, it keeps only the last work of the services. The popup reads it each second. The popup never calls GitHub for the checks.
- **The file is input:** a file that is not valid is the same as no file. The popup shows no control character of a text, and `gh` gets the URL only when it is the URL of a pull request: `https://<host>/<owner>/<repository>/pull/<number>`.

### SC583 — The checks of a pull request

Given a `pr` task of `api`, and pull request 7 with 21 checks: 15 ended, 6 run
When the board read the pull request
Then the section `WAITS (1)` is directly above `SERVICES`, with the row `api  PR 7: 15 of 21 checks` and the time of the wait
And the loader of the row moves
And the section stays at its place when the task list scrolls
And 2 `pr` tasks of `api` have 1 row
And the row below the mouse pointer is dark grey, and its tooltip tells what a click does
And in a narrow pane, the time goes away first, then the end of the text

### SC584 — The states of a pull request

Given a `pr` task of `api`
When its pull request is not there yet, has no check, has a failed check, has only passed checks, or `gh` gives an error
Then the row has the short text of the table for that state
And after a good read, the row does not show `cannot read GitHub`
And a pull request of older work (SC457) counts as a pull request that is not there yet

### SC585 — A commit of the person

Given `ship = "person"`, and a `ship` task of `api`
When the board shows
Then the row is `api  your commit`, and its loader moves
And after the commit, the row goes away, and the Architect gets `COMMITTED` (SC155)
And with the ship way `ask` or `auto`, also from `loopness --ship`, the row is `api  the ship dispatch, or your commit`

### SC586 — No wait

Given a board with tasks in `build`, `review` and `planned` only
When the board shows
Then there is no section `WAITS`, and the task list and the service list have the rows of the pane

### SC587 — The popup of a pull request

Given the row of SC583
When a person clicks on it
Then the popup shows the task, the branch, the URL, the number of the checks that ended, since when the board waits, the time of the last read, and the next step
And it shows each check with its result and its time: the failed checks, the checks that run, the passed checks, then 1 row with the number of the skipped ones
And when a check ends while the popup is open, the popup shows the new result in 2 seconds or less after the read of the board
And when the last check passes, the popup says that the Architect got `CHECKS PASSED`, and it stays open until Close
And when the Architect got `CHECKS NONE` for the head commit, the popup says that, and its next step is the merge
And when the task ends while the popup is open, the popup shows the new status and the note of the task
And when the board does not have the task now, the popup says that, and it shows no old status
And `Open on GitHub` or the key `o` runs `gh pr view <URL> --web`, and an error of `gh` shows in the popup
And a Close directly after `Open on GitHub` closes the popup at once, and `gh` still opens the browser
And with a URL that is not the URL of a pull request, there is no button `Open on GitHub`
And a control character in `waits.json` does not go to the terminal

### SC588 — The popup of a commit

Given the row of SC585, and 4 uncommitted files in the folder of `api`
When a person clicks on it
Then the popup shows the folder, the 4 files, the task, and what happens after the commit
And it has no button `Open on GitHub`
And after the commit, the popup shows the status and the note of the task, and it stays open until Close

### SC589 — The cost of the loader

Given a board with 1 wait, and a `gh`, a `git`, a `tmux` and a `stty` that count their calls
When the loader moves for 10 seconds
Then the board makes no more calls than in 10 seconds with no wait
And with the popup of the wait open, the board also makes no more calls: only the popup reads its own size each second
And a click directly after Close opens the popup again

### SC590 — Many waits in a small pane

Given a pane of 24 rows, and 8 services with a wait
When the board shows
Then the section has 6 rows, and its last row tells the lines above and below
And the mouse wheel on the section moves its rows, and a click opens the popup of the row below the mouse

### SC591 — A start and a restore

Given a session that stopped with a `pr` task, and a `waits.json` of a different head commit
When the session starts again
Then the row of the task shows at once with no old numbers, and the numbers come after the next read

## A stuck reviewer

A reviewer that is idle with no report stops the loop, and nobody sees it. On 2026-12-23, a reviewer waited from 02:04 to 08:53 for a test run that did not end. These are the rules:

- **Stuck:** the reviewer is idle for `[reviewers] idle_minutes` full minutes (default 30) with no break, it sent no `REVIEW COMPLETE`, no part and no gate of its review runs, and each of its services is idle too. 0 turns the check off. 15 minutes gave a false alarm: a pane is also idle while it waits for its own background command.
- **The idle time** starts at the last moment when the reviewer, 1 of its services or 1 of its parts was busy. The hook writes the time of each end of a turn into the pane option `@loopness-idle-since`. The board reads the panes each 2 seconds, and it can miss a shorter turn: so it does not measure the time itself. A restore of the session starts the time again.
- **A pane that waits for a person** is not idle: the "needs you" icon shows it. A service with no pane, or with a CLI that ended, does not work: it counts as idle from that moment. A reviewer whose CLI ended is not idle: its review box shows it.
- **A service pane that goes:** its options go with it. So the board keeps the state and the end of the last work of each service with a review in `waits.json`. When a pane closes or its CLI ends in a turn, that work ended now. When an idle pane closes, the end of its last turn stays. A new board pane reads the list. A pane that closed while no board ran could work until then, so the idle time starts at the first read of the new board.
- **Parts mode:** the runner writes the last time that it was alive into `state.json`. The idle time does not start before that time. A runner that ended with no result does not hide a stuck reviewer.
- **Solo mode:** the reviewer runs the gate itself, and Loopness does not know that it runs. So a gate that hangs also gives the message. But a gate that waits for a free place is work of the review (SC638): the gate writes the time into the pane option `@loopness-gate-waited` of the reviewer each second, and the idle time does not start before that time. A gate that a person kills writes no more time, so it does not hide a stuck reviewer.
- **The message** goes to the Architect 1 time for each idle period: `REVIEWER IDLE codereview-api: idle for 30 minutes, and its review is not complete. Services: api (idle).` The pane option `@loopness-review-idle-told` of the reviewer has the time of the message, so a new board pane does not send it again. When tmux gives an error for that option, or when the board file does not take the message, the board sends no message, and it tries again at the next read. Loopness never closes and never restarts the reviewer.
- The board pane does the check. A closed board does no check.

### SC592 — A stuck reviewer

Given the reviewer `codereview-api` with no report, and `api` with no open turn
When the 2 panes are idle for 30 minutes
Then the Architect gets `REVIEWER IDLE codereview-api: idle for 30 minutes, and its review is not complete. Services: api (idle).` 1 time
And the board shows the red row `codereview-api  idle for 30 min` with no loader in `WAITS`, above the other waits
And the loop log has 1 line `reviewer idle: ...` for it
And a new board pane does not send the message again
And when the board ends before the message is in `board.json`, the next board sends it 1 time
And 2 stuck reviewers give 1 message with 2 lines

### SC593 — A reviewer that is not stuck

Given a reviewer that is idle for 30 minutes
When its service was busy in that time, or a part or the gate of its review runs, or its pane waits for a person, or its report is sent
Then the Architect gets no message, and no red row shows
And a turn that is shorter than the 2 seconds between 2 reads of the board also starts the time again
And directly after the end of the last part, the time starts again
And when the turn of the service ended 5 minutes ago and then its pane closes, no message comes, also with a new board pane
And when the pane of the service closes in a turn, or its CLI ends in a turn, the time starts at that moment

### SC594 — A second idle period, and the key

Given a reviewer that was stuck, got a message, worked again, and is idle for 30 minutes again
When the time ended
Then the Architect gets a second message
And when only the pane of its service closes, no second message comes
And with `idle_minutes = 5` in `[reviewers]`, the time is 5 minutes, and with 0 no message comes
And a restore of the session starts the time again

### SC595 — The Architect knows what to do

Given the skills of the Architect after `loopness update`
When a person reads `delegate`
Then it tells what to do after `REVIEWER IDLE`: read the pane, find the run that hangs, tell the reviewer to stop its own run and continue, and never close a reviewer with no report

### SC596 — The popup of a stuck reviewer

Given the red row of SC592
When a person clicks on it
Then the popup shows the reviewer, its services, since when it is idle, and the time of the message to the Architect
And a click on `Go to the pane`, or the key `g`, shows the pane of the reviewer, also when it is in a hidden window
And when the reviewer works again while the popup is open, the popup shows `The wait ended.`, and it stays open until Close
And when the pane of the reviewer is gone, `Go to the pane` gives an error in the message row of the board
And a control character in `waits.json` does not go to the terminal

## A message that waits

The board tells the Architect about a commit, the checks, a merge and a stuck reviewer. Before, it sent each message 1 time. When the input line of the Architect had text, the message was lost. These are the rules (2026-12-24):

- **The list:** a message waits in `board.json` until the CLI of the Architect took it, or until it is not true any more. The change of a task and its message go into the file in 1 write.
- **1 place sends:** the board pane, 1 try at a time, with the lock of `loopness send`. All the messages that wait go in 1 text, 1 line for each, in their order. `loopness board check` also makes 1 try, because it can run with no board pane.
- **The tries:** the first try comes at once. After a refusal, the next try comes 5 seconds later, with no end. A refusal is an exit code 2, 4 or 6 of `send`. When the text stays in the input line (exit code 3), no other try comes: it would type the text 2 times.
- **The input line:** the board types only into an empty input line that it sees. A CLI that starts shows none. After a refusal, the board also waits for `settle_ms` of the CLI and looks again.
- **Still true:** before each try, the board checks each message. `CHECKS ...` is true while a task of the pull request has the status `pr` with the same head commit. `MERGED` is true while a task has the status `pr`. A task that gets `pr` later with the same head commit counts too: each read of the pull request puts it into the message that waits. After a drop, the event can come again: the next read makes the message again when it is true then. `REVIEWER IDLE` is true while the reviewer is stuck in the same idle period, and its text gets the idle time of that moment. `COMMITTED` stays true.
- **The loop log** has 1 line for the first refusal of a message, and 1 line for its end. The tries between them give no line.
- **The row and the popup:** the row shows after the first refusal. A message with an end stays in the file for 1 minute, so an open popup can show the end. Only a message that arrives at the first try goes at once. A `REVIEWER IDLE` message that arrived stays while the reviewer is stuck in the same idle period: its popup shows the time of the delivery.
- **The other popups:** the popup of a pull request and of a stuck reviewer say that the Architect got the message only after the delivery. The board writes a message into `board.json` before it writes the event into `waits.json`, and the popup reads the 2 files in the other order. A message that the CLI did not submit stays in the file while its checks or its idle period are the present ones.
- **The board file takes no write**, for example with a full disk: before each paste, the board writes the time of the try. If that write fails, it types nothing. If the write of the result fails, the board keeps the result, and it sends nothing before the file takes it.
- **The mark of a stuck reviewer:** the message goes into `board.json` first, then its mark into the pane of the reviewer. The message waits for the mark. A board that finds the message with no mark sets the mark, and adds no second message.
- When a process stops between the paste and the write of the result, the message can come 2 times. A stop at a different point does not lose it.

### SC598 — A draft in the input line of the Architect

Given a `pr` task of `api`, and the text `hello` of a person in the input line of the Architect
When all checks of the pull request pass
Then the board types nothing, and `hello` stays in the input line
And after the person submits the text, the Architect gets the line `CHECKS PASSED` 1 time, in 10 seconds or less
And when the board file takes no write before the paste, the board types nothing, and the message arrives 1 time after the file takes a write
And when the board file takes no write after the paste, the Architect gets the message 1 time, and the loop log has 1 line for its end

### SC599 — A pane that is not ready

Given a message of the board, and the pane of the Architect shows a question
When the board tries to send it
Then the message waits, and the Architect gets it 1 time after the question goes
And the same is true when the CLI of the pane ended, and when the Architect has no pane
And a CLI that starts gets no text before it shows its input line
And when the pane changes in the time `settle_ms` of the CLI, the board types nothing, and the message waits

### SC600 — A message that is not true any more

Given the message `MERGED` waits
When the Architect runs `loopness pr merge api`, and then the input line is empty
Then the board does not send the message, and the loop log has 1 line `message dropped: <text> (the task B1 is done)`
And a `CHECKS ...` message goes in the same way after a new head commit
And while B1 waits, B2 gets `pr` with the same head commit, and then B1 ends: the message stays, with the text `Board items B1, B2.`
And when the last task leaves `pr`, and then comes back with the same head commit, the message comes again
And a `REVIEWER IDLE` message goes when the reviewer works again, and when its pane closes
And when tmux gives no list of the panes, a `REVIEWER IDLE` message waits

### SC601 — 2 messages

Given a draft in the input line of the Architect
When all checks of `api` pass, and then the reviewer of `web` is stuck
Then after the draft goes, the Architect gets 1 message with the 2 lines, in their order
And the line `REVIEWER IDLE` has the idle time of the delivery
And the loop log has 1 line for the first refusal of each message and 1 line for the end of each message

### SC602 — A stop and a start

Given the message `CHECKS PASSED` waits
When the session stops and starts again
Then the Architect gets the message 1 time

### SC603 — A CLI that does not submit

Given a CLI of the Architect that keeps the text in its input line after 3 Enter presses
When the board sends a message
Then the text is in the input line 1 time, and the board does not type it again
And the loop log line has `(NOT submitted)`

### SC604 — The row and the popup

Given a message waits
When a person looks at the board
Then `WAITS` has the row `architect  1 message waits` above the other rows, with a moving loader and the time of the oldest message
And a click opens a popup with the cause, the time, the last try, the messages and the next step for that cause
And `Go to the pane`, or the key `g`, shows the pane of the Architect
And after the delivery, the row goes away, and the open popup shows `The wait ended.` and `The Architect got the message.`
And for a message that is not true any more, the popup shows `The message is not true any more: loopness does not send it.`
And while a `CHECKS ...` message waits, the popup of its pull request shows `The checks of pull request 7 passed. The message CHECKS PASSED waits for the Architect.`, and after the delivery it shows `The Architect got CHECKS PASSED.`
And the popup of a stuck reviewer shows `The message REVIEWER IDLE waits for the Architect.` in the same way, and then the time of the delivery
And the popup of a second task of the pull request shows the same texts
And when the CLI did not submit the message, the 2 popups say that its text is in the input line, not that the Architect got it
And when no agent has a pane, the next step is a stop and a start of the session: they bring back the Architect, and the message arrives
And on the board of the work `fix`, that step names `loopness --work fix --stop` and `loopness --work fix`: `loopness --stop` stops the main session
And a control character in `board.json` does not go to the terminal

### SC605 — The cost with no message

Given no message waits
When the board runs for 10 seconds
Then it starts no more processes than version 0.7.0
