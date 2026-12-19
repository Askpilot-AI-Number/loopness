# $\color{#ff5f57}{\rule{0.33em}{0.71em}}\hspace{0.66em}\color{#febc2e}{\rule{0.33em}{0.71em}}\hspace{0.66em}\color{#28c840}{\rule{0.33em}{0.71em}}\hspace{0.4em}$ Loopness

**An orchestrator for AI coding agents.**

Loopness runs a team of AI coding agents in 1 terminal window. You talk with 1 agent: the Architect. When you agree on the plan, the Architect gives the work to 1 agent for each service of your project. A service is a repository, or a folder of a repository, that you add to the project. A reviewer agent checks each change until each finding is fixed. Then you commit the result.

> **Status: early development.** Version 0.1.0 is the first release. 1 loop with the 5 AI agent CLIs went from the request to the commit ([the record](docs/loop-check.md)). The check on Windows with WSL2 has not run yet. [The roadmap](docs/ROADMAP.md) shows what is done.

```
┌───────────────┬─────────┬────────────────┬────────────────┐
│ architect     │  board  │ api            │ web            │
│               │         │                │                │
│ you talk with │ tasks   │ builds its     │ builds its     │
│ the Architect │ agents  │ part           │ part           │
│ here          │ git     ├────────────────┼────────────────┤
│               │         │ codereview-api │ codereview-web │
└───────────────┴─────────┴────────────────┴────────────────┘
```

