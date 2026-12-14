# Install

[← README](../../README.md)

## Requirements

- macOS or Linux. On Windows, loopness runs in WSL2. The checks ran on macOS and on Linux (CI, and a container). The WSL check ([docs/wsl-check.md](../wsl-check.md)) has not run yet.
- git, and tmux 3.2 or newer. The buttons of the title line need tmux 3.7 or newer.
- 1 or more of the supported [AI agent CLIs](clis.md), with your own account for it.
- Optional: the GitHub CLI (`gh`) and Docker.

`loopness doctor` checks each requirement, and it shows the install command of each missing tool.

## Install

> loopness has no public release yet. The commands below work from the first public release. Until then, build it from the source (the last part of this page).

**macOS, Linux and WSL:**

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/Askpilot-AI-Number/loopness/releases/latest/download/loopness-installer.sh | sh
```

The installer puts `loopness` into `~/.local/bin`. It adds that folder to the `PATH` in your shell profiles: `~/.profile`, the files of bash and zsh, and a file of fish.

**Windows:** loopness runs in WSL2. This command in PowerShell runs the installer in your WSL distribution:

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/Askpilot-AI-Number/loopness/main/install.ps1 | iex"
```

**Homebrew:** a tap comes with the first public release.

**cargo:** `cargo install --locked loopness`. It needs a C compiler: the tree-sitter grammars of the CRAP check are C code.

**Update:** `loopness self-update` installs the newest release with its installer. For a program of Homebrew or of cargo, it gives the command that updates it.

## From the source

You need the Rust toolchain 1.90 or newer, and a C compiler: the tree-sitter grammars of the CRAP check are C code.

```sh
git clone https://github.com/Askpilot-AI-Number/loopness
cd loopness
cargo install --locked --path .
loopness --version
```

[docs/release.md](../release.md) tells how the maintainer builds and publishes a release.
