# Scenarios: the reviewer panes

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/reviewers.rs`. They run on Linux and macOS, with a private tmux server and the fake AI agent CLI of `docs/scenarios/session.md`. SC597 also has tests in `tests/layout.rs`, which use no tmux.

- 1 reviewer does 1 review, with a clean context. Its name is `codereview-<service>`, or `codereview-<NAME>` with `--name NAME`.
- A reviewer has 2 panes with its name (S8c):
  - **The box:** in the window of the agents, directly below the pane of its service. It has the pane option `@loopness-box`, and it shows the lead, the gate and each part. The layout commands (`position`, `pane minimize`, the grid) find the box by the name of the reviewer.
  - **The lead:** in a hidden window with the name of the reviewer. It runs the AI agent CLI of `codereview` in the folder `.loopness/codereview`, with `LOOPNESS_AGENT` = its name. Its pane option `@loopness-review` has the services of its review. `send`, `capture`, `focus` and the commands of `reviewer` find the lead: they search each window of the session, and they skip a box.
- A hidden window has a title line with a back button: it shows the window of the agents again. Each new hidden window binds the button again, so a session from before the button has it too. With tmux older than 3.7 (no buttons), the title says: `back: the tmux prefix, then l`.
- `loopness pane close` refuses the name of a reviewer: it would close the box only.
- There is no limit of reviewers and of review parts. `[reviewers] limit` and `part_limit` of an old `loopness.toml` have no effect (SC632).
- A review needs no space in the window: with no space for its box, the lead and the parts work in their hidden windows (SC634).
- A service reports FIXED to `codereview`: `send` gives the message to the reviewer of that service.
- A reviewer reports REVIEW COMPLETE to the Architect: `send` marks the reviewer pane (`@loopness-review-complete`).
- A fix round of a reviewer goes to the uncommitted work of its review, so it gets no check of uncommitted files. A message of a reviewer to a service outside its review gets the check.
- `close` and `list` know a report only from the mark of `send`. `send` sets it only when the CLI of the Architect took the report.

## Scenarios

### SC190 — Open a reviewer

Given the session with the panes of the Architect, `api` and `web`, and `web` directly below `api`
When the Architect runs `loopness reviewer open api`
Then the box `codereview-api` is directly below the pane of `api`, and `web` is below it
And the lead is in the hidden window `codereview-api`: its fake CLI shows `agent=codereview-api`, and it runs in the folder `.loopness/codereview`
And the title of the box starts with `REVIEW: API`
And the loop log has the line `reviewer opened: codereview-api for api`
And `loopness reviewer open web --name second` for a service with no pane gives the box `codereview-second` the place of a new pane

### SC191 — The refusals of open

Given the session with the pane of `api`
When the Architect runs `loopness reviewer open nope`
Then the command fails with the exit code 2, and the error names the services
And `--name Bad_Name` fails, and the error asks for lower case letters, digits and `-`
And after `loopness reviewer open api`, a second `loopness reviewer open api` fails: `api` has the reviewer `codereview-api`
And `loopness reviewer open web --name api` fails: a pane with the name `codereview-api` exists
And each of them has the exit code 2

### SC630 — 6 reviewers

Given a session with 6 services, and no `[reviewers]` table in `loopness.toml`
When the Architect runs `loopness reviewer open` for each service
Then each command gives the exit code 0
And `loopness reviewer list` starts with `Reviewers: 6`

### SC634 — A reviewer with no space for its box

The lead of a review opens in its hidden window before its box. Before this rule, `reviewer open` then failed, and the lead stayed.

Given a window with no space for 1 more pane
When the Architect runs `loopness reviewer open api`
Then the exit code is 0, and the output has the line `codereview-api: the window has no space for the review box. The review works with no box.` in place of the line about the place of the box
And the reviewer `codereview-api` takes `/codereview`, and `loopness focus codereview-api` shows it
And `loopness reviewer close` closes it
And `loopness pane open web` fails: no pane has the space for 1 more pane

### SC192 — FIXED goes to the reviewer of the service

Given the session with the panes of `api` and `web`, each a git repository with an uncommitted file, and the reviewer `codereview-api`
When the agent `api` runs `loopness send codereview "FIXED api"`
Then the pane `codereview-api` shows `got: FIXED api`
And the reviewer can send `/teamwork tasks/fix/` to `api`, with no check of the uncommitted files
And `/teamwork tasks/other/` of the reviewer to `web`, which is not in its review, fails with the exit code 5: `web` has uncommitted files
And for the agent `web`, which has no reviewer, the message to `codereview` fails with the exit code 2, because no pane has the name `codereview`
And when the CLI of the reviewer ended, FIXED fails with the exit code 6, and the error says to run `loopness reviewer close codereview-api --force` and to open a new reviewer

### SC193 — The REVIEW COMPLETE mark

Given the reviewers `codereview-api` and `codereview-web`
When `codereview-api` sends `[codereview-api] REVIEW COMPLETE — tasks/x/ — codereview-api` to `architect`, with the sign of the `communicate` skill, and `codereview-web` sends `a question` to `architect`
Then `loopness reviewer list` shows `Reviewers: 2`, `REVIEW COMPLETE sent` for `codereview-api`, and `review in work` for `codereview-web`

### SC194 — Close a reviewer

Given the reviewer `codereview-api` below the pane of `api`, with no report, and its screen shows the text `loopness send architect "REVIEW COMPLETE — not sent"`
When the Architect runs `loopness reviewer close codereview-api`
Then the command fails: the reviewer sent no REVIEW COMPLETE report, because `send` did not deliver one
And when the reviewer is busy, the error says that its review is in work
And `loopness reviewer close api` fails: `api` is not a reviewer pane
And after the report, the command closes the box and the window of the lead, and the pane of `api` gets its rows back
And `loopness reviewer close codereview-web --force` closes a reviewer with no report
And the loop log has the lines `reviewer closed: codereview-api` and `reviewer closed: codereview-web (forced)`
And `loopness pane close codereview-api` fails, and names `loopness reviewer close codereview-api`
And when the window of the lead is gone, `loopness reviewer open web --name api` fails: the box that stays has the name `codereview-api`
And when the window of the lead is gone, `loopness reviewer close` closes the box that stays
And a reviewer pane in the window of the agents, as before the box, closes as a pane: the window of the agents stays

### SC195 — The scheduled close

Given the reviewer `codereview-api` that sent its report and is busy
When the Architect runs `loopness reviewer close codereview-api` 2 times
Then each run says `Scheduled: the reviewer codereview-api closes when it is idle.`, and only 1 job runs: the mark of the job does not change
And when the reviewer is idle, the job closes the pane, and the loop log has `reviewer codereview-api closed (scheduled)`
And with a limit of 1 second, a reviewer that stays busy stays open, and the loop log has `reviewer codereview-web still busy after 1 seconds; not closed`
And when the session stops while a job waits, no pane of an other session on the same tmux server shows the end of the job: tmux 3.7c shows the end of a job that fails in view mode

### SC197 — The skill call of a reviewer

Given the CLI of `codereview` calls a skill with `$<skill>`, as Codex does
When the Architect runs `loopness reviewer open api`
Then the send line of the output has `/codereview`: the shell does not change it
And `loopness send codereview-api "/codereview review api"` gives `$codereview review api` to the reviewer

## Parts mode and the review box (S8c)

- `loopness review start SERVICE... --folder DIR [--bundle DIR] [--plan FILE]... [--skip PARTS] [--base REF] [--parts | --solo]` selects the mode of a review. The lead runs it in its pane. `--folder` is a name under `tasks/` of the codereview folder, or a path.
- **Solo mode:** the lead runs the gate and does the 4 parts. Each of these gives solo mode:
  - `--solo`;
  - `[reviewers] mode = "solo"` (the default) with no `--parts`;
  - fewer changed lines in all services than `[reviewers] small_diff_lines` (default 80): the changed lines of the gate;
  - a service with no check command.
- **Parts mode:** the runner, a job of the tmux server, runs the gate of each service and 4 parts at the same time: correctness, scenarios, tests and security.
  - **A part:** the AI agent CLI of `codereview`, in a hidden window `<lead>-<part>`. The runner sends it `/codereview part <name> <folder>`. A part is complete when the last line of `<folder>/part-<name>.md` is `Findings: <n>.`
  - **The start of the parts:** correctness starts after the gate, and the other 3 at the same time as the gate. A part with `--skip` does not run, and the scenarios part does not run with no `scenarios.md` in the bundle.
  - **`[reviewers] part_timeout_minutes`** (default 60) is the most time of a part. The time stands still while a gate of the review waits for a free place (`docs/scenarios/gate.md`, "The queue of the gates"). There is no limit of the parts that work at the same time.
  - **The messages:** the runner sends the lead 1 message: `GATE RED`, `GATE ERROR`, `PARTS DONE` or `REVIEW RUNNER ERROR`.
- **A stop** (`review stop`, `reviewer close`) writes the file `stop` in the folder and closes the part windows. The runner then starts no part, and the gate stops its checks. A lock in the folder keeps the start of a part and a stop apart.
- **A message to the lead** that `send` cannot type (exit 4: a dialog, or text in the input line) goes again later, up to 20 times.
- **The files of the folder:** `context.md` (the input of each part), `state.json` (the state of the gate and of each part), `gate-<service>/` (the reports of the gate), `part-<name>.md`, and `runner.log`.
- **The review box:**
  - 1 row for the lead, then in parts mode 1 row for the gate and 1 row for each part.
  - A row that runs has a loader.
  - A complete row is green with no findings, yellow with findings, and red for an error.
  - A click on the row of the lead or of a part shows its window, and a click on the gate shows `gate.md` in a popup.
  - The box fits its height to its rows. It compares the 2 each second. While they are different, it tries again: 1 lost try left the box at 1 row (SC597). A minimized box and a box in a zoomed window keep their size. The box gives no row to a minimized pane. The box writes its height only when the layout of the window is the same as at its read, and each pane keeps its place.
- A test gives small times with `LOOPNESS_REVIEW_POLL` (seconds) and the config keys.

### SC208 — The lead in a hidden window

Given the session with the pane of `api`
When the Architect runs `loopness reviewer open api`
Then the window `codereview-api` is hidden: the window of the agents stays the window that the person sees
And the title line of the window of the lead has the back button
And `loopness send codereview-api "hello"` reaches the lead, and `loopness capture codereview-api` prints its screen
And `loopness focus codereview-api` shows the window of the lead, and the back button shows the window of the agents again, with the box selected

### SC209 — Close a reviewer with parts

Given the reviewer `codereview-api` in parts mode, while the runner starts the part windows, and the tests of the gate run
When the Architect runs `loopness reviewer close codereview-api --force`
Then the box, the window of the lead and each part window close
And the runner stops, and no part window opens after the close
And the tests of the gate stop: the gate stops each check when the stop file of the review exists
And `api` gets its rows back

### SC210 — Solo mode

Given the reviewer `codereview-api` of the service `api`, with a change of 3 lines
When the lead runs `loopness review start api --folder r1`
Then the output says `mode: solo`, with the cause `the mode of loopness.toml is solo`, and the lead pane has the mode and the cause
And with `mode = "parts"`, the cause is `3 changed lines, below the small-diff limit of 80`
And `--parts` with `mode = "solo"` gives the cause `3 changed lines, below the small-diff limit of 80`
And so `--parts` replaces only the mode of `loopness.toml`
And with `mode = "parts"` and `small_diff_lines = 1`, a service with no check command gives the cause `no check command for web`
And `--solo` gives solo mode with the cause `--solo`
And with `mode = "parts"` and `small_diff_lines = 3`, the change of 3 lines gives parts mode

### SC211 — Parts mode

Given the reviewer `codereview-api` with `mode = "parts"` and `small_diff_lines = 1`, a gate that is green, and a bundle with `scenarios.md`
When the lead runs `loopness review start api --folder r1 --bundle <bundle>`
Then the output says `mode: parts`, and `.loopness/codereview/tasks/r1/` has `context.md` and `state.json`
And the gate report is in `tasks/r1/gate-api/gate.md`
And the scenarios, tests and security parts start in the hidden windows `codereview-api-scenarios`, `-tests` and `-security`, each with `/codereview part <name> <folder>`
And the correctness part starts after the gate
And when each part writes its file with the last line `Findings: <n>.`, the lead gets 1 message `PARTS DONE — <folder> — correctness 2 findings; scenarios 0 findings; …`
And when the lead has a draft in its input line, `send` types nothing (exit 4)
And then the runner sends `PARTS DONE` again later, and the lead gets it 1 time
And `state.json` has the start time of the runner and of each part
And `runner.log` has a line for the start of each part

### SC212 — A red gate

Given the reviewer `codereview-api` in parts mode, and a gate that is red
When the lead runs `loopness review start api --folder r1`
Then the runner closes each part window, also of a part that completed before the end of the gate, and the lead gets `GATE RED — <folder> — api red`
And `state.json` gives each part that did not complete as `skipped: the gate is red`, and the complete part keeps its result
And `loopness review start` for the same folder starts the review again
And with a gate whose tests are not `pass` (exit 127), the tests part is `skipped: the tests of the gate did not pass`, and the other parts run
And for a service with no tests command, the tests part does not start: `skipped: a service has no tests command`

### SC536 — A result during the start of a part

The start of a part can take some seconds. In that time, a part can write its result, and the gate can end.

Given a review in parts mode whose runner starts a part
When the part writes its result, and the gate ends red before the next read of the runner
Then `state.json` has the part as `done` with its findings, and not as `skipped`

### SC579 — The parts of a review start while the gate runs

On macOS, Rust 1.100.1 makes a pipe in 2 steps. A process that a different thread starts between the 2 steps gets a copy of the pipe, and the reader of the pipe then waits for the end of that process. So 2 threads of Loopness never start a process at the same time (`src/process.rs`).

Given a review in parts mode of the services `api` and `web`, whose gates run for some time
When the runner starts the 2 gates
Then the parts `scenarios`, `tests` and `security` get the status `running` while the gates run
And no process of a gate has a pipe of an other command of the runner: a start waits for the end of the start before it, and not for the end of the process
And when the gate ends and its tests are not `pass`, the runner closes the window of the tests part that works, and the 2 other parts continue

### SC213 — The order of the parts and the timeout

Given the reviewer `codereview-api` in parts mode, with `part_timeout_minutes` of a few seconds, and a gate that runs
When the lead runs `loopness review start api --folder r1 --bundle <bundle>`
Then `scenarios`, `tests` and `security` start while the gate runs, and `correctness` starts after the end of the gate
And a part with no result after its time is `timeout`, and its window closes: its CLI does not work on
And the window of a complete part stays open for a re-check
And `PARTS DONE` gives `correctness 1 findings; scenarios 0 findings; tests timeout; security timeout`
And when the CLI of the lead does not submit `PARTS DONE` (exit 3), the runner sends it 1 time
And the text then waits in the input line

### SC631 — 12 parts at the same time

The test is in `tests/restore.rs`: its helpers make a review for more than 1 service.

Given 3 reviews in parts mode, each with a green gate and 4 parts that work
When their runners work
Then the 12 parts have the status `running` at the same time

### SC214 — wait-gate, status and stop

Given the reviewer `codereview-api` in parts mode, and a gate that runs some seconds
When a part runs `loopness review wait-gate <folder> --seconds 1`
Then the exit code is 5 while the gate runs, and 0 when the gate is green
And `loopness review status <folder>` gives the gate and each part
And for a red gate, `wait-gate` gives the exit code 3
And `loopness review stop <folder>` closes the part windows, and the runner stops

### SC215 — The rows of the review box

Given the state of a review
When the box makes its rows
Then a lead that works is `working` with a loader, a lead that sent its report is `REVIEW COMPLETE sent`, and a lead that waits for the parts is `waits for the parts`
And a lead or a part whose CLI waits for a person (a question or a permission dialog in its hidden window) is `waits for a person: click this row`, in yellow, and a lead whose CLI ended is `the CLI ended`
And solo mode gives the lead and the note `the lead does the gate and the 4 parts (<cause>)`
And parts mode gives the gate and the 4 parts: `running`, `2 findings` in yellow, `no findings` in green, `skipped: <cause>`, `timeout` in red, and `re-check (2 findings)` for a busy part pane that is complete
And in a session, the box pane shows the row of the lead, and its height is 1 row, then 2 rows in solo mode, then 6 rows in parts mode

### SC216 — A click on a row of the box

Given the reviewer `codereview-api` in parts mode, with an open part window
When the person clicks the row of the lead in the box, then the row of a part
Then each click shows the window of that pane


### SC217 — A part whose prompt does not arrive

Given the reviewer `codereview-api` in parts mode, and a CLI of the part that shows a question at its start
When the runner sends the part prompt, and `send` types nothing
Then the part is `error: the prompt did not arrive (send exit 4)` at once, with no wait for its time limit
And `PARTS DONE` gives `security error`

### The status of a part with `error` or `timeout`

A person can send the prompt by hand to a part that did not get it, and the part then does its work. So the status of such a part comes from `state.json`, its part file and the state of its pane:

| Status in `state.json` | Part file | Pane | Status of the part |
|---|---|---|---|
| `error` | complete | each state | `done` with the findings of the file, with no time |
| `timeout` | complete | each state | `done` with the findings of the file, with its times |
| `error` | not complete | busy, or waits for a person | `running`, with no time |
| `error` | not complete | idle, ended, or no pane | `error` with its detail |

The box, `review status`, the plan of the parts after a restore and `PARTS DONE` use this rule. The box and `review status` write nothing. The runner writes the new status into `state.json`. `review status` uses the state of the panes only when the lead works on the review of that folder.

### SC617 — A prompt by hand while the runner works

Given a review in parts mode: `security` has `error: the prompt did not arrive (send exit 4)`, and `tests` runs
When the person sends the part prompt to the pane of `security` by hand, and the pane works
Then the status of `security` in `state.json` is `running`, and its time limit starts at that moment
And the runner waits for `security`, also when `tests` is complete before it
And `PARTS DONE` has the findings of `security`
And the same applies when the person sends the prompt while the runner starts the last part that waits

### SC618 — A part with an error that gets no prompt

Given `security` with `error` and an idle pane, and `tests` that runs
When `tests` is complete
Then `PARTS DONE` comes with no wait for `security`, and it says `security error`

### SC619 — A red gate stops a part with a prompt by hand

Given the part `security` of SC617 that runs after a prompt by hand
When the gate is red
Then the window of the part closes, and its status is `skipped: the gate is red`

### SC620 — A part with an error after the end of the runner

Given `security` with `error` in `state.json`, a runner that ended, and no complete `part-security.md`
When the pane of the part is busy
Then the box and `loopness review status` say `running`, with no time
And when the pane waits for a person, the box says `waits for a person: click this row`
And when the last line of the file is `Findings: 1.` and the pane is idle, the box says `1 finding`, and `loopness review status` says `done, 1 finding`
And when the pane is busy again after that, the box says `re-check (1 finding)`
And with an idle pane, or a pane whose CLI ended, and no complete file, the box and `loopness review status` give the error
And `state.json` does not change in each of these cases
And `loopness review status` of a different review of the same lead does not use the state of the pane
And `loopness review status` works with no session

### SC621 — The complete file wins

The test is in `tests/restore.rs`.

Given a part with the status `error`, and a part with the status `timeout`, each with a complete part file
When Loopness makes the box, `loopness review status`, `PARTS DONE`, and the plan of the parts after a restore
Then each of the 4 gives the findings of the 2 files, and the runner starts neither part again

## The runtime of a part, the events, the numbers and the index (S8d)

- A part starts with the runtime of its key `codereview.<part>` (`docs/scenarios/config.md`, SC218).
- **The events of a review:** Loopness adds 1 JSON line to `.loopness/state/reviews.jsonl` for each event. A failure to write the line stops no command.
  - `opened`: `reviewer open`, with the services.
  - `mode`: `review start`, with the mode, the cause and the folder.
  - `dispatch`: `send` delivers a text that starts with `/codereview` to a reviewer. A part prompt (`/codereview part`) is not a dispatch.
  - `fixed`: `send` delivers a text that starts with `FIXED` to a reviewer, also after a sign such as `[api]`.
  - `report`: `send` marks a REVIEW COMPLETE report. It has the findings raised, fixed and accepted from `Findings: <n> raised, <n> fixed, <n> accepted as-is`, and the verdict from `Verdict: SHIP` or `Verdict: DO NOT SHIP`.
  - `closed`: `reviewer close` and the scheduled close, with `forced`.
- **`loopness review numbers [--since YYYY-MM-DD] [--json]`** gives the numbers of each review from the event file. A review is the events of 1 reviewer from its `opened` to its `closed`. `loopness --stop` closes no reviewer, so the next `opened` of the same name also ends a review.
- **The task index:** `loopness review index` writes `tasks/INDEX.md` of the folder of `codereview`, with 1 line for each task folder `YYYY-MM-DD-<name>`. `reviewer close` writes it too.

### SC219 — A part starts with its runtime

Given the reviewer `codereview-api` in parts mode, and `[reviewers.parts.tests] model = "claude-haiku-5-5"`
When the runner starts the tests part
Then the title line of the tests part has the model Haiku 5.5, and the security part has the model of `codereview`
And `loopness pane open codereview.tests` fails with the exit code 2: a part key is not an agent of a pane

### SC223 — The events of a review

Given the reviewer `codereview-api` of the service `api`
When the Architect sends `/codereview review api`, the lead runs `loopness review start api --folder r1`, `api` sends `[api] FIXED api`, the lead sends a REVIEW COMPLETE report with `Findings: 3 raised, 2 fixed, 1 accepted as-is.` and `Verdict: SHIP`, and the Architect closes the reviewer
Then `.loopness/state/reviews.jsonl` has the events `opened`, `dispatch`, `mode`, `fixed`, `report` and `closed` of `codereview-api`, in that order
And the `report` event has the findings 3, 2 and 1, and the verdict `SHIP`

### SC224 — The review numbers

Given an event file with:
- a complete review of `codereview-api` (dispatch at 10:00, 1 FIXED, report at 10:30 with `Findings: 3 raised, 2 fixed, 1 accepted as-is.` and `SHIP`);
- 2 opens of `codereview-web` with no close between them, the second in parts mode;
- a review of `codereview-db` with a forced close and no report;
- a review of `codereview-api` in the work `fix`, open.

When a person runs `loopness review numbers`
Then the table has 1 line for each review, with `30` minutes, 1 fix round, `3/2/1` and `SHIP` for `codereview-api`
And the first review of `codereview-web` and the review of `codereview-db` show `ended`, and the second review of `codereview-web` shows `open`
And the review of the work is a different review: its line shows `fix/codereview-api` and `open`
And the summary gives 5 reviews (1 complete, 2 ended with no report, 2 open), 1 review in parts mode, and 1 accepted of 3 raised
And the summary gives the verdicts: 1 SHIP and 0 DO NOT SHIP
And `--since` with a later date gives no review, and `--json` gives the same data as JSON

### SC225 — The task index

Given the task folders `2026-12-10-api-filters` (a task file `api.md` with a High row and a Medium row, the same High row again in `review.md`, and `Verdict: SHIP`) and `2026-12-11-web-login` (no finding)
When an agent runs `loopness review index`
Then `tasks/INDEX.md` has 2 lines, the newest first: `2026-12-11 | web | login | — | — |` and `2026-12-10 | api | filters | 1H 1M | SHIP |`
And a folder with no name after the date, `2026-12-13-`, is not in the index
And `loopness reviewer close` writes the index too

### SC305 — The edges of the reviewers

Given a session with the services `api` and `web`
When the Architect runs the reviewer commands at their limits
Then `reviewer close` of a name with no pane gives an error with the reviewers, or `none`
And `reviewer open api api` opens 1 reviewer for `api`
And `reviewer open` with a name that a pane has already gives an error
And `reviewer list` shows the state of a reviewer and a scheduled close
And the job of a scheduled close ends when the close is not scheduled, and the reviewer stays
And the job of a scheduled close of a reviewer with no pane ends
And a REVIEW COMPLETE from an agent that is not a reviewer gives no `report` event
And when a person closed the review box, `reviewer close` closes the window of the lead
And when a pane opens while Loopness places the box, `reviewer open` tells that the box did not get its place
And with no folder of `codereview`, `reviewer open` gives an error: `loopness update` makes it
And with a tmux older than 3.7, the title line of the window of the lead tells the keys of the back
And the limit of a scheduled close shows in minutes from 60 seconds, else in seconds

### SC326 — The edges of the review numbers

Given a project with no event file of the reviews
When the person runs `loopness review numbers` at its limits
Then the table has no review
And an event file that Loopness cannot read gives an error
And Loopness cannot write an event when the event file is a folder: the command goes on, and the file gets no event
And a `--since` date that is not in the form YYYY-MM-DD gives an error
And a report of no open review and an event of an unknown kind count nothing
And a report with no dispatch counts the minutes from the open of the review
And a dispatch with a time that is not valid counts the minutes from the open of the review
And the median of an even count of values is the mean of the 2 in the middle
And a report text with `Verdict: DO NOT SHIP` gives that verdict, and a different verdict text gives no verdict

### SC327 — The edges of the task index

Given a project with the services `api` and `api-v2`
When an agent runs `loopness review index`
Then a task folder with no task file of a service gets the longest service at the start of its name
And the topic has no `-review` at its end
And a task folder whose name has no service gets no service
And an index file or a tasks folder that Loopness cannot write gives an error

### SC328 — The edges of review start

Given a session in parts mode with the reviewer of `api` and a change of 3 lines
When the lead runs `loopness review start` at its limits
Then a start from a pane that is not a reviewer gives an error
And a part or a service that is not known gives an error with the list
And `review start api api` reviews `api` 1 time, and the changed lines count each line of a new file
And the context of the review names each plan
And a second start of the same folder while its runner works gives an error
And a runner does not work when its last sign of life is 30 seconds and 3 polls old
And with a poll of 0.2 seconds, 30 seconds is old, and with a poll of 2 seconds, 33 seconds is not old
And with a poll of 0, the runner uses the default poll: 40 seconds is not old
And a start in a different folder while the parts of the lead are open gives an error
And a review folder that Loopness cannot make gives an error
And a context or a state that Loopness cannot write gives an error

### SC329 — The gate of the runner gives an error

Given a session in parts mode with the reviewer of `api`
When the gate of the runner does not start, or ends with no report
Then the step of the gate has the cause, and the runner ends
And when the gate ends with no report, the lead gets GATE ERROR with `api error` and the cause
And when a draft of a person stays in the input line of the lead, the runner tries GATE ERROR 20 times
And `runner.log` has the exit code 4 of the last try
And when the gate does not start because the program is gone, the runner cannot tell the lead
And when the runner cannot write its state, the lead gets REVIEW RUNNER ERROR with the cause

### SC330 — A stop while the parts start

Given a runner in parts mode
When a stop comes before the start of a part, at the lock of a part, or while the window of a part opens
Then the runner starts no more parts, and it ends as stopped
And no window of a part stays
And when a stop closes the window of a part while the runner sets it up, the runner ends as stopped

### SC331 — The edges of status, stop and wait-gate

Given review folders with a written state
When the lead runs `loopness review status`, `review stop` and `review wait-gate`
Then a stop of a runner that does not run tells "nothing to stop"
And a stop of the lead keeps the windows of the parts of a different reviewer
And a stop file that Loopness cannot write gives an error
And `review status` shows only the steps that the state has
And `review wait-gate` shows the detail of a service, and "no result" for no tests result
And `review wait-gate` of a folder with no state gives an error
And when a service has no tests command, the runner skips the tests part, and the result of the gate does not skip it again

### SC332 — The edges of the rows of the review box

Given a lead and a review state at their limits
When the box makes its rows
Then a closed lead pane gives "the lead pane is closed"
And solo mode with no cause gives no cause
And each state of the gate gives its text: waiting, red, incomplete, error, and an unknown state
And a skipped part with no detail "does not apply"
And a step with no start has no time, and a step that is not done shows its state
And a done part with 1 finding shows "1 finding"
And a done part with no finding is green
And the lead shows "waits for the parts" while the gate runs, a part waits or runs, or a part pane is busy. Else the lead shows "waits"
And with no review state (`state.json`), a busy part pane does not give "waits for the parts"
And a lead pane before the first hook of its CLI shows "starting"
And the lines with no color have the mark and the text
And with color, the mark has the color of its state, and a row that runs has the color of the loader
And the loader starts again after its 10 frames: frame 13 shows the mark of frame 3

### SC333 — The review box in the session

Given the review box of the reviewer of `api` in parts mode
When the parts and the lead change, and a person clicks the box
Then outside a pane, `review box` gives an error
And a minimized box keeps its size when its rows change
And the loader of a row that runs moves
And a part window of a different reviewer, with the same part name, does not change the rows
And a part that waits for a person shows it
And a lead that waits for a person shows it
And after a click on a row, the box shows a new state in less than 2 seconds
And a click below the rows does nothing
And a click on the gate row shows the report of the gate in a popup
And with no report or with no tmux client, a click on the gate row opens no popup
And the box keeps its size when its window is zoomed, and when it is alone in its window
And when the CLI of the lead ends, the box tells it
And when the pane of the lead closes, the box tells it, and then the box ends

### SC336 — The report of the gate in a popup

The scenarios of S8c say that a click on the gate row of the review box shows `gate.md` in a popup. Before this fix, the popup read the report as a loop log, and it showed "The loop log has no lines yet."

Given the report `gate.md` of the gate of `api`
When the popup shows it
Then the title is "GATE REPORT · api"
And each line of the file has its row, with no time and no line between 2 lines
And a text of the width of the view fits in 1 row
And 2 words and the space between them in the width of the view also fit in 1 row
And an empty file gives the text "The file is empty." in the middle row of the view, and a file with lines does not

### SC337 — A date out of range

`loopness review numbers --since` and the times of the events use the form YYYY-MM-DDTHH:MM:SSZ. Before this fix, a value out of its range gave a different time: the month 13 was a month of the next year.

Given a project with the event file of the reviews
When `--since` or the time of an event has a value out of its range
Then `--since 2026-13-45`, `--since 2026-02-30` and `--since 2026-00-10` give the error "is not a valid date in the form YYYY-MM-DD"
And a dispatch at the minute 61 or at the second 60 is not a time: the minutes of the review count from its open
And a report at the hour 25 is not a time: the review has no minutes
And a review across an hour, with seconds, has the right minutes

### SC597 — The height of the review box

Before this fix, the box asked for its height 1 time for each number of rows, and it ignored an error. A box with 1 lost try kept 1 row and showed only `lead        starting`.

Given a reviewer in solo mode whose box needs 2 rows, and a tmux that gives an error for the first change of the height
When the box reads its state again
Then the box has 2 rows in 2 seconds or less, and it shows the lead and the note of the solo mode
And a box that a person minimized stays minimized, and the box changes no size in a zoomed window
And a box with the correct height asks tmux for no new height
And 2 boxes in 1 column do not take rows from each other: a box leaves the height of the other boxes as it is
And a box at the top of a column has 2 rows too: its cell has the title line and the 2 rows
And when only a minimized service is with the box in the column, the service stays minimized, and the box keeps the other rows. After the person opens the service again, the box has 2 rows

Given a review box that reads the layout to correct its height
When a different command moves the box before the box writes
Then the box stays at the new place, and it has the height of its rows in 2 seconds or less
And when a person zooms a pane before the box writes, the zoom stays
And after a person moved a pane with `join-pane`, each pane keeps its place when the box gets a new height: tmux can then have the panes in an other order than the layout
