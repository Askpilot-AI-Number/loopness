# Scenarios: the workspace of a session, and its restore

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/workspace.rs`. SC525 to SC535, the reviewers, are in `tests/restore.rs`, and SC482 and SC492 are in `tests/agentcli.rs`. They run on Linux and macOS, with tmux 3.2 or newer.

- loopness keeps the state of each session in `workspace.json` of the state folder of the session: `.loopness/state/` for the main session, and `.loopness/works/<work>/state/` for a work.
- A watcher job of the tmux server writes the workspace when the session changes. A test gives it a short period with `LOOPNESS_WORKSPACE_PERIOD`.
- A start with no session that runs restores the workspace: each pane at its place, and each AI agent CLI in its CLI session.
- The start sets the session option `@loopness-ready` when each pane is open and has its place. The watcher and a stop write no workspace before that. After 5 seconds with no option, the watcher sets it.
- The hook program keeps the ID of the CLI session in the pane option `@loopness-cli-session`. The key of the ID in the hook input is in `[clis.resume]` of the CLI catalog.
- The fake AI agent CLI of the tests (`tests/fixtures/fake-claude.sh`) adds its arguments to the file `.fake-args` of its folder when that file exists.
- The sample project is `shop`, with the services `api` and `web`.

## Scenarios

### SC467 — Stop and restore

Given the session `shop` with the Architect (Claude Code), `api` (Claude Code) in a second column, `web` (Codex) below `api`, and the board
And the CLI sessions `A1` (Architect), `A2` (`api`) and `A3` (`web`)
When the person clicks the red button of the Architect and answers yes, and then runs `loopness` in the project folder
Then the session `shop` has the same 3 agent panes and the board, each at its place with its size
And a board that the person closed stays closed
And the start command of each CLI has its resume arguments: `--resume A1`, `--resume A2`, and `resume A3` for Codex
And the output has `The session shop is restored: 3 agents.`, and the loop log has 1 line
And with no workspace, the start is the start of today
And each CLI has its own session also when `api` is before the Architect in the window

### SC468 — The CLI session after `/clear`

`/clear` starts a new CLI session in each CLI (`docs/cli-checks.md`).

Given `api` with the CLI session `A2`, and after `/clear` the hook input of its CLI has the session `A4`
When the session stops and starts again
Then the start command of `api` has `--resume A4`

### SC469 — The workspace is current with no stop command

A reboot ends the tmux server with no stop command.

Given the session `shop`, and the Architect opened the pane of `web` and moved `api` to a new column 1 second before
When the tmux server ends with no stop command, and the person runs `loopness`
Then `web` and `api` come back at these places

### SC470 — Each start path

Given the stopped session `shop` with a workspace of 3 agents
When the person runs `loopness --project shop` in a folder outside the project
Then the result is the result of SC467
And `loopness` in the main folder of `api` gives the same result
And `loopness --no-attach` restores the session with no attach

### SC471 — A new session

Given the stopped session `shop` with a workspace of 3 agents
When the person runs `loopness --new`
Then the session has only the Architect and the board, and no start command has resume arguments
And the workspace has only this new state
And when the session `shop` runs, `loopness --new` gives the exit code 2, and the session does not change

### SC472 — A CLI session that does not resume

Codex 0.179.0 ends with exit 1 for a session ID that it does not have (`docs/cli-checks.md`).

Given the workspace of SC467, and the person deleted the Codex session `A3`
When the person runs `loopness`
Then `web` has its pane at its place, and its CLI runs with a new session
And the output has `web: its CLI session did not resume. A new CLI session started.`
And a pane that had no CLI session ID at the stop gives the same result
And a CLI of a local catalog with no resume arguments gives the same result
And a CLI that shows that the resume failed, as Mistral Vibe 3.2.7 does, gives the same result
And after each of these, the pane does not have the old session ID

### SC473 — A pane that cannot come back

Given the workspace of SC467, and the person removed `web` from `loopness.toml`
When the person runs `loopness`
Then the Architect, `api` and the board come back, and `api` gets the space of `web`
And the output has `web: its pane did not come back:` with the cause
And a service whose folder is gone gives the same result

### SC474 — A work

Given the main session `shop` with `api`, and the session of the work `fix` with `api` and `web` in their worktrees, both stopped
When the person runs `loopness --work fix`
Then the session `shop-fix` has the Architect, `api` and `web`, each CLI in its worktree folder with its session of the work
And `loopness` in the worktree folder of `api` of the work `fix` gives the same result
And `loopness` in the project folder restores the main session, with `api` in its main folder
And the question for the sync of the worktrees at the start of a work stays

### SC475 — The agents that worked at the stop

Given the session `shop`, where `api` and `web` have the state `busy`, and the Architect is idle
When the session stops and starts again
Then each CLI has its session, and each agent has the state `idle`
And the Architect pane gets 1 message, after its CLI is ready: `RESTORED shop: api, web worked at the stop.`
And with no busy agent at the stop, the Architect gets no message
And when the Architect was busy too, its name is in the list

### SC476 — The model and the effort of a pane

Given `api` runs Claude Code, and the person changed it to the model `claude-sonnet-5-5` with the effort `max` in the popup
When the session stops and starts again
Then the start command of `api` has that model and that effort, and its title line shows them
And the workspace has that model and that effort

### SC477 — The zoom, the focus and a small pane

Given `web` has the focus, `api` is small (the yellow button), and then the person makes `web` fill the window (the green button)
When the session stops and starts again
Then `web` fills the window and has the focus
And after the end of the zoom, `api` has its small size
And the restore does not wait for the input line of `api`: a small pane cannot show it
And with no zoom, the pane that had the focus has it again

### SC478 — A terminal of a different size

`make` in `src/session/mod.rs` gives a new session the size of the terminal of the person.

Given the workspace of a session in a terminal of 200 x 50, where `api` has half of the width
When the person runs `loopness` in a terminal of 120 x 40
Then each pane is at its place, and `api` has half of the width

### SC479 — A workspace that loopness cannot read

`loopness self-update` can run between a stop and a start, and a later version can change the format.

Given a `workspace.json` with a `version` that this loopness does not know, or a file that is not JSON
When the person runs `loopness`
Then a new session starts with the Architect and the board, and the output has 1 note with the cause
And the old file stays in the state folder as `workspace.unreadable.json`
And the note has the path of the workspace and the path of the old file
And a file that is not text gives the same result

### SC480 — The text of the stop

Given the session `shop`
When the person clicks the red button of the Architect
Then the question of the popup says that the next start restores the session
And `loopness --stop` prints ``The session shop stopped. `loopness` restores it, and `loopness --new` starts a new session.``

### SC481 — A pane whose CLI ended

`loopness send` gives the exit code 6 when the CLI of the pane ended.

Given the pane of `api`, whose CLI ended after the session `A2`
When the session stops and starts again
Then the pane of `api` runs its CLI with `--resume A2`
And the restore ends when the CLI of `api` shows its input line, or a dialog

### SC482 — The hook stays fast

Rule 11 of `AGENTS.md`: the hook loads no project config, and it makes 1 tmux call.

Given an agent pane of each of the 5 CLIs
When the CLI runs `loopness hook <cli>` with a session ID in its input
Then the pane has the session ID, and the hook made 1 tmux call
And an event of the title thread of Codex or of a subagent does not change the session ID
And an ID that is not a session ID (a flag, a control character, more than 128 characters, no text) does not change it

### SC483 — The watcher of a session

Given the main session `shop` and the session of the work `fix` on 1 tmux server
When the session of the work stops
Then its watcher ends, and its workspace file does not change after the stop
And the main session has 1 watcher, also after a stop and a start
And a watcher with no session ends
And a watcher continues after a time with a config that is not valid

### SC484 — A restore that stops early

The restore waits for the input line of each CLI. A person can push Ctrl-C in this wait.

Given the workspace of a session where `api` worked at the stop, and a CLI of `api` that shows no input line
When the person runs `loopness`, and pushes Ctrl-C in the wait
Then the session has its watcher: a pane that opens after it is in the workspace
And the Architect gets the message `RESTORED`

### SC485 — A `#` in the path of the project

