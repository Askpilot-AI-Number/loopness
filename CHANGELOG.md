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
