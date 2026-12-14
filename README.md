# loopness

loopness runs a team of AI coding agents in 1 terminal window. An Architect agent makes the plan. 1 coding agent for each service builds it. Review agents review it. You approve the plan, and you commit the result.

loopness works with each AI agent CLI, each programming language and each project.

> **Status: early development.** Version 0.0.1 runs the full loop. In session S11b, 1 loop with the 5 AI agent CLIs went from the request to the commit ([the record](docs/loop-check.md)). Version 0.1.0 is the first release. It has no date yet: the tool gets more tests first ([the release](docs/release.md)). This file describes the design of version 0.1.0. The column "Status" in [Features](#features) and the [roadmap](docs/ROADMAP.md) show what is done.

## Contents

- [Why](#why)
- [The loop](#the-loop)
- [Features](#features)
- [Requirements](#requirements)
- [Install](#install)
- [Quick start](#quick-start)
- [The project folder](#the-project-folder)
- [The AI agent CLIs](#the-ai-agent-clis)
- [The session](#the-session)
- [The board](#the-board)
- [Works: 2 tasks at the same time](#works-2-tasks-at-the-same-time)
- [The code review](#the-code-review)
- [Skills and instruction files](#skills-and-instruction-files)
- [Optional packs](#optional-packs)
- [Commands](#commands)
- [Roadmap, contributions and license](#roadmap-contributions-and-license)

## Why

An AI coding agent does good work on 1 task in 1 repository. A real change frequently needs more: a plan, changes in 2 or 3 services, tests, and a review by a second reader.

loopness gives each of these jobs to its own agent. Each agent has its own context, its own folder and its own rules. A fixed protocol connects the agents, so you always know who does what, and what the state of the work is.

## The loop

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
5. The Architect opens a reviewer for the change. The reviewer runs the tool checks first, then it reads the change.
6. The reviewer sends its findings to the service agents. They correct them and report `FIXED`. This step repeats until the reviewer has no open finding.
7. The reviewer reports `REVIEW COMPLETE` with a verdict: `SHIP` or `DO NOT SHIP`.
8. You look at the result, and you commit it. An agent never commits work that the Architect sent.

## Features

| Feature | What it does | Status |
|---|---|---|
| Each AI agent CLI | Each pane can run a different CLI: Claude Code, Codex, Grok Build, Mistral Vibe or Antigravity CLI. You can add a CLI in a catalog file. | done (S3, S4a) |
| CLI, model and effort popup | A click on the blue cell of a service opens a popup. You select the CLI, then the model and the effort level of that CLI. The blue cell of `codereview` sets the reviewer and each review part. | done (S6b, S8d) |
| Each programming language | loopness finds the main language of each repository. It installs a language pack: the usual check commands, the test name of a scenario and the traps of that language. Python, TypeScript and JavaScript, Rust, Go and Java have a curated pack. For a different language, `/loopness-init` writes a pack from a template. | done (S7c) |
| `loopness doctor` | Checks your system, your tools, your git user, your GitHub account, Docker, the AI agent CLIs and the services of the project. It shows the install command of each missing tool. It changes nothing. | done (S1) |
| `loopness init` | Finds your tools, your git user, your GitHub account and its organizations, Docker and the installed AI agent CLIs. Asks for your services, and it can make a new service with its git repository and its GitHub repository. | done (S2) |
| Missing tools | init shows each missing tool with its install command, and it asks before it installs. | done (S2) |
| AI init | The first run of a project starts `/loopness-init` in the Architect pane. The Architect reads your repositories and writes the facts of each service: its language, the commands of its checks, and the `local.md` files. | done (S7c) |
| The session | 1 tmux window with a pane for each agent. Each pane has a title line with buttons: close, minimize, zoom and move. | done (S4a, S4b) |
| The board | A side pane with the task list, the state of each service and its git state. A click on a service opens its pane. | done (S6a, S6b) |
| Messages | Agents send work and reports to each other. loopness makes sure that each message arrived, and it never types into a pane that waits for a person. | done (S5) |
| Works | A work is a second session for 1 task, with a git worktree for each repository. So 2 tasks can go on at the same time. The board of a work shows its worktrees, and a click syncs or closes a worktree. | done (S9a, S9b) |
| The code review | 1 reviewer for each review, with a clean context. A review box below the pane of the service shows the lead, the gate and 4 review parts: correctness, scenarios, tests and security. The 4 parts can run at the same time. | done (S8a, S8c) |
| The quality gate | The tool checks of a review, with no AI: lint, format, types and tests. It reports only the problems on the changed lines. The CRAP check shows the complexity and the coverage of each changed function. | done (S8b, S10a) |
| Skills and `AGENTS.md` | Each agent folder gets its skills and its rules in `AGENTS.md`. Each supported CLI reads them. | done (S7a, S7b, S8a) |
| The service profile | The lint, format, type, test and coverage commands of each service. The agents run them before each report, and the review gate runs them. | done (S7b, S8b) |
| The writing rule | The agents write in Simplified Technical English. init asks, and the default is on. | done (S7a) |
| Git flow | init asks for your flow: 1 trunk branch, or an integration branch and a release branch. The git skills and the board use your branch names. | done (S2, S6a, S7b) |
| Docker | If a service uses Docker, the agents run its commands in the container. If not, they run them on your computer. | done (S5) |
| More than 1 project | Each project has its own sessions. You can run the sessions of 2 projects at the same time. | done (S4a) |
| Optional packs | Sentry fix, LangSmith fix, Linear tasks and release status. Each pack is off until you turn it on. | done (S10b) |
| 1 fast binary | loopness is 1 Rust program. It has no runtime that you must install. | in work |

## Requirements

- macOS or Linux. On Windows, loopness runs in WSL2. The checks ran on macOS and on Linux (CI, and a container). The WSL check (`docs/wsl-check.md`) has not run yet.
- git, and tmux 3.2 or newer.
- 1 or more of the supported AI agent CLIs, with your own account for it.
- Optional: the GitHub CLI (`gh`) and Docker.

## Install

> loopness has no public release yet. The commands below work from the first public release. Until then, build it from the source (the last part of this section).

**macOS, Linux and WSL:**

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/Askpilot-AI-Number/loopness/releases/latest/download/loopness-installer.sh | sh
```

The installer puts `loopness` into `~/.local/bin`. It adds that folder to the `PATH` in your shell profiles: `~/.profile`, the files of bash and zsh, and a file of fish.

**Windows:** loopness runs in WSL2. This command in PowerShell runs the installer in your WSL distribution:

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/Askpilot-AI-Number/loopness/main/install.ps1 | iex"
```

**Homebrew:** a tap comes with the first public release.

**cargo:** `cargo install --locked loopness`. It needs a C compiler: the tree-sitter grammars of the CRAP check are C code.

**Update:** `loopness self-update` installs the newest release with its installer. For a program of Homebrew or of cargo, it gives the command that updates it.

**From the source:** you need the Rust toolchain 1.90 or newer, and a C compiler: the tree-sitter grammars of the CRAP check are C code.

```sh
git clone https://github.com/Askpilot-AI-Number/loopness
cd loopness
cargo install --locked --path .
loopness --version
```

## Quick start

This is the design of version 0.1.0.

```sh
cd ~/code/my-project        # the folder that holds your repositories
loopness init               # answer the questions; loopness makes .loopness/ here
loopness                    # start the session of the project
```

- `loopness init` runs 1 time for each project.
- Each `loopness` run starts the Architect and the board. The pane of a service opens when you click the service in the board, or when the Architect needs it.
- At the first run of a project, the Architect also runs `/loopness-init`: it reads your repositories and tells you what it found.
- `loopness --work add-login` starts a work with the name `add-login`: a second session with its own worktrees.
- You can run `loopness` from each folder of your computer. With more than 1 project, add `--project NAME`, or select the project from a list.

To try loopness on a small project first, make the sample project. It has 3 services in Rust, TypeScript and Python, and an agent for each of the 5 AI agent CLIs. `examples/sample/README.md` tells what it needs.

```sh
sh scripts/sample.sh ~/loopness-sample
cd ~/loopness-sample/sample && loopness
```

## The project folder

```
my-project/
  .loopness/
    loopness.toml        the project: services, git flow, the CLI and the model of each agent
    loopness.lock        the hash of each installed file, for updates
    the-architect/       the folder of the Architect: its rules, its skills, the task bundles, the board
    codereview/          the folder of the review agents: their rules, their skills, the reviews
    state/               the state of your sessions (git ignores it)
    works/               the state and the worktrees of your works (git ignores it)
  api/                   a service: its AGENTS.md block, its skills, its language pack
  web/                   a second service
```

- A service is a folder with code. It can be its own git repository, or a folder in a repository with more than 1 service.
- A task bundle is 1 folder in `the-architect/tasks/` for 1 piece of work: the scenarios, the contract, 1 task file for each service, and the log of the agents.
- `loopness update` brings the skills and the rules of a new loopness version to your project. It never replaces a file that you changed: it shows the difference and asks.

## The AI agent CLIs

| CLI | Program |
|---|---|
| Claude Code | `claude` |
| Codex | `codex` |
| Grok Build | `grok` |
| Mistral Vibe | `vibe` |
| Antigravity CLI | `agy` |

- Each agent can use a different CLI. For example, the Architect can run 1 CLI, and each reviewer a different one.
- Each CLI has its own flags for the model and the effort level. loopness knows them, so you only select the values.
- The models of each CLI are in a catalog file. You can add a model or a full CLI in your own catalog file `~/.config/loopness/clis.toml`, and no new loopness version is necessary. A local entry with the key of a CLI changes only the values that it gives.
- Each CLI tells loopness its state (busy or idle) through its hooks, and Claude Code, Codex, Grok Build and Mistral Vibe also tell when they wait for you. Antigravity CLI sends no event when it waits: loopness reads its screen. Claude Code and Codex get the hooks in their start command. Grok Build, Mistral Vibe and Antigravity CLI get a hook file in the agent folder, and loopness adds that file to `.git/info/exclude`.
- Codex runs a new hook only after you review it. The first Codex pane in a folder shows "Hooks need review": review the loopness hooks 1 time.
- On a new account, a CLI asks some questions 1 time: for example, Claude Code asks whether you trust each agent folder. loopness types nothing into a question: answer it in the pane, then tell the Architect that it is answered.
- [docs/cli-checks.md](docs/cli-checks.md) has each fact about each CLI, with its version and the date of the check.
- A CLI does not have each feature. Each `AGENTS.md` block has a table that tells the agent how each CLI does each feature, for example the plan step or a question to you. A skill says what to do when the CLI does not have a feature.
- Claude Code gets the commands of the loop as allowed commands in its start settings. Each agent can run `loopness info`, `where`, `doctor`, `diff`, `send`, `capture`, `focus`, `log`, `pane list`, `gate`, `review`, `pack list` and `pack show` with no question. Only the Architect can also run `broadcast`, `board`, `pane open`, `position`, `grid`, `reviewer` and `release status` with no question. `loopness exec`, `init`, `update`, `service`, `pack on`, `pack off`, `pack set`, `model`, `pane close` and `--stop` still ask you. Your own permission rules stay.
- Codex gets the same commands as rules in `.codex/rules/loopness.rules` of its agent folder. They run with no question and outside the sandbox of Codex: the sandbox blocks the tmux server and Docker. `init` and `update` write the file, and loopness adds it to `.git/info/exclude`. A Codex agent can also write to the task folder of the Architect (`--add-dir`).
- Codex shows no update question at its start: loopness turns its update check off. Update Codex yourself.

## The session

- loopness uses its own tmux server. Your other tmux sessions, your key bindings and your tmux options do not change.
- The Architect pane is at the left, with the board next to it. Each service pane opens when the work needs it: you click the service in the board, or the Architect opens it.
- The title line of each pane shows the name of the agent, its CLI, its model and its effort level.
- The buttons of a title line: red closes the pane, yellow makes it small, green makes it fill the window, blue moves it to a different position. The red button of the Architect closes the full session. A question comes first in a popup.
- A right-click on a button shows what it does, in the last row of the board.
- The buttons need tmux 3.7 or newer. With an older tmux, these commands do the same: `loopness pane close`, `pane minimize`, `pane zoom`, `position` and `--stop`.
- `loopness position` moves a pane. `loopness grid save` saves your pane positions, and each new session then uses them.
- A new pane goes to a new column at the right when each column keeps 60 characters. Else it goes to the bottom of the column with the fewest panes. The other panes keep the ratio of their sizes.

## The board

The board is the side pane of the Architect.

- The task list: each task with its service and its status, from "planned" to "done". The Architect keeps it with `loopness board`. A click on the red cell of a task removes it, after a question.
- The service list: 1 row for each service. The cell before the name is green when the service has a pane, red when its pane waits for you, and dark grey with no pane.
- The git columns of each service come from your git flow: the commits that are not on the remote, the commits that are not released, and the number of uncommitted files. The board fetches each repository each 2 minutes. The fetch changes only the `origin/...` refs, never your branches or your files.
- A click on a service opens its pane, or makes its pane the active pane.
- A click on the blue cell at the end of a row opens the popup for the CLI, the model and the effort level of that agent. The pane of the agent gets the new values at the next start of its CLI.
- The blue cell of `codereview` opens the reviewers popup: a top row selects the lead reviewer or 1 of the 4 review parts, and each one can have its own CLI, model and effort level. A part with the values of the lead follows a change of the lead.
- The row below the mouse pointer is dark grey, and the last row tells what the button below the pointer does.
- The last row shows the loopness version. It is red when the loopness repository has a newer release tag. The board checks each 10 minutes: `LOOPNESS_VERSION_CHECK=0` stops the check, and `LOOPNESS_RELEASES` gives a different repository, for example a mirror.
- When you commit the work of a SHIP task, the board sees the commit, marks the task as done, and tells the Architect.
- The 2 buttons of its title line (tmux 3.7 or newer): red clears the board, and magenta shows the loop log.

## Works: 2 tasks at the same time

A work is a second session for 1 task: `loopness --work NAME`.

- Each repository of the work gets a git worktree on the branch `work/NAME`, from the current branch of its main folder. Your main folders do not change. A repository with more than 1 service gets 1 worktree.
- The worktrees are in `.loopness/works/NAME/tree/`, in the same layout as the project. Git ignores this folder.
- The work has its own tmux session (`<project>-NAME`), its own Architect pane, its own board and its own loop log. The Architect and the reviewers use their main folders, so a task bundle and a review are in the same place for each work.
- The session starts with the Architect and the board. `loopness pane open api` in the work, or a click on `api` in the board, gives `api` its worktree and opens its pane there.
- In a work, `loopness where api`, `exec`, `gate`, `send` and the reviews use the worktree of `api`. A `docker-exec` service runs `docker compose run` on its worktree: its container has the code of the main folder. A `compose-run` service with the path `.` needs a top-level `name:` in its compose file: with no name, compose takes the name of the folder, and the worktree folder of the root repository is `tree`.
- `work_copy = [".env"]` in a service of `loopness.toml` names the files that git ignores and that a new worktree needs. `loopness work open` copies them from the main folder.
- `loopness work sync NAME` brings each worktree forward to the integration branch on `origin` (the release branch in the trunk flow). It makes only a fast-forward. `--merge` makes a merge commit.
- `loopness --work NAME --stop` stops the session, and the worktrees stay. When the work is complete and committed, `loopness --work NAME --close` removes the clean worktrees and their branches. It deletes nothing that is not committed or not pushed: such a worktree stays, and the command names its files and commits.
- `loopness work remove NAME api` removes 1 worktree, and `loopness work list` shows each work.
- The board of a work shows a grey worktree row below each service with a worktree: its folder and its git columns. The name of the work and its folder are above the version row.
- A click on the magenta cell of a service syncs its worktree: a question, then a progress bar for the fetch and the merge. A click on the red cell of a worktree row closes the worktree: the popup shows the uncommitted files and the commits that no remote has first. A worktree with an uncommitted file cannot close.
- When the session of a work starts in a terminal, loopness asks whether to bring its worktrees forward to origin first. `LOOPNESS_WORK_SYNC_AT_START=0` turns the question off.
- The sync of the popup and of the start asks no question for a password: a remote that needs one fails at once. A fetch that gets no answer stops after 60 seconds (`LOOPNESS_FETCH_TIMEOUT`, in seconds, also for the fetch of the board). A plain `loopness work sync` in a terminal can ask you for a password.

## The code review

- Each review gets a new reviewer with a clean context: `loopness reviewer open api` opens `codereview-api`. More reviewers can work at the same time. `[reviewers] limit` in `loopness.toml` sets the most (the default is 3).
- The review box of the reviewer is directly below the pane of `api`. The reviewer itself works in a hidden window. The box has 1 row for the lead, the gate and each part. A click on a row shows its window, and the back button in its title line shows your panes again.
- The gate runs first, with no AI: `loopness gate api` runs the lint, format, type and test commands of the service, at the same time. A problem counts only on a line that the change adds or changes, so the old problems of a repository do not stop a review. A red gate goes back to the service agent before the rest of the review.
- The CRAP check of the gate gives each changed function a score: CRAP = CC² × (1 − coverage)³ + CC. CC is the cyclomatic complexity, from tree-sitter, for Python, TypeScript, JavaScript, Rust, Go and Java. The coverage comes from the report of the `coverage` command: LCOV, Cobertura XML, JaCoCo XML or the Go profile. A function above `[crap] limit` (the default is 10) gets the mark `!` in the table of `gate.md`. The check never makes the gate red: the reviewer applies the rules. A function with CC above the limit must not be new, and its CC must not grow.
- A review has 4 parts: correctness, scenarios, tests and security. In solo mode (the default), the reviewer does them 1 at a time. With `[reviewers] mode = "parts"`, 4 part sessions do them at the same time as the gate, for a change of `small_diff_lines` (default 80) or more. The reviewer then merges their findings.
- The service agent reports `FIXED` to `codereview`, and loopness gives it to the reviewer of that service.
- After `REVIEW COMPLETE`, the Architect closes the reviewer: `loopness reviewer close codereview-api`. If the reviewer still works, it closes when it is idle.
- Each finding has a location, a failure scenario, the evidence and a severity level.
- The review ends with `SHIP` or `DO NOT SHIP`.
- `loopness review numbers` shows the numbers of each review: the minutes to `REVIEW COMPLETE`, the fix rounds, the findings and the verdict. They come from the events that loopness records in `.loopness/state/reviews.jsonl`.
- `tasks/INDEX.md` of the codereview folder has 1 line for each past review. A reviewer reads it before it sets a severity. `loopness reviewer close` writes it again.

## Skills and instruction files

- A skill is a folder with instructions for 1 type of task. Examples: `teamwork` (take work from the Architect), `development-workflow` (build and test), `codereview`, `gitpush`.
- loopness copies the skills of each role into the folder of each agent: `.claude/skills/<skill>/`. The text of a skill is the same for each project and each language. Your own skills in that folder stay.
- `.agents/skills` is a link to `.claude/skills`: Claude Code reads `.claude/skills`, and the other 4 CLIs read `.agents/skills`. Git does not see the link: loopness adds it to `.git/info/exclude`. A real `.agents/skills` folder of yours stays, and loopness tells you that it makes no link there.
- The rules of each agent are in `AGENTS.md`. loopness writes 1 marked block in the `AGENTS.md` of each agent folder: the Architect, `codereview` and each service. It changes only that block, so your own text before and after it stays.
- Claude Code reads `CLAUDE.md`, not `AGENTS.md`. So each agent folder also gets a `CLAUDE.md` with the 1 line `@AGENTS.md`. A `CLAUDE.md` with your text and no `AGENTS.md` becomes `AGENTS.md` (init shows the rename in its plan). With text in both files, loopness changes neither, and it tells you to merge them.
- With a service at the project root (`path = "."`), Claude Code asks 1 time in each agent folder below it if it can load the `AGENTS.md` of the root: "Allow external CLAUDE.md file imports?".
- A format check that reads Markdown files also checks the files of loopness: for example `prettier --check .`, or `ruff format` with the Python code blocks of Markdown. Then the CI of a repository fails after the commit of these files. `/loopness-init` finds such a check, and it proposes the ignore lines (`.claude/`, `AGENTS.md`, `CLAUDE.md`) for your yes.
- After `init` or `update`, commit the new files of loopness in each service repository: init and update name the services. A `/teamwork` dispatch refuses a service with uncommitted files, and the board sees the commit of a SHIP task only in a clean folder.
- After `loopness service add`, run `loopness update`: it installs the files of the new service.
- A service whose folder is missing for a time keeps its entries in the lock. A service that you remove keeps its `CLAUDE.md`, so Claude Code still reads its `AGENTS.md`.
- The blocks have the CLIs of the loopness catalog only: git keeps the blocks, so a CLI of your local catalog does not go into them.
- The writing rule: `ste = true` in `[agents]` of `loopness.toml` puts the rules of Simplified Technical English into each block. `ste = false` removes them at the next `loopness update`.
- The facts of your project are in files that your project owns: the service profile in `loopness.toml`, and a `local.md` next to a skill. `/loopness-init` writes their first version.
- The language of a service is `language` in its table of `loopness.toml`. `init` finds it for a new service, and `service add` for the service that it adds, from the files of the folder. `loopness service set api --language rust` changes it, and `--language ""` removes it. A value that you set stays, also no language: `init` again does not change it. `loopness info` shows the key and the name, for example `language: rust (Rust)`. `loopness update` installs the language pack of that language as the skill `language-pack` of the service.
- `/loopness-init` runs at the first run of a project. The Architect checks the project (`doctor`, `update`), then reads each repository: it sets the language, finds and tests the check commands, lists the rules of the repository that are in conflict with the loop (and asks you), and writes the `local.md` files. At the end it runs `loopness init --done`, so the next session does not start it again. The mark is in `.loopness/state/`, which git does not keep: a new clone runs `/loopness-init` 1 time again, and it changes only what is missing or wrong. Then commit the new files in each repository.
- The Architect has these skills: `product` (plan a feature and write its scenarios and task files), `delegate` (send the work and keep the board current), `communicate` (read the pane of an agent), `discussion` (talk, change nothing), `clearall` (clear each agent pane), `pane-position`, `pane-save-grid` and `loopness-init` (the first-run setup).
- Each service has these skills: `teamwork` (take work from the Architect), `development-workflow` (plan, build test-first, the checks and the reports), `communicate` (send a report or a question), `discussion`, and the 4 git skills. The git skills work only when you ask in a standalone session: `gitpush` (commit on a feature branch, then a pull request into the integration branch and a merge; in the trunk flow, into the release branch), `gitbranchpush` (commit and push the branch, no pull request), `gitpr` (release the integration branch with a version title) and `gitbranchpr` (release the current branch). In a session that the Architect started, the agent never commits.
- A `local.md` in the folder of a skill (for example `.claude/skills/gitpr/local.md`) has the rules of your repository for that skill: the form of the release title, the deploy flags, the test folders. It wins over the skill, but never over the rules of a dispatched session. Your project owns it: `loopness update` never changes it.

### The service profile

The commands of the checks of each service are in its table of `loopness.toml`. The agent runs them with `loopness exec` before each report, and `loopness info` shows them.

```toml
[[services]]
name = "api"
path = "api"
exec = "host"

[services.checks]
lint = "cargo clippy -- -D warnings"
tests = "cargo test"
coverage = "cargo llvm-cov --lcov --output-path lcov.info"
coverage_report = "lcov.info"
```

`loopness service set api --tests "cargo test" --lint "cargo clippy"` sets them. An empty value removes a command. The keys are `lint`, `format` (a check that changes no file), `types`, `tests` and `coverage`, and `coverage_report`: the file that the `coverage` command writes, from the folder where it runs. With `coverage` and `coverage_report`, the gate runs the `coverage` command in place of the `tests` command, so the suite runs 1 time, and the CRAP check reads the report.

Each command is a line for `sh -c`. The agent runs it with `loopness exec sh -c '<command>'`, in the place where the service runs its commands. `loopness exec` runs each command, so your CLI asks you before each run. To run the checks with no question, allow `loopness exec` in the settings of your CLI. Do it only when you accept that an agent runs each command with no question.

## Optional packs

A pack is a group of skills for a vendor or a task. Each pack is off until you turn it on.

| Pack | What it does | Its values |
|---|---|---|
| `sentry` | The Architect reads a Sentry issue, finds the root cause and the owner service, and sends the fix through the loop. After SHIP, it marks the issue resolved. Each service with a Sentry project gets a skill for its part of the fix. | `organization`, `region` (optional), `projects.<service>.<environment>` |
| `langsmith` | The Architect finds an errored run of the AI agent of the project in LangSmith, and sends the fix through the loop. The services where the agent runs get a skill for their part. | `project`, `filter` (optional), `services` |
| `linear` | The Architect makes and changes the issues of a Linear team. | `team` |
| `release-status` | The Architect lists the services with changes that wait for a release, and proposes the deploy order. | `services` (optional) |

```sh
loopness pack list                                   # each pack: on or off
loopness pack on sentry                              # then run `loopness update`
loopness pack set sentry organization acme           # a value; with no value, it removes it
loopness pack set sentry projects.api.prod api-prod
loopness pack show sentry                            # the values; the skills read them
```

- You do not need to set the values first. At the first use, the Architect asks you for each missing value and writes it with `loopness pack set`.
- `loopness update` installs the skills of each pack that is on, and removes the skills of a pack that you turn off.
- The packs of Sentry, LangSmith and Linear use the MCP server of the vendor. Add it to the CLI of the Architect (and of the services of the pack). `loopness pack show sentry` gives the URL of the Sentry server.
- `loopness release status` collects the data of the release status for each service. In the integration flow, it lists the commits of `origin/<integration>` that `origin/<release>` does not have. In the trunk flow, it lists the commits of `origin/<release>` after the newest version tag `vX.Y.Z`.
- The rules of your project, for example the flags of a deploy or the form of a Linear issue, go into a `local.md` next to the skill. `loopness update` does not change it.

## Commands

This is the design of version 0.1.0. Version 0.0.1 has `loopness` (the session and the buttons of the title line), `init`, `doctor`, `update`, `diff`, `projects`, `service`, `info`, `where`, `model`, `pane`, `position`, `grid`, `send`, `broadcast`, `capture`, `focus`, `log`, `exec`, `board`, `reviewer`, `gate`, `review` and `work`.

| Command | What it does |
|---|---|
| `loopness init` | Set up a project in the current folder. |
| `loopness` | Start the session of the project, or attach to it. `--no-attach` only starts it. `--stop` stops it. |
| `loopness --work NAME` | Start the session of a work, or attach to it. `--stop` stops it. `--close` ends the work. |
| `loopness work open\|close\|remove\|sync\|list` | Make a work and its worktrees, end it, remove 1 worktree, bring the worktrees forward to origin, or list the works. |
| `loopness doctor` | Check the tools and the project. It changes nothing. |
| `loopness update` | Bring the skills and the rules of the installed version to the project. |
| `loopness diff` | Show the difference between each managed file that you changed and its managed version. |
| `loopness projects` | List your projects. |
| `loopness service add\|list\|remove` | Change the services of the project. |
| `loopness service set NAME --tests CMD ...` | Set the language and the commands of the checks of a service: `--language`, `--lint`, `--format`, `--types`, `--tests`, `--coverage`, `--coverage-report`. |
| `loopness init --done` | Record that `/loopness-init` ran: the next session does not type it. |
| `loopness info` | Show the facts of the project. The agents read them. |
| `loopness where AGENT` | Show the folder of an agent. |
| `loopness model AGENT` | Show or set the CLI, the model and the effort level of an agent. |
| `loopness send AGENT TEXT` | Send a message to the pane of an agent, and make sure that its CLI took it. The exit code tells the result. |
| `loopness broadcast TEXT` | Send a message to each agent pane except your own. |
| `loopness capture AGENT [LINES]` | Print the last lines of the pane of an agent. |
| `loopness focus AGENT` | Make the pane of an agent the active pane. |
| `loopness log [TEXT]` | Print the loop log, or add a line to it. `--popup` shows it in a popup. |
| `loopness pane open\|close\|list` | Open, close or list the agent panes. |
| `loopness pane minimize\|zoom AGENT` | Give a pane 1 row or make it fill the window. Do it again to undo it. |
| `loopness position` | Show the grid of the panes. `position A B` swaps 2 panes. `position A COLUMN ROW` moves 1 pane. |
| `loopness grid save\|show\|apply\|undo` | Save your grid of the panes. Each new session then uses it. |
| `loopness reviewer open\|close\|list` | Open, close or list the reviewer panes. `open SERVICE ...` opens 1 reviewer for the services, `close NAME` closes it after its report (`--force` closes it with no report). |
| `loopness board add\|set\|edit\|rm\|clear\|list\|show` | Add, change and show the tasks of the board. `board check` looks for the commit of each SHIP task now. |
| `loopness board pane open\|close` | Open or close the board pane. |
| `loopness exec COMMAND` | Run a command for a service: in its container, or on your computer. `--agent SERVICE` selects the service. |
| `loopness gate SERVICE` | Run the tool checks of a review, with no AI: lint, format, types, tests and the CRAP check. Exit 0 is green, 3 is red (a problem on a changed line, or a test that fails), 4 is incomplete (a tool stopped). `--out DIR` writes `gate.md` and `gate.json`. |
| `loopness review start\|wait-gate\|status\|stop` | Select the mode of a review, and run parts mode: the gate and 4 part sessions at the same time. The lead reviewer runs it. |
| `loopness review numbers\|index` | Show the numbers of the reviews, or write the task index of past reviews. |
| `loopness pack list\|show\|on\|off\|set` | Show the optional packs, turn a pack on or off, and set its values. |
| `loopness release status` | Show the changes of each service that wait for a release. |
| `loopness self-update` | Install the newest release of loopness. For a program of Homebrew or of cargo, show the command that updates it. |

## Roadmap, contributions and license

- The [roadmap](docs/ROADMAP.md) has the decisions and the state of each part.
- The [architecture](docs/ARCHITECTURE.md) has the modules and the design rules.
- [CONTRIBUTING.md](CONTRIBUTING.md) tells how to build, test and send a change.
- The license is [MIT](LICENSE).

loopness is made by the Askpilot team.
