# Scenarios: the messages and the loop log

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/messaging.rs` (Linux and macOS). SC140 uses no tmux: its test is in `tests/dialog.rs`, and it runs on each system. SC439 to SC445, SC459, SC462, SC577 and SC650 are in `tests/ship.rs`. The report of SC650 is in `tests/reviewers.rs`.

- `loopness send AGENT TEXT` types a message into the pane of an agent, and it makes sure that the CLI took it. The exit code tells the result: 0 = submitted, 3 = the text is still in the input line, or a dialog came after the text and `send` pressed no Enter in it (SC645), 4 = nothing typed because the pane waits for a person or its input line has text, 5 = nothing typed because a `/teamwork` message, in the form of each CLI (SC576), goes to a service with uncommitted files, 6 = nothing typed because the CLI of the pane ended, 7 = nothing typed because the ship rules refuse the message (SC439 to SC445 and SC462, and SC459 for `broadcast`), 2 = an error (for example no pane of the agent).
- The text goes as a bracketed paste (`ESC[200~` text `ESC[201~`), as a terminal app sends a paste. Each newline of the text goes as CR: in a paste, Claude Code 2.1.345 drops an LF and keeps a CR (`docs/cli-checks.md`), and `tmux paste-buffer` also sends CR.
- Loopness looks at the pane again directly before each Enter. Some milliseconds stay between the look and the Enter: no CLI gives a way to make that time 0.
- A second Enter comes only for a CLI with `second_enter = true` in its catalog entry. In the other CLIs, a second Enter can change or stop the running turn.
- 1 `send` or `broadcast` at a time types into the panes of a session: the others wait for the lock `.loopness/state/send.lock`.
- The loop log is `.loopness/state/loop.log`: 1 line for each step of the loop, with the time in UTC.
- The fake AI agent CLI of `docs/scenarios/session.md` reads the keys as a terminal app does. It keeps each byte that it gets in the file `.fake-input` of its folder. A paste shows in its input line, and Enter submits it: then it shows `got: <text>`. With a file `.fake-stuck` in its folder, Enter does not submit. With a file `.fake-ask`, it shows the text of that file as a dialog after it gets a text.

## Scenarios

### SC129 — Send a message

Given the session with the panes of the Architect and `api`
When the Architect runs `loopness send api "Hello api"`
Then the pane of `api` shows `got: Hello api`, and the exit code is 0
And the loop log has the line `architect → api: Hello api`

### SC130 — A long message with newlines

Given the pane of `api`
When a person sends a message of 3000 characters on 40 lines
Then the CLI gets the message 1 time: 1 paste with each newline as CR, then 1 Enter
And an escape character of the text does not reach the CLI, so the text cannot end the paste

### SC131 — The text stays in the input line

Given the pane of `api`, and its CLI does not submit with Enter
When a person sends a message
Then the exit code is 3, after 3 Enter presses for a CLI with `second_enter = true`
And after 1 Enter press for a CLI with no `second_enter`
And a second send then types nothing, because the input line has text: the exit code is 4

### SC132 — The pane waits for a person

Given the pane of `api` shows a dialog
When a person sends a message
Then nothing is typed, and the exit code is 4
And with the waiting mark `@loopness-waiting = 1` and no input line on the screen, nothing is typed, and the exit code is 4
And with a draft of a person in the input line, nothing is typed, and the exit code is 4
And with the waiting mark and an empty input line on the screen, the mark is old: the message goes, and the exit code is 0

### SC133 — A dispatch to a service with uncommitted files

Given the service `api` is a git repository with an uncommitted file
When the Architect sends `/teamwork task-1` to `api`
Then nothing is typed, the exit code is 5, and the error names the number of files
And `loopness send --allow-dirty api "/teamwork task-1"` sends it
And a message that does not start with `/teamwork` goes with no check
And the loop log line of a long message keeps its note `(NOT sent: 1 uncommitted files)`
And for the root service of a project, the files of a service repository in it do not count

### SC134 — No CLI and no pane

Given the CLI of the pane of `api` ended
When a person sends a message to `api`
Then nothing is typed, and the exit code is 6
And a message to `web`, which has no pane, gives the exit code 2

### SC135 — The skill call of the recipient

Given the pane of `api` runs a CLI whose skill call is `$<skill>`, and the folder of `api` has the skill `teamwork`
When the Architect sends `/teamwork task-1` to `api`
Then the CLI gets `$teamwork task-1`
And `/other x` goes as it is, because `api` has no skill `other`

### SC576 — A dispatch in the form of each CLI

An Architect in Codex writes `$teamwork`. The first word of a message is a skill call in the form of each CLI of the catalog.

Given the service `api` with 3 uncommitted files, and the skill `teamwork` in its folder
When the Architect runs `loopness send api '$teamwork tasks/x/'`
Then the exit code is 5, and the pane of `api` gets no text
And the form of a CLI of the local catalog gives the same result, for example `:teamwork tasks/x/`
And with `--allow-dirty`, a pane of Claude Code gets `/teamwork tasks/x/`, and a pane of Codex gets `$teamwork tasks/x/`
And spaces before the skill call do not go to the pane

### SC136 — Broadcast

Given the panes of the Architect, `api` and `web`, and the pane of `web` shows a dialog
When the Architect runs `loopness broadcast "Stop now"`
Then the pane of `api` gets the message, the panes of the Architect and of `web` get nothing
And the exit code is 4, and the error names `web`
And the loop log line names `web`: `architect → all: Stop now (NOT sent to web)`

### SC137 — Capture and focus

Given the pane of `api` has 300 lines of output
When the Architect runs `loopness capture api 50`
Then the output has the last lines of the pane, and nothing is typed into the pane
And `loopness focus api` makes the pane of `api` the active pane

### SC138 — The loop log

Given a project
When the session starts, the pane of `api` opens, a message goes to `api`, `loopness log "plan started"` runs, the pane of `api` closes, and the session stops
Then the loop log has 1 line for each of these steps, in this order
And `loopness log` prints the lines with the local time
And a line of a program of Loopness with no agent name has the sender `a person`

### SC139 — The popup of the loop log

Given the session in a test terminal, and a loop log with lines
When a person runs `loopness log --popup`
Then a popup shows the heading `LOOP LOG` and the lines of the log
And a new line of the log shows in the popup while it is open
And Escape does not close the popup, and Enter closes it

### SC140 — The frame of the log popup

Given a log with lines that are longer than the popup
When Loopness draws the popup
Then each line has its time and its text, a long text continues on the next rows, and a dotted line is between 2 lines
And a text of the width of the view fits in 1 row, and no dotted line comes before the first line
And the view starts at the bottom, and the scroll bar shows only for a log that is longer than the view
And for a text of 20 lines in a view of 10 rows, the thumb has 5 cells. It is at the top at the start, and at the bottom after End
And a text of 10 lines has no bar
And the bar is in the last cell of each row: the thumb is light grey, and the track is dark grey
And the arrow keys, Page Up, Page Down, Home, End and the mouse wheel move the view, and Enter or a click on Close closes the popup
And a click out of Close does not close the popup
And in a terminal of 8 rows, Close stays at the bottom

### SC144 — 2 senders at the same time

Given the pane of `api`
When `web` sends a message to `api`, and `worker` sends a message to `api` 0.1 seconds later
Then the CLI gets the 2 messages 1 after the other, in one or the other order, each with its own Enter
And the exit code of each send is 0

### SC278 — A sandbox blocks the tmux server

In the loop of S11b, the sandbox of Codex blocked the tmux server, and `loopness send` said "the session sample does not run". So Codex did not ask the person to run the command outside the sandbox. tmux 3.7c gives "error connecting to <socket> (Operation not permitted)" for a blocked socket, and "(No such file or directory)" when no server runs.

Given a project, and a `tmux` that gives "error connecting to /tmp/tmux-1/loopness (Operation not permitted)"
When the Architect runs `loopness send architect "hi"`
Then the send fails with the exit code 2, and the error has the text of tmux and tells that a sandbox can block the tmux server
And the error does not say that the session does not run

### SC289 — `send` to a pane with a suggestion

Given the pane of `api`, whose CLI shows a suggestion in dim text in each empty input line, also after a message (the fake Claude Code with a file `.fake-suggestion`)
When the Architect sends a message to `api`
Then the CLI gets the message 1 time, with 1 Enter, and the exit code of `send` is 0
And the check after the Enter reads the new suggestion as an empty input line, so `send` presses no second Enter

### SC356 — The lock of a command

Given a lock file of a command that runs
When a different command takes the lock with a wait of 200 milliseconds
Then the command fails with `<what> takes too long: the lock <path> stays`
And a lock file that is 2 hours old is from a command that stopped: it goes, and the new command takes the lock
And a lock in a folder that Loopness cannot make gives `cannot make the folder`

### SC357 — The edges of send and broadcast

Given the session of `shop` with the panes of `api` and `web`
When the Architect sends messages
Then `broadcast` with no agent pane but the Architect fails with `no agent pane to send to`
And a CLI that submits at its second Enter gets the message, and `send` tells `needed 2 Enter presses`
And a broadcast whose text stays in the input line of `api` gives the exit code 3, and it names `api`
And a broadcast to a pane that shows no input line after the submit names that pane
And in the same broadcast, `api` gets nothing: its input line has text
And a pane whose CLI the catalog does not have gives an error with the pane and the CLI
And a pane of an agent that the project does not have gets the text
And the prompt count of the hook of the CLI tells a submit, also when the text stays on the screen
And a broadcast with no pane that can take the text types nothing, and its exit code is 4

### SC358 — The edges of the loop log

Given a project with no loop log
When a person runs `loopness log`
Then the output is empty
And a log that Loopness cannot open loses the line, and the command works
And the time of a line is in the local time zone of `date +%z`, and in UTC when `date` gives no offset
And `loopness log --popup` fails when the session does not run, or when no terminal shows it

### SC439 — The way `person` refuses a ship dispatch

A ship dispatch is a message to a service whose first word is `/shiploop` (`docs/scenarios/ship.md`).

Given a project with no `ship` key, the service `api` with 3 uncommitted files, and the task B1 of `api` with the status `ship`
When the Architect runs `loopness send api "/shiploop tasks/x/"`
Then the exit code is 7, and the pane of `api` gets no text
And the error says that `ship` is `person`, and that the person commits
And the loop log has the line of the message with `(NOT sent: <cause>)`
And B1 keeps the status `ship`
And the commit of a person then sets B1 to `done`, with the `COMMITTED` message (SC155)

### SC440 — A ship dispatch

Given `ship = "ask"`, the service `api` with its own repository and 3 uncommitted files, and B1 of `api` with the status `ship`
When the Architect runs `loopness send api "/shiploop tasks/x/"`
Then the exit code is 0, and the pane of `api` gets the skill call of its CLI: `/shiploop tasks/x/` for Claude Code, `$shiploop tasks/x/` for Codex
And the uncommitted files do not stop the message
And B1 has the status `pr`, and a task of `api` with an other status does not change
And `ship = "auto"` gives the same result
And when the text stays in the input line (exit code 3), B1 keeps the status `ship`

### SC441 — A ship dispatch with no SHIP task

The review verdict comes before the commit.

Given `ship = "auto"`, and the only task of `api` has the status `review`
When the Architect runs `loopness send api "/shiploop"`
Then the exit code is 7, the pane gets no text, and the error says that no task of `api` has the status `ship`

### SC442 — Only the Architect sends a ship dispatch

Given `ship = "auto"`, and B1 of `api` with the status `ship`
When the agent `web` runs `loopness send api "/shiploop"`
Then the exit code is 7, and the pane of `api` gets no text
And a ship dispatch of the Architect to `architect`, which is not a service, gives the exit code 7

### SC443 — A git skill of the person from an agent

On 2026-12-20, the Architect sent `/gitpush` to a service 2 times.

Given a project with each value of `ship`
When the Architect runs `loopness send api "/gitpush"`
Then the exit code is 7, and the pane of `api` gets no text
And the error says that only a person starts `gitpush`
And `/gitbranchpush`, `/gitpr` and `/gitbranchpr` give the same result

### SC444 — A ship dispatch to a service that shares its repository

A new branch changes the checkout of each service of the repository.

Given the repository `backend` with the services `api` and `worker`, `ship = "auto"`, and B1 of `api` with the status `ship`
When the Architect runs `loopness send api "/shiploop"`
Then the exit code is 7, and the error says that `api` and `worker` are in 1 repository
And for a service whose folder is not in a git repository, the exit code is 7, and the error says so

### SC445 — A ship dispatch in a work

The worktree of a work is on the branch `work/<name>`, and it cannot go to the target branch.

Given the session of the work `fix`, `ship = "auto"`, and a `ship` task of `api` on the board of the work
When the Architect of the work runs `loopness send api "/shiploop"`
Then the exit code is 7, and the error says that the ship loop does not run in a work

### SC459 — `broadcast` sends no ship dispatch and no git skill of the person

Given `ship = "auto"`, the panes of `api` and `web`, and B1 of `api` with the status `ship`
When the Architect runs `loopness broadcast "/gitpush"`
Then the exit code is 7, and no pane gets text
And the error says that only a person starts `gitpush`
And `/gitbranchpush`, `/gitpr`, `/gitbranchpr` and `/shiploop` give the same result
And the error of `/shiploop` says that a ship dispatch goes to 1 service, with `loopness send`
And the loop log has the line of the message with `(NOT sent: <cause>)`

### SC462 — The skill call of each CLI

`$gitpush` and `$shiploop` are skill calls in Codex. The ship rules read the `skill_call` of each CLI of the catalog.

Given `ship = "auto"`, the service `api` in a Codex pane, and B1 of `api` with the status `ship`
When the Architect runs `loopness send api '$gitpush'`
Then the exit code is 7, and the pane gets no text
And `$gitbranchpush`, `$gitpr` and `$gitbranchpr` give the same result
And `loopness send api '$shiploop tasks/x/'` is a ship dispatch: it gets the 5 conditions, and B1 gets the status `pr`
And with `ship = "person"`, `loopness send api '$shiploop'` gives the exit code 7
And `loopness broadcast '$gitpush'` gives the exit code 7, and no pane gets text
And the form of a CLI of the local catalog counts too, for example `:gitpush`
And `gitpush` with no mark of a skill call is a text

### SC577 — The form of the recipient for each skill call

Given `ship = "auto"`, the service `api` in a pane of Claude Code, and a `ship` task of `api`
When the Architect runs `loopness send api '$shiploop tasks/x/'`
Then the pane gets `/shiploop tasks/x/`, and the task gets the status `pr`
And `loopness send codereview-api '$codereview review the changes'` gives the pane of Claude Code `/codereview review the changes`, and the review numbers get the event `dispatch`
And `$codereview part tests` gives no event `dispatch`: it is the prompt of a part
And a text that starts with `$` and a word that is not a skill of the recipient stays as it is, for example `$HOME is the folder`

### SC606 — A Claude Code with queued messages

A Claude Code that works puts a new message into its queue. Then its input line shows `Press up to edit queued messages` in dim text, and its prompt mark is dim too (`docs/cli-checks.md`, Claude Code 2.1.358). Loopness dropped the dim prompt mark, so it found no input line, and `send` gave the exit code 3.

Given a Claude Code that works, with a queued message
When the Architect sends 2 messages with `loopness send`
Then each exit code is 0, and the queue gets each message 1 time
And `loopness broadcast` gives the same result
And the recorded screens with 2 queued messages have an empty input line, also in a pane of 24 columns that cuts the text
And with a draft of a person in the input line, nothing is typed, and the exit code is 4

### SC622 — The sign-in screen of Mistral Vibe

After a reply, Mistral Vibe 3.2.7 can show "Sign in with your Mistral account" in place of its input line, with the footer `Enter sign in  Ctrl+C quit` (`docs/cli-checks.md`). An Enter there opens the sign-in in the browser of the person.

Given the CLI Mistral Vibe of `api` with that screen (`tests/fixtures/screens-extra/vibe-sign-in.txt`)
When the Architect sends a message to `api`
Then the screen shows a dialog, nothing is typed, and the exit code is 4

### SC645 — A dialog comes after the text

In the live check of 2026-12-29, the sign-in screen of Mistral Vibe came between the look of `loopness send` and its Enter (`docs/cli-checks.md`). An agent that works can also ask for a permission in that time.

Given the pane of `api` with an empty input line, and its CLI shows a dialog after it gets the text
When the Architect sends a message to `api`
Then the pane gets the text and no Enter
And the exit code is 3, and the error says that a dialog came and that loopness pressed no Enter
And the loop log line of the message ends with `(NOT submitted)`

### SC646 — A question that only the hook tells

The hook can set the waiting mark before the CLI draws its question. So a mark that was not there before the text stops the Enter alone.

Given the pane of `api` with no waiting mark, and the hook of its CLI sets `@loopness-waiting = 1` after the text
When the Architect sends a message to `api`
Then the pane gets the text and no Enter, and the exit code is 3
And with an old waiting mark from before the text and an input line on the screen, the message goes, and the exit code is 0
And with an old waiting mark and no input line on the screen after the text, the pane gets no Enter

### SC647 — A dialog before the second Enter

Given a CLI with `second_enter = true` that does not submit at its first Enter, and then shows a dialog
When the Architect sends a message to it
Then the pane gets 1 Enter and no more, and the exit code is 3

### SC648 — A message with the words of a dialog

A mark of a dialog counts only outside the text of the input line. The text is the rows from the prompt mark that are the start of the message, when the next row closes the input line: the bottom border of a box, or the row that was below the line before the text. A dialog in the place of the input line does not have this row, so a message that quotes the dialog does not hide it.

Given a pane with an empty input line, for each CLI of the catalog
When the Architect sends a message of more than 1 row whose text has each dialog mark of that CLI
Then the CLI gets the text and the Enter, and the exit code is 0
And when a dialog comes after such a text, the pane gets no Enter, also when the text quotes the options and the footer of the dialog
And a text with a blank first row before the words of a dialog goes too
And when such a text stays in the input line, the exit code is 3
And when a text stays that the CLI draws in a different form, the exit code is 3 too

### SC649 — Broadcast with a dialog after the text

Given the panes of `api` and `web`, and the CLI of `web` shows a dialog after it gets the text
When the Architect runs `loopness broadcast "Stop now"`
Then `api` gets the message with 1 Enter, and `web` gets the text and no Enter
And the exit code is 3, and the error names `web`

### SC650 — What follows a message with no Enter

Given a dialog that comes after the text, as in SC645
When the Architect sends a ship dispatch to `api`, Then the task of `api` stays `ship`
When a reviewer sends its report REVIEW COMPLETE to the Architect, Then `loopness reviewer close` still says that the reviewer sent no report
When the board sends `CHECKS PASSED` to the Architect, Then the Architect gets the text 1 time and no Enter, and the board shows that its CLI did not take the message

### SC652 — The second sign-in screen of Mistral Vibe

An Enter in the screen of SC622 gives the screen "Switching to Mistral account sign-in", with the footer `Enter open  c copy  Esc cancel`. Nobody may press that Enter, so the test uses a screen that is made from the recorded facts (`docs/cli-checks.md`).

Given the CLI Mistral Vibe of `api` with that screen (`tests/fixtures/screens-extra/vibe-sign-in-open.txt`)
When the Architect sends a message to `api`
Then nothing is typed, and the exit code is 4
