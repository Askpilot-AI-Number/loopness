# Scenarios: `loopness update` and `loopness diff`

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/update.rs`. They run on Linux and macOS.

`loopness update` installs the managed files of the installed Loopness into the project, with the lock rules of `docs/scenarios/assets.md`. These scenarios use the managed file `.loopness/.gitignore`. `docs/scenarios/instructions.md` has the instruction files and the skills. `loopness diff` shows the difference between a changed file and its managed version.

## Scenarios

### SC60 — update adds a missing file

Given a project, and a person deleted `.loopness/.gitignore`
When a person runs `loopness update`
Then `.loopness/.gitignore` has the managed text again
And the output has the line `add .loopness/.gitignore`

### SC61 — update and a changed file

Given a project, and a person changed `.loopness/.gitignore`
When a person runs `loopness update` with no terminal
Then the file keeps the text of the person
And when a person runs `loopness update --on-conflict replace`, the file has the managed text

### SC62 — A dry run of update

Given a project, and a person deleted `.loopness/.gitignore`
When a person runs `loopness update --dry-run`
Then the output has the line `add .loopness/.gitignore`
And the file is still missing

### SC63 — diff

Given a project, and a person added the line `build/` to `.loopness/.gitignore`
When a person runs `loopness diff`
Then the output is a unified diff of `.loopness/.gitignore` with the line `-build/`
And when nobody changed a managed file, the output is `No local change.`

### SC71 — update in a terminal

Given a project, and a person added the line `build/` to `.loopness/.gitignore`
When a person runs `loopness update` in a terminal, and selects `Show the difference` in the question
Then the screen shows the line `-build/` of the difference, and then the same question again below it
And with `Keep your change` or with Ctrl-C, the file keeps the text of the person

### SC64 — A command outside a project

Given a folder with no project in it or in a parent folder
When a person runs `loopness update`
Then the error output starts with `loopness: no project`
And the exit code is 2

### SC352 — The edges of the managed files

Given a project with no lock file
And a `CLAUDE.md` of the person in the Architect folder, with no `AGENTS.md`, and the folder is read-only
When a person runs `loopness update`
Then the plan adopts each managed file that is equal, for example `.loopness/.gitignore` and `.loopness/codereview/AGENTS.md`
And the update fails with `cannot rename .loopness/the-architect/CLAUDE.md to .loopness/the-architect/AGENTS.md`
And after the folder can change, `AGENTS.md` starts with the text of the person
And a link of the skills in a read-only folder gives `cannot make the link`
And the answer `2` to the question of a changed file replaces the file with the managed version

### SC369 — Update with the decision keep

Given a project with a managed file that a person changed
When the person runs `loopness update --on-conflict keep` in a terminal
Then update asks no question
And the file keeps the text of the person
