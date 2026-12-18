# The WSL check

Loopness runs on Windows in WSL2 (decision D3). This computer has no Windows, so a person runs this check on a Windows computer. It did not run before the release 0.1.0. Write the date, the Windows version, the WSL distribution and the result of each step at the end of this file.

## Steps

| # | Step | The result to expect |
|---|---|---|
| 1 | In PowerShell: `wsl --install -d Ubuntu`, then start Ubuntu. | A shell of Ubuntu. `wsl -l -v` shows version 2. |
| 2 | In Ubuntu: `sudo apt update && sudo apt install -y build-essential git tmux procps curl`. | `tmux -V` gives 3.2 or newer. |
| 3 | Install Rust: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \| sh`, then open a new shell. | `rustc --version` gives 1.90 or newer. |
| 4 | Clone Loopness into the Linux file system (for example `~/loopness`, not `/mnt/c/...`), then `cargo build --locked` and `cargo test --locked`. | Each test passes. |
| 5 | `export PATH=$HOME/loopness/target/debug:$PATH`, then `loopness doctor`. | The system is Linux in WSL, tmux and git are found. |
| 6 | `XDG_CONFIG_HOME=/tmp/xdg sh scripts/sample.sh /tmp/s`. | "The sample project is in /tmp/s/sample." |
| 7 | In `/tmp/s/sample`: `loopness init --done`, then `loopness`. | A tmux session with the Architect pane and the board. |
| 8 | Click a service in the board, or run `loopness pane open billing` in an other shell. | A pane of `billing` opens. With no Grok Build, tmux shows "Pane is dead" in the pane, and `pane open` says after 30 seconds that the CLI did not show its input line. |
| 9 | Click the buttons of a title line: minimize, zoom, move. | The buttons work (tmux 3.7 or newer), or the title line has no buttons (an older tmux). |
| 10 | `loopness --stop`. | The session ends, and `tmux -L loopness ls` finds no server. |
| 11 | In PowerShell, run `install.ps1` from a clone of Loopness: `powershell -ExecutionPolicy Bypass -File install.ps1`. Set `LOOPNESS_INSTALLER_URL` to an installer of a test build (`docs/release.md`). | The installer runs in the default distribution, and `wsl -e loopness --version` gives the version. |
| 12 | Run `install.ps1` on a computer with no WSL, or with only the distribution of Docker Desktop. | No WSL: the text tells you to run `wsl --install`, with exit code 1. Write down whether Windows shows a question to install WSL, and how long the script waits. Docker Desktop: write down where Loopness goes. |

## Results

Not run yet.
