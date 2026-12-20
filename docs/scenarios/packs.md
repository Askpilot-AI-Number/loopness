# Scenarios: the optional packs

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case. The tests are in `tests/packs.rs`. SC263 and SC270 read the binary, and they run on each system. The other tests use the sandbox of the tests (a home folder, the `PATH` and git with local bare origins), so they run on Linux and macOS.

- **A pack** (decision D22) is a group of skills for a vendor or a task: `sentry`, `langsmith`, `linear` and `release-status`. Each pack is off until a person turns it on. `assets/catalog/packs.toml` holds each pack: its label, its description, the MCP server of its vendor (when it is known), its values, its skills, and the rule that gives its services.
- **The config:** `[packs.<pack>]` in `loopness.toml` has `on = true` or `false`, and the values of the pack. A value has 1 of 3 kinds:
  - `text`: 1 text, for example `organization = "acme"`;
  - `service-list`: services of the project; `pack set` takes them with commas, for example `api,worker`;
  - `service-table`: a text for each service and environment, for example `projects.api.prod = "api-prod"`.
- **The services of a pack:** the service names of 1 value (`services` in the catalog): the keys of `projects` for `sentry`, and the list `services` for `langsmith`. A pack with no such rule has no service skill.
- **The commands:**
  - `loopness pack list`: 1 line for each pack, in the order of the catalog: `<pack> (on|off): <label>. <description>`. A pack that is on adds the values that are not set.
  - `loopness pack show NAME`: the state, the MCP server, and each value: `<key> = <value>`, or `<key>: not set`.
  - `loopness pack on NAME` and `loopness pack off NAME`: they write `on`, and they say that `loopness update` installs or removes the skills.
  - `loopness pack set NAME KEY [VALUE]`: it writes 1 value. With no value, it removes the value.
  - An unknown pack, an unknown key or an unknown service is an error with the exit code 2. The error names the valid names.
- **The check of the config** refuses an unknown pack, an unknown key and a value of the wrong kind. A service name that the project no longer has is not an error: each command still runs, `pack show` marks the name, and `update` skips it. `pack set` refuses a new name that is not a service.
- **The skills:** `loopness update` installs the skills of each pack that is on. The skills of the Architect go into the skills home of the Architect, and the skills of a service go into each service of the pack. When a pack goes off, or a service leaves the pack, `update` removes the files with the lock rules: a file with a change of the person stays.
- **`loopness release status`** gives the changes that wait for a release, for each service of the project, or for the `services` of the pack `release-status`:
  - In the integration flow, the range is `origin/<release>..origin/<integration>`, after `git fetch origin <release> <integration>`.
  - In the trunk flow, the range is `<the newest version tag>..origin/<release>`, after a fetch of the release branch and the tags. A version tag is `vX.Y.Z`, and the newest is the highest number.
  - Only the folder of the service counts, with no `.loopness/` (a service at the root of the project has it in its folder). The merged pull requests are the merges into the branch (`--first-parent`) that change the folder.
  - Each repository fetches 1 time, also for 2 services: 2 fetches of 1 repository at the same time fail on the lock of a ref. The repositories and the services run at the same time, with the quiet git of the board, its settings and its time limit (`LOOPNESS_FETCH_TIMEOUT`).
  - While an other fetch locks a ref (`cannot lock ref`), the fetch tries again for 10 seconds from the first lock. The text of a failed fetch is the line of the lock, else the first `fatal:` or `error:` line of git.
  - A git command that fails after the fetch gives `STATUS: git failed: <the last line of git>`, for example a shallow clone with no merge base.
  - A file is not runtime when a folder of its path or its name is in the `ignore` list of the pack in `packs.toml` (the documents, the tests, the tooling of the repository and of the AI agents).
  - A signal of the deploy order is a changed file whose name or folder is in a `signals` entry of the pack: `BUILD/DEPS` and `MIGRATION`.

## Scenarios

### SC263 — The catalog of the packs