tmux reads a `#` in the command of a job as the start of a format.

Given a project in the folder `C#Shop`, where `api` worked at the stop
When the session stops and starts again
Then the watcher writes the workspace, and the Architect gets the message `RESTORED`

### SC486 — A question after the input line

Codex can show a question about 1 second after its input line (`settle_ms` of the CLI catalog).

Given `api` worked at the stop, and the CLI of the Architect shows a question 1 second after its input line
When the person runs `loopness`
Then the pane of the Architect gets no text
And after 1 more stop and start with no question, the Architect gets the message `RESTORED` with `api`
And when the time limit of the message ends before the end of the question, `api` keeps its mark, and the loop log has no line
And when the question goes away, loopness waits for `settle_ms` again before it types

### SC651 — A dialog after the first text of a session

`first-run` and `restored` run in the background with a time limit. So they wait for the end of the dialog, and they never type the text a second time. The test of `first-run` is in `tests/session.rs`.

Given the hidden command `first-run` or `restored`, and the CLI of the Architect shows a dialog after it gets the text
When the dialog shows
Then the pane gets no Enter
And when the person answers the dialog and the input line has the text, the pane gets 1 Enter, and the text is there 1 time
And when the answer removes or changes the text, the pane gets no Enter
And the last screen before the Enter shows the full text and no dialog: a second dialog also stops the Enter
And when the dialog stays for the full time of the command, the pane gets no Enter, the marks of the agents that worked stay, and the loop log has no line "The text went to the Architect."
And a waiting mark that the hook sets after the text stops the Enter until the hook clears it
And no Enter comes after the time limit, also when a look at the screen is slow

