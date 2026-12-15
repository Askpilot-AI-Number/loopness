# Scenarios: the release path (S12a)

`dist` 0.34.0 builds the releases (`dist-workspace.toml`, `.github/workflows/release.yml`). Its shell installer `loopness-installer.sh` installs into `~/.local/bin`. `LOOPNESS_INSTALL_DIR` gives an other folder, and `LOOPNESS_NO_MODIFY_PATH=1` leaves the shell profiles as they are. `docs/release.md` has these facts and the steps of a release.

The tests of SC282 to SC284 are in `tests/selfupdate.rs` (Linux and macOS). A local git repository with version tags takes the place of the repository of the releases (`LOOPNESS_RELEASES`), and a file in it takes the place of the installer.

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