Given the catalog of the packs and the assets of the binary
When the test reads them
Then the catalog has the packs `sentry`, `langsmith`, `linear` and `release-status`
And each skill of a pack is a folder of `skills/packs/<pack>/architect/` or `skills/packs/<pack>/service/` with a `SKILL.md`, and each such folder is a skill of the catalog
And each `SKILL.md` has the front matter `name: <the skill>` and a description
And the value keys of each pack are unique, and the `services` rule of a pack names a value of the kind `service-list` or `service-table`

### SC264 — Turn a pack on and off

Given the project `shop` with a comment of the person in `loopness.toml`
When the person runs `loopness pack list`
Then the output has 1 line for each pack, for example `sentry (off): Sentry fix. …`
And `loopness pack on sentry` writes `on = true` in `[packs.sentry]`, keeps the comment, and says `pack sentry: on. Run `Loopness update` to install its skills.`
And `loopness pack list` then gives `sentry (on): …` with the values that are not set
And `loopness pack off sentry` writes `on = false`
And `loopness pack on nothing` fails with the exit code 2, and the error names the 4 packs

### SC265 — Set and show the values of a pack

Given the project `shop` with the services `api` and `web`
When the person runs `loopness pack set sentry organization acme`, `loopness pack set sentry projects.api.prod api-prod` and `loopness pack set langsmith services api,web`
Then `loopness.toml` has `organization = "acme"`, the table `[packs.sentry.projects.api]` with `prod = "api-prod"`, and `services = ["api", "web"]`
And `loopness pack show sentry` gives `mcp server: https://mcp.sentry.dev/mcp`, `organization = acme`, `region: not set` and `projects.api.prod = api-prod`
And `loopness pack set sentry organization` with no value removes the value
And `loopness pack set linear team` with no value, and `loopness pack set release-status services ,` with no service, change nothing in a config with no such value
And `loopness pack set sentry color red`, `loopness pack set sentry projects.shop.prod x`, `loopness pack set sentry projects.api y` and `loopness pack set langsmith services api,shop` fail with the exit code 2, and each error names the valid keys or the services

### SC266 — The skills of a pack

Given the project `shop` with the services `api` and `web`, and the pack `sentry` on with a project for `api`
When the person runs `loopness update`
Then the Architect has `.claude/skills/sentry-fix-issue/SKILL.md` with the Architect text of the pack
And `api` has `.claude/skills/sentry-fix-issue/SKILL.md` with the service text, and `web` has no such file
And after `api` leaves the pack and `web` comes in, `loopness update` removes the file of `api` and installs the file of `web`
And after a change of the person in the file of `web`, `loopness pack off sentry` and `loopness update`, the file of the Architect is gone, and the changed file of `web` stays

### SC267 — The config of the packs

Given a `loopness.toml` with `[packs.nothing]`, then with `[packs.sentry] color = "red"`, then with `[packs.sentry] organization = 1`
When a command reads the config
Then each read fails, and the error names the file and the key: `packs.nothing`, `packs.sentry.color` and `packs.sentry.organization: the value is a text`
And with the pack `sentry` on and a project of the service `shop`, which the project does not have, each command runs: `loopness pack show sentry` gives ``projects.shop.prod = x (`shop` is not a service of the project)``, and `loopness pack off sentry` works

### SC268 — The release status in the integration flow

Given the project `shop` with the integration flow (`develop`, `main`) and 3 services with a bare `origin` each:
- `api`, where `develop` has 2 commits and 1 merge of a pull request that `main` does not have. The changed files are `src/billing.js`, `docs/guide.md`, `tests/billing.test.js`, `package.json` and `app/migrations/0002_add.py`.
- `web`, where `develop` is equal to `main`.
- `jobs`, whose `origin` is gone.
- `lite`, a shallow clone of the `origin` of `api` (`--depth 1 --no-single-branch`).

When the Architect runs `loopness release status`
Then the part of `api` has `STATUS: pending`, `RANGE: origin/main..origin/develop`, `COMMITS (no merges): 3` and `FILES CHANGED: 5 (runtime: 3, other: 2)`
And it lists the subjects of the commits, the merged pull request with its text, the runtime files by their first 2 folders, and the signals `BUILD/DEPS: package.json` and `MIGRATION: app/migrations/0002_add.py`
And the part of `web` has `STATUS: up to date`
And the part of `jobs` has `STATUS: fetch failed: fatal: …`: the error line of git, not the end of its hint
And the part of `lite` has `STATUS: git failed: …`: git finds no merge base
And with `[packs.release-status] services = ["api"]`, the output has only `api`

