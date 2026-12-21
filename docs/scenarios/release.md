# Scenarios: the release path (S12a)

`dist` 0.34.0 builds the releases (`dist-workspace.toml`, `.github/workflows/release.yml`). Its shell installer `loopness-installer.sh` installs into `~/.local/bin`. `LOOPNESS_INSTALL_DIR` gives an other folder, and `LOOPNESS_NO_MODIFY_PATH=1` leaves the shell profiles as they are. `docs/release.md` has these facts and the steps of a release.

The tests of SC282 to SC284, SC368 and SC513 to SC520 are in `tests/selfupdate.rs` (Linux and macOS). A local git repository with version tags takes the place of the repository of the releases (`LOOPNESS_RELEASES`), and a file in it takes the place of the installer.

### SC282 — `self-update` installs a newer version

Given an installed Loopness, and a repository of the releases with the tag `v99.0.0` and the file `releases/download/v99.0.0/loopness-installer.sh`
When the person runs `loopness self-update`
Then Loopness downloads that installer with `curl` and runs it with `sh`, with `LOOPNESS_INSTALL_DIR` set to the folder of the installed program and `LOOPNESS_NO_MODIFY_PATH=1`
And the output names the installed version and `99.0.0`, and the exit code is 0

### SC283 — No newer version, or no answer

Given a repository of the releases whose newest tag is the installed version
When the person runs `loopness self-update`
Then the output says that the installed version is the newest version, the exit code is 0, and Loopness downloads nothing
And with a repository of the releases that does not exist, the exit code is 2, and the error names the repository

### SC284 — A program of Homebrew or of cargo

Given a repository of the releases with a newer tag
When the person runs `loopness self-update` with a program in `…/Cellar/loopness/…/bin/`
Then the output tells the person to run `brew upgrade loopness`, and Loopness downloads nothing
And with a program in `$CARGO_HOME/bin` that `$CARGO_HOME/.crates.toml` lists from crates.io, the output tells the person to run `cargo install --locked loopness`
And with a program from a folder of the source (`path+file://<folder>` in `.crates.toml`), the output names the folder
And it tells the person to run `git pull` and `cargo install --locked --path .` in that folder

### SC285 — `install.ps1`

Windows runs Loopness in WSL2. `install.ps1` runs the shell installer in the default distribution of WSL. The test runs on Windows only (CI), with a fake `wsl.cmd` first on the `PATH`.

Given a Windows computer with a WSL distribution, and `LOOPNESS_INSTALLER_URL` set to the URL of an installer
When the person runs `install.ps1`
Then the script checks the distribution with `wsl -e sh -c "exit 0"`
And it runs the installer of that URL in WSL with `curl`, or with `wget` when the distribution has no `curl`
And the output tells the person to open WSL and run `loopness`, and the exit code is 0
And with no WSL distribution, the output tells the person to run `wsl --install`, the exit code is 1, and no installer runs

### SC286 — The crate package

The binary holds each file of `assets/`. So the crate of crates.io must have each of these files.

Given the repository
When `cargo package --list` lists the files of the crate
Then the list has each file of `assets/` that git tracks

### SC287 — The shell command of `install.ps1`

In `curl … | sh`, the exit code is the exit code of `sh`. So a failed download gave exit code 0, and `install.ps1` said that Loopness was installed (the review of S12a). The command downloads the installer to a temporary file first, then it runs the file. The test runs on Linux and macOS: it takes the command out of `install.ps1`, and runs it with `sh` and a fake `curl` and `wget`.

Given the shell command of `install.ps1` with the URL of an installer
When `sh` runs it
Then the command downloads the installer with `curl` and runs it, with the exit code 0
And with a `curl` that fails, the command does not run an installer, and its exit code is not 0
And with no `curl`, the command downloads the installer with `wget`

### SC368 — The errors of self-update

Given a repository of the releases with the tag `v99.0.0`
When a person runs `loopness self-update`, and the installer ends with the exit code 3
Then the command fails with `the installer of v99.0.0 failed (exit status: 3)`
And with no installer to download, the command fails with `curl cannot download`
And a repository with a `file://` URL gives the installer, and the update works

### SC373 — `uninstall.sh` removes what the installer made

The tests of SC373 to SC376 are in `tests/uninstall.rs` (Linux and macOS). They write the files that the installer of `dist` 0.34.0 writes: the program, the receipt, `env.sh`, `env.fish`, the file of fish, and 1 empty line and 1 line in each profile.

Given a Loopness that the installer of a release installed, and a project list in `~/.config/loopness`
When the person runs `uninstall.sh`
Then the program, the receipt, `env.sh`, `env.fish` and the file of fish are gone
And each shell profile has the same text as before the install
And a profile that is a link stays a link
And the project list stays, the output names its folder, and the exit code is 0
And with no file of the person in `~/.config/loopness`, that folder is gone too
And with `XDG_CONFIG_HOME` outside the home folder and with `ZDOTDIR`, the uninstaller finds the files there
And a profile with a different line for `loopness/env.sh` does not change, and the output names it

### SC374 — `uninstall.sh` does not stop a session

The agents of a session run `loopness` on each tool call, and only `loopness --stop` ends a session.

Given an installed Loopness, and a tmux server of Loopness with the session `shop`
When the person runs `uninstall.sh`
Then the output names `shop` and tells the person to run `loopness --stop`
And the exit code is 1, and no file changes
And a tmux server of Loopness with no session does not stop the uninstall

### SC375 — `uninstall.sh` with no installer

