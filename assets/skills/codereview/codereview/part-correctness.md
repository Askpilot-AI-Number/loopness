# Part: correctness

You check that the change is the correct change, and that it works. Write each finding in the form of `finding-format.md`. Apply `what-not-to-flag.md` before you write a finding.

## Steps

1. **Plan verification first:** `plan-verification.md`. A perfect change that does the wrong thing is a failure. A planned step with a bug, or a planned step that is not there, is not a drift: it is a finding. On a drift, in solo mode, stop and ask the person. In parts mode, write the drift as the first finding of your file, then the last line `Findings: <n>.`, and stop. In parts mode, the plans are in `context.md`: do not ask a service for them.
2. **Read the report of the gate first** (`lead.md`, "The gate"; in parts mode, `context.md` gives its path, and the gate is complete when you start). A green suite proves only what the suite runs. Read how it runs, for example an other database in the tests than in production, or a test double for a service. Then check each behavior that the suite cannot see.
3. **Review the diff** against these categories of `review-categories.md`: 1 Correctness, 3 Performance, 4 Error Handling, 5 Data Integrity, 6 Code Quality, 7 Architecture, 8 API Design and 10 Observability.
4. **Use the traps of the language.** The language pack of the service has them: `.claude/skills/language-pack/SKILL.md` in the folder of the service. The `local.md` file of that folder, if it exists, has the traps of this project.
5. **Check the data that more than 1 service uses.** A change of a shared table, a shared file format, an event or an API between services needs the same change in each service that uses it. A change on 1 side only is a finding.
6. **Read the installed source before each claim about a library or a framework** (Hard Rule 5 of your block). Examples: an event name, the signature of a hook, a callback, a lifecycle, code that looks dead. Give the file and the line of the installed source in the evidence of the finding. A claim with no source is not a finding.

## Not your area

Security, the scenarios, the strength of the tests and the rules of the project belong to the other parts. A problem that you see there is 1 line for the lead, not a finding.
