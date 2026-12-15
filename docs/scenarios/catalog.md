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
