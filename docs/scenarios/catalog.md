# Scenarios: the catalogs

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/catalog.rs`.

The catalogs are data files in `assets/catalog/`: `clis.toml` (the AI agent CLIs), `tools.toml` (the package managers and the tools) and `languages.toml` (the programming languages). The binary holds them.

## Scenarios

### SC8 — The catalogs load

Given the catalogs in the binary
When Loopness reads `clis.toml`, `tools.toml` and `languages.toml`
Then each file loads with no error
And in each list of each file, each key is unique

### SC9 — The AI agent CLIs of version 0.1.0

Given the catalog `clis.toml`
When Loopness reads it
Then it has the 5 CLIs of decision D5, with these keys and programs: `claude` (`claude`), `codex` (`codex`), `grok` (`grok`), `vibe` (`vibe`), `antigravity` (`agy`)
And each CLI has an install command or an install URL

### SC10 — 1 language for each file extension

Given the catalog `languages.toml`
When Loopness reads it
Then each file extension belongs to 1 language only
And the curated languages of decision D10 are in it: Python, TypeScript, JavaScript, Rust, Go and Java

## The data of the AI agent CLIs (S3)

### SC76 — Each CLI has its models and efforts

Given the catalog `clis.toml`
When Loopness reads it
Then each CLI has 1 model or more, a default model that is in its models, and a default effort that the default model has
And each effort of a model is an effort of its CLI
And the skills folder of Claude Code is `.claude/skills`, and the skills folder of each other CLI is `.agents/skills` (decision D16)

### SC77 — A local catalog

A person can add a CLI or a model with no new Loopness version (decision D5). The local catalog is `clis.toml` in the folder of the registry.

Given a local catalog with a new CLI `mycli`, and the key `claude` with only a new `models` list
When Loopness reads the CLI catalog
Then it has the 5 CLIs of the binary and `mycli`
And `claude` has the new models, and its other values come from the binary

### SC78 — A local catalog that is not valid

Given a local catalog with a key that Loopness does not know
When Loopness reads the CLI catalog
Then the read fails, and the error names the path of the local catalog
And a local catalog with `[clis]` in place of `[[clis]]` also gives an error with its path

### SC363 — The form of a local catalog

Given a local catalog with a key that is not `clis`
When Loopness reads the CLI catalog
Then the read fails with "the key `colour` is not a key of a CLI catalog"
And a local catalog with `clis = [1]` gives "each entry of `clis` must be a table"

## The model cache of a CLI

The model cache is the file in which a CLI keeps the model list of the account of the person. A listed model is a model of the cache that the CLI shows in its own model picker.

- A CLI of the catalog can name its model cache as data.
- A model that the CLI hides, or that it refuses, is a hidden model. Mistral Vibe names some hidden models in a second file, its model catalog filter.
- With a cache that gives 1 listed model or more, the popup of the board and `init` offer the listed models, in the order of the CLI, with the efforts of the cache. The efforts have the order of the effort list of the CLI, and an effort that this list does not have comes after them.
- Each model of the cache and each model of `models` is valid in a config.
- With no usable cache, the model list is `models` of the catalog.
- `loopness hook` and `loopness statusline` do not read the cache. This requirement has 1 test in `tests/agentcli.rs`, and no scenario.

SC423 to SC434 use this test cache of Codex. SC556 to SC562 give their own files. It has the form of `~/.codex/models_cache.json` of Codex 0.179.0. SC423, SC427, SC431, SC433 and SC434 are in `docs/scenarios/board.md`, SC424 and SC432 in `docs/scenarios/init.md`, and SC425 and SC426 in `docs/scenarios/config.md`.

| `slug` | `visibility` | `priority` | efforts |
|---|---|---|---|
| `gpt-a` | `list` | 2 | `low`, `high` |
| `gpt-b` | `list` | 1 | `low`, `medium`, `max` |
| `gpt-c` | `hide` | 3 | `low`, `medium` |

### SC422 — The catalog names the model cache of 3 CLIs

Given the catalog `clis.toml` of the binary
When Loopness reads it
Then Codex has a model cache with the file `~/.codex/models_cache.json` and the keys of that file
And Grok Build has a model cache with the file `~/.grok/models_cache.json` and the keys of that file
And Mistral Vibe has a model cache with the file `~/.vibe/model_catalog_cache.json` and the keys of that file, and a filter with the file `~/.vibe/experiment_eval_cache.json`
And no other CLI of the binary has a model cache
And a local catalog with a key that the table `[clis.model_cache]` does not know gives an error

### SC428 — No cache file

Given no file at the path of the model cache of Codex
When the popup draws the model row of Codex
Then the row has the 2 models of `models`: `gpt-6-luna`, `gpt-5.6-luna`
And the row does not have `gpt-5.6-terra`. Codex retires this model on 2026-12-23 (`docs/cli-checks.md`)
And `loopness init` offers the same 2 models for Codex
And the default model of Codex is `gpt-6-luna`
And Loopness prints no error

### SC429 — A cache that Loopness cannot use

The cache is an internal file of the CLI, and its form can change with each version.

Given a cache file that is not JSON
When Loopness reads the CLI catalog
Then the model list of Codex is `models` of the catalog, and no command gives an error
And a JSON file with no `models` list gives the same result
And a `models` list with 0 listed models gives the same result. A model with no ID or with no effort does not count
And the result is the same after a read of a usable cache

### SC430 — A local `models` list turns off the cache

Given the test cache, and a local catalog with the key `codex` and only `models` with `gpt-mine`
When Loopness reads the CLI catalog
Then the popup offers only `gpt-mine` for Codex, and `gpt-a` is not valid in a config
And a local catalog with a new CLI `mycli`, with `models` and its own `model_cache`, offers the listed models of its cache
And a local entry of Codex with `models` and its own `model_cache` uses that cache
And a local entry of Codex with no `models` keeps the cache of the binary
And with no home folder, a cache with `~` in its path is not usable, and a cache with an absolute path is usable

### SC556 — The Grok Build file

Given a Grok file with `grok-5` (efforts `xhigh`, `high`, `low`), `grok-4.7` (`high`, `low`) and the hidden model `grok-old` (`high`)
When a person opens the model popup of a Grok Build agent
Then the popup offers `grok-5` and `grok-4.7`, and not `grok-old`
And the efforts of `grok-5` show as `low`, `high`, `xhigh`
And an effort that Loopness does not know for Grok Build comes after these efforts
And `loopness init` offers the same 2 models
And a config with `grok-old` is valid

### SC557 — The Mistral Vibe file

Given a Vibe file with 1 entry: `mistral-large-4-0` (`low`, `medium`, `high`) and `mistral-5-0-flash` (`low`, `high`, `max`)
When a person opens the model popup of a Vibe agent
Then the popup offers the 2 models in the order of the file, each with its efforts
And `loopness init` offers the same 2 models
And a model with a value in `requires` is a hidden model: Vibe refuses each turn on it

### SC558 — 2 accounts in the Vibe file

Mistral Vibe keeps 1 entry for each API key. Loopness reads no API key, so it takes the newest entry.

Given a Vibe file with an entry of today with `model-new`, and an entry of 5 days before with `model-old`
When a person opens the model popup of a Vibe agent
Then the popup offers `model-new`, and not `model-old`
And with only an entry of 40 days before, the popup offers the models of that entry

### SC559 — A file of Grok Build or Mistral Vibe that Loopness cannot use

Given a Grok file that is not JSON, and a Vibe file with 0 entries
When a person runs `loopness info` and opens the model popup
Then each command works, and the 2 CLIs offer their fixed lists
And a file with a wrong type at a key gives the same result
And a model with no ID or with no effort in such a file does not count

### SC560 — The new models of the fixed lists

Given a project whose config names no model for Claude Code
When a person runs `loopness model api`
Then the model is `claude-opus-5-6`
And the popup offers `claude-fable-5-2`, `claude-opus-5-6`, `claude-opus-5-5`, `claude-sonnet-5-6`, `claude-sonnet-5-5` and `claude-haiku-5-5`
And a config with `claude-opus-5-5` keeps that model
And the fixed list of Mistral Vibe has `mistral-5-0-flash` and `mistral-5-0-nano`, and the fixed list of Antigravity CLI has `gemini-helium`

### SC561 — A local catalog of a person

Given a local catalog with the key `vibe` and only a `models` list with `my-model`
When a person opens the model popup of a Vibe agent
Then the popup offers only `my-model`
And a local catalog with a `[clis.model_cache]` in the form of Loopness 0.5.0 works as before, also with a key that has a `.` in it

### SC562 — The models that Mistral Vibe hides

Mistral Vibe 3.2.7 does not start with a model of the list `hide` of its model catalog filter (`docs/cli-checks.md`).

Given a Vibe model file with `mistral-large-4-0`, `mistral-medium-latest` and `zai-glm-5-3`, and a filter file whose `hide` list has `mistral-medium-latest`
When a person opens the model popup of a Vibe agent
Then the popup offers `mistral-large-4-0` and `zai-glm-5-3`, and not `mistral-medium-latest`
And `loopness init` offers the same 2 models
And a config with `mistral-medium-latest` is valid
And the `hide` list comes from the first rule with a `force` value, else from `defaultValue`, in the newest entry of the file. This value is an object, or a text that holds the JSON of the object
And with no filter file, a filter file that is not JSON, or no `hide` list in it, the popup offers the 3 models
And with no model file, the filter changes nothing: the popup offers the fixed list

### SC563 — A local list with no default model

A new default model of the binary must not break the local catalog of a person. The rule applies to each CLI.

Given a local catalog with the key `claude` and only `models` with `claude-opus-5-5` and `claude-haiku-5-5`, and a project whose config names no model
When a person runs `loopness model api`
Then the model is `claude-opus-5-5`, the first model of the local list, and no command gives an error
And when the local list has `claude-opus-5-6` at a different place, the model is `claude-opus-5-6`
And when the local catalog gives `default_model`, that value applies

## The model command of a CLI

Antigravity CLI keeps no model file, but its command `agy models` prints the models of the account. Loopness runs this command in the background, and it keeps the result in its own file: the kept list.

- A CLI of the catalog names its command and the form of the output as data: `[clis.model_command]`. The code has no name of a CLI for it.
- The kept list is `model-lists/<CLI>.json` in the folder of the project registry. It has the time of the last good run, the time of the last run, and the models with their efforts. The rules of the model cache apply to it.
- The board pane runs the command when the last good run is 1 day old, or when there is no kept list. After a failed run, the next run comes after 1 hour. The limit of a run is 15 seconds.
- `loopness init` runs the command only when there is no kept list, and only for a person in the form. The limit is 5 seconds.
- `LOOPNESS_MODEL_CHECK=0` stops each run. `LOOPNESS_MODEL_TIMEOUT` gives a different limit in seconds: the tests use it.
- A failed run gives no message, and the loop log gets no line.
- The hidden command `model-check` does 1 run. The board pane and `init` start it, and it lives on when the board pane closes. So it can stop the program.
- `loopness hook` and `loopness statusline` do not read the kept list, and they run no model command.

The tests are in `tests/models.rs`. The tests of `loopness init` (SC567, and a part of SC568) are in `tests/init.rs`. They run on Linux and macOS. Each test has its own `agy`: no test runs the real program.

### SC564 — The first list

Given `agy` on the PATH, no kept list, and `agy models` with the lines `gemini-helium-high`, `gemini-helium-low` and `gemini-4-hydrogen-xhigh`
When the board pane of a session starts
Then Loopness runs `agy models` 1 time in the background, and the board draws with no wait
And after the run, the popup offers `gemini-helium` (`low`, `high`) and `gemini-4-hydrogen` (`xhigh`)
And before the end of the run, the popup offers the fixed list
And the program has no terminal, and its input is empty
And a label that is not UTF-8 changes no model
And a model that only the fixed list has is valid in a config
And a local `models` list for the CLI turns off the kept list and the command

### SC565 — 1 run a day

Given a kept list that is 2 hours old
When a second session starts
Then Loopness does not run `agy models`, and the popup offers the kept list
And with a kept list that is 25 hours old, Loopness runs it 1 time, also with 2 sessions that run
And a run that a different session did after the look at the file does not run again

### SC566 — The command fails

Given a kept list of 2 days before, and `agy models` that gives the exit code 1
When the board pane runs it
Then the kept list stays, and the popup offers its models
And a run with no model line, and a run that needs more time than its limit, give the same result
And the next run comes after 1 hour, also in a board pane that runs
And a run at its limit ends the program and its children
And a board pane that closes ends the program and its children
And a kept list that Loopness cannot read gives the fixed list, and a new run

### SC567 — `loopness init` with no kept list

Given `agy` on the PATH, and no kept list
When a person selects Antigravity CLI in `loopness init`
Then `init` runs `agy models` 1 time and offers its models
And the result is the same when Antigravity CLI is the only CLI on the PATH
And when the command gives no answer at the limit, `init` offers the fixed list and continues
And the result is the same when the program ignores the stop signal: `init` does not wait longer, and no process stays
And when Antigravity CLI is the CLI of the config and the person selects a different CLI, `init` runs no command
And with a kept list, `init` offers its models and runs no command
And with no terminal or with an answers file, `init` runs no command

### SC568 — No run

Given `LOOPNESS_MODEL_CHECK=0`
When a session starts, or a person selects Antigravity CLI in `loopness init`
Then Loopness does not run `agy models`
And with no `agy` on the PATH, the result is the same, with no message

### SC569 — A model with no effort

Antigravity CLI does not support `--effort` for `gemini-3.8-flash` (`docs/cli-checks.md`).

Given `agy models` with the lines `gemini-3.8-flash` and `gemini-helium-high`
When the board pane runs it
Then the popup offers `gemini-helium`, and not `gemini-3.8-flash`
And a line with only an effort does not count

## The lists of the commands

### SC627 — A local catalog of version 0.7.1

Given a local `clis.toml` that gives `claude` its own `[clis.settings]` with `allow` and `allow_architect`, and `codex` its own `[clis.rules]` with `allow` and `allow_architect`
When Loopness loads the catalog and makes the rules of the 2 CLIs
Then there is no error
And the 2 CLIs have exactly the rules of the local lists, and no rule of the common list or of the tools (SC668 in [agentcli.md](agentcli.md))
And a local table `settings` or `start` with no key for the rules gives no rules, and a local `[clis.rules]` with no list uses the common list
And a local `[commands]` gives the error of an unknown key

### SC628 — A new command in no list

Given the visible commands and subcommands of `src/cli.rs`, and the 3 lists of the catalog
When the test compares them
Then each command is in exactly 1 list, directly or through its group (`loopness board add` through `loopness board`)
And each entry of a list is a command of `src/cli.rs`
And a command that is in no list makes the test red, with its name in the message
