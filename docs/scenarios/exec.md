# Scenarios: exec

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/exec.rs` (Linux and macOS). A fake `docker` program records its arguments, so the tests need no Docker.

- `loopness exec [--agent SERVICE] [--print] COMMAND…` runs a command for a service, in the place that its exec mode gives (decision D12). The service is `--agent`, else the agent of the pane (`LOOPNESS_AGENT`).
- `host`: the command runs in the service folder. `docker-exec`: `docker exec <container> COMMAND…`. `compose-run`: `docker compose run --rm --no-deps -T --entrypoint "" <service> COMMAND…` in the service folder, which has the compose file. `--entrypoint ""` makes the run act like `docker exec`: the start steps of the image do not run (the answer of the maintainer, 2026-12-11).
- The exit code is the exit code of the command.

## Scenarios

### SC141 — A command on the computer

Given the service `api` with `exec = "host"`
When the agent `api` runs `loopness exec sh -c "pwd; exit 7"`
Then the output is the service folder, and the exit code is 7

### SC142 — A command in Docker

Given the service `worker` with `exec = "docker-exec"` and `container = "jobs"`, and the service `web` with `exec = "compose-run"` and `container = "app"`
When the Architect runs `loopness exec --agent worker pytest -q`, then `loopness exec --agent web npm test`
Then docker gets `exec jobs pytest -q`, then `compose run --rm --no-deps -T --entrypoint "" app npm test` in the folder of `web`
And the exit code of docker is the exit code of `exec`
And `--print` prints the command and runs nothing

### SC143 — No service

Given a project
When the Architect runs `loopness exec make test` with no `--agent`
Then the command fails, and the error names `--agent`
And `loopness exec --agent nothing make test` fails, and the error lists the services
And a program of Loopness with no agent name and no `--agent` gets an error that tells "no service"

### SC360 — A program that cannot start

Given the service `api` with the exec mode `host`
When the agent `api` runs `loopness exec no-such-program`
Then the command fails, and the error names the program and the folder
