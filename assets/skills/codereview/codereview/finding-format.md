# The format of a finding

Each part writes each finding with these fields:

- **Where:** `file:line`. "Somewhere in the views" is not a finding.
- **Claim:** 1 sentence: what is wrong.
- **Failure scenario:** the concrete input or state, and the wrong result or the crash.
- **Evidence:** the code, the test output, the output of a check, or the file and the line of the installed source that shows it.
- **Severity:** see `severity-levels.md`. A part gives a proposal. The lead sets the last severity in the merge.
- **Principle:** the principle of `principles.md` that the finding comes from.
- **Fix direction:** what the fix must do. Do not write the code of the fix: the service writes the code.

A finding with no failure scenario, or with no evidence, is not ready. Read more code, or drop it.

## A line for the lead

A part sees a problem outside its area: it writes 1 line, `For the lead: <file:line> <what>`. That line is not a finding of the part. The lead decides about it in the merge.
