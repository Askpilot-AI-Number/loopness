# Changelog

## 0.0.1 — not released

- The repository: the cargo skeleton with `loopness --version` and `loopness --help`.
- The documents: README, roadmap, architecture, the rules of the repository.
- The leak scan (`scripts/scan.sh`), its pre-push hook, and CI on Linux, macOS and Windows.
- `loopness doctor`. It checks the system, the tools, the git user, the GitHub account, Docker, the AI agent CLIs and the services of the project. It shows the install command of a missing tool. It changes nothing.
- The catalogs `assets/catalog/clis.toml`, `tools.toml` and `languages.toml`. The binary holds each file of `assets/`.
- The project config `.loopness/loopness.toml`, the lock file `.loopness/loopness.lock`, the render of a template and the sync with the lock rules (library only: `init` and `update` come in S2).
- The `Mux` trait with the tmux backend, and a test harness with a private tmux server and a fake AI agent CLI.
