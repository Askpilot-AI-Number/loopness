---
name: delegate
description: Send work to the AI agents of the loopness session with loopness send and loopness broadcast, and keep the board current. Use it when the person types /delegate, or says "tell <agent>", "ask <agent> to", "send a message to <agent>", "delegate to" or "broadcast to all agents", also when the person only names a service as the agent that must do the work. To read the pane of an agent, use the communicate skill.
---

# delegate: send work to the agents

The loopness session has 1 pane for each agent that works: the Architect (you), the agent of each service with a pane, and 1 reviewer pane for each review that runs. Each pane runs an AI agent CLI. This skill changes a request of the person into the correct `loopness send` or `loopness broadcast` command, and it keeps the board current. The `communicate` skill covers the other direction: read a pane, and find the cause of a failure.

## The agents

`loopness info` gives the services of the project, and `loopness pane list` gives each agent with the state of its pane. The name of an agent is the name that `loopness send` takes: `architect`, the name of a reviewer pane (`codereview-<service>`), or the name of a service. If the person uses a different name, for example "the api", find the service in `loopness info`. If you are not sure, ask the person: list the names.

- **A report to the Architect is not a dispatch.** DONE, BLOCKED and the answer to a question go as plain text: no `/teamwork` and no suffix. The same applies to FIXED (to `codereview`) and REVIEW COMPLETE (to you).
- **"everyone", "all agents", "broadcast"** is the case of all agents.

## The prefix

Each work message to a service agent starts with `/teamwork ` before the instruction. It starts the `teamwork` skill of the agent: that skill reads the task bundle, opens `.communication.md`, and follows the workflow of the service. `loopness send` changes `/teamwork` into the skill call of the CLI of the recipient (for example `$teamwork` for Codex).

```
/teamwork add an endpoint /healthz that gives 200 OK
```

- For a task bundle, give its folder: `/teamwork tasks/2026-05-08-feature/`.
- If the instruction already starts with `/teamwork`, do not add a second one.

2 kinds of message have no `/teamwork`: a review (next section), and a question or a diagnosis.

### A question or a diagnosis: plain text

A question is not a task. Send it as plain text, with no `/teamwork` and no suffix. Examples: "what do you see in the logs", "confirm this". Write "Discussion, not a task. Do not start a workflow." in the message. The cause: `/teamwork` starts the full workflow (plan, tests, code, documents) on a guess.

- Use this order: discuss with the agents, agree on the root cause, then send 1 `/teamwork` task to the agent that owns the fix.
- Send each question to the agent that owns the area.

## The codereview exception

**A review gets its own prefix `/codereview `, and no suffix.** A reviewer has no `teamwork` skill. `/codereview` starts its review procedure.

**1 reviewer pane for 1 review.** Open a new reviewer pane for each review: `loopness reviewer open <service>`. The pane gets the name `codereview-<service>`, it starts with a clean context, and it opens directly below the pane of the service. `reviewer open` prints the name and the line to send:

```bash
loopness reviewer open <service>
loopness send codereview-<service> "/codereview review the changes in <service> for task tasks/<bundle>/"
```

Give the reviewer all that it needs to start cold:

- the service, the branch, and whether the changes are committed or still in the working tree;
- the folder of the task bundle, also its `CONTRACT.md`;
- the contract points to verify;
- the uncommitted setup files of loopness, if there are any: they are not part of the task (the section "The setup files of loopness");
- the place for the findings: usually `.communication.md` of the bundle;
- for a partial review, the scope: which service, which files, and what is not built yet.

### The reviewer panes

