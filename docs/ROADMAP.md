# Roadmap

loopness starts as a Rust rewrite of a private tool. That tool is Python and bash, and it is in daily use. It proved the loop and the user interface. loopness makes them general: each AI agent CLI, each programming language, each project.

The work has 13 sessions, S0 to S12. Each session has its own plan, its own scenarios, its own review and its own pull request. S4, S6, S9, S10 and S11 have 2 parts (a and b), S7 has 3 parts (a, b and c), S8 has 4 parts (a to d), and each part has its own pull request. Only S0 went to `main` directly, because the repository started empty. The first usable loop (plan, dispatch, DONE, review, SHIP) is complete after S8. Version 0.1.0 is the result of S12.

## Sessions

| # | Session | Scope | State |
|---|---|---|---|
| S0 | Bootstrap | The repository, the cargo skeleton (`loopness --version`), the documents, the leak scan, CI on Linux, macOS and Windows | done |
| S1 | Foundations | The config and the lock file, the catalogs (CLIs, tools, languages), detection (`loopness doctor`: system, tools, git user, GitHub account and organizations, Docker, AI agent CLIs, languages), the embedded skills and templates with render and sync, the `Mux` trait with the tmux backend, the test harness (a private tmux server, a fake agent CLI) | done |
| S2 | init | The global project registry. `loopness init` (questions, `--answers FILE`, `--dry-run`): find, add or make services (`git init`, a new GitHub repository for the account or an organization), the git flow, Docker, the default CLI, the install offers for missing tools. Also `update`, `diff`, `projects`, `service add\|list\|remove`, `info`, `where` | done |
| S3 | AI agent CLI adapters | The start command with model and effort, the screen states, the hook events (`loopness hook`), `loopness statusline`, the settings and hook files, the trust of a folder, `loopness model` (show or set the CLI, the model and the effort of an agent), the model and effort questions of `init`. Live checks with the 5 CLIs. A CLI from a local catalog file | done |
| S4a | Sessions and panes | The launcher with `--project`, `--no-attach` and `--stop`, the own tmux server, the layout rules, `pane open\|close\|list`, the title line, `position`, `grid`, the automatic `/loopness-init` at the first run, the sessions of more than 1 project, the minimum tmux version 3.2 | done |
| S4b | The title-line buttons and the popups | The buttons of the title line, the popups (question, refusal, move map), the fallback for a tmux older than 3.7 (`pane minimize` and `pane zoom`). The tooltips of the buttons move to S6, with the board | done |
| S5 | Messages and exec | `send` with its delivery check and exit codes, `broadcast`, `capture`, `focus`, the loop log and its popup, `exec` (host, docker-exec, compose-run) | done |
| S6a | Board | The board commands, the board pane as a side pane of the Architect (tasks, git section, service list, click to open a pane, git columns from the git flow), the commit detection for SHIP tasks, the 2 buttons of the board title line (clear, loop log) | done |
| S6b | Board popups and tooltips | The popup for CLI, model and effort (also for codereview), the hover row, the tooltips of the board and of the title-line buttons, the version check (`git ls-remote --tags` of the loopness repository) | done |
| S7a | Instruction files and the Architect | The `AGENTS.md` blocks of the 3 roles with the CLI table, the 1-line `CLAUDE.md`, the skills folder and its link, the question of `init` for the writing rule (D17), the Architect skills, the commands of the loop as allowed commands of Claude Code | done |
| S7b | Service skills | The 8 skills of a service (`teamwork`, `development-workflow`, `communicate`, `discussion` and the 4 git skills), the service profile (`[services.checks]` and `loopness service set`), `local.md` | done |
| S7c | Language packs and `/loopness-init` | The language of a service, the 5 language packs (Python, TypeScript and JavaScript, Rust, Go, Java), the full `/loopness-init` flow, `loopness init --done` | done |
| S8a | Reviewers and the codereview skill | `reviewer open\|list\|close` with the scheduled close and the limit `[reviewers] limit`, FIXED to the reviewer of the service, the REVIEW COMPLETE mark, the `codereview` skill in solo mode (the lead runs the checks of the service) | done |
| S8b | The gate | `loopness gate`: the tool checks of a review with no AI (lint, format, types, tests), only the problems on the changed lines; the reviewer uses it | done |
| S8c | Parts mode and the review box | `review start` (solo and parts), the runner of the gate and the 4 parts in hidden windows, `review wait-gate\|status\|stop`, the review box in the grid with the lead in a hidden window, the back button | done |
| S8d | Reviewers popup, task index, review numbers | The runtime of each part (`[reviewers.parts.<part>]`), the reviewers popup of the blue cell of `codereview`, the review events (`reviews.jsonl`) and `review numbers`, the task index `tasks/INDEX.md` | done |
| S9a | Works: the core | A git worktree for each repository (also a repository with more than 1 service), `work open\|close\|remove\|sync\|list` (`loopness --work NAME` runs `work open`, and `--close` runs `work close`), the session, the state and the folders of a work, `pane open`, `where`, `info`, `exec`, `gate`, `send` and the reviews in a work, `work_copy` | done |
| S9b | Works: the board | The worktree rows of the board, the sync cell with its popup and its live view, the close cell of a worktree with its popup, the work rows, the sync at the start of a work | done |
| S10a | Metrics: CRAP | The CRAP check of the gate: the CC of each function with tree-sitter for the curated languages, the coverage from LCOV, Cobertura XML, JaCoCo XML and the Go profile, ΔCC, `coverage_report` and `[crap] limit` | done |
| S10b | Packs | The 4 optional packs (Sentry fix, LangSmith fix, Linear tasks, release status) with their skills and their config sections, `pack list\|show\|on\|off\|set`, `release status` | done |
| S11a | End-to-end check: the sample | A sample project with 3 services (Rust, TypeScript, Python; with Docker and with no Docker). A live check of each of the 5 CLIs in a pane. The Linux check in a container, and the WSL checklist | done |
| S11b | End-to-end check: the loop | A full loop from the plan to SHIP in the sample project, with the 5 CLIs. The maintainer drives it, and each defect gets a fix with a test | next |
| S12 | Release | The release workflow, `install.sh`, `install.ps1`, the Homebrew package, `self-update`, crates.io, the final README, version 0.1.0 | planned |

