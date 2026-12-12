# The text of a review

Use this form for the **first** review, in `review.md` of your task folder. For a re-review, use the form of `re-review-protocol.md`, at the end of the same file. Give the verdict as `Verdict: SHIP` or `Verdict: DO NOT SHIP`: `tasks/INDEX.md` reads it.

```markdown
## Review: <service> — <scope>

### Summary
<2 or 3 sentences: what you reviewed, the general result, the most important findings.>

### Gate
<The verdict of the gate, and the result of each check: lint, format, types, tests.>

### Security checks
<The 9 result lines of `security-checks.md`.>

### Findings

| # | File:Line | Severity | Category | Description |
|---|-----------|----------|----------|-------------|
| 1 | `path/to/file:42` | High   | Security    | A query made from a text of the user |
| 2 | `path/to/file:87` | Medium | Performance | A query in a loop |

### Details

#### Finding 1: <title>
**File**: `path/to/file:42`
**Severity**: High
**Category**: Security
**Principle**: Explicit is better than implicit

<The failure scenario, the evidence, and the fix direction.>

#### Finding 2: <title>
...

### Task files
<The task files that you wrote, or "None: only Low and Nitpick findings".>

### Verdict
Verdict: SHIP | DO NOT SHIP — <the cause>.
```

## The quality of each finding

- **The file and the line are exact.** "Somewhere in the views" is not a finding.
- **The severity is set** with `severity-levels.md`.
- **The principle is named:** you must justify the finding against `principles.md`.
- **A fix direction, not the code of the fix.** Say what the fix must do. Do not write the patch: the service writes the code.
