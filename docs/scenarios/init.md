# Scenarios: `loopness init`

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/init.rs`. They run on Linux and macOS: they put small shell programs on the `PATH` in place of gh, the package managers and the AI agent CLIs. A fake program writes its arguments into a log file, so a test can read each command that Loopness ran.

`loopness init` makes a project in the current folder: the folder that holds the repositories. The project root is that folder.

- With an answers file (`--answers FILE`), init asks no question: a key that the file does not have gets its default. With no answers file, a person answers in a terminal. With no terminal, each question gets its default.
- The answers file has the keys of `loopness.toml` that the person wants to give, and an `[init]` table: `install`, `new_services`, `github` and `visibility`.
- When a project exists, its current values are the defaults.
- init changes nothing before it checks its plan. The installs, the new folders, the GitHub repositories and the files are steps of the apply step.

## Scenarios

### SC49 — init with an answers file

Given a folder `shop` with the git repository `api`, and an answers file with the project name `shop`
When a person runs `loopness init --answers FILE` in `shop`
Then the folder has `.loopness/loopness.toml` with the project `shop` and the service `api`
And it has `.loopness/.gitignore` with the lines `state/` and `works/`, and `.loopness/loopness.lock` with the hash of that file
And it has the folders `.loopness/the-architect/` and `.loopness/codereview/`
And the registry has the project `shop`
And the exit code is 0
And with `[agents] cli = "vibe"` in the answers file, the 2 agent folders also have the hook file `.vibe/hooks.toml`

### SC50 — A dry run

Given a folder with the git repository `api` and no project, no tmux on the `PATH`, brew on the `PATH`, and gh signed in to the account `octo`
And an answers file with `install = ["tmux"]`, `new_services = ["billing"]` and `github = true`
When a person runs `loopness init --answers FILE --dry-run`
Then the output shows the plan: the install of tmux, the config, the managed file, the 2 folders, the new service, the GitHub repository and the registry entry
And the folder has no `.loopness/` and no `billing`, and the registry has no project
And brew got no command, and gh got no `repo create` command

### SC51 — The services that init finds

Given a project root that is a git repository, with the subfolders `api` (a git repository), `web` (a git repository), `.cache` (a git repository) and `docs` (not a git repository)
When a person runs `loopness init` with no answers and no terminal
Then the services are the root (path `.`), `api` and `web`
And `.cache` and `docs` are not services
And init asks for no other folder and no new service: only a person in a terminal gives them

### SC52 — A new service

Given gh signed in to the account `octo`, and an answers file with `new_services = ["billing"]`, `github = true`, `visibility = "private"` and the release branch `main`
When a person runs `loopness init --answers FILE`
Then the folder `billing` is a git repository on the branch `main`
And gh got the command `repo create octo/billing --private --source <the folder billing> --remote origin`
And `billing` is a service of the config

### SC53 — The exec mode of a service with Docker

Given the service folder `api` with a `compose.yaml`, and the service folder `worker` with a `Dockerfile`
When a person runs `loopness init` with no answers and no terminal
Then `api` has `exec = "compose-run"` and `container = "api"`
And `worker` has `exec = "docker-exec"` and `container = "worker"`

### SC54 — The integration flow

Given an answers file with `flow = "integration"`, `integration = "develop"` and `release = "main"`
When a person runs `loopness init --answers FILE`
Then the config has these 3 values

### SC55 — The GitHub owner

Given gh signed in to the account `octo`, a member of the organizations `org-a` and `org-b`
When a person runs `loopness init` with no answers and no terminal
Then the output offers the owners `octo`, `org-a` and `org-b`
And the config has `[vcs]` with `host = "github"` and `owner = "octo"`
And with no gh on the `PATH`, the config has no `[vcs]`

### SC56 — The AI agent CLI

Given Codex and Mistral Vibe on the `PATH`, and no other AI agent CLI
When a person runs `loopness init` with no answers and no terminal
Then the config has `cli = "codex"`: the first of the 2 in the catalog order
And with no AI agent CLI on the `PATH`, the config has `cli = "claude"` (the first of the catalog), and the output tells the person to install a CLI
And with Codex on the `PATH` and an answers file with `install = ["claude"]`, init runs the install script of Claude Code, and the config has `cli = "claude"`

### SC57 — An install

Given no tmux on the `PATH`, and the package manager brew on the `PATH`
When a person runs `loopness init` with an answers file with `install = ["tmux"]`
Then brew got the command `install tmux`
And with an answers file that has no `install`, brew got no command, and the output shows the command `brew install tmux`

### SC58 — init again

Git keeps the config, so a run of init by 1 person must not change the values of the team.

Given a project with the integration flow, the CLI `claude`, the GitHub owner `acme`, the service `api` with a comment of the person on its line and the check `tests = "cargo test"`, and a comment of the person on its own line
And a computer with only Codex on the `PATH`, and gh signed in to the account `octo`
When a person runs `loopness init` again with no answers and no terminal
Then the config keeps the integration flow, the CLI `claude`, the owner `acme`, the service `api` with its check, and the 2 comments of the person

### SC59 — init in a terminal

Given a folder `shop` with the git repositories `api` and `web`, gh signed in to the account `octo`, in a terminal of a private tmux server
When a person runs `loopness init`, gives the project name `market`, selects the integration flow, selects only the service `web`, adds the folder `docs` as a service, makes the new service `billing` with a public GitHub repository, and pushes Enter for each other question
Then the config has the project `market`, the services `web`, `docs` and `billing`, `flow = "integration"` and the owner `octo`
And `billing` is a git repository
And gh got the command `repo create octo/billing --public --source <the folder billing> --remote origin`
And the exit code is 0

### SC72 — A GitHub repository needs gh

Given no gh on the `PATH`, and an answers file with `[vcs] owner = "octo"`, `new_services = ["billing"]` and `github = true`
When a person runs `loopness init --answers FILE`
Then init stops before it changes a file, and the error tells that gh must be on the `PATH` and signed in
And the folder has no `billing` and no `.loopness/`

### SC73 — gh cannot make the repository

Given gh signed in to the account `octo`, and a gh that fails for `repo create`
And an answers file with `new_services = ["billing"]` and `github = true`
When a person runs `loopness init --answers FILE`
Then init stops with the exit code 2, and the error tells that init removed the folder `billing`
And the folder has no `billing` and no `.loopness/loopness.toml`

### SC74 — An install runs only after the check of the plan

Given no tmux on the `PATH`, brew on the `PATH`, and an answers file with `name = "My.Shop"` and `install = ["tmux"]`
When a person runs `loopness init --answers FILE`
Then init stops with the exit code 2, and the error names the key `project.name`
And brew got no command

### SC91 — The model and the effort

Given an answers file with `[agents] cli = "claude"`, `model = "claude-sonnet-5-5"` and `effort = "medium"`
When a person runs `loopness init --answers FILE`
Then the config has these 3 values in `[agents]`
And with an answers file that has only the CLI, the config has the default model and effort of that CLI

### SC274 — The checks of the services of an answers file (S11a)

Evidence: the answers file of the sample project (`examples/sample/answers.toml`) gave the checks of each service, and `init` wrote the services with no checks.

Given a folder with the git repository `api`, and an answers file with the service `api`, its `work_copy = [".env"]` and its `[services.checks]` (`tests = "cargo test"`, `coverage_report = "lcov.info"`)
When a person runs `loopness init --answers <file>`
Then the config has the service `api` with `work_copy = [".env"]` and the 2 checks
And a second `init` with an answers file that gives only `lint` for `api` adds `lint` and keeps the 2 checks
And a `work_copy` with a comment of the person stays as it is after an `init` that does not change its values

### SC350 — The errors and the notes of init

Given a folder with the git repository `api`
When a person runs `loopness init` with an answers file that does not exist or that is not valid
Then init fails with the cause
And a CLI that the catalog does not have makes init fail with the cause
And a new service in a folder that exists, or a new service with no git on the PATH, makes init fail with the cause
And a new service with no GitHub repository shows no GitHub line in the plan, also when gh is signed in
And with no terminal, a release branch that is empty in the config has the answer `(none)`
And gh that is not signed in, or gh that fails, gives a note
And an install that works, an install that fails, and an install with no `sh` each give their line
And a root that init cannot read makes init fail with `cannot read`
And `loopness init --done` fails with `cannot make the folder` when a file has the place of the state folder

### SC351 — Answers that are not valid

Given a folder with the git repositories `api` (with `compose.yaml`) and `web`, a file `notes.txt`, and gh signed in to `octo`
When a person runs `loopness init` in a terminal, and gives answers that are not valid
Then init asks again after a project name that is not valid
And it asks again after a number out of the range, and after numbers that are not valid
And it asks again after a file in the place of a folder, and after the name of a folder that exists
And it asks again after an answer that is not y or n
And the end of the input (Ctrl-D) gives the default
And the answer `1` to the exec mode of `api` gives `host`, and an empty answer to `Who can see it?` gives a private repository
And with no terminal, the default of the services is the services of the config, not a new folder
And the answer `none` gives a config with no service, and the default of the next init is `none`
And the answer `all`, a new service with no GitHub repository, then `n` to `Apply this plan?` give `No change.`
And the config and the folders do not change

### SC367 — The errors of git and gh

Given a git that cannot make a repository
When Loopness makes the repository of a new service
Then the error is `git init <folder> failed:` with the error of git
And a gh that cannot start gives `cannot start gh` for the account and for a new GitHub repository
And a gh that knows the account, and whose call of the organizations fails, gives the error of gh

### SC371 — The checks of an answers file and a checks table in 1 line

Evidence: the tests of S13b4 found it. `init` said `Done` with the exit code 0, and the checks of the answers file were not in the config.

Given a config with the service `api` and its checks in 1 line: `checks = { lint = "old-lint" }`
When a person runs `loopness init` with an answers file that gives `tests` for `api`
Then init fails with "the checks of `api` are an inline table. Write them as a `[services.checks]` table, then run the command again"
And the config does not change
And an init that changes no check keeps the table in 1 line: with no answers file, and with the same value
