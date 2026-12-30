# Architecture

This file describes the design of version 0.1.0. The column "Session" of [The modules](#the-modules) tells which session of [ROADMAP.md](ROADMAP.md) adds each module. When a session changes the design, it changes this file in the same pull request.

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
    the-architect/              AGENTS.md, skills, tasks/
    codereview/                 AGENTS.md, skills, tasks/
    state/                      the board and its archive, the loop log, the pane grid, the workspace, the initialized mark (git ignores it)
    works/<name>/               a work (git ignores it): state/ (its board, its loop log, its grid, its workspace) and tree/ (a git worktree of each repository, in the layout of the project)
  <agent folder>                the Architect, codereview or a service:
    AGENTS.md                   the managed block of the role, with the CLI table and the writing rule
    CLAUDE.md                   1 line: @AGENTS.md (Claude Code reads CLAUDE.md)
    .claude/skills/             the skills of the role, next to the skills of the person
    .claude/skills/<skill>/local.md   the rules of the repository for that skill (the project owns it)
    .agents/skills              a link to ../.claude/skills for the other CLIs, in .git/info/exclude
    <hook file of a CLI>        S3, in .git/info/exclude
~/.config/loopness/             projects.toml (the project registry), the local CLI catalog, the defaults of the person, gates/ (the places of the gates)
```

## The modules

| Module | Session | What it holds |
|---|---|---|
| `src/main.rs` | S0, S3 | The fast path for the hook program and the status line program, then the command line |
| `src/access.rs` | | Who can run a command: a person, an agent or a program of Loopness (`docs/scenarios/access.md`). `main.rs` asks it before clap reads the command line |
| `src/cli.rs` | S0 | The definition of the command line (clap) |
| `build.rs` | S1 | Puts each file of `assets/` into the binary |
| `src/config/` | S1, S2 | `loopness.toml` and the lock file (S1); the edit that keeps the comments of the person, and the global project registry (S2) |
| `src/catalog/` | S1, S3 | The CLIs, the tools and the languages: embedded TOML files (S1), and the local files of the person (S3). It also reads the model cache of a CLI: the model list of the account of the person, and the file of Mistral Vibe that hides models of that list. For a CLI with a model command, it reads the kept list of `src/board/models.rs`. The hook program and the status line program read no model list (rule 11 of `AGENTS.md`) |
| `src/detect/` | S1 | The system, the tools, the git user, the GitHub account and its organizations, the AI agent CLIs, the languages, Docker; `doctor` |
| `src/assets/` | S1 | The embedded skills and templates, the render of a template, the sync with the lock file |
| `src/mux/` | S1 | The `Mux` trait and the tmux backend |
| `src/init/` | S2, S7a, S15 | The plan and the apply step of `init`; the questions of its form, whose answers become the data of an answers file (`questions.rs`, S15); the defaults with no terminal (`ask.rs`); `update` and `diff`; the managed files, blocks and links of each agent folder, and the CLI table (`managed.rs`, S7a) |
| `src/project.rs` | S2 | `info`, `where`, `projects`, `service add\|list\|remove` |
| `src/pull.rs` | | The commands of the Architect for the pull request of a service: show it, and merge it. The merge refuses a pull request that did not pass (`docs/scenarios/ship.md`) |
| `src/output.rs` | S2, S14 | The output of the commands: plain text with a pipe and in the pane of an agent, or the banner, the marks and the colors in the terminal of a person. `main.rs` starts it before the command runs. A question at the start of a session starts it in `session/`. Each write to the standard output goes through its writer `Stdout` (rule 14) |
| `src/process.rs` | | The start of a process: `start`, `output` and `status` (rule 15) |
| `src/statefile.rs` | S6a | The writes of the state files: replace, append and lock (rule 16). It also has the lock file between the commands of a project: the messages, and the changes of the board |
| `src/vcs/` | S2 | `git init`, and the `VcsHost` trait with the GitHub backend: the account and its organizations, a new repository, the pull request of a branch with its checks, and its merge |
| `src/agentcli/` | S3, S11b | The start command, the hook program and the status line program, the screen of a pane, the hook files and the rules files (S11b: Codex), the model label, `model`. `approval.rs` decides if the hook answers a question of Codex in place of the person, and `shell.rs` is its strict reader of a shell command (SC653 to SC665) |
| `src/session/` | S4, S8a, S9a, S9b | The launcher, the first run, the layout tree, the commands of the panes, the move of a pane and the saved grid (S4); the reviewer panes and their scheduled close (`reviewer.rs`, S8a); the works: `work open\|close\|remove\|sync\|list`, the folders and the state of a work (`work.rs`, S9a); the events of a sync, the sync at the start of a work and the facts of the close popup (`work.rs`, S9b); the workspace of a session and its watcher (`workspace.rs`), and the restore (`restore.rs`) |
| `src/ui/` | S4b, S6b, S8d, S9b | The title-line buttons and their tooltips (`buttons.rs`), the frames, the answers and the scroll of the popups (`dialog.rs`), the CLI, model and effort popup (`model.rs`), the program in a popup and the call of a popup (`mod.rs`), the reviewers popup (`reviewers.rs`, S8d), the live view of a sync and the sync popup (`sync.rs`, S9b), the close popup of a worktree (`worktree.rs`, S9b), the live popup of a wait of the board (`wait.rs`: it reads `waits.json` and `board.json`, and it never asks GitHub for the checks), the question form with its rows and keys (`form.rs`, S15), and the loop of the form and the question with yes or no (`mod.rs`, S15) |
| `src/messaging/` | S5 | The message commands, the read of a pane and the change of the active pane (`send.rs`), the ship rules: who can send a ship dispatch, which skills only a person starts, and which task can get the status `pr` (`ship.rs`), the loop log (`log.rs`) |
| `src/exec/` | S5, S8b | The exec modes: host, docker-exec, compose-run. `exec::command` builds the command of a service for the agents and for the gate (S8b) |
| `src/board/` | S6a, S6b, S9b | The board file and its commands, the commit check of a SHIP task (`mod.rs`), the watch of the pull requests of the `pr` tasks (`pull.rs`), the messages to the Architect that wait, and the 1 place that sends them (`messages.rs`), what the board waits for (`waits.rs`: the reads in the memory of the pane, `waits.json` in the state folder for the popup, and the rows of the section `WAITS`), the stuck reviewers, their message and the last work of each service with a review (`idle.rs`), the lines and the tooltips of the pane (`frame.rs`), the git state and the fetch (`git.rs`), the program of the board pane (`pane.rs`), the version check (`version.rs`), the model check (`models.rs`: the model command of a CLI in the background, and its kept list); the worktree rows, the work rows and the 2 cells of a work (S9b) |
| `src/review/` | S8b, S8c, S8d, S10a | The gate (`gate.rs`) and the locations in the output of a tool (`forms.rs`, S8b); the queue of the gates of the computer (`queue.rs`); the start of a review, the runner of parts mode (`parts.rs`) and the review box (`boxes.rs`, S8c); the review events and `review numbers` (`numbers.rs`), and the task index (`index.rs`, S8d); the CRAP check of the gate: the CC of each function with tree-sitter and the rules of `languages.toml` (`complexity.rs`), the 4 coverage formats (`coverage.rs`), the rows, ΔCC and the table (`crap.rs`, S10a) |
| `src/packs/` | S10b | The optional packs: `pack list\|show\|on\|off\|set` and the check of `[packs.<pack>]` (`mod.rs`), and the data of the pack `release-status` (`release.rs`) |
| `assets/skills/` | S7a, S7b, S7c, S8a, S10b | The skills of the Architect (S7a, and `loopness-init` with its `pack-template.md` in S7c), of a service (S7b), the shared skills of both (`shared/`, S7b), the skills of a reviewer (`codereview/`, S8a), the skills of the optional packs (`packs/<pack>/architect\|service/`, S10b) |
| `assets/packs/` | S7c | The curated language packs. `pack` of a language in `languages.toml` selects 1, and a service gets it as its skill `language-pack` |
| `assets/templates/` | S1, S7a | `.loopness/.gitignore`; the `AGENTS.md` blocks of the 3 roles and the writing rule (`agents/`) |
| `assets/catalog/` | S1, S3, S7a, S10a, S10b | `clis.toml`, `tools.toml`, `languages.toml`, and `packs.toml` (S10b: the optional packs, their values, their skills and the data of the release status). `clis.toml` has the models, the efforts, the start templates, the hook rules, the status line keys and the screen marks of each CLI (S3). Each fact is in `docs/cli-checks.md`. S7a adds the skills home, the features of the CLI table, the capabilities and the instruction file of each CLI. `[commands]` has the commands that run with no question, and `[tools]` has the tools of the loop, 1 time for all CLIs (D23). `[clis.approval]` has the hook event of a question and its answer. S10a adds the rules of the CC of each curated language (`[languages.complexity]`), with each fact in `docs/pack-checks.md`. |
| `src/selfupdate.rs` | S12a | `self-update`: the newest version from the tags (`board/version.rs`), then the installer of that release with `curl` and `sh`. A program of Homebrew or of cargo gets its update command |
| `src/offer.rs` | | The update offer at the start of a session: the version check with a limit of 3 seconds, the question, and the installer of `selfupdate.rs`. Then the new program takes the place of the process, with the same arguments and the same process ID. `LOOPNESS_RESTARTED` has that ID, so the new start asks no second question |
| `dist-workspace.toml`, `.github/workflows/release.yml`, `install.sh`, `install.ps1`, `uninstall.sh` | S12a, S14 | The config of `dist` and the release workflow that `dist generate` writes from it, the install command, the installer for WSL, and the uninstaller. `docs/release.md` has the facts and the steps of a release |
| `examples/sample/`, `scripts/sample.sh` | S11a | The sample project of the end-to-end check, and the script that makes it with bare origins and `loopness init`. A script for development: it is not a part of Loopness at run time (D1) |

## The files of Loopness

`.loopness/loopness.toml`, the keys of S1 and S2. Each later session adds its keys. A key that Loopness does not know is an error. A `schema` that is higher than the schema of the installed Loopness tells the person to update Loopness. The project owns the file: Loopness writes it with `toml_edit`, so the comments of the person stay.

```toml
schema = 1

[project]
name = "my-project"       # lower case letters, digits and `-`

[git]                     # decision D13
flow = "integration"      # "trunk" or "integration"
release = "main"          # the release branch; in the trunk flow, the only branch
integration = "develop"   # only with flow = "integration"
ship = "person"           # optional: who ships the work after the verdict SHIP: "person" (the default), "ask" or "auto". `loopness --ship` gives 1 session a different way: the session option `@loopness-ship`

[vcs]                     # decision D14; only when gh has an account
host = "github"
owner = "my-account"      # the account or an organization of a new repository

[agents]                  # the default of each agent
cli = "claude"            # a key of assets/catalog/clis.toml
model = "claude-opus-5-6" # used only by the agents with the same CLI
effort = "high"
ste = true                # decision D17: the blocks have the rules of Simplified Technical English

[agents.architect]        # optional; also [agents.codereview], which each reviewer pane uses
model = "claude-fable-5-2"

[reviewers]               # optional
mode = "solo"             # "solo" (the default) or "parts": 4 part sessions at the same time
small_diff_lines = 80     # a change with fewer changed lines gets solo mode
part_timeout_minutes = 60 # the most time of a part
gate_limit = 2            # the most gates of the computer that run their tests at the same time; 0: no limit
idle_minutes = 30         # a reviewer that is idle for this time with no report gives `REVIEWER IDLE`; 0 turns the check off

[reviewers.parts.tests]    # optional: the CLI, the model and the effort of 1 part (`codereview.tests`)
model = "claude-haiku-5-5" # a value that is not here comes from [agents.codereview]

[crap]                    # optional: the CRAP check of the gate (S10a)
limit = 10                # a function with a CRAP score above the limit gets the mark `!`; the default is 10

[packs.sentry]            # optional: a pack of assets/catalog/packs.toml (S10b)
on = true                 # `loopness pack on|off`; `loopness update` installs or removes its skills
organization = "acme"     # a value of the pack: `loopness pack set sentry organization acme`

[packs.sentry.projects.api]   # a value for each service and environment
prod = "api-prod"

[[services]]
name = "api"              # not `architect` or `codereview`
path = "api"              # `.` or a relative path with no `..`
exec = "compose-run"      # decision D12: "host", "docker-exec" or "compose-run"
cli = "codex"             # optional: cli, model and effort of the agent of the service
container = "api"         # only with docker-exec (the container) or compose-run (the compose service)
language = "python"       # optional: a key of languages.toml. It selects the language pack (decision D10)
work_copy = [".env"]      # optional: the ignored files that a new worktree of a work gets from the service folder

[services.checks]         # optional: the service profile (decision D11). `loopness service set` writes it
lint = "uv run ruff check ."
format = "uv run ruff format --check ."   # a check: it changes no file
types = "uv run mypy src"
tests = "uv run pytest"
coverage = "uv run pytest --cov=. --cov-branch --cov-report=xml"
coverage_report = "coverage.xml"          # the file of the coverage command: the CRAP check reads it (S10a)
```

The registry `$XDG_CONFIG_HOME/loopness/projects.toml`, else `~/.config/loopness/projects.toml`, has the name and the absolute root of each project on the computer. A name belongs to 1 root.

The kept model lists are in the folder `model-lists/` next to the registry: 1 file `<CLI>.json` for each CLI with a `[clis.model_command]`, for example Antigravity CLI. Loopness writes it with a temporary file and a rename. A file that Loopness cannot read has no effect, and the next check writes it again.

```json
{
  "good": 1797957248,
  "run": 1797957248,
  "models": [{ "id": "gemini-helium", "efforts": ["high", "low"] }]
}
```

- `good` is the time of the last good run, and `run` the time of the last run, in seconds since 1970. Loopness writes `run` before it starts the command, so 2 sessions do 1 run. After a failed run, `run` is newer than `good`, and the models stay.
- The next run comes 1 day after a good run, and 1 hour after a failed run.
- A small process of Loopness starts the command with no terminal. It stops the command and its children at the limit, and when the board pane closes.

The places of the gates (`src/review/queue.rs`) are in the folder `gates/` next to the registry. A gate that runs tests holds a lock of the system on 1 file `place-<n>.lock`, and the system releases it when the process ends. The lock of `turn.lock` lets only 1 gate at a time count the places and take 1. No gate blocks on a lock: it tries again, so the stop of a review also ends a gate that waits for `turn.lock`. The files are empty, and they stay: a file that goes while a gate opens it gives 2 gates the same place.

The answers file of `loopness init --answers FILE` has the keys of `loopness.toml` that the person gives, and an `[init]` table: `install` (the keys of the tools and CLIs to install), `new_services`, `github` and `visibility`.

```toml
[init]
github = true            # optional: the default of each item with no `github` of its own
visibility = "public"    # optional: `private` is the default
new_services = [
  "api",                                # uses `github` and `visibility`
  { name = "web", github = "private" }, # its own answer: "no", "private" or "public"
  { name = "jobs", github = "no" },
]
```

`init` changes nothing before it checks its plan. The installs, the new folders, the GitHub repositories and the files are steps of the apply step. If `gh repo create` fails, `init` removes the new folder and writes no config.

`.loopness/loopness.lock`. Loopness writes it at each sync. Git keeps it, so it has no absolute path. The paths are relative to the project root, with `/`, in path order. The hash is SHA-256.

```toml
# loopness writes this file. Do not change it.
loopness = "0.1.0"   # the version of the last sync

[files]
".loopness/the-architect/.claude/skills/product/SKILL.md" = "<sha256>"

[blocks]
"api/AGENTS.md" = "<sha256>"   # the managed block in the file, not the full file
```

The sync (`src/assets/sync.rs`) has 2 steps. `plan` compares the package with the project and changes nothing. `apply` writes the files and the lock entries. For a changed target, the caller gives the decision: keep or replace. A lock path must be relative, with no `..`: git keeps the lock file, and the sync deletes the files that the package removed. A file with a block that is not complete stops the plan. A template token is `{{loopness:name}}`.

## Design rules

1. **The multiplexer is behind a trait.** Only `src/mux/` controls a tmux server. Each other module uses the `Mux` trait. (`doctor` runs `tmux -V` only to read the version.) Loopness runs its own tmux server (`tmux -L loopness`). The server reads the `~/.tmux.conf` of the person, then Loopness sets its own options. `LOOPNESS_TMUX_SOCKET` and `LOOPNESS_TMUX_CONFIG` give a different server name and a different config file: the tests use them. Each pane gets the 2 variables, so a command in a pane uses the same server. Loopness needs tmux 3.2 or newer.
2. **An AI agent CLI is data first.** `assets/catalog/clis.toml` holds the program, the flags for the model and the effort, the models, the file or the command with the model list of the account, the effort levels, the skills folder, the marks of its screen and its hook events. An adapter has code only for a behavior that data cannot describe.
3. **A pane has its state in tmux pane options.** The hook of each CLI sets them: `@loopness-state` (busy or idle), `@loopness-idle-since` (the time of the end of the last turn), `@loopness-prompts` (the number of prompts), `@loopness-waiting` (1 when the CLI waits for a person), `@loopness-cli-session` (the ID of the main CLI session, at the key of `[clis.resume]`). The status line command sets `@loopness-model`. The launcher sets `@loopness-agent`, `@loopness-cli` and `@loopness-title` (the title line). No command reads a state file for them. A hook acts only in a pane with `LOOPNESS_CLI` equal to its CLI, so the hooks of 1 CLI that a different CLI reads change nothing.
4. **A message has a delivery check.** The send command looks at the pane before it types. It types nothing into a pane that waits for a person. It looks again directly before each Enter: a dialog that came after the text gets no Enter, and the message is not delivered (the exit code 3). A mark of a dialog in the typed text is not a dialog. After Enter, it makes sure that the CLI took the message. The exit code tells the result. The exit code 7 tells that the ship rules refused the message, and that nothing was typed: a ship dispatch that does not meet its conditions, or a git skill that only a person starts (`docs/scenarios/ship.md`). These rules read the skill call in the form of each CLI of the catalog. A message to all the agents gets the same exit code for the 2 cases: a ship dispatch goes to 1 service.
5. **A skill is the same in each project.** A skill and a block have no absolute path and no value of a session. `loopness info` and `loopness where` give the values at run time. So `loopness update` can replace a skill, and a worktree needs no changed copy. A block has only the CLI table of the catalog and the writing rule of the project.
6. **The project owns its facts.** The service profile in `loopness.toml` and the `local.md` files hold the commands, the rules and the scope of each service. `loopness update` never changes them.
7. **The update rule.** `loopness.lock` holds the hash of each installed file. A file that nobody changed gets the new version. A file with a local change stays, and Loopness shows the difference and asks.
8. **No language in the code.** The gate runs the commands of the service profile and reads standard report formats. A language pack is text and data. The CRAP check has 1 match from a grammar key to its tree-sitter crate: a grammar is code. The node kinds of each language are data in `languages.toml`. The code reads only the field names that each grammar of Loopness has: `name`, `body`, `type`, `value`, `right`, `key`, `left` and `pattern`.
9. **The board is a side pane.** The board pane is at the right of the Architect pane, and it has no agent: the message commands and the list of the panes do not see it. The layout rules treat the Architect and the board as 1 cell. The board is not a column and not a place of the move map, and the Architect does not move while the board is open. The board file is in `state/`: a tracked board file makes a service with the path `.` dirty, and the commit check of a SHIP task needs a clean folder.
10. **The hot path.** The hook program and the status line program run on each tool call of a CLI. `main` sends them on a fast path: no full parse of the command line, no load of the project config, 1 tmux call. Measured in S3 (release build, tmux 3.7c, macOS): about 5 ms for each call, with the start of the process and the tmux call. Only a question of Codex for a command that the reader accepts needs a second tmux call and the rules files: 10.5 ms in place of 6.6 ms (2026-12-30, release build, tmux 3.7c, macOS).
11. **A work is a session of its own.** `Project` has its work: the session `<project>-<work>`, the state folder `works/<work>/state/`, and the code root `works/<work>/tree/`. A service folder is the code root and the path of the service, so each command finds the worktree in a work. The Architect and codereview keep their main folders. A pane and a job of a work have `LOOPNESS_WORK`, and the session has `@loopness-work` for the buttons. A pane and a job of the main session have an empty `LOOPNESS_WORK`: tmux 3.7c gives a `run-shell` job the environment of a session. A folder in the code root gives its work too. A work session can have the name of the main session of a different project, so Loopness acts on a session only when its `@loopness-root` is the root of the project. `work close` reads the worktrees from the folders of the code root, not from the config, and it removes nothing of a person: an uncommitted file, or a commit of the HEAD or of the branch that no other branch and no remote has.
12. **The workspace is the state of a session.** `workspace.json` in the state folder of the session holds each pane, the layout tree in the form of `grid.json`, the zoom and the focus, with no secret. A watcher job of the tmux server writes it every 2 seconds when it changed, because a reboot ends the server with no stop command. It starts directly after the session, so a start that stops early has it too. It writes only after the start set the session option `@loopness-ready` (each pane is open and has its place), or after 5 seconds, when it sets the option itself: a workspace of half a start loses panes at the next restore. A stop before that option does not change the workspace. It ends with its session: it compares the PID of the tmux server and the session ID, because a new server starts its IDs at `$0` again. A stop writes the workspace first, and its write is the last: the stop holds the lock `workspace.lock` until the session ended, and the watcher writes only with the lock and while its session runs. A stop waits 2 seconds at most for the lock. A start with no session restores it: the panes at their places, scaled to the window, and each CLI with its resume arguments from `[clis.resume]`. The restore takes the CLI, the model, the effort and the folder from the config, as a new pane does.
    - **The reviewers.** The leads open first, then the boxes and the parts: a reviewer comes back only with its lead. A review box starts its program after the layout, because its program changes the height of its pane. Each pane gets its options of the review back, and a scheduled close starts again.
    - **The runner of parts mode** continues from `state.json` of the review folder. A complete step keeps its result, and a gate that ran at the stop starts again. A part that worked at the stop has the option `@loopness-review-continue` until the runner tells it to continue. A part whose CLI session did not resume gets its prompt again.
    - **The old runner.** A job of tmux 3.7c lives after the end of its session. So the runner compares the session as the watcher does. When its session ended, it stops its gate and ends, and it changes no state and sends no message. The new runner waits for its lock (`.runner.lock` in the review folder), so 2 gates of 1 service never run at the same time. The message of the end of a review stays in `message.txt` until the lead got it.
13. **The workspace file is input.** A person or a repository can change it, and also a review folder with its `state.json`, and the board file. A review continues only in a folder under `tasks/` of codereview (the real path, with no symbolic link in the folder), with a `state.json` of that lead, that folder and services of the config. Else the reviewer comes back with a note and with no review folder. A lead comes back only with a name that a new reviewer can have, a part only with the name `<lead>-<part>`, and an option of a review only on its kind of pane. A session ID goes to a CLI only with letters, digits, `-` and `_`, and with no `-` at its start: else it can be a flag. The hook has the same check, and it takes an ID only from the main session of the CLI, not from a subagent. A CLI whose session does not resume starts again with a new session. `@loopness-worked` marks each agent that worked at the stop until the Architect gets `RESTORED`, so a second stop does not lose it.
    - **The board file.** The text of a message that waits comes from `board.json`, and the board types it to the Architect with no check of the text. A repository that has this file in git also has the instructions of the agents (`AGENTS.md`, the skills), so it gets no new power.
14. **A closed output does not stop a command.** Only `src/output.rs` prints: `println!` and `eprintln!` stop the program when the output is closed. The lints `clippy::print_stdout` and `clippy::print_stderr` refuse them in `src/`. SIGPIPE stays ignored, because its default action stops the command in the middle of its work. The hook program prints only the answer that permits a command (SC653).
    - **A closed output** is a reader that ended, or a terminal that went away (EIO on a character device, on macOS and on Linux). The writer `Stdout` writes nothing more and gives no error text. The command does its full work and keeps its exit code. A closed error output has the same behavior.
    - **Each other write error**, for example a full disk, does not stop the work. The command tells the error 1 time on the error output. Its exit code is 2 when the work gives 0.
15. **1 thread at a time starts a process.** Each start goes through `src/process.rs`. On macOS, Rust 1.100.1 makes a pipe in 2 steps, and a process that an other thread starts between them keeps the pipe open. A lock covers the start only, not the run. The lint `clippy::disallowed_methods` (`clippy.toml`) refuses `spawn`, `output` and `status` of `Command` in all other files of `src/` and `tests/`. It refuses `std::io::pipe` too: that pipe has no lock. A command gets its pipe from `Stdio::piped` and `process::start`. The tests of 1 file run as threads of 1 program, so they have the same race. A call that replaces the program (`attach-session` of tmux) needs no lock.
16. **1 module writes the state files.** A state file is a file that only loopness writes: each file of a state folder, the files of loopness in a review folder, the report of the gate, and the index of the reviews (`docs/scenarios/state.md`). Each write goes through `src/statefile.rs`. The cause: a cloned repository can have a symbolic link in the place of a state file, and a write through it changes a file of the person outside the project.
    - **The 3 writes.** `replace` uses a temporary file and a rename, `append` does 1 write in append mode, and `open_lock` and `LockFile` make a lock. None of them follows a symbolic link at the file or at its temporary file.
    - **A state file that is a link.** loopness removes the link and makes its own file, and the loop log gets 1 line. It never changes the target, and it does not copy its text. So code that reads a state file, changes it and writes it calls `own` before the read.
    - **What stays as it is:** a linked folder, and each file that a person can link on purpose: `CLAUDE.md`, `AGENTS.md`, `loopness.toml`, `loopness.lock`, the skills and the files of `~/.config/loopness/`.
    - **`runner.log`** is the 1 state file that the module does not write: the shell of a tmux job adds to it. The start of a review removes the old file first, and a restore refuses a review folder with a link.
    - The test of SC611 finds a write outside the module. Its list has each allowed place with its cause.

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
| `COMMITTED <service>: <commit> <subject>` | the board | the Architect | The person committed the work of a SHIP task. The task is done on the board. |
| `PUSHED <service> — <URL of the pull request>` | a service agent | the Architect | After a ship dispatch (`/shiploop`), the service committed the work, pushed the branch and opened the pull request. |
| `CHECKS PASSED <service>: pull request <n>, <k> checks. Board item <id>.` | the board | the Architect | Each check of the pull request ended with a success, a skip or a neutral result. |
| `CHECKS FAILED <service>: pull request <n>: <check>, <check>. Board item <id>.` | the board | the Architect | Each check ended, and the named checks did not pass. |
| `CHECKS NONE <service>: pull request <n> has no check. Board item <id>.` | the board | the Architect | The pull request has no check 120 seconds after the board saw its head commit for the first time. |
| `MERGED <service>: pull request <n>, not by the loop. Board item <id>.` | the board | the Architect | A person merged the pull request. The task keeps the status `pr` until the Architect runs the merge command. |
| `REVIEWER IDLE <reviewer>: idle for <n> minutes, and its review is not complete. Services: <service> (idle).` | the board | the Architect | The reviewer sent no report, and nothing worked for its review for `[reviewers] idle_minutes`. The Architect gets it 1 time for each idle period. 2 reviewers at the same time give 1 message with 2 lines. |
| `RESTORED <session>: <agent>, <agent> worked at the stop.` | loopness | the Architect | After a restore: the named agents had the state `busy` at the stop. Their work stopped with the session. A part of a review has the name `<reviewer>/<part>`, for example `codereview-api/tests`. loopness types it after the CLI of the Architect is ready, only when the list has 1 name or more. |
| `REVIEW RESTORED — continue your part. The session stopped and started again.` | the runner | a part | After a restore: the part worked at the stop, and its result is not complete. The part continues its work. It gets the message 1 time, in an empty input line. |

## The task bundle

1 folder in `.loopness/the-architect/tasks/` for 1 piece of work:

| File | What it holds |
|---|---|
| `scenarios.md` | The rules and the scenarios (Given / When / Then), each with an ID and an owner service |
| `CONTRACT.md` | What the services agree on: the interfaces between them. It wins over each other file. |
| 1 task file for each service | The context, the requirements, the scenarios of the service, the dependencies |
| `.communication.md` | The log of the agents: plans, reports, findings |