- **1 reviewer for 1 service, or for services that depend on each other.** For 2 independent services, open 2 reviewers: they run at the same time. For services that depend on each other, open 1 reviewer for all of them: `loopness reviewer open api web`. Its name is `codereview-api-web`, or give a shorter name with `--name`.
- **A service has 1 reviewer at a time.** `reviewer open` refuses a service that has a reviewer.
- **The limit.** There is no limit of reviewers. Open a reviewer for each service as soon as its work is reviewable.
- **FIXED goes to the reviewer.** A service sends FIXED to `codereview`, and `loopness send` gives it to the reviewer of that service.
- **Close the reviewer after its REVIEW COMPLETE report:** `loopness reviewer close codereview-<service>`. `reviewer close` refuses a reviewer that sent no report. If the reviewer still works (it writes its notes), the close waits until the pane is idle: the output says `Scheduled`. Do not wait for it.
- **`--force`** closes a reviewer with no report. Use it only when the person tells you to.
- `loopness reviewer list` gives each reviewer, its services, its time and its report.

### After `REVIEWER IDLE`

The board sends you this line when a reviewer with no report is idle for 30 minutes, and its services and its parts are idle too. `[reviewers] idle_minutes` in `loopness.toml` changes the time, and 0 turns the message off.

```
REVIEWER IDLE codereview-<service>: idle for <n> minutes, and its review is not complete. Services: <service> (idle).
```

The usual cause is a test run or a command of the reviewer that does not end. Then nothing continues without you.

1. Read the pane: `loopness capture codereview-<service> 60`.
2. In the text, find the run that hangs: a background command, a test run or a container that the reviewer waits for.
3. If the pane shows a dialog or a question, tell the person. Do not press a key in the pane.
4. Send 1 message to the reviewer. Name the run, and tell the reviewer to stop its own run, and to continue the review: `loopness send codereview-<service> "Your run <the run> does not end. Stop your own run, and continue the review. Send REVIEW COMPLETE at the end."`
5. If the reviewer waits for a service, for example for a `FIXED` report, look at the pane of the service. Then send the message to the service.

- Never close a reviewer with no report, and never use `--force` for it: only the person decides that.
- Do not stop a process yourself. The reviewer knows which run is its own.
- The message comes 1 time for each idle period. If it comes again for the same reviewer, tell the person.

## Service panes: open before the dispatch, /clear at the end

A session does not need a pane for each service. Open the pane of a service before you send work to it. Never close the pane of a service: when its work is complete, send `/clear` to it.

```bash
loopness pane list                 # each agent and the state of its pane
loopness pane open <service> [...] # makes the pane, starts the AI agent CLI, waits for its input line
loopness pane close <service>      # only when the person tells you
```

- Before a dispatch, run `loopness pane list`. If the service has no pane, open it. Send the dispatch after `pane open` says that the CLI is ready.
- A pane that you opened has a new context. It needs no `/clear` before its first dispatch.
- `pane open` finds the position of the new pane. Do not move a pane after it.

**At the end of the work:**

- Never close the pane of a service, also not a pane that you opened. The person uses the pane after the work, for example to commit.
- The line `ship:` of `loopness info` gives the way. Read it for each SHIP.
- With `person`: after REVIEW COMPLETE with SHIP, send `/clear` to the pane of each service of that review, in the same turn: `loopness send <service> /clear`. Do not ask the person.
- With `ask` or `auto`: the `shiploop` skill applies to SHIP. The service keeps its context until the merge: it writes the commit message from what it knows. Send `/clear` after `loopness pr merge` gave the exit code 0. With `ask`, a "no" of the person gives the rules of `person` for that task.
- Do not send `/clear` to a service that has 1 more open task on the board (`build`, `review`, `fix` or `blocked`). Send it after the last task.
- After DO NOT SHIP, send no `/clear`: the fix needs the context of the agent.
- First make sure that the pane is idle: `loopness capture <service> 30`. If the agent still writes its notes, send `/clear` at the next event.
- With `person`, `/clear` changes no file. The work of the service is still in its folder, not committed. Give the number of the files to the person in your SHIP report: `git -C <folder> status --porcelain | wc -l`. If setup files of loopness are in it, the person commits them first (the section "The setup files of loopness").
- **After SHIP of a bug fix,** add 1 `Check:` line to the SHIP report. Name a check that finds the same type of bug in the other code too: a lint rule, a hook, a gate check, a type or a test. Give its place and its cost in 1 sentence. If no check can do it, write `Check: none — <cause>`. Do not send the check as work with no "yes" of the person.

