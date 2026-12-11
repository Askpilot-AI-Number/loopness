# Changelog

## 0.0.1 — not released

- The repository: the cargo skeleton with `loopness --version` and `loopness --help`.
- The documents: README, roadmap, architecture, the rules of the repository.
- The leak scan (`scripts/scan.sh`), its pre-push hook, and CI on Linux, macOS and Windows.
- `loopness doctor`. It checks the system, the tools, the git user, the GitHub account, Docker, the AI agent CLIs and the services of the project. It shows the install command of a missing tool. It changes nothing.
- The catalogs `assets/catalog/clis.toml`, `tools.toml` and `languages.toml`. The binary holds each file of `assets/`.
- The project config `.loopness/loopness.toml`, the lock file `.loopness/loopness.lock`, the render of a template and the sync with the lock rules (library only: `init` and `update` come in S2).
- The `Mux` trait with the tmux backend, and a test harness with a private tmux server and a fake AI agent CLI.
- `loopness init`. It asks for the project name, the git flow, the GitHub owner, the services, the exec mode of each service and the AI agent CLI. It can install a missing tool, and it can make a new service with `git init` and a GitHub repository. `--answers FILE` gives the answers, and `--dry-run` shows the plan only.
- The new keys of `loopness.toml`: `[git]`, `[vcs]`, `[agents]`, and `exec` and `container` for each service. loopness keeps the comments of the person when it writes the file.
- The project registry, and `loopness projects`.
- `loopness update` and `loopness diff`: the managed files of the project. In this version, the only managed file is `.loopness/.gitignore`.
- `loopness service add|list|remove`, `loopness info` and `loopness where AGENT`.
- The data of the 5 AI agent CLIs in `clis.toml`: the models, the efforts, the start command, the hook events, the status line and the screen marks. `docs/cli-checks.md` has each fact with its version and its date.
- A local CLI catalog `~/.config/loopness/clis.toml`: add a CLI, or change the values of a CLI.
- `loopness hook <cli>` and `loopness statusline <cli>`: they set the state, the number of prompts, the wait mark and the model of an agent pane, in about 5 ms.
- The hook files of Grok Build, Mistral Vibe and Antigravity CLI. `update` and `init` write them, keep the hooks of the person, and add them to `.git/info/exclude`.
- `loopness model AGENT`, and the model and effort questions of `init`. Each agent can have its own CLI, model and effort.
- `loopness`: it starts the tmux session of the project with the Architect pane, or attaches to it. `--project NAME`, `--no-attach` and `--stop`. 2 projects have 2 sessions on the same loopness tmux server.
- The title line of each pane: the agent, its CLI and its model.
- At the first run of a project, loopness types `/loopness-init` into the Architect pane after the input line of its CLI shows. It types nothing while the CLI asks a question. The skill comes in S7.
- `loopness pane open|close|list`. The pane of an agent runs its AI agent CLI. A new pane goes to a new column at the right, or to the bottom of the column with the fewest panes. The other panes keep the ratio of their sizes.
- `loopness position` and `loopness grid save|show|apply|undo`.
- loopness needs tmux 3.2 or newer. `doctor` shows a `fail` line for an older tmux.
- The buttons of the title line (tmux 3.7 or newer): close, minimize, zoom and move. The close button of the Architect closes the full session.
- The popups: a question with Yes and No, a refusal with the reason, and the move map. A popup stays until the person selects a button.
- `loopness pane minimize AGENT` and `loopness pane zoom AGENT`. With a tmux older than 3.7, these commands and `pane close`, `position` and `--stop` do the actions of the buttons.
- `loopness send AGENT TEXT`: the message goes as a bracketed paste, and loopness makes sure that the CLI took it. It types nothing into a pane that waits for a person, and the exit code tells the result (0, 3, 4, 5, 6).
- A first word `/<skill>` becomes the skill call of the CLI of the recipient, for example `$teamwork` for Codex.
- `loopness broadcast`, `loopness capture` and `loopness focus`.
- The loop log `.loopness/state/loop.log`: `loopness log` prints it, `loopness log TEXT` adds a line, and `loopness log --popup` shows it in a popup.
- `loopness exec`: a command for a service, on the computer (`host`), in its container (`docker-exec`), or in a new container of its compose service (`compose-run`).