## Decisions

| # | Area | Decision |
|---|---|---|
| D1 | Language | All run-time code is Rust: 1 binary `loopness` with subcommands. No Python and no bash at run time. Only the installers are shell scripts. |
| D2 | Source | A new repository with a new git history. No file from a private project goes into this repository before a full read and the leak scan. |
| D3 | Platforms | macOS and Linux are native. Windows runs through WSL2 in version 0.1.0. A `Mux` trait keeps a native Windows backend possible later. CI also builds and runs the unit tests on Windows, so the code stays portable. |
| D4 | Multiplexer | tmux, through a `Mux` trait. loopness uses its own tmux server (`tmux -L loopness`), so its key bindings and options do not change the tmux of the person. S4a found the minimum tmux version in the CHANGES file of tmux: 3.2 (`new-session -e`, the format arithmetic, `pane-border-lines`, `extended-keys`). The buttons of the title line need the mouse ranges of tmux 3.7 (S4b). With an older tmux, the title line has no buttons, and the same actions are commands: `pane close`, `pane minimize`, `pane zoom`, `position` and `--stop`. |
| D5 | AI agent CLIs | An adapter is data (`assets/catalog/clis.toml`) and a small quantity of code for each CLI. Version 0.1.0: Claude Code, Codex, Grok Build, Mistral Vibe, Antigravity CLI. A person can add a CLI or a model in a local catalog file. |
| D6 | Project files | `loopness init` makes `.loopness/` in the folder where it runs: `loopness.toml`, `loopness.lock`, `the-architect/`, `codereview/`, `state/` and `works/` (git ignores the last 2). A global project registry `~/.config/loopness/projects.toml` holds each project, so `loopness` runs from each folder (`--project NAME`, or a list to select from). |
| D7 | Sessions | `loopness` starts the main session of a project. `loopness --work NAME` starts a work with git worktrees. Session names: `<project>` and `<project>-<work>`. A service pane opens only in the session: a click in the board, or the Architect. |
| D8 | Installed files | An installed skill has no absolute path and no value of a work. An agent gets paths and facts at run time: `loopness info`, `loopness where <agent>`. So a worktree needs no changed copy of a skill. |
| D9 | Tuned text | The general text of a skill stays managed: `loopness update` can replace it. `/loopness-init` writes the facts of the project into files that the project owns: the service profile in `loopness.toml`, and a `local.md` next to each skill that needs it. |
| D10 | Languages | Language detection from `git ls-files` and an extension table. Curated language packs in version 0.1.0: Python, TypeScript and JavaScript, Rust, Go, Java. For each other language, `/loopness-init` writes the pack from a template, and the person reads it. |
| D11 | Quality gate | The gate runs the commands of the service profile: lint, format, types and tests (S8b), and the coverage command with the CRAP check (S10a). It reads the locations in the text output of the tools (S8b), and the coverage in LCOV, Cobertura XML, JaCoCo XML or the Go profile (S10a). SARIF and JUnit XML come when a pack needs them. The CRAP check never makes the gate red (the maintainer, 2026-12-13). No programming language is in the code: the CC rules of each language are data in `languages.toml`. |
| D12 | Docker | Each service has an exec mode: `host`, `docker-exec` or `compose-run`. init finds a Dockerfile or a compose file and asks. All skills run commands with `loopness exec`. |
| D13 | Git flow | init asks: trunk-based (1 branch), or an integration branch and a release branch. The git skills and the board columns read the answer from the config. |
| D14 | VCS host | A `VcsHost` trait. Version 0.1.0 has GitHub only, through `gh`. init asks: the account of the person or an organization. |
| D15 | Tools | A data catalog `assets/catalog/tools.toml`: how to find each tool, and how to install it on each system. Necessary: git, tmux, 1 AI agent CLI. Optional: gh, Docker, and the tools of the optional packs. init shows the install command and asks before it runs it. |
| D16 | Instruction files | `AGENTS.md` in each agent folder, with a 1-line `CLAUDE.md` (`@AGENTS.md`) next to it: Claude Code 2.1.346 does not read `AGENTS.md` with no `CLAUDE.md` (`docs/cli-checks.md`). Each agent folder gets both, because the CLI of a pane can change. A `CLAUDE.md` with text and no `AGENTS.md` becomes `AGENTS.md`. The skills are in `.claude/skills`, next to the skills of the repository, and `.agents/skills` is a link to it for the other 4 CLIs. Git does not see the link (`.git/info/exclude`). S7a changed the direction of the link (answer of the maintainer, 2026-12-12): a repository can have its own `.claude/skills` folder, and a link cannot take its place. |
| D17 | Writing rule | The Simplified Technical English rule for the agents is an option of init: `ste` in `[agents]` of `loopness.toml`. The default is on. |
| D18 | Guards | A general "protected commands" guard is a later idea. It is not in version 0.1.0. |
| D19 | Commits | The author of each commit is the person who runs the session. No AI attribution line. Each session: 1 branch `s<n>-<topic>` and 1 pull request. The maintainer merges. |
| D20 | Repository | `Askpilot-AI-Number/loopness`. It is private until the tool is ready for public use (the maintainer, 2026-12-13). License: MIT. The leak scan runs before each push and in CI. |
| D21 | Install | Prebuilt binaries on GitHub Releases. A 1-line `install.sh` for macOS, Linux and WSL. `install.ps1` for Windows: it checks WSL2 and runs the installer in it. A Homebrew package. `cargo install loopness`. |
| D22 | Optional packs | Version 0.1.0 has 4 packs: Sentry fix, release status, Linear tasks, LangSmith fix. Each pack is off until a person turns it on (`loopness pack on`), and it reads its vendor values from the config (`[packs.<pack>]`, `loopness pack show`). The Architect asks for a missing value at the first use, and writes it with `loopness pack set` (the maintainer, 2026-12-13). The service skills of Sentry and LangSmith go only into the services of the pack. `loopness release status` collects the data of the release status, with no bash script (D1). |

## Not in version 0.1.0

- A native Windows backend (D3).
- VCS hosts other than GitHub (D14).
- The general "protected commands" guard (D18).
- A skill that makes skills.
