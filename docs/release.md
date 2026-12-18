# The release of Loopness

The first public release is 0.1.0 (D24). This file has the facts of the release tool, the test build, and the steps of a publication. The maintainer decides the day of each publication.

## The release tool: `dist` 0.34.0

`dist` (github.com/axodotdev/cargo-dist) builds the releases. Its config is `dist-workspace.toml`, and `dist generate` writes `.github/workflows/release.yml` from it. Do not change the workflow by hand: change the config, then run `dist generate`.

| Fact | Checked |
|---|---|
| Version 0.34.0 came out on 2026-11-02. The repository changed on 2026-12-10, so the tool is maintained. | 2026-12-13, the GitHub API |
| The targets: `aarch64-apple-darwin`, `x86_64-apple-darwin`, `aarch64-unknown-linux-gnu`, `x86_64-unknown-linux-gnu`. No Windows target: Windows runs Loopness in WSL2 (D3). | `dist plan` |
| Each target gives an archive `loopness-<target>.tar.xz` with the binary, `CHANGELOG.md`, `LICENSE` and `README.md`, and its `.sha256`. The release also has `loopness-installer.sh`, `sha256.sum` and the source archive. | `dist plan`, `dist build` |
| `dispatch-releases = true`: only a manual run of the release workflow makes a release. A tag push does nothing. The default tag of the run is `dry-run`: it builds each archive and the installers as workflow artifacts, and it publishes nothing. | the docs of `dispatch-releases`, the made workflow |
| On a pull request, the release workflow runs only `dist plan`. | the made workflow |
| The build profile `dist` inherits the release profile: fat LTO, `codegen-units = 1`, `panic = "abort"`. `dist init` proposed thin LTO, but the binary must start fast. | `Cargo.toml` |
| Homebrew is not in `installers` yet. With no tap, the text of a release says `brew install loopness`, and that command does not work (`dist plan --tag=v0.1.0`, 2026-12-18). With `homebrew` in `installers`, and with `tap` and `publish-jobs = ["homebrew"]` in the config, `dist` adds a job that pushes the formula to the tap repository with the secret `HOMEBREW_TAP_TOKEN`. That job has the email address of the bot of `dist` and the home folder of linuxbrew, and the leak scan finds both. So the tap and its job come later, on the word of the maintainer. | `dist init` and `dist generate` |

## The shell installer `loopness-installer.sh`

These facts come from the installer that `dist build` made on 2026-12-13.

| Fact | Use |
|---|---|
| It installs the binary into `~/.local/bin` (`install-path`), not into the folder of `cargo install`. | `self-update` knows a `cargo install` by its folder. |
| Each archive has its sha256 in the installer. The installer checks it after the download. | |
| `LOOPNESS_INSTALL_DIR` puts the binary directly into that folder (the "flat" layout). | `self-update` gives the folder of the running program. |
| `LOOPNESS_NO_MODIFY_PATH=1`: no change of the shell profiles. With no such value, the installer adds 1 line that loads `~/.config/loopness/env.sh` to `~/.profile`, to each `.bashrc`, `.bash_profile` and `.bash_login` that exists, and to `.zshrc` or `.zshenv` (in `$ZDOTDIR`, if it is set). It makes `.zshrc` when there is no zsh file, and it adds a file of fish. | `self-update` gives `1`: the first install changed the profiles already. In a manual check with a scratch `HOME`, unset `ZDOTDIR`. |
| `LOOPNESS_DOWNLOAD_URL` replaces the URL of the archives, for example a local server for a test. `LOOPNESS_GITHUB_TOKEN` is sent with the downloads. | the manual check below |
| It writes the receipt `~/.config/loopness/loopness-receipt.json`. | |
| It uses `curl`, or `wget` when there is no `curl`. | |

**The manual check (2026-12-13, macOS arm64):**
1. `dist build --artifacts=all --target aarch64-apple-darwin`.
2. The installer ran from a local server (`LOOPNESS_DOWNLOAD_URL`), in a scratch `HOME`. It installed `loopness 0.0.1` into `~/.local/bin`, and it wrote the receipt and the profile lines.
3. `loopness self-update` of that program ran the installer. A local repository of the releases had the tag `v99.0.0`. The installer replaced the program in the same folder, and the profiles did not change. The installer went to `sh` on its input: no installer file stayed in `/tmp`.

`self-update` needs an `https://` URL or a local folder in `LOOPNESS_RELEASES`. A local folder with a space, or an address of the form `git@host:owner/repo`, does not work for the download.

## The install command `install.sh`

