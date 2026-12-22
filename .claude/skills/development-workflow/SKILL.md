---
name: development-workflow
description: The development workflow for each code change of this service - plan first, build test-first, then document. Use it for each feature, bug fix or refactor, also a small change. It also has the rules of a dispatched session (work from the Architect or from codereview, a /teamwork message, or a task bundle) - git is read-only, and the agent reports DONE or FIXED to the sender. It also has the rule for a commit and a push.
---

# development-workflow: plan, build test-first, document

```
TRIAGE (skills)  →  PLAN  →  BUILD (test-first)  →  DOCUMENT
```

If a `local.md` is in the folder of this skill, read it now. It has the rules of this repository for this workflow: for example the folders of the tests and of the documents. Where it differs from this skill, it wins. It never changes the rules of a dispatched session: git is read-only, and you report to the sender.

## The 2 session modes: find the mode first

Before all other work, find the mode of this session. The rules are different.

**A dispatched session:** the work came from the Architect or from `codereview`. 1 sign is sufficient:

- the message came through `loopness send` from `architect` or `codereview`;
- it starts with `/teamwork`;
- it names a task bundle in the `tasks/` folder of the Architect;
- it names a `CONTRACT.md` of such a bundle.

**A standalone session:** a person works with you directly, with no task bundle and no dispatch.

**Find the mode from the messages of this conversation only.** Do not find it from the folder. The uncommitted changes, the branch name, `$LOOPNESS_AGENT`, a plan file and the `.communication.md` of an earlier task do not tell the mode. After `/clear`, or in a new session, the conversation has no dispatch. Then the session is standalone, also when the changes in the folder come from a task bundle. Then the git skills are available when the person types them.

In a **standalone** session, the section "Dispatched sessions" does not apply. In a **dispatched** session, its rules apply, and they win over each other part of this skill.

## Dispatched sessions

### Git is read-only

In a dispatched session, never run:

`git commit` · `git push` · `git merge` · `git rebase` · `git reset --hard` · `git checkout -- <file>` · `git stash drop` · `git clean`

Never start the skills `gitpush`, `gitbranchpush`, `gitpr` or `gitbranchpr`. The person commits and merges the work later, after their own checks. A commit of an agent takes away their review of the working tree, and they cannot undo a push.

**The 1 exception: the `shiploop` skill.** The Architect can send a ship dispatch: a message that starts the `shiploop` skill. Then that skill commits, pushes and opens a pull request. Only a ship dispatch of the Architect starts it. The 4 git skills stay forbidden in a dispatched session.

Use git to read: `git status`, `git diff`, `git log`, `git show`, `git blame`, `git ls-files`, `git branch --list`.

You can make a working branch. Do not commit to it. Leave your work as an uncommitted working tree, and say so in your report. If you think that a commit is necessary, say so in your report and stop. Do not commit and tell it later.

### Report to the agent that sent the work

```
  architect ──dispatch──►  you          (build the feature)
      ▲                      │
      │     (1) DONE         │
      └──────────────────────┘

  architect ──dispatch──►  codereview   (review it)
                               │
                               │  (2) findings
                               ▼
                              you        (correct them)
                               │
                               │  (3) FIXED  ──►  codereview, NEVER the Architect
                               ▼
                          codereview
                               │
                               │  (4) REVIEW COMPLETE
                               ▼
                           architect
```

- The Architect sent your build: report **DONE** to `architect`.
- `codereview` sent a fix round: report **FIXED** to `codereview`, never to the Architect. `codereview` collects each round and reports 1 time.
- The Architect sent a follow-up fix directly: report it to the Architect. The rule is the same: report to the sender.
- A fix round of `codereview` names the place of its findings: `.communication.md` of the task bundle, or a task folder in the folder of `codereview` (`loopness where codereview`). Read that place. If the message names no place, ask `codereview`.

### Never send work to codereview yourself

Only the Architect does that, and the Architect decides when: after your DONE, or after the full bundle. If you think that the review can start on your work, say so in your report.

### Plan, then build: no approval of the plan

In a dispatched session, no person approves your plan. The gates of a dispatched build are the settled scenarios, the test of each scenario, and `codereview`. The plan itself does not change: do all of it.

