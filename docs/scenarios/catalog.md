# Scenarios: the catalogs

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/catalog.rs`.

The catalogs are data files in `assets/catalog/`: `clis.toml` (the AI agent CLIs), `tools.toml` (the package managers and the tools) and `languages.toml` (the programming languages). The binary holds them.

## Scenarios

### SC8 — The catalogs load

Given the catalogs in the binary
When loopness reads `clis.toml`, `tools.toml` and `languages.toml`
Then each file loads with no error
And in each list of each file, each key is unique

### SC9 — The AI agent CLIs of version 0.1.0

Given the catalog `clis.toml`
When loopness reads it
Then it has the 5 CLIs of decision D5, with these keys and programs: `claude` (`claude`), `codex` (`codex`), `grok` (`grok`), `vibe` (`vibe`), `antigravity` (`agy`)
And each CLI has an install command or an install URL

### SC10 — 1 language for each file extension

Given the catalog `languages.toml`
When loopness reads it
Then each file extension belongs to 1 language only
And the curated languages of decision D10 are in it: Python, TypeScript, JavaScript, Rust, Go and Java
