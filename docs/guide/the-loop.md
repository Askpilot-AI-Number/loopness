# The loop

[← README](../../README.md)

The loop is the path of 1 change: from your request to your commit. This page tells who does each step, and what goes from 1 agent to the next.

## The 3 roles

| Role | Its folder | What it does |
|---|---|---|
| The Architect | `.loopness/the-architect/` | Talks with you, makes the plan and the scenarios, writes the task files, sends the work, opens the reviewers and keeps the board. It changes no code of a service. |
| A service agent | the folder of the service | Builds its part of the task with tests. It reports `DONE` to the Architect and `FIXED` to its reviewer. It does not commit work that the Architect sent. |
| A reviewer | `.loopness/codereview/` | Reviews 1 change with a clean context. It runs the gate, sends findings, and reports `REVIEW COMPLETE` with `SHIP` or `DO NOT SHIP`. |

Each agent runs in its own tmux pane, in its own folder, with its own rules and its own context. A service agent reads only the task bundle and the `AGENTS.md` of its service. It does not see your talk with the Architect, so the task bundle must have each fact of its job.

## The steps

```
 you ── request ──▶ ARCHITECT ── /teamwork ──▶ SERVICE AGENTS
                        ▲                            │
                        │                          DONE
                        │                            ▼
 you ◀── SHIP ──── ARCHITECT ◀── REVIEW COMPLETE ── REVIEWER ◀─┐
                                                     │         │
                                                  findings   FIXED
                                                     ▼         │
                                               SERVICE AGENTS ─┘
```

1. You tell the Architect what you want.
2. The Architect writes the plan and the scenarios (Given / When / Then). You approve the plan.
3. The Architect writes 1 task file for each service, and it sends the work to the service agents.
4. Each service agent builds its part, with 1 test for each scenario. It reports `DONE`.
5. The Architect opens a reviewer for the change. The reviewer starts the tool checks first, then it reads the change.
6. The reviewer sends its findings to the service agents. They correct them and report `FIXED`. This step repeats until the reviewer has no open finding.
7. The reviewer reports `REVIEW COMPLETE` with a verdict: `SHIP` or `DO NOT SHIP`.
8. You look at the result, and you commit it. An agent never commits work that the Architect sent. With the ship way `ask` or `auto`, the ship loop does this step (next section).

## The talk and the plan

The loop starts with a talk. The Architect reads your request and finds the services that it touches. It asks you about each doubt: it does not guess.

The Architect also finds the dependencies between the services. If service A calls a new endpoint of service B, the plan defines that endpoint first. This is the contract.

The Architect shows the plan with the full list of scenarios. It writes no task file before you approve the plan. A fix round or a review of an approved plan needs no new approval.

## Scenarios: Given / When / Then

Loopness uses behavior-driven development. Each feature and each bug fix gets its scenarios before an agent writes code. A scenario is 1 concrete example of 1 rule, in Given / When / Then form.

Example. You ask for a shipping fee: "an order under 50.00 EUR pays 4.90 EUR of shipping". The Architect writes rules and scenarios like these:

```markdown
## Rules
- R1. An order under 50.00 EUR pays a shipping fee of 4.90 EUR.

## Scenarios

### SC1 — A small order pays the shipping fee
Rule: R1. Owner: billing.
Given an order of 30.00 EUR
When the customer pays
Then the total is 34.90 EUR

### SC2 — A large order pays no shipping fee
Rule: R1. Owner: billing.
Given an order of 60.00 EUR
When the customer pays
Then the total is 60.00 EUR
```

- A scenario describes a behavior that a user or a caller can see: an HTTP response, an event, a row, the output of a command. It does not describe an internal function, so a refactor does not break it.
- Each scenario has 1 owner service. A behavior that crosses services gets 1 scenario for each service.
- A scenario uses concrete values: "an order of 30.00 EUR", not "a small order".
- A bug fix gets a scenario that reproduces the bug. The reviewer runs its test on the old code, and the test must fail there.
- An edge case gets a scenario only with evidence that the case occurs.

Each scenario gets 1 test or more. The name of the test has the ID of the scenario, for example `test_sc1_small_order_pays_the_fee`. So you can find the test of each rule, and the reviewer can check each one.

## The task bundle

A task bundle is 1 folder in `.loopness/the-architect/tasks/` for 1 piece of work. It has:

- `scenarios.md`: the rules, the scenarios and the decisions.
- the contract between the services.
- 1 task file for each service: the context, the requirements, its scenarios, the dependencies and the integration points.
- the log of the agents.