### SC487 — A workspace with wrong values

A repository can have a `workspace.json` that a person added.

Given a workspace with a flag as the session ID of `api`, a number as the session ID of `web`, a pane name with a control character, and a cell with a very large size
When the person runs `loopness`
Then no start command has the wrong values, and `api` and `web` get the note of SC472
And the output has no control character, and each pane is at its place
And a control character in an option value of a pane is not in the output

### SC488 — A restore before the first run

Given a session with no `/loopness-init` run
When the session stops and starts again, and the CLI of the Architect resumes its session
Then the Architect does not get `/loopness-init` again
And when its CLI session does not resume, the Architect gets `/loopness-init`

### SC489 — The label of a CLI that takes no model on a resume

Given `web` on Mistral Vibe, and the person changed its model in the config
When the session stops and starts again
Then the title line shows the model of the CLI session, not the model of the config
And when the CLI session does not resume, the title line shows the model of the config
And when `web` had no CLI session at the stop, the title line shows the model of the config

### SC490 — A new CLI session in a pane whose CLI ended

Given the pane of `api`, whose CLI ended after the session `A2`
When the Architect runs `loopness pane open api`
Then the pane has no CLI session ID until its CLI gives one

### SC491 — A CLI that ends at once

Given a CLI of the Architect that ends at once on a resume
When the person runs `loopness`
Then the session is restored, and the Architect gets the note of SC472

### SC492 — The writable roots of the person

Codex 0.179.0 refuses `--add-dir` on a resume, and a list in the command replaces the list of the person (`docs/cli-checks.md`).

Given a Codex config of the person with writable roots
When Codex resumes its session
Then the list in the start command has the roots of the person and the tasks folder
And the list of the agent folder wins over the list of the home folder, and a relative path starts at the folder of its file
And with no list, or with a file that is not valid, the list has only the tasks folder

### SC493 — A start directly after a stop

tmux 3.7c starts a job with `/bin/sh`, and it ends this process with the server. `dash`, the `/bin/sh` of Debian and Ubuntu, stays between tmux and the watcher. Then the watcher lives after the end of the server. A new tmux server gives its first session the ID `$0` again.

Given the session `shop` with its watcher, and `shop` is the only session of the tmux server
When the person runs `loopness --stop`, and then `loopness` before the old watcher reads the session again
Then the session `shop` has 1 watcher
And the watcher of the old session ends at its next read

### SC494 — The end of the server directly after a start

The watcher starts before the board and the other panes open. SC321 found a restore with no board: the watcher wrote the workspace before the board opened, and the server ended before the next read.

Given a start of the session `shop` whose panes open slowly
When the start, or the restore, opens its panes
Then the watcher writes no workspace: at a restore, the workspace from before stays
And when the server ends directly after the restore, the next `loopness` gives the board and `api` again
And when the start stops before it is complete, the watcher writes the workspace after 5 seconds
And a pane that opens after a restore is in the workspace before these 5 seconds

### SC495 — The red button keeps the last change

A stop writes the workspace first. SC467 does not show this for the red button: its watcher writes the change before the click.

Given the session `shop` with a watcher that reads each 60 seconds, and the Architect opened the pane of `web` after the last read
When the person clicks the red button of the Architect and answers yes, and then runs `loopness`
Then the pane of `web` comes back
And the red button of the work `fix` writes the workspace of the work, and it does not change the workspace of the main session

### SC575 — The save of a stop is the last write

The watcher reads the session, and then it writes the workspace. A stop can come between these 2 steps. The lock `workspace.lock` of the state folder keeps the write of the watcher and the stop apart, and the watcher writes only while its session runs.

