# The code review

[← README](../../README.md)

Each change gets a review by a second reader: a reviewer agent with a clean context. The reviewer did not write the code, so it does not share the assumptions of the agent that wrote it.

## The gate and the 4 parts

A review has the gate and 4 parts. In solo mode, the reviewer starts the gate in the background. Then it does security, correctness, scenarios and tests, 1 at a time. In parts mode, the gate and the 4 parts run at the same time.

| Name | Who | What it checks |
|---|---|---|
| The gate | Loopness, with no AI | The tool checks of the service: lint, format, types and tests, for example `ruff`, `mypy` and `pytest` for Python. Also the CRAP score of each changed function. |
| Correctness | AI | The change against the plan, then the logic, the errors, the data, the performance and the traps of the language. |
| Scenarios | AI | Each scenario of the service against its test and the code. The test of a bug fix must fail on the old code. |
| Tests | AI | The strength of the tests and the CRAP rules. A mutant is a small fault in a copy of the code, for example `<` in place of `<=`. The service agent makes 1 to 4 mutants for each changed function with logic, and the reviewer adds 1 or 2. A test must catch each mutant. |
| Security | AI | 9 security checks, the isolation of the data of each user or tenant, internal names, and the rules of the project (`AGENTS.md`, `local.md`). A change that breaks 1 of the 9 checks gets `DO NOT SHIP`. |

## The reviewer

- Each review gets a new reviewer with a clean context: for a review of `api`, the Architect opens `codereview-api`. More reviewers can work at the same time, and there is no limit. A service has 1 reviewer at a time.
- The review box of the reviewer is directly below the pane of `api`. The reviewer itself works in a hidden window. The box has 1 row for the lead, the gate and each part. A click on a row shows its window, and the back button in its title line shows your panes again. A click on the gate row shows the report of the gate in a popup. The box keeps the height of its rows: when you change its height with the mouse, it gets its height again. To make it small, minimize it. When only a minimized pane is with it in the column, the box fills the column until you open the pane again.
- When the window has no space for 1 more box, the review works with no box. Ask the Architect to show you the window of the reviewer.
- The service agent reports `FIXED` to `codereview`, and Loopness gives it to the reviewer of that service.
- After `REVIEW COMPLETE`, the Architect closes the reviewer. If the reviewer still works, it closes when it is idle.

## The gate

- The gate runs first, with no AI. It runs the lint, format, type and test commands of the service, at the same time. A problem counts only on a line that the change adds or changes, so the old problems of a repository do not stop a review. A red gate goes back to the service agent before the rest of the review.
- The commands come from the service profile of the service: [Skills and instruction files](skills.md#the-service-profile) tells how to set them.
- The CRAP check of the gate gives each changed function a score: CRAP = CC² × (1 − coverage)³ + CC. CC is the cyclomatic complexity, from tree-sitter, for Python, TypeScript, JavaScript, Rust, Go and Java. The coverage comes from the report of the `coverage` command: LCOV, Cobertura XML, JaCoCo XML or the Go profile. A function above `[crap] limit` (the default is 10) gets the mark `!` in the table of `gate.md`. The check never makes the gate red: the reviewer applies the rules. A function with CC above the limit must not be new, and its CC must not grow.
- The gate is green, red (a problem on a changed line, or a test that fails) or incomplete (a tool stopped). Its report is `gate.md` in the folder of the review.

### The queue of the gates

A full test suite can use much memory. So 2 gates at most run their tests at the same time on your computer, in all your projects. The next gate waits for a free place, and its row in the review box shows `waits for a free place`. The review itself does not wait, and the wait does not count in the time of the gate, of a part or of the reviewer. Change the number in `loopness.toml`:

```toml
[reviewers]
gate_limit = 3   # the default is 2, and 0 turns the queue off for the gates of this project
```

- Each project uses its own `gate_limit`, and it counts the gates of all projects.
- A gate that runs no tests does not wait, for example when an agent checks only the format of its code.
- When a sandbox gives the gate no write access to `~/.config/loopness/gates/`, the gate runs with no wait and gives a note.

## Solo mode and parts mode

- A review has 4 parts: correctness, scenarios, tests and security. In solo mode (the default), the reviewer does them 1 at a time.
- With `[reviewers] mode = "parts"`, 4 part sessions do them at the same time as the gate, for a change of `small_diff_lines` (default 80) or more. The reviewer then merges their findings.
- The blue cell of `codereview` in the board opens the reviewers popup. Each part can have its own CLI, model and effort level: [The board](board.md) tells how.
- When the CLI of a part asks a question at its start, the part does not get its prompt, and its row shows `error`. Click the row, answer the question, and send the prompt by hand: `/codereview part <part> <review folder>` (Codex: `$codereview`). The row then shows `running`. While the review still runs, it waits for that part.

## A reviewer that is stuck

When a reviewer is idle for 30 minutes and its review is not complete, the Architect gets the message `REVIEWER IDLE`, and the board shows a red row. [The board](board.md#a-stuck-reviewer) has the details. Change the time in `loopness.toml`:

```toml
[reviewers]
idle_minutes = 60   # full minutes; the default is 30, and 0 turns the check off
```

The board reads the key again while it runs. In solo mode, the reviewer runs the gate itself, and Loopness sees only the time in which the gate waits for a free place. If your checks take more than 30 minutes, set a longer time.

## After a stop of the session

- The restore of a session brings each reviewer back, with its services, its time and its report ([The session](session.md#stop-and-restore)).
- In parts mode, a review that ran at the stop continues. A part that is complete keeps its result. A gate that ran at the stop starts again.
- Loopness tells each part that worked at the stop 1 time to continue, and the time limit of the part starts again. A part whose CLI cannot resume its conversation starts its part again.
- A review continues only when its review folder is in `tasks/` of the codereview folder. If the reviewer used a folder in a different place, it comes back with a note, and it must start the review again.
- A reviewer that waited for its close closes when it is idle.
- Loopness does not tell the reviewer itself to continue: the Architect gets its name in the message `RESTORED`.

## The findings and the verdict

- Each finding has a location, a failure scenario, the evidence and a severity level.
- The review ends with `SHIP` or `DO NOT SHIP`.
- `loopness review numbers` shows the numbers of each review: the minutes to `REVIEW COMPLETE`, the fix rounds, the findings and the verdict. They come from the events that Loopness records in `.loopness/state/reviews.jsonl`.
- `tasks/INDEX.md` of the codereview folder has 1 line for each past review. A reviewer reads it before it sets a severity. Loopness writes it again when a reviewer closes.
