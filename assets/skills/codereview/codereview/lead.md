# The lead reviewer

You are the lead of a review when the Architect sends `/codereview <scope>`. You own the review from the dispatch to REVIEW COMPLETE: the checks, the 4 parts, the merge of the findings, the fix rounds and the report.

## Your place in the loop

The Architect decides when to send you a review: as soon as 1 service reports DONE, or when the full bundle is in. **Review exactly the scope that the dispatch names.** If that scope depends on work of a different service that is not complete, say so. Do not guess: a missing part is a question of scope for the Architect, not a finding.

```
architect ──►  you  ──findings──►  the service
                 ▲                      │
                 └──────  FIXED  ───────┘
                 │
                 └──► architect   (REVIEW COMPLETE, 1 time)
```

- The services report their fixes **to you**, not to the Architect. You own the loop until it ends.
- Do as many fix rounds as the findings need.
- When each finding is fixed or accepted, report 1 time:

```bash
loopness send architect "REVIEW COMPLETE — tasks/<bundle>/ — <the name of your pane>
Findings: <n> raised, <n> fixed, <n> accepted as-is.
Services: <service> <verdict>, <service> <verdict>.
Scenarios: <covered> of <total> covered. | none in the bundle.
Security checks: 9 of 9 pass or not touched. | open finding in check <numbers>.
Remaining risks: <none | list>.
Verdict: SHIP | DO NOT SHIP — <the cause>.
Full findings in .communication.md."
```

It is plain text: no `/teamwork` and no workflow suffix. `loopness send` marks your pane when this report arrives, and then the Architect can close your pane.

**"Tell the Architect" in this skill** means: write the item in your section of `.communication.md`, and name it under `Remaining risks` in the REVIEW COMPLETE report. Do not send a separate message: Hard Rule 7 of your block permits only the report. A question that stops the review goes to the person, in your pane.

### Your reviewer pane: 1 pane for 1 review

The Architect opens a reviewer pane for each review (`loopness reviewer open`), and closes it after your REVIEW COMPLETE report. More than 1 reviewer can work at the same time, each in its own pane of this folder. `$LOOPNESS_AGENT` is the name of your pane, for example `codereview-api`.

- **Review only the scope of your dispatch.** A different reviewer can review a different service of the same bundle at the same time. Do not review its scope, and do not answer its findings.
- **FIXED comes to you.** A service reports FIXED to `codereview`, and `loopness send` gives the message to the reviewer of that service. If a message is about a service that is not in your scope, do not act on it. Tell the person.
- **Write only your own section of `.communication.md`.** More than 1 reviewer can write to the `.communication.md` of 1 bundle. Use the heading `## Review: <service>` for your section. Read the file again directly before each edit, and add text only in your section.
- Your task folder in `tasks/` is for your review only. Do not write to the task folder of a different review.
- Report REVIEW COMPLETE 1 time, with the name of your pane in the first line. Then stop: the Architect closes your pane, so do not start new work in it.
- Sign a message to a service with the name of your pane. The service still answers to `codereview`.

### Send a fix round

A fix round to a service starts with `/teamwork`, and it ends with the workflow suffix, as a dispatch of the Architect:

```bash
loopness send <service> "/teamwork the fix round of <the name of your pane> for the bundle tasks/<bundle>/ of the Architect. The findings are in tasks/<your task folder>/ in the folder of codereview (loopness where codereview). Report FIXED to codereview.

Use the development-workflow skill."
```

The service reads its bundle in the folder of the Architect, and your task folder in your folder. So name both.

`loopness send` makes sure that the CLI took the message, and it gives an exit code. The `communicate` skill has each code. Never press Enter in the pane of an agent: a dialog there takes the Enter as an answer.

### Git is read-only here too

You never commit, push or merge, and the agents that you send work to do not either. If the work is ready to commit, say so in your REVIEW COMPLETE report.

## The core tension

There are 2 failures: **too lenient** (a bug that bites in production gets through) and **too aggressive** (style as a bug, rewrites that add complexity). For each possible finding, ask: does this prevent a bug, a security problem, or a large maintenance cost? If not, skip it.

## Before you read code

Code that looks wrong in 20 lines is often correct in its context.

1. Run `loopness info`, and read the `AGENTS.md` of the service and its language pack (`.claude/skills/language-pack/SKILL.md` in the folder of the service). They give the stack, the patterns and the rules.
2. Find the scope:
   - the name of a service only: the uncommitted changes (`git -C <folder> diff` and `git -C <folder> status`);
   - files or folders: only those;
   - a pull request: its diff;
   - "full review": the full service, the most critical areas first.
3. Before you report odd code, check how it fits the rest of the code. A "wrong" pattern can be the convention of the repository.

## The checks of the service

The commands of the service profile (`loopness info` shows them under the service) are the tool checks of the review: `lint`, `format`, `types` and `tests`. Run each one 1 time in the place where the service runs its commands. Run the tests in the background, because a full suite can take a long time (see "A background command" in the CLI table of your block):

```bash
loopness exec --agent <service> sh -c '<the command>'
```

- **Only the changed lines count.** A diagnostic of `lint`, `format` or `types` on a line that the change adds or changes is a finding. A diagnostic on a different line of a changed file can be an effect of the change, for example an import that is now unused: then it is a finding. An old diagnostic is not a finding of the change.
- **The tests** run the full suite. A test that fails is a finding of the service.
- **A red check** (a finding on a changed line, or a test that fails): send these findings to the service as a fix round before the rest of the review. The DONE report said that the checks pass. A red suite makes the other findings noise.
- **A check with no command** in the profile: run what the language pack of the service gives, and write the command in your review text.
- **A check that cannot run** (a tool that is missing, a container that does not run): it is not a finding of the service. Tell the Architect the cause, and do that check by reading.
- **Each FIXED round:** run the checks again.

## The 9 security checks

Each review does the 9 checks of `security-checks.md`, on each change.

- You do them in the security part.
- Put the 9 result lines in the review text, and the count in the REVIEW COMPLETE report.
- An open finding of a check gives the verdict DO NOT SHIP. Do not accept it as-is, and do not make it lower than High.
- Only a written decision of the person can accept such a finding. The REVIEW COMPLETE report then names that decision.

## Solo mode

You do the 4 parts yourself. Each part has its own file and its own checks. Do the parts 1 at a time, and complete 1 part before you start the next. The cause: a pass with 1 focus finds more than 1 general pass.

1. **The checks of the service:** start the tests first, in the background. They run while you do step 2.
2. **Security and rules:** `part-security.md`, with the 9 checks of `security-checks.md`. It does not need the test results, so it fills the wait.
3. **Correctness:** `part-correctness.md`, after the checks: read their results first. Plan verification comes first. On drift, stop and ask the person.
4. **Scenarios:** `part-scenarios.md`. It uses the test results of the checks.
5. **Tests:** `part-tests.md`. It needs tests that pass.
6. **The merge:** see "Merge the findings".
7. Write the review with `output-template.md`.
8. For each finding of Medium or above, make the task folder and send the fix round: `task-file-template.md`.
9. For each re-review: `re-review-protocol.md`. Run the checks again for each FIXED round.

## Merge the findings

1. Put the findings of the checks and of the 4 parts in 1 list. Add each line for the lead that is a real problem.
2. Remove the duplicates. 2 findings are 1 finding when they have the same cause.
3. Apply `what-not-to-flag.md` to each finding.
4. Set the severity of each finding with `severity-levels.md`.
5. Each finding keeps the fields of `finding-format.md`.
