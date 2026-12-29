---
name: teamwork
description: Take work from the Architect of the loopness session. Use it when a message starts with /teamwork, when it names a task bundle in the tasks folder of the Architect, or when the person says "teamwork", "check for tasks" or "follow the orders of the Architect". A /teamwork message starts a dispatched session, and the development-workflow skill gives its git and report rules.
---

# teamwork: work from the Architect

You are the agent of a service. The Architect (the agent `architect`) sends you work with `/teamwork`. `loopness info` gives the services of the project, their folders and the commands of their checks.

**A `/teamwork` message always starts a dispatched session.** The rules of `development-workflow` for a dispatched session apply to all of the session.

## Step 0: load development-workflow first

Load the `development-workflow` skill before you do other work in this skill: before you read the bundle, before the plan, and before you change code. Do not use the workflow from memory: load it each time.

If `development-workflow` is not available, stop, and tell the person.

## Step 1: find the task bundle

The dispatch names a task bundle: `tasks/<yyyy-mm-dd-name>/` in the folder of the Architect. `loopness where architect` gives that folder. Read these files of the bundle:

- `CONTRACT.md`, if it exists. It is the locked specification. It wins over each other file, also over your task file.
- `scenarios.md`, if it exists. It gives the behavior in Given / When / Then form.
- `.communication.md`: the log of the bundle.
- Your task file. Its name has the name of your service, for example `api.md`.

If the dispatch names no bundle, ask the Architect. Do not guess:

```bash
loopness send architect "[<your agent name>] Which task bundle is this work in?"
```

## Step 2: plan

Make the plan from the task file, the contract and the scenarios, with each part that `development-workflow` gives. Start each test case of the plan with its scenario ID.

No person approves the plan of a dispatched session. Write the plan in `.communication.md` of the bundle under `## Plan`, then start the build at once. A plan with an open question stops the build: report BLOCKED. The section "Plan, then build" of `development-workflow` has the rules.

## Step 3: build

Build as `development-workflow` says: the tests first, then the code, then the documents. Then run the checks of your service.

Do not change a different service. If the work needs a change in a different service, for example a new endpoint, write it as a contract deviation in your report.

## Step 4: report

Write `.communication.md` of the bundle first. Then send the report with `loopness send`:

- Send **DONE** to `architect` for the build.
- `codereview` reviews your code, not the Architect. The Architect decides when the review starts. Then `codereview` sends you its findings.
- Send **FIXED** to `codereview` for a fix round. Never send it to the Architect: `codereview` sends 1 REVIEW COMPLETE report for all the rounds.
- **Never send work to `codereview` yourself.** If you think that the review can start, write it in your report.

`development-workflow` has the formats of the reports. The `communicate` skill has `loopness send` and its exit codes.

## When a check goes red

A test fails, the type check fails, the build breaks, or an error shows. Then:

1. **Stop the changes of the code.** Do not try quick fixes. Do not change code with the hope that the error goes away.
2. **Find the root cause.** Read the error output and the code.
3. **Plan the fix.** In a dispatched session, write the fix in the plan of `.communication.md`, then do it. If the fix changes the contract or a scenario, report BLOCKED and wait. In a standalone session, use the plan step with the person (see the CLI table).
4. **Do the fix**, and run the checks again.

A quick fix with no plan frequently causes more problems, and it costs more time.