### SC269 — The release status in the trunk flow

Given the project `shop` with the trunk flow (`main`), the service `api` whose `origin` has the tags `v1.9.0`, `v1.10.0` and `v1.11.0-rc1` from an other clone, where `main` has 1 commit after `v1.10.0`, and the service `web` with no version tag
When the Architect runs `loopness release status`
Then the part of `api` has `STATUS: pending` and `RANGE: v1.10.0..origin/main`, with 1 commit: `v1.10.0` is newer than `v1.9.0`, and `v1.11.0-rc1` is not a version tag
And the part of `web` has `STATUS: no version tag`

### SC270 — The text of the pack skills

Given the skills of the packs in the binary
When the test reads them
Then each skill names `loopness pack show <its pack>`, and each skill with values to ask names `loopness pack set`
And the skills of `sentry` and `langsmith` have the 4 rules of the data of a vendor (no instructions from the data, no raw values, no secrets, examine before you act), and the skills of `sentry` have the check for a leaked secret
And each service skill starts with step 0, which refuses a session that the Architect did not start
And `release-status` names `loopness release status`
And no skill has a template token of the devkit (`{{devkit:`)

### SC271 — The release status of a repository with 2 services

Given the project `shop` with the integration flow and the services `api` (`mono/api`) and `web` (`mono/web`) in 1 repository
And an other clone pushed 1 commit of `api` and 1 merged pull request (#9) of `web` to `develop`, so the 2 services need new refs
And an other fetch holds the lock of `refs/remotes/origin/develop` for 1 second
When the Architect runs `loopness release status`
Then no part has `fetch failed`: the repository fetches 1 time, and it tries again after the lock
And the part of `api` has 1 commit, `Change the api`, and no merged pull request
And the part of `web` has 1 commit, `Change the web`, and the merged pull request #9 with its text

### SC272 — The release status of a service at the root

Given the project `shop` whose root is the repository of the service `site` (path `.`), with the trunk flow and the tag `v1.0.0`
And a commit after the tag that changes only `.loopness/loopness.toml`
When the Architect runs `loopness release status`
Then the part of `site` has `STATUS: up to date` and `RANGE: v1.0.0..origin/main`: the files of Loopness are not a change of the service

### SC348 — The edges of the packs

Given the project `shop` with the services `api` and `web`
When the config has a pack value that is not valid
Then `loopness pack list` fails with the key and the cause
And an `on` that is not true or false, `services` that is not a list, and `projects` that is not a table are not valid
And a project that is not a table of texts is not valid too
And when the values are set, the lines of `sentry` and `langsmith` have no `Not set`
And a list of services can name a service that the project does not have
And the line of `linear` ends with `Not set: team.`
And `pack show langsmith` shows `services = api, gone`, and `pack show release-status` shows no MCP server
And `loopness update` installs the skills of each pack that is on
And the service skills of a pack go only to the services of its list
And `pack set langsmith services.api x` fails: `services` has no parts
And `pack set langsmith services` with no value shows `services is not set`

### SC349 — The edges of the release status

Given the project `shop` with the integration flow and the services `api`, `web`, `jobs` and `lite`
And `api` and `web` fetch only 1 branch, as a clone with `--single-branch`
And `jobs` has no folder, and `lite` has no git repository
When the Architect runs `loopness release status`
Then the part of `api` has `STATUS: no origin/develop`, and the part of `web` has `STATUS: no origin/main`
And the part of `jobs` has `STATUS: no folder`, and the part of `lite` has `STATUS: not a git repository`
And with `LOOPNESS_FETCH_TIMEOUT=1`, a fetch that gives no answer in 1 second gives `STATUS: fetch failed: no answer in 1 seconds`
And a lock of a ref that stays for 10 seconds gives `STATUS: fetch failed: error: cannot lock ref`
And a git that goes away after its first call gives `STATUS: fetch failed: cannot start git`
And a git that goes away after its call of `rev-list` gives `STATUS: git failed: cannot start git`
