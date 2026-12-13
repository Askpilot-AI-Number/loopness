# The sample project

The project of the end-to-end check (S11): 3 small services, each with 1 function and its tests. Each of the 5 AI agent CLIs has an agent.

| Service | Language | Exec mode | CLI of its agent |
|---|---|---|---|
| `billing` | Rust | `host`: the commands run on your computer | Grok Build |
| `web` | TypeScript (vitest) | `compose-run`: each command in a new container `node:lts` of `web/compose.yaml` | Mistral Vibe |
| `api` | Python (pytest) | `docker-exec`: the commands run in the container `sample-api` of `api/compose.yaml` | Antigravity CLI |

The Architect uses Claude Code, and `codereview` uses Codex.

## Make it

```sh
sh scripts/sample.sh /path/to/a/new/folder
```

The script copies the services, makes a bare `origin` for each service with the branches `main` and `develop`, and runs `loopness init` with `answers.toml`. `LOOPNESS` gives the program (the default is `loopness` of the `PATH`). `XDG_CONFIG_HOME` gives the folder of the registry of loopness: give a test folder if you do not want the sample in your registry.

## Before the loop

- `web` needs its packages 1 time: `docker compose run --rm web npm install` in the folder `sample/web`. git ignores the lock file that it makes.
- `api` needs its container: `docker compose up -d` in the folder `sample/api`. The container installs pytest at its start.
- `billing` needs the Rust toolchain on your computer, and `cargo-llvm-cov` for the coverage check.
- A CLI can ask a question at its first start. For example, Codex asks for a review of the hooks of loopness, and it can show the question of an update. Answer it in the pane: loopness types nothing into a question.
- On Linux, a container writes its files (`node_modules`, `coverage`, `__pycache__`) as the user `root`. Remove them with `sudo`, or with a command in the container.
