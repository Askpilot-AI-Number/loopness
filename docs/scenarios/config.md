# Scenarios: the project config

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/config.rs`.

The project config is `.loopness/loopness.toml`. The project root is the folder that holds `.loopness/`.

## Scenarios

### SC4 — Read the project config

Given a project root with a `.loopness/loopness.toml` with `schema = 1`, the project name `shop` and the services `api` and `web`
When loopness reads the config
Then the project name is `shop`
And the services are `api` and `web`, in the order of the file, each with its path

### SC5 — Find the project root

Given a project root with `.loopness/loopness.toml` and a folder `api/src` in it
When loopness looks for the project from `api/src`
Then it finds the project root
And when loopness looks for the project from a folder with no `.loopness/loopness.toml` in it or in a parent folder, it finds no project

### SC6 — An unknown key

Given a `.loopness/loopness.toml` with the key `colour` in the `[project]` table, on line 4
When loopness reads the config
Then the read fails
And the error names the file, the line 4 and the key `colour`

### SC7 — A config of a newer loopness

Given a `.loopness/loopness.toml` with `schema = 2` and a key that this version does not know
When loopness reads the config
Then the read fails
And the error tells the person to update loopness