## The dispatch

The Architect opens a pane for each service that the plan touches. Then it sends `/teamwork tasks/<bundle>/` to each service agent, and it adds the tasks to the board.

The service agent builds its part test-first. It runs the checks of its service before each report: lint, format, types and tests. Then it reports `DONE` to the Architect, with the list of its scenarios.

If a service agent finds that a scenario is wrong, it tells the Architect. The Architect talks about it with you, and then it changes the scenario. An agent does not change a scenario.

## The review and the fix rounds

The Architect opens 1 reviewer for each review. The reviewer of `api` has the name `codereview-api`. Its review box is directly below the pane of `api`.

The reviewer starts the gate first: the tool checks, with no AI. A red gate goes back to the service agent before the rest of the review. The reviewer reads the change in 4 parts: correctness, scenarios, tests and security. Each finding of Medium severity or higher goes to the service agent as a fix round. The service agent corrects it and reports `FIXED` to the reviewer, not to the Architect. The rounds continue until the reviewer has no open finding.

At the end, the reviewer reports `REVIEW COMPLETE` to the Architect 1 time, with `SHIP` or `DO NOT SHIP`. [The code review](code-review.md) has the full details.

## The commit

With the ship way `person` (the default), you look at the result, and you commit it. When you commit the work of a `SHIP` task, the board sees the commit, marks the task as done, and tells the Architect.

## The ship loop

With the ship way `ask` or `auto` ([The project](project.md#the-ship-way)), the agents commit and merge the `SHIP` work. The question of `loopness init` and the key `ship` of `loopness.toml` select the way. `loopness --ship <person|ask|auto>` gives 1 session a different way, for example `person` for 1 day of work that you commit yourself.

1. With `ask`, the Architect asks you first: "Ship `api`: commit, pull request, merge. Yes or no?" With `auto`, it does not ask.
2. The Architect sends `/shiploop tasks/<bundle>/` to the service. The task gets the status `pull request` on the board.
3. The service agent runs its checks, commits the work, pushes a feature branch and opens 1 pull request into the target branch. It reports `PUSHED` to the Architect.
4. The board reads the checks of the pull request on GitHub, and tells the Architect the result.
5. When each check passed, or the pull request has no check, the Architect merges the pull request. The pull request gets a merge commit, the branch goes away, and the folder of the service goes to the target branch. The task is done, or integrated in the integration flow.
6. When a check failed, the Architect sends a fix task and a new review. After `SHIP`, the service commits on the same branch. After 3 failed rounds, the Architect asks you.

A conflict stops the loop: the task goes to you. If you merge the pull request yourself, the Architect does the local steps only. Only you can start `gitpush`, `gitbranchpush`, `gitpr` and `gitbranchpr`: Loopness refuses them from an agent.

## The messages

The agents send work and reports to each other. Loopness makes sure that the CLI of the other pane took each message, and it tells the result to the sender.

Loopness never types into a pane that waits for a person. If a question comes after the text of a message, Loopness does not press Enter: the text stays in the pane, and the sender learns that the message did not arrive. If an agent asks you a question, its cell in the board turns red. Answer it in its pane.

| Message | From | To | It means |
|---|---|---|---|
| `/teamwork tasks/<bundle>/` | the Architect | a service agent | Build your part of this bundle. |
| `DONE` | a service agent | the Architect | I built and tested my part. |
| `/codereview <scope>` | the Architect | a reviewer | Review this change. |
| `/teamwork` with a fix round | a reviewer | a service agent | Correct the findings of this fix round. |
| `FIXED` | a service agent | the reviewer | The finding is corrected. |
| `REVIEW COMPLETE` | a reviewer | the Architect | The review is complete: `SHIP` or `DO NOT SHIP`. |
| `/shiploop tasks/<bundle>/` | the Architect | a service agent | Commit, push and open a pull request (the ship loop). |
| `PUSHED <service> — <URL of the pull request>` | a service agent | the Architect | The pull request is open. |
| `REVIEWER IDLE` | the board | the Architect | A reviewer is idle for 30 minutes, and its review is not complete ([The board](board.md#a-stuck-reviewer)). |
| `CHECKS PASSED`, `CHECKS FAILED`, `CHECKS NONE`, `MERGED` | the board | the Architect | The result of the checks of the pull request, or a merge by you. |
| `COMMITTED` | the board | the Architect | You committed the work of a `SHIP` task. |

When the input line of the Architect has your text, a message of the board waits, and the board shows it ([A message that waits](board.md#a-message-that-waits)).
