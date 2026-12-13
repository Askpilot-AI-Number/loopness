# Scenarios: the sample project

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case. The test is in `tests/sample.rs`. It needs `sh` and git, so it runs on Linux and macOS.

- **The sample project** (`examples/sample/`) is the project of the end-to-end check (S11). It has 3 services, each with 1 function and its tests:

  | Service | Language | Exec mode | CLI of its agent |
  |---|---|---|---|
  | `billing` | Rust | `host` | Grok Build |
  | `web` | TypeScript | `compose-run` (`node:lts`) | Mistral Vibe |
  | `api` | Python | `docker-exec` (`sample-api`) | Antigravity CLI |

  The Architect uses Claude Code, and `codereview` uses Codex. So each of the 5 CLIs has an agent.
- **`sh scripts/sample.sh <folder>`** makes it. It is a script for development, not a part of loopness at run time (D1). It first checks the program and the git user. Then it copies the sources, makes a bare `origin` for each service with `main` and `develop`, and runs `loopness init` with `examples/sample/answers.toml`. Then it sets the CLI of `codereview`, and commits the files of loopness in each service. `LOOPNESS` gives the program, and `XDG_CONFIG_HOME` the folder of the registry.

## Scenarios

### SC273 — The sample project

Given an empty sandbox with git and a git user
When a person runs `sh scripts/sample.sh <folder>` with a relative path of the program in `LOOPNESS`
Then `<folder>/sample` is a project with the services `billing`, `web` and `api`, with their language, their exec mode, their container, the CLI of their agent and their checks
And `codereview` uses Codex, and each other agent with no CLI of its own uses Claude Code
And `<folder>/origins/<service>.git` has the branches `main` and `develop`, and its HEAD is `main`
And the folder of each service has no uncommitted file
And `loopness info` in the project shows the 3 services
And a second run with the same folder fails with the exit code 2
And with no git user (`user.useConfigOnly = true` and no name), the script fails with the exit code 2 before it makes the folder
