# Plan verification: the first step of each review

Before you review the quality of the code, make sure that the change does what was planned. **Plan drift is a bug of its own type.** A wrong thing that is done perfectly is still wrong. If you find a drift after a clean review of the quality, the time of the review and of the service is lost.

This step comes **first**, each time that you review the work of an other agent. The review of the quality starts only when the plan agrees, or when the person says to continue.

## The 3 files

1. **The task file of the Architect:** the task in the task bundle, with `CONTRACT.md` and `scenarios.md` if they exist. This is what the Architect asked for.
2. **The plan of the service:** the section `## Plan` of `.communication.md` in the task bundle, with its part `### Assumptions`. The service writes it before its first edit. This is what the service did.
3. **The diff:** `git -C <folder> diff` and `git -C <folder> status`.

The dispatch of the Architect names the task bundle. If it does not, ask the person. If the bundle has no plan of the service, ask the service: `loopness send <service> "[<the name of your pane>] Where is your plan for this work?"`. If the service has no plan, tell the person before you continue: a change of a real size needs a plan.

## The order of the checks

Do these checks in this order. **Stop and ask the person when you find a drift.** Do not make the files agree yourself. In parts mode, a part cannot ask the person: it writes the drift as the first finding of its part file, then the last line `Findings: <n>.`, and stops. The lead then asks the person.

### Step 1: the plan against the task

Compare the plan of the service with the task file. They must have the same scope, the same targets and the same acceptance criteria.

- **They agree:** go to step 2.
- **They do not agree** (a different scope, different acceptance criteria, a different approach, a missing rule): **stop and ask the person.**
  - Give the differences: what the Architect asked for, and what the service planned.
  - By default, **the plan of the service wins**: it is what the service did.
  - Propose a way to continue, for example: the Architect changes the task, or the service changes the work.
  - **Do not do step 2 or the review of the quality before the person decides.**
- **Exception: the scenarios.** The person approved `scenarios.md`, and it wins over the plan. A plan that drops, changes or skips a scenario of this service is a drift. Stop and ask the person.
- Read the part `### Assumptions` of the plan. An assumption that is wrong, or that only the person can decide, is a finding.

### Step 2: the code against the plan

Compare the diff with the plan of the service, item by item.

- **The code does the plan:** start the review of the quality (`review-categories.md` and the language pack).
- **The code does a step of the plan with a bug, or it does not do a step of the plan** (for example, the plan has a check or a test, and the code does not have it, or has it wrong), or the code does not meet a scenario: this is not a drift. It is a finding. Write it, and continue the review. Do not ask the person.
- **The code does a different thing than the plan** (changes that the plan does not have, a different approach, a larger scope): **stop and ask the person.**
  - Give the drift: what the plan says, and what the code does.
  - Propose a change of the code to agree with the plan, or a change of the plan to agree with the code.
  - **Do not start the review of the quality before the person decides.**

## Why this step is first

The review of the quality answers **"is this code good?"**. Plan verification answers **"is this the correct code?"**. The review must answer both questions, in this order:

- A change with perfect code that does the wrong thing is a failure.
- A change with the correct scope and bad code is also a failure, but it is the second problem, not the first.

A drift that you find before the review of the quality also protects the re-review rule. You cannot keep "no new critique in a re-review" if the first review did not make sure that the code solves the correct problem.

## What plan verification is not

- It is **not** a critique of the plan. You do not judge if the Architect gave a good scope or if the plan is elegant. You check that the task, the plan and the code agree.
- It does **not** make the scope larger. A problem that you see in the plans and that is not a drift goes through the severities of the review of the quality.
- It is **not** optional when "the diff looks good". A clean diff can do the wrong thing.