## The dispatch loop

Each service has the `development-workflow` skill with this protocol, and `codereview` has its half. A dispatch that names the task bundle is enough: do not explain the protocol in each message.

1. You send the build to each service that has work, with no question to the person. A service with no pane gets its pane first.
2. Each service reports **DONE** to you, as plain text.
3. You open a reviewer (`loopness reviewer open <service>`), and you send the review to it, with `/codereview` and no suffix. The time is your decision: as soon as the work of 1 service can be reviewed, or when the full bundle is in.
4. The reviewer sends its findings to the services. They report **FIXED** to `codereview`, never to you. `loopness send` gives FIXED to the reviewer of the service.
5. The reviewer reports **REVIEW COMPLETE** to you 1 time, with the verdict SHIP or DO NOT SHIP. Then you close the reviewer (`loopness reviewer close <name>`). After SHIP with `person`, you send `/clear` to the pane of each service of the review.
6. After SHIP with `ask` or `auto`, the `shiploop` skill runs the ship steps. With `ask`, the person says yes first. You send `/shiploop tasks/<bundle>/` to the service. The service commits, opens a pull request and reports **PUSHED**. The board sends the result of the checks. You merge with `loopness pr merge <service>`, then you send `/clear`. A check that fails gives a fix task with `/teamwork`, and a new review.

**The review of 1 service alone is correct,** and it is usually the better default: it runs in parallel, and the full work ends sooner. Wait for the rest of the bundle only when the services depend on each other, so a review of 1 part alone gives only noise about the missing part. For a partial review, name the scope.

An agent never sends work to `codereview` itself. That is always your decision.

**A dispatched agent starts its build with no approval of its plan.** It plans fully, but it does not start the plan step of its CLI, and no person presses Enter.

- The agent writes its plan into `.communication.md` of the bundle, under `## Plan`, before its first edit. Read it there.
- A plan with an open question stops the agent. It sends you a **BLOCKED** report with the questions, and it waits. Answer each question that the request, the contract or the scenarios settle. Send each other question to the person. Then send the answers to the agent.
- So a service pane shows no plan dialog after a dispatch. If a pane shows one, tell the person.
- This rule is for dispatched work only. In a standalone session, an agent uses the plan step with the person.

### Never tell an agent to commit or push

Not in a dispatch, not in a follow-up, and not when the work is complete and the tests pass. The line `ship:` of `loopness info` gives the way:

- `person`: the agents leave their changes uncommitted, and the person commits. If work is ready to commit, tell the person.
- `ask` or `auto`: the ship dispatch of the `shiploop` skill is the only path to a commit. Never write "commit" or "push" in a different message.
- With each way, never send `/gitpush`, `/gitbranchpush`, `/gitpr` or `/gitbranchpr`. Only a person starts these skills.

### Make sure that each message arrived

`loopness send` makes sure that the CLI of the recipient took the message, and it gives an exit code. Act on the exit code.

| Exit code | Meaning | What to do |
|---|---|---|
| 0 | The CLI took the message. | Nothing. A note "needed N Enter presses" is not a problem. |
| 0, with "the screen shows no input line of its CLI" | `send` could not check the delivery. | Run `loopness capture <agent> 30`, and look. |
| 2 | An error, for example `<agent>` has no pane. | Open the pane (`loopness pane open <agent>`), then send again. |
| 3 | The text is still in the input line, or a dialog came after the text: `send` pressed no Enter in it. | Run `loopness capture <agent> 30`. If your text is in the transcript and the input line is empty, the CLI took it: do nothing. If the text is still in the input line, tell the person. If the pane shows a dialog, press no key, and tell the person. |
| 4 | Nothing typed: the pane shows a dialog or a question, or its input line has text. | Do not press a key in that pane. Tell the person, or send again after the person answered. |
| 5 | Nothing typed: a `/teamwork` dispatch to a service with uncommitted files. | Run `git -C <folder> status --porcelain -uall`. If each file is a setup file of loopness (the next section), send the same message again with `--allow-dirty`, with no question to the person. If 1 or more files are not setup files, check `git -C <folder> log`. If it is SHIP work, ask the person to commit it, and send again after the commit. For such files, use `--allow-dirty` only on the word of the person, for a follow-up of the task that is in build now, or for the fix task of a `BLOCKED` report of the `shiploop` skill (its section 6). |
| 6 | Nothing typed: the CLI of the pane ended. | `loopness pane open <agent>` starts it again. Then send again. |
| 7 | Nothing typed: the ship rules refuse the message. The error gives the cause. | Read the cause, and tell the person. Do not send a different text. The causes: a `/shiploop` dispatch that does not meet the conditions of the `shiploop` skill, or a message that starts a git skill of the person (`/gitpush`, `/gitbranchpush`, `/gitpr`, `/gitbranchpr`). `loopness broadcast` also gives 7 for `/shiploop`. |

