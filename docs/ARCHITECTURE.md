# Architecture

This file describes the design of version 0.1.0. Version 0.0.1 has only `src/main.rs`, `src/lib.rs` and `src/cli.rs`. Each session of [ROADMAP.md](ROADMAP.md) adds its modules. When a session changes the design, it changes this file in the same pull request.

## The 3 roles

| Role | Folder | What it does |
|---|---|---|
| The Architect | `.loopness/the-architect/` | Makes the plan and the scenarios, writes the task bundle, sends the work, opens the reviewers, keeps the board. It changes no code of a service. |
| A service agent | the folder of the service | Builds its part of a task bundle with tests. It reports DONE to the Architect and FIXED to the reviewer. It does not commit work that the Architect sent. |
| A reviewer | `.loopness/codereview/` | Reviews 1 change with a clean context. It runs the gate, sends findings, and reports REVIEW COMPLETE with SHIP or DO NOT SHIP. |

## The files of a project

```
<project root>/                 `loopness init` runs here
  .loopness/
    loopness.toml               the project: name, git flow, VCS owner, services, agent defaults, reviewers, packs
    loopness.lock               the hash of each installed file
    the-architect/              AGENTS.md, skills, tasks/, .board/
    codereview/                 AGENTS.md, skills, tasks/
    state/                      the agent list of the sessions, the pane grid, the initialized mark (git ignores it)
    works/<name>/               the state and the worktrees of a work (git ignores it)
  <service folders>             the AGENTS.md block, .agents/skills (role skills and the language pack), CLI settings
~/.config/loopness/             projects.toml (the project registry), the local CLI catalog, the defaults of the person
```

## The modules

| Module | Session | What it holds |
|---|---|---|
| `src/main.rs` | S0, S3 | The fast path for `hook` and `statusline`, then the command line |
| `src/cli.rs` | S0 | The definition of the command line (clap) |
| `src/config/` | S1 | `loopness.toml`, the global project registry, the lock file |
| `src/catalog/` | S1 | The CLIs, the tools and the languages: embedded TOML files, and the local files of the person |
| `src/detect/` | S1 | The system, the tools, the git and GitHub identity, the languages, Docker; `doctor` |
| `src/assets/` | S1 | The embedded skills and templates, the render of a template, the sync with the lock file |
| `src/mux/` | S1 | The `Mux` trait and the tmux backend |
| `src/init/` | S2 | The questions, the plan and the apply step of `init`; `update` |
| `src/vcs/` | S2 | git, and the `VcsHost` trait with the GitHub backend |
| `src/agentcli/` | S3 | The runtime adapter and the setup adapter of each AI agent CLI; `model` |
| `src/session/` | S4, S8, S9 | The launcher, the layout, the panes, the reviewers, the works |
| `src/ui/` | S4 | The title-line buttons and the popups |
| `src/messaging/` | S5 | `send`, `broadcast`, `capture`, the loop log |
| `src/exec/` | S5 | The exec modes: host, docker-exec, compose-run |
| `src/board/` | S6 | The board model, its commands and its pane |
| `src/review/` | S8, S10 | The gate, the review runner, the review box, the review numbers, the CRAP score |
| `assets/skills/` | S7, S8, S10 | The skills of the Architect, of a service and of a reviewer; the language packs; the optional packs |
| `assets/templates/` | S7 | The `AGENTS.md` blocks |
| `assets/catalog/` | S1 | `clis.toml`, `tools.toml`, `languages.toml` |

## Design rules

1. **The multiplexer is behind a trait.** Only `src/mux/` runs `tmux`. Each other module uses the `Mux` trait. loopness runs its own tmux server (`tmux -L loopness`).
2. **An AI agent CLI is data first.** `assets/catalog/clis.toml` holds the program, the flags for the model and the effort, the models, the effort levels, the skills folder, the marks of its screen and its hook events. An adapter has code only for a behavior that data cannot describe.
3. **A pane has its state in tmux pane options.** The hook of each CLI sets them: the state (busy or idle), the number of prompts, and a mark when the CLI waits for a person. No command reads a state file for them.
4. **A message has a delivery check.** `send` looks at the pane before it types. It types nothing into a pane that waits for a person. After Enter, it makes sure that the CLI took the message. The exit code tells the result.
5. **An installed file is the same in each project.** A skill has no absolute path and no value of a session. `loopness info` and `loopness where` give the values at run time. So `loopness update` can replace a skill, and a worktree needs no changed copy.
6. **The project owns its facts.** The service profile in `loopness.toml` and the `local.md` files hold the commands, the rules and the scope of each service. `loopness update` never changes them.
7. **The update rule.** `loopness.lock` holds the hash of each installed file. A file that nobody changed gets the new version. A file with a local change stays, and loopness shows the difference and asks.
8. **No language in the code.** The gate runs the commands of the service profile and reads standard report formats. A language pack is text and data.
9. **The hot path.** `loopness hook` and `loopness statusline` run on each tool call of a CLI. `main` sends them on a fast path: no full parse of the command line, no load of the project config, 1 tmux call.

## The protocol words

The agents use these words in their messages. The commands and the skills read them, so they do not change.

| Word | From | To | Meaning |
|---|---|---|---|
| `/teamwork <bundle>` | the Architect | a service agent | Build your part of this task bundle. |
| `DONE` | a service agent | the Architect | The build is complete. The report has fixed lines: summary, tests, scenarios, deviations. |
| `BLOCKED` | a service agent | the Architect | An open question stops the work. |
| `/codereview <scope>` | the Architect | a reviewer | Review this change. |
| `FIXED` | a service agent | the reviewer | The findings are corrected. |
| `REVIEW COMPLETE` | the reviewer | the Architect | The review is complete. The verdict is `SHIP` or `DO NOT SHIP`. |

## The task bundle

1 folder in `.loopness/the-architect/tasks/` for 1 piece of work:

| File | What it holds |
|---|---|
| `scenarios.md` | The rules and the scenarios (Given / When / Then), each with an ID and an owner service |
| `CONTRACT.md` | What the services agree on: the interfaces between them. It wins over each other file. |
| 1 task file for each service | The context, the requirements, the scenarios of the service, the dependencies |
| `.communication.md` | The log of the agents: plans, reports, findings |