The text of `loopness-installer.sh` comes from `dist`, and it cannot change. So the install command of the documents runs `install.sh` from `main` (S14). It downloads the installer of the newest release, runs it, and shows the result in the look of Loopness. The tests of SC384 to SC387 run it.

- It reads 3 texts of the installer of `dist` 0.34.0: the lines `downloading …` and `installing to …`, and each `WARN: …`. Check these texts when the version of `dist` changes.
- When the installer fails, it shows the full text of the installer and gives its exit code.
- `self-update` and `install.ps1` still run the installer of the release directly.

## The uninstaller `uninstall.sh`

`uninstall.sh` is in the repository, not in a release: its command gets it from `main`. It reads the folder of the program from the receipt, and it removes each file and each profile line of the table above. The tests of SC373 to SC376 run it. The installer can make 4 things that stay: an empty `.profile`, an empty `.zshrc`, and the empty folders `~/.local/bin` and `~/.config/fish/conf.d`.

**The manual check (2026-12-18, macOS arm64):** the installer of the last test build ran with `curl … | bash` in a scratch `HOME`. Then `uninstall.sh` ran in the same way. The program, the receipt and the env files were gone, and each profile had its old text.

## Windows: `install.ps1`

`install.ps1` checks that WSL has a distribution: `wsl -e sh -c "exit 0"`. Then it runs the shell installer in the distribution. It downloads the installer to a file first, so a failed download gives an exit code that is not 0. `LOOPNESS_INSTALLER_URL` gives an other installer.

- The test of SC285 runs `install.ps1` in the Windows CI with a fake `wsl`.
- The test of SC287 runs its shell command on Linux and macOS with a fake `curl` and `wget`.
- No test ran it on a real WSL yet: steps 11 and 12 of `docs/wsl-check.md`.

## crates.io

The CI job on Linux runs `cargo publish --dry-run --locked`. It packages the crate and builds it from the package, and it uploads nothing. On 2026-12-13, the package had 287 files: 2.1 MiB, 543 KiB compressed. The limit of crates.io is 10 MiB. The name `loopness` was free (the crates.io API gave 404).

## The test build

1. Open the release workflow in the Actions tab, and run it with the tag `dry-run`. `dist` 0.34.0 builds `aarch64-unknown-linux-gnu` on the runner `ubuntu-22.04-arm` and `x86_64-apple-darwin` on `macos-15-intel`. If a job waits and does not start, the plan of the organization does not give that runner: set `github-custom-runners` in `dist-workspace.toml`. In S12b, both runners worked for the private repository.
2. Download the artifacts of the run, for example with `gh run download <run>`.
3. Install from them with `LOOPNESS_DOWNLOAD_URL` set to a local server, as in the manual check.

## The test round (S12b, 2026-12-13 and 2026-12-14)

**The test builds:**
- 3 manual runs of the release workflow with the tag `dry-run`: 1 on `main`, then 2 on the branch of S12b with its fixes.
- Each run took about 7 minutes, and built the 4 archives and the installers. `dist` skipped the jobs `host` and `announce`, so it published nothing.
- The checksums of each run agreed with `sha256.sum` and with the installer.

**Ubuntu 24.04 in Docker, as a normal user `tester`:**

| Step | arm64 | x86_64 (emulated) |
|---|---|---|
| The installer, from the artifacts with `LOOPNESS_DOWNLOAD_URL=file:///…` | works | works |
| `loopness --version` in a new login shell and in a new interactive shell | works | works |
| The profile files | `.profile`, `.bashrc`, `.zshrc`, and a file of fish | the same |
| `loopness doctor` | git 2.43.0 and tmux 3.4 found; no AI agent CLI | the same |
| `scripts/sample.sh` | works | works |
| `self-update` with a local repository of the releases (`v99.0.0`) | replaced the program; the profiles did not change | the same |
| A session with Claude Code 2.1.346, then 1 message to the Architect | the reply OK, after the fix of SC288 | not run |

Both Linux programs need glibc 2.34 or newer: for example Ubuntu 22.04, Debian 12 or RHEL 9.

**macOS 27.2, a new standard user account on the same Mac:**
1. The installer, from a local server of the artifacts: works. `loopness --version` works in a new Terminal window.
2. `doctor`: on this Mac, the file `/etc/paths.d/homebrew` (owner root) puts `/opt/homebrew/bin` on the `PATH` of each account, so tmux 3.7c, `gh` and Codex 0.172.0 were there. With no such file, a new account does not find the programs of Homebrew. It found 1 problem, no git user, and it named each missing CLI with its install command.
3. The 4 missing CLIs, with the install commands of `doctor`: Claude Code 2.1.346, Grok Build 1.0.112, Mistral Vibe 3.2.3 and Antigravity CLI 1.5.30. Then `doctor` found no problem.
4. `/loopness-init` asked for `cargo`: the account had no Rust. The person installed rustup and `cargo-llvm-cov`, then started the session again for the new `PATH`.
5. **The loop with a request for `billing` only:**
   - the Architect made the plan;
   - Grok Build built the change;
   - the Codex reviewer gave SHIP with 0 findings;
   - the person committed the change;
   - the board set the task to `done` and sent `COMMITTED`.
