# Scenarios: the project registry

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/registry.rs`. They run on Linux and macOS.

The registry is the file `projects.toml` in `$XDG_CONFIG_HOME/loopness/`, or in `~/.config/loopness/` when `XDG_CONFIG_HOME` is not set. It has the name and the root folder of each project on the computer. `loopness init` writes it.

## Scenarios

### SC46 — init adds the project, and `projects` shows it

Given a folder `shop` with no project
When a person runs `loopness init` there, and then `loopness projects`
Then the registry has the project `shop` with the absolute path of the folder
And the output of `loopness projects` has a line with `shop` and that path

### SC47 — 2 projects with the same name

Given the project `shop` in the folder `a`
When a person runs `loopness init` with the project name `shop` in the folder `b`
Then init stops before it changes a file, and the error names the folder `a`
And when the folder `a` has no project config any more, init in `b` takes the name `shop`

### SC48 — A project that is not there

Given a registry with the project `shop`, and a root folder with no project config
When a person runs `loopness projects`
Then the line of `shop` has the word `missing`

### SC354 — The registry with no HOME

Given the project `shop` in the registry of the folder `home`
When a person runs `loopness projects` with no `HOME` and with `USERPROFILE` set to `home`
Then the line of `shop` shows
And with `USERPROFILE` set to a folder with no registry, the output is "No project. Run `loopness init` in the folder that holds your repositories."