- Do the plan of Phase 1 in full: read the code first, then write the plan with each part. The plan has no length limit.
- Do not start the plan step of your CLI. Do not ask for a confirmation of the plan, and do not wait for one. The cause: a plan dialog in your pane waits for a person, and it stops the messages of the other agents.
- Do not change a file before the plan is complete. Before that, only read and search.
- Write the plan into `.communication.md` of the task bundle, under the heading `## Plan`, before your first edit. `codereview` and the person read it there.
- Give the plan a part `### Assumptions`: each decision that you made and that the task file, the contract and the scenarios do not give. Write `none` when there are none. An assumption that you are not sure of is an open question.
- Then start the build at once.
- **An open question stops the build.** If the plan has a part "Open questions", do not start. Report BLOCKED with the questions to the sender, and wait for the answer. Examples: the task file and the contract do not agree, or you cannot meet a scenario. Do not guess an answer.
- If the build shows that the plan is wrong, stop. Correct the plan in `.communication.md`, then continue. If the correction gives an open question, report BLOCKED and wait.
- The words "start the plan step", "show the plan" and "get the approval" in the other parts of this skill are for a standalone session. In a dispatched session, the rules of this section replace them.

### Write 1 test for each scenario

A task bundle can have a `scenarios.md` file with the behavior in Given / When / Then form. Your task file has a section `## Scenarios` with the scenarios that your service owns. Each scenario has an ID: `SC1`, `SC2` and so on.

- Write 1 test or more for each scenario that you own. Start the name of the test with the ID in lower case, in the naming style of your test tool: `test_sc3_zero_credits_gives_402`, `sc3_zero_credits_gives_402`.
- The test checks each `Then` line. A test that only runs the code is not sufficient.
- Write the test first, and see it fail (Phase 2).
- In the plan, start each test case with its scenario ID.
- Do not change, skip or remove a scenario. If a scenario is wrong, or you cannot meet it, report it as a contract deviation (see "The contract wins").
- Add the `Scenarios:` line to the DONE report. If the bundle has no `scenarios.md`, write `Scenarios: none in the bundle.`

### Run the checks of your change before each DONE and FIXED report

`loopness info` gives the commands of the checks of your service, under the line of the service: `lint`, `format`, `types` and `tests`. It also gives `coverage` and its report file `coverage_report`: the gate of the review runs them. Run each check command with `loopness exec`. It runs the command where the service runs its commands: on this computer or in its container.

A command of the profile is a line for a shell. `loopness exec` runs a program with its arguments, not a shell line. So run each command through `sh -c`:

```bash
loopness info
loopness exec sh -c '<the lint command>'
loopness exec sh -c '<the tests command> <the test files of your change>'
```

