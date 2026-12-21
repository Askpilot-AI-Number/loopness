# Scenarios: `loopness init`

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/init.rs`. They run on Linux and macOS: they put small shell programs on the `PATH` in place of gh, the package managers and the AI agent CLIs. A fake program writes its arguments into a log file, so a test can read each command that Loopness ran.

`loopness init` makes a project in the current folder: the folder that holds the repositories. The project root is that folder.

- With an answers file (`--answers FILE`), init asks no question: a key that the file does not have gets its default. With no answers file, a person answers in a form in the terminal (S15). With no terminal, each question gets its default.
- The answers file has the keys of `loopness.toml` that the person wants to give, and an `[init]` table: `install`, `new_services`, `github` and `visibility`.
- An item of `new_services` is a name, or a table with `name` and `github` (`"no"`, `"private"` or `"public"`). The keys `github` and `visibility` of `[init]` apply to each item with no `github` of its own.
- init needs gh only when 1 or more new services get a GitHub repository.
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
When a person runs `loopness init`, and answers in the form: the project name `market`, the integration flow, only the service `web`, the folder `docs` as a service, the new service `billing` with a public GitHub repository, and Enter for each other question
Then the config has the project `market`, the services `web`, `docs` and `billing`, `flow = "integration"` and the owner `octo`
And `billing` is a git repository
And gh got the command `repo create octo/billing --public --source <the folder billing> --remote origin`
And the exit code is 0
And after the form, the terminal shows each answer, then the plan and the bar with the answer `yes`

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
Then the form shows the cause and stays on the question
And it does this for a project name or a service name that is not valid, and for an empty branch
And for the name of a different project
And also after a file in the place of a folder, and after the name of a folder that exists
And a number with no choice selects nothing
And with no terminal, the default of the services is the services of the config, not a new folder
And the form with no service gives a config with no service, and this is the default of the next init
And `n` to `Apply this plan?` gives `No change.`, and another key does nothing

### SC388 — The rows of the question form

The form asks 1 question at a time. The tests of SC388 and SC389 are in `tests/form.rs`.

Given a form with a text, 1 choice, more choices and a list of names
When it draws its rows
Then the top has the title with the folder, the description, a line over the full width, and the steps
And a step with each answer has a `✓`, and the step on the screen has a `■`
And the question has its number, its help, and its answers: the selected choice has a `❯`
And the last page has each answer, `Submit the answers` and `Go to the first question`
And the banner shows only when the window has the space for it
And a low window has no description and then no help, so the answer stays on the screen
And a list that is longer than the window shows the rows around the selected choice, with the number of the hidden rows
And in a narrow window, the texts are cut, the folder keeps its end, and only the step on the screen shows

### SC389 — The keys of the question form

Given a form with a text, 1 choice, more choices and a list of names
When a person pushes keys
Then the arrows and a number select a choice, Space marks it, and Enter records the answer and shows the next question
And Left and Shift-Tab show the question before with its answer, and Right and Tab go over a question that has its answer
And a changed answer can bring a new question or take one away
And Backspace removes a character, or the last name of a list, and a list has each name 1 time
And Ctrl-C stops the form, and with 1 question, its answer ends the form

### SC390 — The form of a project that exists

Given a project whose values are not the defaults of init, and whose CLI is not on the `PATH`
When a person runs `loopness init` in a terminal, and pushes only Enter
Then each question has the value of the config, and the config does not change
And the repository in the project folder has the name of the project, also after a change of this name
And in a new project in an empty folder, the form has no question for the folders
And with 1 GitHub account, init takes this account as the owner with no question
And with no AI agent CLI on the `PATH`, init takes the first CLI of the catalog, and tells the person to install a CLI
And a CLI that the person does not install any more is not an answer
And the top shows the folder with `~` in place of the home folder

### SC391 — The form and an answers file

Given 2 equal computers with Claude Code and Codex, a missing tool with an install command, and a service with a compose file
When a person answers in the form on the first one, goes back, and changes the git flow and the CLI
And init runs on the second one with an answers file with the same answers
Then the 2 configs are equal, and init ran the same install

### SC392 — The end of the form with no answers

Given `loopness init` in a terminal
When the person pushes Ctrl-C in the form
Then init changes nothing, the exit code is 2, and the terminal has its settings and its text back
And a terminal that cannot show the form (`TERM=dumb`, the pane of an agent, or an output that goes into a pipe) stops init before its first question
And the error names `--answers FILE`
And the form draws its rows again after a new size of the window

### SC394 — The bar of a question with yes or no

Given the question `Apply this plan?` in a terminal
When it shows
Then 1 empty line comes first, and then 3 rows in a dark blue over the full width
And the 3 rows are an empty row, the text at the left, and an empty row
And Enter and `y` are yes, and `n` and Ctrl-C are no
And the bar stays, with the answer
And a key from before the bar, for example a second Enter in the form, does not answer it
And with `NO_COLOR`, the 3 rows have no color

### SC395 — A GitHub answer for each new service in the form

Given an empty folder in a terminal, and gh signed in to the account `octo`
When a person runs `loopness init`, gives the new services `api`, `web` and `jobs`, and answers `Yes, private` for `api`, `Yes, public` for `web` and `No` for `jobs`
Then gh got the commands `repo create octo/api --private --source <the folder api> --remote origin` and `repo create octo/web --public --source <the folder web> --remote origin`, and no `repo create` for `jobs`
And the 3 folders are git repositories and services of the config
And the terminal shows the GitHub answer of each service, and the plan shows `octo/api (private)` and `octo/web (public)`

### SC396 — A GitHub answer for each new service in an answers file

Given gh signed in to `octo`, and an answers file with `new_services = [{ name = "api", github = "private" }, { name = "web", github = "public" }, { name = "jobs", github = "no" }]`
When a person runs `loopness init --answers FILE`
Then gh got the same 2 `repo create` commands as in SC395, and no `repo create` for `jobs`

### SC397 — The general keys of an answers file

Given gh signed in to `octo`, and an answers file with `github = true`, `visibility = "public"` and `new_services = ["api", { name = "web", github = "private" }, { name = "jobs", github = "no" }]`
When a person runs `loopness init --answers FILE`
Then `api` gets a public repository, `web` gets a private repository, and `jobs` gets no repository

### SC398 — 1 service needs gh

Given no gh on the `PATH`, and an answers file with `[vcs] owner = "octo"` and `new_services = ["jobs", { name = "web", github = "public" }]`
When a person runs `loopness init --answers FILE`
Then init stops before it changes a file, and the error tells that gh must be on the `PATH` and signed in
And the folder has no `jobs`, no `web` and no `.loopness/`

### SC399 — A service that the person removes from the list

Given a person in the form with the new services `api` and `web`, and the answer `Yes, public` for `web`
When the person goes back, removes `web` from the list and submits the answers
Then the last page has no GitHub answer for `web`, gh got no `repo create` for `web`, and the folder has no `web`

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

### SC424 — init offers the listed models

Given the test cache of `docs/scenarios/catalog.md` as the model cache of Codex
When `loopness init` makes the model question of Codex
Then the choices are `gpt-b`, then `gpt-a`

### SC432 — init with no terminal keeps a hidden model

Given the test cache of `docs/scenarios/catalog.md`, and a project with `[agents]` on Codex with `gpt-c` and the effort `low`
When `loopness init` runs again with no terminal, and no answer gives a model
Then the config keeps `gpt-c` and `low`

### SC546 — The question of the ship way

The question `Who commits and merges after SHIP?` comes directly after the questions of the git flow. Its 3 options are `person: you commit and merge`, `ask: the Architect asks you after each SHIP` and `auto: the agents commit and merge through a pull request`. The form shows it with the title `Ship way` (`docs/scenarios/ship.md`).

Given a new folder, and a person who answers the questions of `loopness init` in a terminal
When the person selects `ask` in the question `Who commits and merges after SHIP?`
Then `loopness.toml` has the line `ship = "ask"` in `[git]`, and `loopness info` has `ship: ask`
And the default of the question is `person`
And the summary of the answers has the line of this question

### SC547 — The ship way in an answers file

Given a new folder, and an answers file with `ship = "auto"` in `[git]`
When a person runs `loopness init --answers FILE`
Then `loopness.toml` has `ship = "auto"`, and the output has no question
And with no `ship` key in the file, `loopness.toml` has `ship = "person"`
And with `ship = "yes"` in the file, `init` fails, and the error names the 3 values

### SC548 — init in a project that has the key `ship`

Given the project `shop` with `ship = "ask"` and a comment of the person in the line
When the person runs `loopness init` in a terminal, and takes the default of each question
Then the default of the question is `ask`, and the line in `loopness.toml` is the same, with its comment
And when the person selects `auto`, the line has the value `auto`, with its comment
And with no terminal and no answers file, `init` asks no question, and the line does not change
