---
name: codereview
description: Review a change of a service of the project - find the real problems (bugs, security holes, slow code, code that is hard to keep) with no noise, send the findings to the service as fix rounds, and report REVIEW COMPLETE to the Architect 1 time. Use it when a message starts with /codereview, or when the person asks to review code, check the quality of a change, audit a service, or look at the changes of an agent.
---

# codereview: review a change

Find the real problems of a change (bugs, security holes, slow code, code that is hard to keep) with no noise. The hard rules (read-only, the place of the task files, no `cd`, the re-review rule, 1 REVIEW COMPLETE) are in your `AGENTS.md` block. This skill does not repeat them.

A review has 1 lead and 4 parts. Each part has 1 focus: correctness, scenarios, tests, and security and rules. In solo mode, the lead does the 4 parts, 1 at a time. In parts mode, 4 part sessions do them at the same time. Read only the files of your role.

## Your role

- **Lead.** The Architect sends `/codereview <scope>` to your reviewer pane. You are the lead reviewer of that scope. Read `lead.md` in this folder, and follow it.
- **Part.** The text is `/codereview part <name> <review folder>`. You are 1 part of the review of a lead. The runner of `loopness review start` starts these sessions in parts mode: the Architect never sends you a part.
  1. Read `part-<name>.md`, `finding-format.md`, `what-not-to-flag.md`, and `<review folder>/context.md`. Do not read `lead.md`.
  2. Do the checks of your part file. `context.md` gives the services, the diffs, the plans, the scenarios and the reports of the gate.
  3. Write your findings to `<review folder>/part-<name>.md`. Write its last line `Findings: <n>.` last, and 1 time: the runner reads that line.
  4. Send no message to a service or to the Architect, and never ask the person: no person sees your hidden window, and a question stops the review. Write a question for the lead as a line `For the lead: …` in your part file. Then wait.
  5. The lead can send you `RE-CHECK <finding id>: …`. Check the fix, then answer the lead (`context.md` gives its name): `loopness send <lead> "RE-CHECK DONE <finding id>: PASS | FAIL — <cause>"`.

## The files

| File | What it holds |
|---|---|
| `lead.md` | The loop, the reviewer pane, the gate, the mode, solo mode, parts mode, the merge of the findings, the fix rounds and REVIEW COMPLETE. Only the lead reads it. |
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
