# The re-review: the most important rule

This rule comes from a failure that occurs again and again.

## The problem

You review code, and you find 10 problems. The agents correct them. You review again, and you find 8 *new* problems in the corrected code. The agents correct them. You review again, and you find 6 more. **The loop does not come to an end.** The code does not get better: it only changes its form, and each change gives you new code to critique.

## The rule

A re-review (after a fix round) has exactly **2** purposes:

1. **Verify each finding of the first review:** it is fixed, or it is not fixed.
2. **Find each regression of a fix:** a problem that the fix made, and that did not exist before the fix.

Nothing more.

If you see a problem in the corrected code that is not a regression of a fix, you did not see it in the first review. That is accepted. Do not change the target.

## Why this rule is important

If the agents cannot trust that a fix of your findings gets the approval, the review becomes a fight. The agreement is: **"Fix what I found, and the work is approved."** Keep that agreement.

## How to apply it

- **Before the first review,** be thorough. Take your time. It is your only chance to find each problem.
- **In a re-review,** work from the table of the first findings. For each finding: fixed or not fixed? Then read the diff of each fix for regressions. Nothing more.
- **Run the checks of the service again** (`lead.md`, "The checks of the service"). A check that is red after the fix is a regression.
- **A fix changes the test of a scenario with a `Reproduces:` line:** run the test on the old code again (`part-scenarios.md`). If it now passes on the old code, or does not run there, that is a regression of the fix.
- **Each finding passes and there is no regression:** the verdict is **APPROVED**. Nothing more.

## The text of a re-review

```markdown
## Re-review: <service> — <task>

### The first findings
| # | First finding | Status | Notes |
|---|---------------|--------|-------|
| 1 | Description   | PASS / FAIL | How you verified it |
| 2 | Description   | PASS / FAIL | How you verified it |

### Regressions of the fixes
<Each new problem that a fix made, or "None".>

### Verdict: APPROVED / CHANGES REQUESTED
```

## The end of the loop

The service reports `FIXED` **to you**, never to the Architect: you own the loop until it ends. Do as many rounds as the findings need.

When the verdict is **APPROVED** and no regression is open, report to the Architect **1 time**: `REVIEW COMPLETE`, with the verdict SHIP or DO NOT SHIP. The form is in `lead.md`, "Your place in the loop".

**`APPROVED` does not permit a commit.** Nobody commits, pushes or merges: not you, and not the agents that you sent work to. The work stays an uncommitted working tree for the person. If it is ready to commit, say so in the REVIEW COMPLETE report, and do nothing more.