Given a Loopness that cargo or Homebrew installed, so there is no receipt
When the person runs `uninstall.sh`
Then the output gives `cargo uninstall loopness` and `brew uninstall loopness`
And the exit code is 1, and no file changes

### SC376 — An uninstall that cannot finish

Given an installed Loopness, and a folder of the program with no write permission
When the person runs `uninstall.sh`
Then the exit code is not 0, and the program and the receipt stay
And with the write permission, a second run removes both, and its exit code is 0
And with a profile that the person cannot write, the output names the profile and the file with its new text, the exit code is 1, and the program stays
And with a receipt that does not give the folder of the program, the output names the receipt, the exit code is 1, and no file changes

### SC384 — `install.sh`

`dist` makes the installer of a release, and its text cannot change. `install.sh` runs that installer, and shows its result in the look of Loopness (`docs/scenarios/output.md`). The tests of SC384 to SC387 are in `tests/install_sh.rs`, with a fake `curl` and a fake installer.

Given a computer with no Loopness
When a person runs `install.sh` in a terminal
Then it downloads the installer of the newest release with `curl` and runs it
And with no `curl`, or with a `curl` of snap, it downloads with `wget`
And the output has the banner, the release, the folder of the program and the shell profiles with the line of the installer
And the next steps are: open a new terminal, `loopness doctor`, `loopness init`
And with a pipe, the output is the same text with no banner and no escape character

### SC385 — An install that fails

Given an installer that ends with the exit code 3, or a download that fails
When a person runs `install.sh`
Then the output shows the full text of the installer or of `curl`, and the exit code is the same
And no temporary file stays, also after Ctrl-C
And with a program that does not run on the computer, or with no `HOME`, the output tells it, and the exit code is 1

### SC386 — The `PATH` after the install

Given the folder of the program on the `PATH` already
When a person runs `install.sh`
Then the next steps do not ask for a new terminal
And with no line in a shell profile, the output tells the person to add the folder to the `PATH`
And a warning of the installer, for example a different `loopness` first on the `PATH`, shows as a note

### SC387 — `uninstall.sh` in a terminal, and 1 banner for all

Given an installed Loopness
When a person runs `uninstall.sh` in a terminal
Then the output has the banner, the changed shell profiles and the removed program, each with a green `✓`
And an uninstall that stops shows its cause with a red `✗`
And `loopness`, `install.sh` and `uninstall.sh` show the same banner

## The update offer at the start of a session

- **The start of a session:** `loopness` with no command makes a tmux session that did not run. An attach to a session that runs is not a start.
- **The installed version:** the version of the program that runs (`<installed>` in a text).
- A test terminal is a pane of a second private tmux server (`docs/scenarios/buttons.md`).

### SC513 — A newer version, and the answer Yes

Given an installed Loopness from the installer of a release, and the repository of the releases with the tag `v99.0.0` and its installer
And no session of the project runs
When the person runs `loopness` in the project, in a terminal
Then before the session starts, Loopness prints `loopness v99.0.0 is available. The installed version is v<installed>.`
And it asks `Update now? [y/N]`
And after `y`, it runs the installer of `v99.0.0` with the rules of `self-update` (SC282)
And then the program of its folder starts again with the same arguments, and the session starts
And the new start asks no second question

### SC514 — The answer No

Given the state of SC513
When the person answers `n`, or presses Enter with no text
Then no installer runs, and the session starts with the installed program
And at the next start of a session, the question comes again

### SC515 — No newer version at the start of a session

Given a repository of the releases whose newest tag is the installed version
When the person runs `loopness` in a terminal, and no session of the project runs
Then Loopness asks no question, and the session starts

### SC516 — Only the start of a session runs the check

Given a repository of the releases with the tag `v99.0.0`
When the session of the project runs, and the person runs `loopness` in a terminal
Then Loopness asks no question, and it attaches to the session
And `loopness --no-attach`, `loopness --stop` and a start with no terminal on the input ask no question, and they do not read the tags
And with `LOOPNESS_VERSION_CHECK=0`, a start in a terminal asks no question
And `loopness --work fix` in a terminal, with no session of the work, asks the question

### SC517 — A check with no answer

The check of the board waits 15 seconds for a slow network (`TIMEOUT` of `src/board/version.rs`). A start must not wait that long.

Given a repository of the releases that gives no answer
When the person runs `loopness` in a terminal, and no session of the project runs
Then the check stops after 3 seconds at most
And the session starts with no question and no error text

### SC518 — The update fails

Given the state of SC513, and an installer of `v99.0.0` that ends with the exit code 3
When the person answers `y`
Then Loopness prints `the installer of v99.0.0 failed (exit status: 3)`
And it prints `Press Enter to start the session with v<installed>.`
And after Enter, the session starts with the installed program

### SC519 — The offer for a program of Homebrew or of cargo

Given a program in `…/Cellar/loopness/…/bin/`, and a repository of the releases with the tag `v99.0.0`
When the person runs `loopness` in a terminal, and no session of the project runs
Then Loopness prints the new version and ``Run `brew upgrade loopness` to update it.``
And it asks `Start the session with v<installed>? [Y/n]`
And Enter or `y` starts the session, and `n` ends with the exit code 0 and no session
And Loopness downloads nothing

### SC520 — A session that starts while the question waits

The question has no time limit. A different terminal can start the session in that time (the review of the update offer).

Given the state of SC513, and the question shows in a terminal
When a different terminal starts the session of the project, and then the person answers `n`
Then Loopness makes no second session, and it attaches to the session that runs
And with `loopness --new`, the exit code is 2, and the error says that the session runs
And the session that runs keeps its `workspace.json`