Given the session `shop`, a watcher that read the session and did not write the workspace yet, and the Architect opened the pane of `web` after that read
When a person runs `loopness --stop`
Then the workspace has `web`, and the watcher does not write it again
And the red button of the Architect gives the same result
And a stop waits for a write that runs now, but only for 2 seconds: then it stops the session

### SC496 — The watcher writes only a change

Given the session `shop` with its watcher, and a `workspace.json` that has the state of the session
When the watcher reads the session 3 times, and the session does not change
Then the watcher does not write `workspace.json` again
And after the Architect opens the pane of `web`, the next read of the watcher writes the workspace with `web`

### SC497 — The facts of each pane in the workspace

Given the session `shop` with `api` in the window of the agents, and the reviewer `codereview-api` with its lead in a hidden window
When loopness writes the workspace
Then the workspace has `api` and the review box in the window of the agents, and the lead in a hidden window
And the Architect, `api` and the board have their folders: the folder of the Architect, the folder of the service, and the project root

### SC498 — A pane of 3 rows

The restore waits 5 seconds for a pane that cannot show its input line (SC477), and 30 seconds for each other pane. An input line in its box has 3 rows.

Given the workspace of a session where the pane of `api` has 3 rows, and a CLI of `api` that shows no input line
When the person runs `loopness`
Then the restore waits longer than 5 seconds for `api`

### SC499 — A CLI that the person changed after the stop

A session ID belongs to 1 CLI. A different CLI cannot resume it.

Given the workspace of SC467, where `web` runs Codex with the session `A3`, and the person changed the CLI of `web` to Claude Code after the stop
When the person runs `loopness`
Then the start command of `web` has no resume arguments
And the output has `web: its CLI session did not resume. A new CLI session started.`

### SC512 — A workspace with no Architect

A restore always opens the pane of the Architect. When the pane of the Architect was closed before the stop, the layout of the workspace has no place for it.

Given the workspace of a session with `api` and `web`, where the pane of the Architect was closed before the stop, and `api` had the focus
When the person runs `loopness`
Then the session starts with the Architect, `api`, `web` and the board, and `api` continues its CLI session
And the output has 2 notes: `architect: its CLI session did not resume. A new CLI session started.` and `the layout did not come back: the workspace has no place for architect.`
And `api` has the focus again
And after 1 more stop and start, the output has no note about the layout
And when `api` filled the window at the stop, it fills the window again

### SC525 — A reviewer in solo mode

A reviewer has its lead in a hidden window and its review box in the window of the agents (`docs/scenarios/reviewers.md`).

Given the session `shop` with the reviewer `codereview-api` in solo mode: its lead in a hidden window with the CLI session `R1`, and its review box below `api`
When the session stops and starts again
Then the lead is in a hidden window with `--resume R1`, and the box is below `api`, with its place and its size
And `loopness reviewer list` shows `codereview-api` with its services and its time of before
And a FIXED report of `api` to `codereview` goes to that lead
And the workspace has the folder, the model and the effort of the lead, and each pane option of its review
And a lead that worked at the stop is in the message `RESTORED`, and its state is `idle`

### SC526 — A reviewer that sent its report

Given the reviewer `codereview-api` that sent REVIEW COMPLETE to the Architect
When the session stops and starts again
Then the box shows the report as sent, and `loopness reviewer close codereview-api` closes it with no `--force`

### SC527 — A review in parts mode that is complete

Given the reviewer `codereview-api` in parts mode, with a green gate and 4 complete parts
When the session stops and starts again
Then each part is in a hidden window with its CLI session, and the box has each row with its result and its color
And a click on a row shows its hidden window
And no runner starts, and the lead gets no message
And the workspace has the folder, the model and the effort of each part

### SC528 — A review in parts mode that ran at the stop

Given the reviewer `codereview-api` in parts mode: the gate is green, the parts `scenarios` and `security` are complete, and `tests` and `correctness` work
When the session stops and starts again
Then the 4 parts and the lead come back with their CLI sessions, and the runner starts again
And the complete parts keep their results, and the runner waits for `tests` and `correctness`
And the message `RESTORED` names the parts that worked at the stop: `codereview-api/tests, codereview-api/correctness`
And when each part is complete, the lead gets PARTS DONE 1 time
And a gate that ran at the stop starts again, and a part that waited at the stop starts
And a gate that is `incomplete` does not start again
And a part that worked at the stop and whose pane did not come back starts again
And a part that wrote its result directly before the stop gets no message
And the runner tells `tests` and `correctness` 1 time to continue: `REVIEW RESTORED — continue your part. The session stopped and started again.`
And the time limit of `tests` and of `correctness` starts again at the restore

