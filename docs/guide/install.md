# Install

[← README](../../README.md)

## Requirements

- macOS or Linux. On Windows, Loopness runs in WSL2. The checks ran on macOS and on Linux (CI, and a container). The WSL check ([docs/wsl-check.md](../wsl-check.md)) has not run yet.
- git, and tmux 3.2 or newer. The buttons of the title line need tmux 3.7 or newer.
- 1 or more of the supported [AI agent CLIs](clis.md), with your own account for it.
- Optional: the GitHub CLI (`gh`) and Docker.

`loopness doctor` checks each requirement, and it shows the install command of each missing tool.

## Install

**macOS, Linux and WSL:**

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/Askpilot-AI-Number/loopness/raw/main/install.sh | sh
```

The script runs the installer of the newest release, and it shows the result and the next steps. The installer puts `loopness` into `~/.local/bin`. It adds that folder to the `PATH` in your shell profiles: `~/.profile`, the files of bash and zsh, and a file of fish.

**Windows:** Loopness runs in WSL2. This command in PowerShell runs the installer in your WSL distribution:

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/Askpilot-AI-Number/loopness/main/install.ps1 | iex"
```

**Homebrew and crates.io:** Loopness is not there yet.

**Update:** `loopness self-update` installs the newest release with its installer. For a program of Homebrew or of cargo, it gives the command that updates it. `loopness` also offers a newer version when it starts a session: [The session](session.md#the-update-offer) tells more.

## Uninstall

1. Run `loopness --stop` in the folder of each project with a session. The uninstaller does not run while a session runs.
2. Run this command on macOS, Linux or in WSL:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/Askpilot-AI-Number/loopness/raw/main/uninstall.sh | sh
```

The uninstaller removes the program, the files of the installer in `~/.config/loopness`, its file for fish and its lines in your shell profiles. Open a new terminal before you install Loopness again: the installer does not write the profiles when the `PATH` already has its folder. The uninstaller keeps these files:

- **Your own files in `~/.config/loopness`:** the project list and your own catalog. To remove them too, delete that folder.
- **The files in your projects:** `.loopness/`, the skills, the instruction files and the hook files. The hook files of Grok Build, Mistral Vibe and Antigravity CLI call `loopness`. They are `.grok/hooks/loopness.json`, `.vibe/hooks.toml` and `.agents/hooks.json` in an agent folder. If you use 1 of these CLIs there with no Loopness, remove its `loopness` hooks.

For a build from the source, run `cargo uninstall loopness`.

## From the source

You need the Rust toolchain 1.90 or newer, and a C compiler: the tree-sitter grammars of the CRAP check are C code.

```sh
git clone https://github.com/Askpilot-AI-Number/loopness
cd loopness
cargo install --locked --path .
loopness --version
```

[docs/release.md](../release.md) tells how the maintainer builds and publishes a release.
