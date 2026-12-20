# Scenarios: `info`, `where` and `service`

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/project.rs`. They run on Linux and macOS.

An agent gets the facts and the paths of the project at run time from `loopness info` and `loopness where` (decision D8). So an installed skill has no absolute path.

## Scenarios

### SC65 — info

Given the project `shop` with the integration flow, the GitHub owner `octo`, the CLI `claude`, and the services `api` (`host`) and `web` (`compose-run`, container `web`)
When a person runs `loopness info` in the project
Then the output has 1 line for each fact: the project, the root, the git flow with its 2 branches, the GitHub owner, the CLI, the CRAP limit of the gate (S10a), and each service with its absolute folder and its exec mode

### SC66 — where

Given the project `shop` with the service `api` in the folder `services/api`
When a person runs `loopness where architect`, `loopness where codereview` and `loopness where api` in the folder `services/api/src`
Then the outputs are the absolute paths of `.loopness/the-architect`, `.loopness/codereview` and `services/api`
And `loopness where nobody` gives an error that names the 3 agents, and the exit code is 2

### SC67 — service add

Given a project, and the folder `worker` with a `Dockerfile`
When a person runs `loopness service add worker`
Then the config has the service `worker` with the path `worker`, `exec = "docker-exec"` and `container = "worker"`
And the output tells the person to run `loopness update`, which installs the Loopness files of the service
And `loopness service add worker` a second time gives an error, because the name exists
And `loopness service add worker --name jobs --exec compose-run --container queue` adds the service `jobs` with these values
And `loopness service add .` adds the project root with the name of the project

### SC184 — The service profile

Given a project with the services `api` and `web`, and a comment of the person in the table of `api`
When a person runs `loopness service set api --tests "cargo test" --lint "cargo clippy"`
Then the table `[services.checks]` of `api` has `tests` and `lint`, and the comment stays
And `loopness service set api --lint ""` removes `lint`
And `loopness info` shows `tests: cargo test` under the service `api`
And when the last command goes, the table stays, with the comment of the person above it
And for `checks = { lint = "old" }` (an inline table) of `web`, the command fails with the exit code 2, tells the person to write a `[services.checks]` table, and changes nothing
And `loopness service set nope --tests x` fails with the exit code 2, and the error names the services `api` and `web`

### SC186 — The language of a service

Given a folder with the git repository `api` with a `.rs` file
When a person runs `loopness init`
Then the service `api` has `language = "rust"` in `loopness.toml`, and `loopness info` shows `language: rust (Rust)` under it
And when a person sets `language = "go"`, then runs `loopness init` again, the value `go` stays, also with an answers file that gives the service `api` with no language
And `loopness service add tools` for a git folder with `.py` files gives the service `language = "python"`
And `loopness service set api --language python` changes it, and it writes no `[services.checks]` table
And `--language ""` removes it, and `loopness init` again does not find it again
And `--language nope` fails with the exit code 2 and lists the languages
And a `language = "Rust"` (not a key) in `loopness.toml` makes `loopness info` fail with the exit code 2, and the error lists the languages

### SC68 — service list

Given a project with the services `api` (`host`) and `web` (`compose-run`, container `web`)
When a person runs `loopness service list`
Then the output has 1 line for each service, with its name, its path and its exec mode

### SC69 — service remove

Given a project with the services `api` and `web`
When a person runs `loopness service remove web`
Then the config has only the service `api`
And the folder `web` is still there
And `loopness service remove nobody` gives an error that names the services

### SC75 — A list of services in 1 line

TOML permits the services as 1 inline list: `services = [{ name = "api", ... }]`. Loopness writes only `[[services]]` tables, and a change of the other form can lose a service or a comment.

Given a project with `services = [{ name = "api", path = "api", exec = "host" }]` and a comment of the person
When a person runs `loopness service add worker`
Then the command fails with the exit code 2, and the error tells the person to write `[[services]]` tables
And the config does not change

### SC70 — The root comes from the current folder

Given a project in the folder `a`
When a person moves the folder `a` to `b`, and runs `loopness where api` in `b`
Then the output is the path of `api` in `b`

### SC355 — The edges of the service commands

Given a project with no service
When a person runs `loopness service list`
Then the output is "No service. `loopness service add PATH` adds one."
And `loopness service add` with the absolute path of a folder of the project adds the service with a relative path
And `loopness service add ../outside` fails: the folder is not in the project

### SC438 — The key `ship` and its default

The key `ship` of `[git]` selects who ships the work after a review verdict SHIP: `person`, `ask` or `auto` (`docs/scenarios/ship.md`).

Given a `loopness.toml` with no `ship` key in `[git]`
When a person runs `loopness info`
Then the output has the line `ship: person`
And with `ship = "ask"` the line is `ship: ask`, and with `ship = "auto"` it is `ship: auto`
And with `ship = "yes"` the read of the config fails, and the error names the 3 values

### SC455 — init and update keep the key `ship`

Given a project with `ship = "ask"` and a comment of the person in the line
When a person runs `loopness init` with an answers file, and then `loopness update`
Then the line in `loopness.toml` is the same, with its comment
And the output of `init` has no question for the key