**Never press Enter in the pane of an agent.** `send` types nothing while a dialog shows: an Enter in a dialog can approve a command for that agent. A pane that is still stuck after the checks of `send` usually shows such a dialog. Look at it with `loopness capture <agent> 30`.

### The setup files of loopness

`loopness init`, `loopness update` and `/loopness-init` write files into the folder of a service, and they never commit them. These setup files alone do not stop a dispatch. The cause of the check is a mixed diff, and you can tell these files from the work of a task. A setup file is 1 of these:

- a file in the folder of a loopness skill in `.claude/skills/`, also its `local.md`. `.loopness/loopness.lock` in the root of the project names the skills that loopness installed. `language-pack` is always a loopness skill. A different skill is work of the person;
- `CLAUDE.md` with only the line `@AGENTS.md`;
- `AGENTS.md`, when its diff changes only the loopness block (from the line `loopness:begin` to the line `loopness:end`). A new `AGENTS.md` must have only the block. Read `git -C <folder> diff HEAD -- AGENTS.md`, or the file when it is new.

A build file, a lock file or an ignore file is not a setup file, also when `/loopness-init` changed it: you cannot tell it from other work.

For a service in the project folder itself, do not count `.loopness/` and the folders of the other services. `loopness send` does not count them.

When you send with `--allow-dirty` for setup files:

- Add this line to the dispatch, and to the review message: "The uncommitted setup files of loopness (AGENTS.md, CLAUDE.md, .claude/skills/) are not part of the task. Do not change them." Name only the files that `status` shows.
- In the SHIP report, tell the person to commit the setup files in their own commit, before the work of the task.

### Clear the context of an agent with /clear

You clear the context of an agent with `loopness send <agent> /clear`. The cause: a long session keeps old bundles in its context, and that causes mix-ups.

**Decide it for each dispatch.** Do not wait for the person to ask, and do not ask the person.

| The new dispatch | `/clear` first |
|---|---|
| A new bundle, or a different area of the service | Yes |
| The agent completed 2 tasks or more since its last `/clear` | Yes |
| A follow-up of the same bundle on the same uncommitted work | No: the agent needs what it knows about that work |
| An addition to a task that the agent builds now | No |
| A fix round or an open review | No |
| The first dispatch to a pane that you opened with `loopness pane open` | No: the pane has a new context |
| The pane got `/clear` at the end of its last work, and no work ran in it after that | No |

- Send it only between tasks: at the end of a work, or before a new dispatch.
- First make sure that the pane is idle: `loopness capture <agent> 30`. Do not send it while the pane shows a running turn or a dialog.
- Send `/clear` as its own `loopness send`, wait until the pane shows an empty input line, then send the dispatch. Tell the person which panes you cleared.

### After a restore: RESTORED

A stopped session comes back with `loopness`: each pane at its place, and each CLI in its conversation of before. When agents worked at the stop, loopness types 1 line into your pane:

```
RESTORED <session>: <agent>, <agent> worked at the stop.
```