### SC529 — A scheduled close

`loopness reviewer close` schedules the close of a reviewer that still works (SC195).

Given the reviewer `codereview-api` with a scheduled close
When the session stops and starts again
Then the close is scheduled again, and the reviewer closes when its pane is idle
And the output has no note about its CLI session: the close is not a failed resume

### SC530 — Each reviewer comes back

Given 3 reviewers in parts mode whose parts worked at the stop
When the session starts again
Then the 3 reviewers and all their parts come back, and each part works again
And `loopness reviewer open` for 1 more service gives the exit code 0

### SC531 — The message to a part

A CLI can show a question about 1 second after its input line (SC486). A CLI session that does not resume has no conversation to continue (SC472).

Given a review in parts mode whose part `security` worked at the stop
When the session starts again, and the CLI of the part shows a dialog, or text in its input line
Then the part gets no text, also when the dialog comes 1 second after the input line
And after the dialog or the text goes away, the part gets the message 1 time
And when the CLI of the part ended, the part gets the message after its CLI starts again
And when the CLI does not submit the message, the text stays in its input line, and the runner does not type it again
And a part with no CLI session ID in the workspace gets its prompt, and not the message
And a part whose CLI session did not resume gets its prompt `/codereview part security <folder>` again, and not the message

### SC532 — The runner of a session that stopped

A job of tmux 3.7c continues after the end of its session and of its server. So the runner of a review and its gate live after a stop.

Given a review in parts mode whose gate runs
When the session stops, and starts again before the runner reads the session again
Then the old runner ends with no message to the lead and with no change of the state, and its gate stops
And the new runner starts its gate after the end of the old gate
And a part that the old runner completes after the restore gets no message
And when the review stops before the new runner starts its work, the new runner starts no gate
And a part whose start was not complete at the stop has 1 window after the restore, and it gets its prompt 1 time
And when the old runner gave the lead the message before its end, the new runner sends nothing
And an old `gate.stop` in the review folder stops no new gate, and an old `message.txt` does not end a new review
And when the person closes the pane of the lead, the runner ends after its tries
And when the lead did not get the message of the end of the review before the stop, it gets it 1 time after the restore

### SC533 — A reviewer that cannot come back

Given the workspace of a session with the reviewer `codereview-api`
When its lead cannot come back: its folder is gone, or the workspace has no lead or no services of its review
Then the output has 1 note for the reviewer with the cause, also with a box and parts in the workspace
And the other panes come back
And a lead whose name `loopness reviewer open` cannot make gives the same result, for example `codereview-a.b`, and none of its windows stays open
And a part comes back only with the name `<reviewer>-<part>`: a part with the name of a service gives 1 note, and it gets no message of that service
And a box or a part whose lead is a pane of a different kind does not come back
And an option of a review on a pane of a different kind does not come back, for example a scheduled close on the pane of a service

### SC534 — No part waits for a part of a different review

Given 2 reviewers in parts mode: a part of `codereview-api` worked at the stop, and the correctness part of `codereview-web` waited for its gate
When the session starts again, and the gate of `codereview-web` ends
Then the correctness part of `codereview-web` starts, also when the part of `codereview-api` did not get its message yet

### SC635 — A restore with no space for a box

Given a workspace with 2 reviewers in parts mode, and a window with space for 1 box only
When the session starts again
Then the leads and the parts of the 2 reviewers come back
And the output has 1 note for the reviewer with no box: `codereview-web: the window has no space for the review box. The review works with no box.`

### SC535 — A review that the restore does not continue

A repository can have a `workspace.json` and a review folder that a person added (SC487). The runner writes into the review folder and starts a gate and AI agent CLIs, so the restore first checks the folder and its `state.json`. A lead can also start a review with an absolute `--folder` outside `tasks/` of codereview: the restore does not continue it.

Given the workspace of a session with the reviewer `codereview-api`, whose review in parts mode ran at the stop
When its review folder is outside `tasks/` of codereview, also through a path with `..` or through a symbolic link
Then the reviewer comes back, and the output has 1 note: `codereview-api: its review did not continue: the review folder is not in the tasks folder of codereview.`
And no runner, no gate and no CLI of a part starts, and loopness writes no file in that folder, also at the close of the reviewer
And a review folder that is gone, or that has a symbolic link in it or in a folder `gate-<service>` of it, gives the same result with its cause
And a `state.json` that loopness cannot read, or one with a different lead, a different folder, or a service that is not in the config gives the same result with its cause
And the CLI of a part starts in the folder of codereview of the config, also when `state.json` has a different folder
