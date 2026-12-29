# Scenarios: the instruction files and the skills

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/instructions.rs`. SC178, SC179, SC188 and SC466 use no sandbox: they run on each system. The other tests run on Linux and macOS.

`loopness init` and `loopness update` install the instruction files and the skills into each agent folder: `.loopness/the-architect`, `.loopness/codereview` and the folder of each service. They use the lock rules of `docs/scenarios/assets.md`.

| Target in an agent folder | What it holds |
|---|---|
| `AGENTS.md` | The managed block of the role: the Architect, codereview or a service. The block has the CLI table, and the writing rule when it is on. |
| `CLAUDE.md` | The 1 line `@AGENTS.md`. Claude Code reads `CLAUDE.md`, and the other 4 CLIs read `AGENTS.md` (`docs/cli-checks.md`). |
| `.claude/skills/<skill>/SKILL.md` | The skills of the role. The Architect and each service also get the shared skills (`discussion`). `codereview` gets no shared skill. |
| `.claude/skills/language-pack/SKILL.md` | A service only: the language pack of its `language` (decision D10). A language with no curated pack gets none: `/loopness-init` writes one from a template, and the project owns it. |
| `.claude/skills/<skill>/local.md` | Not managed: the rules of the repository for that skill. The project owns it. |
| `.agents/skills` | A link to `../.claude/skills`, for the CLIs that read `.agents/skills`. Git does not see it: it is in `.git/info/exclude`. |

- Each agent folder gets the files of each CLI of the Loopness catalog. The CLI of a pane can change with the popup of the board, and the pane then needs no `update`. A CLI of the local catalog of a person adds nothing: git keeps the files, and each person must get the same files.
- A service whose folder is missing gets nothing, and its entries stay in the lock.
- The writing rule is the key `ste` of `[agents]` in `loopness.toml` (decision D17). The default is `true`.

## Scenarios

### SC170 — The instruction files of a new project

Given a folder with the git repository `api`
When a person runs `loopness init` with an answers file
Then `.loopness/the-architect/AGENTS.md`, `.loopness/codereview/AGENTS.md` and `api/AGENTS.md` each have the managed block of their role
And each of the 3 folders has a `CLAUDE.md` with the 1 line `@AGENTS.md`
And `.loopness/the-architect/.claude/skills/` has each skill of the Architect
And `.loopness/the-architect/.agents/skills` is a link to `../.claude/skills`
And the lock has each block and each file
And after a second `loopness update`, each `CLAUDE.md` is still a managed file of the lock, and the output has no note

### SC171 — The text of the person stays

Given a service `api` with an `AGENTS.md` that has the text of the person, and its own skill `deploy` in `.claude/skills`
When a person runs `loopness init`
Then `api/AGENTS.md` has the text of the person, and then the managed block
And `api/.claude/skills/deploy/SKILL.md` does not change
And `api/.agents/skills` is a link to `../.claude/skills`, so it shows the skill `deploy`

### SC172 — A CLAUDE.md with text becomes AGENTS.md

Given a service `api` with a `CLAUDE.md` that has the text of the person, and no `AGENTS.md`
When a person runs `loopness init --dry-run`
Then the plan has the lines `rename api/CLAUDE.md → api/AGENTS.md` and `add api/CLAUDE.md`, and no file changes
And when a person runs `loopness init`, `api/AGENTS.md` has the text of the person and then the managed block
And `api/CLAUDE.md` has the 1 line `@AGENTS.md`

### SC173 — A CLAUDE.md and an AGENTS.md with text

Given a service `api` with a `CLAUDE.md` and an `AGENTS.md`, each with the text of the person
When a person runs `loopness init`
Then `api/CLAUDE.md` does not change
And the output has a note that tells the person to move the text of `api/CLAUDE.md` into `api/AGENTS.md`
And a service `web` whose `CLAUDE.md` has text and the line `@AGENTS.md` gets no change of `CLAUDE.md` and no note
And a service `db` whose `CLAUDE.md` is a link to its `AGENTS.md` gets no change of `CLAUDE.md` and no note
And a service `api3` whose `CLAUDE.md` has only the line `@AGENTS.md` gets no change of `CLAUDE.md` and no note, and the lock has that file
And when a person adds text to the managed `CLAUDE.md` of `api2` and keeps its line `@AGENTS.md`, `loopness update` keeps the file and asks nothing

### SC174 — A real .agents/skills folder

Given a service `api` with its own skill in `.claude/skills`, and a real folder `.agents/skills` with a different skill
When a person runs `loopness init`
Then `api/.agents/skills` is still the folder of the person
And the output has a note that names `api/.agents/skills`

### SC175 — Git does not see the link

Given a project with the service `api`, a git repository, after `loopness init`
When a person runs `git status` in `api`
Then the output has `AGENTS.md` and `CLAUDE.md`
And it does not have `.agents`
And `.git/info/exclude` of `api` has the line `/.agents/skills`

### SC176 — The CLI table

Given a local catalog of the person with the CLI `mine`
When a person runs `loopness init`
Then the CLI table of the block of `api` has 1 column for each CLI of the Loopness catalog, and no column `mine`
And it has the row `Start a skill` with the skill call of each CLI, and 1 row for each feature of the catalog
And a feature with no value of a CLI is `not available`

### SC177 — The writing rule

Given a new project
When a person runs `loopness init` with no `ste` answer
Then `loopness.toml` has `ste = true`, and each block has the section of Simplified Technical English
And with `ste = false` in the answers file, no block has the section
And when a person sets `ste = true` again and runs `loopness update`, each block has the section again

### SC178 — The installed text is complete

Given the skills and the blocks of the binary
When the test reads them
Then each skill starts with front matter that has `name`, equal to its folder name, and `description`
And each `loopness <command>` in a skill or a block is a command of Loopness: `loopness <command> --help` exits with 0
And each skill that the block of the Architect names is a skill of the Architect
And no text has an absolute path

### SC179 — Claude Code runs the commands of the loop with no question

Given the start command of Claude Code
When Loopness makes the settings of the Architect
Then `permissions.allow` has a rule for `loopness send`, `loopness board`, `loopness capture`, `loopness reviewer`, `loopness pack show`, `loopness exec`, `loopness release status` and `loopness pr`
And it has no rule for `loopness init`, `loopness update`, `loopness pack set` or `loopness pack on`
And the settings of the service `api` have the rules for `loopness send`, `loopness capture`, `loopness gate`, `loopness review`, `loopness pack show` and `loopness exec`, and no rule for `loopness board`, `loopness broadcast`, `loopness pane open`, `loopness reviewer`, `loopness release` or `loopness pr`: only the Architect does these steps

### SC180 — A service folder that is missing for a time

Given a project with the service `api`, after `loopness init`
When the folder of `api` is missing, a person runs `loopness update`, the folder comes back, the person sets `ste = false`, and the person runs `loopness update`
Then the lock still has the entries of `api` after the first update
And after the second update, the block of `api` has no section of Simplified Technical English: Loopness replaced the block, because nobody changed it

### SC181 — A removed service keeps its CLAUDE.md

Given a project with the services `api` and `web`, after `loopness init`
When a person runs `loopness service remove web`, then `loopness update`
Then `web/CLAUDE.md` is still there, so Claude Code still reads `web/AGENTS.md`
And the lock has no entry of `web`

### SC182 — The services with files to commit

Given a project with the service `api`, a git repository, and the service `docs`, a folder with no git repository
When a person runs `loopness init`
Then the output tells the person to commit the new Loopness files of `api`
And it does not name `docs`

### SC183 — The skills of a service

Given a folder with the git repository `api`
When a person runs `loopness init`
Then `api/.claude/skills/` has the 9 skills of a service: `teamwork`, `development-workflow`, `communicate`, `discussion`, `shiploop`, `gitpush`, `gitbranchpush`, `gitpr` and `gitbranchpr`
And `api/.agents/skills/teamwork/SKILL.md` can be read through the link, so `loopness send` changes `/teamwork` into the skill call of a CLI that reads `.agents/skills` (SC135)
And `.loopness/the-architect/.claude/skills/` also has `discussion`
And `.loopness/codereview/.claude/skills/` has no `discussion`

### SC185 — local.md stays

Given a project with the service `api`, after `loopness init`, and a `local.md` of the person in `api/.claude/skills/gitpr/`
When a person runs `loopness update` and `loopness diff`
Then the `local.md` does not change, and `diff` says `No local change.`
And when the package removes a skill whose folder has a `local.md`, `update` deletes the `SKILL.md` and keeps the `local.md` and its folder

### SC187 — The language pack

Given a project with the services `api` (`language = "rust"`), `web` (`language = "javascript"`) and `tool` (`language = "kotlin"`)
When a person runs `loopness update`
Then `api/.claude/skills/language-pack/SKILL.md` has the Rust pack, and `web/.claude/skills/language-pack/SKILL.md` has the TypeScript pack
And `tool` gets no `language-pack`
And after `loopness service set api --language go` and `loopness update`, the file of `api` has the Go pack
And after `loopness service set api --language kotlin` and `loopness update`, `api` has no `language-pack`, because nobody changed the Go pack

### SC188 — The packs are complete

Given the language catalog and the packs of the binary
When the test reads them
Then each `pack` value of the catalog has a pack in `packs/`, and each pack has a language
And each pack has the front matter `name: language-pack` and a description
And each pack has a part for the checks with `lint`, `format`, `types`, `tests` and `coverage`, a part for the test name of a scenario, and a part for the tests of the change
And the folder of the skill `loopness-init` has `pack-template.md`, with the same parts

### SC189 — The end of /loopness-init

Given a project with no `.loopness/state/initialized`
When the Architect runs `loopness init --done`
Then `.loopness/state/initialized` exists, and the output says that the next session does not type `/loopness-init`
And in a folder with no project, the command fails with the exit code 2


### SC196 — The skills of codereview

Given a folder with the git repository `api`
When a person runs `loopness init`
Then the block in `.loopness/codereview/AGENTS.md` names its 2 skills: `codereview` and `communicate`
And `.loopness/codereview/.claude/skills/` has each file of the 2 skills, also `codereview/lead.md` and the part files
And `.loopness/codereview/.agents/skills/codereview/SKILL.md` can be read through the link

### SC261 — The CRAP rules in the skills (S10a)

Given the skills and the packs of the binary
When the test reads them
Then `development-workflow` says that the CRAP score of a changed function stays at or below the limit of `loopness info`, that a function with CC above the limit is not new and its CC does not grow, and that the gate runs the coverage and the CRAP check
And `lead.md` reads the `crap` line of the gate, and `part-tests.md` has the no-growth rule, a written cause for each `n/a` row, and a mutant in the function with the highest CRAP
And each pack and `pack-template.md` give the `coverage_report` of their `coverage` command
And `loopness-init` sets `--coverage-report`


### SC466 — The ship loop in the skills

Given the skills and the blocks of the binary
When the test reads them
Then the Architect and a service each have the skill `shiploop`
And the `shiploop` skill of the Architect has the values of the ship loop: `/shiploop`, the exit code 7, `loopness pr status`, `loopness pr merge`, `PUSHED <service> — <URL of the pull request>` and the 4 lines of the board
And `delegate` has the exit code 7, the status `pr` and the 4 lines of the board
And the `shiploop` skill of a service has `gh auth status`, `PUSHED <service> — <URL of the pull request>` and its 6 git write commands, and it does not merge
And before the commit, the service skill reads `git status --short --untracked-files=all`: for a file that is not part of the work of the task, or that looks like a secret, it makes no commit, and it reports `BLOCKED` with the file names
And no skill and no block has `$shiploop`: `loopness send` makes the skill call of the CLI of the recipient

### SC629 — The form of a `loopness` command in the blocks

Given a project after `loopness init` or `loopness update`
When an agent reads the block of the Architect, of `codereview` or of a service
Then the block tells the agent to run a `loopness` command alone in its call: no pipe, no redirect, no `cd`, no variable before it or in it, and no loop
And the block says that a pipe, a redirect or a variable inside the single quotes of `loopness exec sh -c '...'` is correct
And the row "A command outside the sandbox" tells Antigravity CLI to set `BypassSandbox: true` for each `loopness` command
And the same row says for Grok Build and Mistral Vibe that it is not necessary: they have no sandbox by default