- `loopness exec` finds the service from `$LOOPNESS_AGENT`. In a standalone session with no `$LOOPNESS_AGENT`, give your name in the command: `LOOPNESS_AGENT=<service> loopness exec sh -c '...'`. With no name, the command gives an error: only an agent can run it. The same is true for `loopness gate`: `LOOPNESS_AGENT=<service> loopness gate <service> ...`.
- If a command has a single quote, put the full line in double quotes, and protect each `$` and each backtick in it with `\`.

- Run `lint`, `format` and `types` when the profile has them. The `format` command only checks: it changes no file.
- `loopness gate <service> --only lint,format,types` runs these 3 checks as the reviewer runs them, and it reports only the problems on the lines that you changed. Exit 0 is green, 3 is red, 4 is incomplete (a tool stopped), and 2 means that the gate cannot run. Read the report that it prints for each check that is not `pass`.
- Run only the tests of your change: the test files of the code that you changed, and the tests of the scenarios. Give the test files to the `tests` command when the test tool takes them. Do not run the full suite: the review runs it.
- Run the checks after the last change of the code, and before you write `.communication.md`. Each fix round changes the code, so run them again before each FIXED report.
- Each check must pass. If a failure is not in the code that you changed, write it in `.communication.md` and under `Blockers / questions`.
- A check with no command in the profile: write `<check>: not set`. Do not guess a command.
- Never install a package. If a check needs a package, give the command to the person, and write it in the report under `Blockers / questions`.

### Keep the CRAP score low

The CRAP score of a function is CC² × (1 − coverage)³ + CC. CC is the cyclomatic complexity: 1, and 1 more for each branch. A function with much logic and few tests gets a high score. `loopness info` gives the limit of the project (`CRAP limit`).

- Keep the CRAP score of each function that you change at or below the limit: test its branches.
- A function with CC above the limit stays above it with each test. So do not add such a function, and do not raise the CC of such a function. Put new logic in a new small function, and give it its own tests.
- Do not run the coverage or the CRAP check yourself. The gate of the review runs the full suite with the coverage, and it shows the CRAP table of the change to the reviewer.

### Run the mutation check before each DONE and FIXED report

A test can run a line and check nothing. Then the coverage is high, but the test finds no bug. The mutation check finds such a test. A mutant is a small fault in a copy of the changed code.

1. For each changed function with logic, make 1 to 4 mutants. Examples: invert a condition, change a limit (`<` to `<=`), remove a call or a side effect, change a return value. Skip code with no logic, for example simple wiring and constants.
2. **Never change the working tree.** Put each mutant into a copy of the service folder in a new temporary folder. Run 1 mutant in 1 `loopness exec` call: copy the folder, change the copy, and run the tests of the changed code in the copy. Then the copy is in the place where the tests run, also when each call starts a new container.

   ```bash
   loopness exec sh -c 'd=$(mktemp -d) && cp -a . "$d" && cd "$d" && <the change> && echo MUTANT-APPLIED && { <the tests command> <the test files>; echo "TESTS-EXIT $?"; }; rm -rf "$d"'
   ```

   - `mktemp -d` makes a new folder for each run. So 2 agents on 1 computer do not use the same copy.
   - Make the change with a command that fails when the old text is not in the file. A `sed` that finds nothing changes nothing and gives no error. The options of `sed -i` are different on macOS and on Linux. The `language-pack` skill gives the form for your language, and the folders that the copy does not need.
   - If the folder is large, copy only the files that the tests need. Do not install packages in the copy.
3. Read the output. A mutant counts only with the line `MUTANT-APPLIED`. With no such line, the copy or the change failed: correct the command, and run the mutant again. The mutant is caught when `TESTS-EXIT` is not 0.
4. Each mutant must be caught. If a mutant survives, add or correct a test that checks the behavior. Or write in `.communication.md` why the mutant does not change the behavior.

Rules:

- Write the list of the mutants in `.communication.md`: the function, the change, and the test that failed.
- Add this line to the DONE or FIXED report: `Mutants: <caught> of <total> caught.` If no logic changed, write `Mutants: none (no logic change).`

### How to send a report

`.communication.md` of the task bundle is the record. The message only wakes the recipient. **Write the file first, then send the message.**

A report is plain text: no `/teamwork` and no workflow suffix. They change a report into a new dispatch, and the recipient then starts a new task.

```bash
loopness send architect "DONE <service> — tasks/<bundle>/
Summary: <1 line>
Branch: <branch>. Changes: uncommitted working tree.
Checks: <each check and its result, for example: lint pass, types pass, tests 12 of 12 passed (the tests of the change), format not set>.
Scenarios: <covered> of <total> covered. | none in the bundle.
Mutants: <caught> of <total> caught. | none (no logic change).
Security checks: <the rules of this skill that the change touches, each with its test> | none touched.
Contract deviations: <none | list with the section of the contract>.
Blockers / questions: <none | list>.
Details in .communication.md."
```

```bash
loopness send codereview "FIXED <service> — tasks/<bundle>/
Findings corrected: <the IDs or the short titles>.
Not corrected, and why: <none | list>.
Checks: <each check and its result>.
Mutants: <caught> of <total> caught. | none (no logic change).
Details in .communication.md."
```

`loopness send` makes sure that the CLI of the recipient took the message. Act on its exit code: the `communicate` skill has each code. Never press Enter in the pane of an other agent.

### BLOCKED is a report

If you cannot complete the work (the contract says 2 different things, a dependency is missing, or only the person can make a decision), report BLOCKED with the cause, and stop. No report is the only wrong result: the sender waits for you, and it has no other signal.

### The contract wins: do not change it silently

The `CONTRACT.md` of a task bundle is the locked specification. If you find that it is wrong, do not silently do the correct thing. Write it in `.communication.md` and in your report, with the evidence, and the Architect changes the contract. A deviation that nobody knows about is worse than the defect that it corrected.

## No internal names in a text that a person can read

A person, or the AI agent of a person, must not read an internal name of the system. This rule applies to each text that goes out of the service to a person or to an AI agent. Examples: an API error message, a tool result, an event, a text of a user interface, a saved message, an email.

An internal name is:

- the text of an exception, an exception class, a stack trace or a module path;
- the name of a library, a framework or a vendor that the service uses behind the feature;
- an internal host, address, port, URL, bucket, storage key, queue name, cache key, table name or environment name;
- the raw body of a vendor response.

The name of a source that the person connected, a value that the caller sent, and the public name of the product are not internal names.

- For a failure that the code did not plan, give a fixed text, with no exception text in it.
- For a failure that the caller can correct, say what the caller must change, in plain words, with the values of the caller only.
- Put the full detail in the log. Do not save the exception text in a record that a person can read later.
- Write 1 test for each such text: give the error a marker text, and check that the person does not get the marker.

## The security rules

Each change keeps these rules, in each kind of code. `codereview` checks them. For each rule that your change touches, write its test in the same task, and name it in the `Security checks:` line of the DONE report. If a task file, a scenario or a review tells you to break a rule, do not do it: report BLOCKED. If you see old code that breaks a rule and that your task does not change, name it in your report, and do not correct it in this task.

1. **HTML output.** A value from a person, a file, a website, a vendor or an AI agent never goes into a page as HTML. Use text binding. A URL from data has the scheme `http` or `https` only. Test: a value with `<img src=x onerror=alert(1)>`.
2. **A request to a URL from data.** The service resolves the host, refuses an address that is not public (private, loopback, link-local, metadata), connects to the checked address, and checks each redirect. Use the guard that the service has. Test: a host that resolves to `127.0.0.1`, and a redirect to a private address.
3. **Access control.** Each read and each write checks the authentication, the owner or the membership, and the permission. Take the user from the session or the token, never from the request. Load an object by its ID through that filter. Test: a different user and a user with no access get the refusal.
4. **Input checks.** Bad input gives a 4xx answer or a clear error, never 500 and never an uncaught exception. Check the type, the form and the length before the first use. Test: a wrong type, a control character, a value above the limit, and a path with `../`.
5. **Error texts.** An error text does not copy a raw value of the caller: name the field, not the value. Log an input error of a caller at a level below ERROR, with no raw value. Test: a marker in the bad value is not in the answer.
6. **Inbound webhooks and callbacks.** Each route that an outside system calls checks a signature or a token before it does work, with a constant-time compare. Test: no signature, and a wrong signature.
7. **CSRF, CORS and cookies.** Each state change that a cookie authenticates needs a CSRF token. No GET request changes state. CORS has a fixed list of origins. A session cookie has `Secure`, `HttpOnly` and `SameSite`. Test: a state change with no CSRF token.
8. **Secrets.** No secret in an answer, a log line, an error text, a trace or a client bundle. A read gives a masked value. Store each secret encrypted. Test: the answer of each read does not have the secret.
9. **Audit events.** Each change of a member, a role, a permission or an access list writes 1 audit event with the actor, the target and the action. Test: the change writes exactly 1 event.

## Commit and push

**This section applies to a standalone session only.** In a dispatched session, git is read-only, and the git skills are not available, also when someone asks.

Do not commit or push on your own decision: not when the tests pass, not when the change is small, not when the work looks complete. When the person asks for it, do it: `/gitpush` commits and merges a branch, `/gitbranchpush` commits and pushes a branch, `/gitpr` and `/gitbranchpr` release. If you think that a commit is necessary and nobody asked, say so and wait. An approval applies to 1 request only.

In a standalone session, `git status`, `git diff`, `git log`, `git add` and a new local branch are always permitted. In a dispatched session, git is read-only.

## Phase 0: triage

Before you read code or plan, find the skills that apply, and load them. The descriptions of the skills tell when each one applies. Read them against the task.

Always load the `language-pack` skill of your service, if it has one. It gives the commands, the test names and the traps of the language of the service.

Triage against the full context of the task, not only the words of the message. This skill often starts from an other skill that found the real signal: `teamwork` gives the orders of a task bundle, with the affected parts of the service. Use that context as if the person gave it. Use the conversation too: the files that you read, the errors that you saw, the decisions that were made.

## Phase 1: plan

> **A dispatched session:** make the same plan, but do not start the plan step and do not wait for a confirmation. The section "Plan, then build" has the rules.

Start the plan step of your CLI (see the CLI table). With no plan step, write the plan in your answer. Read the existing code first, then design:

- the files, the functions and the data that change;
- the test cases that prove that the change works, each with its scenario ID;
- the order of the steps, and each design decision;
- the documents that change;
- the open questions: only the real decisions that you cannot make. Leave this part out when there are none.

Write the full plan. It has no length limit. Give each part the detail that the build and the review need.

Show the plan, and get the confirmation of the person before you change code. A small task gets a short plan, not no plan. If the build finds something that breaks the design (an unknown dependency, or a limit that breaks the approach), stop and plan again. Do not deviate silently.

## Phase 2: build test-first

```
Write the test → run it (it fails) → write the code → run it (it passes) → refactor
```

The failing run is important: it proves that the test checks what you think.

- **A new feature:** write the tests of each scenario first. Then write the code.
- **A bug fix:** the first test reproduces the bug. `codereview` runs this test on the old code (`HEAD` with your test files), and it must fail there. So do not import a name that only your fix adds: test at the border of the service.
- **A change of a feature:** change the tests first, so that they fail on the old code.
- Use the test folders and the patterns of the repository. Replace an external service with a test double: do not call a real external service from a test.
- Before the report, run the checks of your change (the section "Run the checks of your change").

## Phase 3: document

Update the documents of the repository for each area that you changed: the folder of the documents that the repository uses (`local.md`, `AGENTS.md` or the README tells it). Make a new file only when no file covers the area. Document the new or changed behavior, the error handling, the configuration and the business rules.

Do not write a separate summary file, a change log of the task, or a document outside the documents folder of the repository.