6. The short check of `web` (Mistral Vibe 3.2.3) and `api` (Antigravity CLI 1.5.30): `pane open`, `send` exit 0, the reply OK, `idle`.
7. `self-update`: "cannot read the version tags", exit 2, because the repository is private.
8. The close button of the Architect stopped the session.

**Facts of a new account:**
- Claude Code asks 1 time in each new agent folder whether you trust it. Codex asks for its sign-in and for the review of the hooks of Loopness in the first reviewer pane. Loopness types nothing into such a question. The Architect waits until the person tells it that the question is answered.
- Docker Desktop runs for 1 account at a time. The new account could not use the Docker of the main account, so `web` and `api` did not run their checks there.
- The clipboard belongs to each account. The steps of the round went through scripts in the shared folder of macOS.

**The defect:** on a new account, Claude Code 2.1.346 shows a suggestion in dim text in its empty input line. Loopness read it as the text of a person. So `send` typed nothing, and the first run could not type `/loopness-init`. Now Loopness reads the attributes of the screen (SC288, SC289, SC290).

**Not checked in this round:**
- WSL (`docs/wsl-check.md`);
- the Docker services in a second account;
- the public URL of the installer (checked on 2026-12-18, see the next section), Homebrew and crates.io.

## The first publication

The maintainer gave the word for the repository and the release 0.1.0 on 2026-12-18. Homebrew and crates.io wait for the word of the maintainer.

**The public repository (done on 2026-12-18):** before the change, the patterns of `scripts/scan.sh` read each file of each commit, the commit messages, the pull requests, and the logs and the artifacts of CI. They found no private data.

**The release 0.1.0 on GitHub (done on 2026-12-18):**

1. Write `0.1.0` in `Cargo.toml`, and the CHANGELOG title "0.1.0 — <date>".
2. The maintainer merges this change to `main`.
3. Run the release workflow with the tag `v0.1.0`. It makes the tag and the GitHub Release.
4. Check the 1-line install, `loopness --version`, `loopness self-update` and the uninstall command on macOS and Linux. Use a new terminal for an install after an uninstall: with `~/.local/bin` on the `PATH`, the installer does not write the profiles.

**The check of the public links (2026-12-18):** the install command and the uninstall command ran from GitHub, each with `| bash` and with `| sh`, in a scratch `HOME`.

| System | Install, and `loopness --version` in a new shell | `self-update` | Uninstall |
|---|---|---|---|
| macOS 27.2, arm64 | `loopness 0.1.0` | "is the newest version" | the program is gone, and each profile has its old text |
| Ubuntu 24.04 in Docker, arm64 | the same | the same | the same |
| Ubuntu 24.04 in Docker, x86_64 (emulated) | the same | the same | the same |

## The next releases

1. Write the version in `Cargo.toml` and `Cargo.lock`, and its title in `CHANGELOG.md`. `dist` takes the text of the release from that title.
2. After the merge, run the release workflow with the tag `v<version>`.
3. Check the install command, `loopness --version`, `loopness self-update` from the release before, and the uninstall command, as for 0.1.0.

## Homebrew and crates.io (later)

1. **The tap:**
   - make the public repository `homebrew-tap` in the organization;
   - make a token with write access to it, and save it as the secret `HOMEBREW_TAP_TOKEN` of Loopness;
   - write `"homebrew"` in `installers`, `tap = "<organization>/homebrew-tap"` and `publish-jobs = ["homebrew"]` in `dist-workspace.toml`, then run `dist generate`;
   - the leak scan then finds the name of the tap, the email address of the bot of `dist` and the path of linuxbrew in the workflow. The maintainer checks them, and adds them to `scripts/scan-allow.txt`;
   - the install page (`docs/guide/install.md`) gets the Homebrew command.
2. **crates.io:**
   - sign in with `cargo login` and a token of the crates.io account of the maintainer;
   - run `cargo publish --locked` from the commit of the tag.
3. **The checks:** `brew install <organization>/tap/loopness`, `cargo install --locked loopness`, and `loopness --version` of each.