[![CI](https://github.com/Askpilot-AI-Number/loopness/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Askpilot-AI-Number/loopness/actions/workflows/ci.yml) [![Quality](https://github.com/Askpilot-AI-Number/loopness/actions/workflows/quality.yml/badge.svg?branch=main)](https://github.com/Askpilot-AI-Number/loopness/actions/workflows/quality.yml) [![Coverage](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/Askpilot-AI-Number/loopness/badges/coverage.json)](docs/quality.md) [![OS: macOS, Linux, WSL2](https://img.shields.io/badge/OS-macOS%20%C2%B7%20Linux%20%C2%B7%20WSL2-28c840)](docs/guide/install.md#requirements) [![License: MIT](https://img.shields.io/badge/license-MIT-0a84ff)](LICENSE)

![A Loopness session: the Architect at the left, the board next to it, and a pane with its review box for each service](docs/images/loopness.png)

## $\color{#28c840}{\rule[-0.15em]{0.55em}{1.05em}}$ How to install

On macOS, Linux or in WSL, run this command:

```sh
curl -LsSf https://github.com/Askpilot-AI-Number/loopness/raw/main/install.sh | bash
```

Then open a new terminal window, and check your computer. `doctor` shows the install command of each missing tool:

```sh
loopness doctor
```

You need git, tmux 3.2 or newer, and 1 of the 5 AI agent CLIs, for example Claude Code or Codex. [The install page](docs/guide/install.md) has Windows, the update, the uninstall command and the build from the source.

## $\color{#0a84ff}{\rule[-0.15em]{0.55em}{1.05em}}$ How to use

**[How to use Loopness](docs/guide/how-to-use.md)** has the full procedure for each case, step by step:

- [Start a completely new project](docs/guide/how-to-use.md#start-a-completely-new-project)
- [Add Loopness to code that you have](docs/guide/how-to-use.md#add-loopness-to-code-that-you-have)
- [Continue your project](docs/guide/how-to-use.md#continue-your-project)
- [Make a change](docs/guide/how-to-use.md#make-a-change)
- [Work on more tasks at the same time](docs/guide/how-to-use.md#work-on-more-tasks-at-the-same-time)
- [When something does not work](docs/guide/how-to-use.md#when-something-does-not-work)

## $\color{#febc2e}{\rule[-0.15em]{0.55em}{1.05em}}$ Why Loopness

1 AI coding agent does good work on 1 task in 1 repository. A real change frequently needs more: a plan, changes in 2 or 3 services, tests, and a review by a second reader.

Loopness gives each of these jobs to its own agent. Each agent has its own pane, its own folder, its own context and its own rules. A fixed protocol connects the agents, so you always know who does what, and what the state of the work is.

## $\color{#0a84ff}{\rule[-0.15em]{0.55em}{1.05em}}$ The main features

- $\color{#0a84ff}{\rule[-0.15em]{0.55em}{1.05em}}$ **5 AI agent CLIs.** Claude Code (Anthropic), Codex (OpenAI), Grok Build (xAI), Mistral Vibe (Mistral AI) and Antigravity CLI (Google). Each agent can use a different CLI, model and effort level.
- $\color{#0a84ff}{\rule[-0.15em]{0.55em}{1.05em}}$ **Skills.** Each agent follows the skills of its role: plan, send the work, build test-first, review, report. The skills are the backbone of the loop.
- $\color{#0a84ff}{\rule[-0.15em]{0.55em}{1.05em}}$ **1 tmux window.** The Architect is the main pane. Each service of your project gets its own pane. The board shows the tasks and the state of each agent.
- $\color{#0a84ff}{\rule[-0.15em]{0.55em}{1.05em}}$ **Scenarios first.** Each feature starts as Given / When / Then scenarios that you approve. Each scenario gets 1 test or more.
- $\color{#0a84ff}{\rule[-0.15em]{0.55em}{1.05em}}$ **A review loop.** A reviewer agent checks each change with the gate (the tool checks, with no AI) and 4 parts: correctness, scenarios, tests and security. The findings go back to the service agent until each finding is fixed.
- $\color{#0a84ff}{\rule[-0.15em]{0.55em}{1.05em}}$ **Worktrees.** Run more tasks in the same project at the same time. Each task gets its own Loopness session, and its services work in git worktrees on their own branch.
- $\color{#0a84ff}{\rule[-0.15em]{0.55em}{1.05em}}$ **More projects.** Run the sessions of more projects at the same time.
- $\color{#0a84ff}{\rule[-0.15em]{0.55em}{1.05em}}$ **Each language and each project.** Loopness finds the language of each service and installs its language pack: the check commands, the test names and the traps of the language. Python, TypeScript and JavaScript, Rust, Go and Java have a curated pack.
- $\color{#0a84ff}{\rule[-0.15em]{0.55em}{1.05em}}$ **1 binary.** Loopness is 1 Rust program. You install no runtime.

## $\color{#28c840}{\rule[-0.15em]{0.55em}{1.05em}}$ How a loop goes

Example: your shop has 3 services: `billing`, `api` and `web`. You want a shipping fee.

$\color{#28c840}{\rule[-0.15em]{0.55em}{1.05em}}$ **1. You talk with the Architect.** You start `loopness`, and you tell the Architect what you want: "An order under 50.00 EUR pays 4.90 EUR of shipping." The Architect reads the code and finds the services that the change touches. It asks you about each doubt.

$\color{#28c840}{\rule[-0.15em]{0.55em}{1.05em}}$ **2. The Architect writes the scenarios.** When you agree on what to do, the Architect writes the rules and the scenarios in Given / When / Then form. You read the plan, and you approve it.

```
### SC1 — A small order pays the shipping fee
Given an order of 30.00 EUR
When the customer pays
Then the total is 34.90 EUR
```

$\color{#28c840}{\rule[-0.15em]{0.55em}{1.05em}}$ **3. The Architect starts the team.** The Architect opens a tmux pane for each service that the plan touches. It sends each service agent its task, and the loop starts.

$\color{#28c840}{\rule[-0.15em]{0.55em}{1.05em}}$ **4. Each service agent builds its part.** The agent writes the tests of its scenarios, and then the code. It runs the checks of its service, and it reports `DONE` to the Architect.

$\color{#28c840}{\rule[-0.15em]{0.55em}{1.05em}}$ **5. A reviewer checks the change.** The Architect opens a reviewer for the service, for example `codereview-billing`. Its review box is below the pane of the service. The reviewer did not write the code, so it reads the change with a clean context.

$\color{#28c840}{\rule[-0.15em]{0.55em}{1.05em}}$ **6. The findings go back and forth.** The reviewer sends its findings to the service agent as a fix round. The agent corrects them and reports `FIXED` to the reviewer. This repeats until each finding is fixed. Then the reviewer tells the Architect its verdict: `SHIP` or `DO NOT SHIP`.

$\color{#28c840}{\rule[-0.15em]{0.55em}{1.05em}}$ **7. You commit.** You look at the result, and you commit it. An agent never commits work that the Architect sent. The board sees your commit, and it marks the task as done.

```
 you ── request ──▶ ARCHITECT ── task ──▶ SERVICE AGENTS
                        ▲                       │
                        │                     DONE
                        │                       ▼
 you ◀── SHIP ───── ARCHITECT ◀─ verdict ── REVIEWER ◀──┐
                                                │       │
                                            findings  FIXED
                                                ▼       │
                                         SERVICE AGENTS ┘
```

[The loop](docs/guide/the-loop.md) has the full details: the roles, the scenario rules, the task bundle and the messages.

## $\color{#ff00ff}{\rule[-0.15em]{0.55em}{1.05em}}$ The skills: the backbone of the loop

Each agent step of the loop above follows a skill. A skill is a folder of instructions for 1 type of task. Each of the 5 CLIs reads it. Loopness gives the commands, for example `send`, `board`, `reviewer` and `gate`. The skills tell each agent when and how to use them.

Loopness installs the skills of each role into the folder of each agent. Their text is the same for each project and each language. Only `language-pack` changes with the language of the service. The rules of your project go into a `local.md` next to a skill, and `loopness update` never changes that file.

$\color{#ff00ff}{\rule[-0.15em]{0.55em}{1.05em}}$ **The Architect** plans and coordinates. It changes no code.

| Skill | What it does |
|---|---|
| `product` | Plans a feature, a fix or a change with you. It finds the services and the contract, and it writes the scenarios and 1 task file for each service. You approve the plan. |
| `delegate` | Sends the work. It opens the service panes, sends `/teamwork` to each service, opens a reviewer after `DONE` and keeps the board current. It makes sure that each message arrived. |
| `communicate` | Reads the pane of an agent, and finds why a message did not arrive. |
| `discussion` | Talks with you about the project, and changes no file. |
| `loopness-init` | The first-run setup: the language, the check commands and the `local.md` files of each service. |
| `clearall`, `pane-position`, `pane-save-grid` | Clear the context of each agent, move the panes, and save their grid. |

$\color{#ff00ff}{\rule[-0.15em]{0.55em}{1.05em}}$ **A service agent** builds its part of the work.

| Skill | What it does |
|---|---|
| `teamwork` | Takes a task bundle from the Architect. It reads the contract, the scenarios and its task file, then it plans, builds and reports. |
| `development-workflow` | The method for each change of code: plan, build test-first, document. It has the test rules, the checks before each report and 9 security rules. In a dispatched session (work from the Architect or the reviewer), git is read-only, and the agent reports `DONE`, `FIXED` or `BLOCKED`. |
| `language-pack` | The check commands, the test names, the mutation check and the traps of the language, when the service has a pack. |
| `communicate` | Sends `DONE` to the Architect and `FIXED` to the reviewer. |
| `discussion` | Talks with you about the project, and changes no file. |
| `gitpush`, `gitbranchpush`, `gitpr`, `gitbranchpr` | Commit, push, open a pull request and release. They work only when you ask, in a standalone session, for example after `/clear`. |

$\color{#ff00ff}{\rule[-0.15em]{0.55em}{1.05em}}$ **The reviewer** checks the change of 1 service, or of services that depend on each other.

| Skill | What it does |
|---|---|
| `codereview` | Reviews 1 change with the gate and the 4 parts, 1 at a time or all at the same time. It sends the findings to the service as fix rounds, checks each fix, and reports `REVIEW COMPLETE` 1 time. |
| `communicate` | Sends the fix rounds to the service and the verdict to the Architect. |

$\color{#ff00ff}{\rule[-0.15em]{0.55em}{1.05em}}$ **How the skills test the code.** 4 skills work together, so each rule of the plan has a test that can fail:

1. `product` gives each rule a scenario. A bug fix gets a scenario that reproduces the bug.
2. `development-workflow` writes the test first and sees it fail. Each scenario gets 1 test or more, with the scenario ID in its name. Before each `DONE` and `FIXED` report, the agent runs the checks and 1 to 4 mutants for each changed function with logic.
3. `language-pack` gives the test names and the test commands of the language.
4. `codereview` runs the full suite in the gate. It checks that each test asserts the Then lines of its scenario. It runs the test of a bug on the old code, and it adds its own mutants.

The [optional packs](docs/guide/packs.md) add skills for Sentry, LangSmith, Linear and the release status. [Skills and instruction files](docs/guide/skills.md) has each skill in detail.

## $\color{#28c840}{\rule[-0.15em]{0.55em}{1.05em}}$ Worktrees: more tasks at the same time

A loop for 1 task can take 1 hour or more. You do not have to wait for it. Start a second session, a work, for a second task:

```sh
loopness --work add-login
```

Loopness calls this second session a *work*. When the work opens the pane of a service, the repository of that service gets a git worktree on the branch `work/add-login`. The agents of the work change only the worktrees, so your main folders do not change. 2 works can change the same file at the same time, and neither one sees the change of the other.

```
my-project/
  api/  web/                       loopness                     your main folders
  .loopness/works/
    add-login/tree/api/  web/      loopness --work add-login    the branch work/add-login
    fix-invoice/tree/api/  web/    loopness --work fix-invoice  the branch work/fix-invoice
```

Each work has its own tmux session, its own Architect, its own board and its own loop log. When you commit the task, `loopness --work add-login --close` removes its worktrees and its branches. It deletes nothing that is not committed or not pushed.

The same is true for more projects: each project has its own sessions, and they can all run at the same time. [Works](docs/guide/works.md) tells how to start, sync and close a work.

## $\color{#ff5f57}{\rule[-0.15em]{0.55em}{1.05em}}$ The code review

Each change gets the gate and 4 parts.

$\color{#ff5f57}{\rule[-0.15em]{0.55em}{1.05em}}$ **The gate** runs the tools of the service, with no AI: lint, format, types and tests, for example `ruff`, `mypy` and `pytest`. For lint, format and types, only the problems on the changed lines count. A test that fails always counts. The reviewer starts the gate first. A red gate goes back to the service agent before the rest of the review.

$\color{#ff5f57}{\rule[-0.15em]{0.55em}{1.05em}}$ **The 4 parts** are AI reviews, each with 1 focus:

| Part | What it checks |
|---|---|
| Correctness | The change against the plan: the logic, the errors, the data and the traps of the language. |
| Scenarios | Each scenario has a test that passes and that checks its Then lines. |
| Tests | The strength of the tests. The service agent and the reviewer put small faults (mutants) into a copy of the code, and a test must catch each one. |
| Security | 9 security checks, the isolation of the data of each user, and the rules of the project. |

The reviewer does the 4 parts 1 at a time, or 4 hidden part agents do them at the same time. [The code review](docs/guide/code-review.md) has the details.

## $\color{#0a84ff}{\rule[-0.15em]{0.55em}{1.05em}}$ Documentation

$\color{#0a84ff}{\rule[-0.15em]{0.55em}{1.05em}}$ **The user guide**

| Page | What it tells |
|---|---|
| [Install](docs/guide/install.md) | The requirements, each install method, the update, the uninstall command and the build from the source. |
| [How to use Loopness](docs/guide/how-to-use.md) | The full procedure for each case: a new project, code that you have, the next day, a change, more tasks, a new service, a different computer, an update. |
| [The project](docs/guide/project.md) | `init`, the first run, the sample project, the project folder, the git flow and Docker. |
| [The loop](docs/guide/the-loop.md) | The 3 roles, the steps, the scenarios, the task bundle and the messages. |
| [The code review](docs/guide/code-review.md) | The reviewer, the gate and its CRAP check, solo mode and parts mode, the findings and the verdict. |
| [Works](docs/guide/works.md) | More tasks at the same time with git worktrees: start, sync and close a work. |
| [The session](docs/guide/session.md) | The panes, the buttons of a title line, the positions of the panes and more projects. |
| [The board](docs/guide/board.md) | The rows, the clicks and the popups of the board. |
| [The AI agent CLIs](docs/guide/clis.md) | The 5 CLIs, the models and the effort levels, the hooks and the allowed commands. |
| [Skills and instruction files](docs/guide/skills.md) | Each skill of each role, `AGENTS.md`, the writing rule, the language packs and the service profile. |
| [Optional packs](docs/guide/packs.md) | Sentry fix, LangSmith fix, Linear tasks and release status. |
| [Commands](docs/guide/commands.md) | Each `loopness` command. |

$\color{#0a84ff}{\rule[-0.15em]{0.55em}{1.05em}}$ **The development of Loopness**

| Page | What it tells |
|---|---|
| [CONTRIBUTING.md](CONTRIBUTING.md) | How to build, test and send a change. |
| [The roadmap](docs/ROADMAP.md) | The decisions and the state of each session. |
| [The architecture](docs/ARCHITECTURE.md) | The modules and the design rules. |
| [The scenarios](docs/scenarios/) | The behavior of the tool in Given / When / Then form. |
| [The quality bar](docs/quality.md) | The coverage, the CRAP score and the mutants of the code. |
| [The CLI checks](docs/cli-checks.md) | Each fact about each AI agent CLI, with its version and the date of the check. |
| [The release](docs/release.md) | How the maintainer builds and publishes a release. |

## $\color{#ff00ff}{\rule[-0.15em]{0.55em}{1.05em}}$ License

The license is [MIT](LICENSE). Loopness is made by the Askpilot team.