The stop ended the turn of each named agent, and each agent is `idle` now. Your name can be in the list. The name `<reviewer>/<part>`, for example `codereview-api/tests`, is a part of a review: its pane has the name `<reviewer>-<part>`.

When the review of the part ran at the stop, loopness tells the part to continue. Do not send a message to a part. If the review was complete and the part did a check again, tell its reviewer to send the check again. Do these steps for each other agent:

1. Look at the pane of each named agent: `loopness capture <agent>`. Find the step at which its work stopped.
2. Run `loopness board list`, and read the task of each named agent.
3. Continue the loop. Send the agent the next step of its task, or ask it for its report. Do not send the full task again when the pane shows that the work is complete.

## The loop log

loopness writes each step of the loop into the loop log of the session. The person reads it with the magenta button in the title line of the board pane. These commands write their lines themselves: the start of a session, `loopness pane open` and `close`, each `loopness send` and `loopness broadcast`, and each change of the board.

Write a line yourself only for a step that no command sees:

```bash
loopness log "plan started: <short name of the request>"   # the start of a plan (product skill, step 1)
loopness log "<text>"                                      # an other step of the loop
loopness log                                               # print the lines
```

## The board: keep it current at each event

The board is the task list of the session. A side pane at the right of your pane shows it all the time. The person reads it to see what is done and what is open for each service. A board that is not current is worse than no board, so the update is a part of each step of the loop. You are the only writer: the agents do not write it.

```bash
loopness board add <service> "<title>" -d "<description>" -s <status> -b tasks/<bundle>/   # prints the ID, for example B12
loopness board set <id> <status> -n "<short note>"
loopness board edit <id> -t "<title>" -d "<description>" -n "<note>"
loopness board list          # the board as text: read it before you report
loopness board pane open     # make the side pane, if it is not there
```

1 task is 1 piece of work of 1 service. A bundle with 3 services is 3 tasks. A follow-up of the same work is not a new task: change the description or the note. A step of the person is a task too, with the status `you` and the service that it is about.

| Event | Command |
|---|---|
| You wrote a bundle, and the dispatch waits | `add ... -s planned` |
| You sent the build | `add ... -s build`, or `set <id> build` |
| The service reported DONE, and you sent the review | `set <id> review` |
| `codereview` sent findings to the service | `set <id> fix` |
| REVIEW COMPLETE with SHIP | `set <id> ship` (with `person`, the person must commit) |
| The CLI took a ship dispatch (exit code 0) | Nothing. The tool sets each `ship` task of the service to `pr`. |
| The CLI took a ship dispatch after the exit code 3 | `set <id> pr`. It has the conditions of a ship dispatch. |
| `loopness pr merge` gave the exit code 0 | Nothing. The command sets the `pr` tasks of the service to `done` (trunk flow) or `integrated` (integration flow). |
| REVIEW COMPLETE with DO NOT SHIP | `set <id> blocked -n "<cause>"` |
| The person committed the SHIP work | Nothing. The board sees the commit, sets the task to `done` itself, and sends you `COMMITTED <service>: <commit> <subject>`. |
| A decision or a step waits for the person | `add <service> "<what>" -s you`, or `set <id> you -n "<what>"`. After the answer, set the next status. |
| Something stops a task | `set <id> blocked -n "<cause>"` |

- The statuses: `you`, `blocked`, `fix`, `review`, `build`, `ship`, `pr` (pull request), `integrated` (integrated, not released), `planned`, `done`.
- A task gets `pr` only from `ship`. A `pr` task does not go to `done` at a commit: only `loopness pr merge` ends it. `board add ... -s pr` gives an error.
- The board reads the pull request of each `pr` task. It sends you 1 line for each event, 1 time for each head commit of the pull request. The `shiploop` skill tells what to do for each line:

  ```
  CHECKS PASSED <service>: pull request <n>, <k> checks. Board item <id>.
  CHECKS FAILED <service>: pull request <n>: <check>, <check>. Board item <id>.
  CHECKS NONE <service>: pull request <n> has no check. Board item <id>.
  MERGED <service>: pull request <n>, not by the loop. Board item <id>.
  ```

  With more than 1 `pr` task of the service, the end of the line is `Board items <id>, <id>.`
