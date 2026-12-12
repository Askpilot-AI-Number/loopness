# Scenarios: the reviewer panes

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/reviewers.rs`. They run on Linux and macOS, with a private tmux server and the fake AI agent CLI of `docs/scenarios/session.md`.

- 1 reviewer pane does 1 review, with a clean context. Its name is `codereview-<service>`, or `codereview-<NAME>` with `--name NAME`.
- A reviewer pane runs the AI agent CLI of `codereview` in the folder `.loopness/codereview`, with `LOOPNESS_AGENT` = its name. Its pane option `@loopness-review` has the services of its review.
- `[reviewers] limit` in `loopness.toml` is the most reviewers of a session at the same time. The default is 3.
- A service reports FIXED to `codereview`: `send` gives the message to the reviewer of that service.
- A reviewer reports REVIEW COMPLETE to the Architect: `send` marks the reviewer pane (`@loopness-review-complete`).
- A fix round of a reviewer goes to the uncommitted work of its review, so it gets no check of uncommitted files. A message of a reviewer to a service outside its review gets the check.
- `close` and `list` know a report only from the mark of `send`. `send` sets it only when the CLI of the Architect took the report.

## Scenarios

### SC190 — Open a reviewer

Given the session with the panes of the Architect, `api` and `web`, and `web` directly below `api`
When the Architect runs `loopness reviewer open api`
Then the pane `codereview-api` is directly below the pane of `api`, and `web` is below it
And the fake CLI of the pane shows `agent=codereview-api`, and it runs in the folder `.loopness/codereview`
And the title of the pane starts with `REVIEW: API`
And the loop log has the line `reviewer opened: codereview-api for api`
And `loopness reviewer open web --name second` for a service with no pane gives the pane `codereview-second` the place of a new pane

### SC191 — The refusals of open

Given the session with the pane of `api`, and `[reviewers] limit = 1`
When the Architect runs `loopness reviewer open nope`
Then the command fails with the exit code 2, and the error names the services
And `--name Bad_Name` fails, and the error asks for lower case letters, digits and `-`
And after `loopness reviewer open api`, a second `loopness reviewer open api` fails: `api` has the reviewer `codereview-api`
And `loopness reviewer open web` fails: the limit of 1 reviewers is reached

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
Then `loopness reviewer list` shows `Reviewers: 2 of 3`, `REVIEW COMPLETE sent` for `codereview-api`, and `review in work` for `codereview-web`

### SC194 — Close a reviewer

Given the reviewer `codereview-api` below the pane of `api`, with no report, and its screen shows the text `loopness send architect "REVIEW COMPLETE — not sent"`
When the Architect runs `loopness reviewer close codereview-api`
Then the command fails: the reviewer sent no REVIEW COMPLETE report, because `send` did not deliver one
And when the reviewer is busy, the error says that its review is in work
And `loopness reviewer close api` fails: `api` is not a reviewer pane
And after the report, the command closes the pane, and the pane of `api` gets its rows back
And `loopness reviewer close codereview-web --force` closes a reviewer with no report
And the loop log has the lines `reviewer closed: codereview-api` and `reviewer closed: codereview-web (forced)`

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
