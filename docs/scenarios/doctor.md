# Scenarios: detection and `loopness doctor`

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/doctor.rs`. They run on Linux and macOS: they put small shell programs on the `PATH` in place of the real tools.

`loopness doctor` checks the system, the tools, the git user, the GitHub account, the AI agent CLIs and the project. It changes nothing. Each line has a mark:

- `ok`: the check found what Loopness needs.
- `note`: an optional part is missing or does not work. This is not a problem.
- `fail`: a problem. Loopness cannot work until the person corrects it.

The exit code is 0 when no line has `fail`, else 1. The exit code is 2 when `doctor` cannot run, for example when it cannot read the current folder.

## Scenarios

### SC22 — The system

Given a computer
When a person runs `loopness doctor`
Then the output has a line with the operating system and the processor architecture
And when brew is on the `PATH`, the output has an `ok` line for the package manager brew
And when no package manager is on the `PATH`, the output has a `note` line for the package manager

### SC23 — The tools

Given git, tmux, gh and Docker on the `PATH`
When a person runs `loopness doctor`
Then the output has an `ok` line for each tool, with its version

### SC24 — A required tool is missing

Given no tmux on the `PATH`, and the package manager brew on the `PATH`
When a person runs `loopness doctor`
Then the output has a `fail` line for tmux with the install command `brew install tmux`
And the exit code is 1

### SC25 — No package manager has the tool

Given no tmux and no package manager on the `PATH`
When a person runs `loopness doctor`
Then the `fail` line for tmux has the URL of the tmux install page

### SC26 — An optional tool is missing

Given all the required tools, and no Docker on the `PATH`
When a person runs `loopness doctor`
Then the output has a `note` line for Docker
And the exit code is 0

### SC27 — The Docker server does not run

Given Docker on the `PATH`, and a Docker server that does not run
When a person runs `loopness doctor`
Then the output has a `note` line that tells that the Docker server does not run

### SC28 — The git user

Given a git config with a user name and a user email
When a person runs `loopness doctor`
Then the output has an `ok` line with the name and the email
And when the git config has no user email, the output has a `fail` line for the git user, and the exit code is 1

### SC29 — The GitHub account

Given gh on the `PATH`, signed in to the account `octo`, with the organizations `org-a` and `org-b`
When a person runs `loopness doctor`
Then the output has an `ok` line with the account `octo` and the organizations `org-a` and `org-b`
And when gh is not signed in, the output has a `note` line that tells the person to run `gh auth login`
And when gh fails for a different cause, for example no network, the output has a `note` line with the first line of the error of gh

### SC30 — The AI agent CLIs

Given Claude Code on the `PATH`, and no other AI agent CLI
When a person runs `loopness doctor`
Then the output has an `ok` line for Claude Code with its version, and a `note` line with the install command of each other CLI
And when no AI agent CLI is on the `PATH`, the output has a `fail` line, and the exit code is 1

### SC31 — The services of the project

Given a project with the service `api` in a git folder with Rust files, and the service `web` with no folder
When a person runs `loopness doctor` in the project
Then the output has an `ok` line for `api` with the language Rust
And the output has a `fail` line for `web`, because its folder does not exist
And the exit code is 1

### SC32 — The main language of a service

Given a git folder with 3 Python files, 1 TypeScript file, 2 Markdown files and a `Makefile`
When Loopness finds the languages of the folder
Then the result is Python with 3 files, then TypeScript with 1 file
And the files with an extension that the language catalog does not have do not count
And a git folder with only such files has no language

### SC33 — No project, or a config or a lock file that is not valid

Given a folder with no `.loopness/loopness.toml` in it or in a parent folder
When a person runs `loopness doctor` there
Then the output has a `note` line that tells that there is no project, and the exit code is 0
And when the config of the project is not valid, the output has a `fail` line with the error, and the exit code is 1
And when the config is valid and the lock file is not valid, the output has a `fail` line with the error, and the exit code is 1

### SC359 — The edges of doctor

Given a project with a lock file and 4 services, and gh signed in with no organization
And `api` has no file of a language, `web` is not in a git repository, and `jobs` and `lite` have no folder
When a person runs `loopness doctor`
Then the output has `GitHub account: octo (no organization)` and `lock file: 1 files and 0 blocks`
And `api` has the note `no language found`, and `web` has a note with the error of git
And the last line is `2 problems.`
And with no git on the PATH, the line of `api` has no language
And a git that cannot start gives `cannot start git`, and a version with no number passes the version check