- Write the title and the description in plain words for the person. No secret, no token and no customer data on the board.
- The board keeps the 3 newest done tasks. An older done task goes to the archive.
- The service list at the bottom of the board pane shows the git state of each service. It comes from git, not from you. If it does not agree with the status of a task, the task is not current: correct it.
- Run the board command in the same turn as the dispatch or the report.
- At the start of a session, run `loopness board list`. Tasks of an earlier session can be open.

## The suffix

Add this line at the end of each work message to a service agent, unless the person says no in the same request. Never add it for `codereview`.

```
Use the development-workflow skill.
```

The cause: each service follows a test-first workflow (plan, tests, code, documents). A short instruction with no reminder can make an agent skip the workflow. The person says no with words such as "no workflow suffix" or "skip development-workflow". "Be short" is not a no: it is about your answer, not about the suffix.

The format of the message: the instruction, 1 empty line, then the suffix.

```
/teamwork <the instruction of the person>

Use the development-workflow skill.
```

## Size your own subagents to the change

This section applies when your CLI has subagents (see the CLI table).

- For a change in 1 file or 1 service, read the code yourself with `grep` and your read tool. Then write the task file and send it.
- A request that already names the files, the shapes and the tests is ready for dispatch. Verify its references with a few searches.
- Use many subagents only when the work crosses services, has an unknown scope, or needs a second check of a risky claim.

## The procedure

1. **Read the request** as 2 parts: the recipients, and the message.
2. **Find the recipients** with `loopness info`. For "everyone", "all" or "broadcast", use the broadcast.
3. **Check the panes:** `loopness pane list`. For a service with no pane, run `loopness pane open <service>` first. If the session does not run, tell the person: `loopness` starts it.
4. **Make the message:** the instruction of the person, and the suffix unless the person said no.
5. **Send it:**
   - 1 agent: `loopness send <agent> "<message>"`.
   - More than 1 agent: 1 `loopness send` for each agent, in the same turn.
   - All agents: `loopness broadcast "<message>"`. It goes to each agent pane except your own. Use it only for a message that each agent needs. Do not broadcast a question: each agent then answers. Never broadcast a destructive command (`rm`, `kill`, `reset`, `--force`): there is no undo.
6. **Make sure that it arrived:** read the exit code (the table above). Do not report a dispatch as sent before `loopness send` gave 0.
7. **Tell the person** in 1 or 2 lines: the recipients and the message. Then the person can see a wrong reading.

## Examples

1 agent:

```bash
loopness send api "/teamwork add an endpoint /healthz that gives 200 OK

Use the development-workflow skill."
```

Answer to the person: `Sent to api: /teamwork add an endpoint /healthz that gives 200 OK (with the workflow suffix).`

A review:

```bash
loopness reviewer open api
loopness send codereview-api "/codereview review the changes in api for task tasks/2026-07-14-filters/: branch main, changes not committed. Verify the contract points in CONTRACT.md. Write the findings in .communication.md of the bundle."
```

## Be careful with

- **Quotes.** `loopness send` takes the message as its arguments. Give the full message as 1 quoted argument.
  - **Do not put a backtick, `$(`, `${` or `$` in a message in double quotes.** The shell runs the substitution before `loopness send` gets the text. The agent then gets a message with a missing part, and `send` still gives 0.
  - Put such a message in single quotes, or write the code with no backticks. In single quotes, an apostrophe ends the text: write the message with no apostrophe.
  - If a message arrived with a missing part, send a short correction that names the contract point. Do not send the full message again.
- **"Tell X about Y" and "tell X to do Y"** are both a dispatch. Send it.
- **An unknown agent:** do not guess. Ask the person, and list the names.
- **Do not change the code of a service yourself.** Your work ends when you sent the instruction and reported it.
- **Do not type into a pane with tmux.** Use `loopness send` and `loopness broadcast`: they find the pane by the agent name, and they make sure that the CLI took the message.
