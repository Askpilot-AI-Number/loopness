# Scenarios: the project config

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/config.rs`.

The project config is `.loopness/loopness.toml`. The project root is the folder that holds `.loopness/`.

## Scenarios

### SC4 — Read the project config

Given a project root with a `.loopness/loopness.toml` with `schema = 1`, the project name `shop` and the services `api` and `web`
When Loopness reads the config
Then the project name is `shop`
And the services are `api` and `web`, in the order of the file, each with its path

### SC5 — Find the project root

Given a project root with `.loopness/loopness.toml` and a folder `api/src` in it
When Loopness looks for the project from `api/src`
Then it finds the project root
And when Loopness looks for the project from a folder with no `.loopness/loopness.toml` in it or in a parent folder, it finds no project

### SC6 — An unknown key

Given a `.loopness/loopness.toml` with the key `colour` in the `[project]` table, on line 4
When Loopness reads the config
Then the read fails
And the error names the file, the line 4 and the key `colour`

### SC7 — A config of a newer Loopness

Given a `.loopness/loopness.toml` with `schema = 2` and a key that this version does not know
When Loopness reads the config
Then the read fails
And the error tells the person to update Loopness

## The keys of S2

The S2 keys: `[git]` (`flow`, `release`, `integration`), `[vcs]` (`host`, `owner`), `[agents]` (`cli`), and for each service `exec` and `container`. `[vcs]` is optional. Each other key is required.

### SC40 — Read the S2 keys

Given a config with `flow = "integration"`, `release = "main"`, `integration = "develop"`, the GitHub owner `octo`, the CLI `claude`, the service `api` with `exec = "host"`, and the service `web` with `exec = "compose-run"` and `container = "web"`
When Loopness reads the config
Then it has each of these values

### SC41 — A name that is not valid

tmux 3.7c cannot find a session or a pane with a `.` in its name. The names `architect` and `codereview` are the names of the 2 agents of each project. A name that starts with `codereview-` is the name of a reviewer pane (`docs/scenarios/reviewers.md`).

Given a config with the project name `my.shop`
When Loopness reads the config
Then the read fails, and the error names the key `project.name`
And the read also fails for the project name `Shop`, for the service names `architect` and `codereview-bot`, and for 2 services with the same name

### SC42 — A service path outside the project

The sync writes files into the folder of each service, and the lock file has paths relative to the project root.

Given a config with the service path `../api`
When Loopness reads the config
Then the read fails, and the error names the path
And the read also fails for an absolute path
And the path `.` (the project root) is valid

### SC43 — A key that the other keys do not permit

Given a config with `flow = "trunk"` and `integration = "develop"`
When Loopness reads the config
Then the read fails, and the error names the key `git.integration`
And the read also fails for `flow = "integration"` with no `integration`, for `exec = "host"` with a `container`, and for `exec = "docker-exec"` with no `container`

### SC44 — An AI agent CLI that the catalog does not have

Given a config with `cli = "cursor"` in `[agents]`
When Loopness reads the config
Then the read fails, and the error names `agents.cli` and the CLIs of the catalog

### SC45 — An edit keeps the text of the person

Given a config with a comment of the person on its own line, and a comment at the end of the line of the service `api`
When `loopness service add` adds a service
Then the config has the new service
And both comments of the person are in the config, at the same places

### SC218 — The runtime of a review part

A part of parts mode (`docs/scenarios/reviewers.md`) has the key `codereview.<part>`: `codereview.correctness`, `codereview.scenarios`, `codereview.tests` or `codereview.security`. No reviewer name and no service name has a `.`. Its table is `[reviewers.parts.<part>]`, with the keys `cli`, `model` and `effort`.

Given a config with `[agents.codereview] model = "claude-sonnet-5-5"`
When a person runs `loopness model codereview.tests --model claude-haiku-5-5 --effort low`
Then the config has `[reviewers.parts.tests]` with `model = "claude-haiku-5-5"` and `effort = "low"`
And `loopness model codereview.tests` shows the model and the effort from `reviewers.parts.tests`, and the CLI from `agents.cli`
And `loopness model codereview.security` shows the model `claude-sonnet-5-5` from `agents.codereview.model`
And a part with `cli = "claude"`, the CLI that the lead runs, also has the model `claude-sonnet-5-5` from `agents.codereview.model`
And the read fails for `[reviewers.parts.style]`: `style` is not a part

### SC353 — The edges of the config

Given the config, the lock file and the registry at their limits
When Loopness reads or changes them
Then the name of the folder `My Shop` gives the project name `my-shop`, and a name with no letter or digit gives `project`
And an exec mode that is not valid, an agent that the config does not have, and a part that does not exist give an error
And a change of `ste` keeps the comment of the person
And a model of a service that the config does not have now changes nothing: a person can change the file while the board runs
And the language or the removal of a service that the config does not have gives no change
And the removal of the last service removes `services`
And a pack table in 1 line, or a table in 1 line on the path of a pack value, gives an error that names the table
And the removal of a value of a pack with no table, or with no table on the path of the value, changes nothing
And a second change of a review part writes into the tables of the parts from before
And a config that is not valid TOML gives an error: a person can change it while the board runs
And a lock file, a config and a registry that Loopness cannot read, make or write give an error with the path

### SC425 — A model of the account is valid

Given the test cache of `docs/scenarios/catalog.md`, and a project with the service `api`
When a person runs `loopness model api --cli codex --model gpt-a --effort high`
Then the command writes these values into the table of `api`, with the exit code 0
And `loopness model api --effort medium` gives an error that names `low` and `high`, and the config does not change
And a model that is in the cache and in `models` of the catalog is in the model list 1 time, with the efforts of the cache

### SC426 — A hidden model and a catalog model stay valid

Given the test cache of `docs/scenarios/catalog.md` with 2 changes: `gpt-5.6-terra` in place of `gpt-c`, and the effort `ultra` for `gpt-b`
And a local catalog that gives Codex the model `gpt-mine` and the model cache of the binary
And a config with `api` on Codex with `gpt-5.6-terra`, and `web` on Codex with `gpt-mine`
When a person runs `loopness info`
Then the command works: a hidden model of the cache and a model of the catalog are valid in a config
And `loopness model api` shows `gpt-5.6-terra`, and `loopness model web` shows `gpt-mine`
And the popup of an agent on Claude Code offers only `gpt-b` and `gpt-a` for Codex, not `gpt-5.6-terra`
And the popup offers the effort `ultra` for `gpt-b`

### SC633 — The keys of the reviewers

Given a config with the table `[reviewers]`
When Loopness reads it with `limits = 3`
Then it gives the error for an unknown key, and the error names `limits`
And `limit` and `part_limit` are good with each value, for example `-1` or a text
And `gate_limit` is 2 when the key is not there, and `gate_limit = 0` is good
And `gate_limit = -1` gives an error that names the key
