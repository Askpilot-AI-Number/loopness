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
- With a cache that gives 1 listed model or more, the popup of the board and `init` offer the listed models, in the order of the CLI, with the efforts of the cache.
- Each model of the cache and each model of `models` is valid in a config.
- With no usable cache, the model list is `models` of the catalog.
- `loopness hook` and `loopness statusline` do not read the cache. This requirement has 1 test in `tests/agentcli.rs`, and no scenario.

SC423 to SC434 use this test cache of Codex. It has the form of `~/.codex/models_cache.json` of Codex 0.179.0. SC423, SC427, SC431, SC433 and SC434 are in `docs/scenarios/board.md`, SC424 and SC432 in `docs/scenarios/init.md`, and SC425 and SC426 in `docs/scenarios/config.md`.

| `slug` | `visibility` | `priority` | efforts |
|---|---|---|---|
| `gpt-a` | `list` | 2 | `low`, `high` |
| `gpt-b` | `list` | 1 | `low`, `medium`, `max` |
| `gpt-c` | `hide` | 3 | `low`, `medium` |

### SC422 — The catalog names the model cache of Codex

Given the catalog `clis.toml` of the binary
When Loopness reads it
Then Codex has a model cache with the file `~/.codex/models_cache.json` and the keys of that file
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
