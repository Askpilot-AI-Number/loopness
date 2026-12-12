---
name: codereview
description: Review a change of a service of the project - find the real problems (bugs, security holes, slow code, code that is hard to keep) with no noise, send the findings to the service as fix rounds, and report REVIEW COMPLETE to the Architect 1 time. Use it when a message starts with /codereview, or when the person asks to review code, check the quality of a change, audit a service, or look at the changes of an agent.
---

# codereview: review a change

Find the real problems of a change (bugs, security holes, slow code, code that is hard to keep) with no noise. The hard rules (read-only, the place of the task files, no `cd`, the re-review rule, 1 REVIEW COMPLETE) are in your `AGENTS.md` block. This skill does not repeat them.

A review has 1 lead and 4 parts. Each part has 1 focus: correctness, scenarios, tests, and security and rules. In this version, the lead does the 4 parts, 1 at a time: this is solo mode.

## Your role

The Architect sends `/codereview <scope>` to your reviewer pane. You are the lead reviewer of that scope. Read `lead.md` in this folder, and follow it.

## The files

| File | What it holds |
|---|---|
| `lead.md` | The loop, the reviewer pane, the checks of the service, the steps of solo mode, the merge of the findings, the fix rounds and REVIEW COMPLETE. |
| `part-correctness.md` | Plan verification first, then logic, errors, data, performance and the traps of the language. |
| `part-scenarios.md` | Each scenario of the service against its test and the code, and the test of a bug on the old code. |
| `part-tests.md` | The mutants and the strength of the tests. |
| `part-security.md` | Security, the 9 security checks, the isolation of the data of each user or tenant, and internal names. |
| `security-checks.md` | The 9 security checks. A change that breaks 1 of them gets DO NOT SHIP. |
| `finding-format.md` | The fields of a finding, and a line for the lead. |
| `what-not-to-flag.md` | What is not a finding. |
| `principles.md` | The lens of each finding. |
| `severity-levels.md` | The severities. |
| `review-categories.md` | The 10 categories. Each part file names its categories. |
| `plan-verification.md` | Plan verification, step by step. |
| `re-review-protocol.md` | Each re-review after a fix round. |
| `output-template.md` | The text of the review. |
| `task-file-template.md` | The task files and their dispatch. |

The language pack of the reviewed service has the traps, the test names and the commands of its language: `.claude/skills/language-pack/SKILL.md` in the folder of the service (`loopness where <service>`).
