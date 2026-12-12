# The task files: from findings to fix rounds

## After a review with findings

After a review with findings of Medium or above:

1. **Your task folder** is `tasks/YYYY-MM-DD-<service>-<topic>/` of your folder: `loopness review start` made it. Hard Rule 2 of your block: never write in the folder of a reviewed service.
2. **Write 1 task file for each service** that must correct a finding, with the exact fixes (format below).
3. **Write the review** into `review.md` of your task folder, with `output-template.md`. Then write its summary and the path of `review.md` in your section of `.communication.md` of the bundle (`lead.md`, "Your reviewer pane"). `tasks/INDEX.md` reads the findings and the verdict of each task folder: `loopness reviewer close` writes it after the review.
4. **Send the fix round** with `loopness send` (`lead.md`, "Send a fix round"). The message starts with `/teamwork`, it names the bundle and your task folder, and it ends with `Use the development-workflow skill.` Use the same form for each round.
5. **Wait for FIXED.** The service sends it to `codereview`, and `loopness send` gives it to you. Do not report to the Architect before the loop ends.
6. **Re-review** with `re-review-protocol.md`, and run the gate again.

## The form of a task file

```markdown
# Task: review fix — <short title>

## Findings
| # | File:Line | Severity | Description |
|---|-----------|----------|-------------|
| 1 | `path/to/file:42` | High   | What is wrong |
| 2 | `path/to/file:87` | Medium | What is wrong |

## Required fixes
<The changes that the service must make, with the numbers of the findings.>

## Context
<Why the changes are important: the effect on correctness, security or performance.>

## Verification
<How to show that the fix is correct: the tests to run, the behavior to check.>
```

## Review the fix

1. Read the diff. Do not trust a summary.
2. Make sure that the fix does what the task file asks.
3. Check the places where the services meet, for example data that more than 1 service uses.
4. Write your answer in your section of `.communication.md`.
5. If the fix needs more changes, write them, and send the next fix round. The next FIXED comes to you too.
6. **Never tell a service to commit, push or merge:** not in a task file, not in a message, not when the fix is green. Each fix stays an uncommitted working tree. The person commits and merges. If the work is ready, say so in your REVIEW COMPLETE report.
