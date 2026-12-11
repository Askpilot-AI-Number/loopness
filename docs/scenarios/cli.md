# Scenarios: the command line

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/cli.rs`.

## Scenarios

### SC1 — The version

Given the `loopness` binary
When a person runs `loopness --version`
Then the output is `loopness <version>`, where `<version>` is the version of `Cargo.toml`
And the exit code is 0

### SC2 — The help

Given the `loopness` binary
When a person runs `loopness --help`
Then the output has the line `Usage: loopness`
And the output names the option `--version`
And the exit code is 0

### SC3 — No argument outside a project

From session S4, `loopness` with no argument starts the session of the project (`docs/scenarios/session.md`).

Given a folder with no project, and a registry with no project
When a person runs `loopness` with no argument
Then the error output starts with `loopness: no project`
And the standard output is empty
And the exit code is 2
