# The Linux check

CI builds Loopness and runs its tests on Ubuntu (x86_64) for each pull request. Session S11a also ran the check below in a Linux container on arm64, with the binary and the sample project, on 2026-12-13.

## The container

`docker run --rm -e LANG=C.UTF-8 -v <a copy of loopness>:/work rust:latest`, then `apt-get install tmux git procps`.

| Part | Version |
|---|---|
| System | Debian GNU/Linux 13 (trixie), Linux aarch64 (Docker 29.8.0 on macOS) |
| Rust | rustc 1.100.1, cargo 1.100.1 |
| tmux | 3.5a |
| git | 2.47.3 |

## The results

| Step | Command | Result |
|---|---|---|
| Build | `cargo build --locked` | It builds, also the tree-sitter grammars (C). |
| Tests | `cargo test --locked --no-fail-fast -j 2` | 276 tests pass. |
| doctor | `loopness doctor` | `linux aarch64`, `apt`, git and tmux found; gh and Docker not found (optional). |
| Sample | `sh scripts/sample.sh /tmp/s` | The project with the 3 services and the bare origins. |
| Session | `loopness init --done`, then `loopness --no-attach`, with the fake Claude Code of the tests in a local CLI catalog | The session runs; `pane list` shows the Architect and the 4 other agents. |
| Board | `loopness board add billing "Check the total" -s planned`, then `board list` | The task B1 in PLANNED. |
| Gate | `loopness gate billing --only lint,format,tests` | RED: the container has no `cargo-llvm-cov`, and the tests check runs the `coverage` command of the profile. `examples/sample/README.md` names the tool. |
| Stop | `loopness --stop` | The session stops, and no tmux server is left. |

## 2 facts of the environment

- **A UTF-8 locale for the tests.** The outer terminal of the tests is a tmux client with no `-u`. With no `LANG`, it shows `─` as `q`, `│` as `x` and `❯` as `_`. Then 6 click tests of the board did not find the cells of the pane. With `LANG=C.UTF-8`, each test passes. Loopness itself calls tmux with `-u`, so a person with no UTF-8 locale still sees the right characters.
- **Memory.** With the default number of build jobs, the linker of a test program stopped with signal 9 in a Docker VM of 8 GB. `-j 2` gave each link enough memory.

## The install check of S12b (2026-12-14)

The release archives of a `dry-run` build, installed with the shell installer in `ubuntu:24.04` (Ubuntu 24.04.5 LTS, tmux 3.4, git 2.43.0), as a normal user. `docs/release.md` has the steps and the results on arm64 and on x86_64 (emulated). Both programs need glibc 2.34 or newer.
