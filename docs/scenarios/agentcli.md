# Scenarios: the AI agent CLIs

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/agentcli.rs`. The tests with tmux run on Linux and macOS.

- `docs/cli-checks.md` has the facts of each CLI, with its version and the date of the check.
- `tests/fixtures/hooks/<cli>.jsonl` has the hook events of each CLI from the checks, each with the action that Loopness takes.
- `tests/fixtures/screens/<cli>/<state>.txt` has the screens of each CLI from the checks.
- The runtime of an agent is its CLI, its model and its effort.
- A hook action changes the pane options of the pane of the agent:
  - `prompt`: `@loopness-state` is `busy`, `@loopness-prompts` gets 1 more, and `@loopness-waiting` goes.
  - `busy` or `idle`: `@loopness-state` gets that value, and `@loopness-waiting` goes. `idle` also sets `@loopness-idle-since` to the time now, in seconds since 1970 (SC593).
  - `wait`: `@loopness-waiting` is `1`.
  - `clear`: `@loopness-waiting` goes.
  - `none`: no change.

## Scenarios

### SC79 — The start command

Given an agent `api` in the folder `/work/shop/api`, with each CLI in turn, a model and an effort
When Loopness makes the start command of the agent
Then the program, the arguments and the environment are the verified start command of that CLI
And the environment has `LOOPNESS_CLI` with the key of the CLI and `LOOPNESS_AGENT` with `api`
And with the session name `reviewer`, the start command of Claude Code has `-n reviewer`

### SC80 — The runtime of an agent

Given a config with `[agents] cli = "claude"`, `model = "claude-opus-5-5"` and `effort = "high"`
And the service `api` with `cli = "codex"`, the service `web` with `effort = "low"`, and `[agents.architect]` with `model = "claude-fable-5-2"`
When Loopness gets the runtime of each agent
Then `api` has Codex with the default model and effort of Codex, not the Claude model of `[agents]`
And `web` has Claude Code, `claude-opus-5-5` and `low`
And `architect` has Claude Code, `claude-fable-5-2` and `high`
And `codereview` has Claude Code, `claude-opus-5-5` and `high`

### SC81 — A model or an effort that is not valid

Given a config with the service `web` with `cli = "vibe"`, `model = "mistral-medium-latest"` and `effort = "low"`
When Loopness reads the config
Then the read fails, and the error names the key and the efforts of that model (`none`, `high`)
And a model that is not in the catalog also gives an error that names the key
And with no model cache, a config that gives the Codex agent `api` the model `gpt-5.6-terra` makes `loopness info` fail. Codex retires this model
And the error says that `gpt-5.6-terra` is not a model of codex. It names the models `gpt-6-luna` and `gpt-5.6-luna`, and the local CLI catalog

### SC82 — The action of each hook event

Given the hook events of each CLI in `tests/fixtures/hooks/`
When Loopness gets the action of each event
Then the action is the action of the fixture

### SC83 — The hook in a pane

Given a pane of a private tmux server with `LOOPNESS_CLI=claude`
When Claude Code sends `UserPromptSubmit`, then `PermissionRequest`, then `Stop` to `loopness hook claude`
Then after the first event, `@loopness-state` is `busy` and `@loopness-prompts` is `1`
And after the second event, `@loopness-waiting` is `1`
And after the third event, `@loopness-state` is `idle`, `@loopness-waiting` has no value, and `@loopness-idle-since` is the time of the event

### SC84 — A hook for a different CLI, or outside a pane

The hooks of 1 CLI can run in a pane of a different CLI. For example, Grok Build can read the hooks of Claude Code.

Given a pane with `LOOPNESS_CLI=grok`
When `loopness hook claude` gets `UserPromptSubmit`
Then the pane options do not change, the output is empty, and the exit code is 0
And with no `LOOPNESS_CLI` and no tmux, the result is the same

### SC85 — Hook input that is not JSON

Given a pane with `LOOPNESS_CLI=claude`
When `loopness hook claude` gets the input `not json`
Then the pane options do not change, the output is empty, and the exit code is 0

### SC86 — The status line

Given a pane with `LOOPNESS_CLI=claude`
When Claude Code sends its status line input with `model.id = "claude-opus-5-5"` and `effort.level = "high"` to `loopness statusline claude`
Then `@loopness-model` is `Opus 5.5 / high`
And the output is empty, and the exit code is 0

### SC87 — The model label

Given the model IDs `claude-opus-5-5`, `claude-opus-5-6`, `claude-sonnet-5-6`, `mistral-5-0-flash`, `mistral-5-0-nano`, `gemini-helium`, `claude-sonnet-5-5[1m]`, `gpt-6-luna`, `claude-haiku-5-5-20271001` and the display name `Gemini 4 Hydrogen (Low)`
When Loopness makes the label of each
Then the labels are `Opus 5.5`, `Opus 5.6`, `Sonnet 5.6`, `Mistral Flash 5.0`, `Mistral Nano 5.0`, `Gemini Helium`, `Sonnet 5.5 [1m]`, `Gpt Luna 6`, `Haiku 5.5` and `Gemini 4 Hydrogen (Low)`
And with the effort `high`, the label of `claude-opus-5-5` is `Opus 5.5 / high`

### SC88 — The screen of a pane

Given the captured screens of each CLI in `tests/fixtures/screens/`
When Loopness reads each screen
Then an idle screen has an empty input line and is not busy
And a screen with typed text has a full input line
And a busy screen is busy
And an approval dialog, a trust question, a hook review and an update dialog are dialogs
And a trust question asks for the trust
And an idle screen, a screen with typed text and a busy screen are not dialogs, and only a trust question asks for the trust

### SC89 — The hook file of a CLI

Grok Build, Mistral Vibe and Antigravity CLI read their hooks from a file in the folder. Claude Code and Codex get them in the start command.

Given service folders in a git repository, with a hook of the person in `.vibe/hooks.toml` and an entry of the person in `.agents/hooks.json`, and a second Mistral Vibe folder with no hook file
When `loopness update` runs for agents with Grok Build, Mistral Vibe and Antigravity CLI
Then each folder has the hook file of its CLI with the Loopness hooks, and the hooks of the person stay
And `.git/info/exclude` of the repository has the path of each hook file
And a second `loopness update` changes nothing

### SC90 — `loopness model`

Given a project with the service `api`
When a person runs `loopness model api`
Then the output shows the CLI, the model and the effort of `api`, and where each value comes from
And `loopness model api --cli codex --model gpt-6-luna --effort medium` writes these values into the table of `api`
And `loopness model api --effort ultra` gives an error that names the efforts of the model, and the config does not change
And `loopness model api --cli codex --effort low` keeps the own model of `api`, because its CLI does not change
And with `architect = { model = "claude-fable-5-2" }` in 1 line in `[agents]`, `loopness model architect --effort low` gives an error, and the config does not change

### SC92 — The trust of the folder

Given an agent in the folder `/work/shop/api`
When Loopness makes the start command for Codex, Grok Build, Mistral Vibe and Antigravity CLI
Then the command trusts the folder: `-c projects={"/work/shop/api"={trust_level="trusted"}}`, `--trust`, `--trust`, and `trustedWorkspaces` in `--settings`
And for the folder `/work/it's "a" b\c`, the TOML of the Codex trust is valid and has that folder as its key
And the start command of Claude Code has no trust part: a person trusts a folder 1 time, and its subfolders get no trust question

## The sandbox of Codex (S11b)

Codex runs each command in its sandbox. The sandbox blocks the socket of the tmux server and of Docker, and each write outside the agent folder. In the loop of S11b, each `loopness send` and `loopness gate` of a Codex reviewer failed or asked the person. Codex 0.172.0 reads the `.rules` files in `.codex/rules/` of a trusted folder. It runs a command with a rule `allow` with no question and outside the sandbox. `--add-dir` makes a folder writable (`docs/cli-checks.md`).

### SC276 — The rules file of Codex

Given a project with the Architect and `api` on Codex, and `api` in a git repository
When `loopness update` runs
Then the folder of the Architect and the folder of `api` have the file `.codex/rules/loopness.rules`, with 1 `prefix_rule` with `decision = "allow"` for each command of the loop
And the commands are the lists of `[commands]` of the catalog, also `loopness exec`, and only the file of the Architect has the commands of the Architect
And `.git/info/exclude` of the repository of `api` has the path of the file
And a second `loopness update` changes nothing

### SC277 — The task folder and the update check of Codex

Given the agent `api` on Codex in the project `/work/shop`
When Loopness makes the start command
Then the command has `--add-dir /work/shop/.loopness/the-architect/tasks`: the agent writes the `.communication.md` of a task bundle with no question
And the command has `-c check_for_update_on_startup=false`: Codex shows no update question at its start

### SC288 — A suggestion in the empty input line of Claude Code

In the test round of S12b, Claude Code 2.1.346 on a new account showed a suggestion in dim text (SGR 2) in its empty input line. At the start, the suggestion was for example `Try "fix typecheck errors"`. After a reply, it was the next message, for example `check billing progress`. Loopness read it as the text of a person. So `send` typed nothing (exit 4), and the first run could not type `/loopness-init`. The words of a suggestion change, so Loopness reads the attribute of the text (`capture-pane -e`): `dim_suggestions = true` in `[clis.screen]`.

Given the screen of Claude Code with its attributes, with `❯ check billing progress` in dim text in its input line (`tests/fixtures/screens-extra/claude-suggestion.txt`)
When Loopness reads the input line
Then the input line is empty
And the line `❯ Try "fix typecheck errors"` in dim text is empty too
And the line `❯ check billing progress` in normal text has text, and a typed `che` before a dim `ck billing progress` has text
And a color code such as `38;5;244`, `38;2;1;2;3` or `38:2::1:2:2`, and the double underline `4:2` of tmux 3.7c, do not make text dim
And for a CLI with no `dim_suggestions`, the dim line has text

### SC612 — Dots in the empty input line of Codex

With some models, for example `gpt-6.3-astra`, Codex 0.179.0 draws an animation of Braille dots in its empty input line for about 16 seconds. Loopness read the dots as the text of a person. So the first message of a new pane got the exit code 4. The 8 characters are data: `decoration` in `[clis.screen]`.

Given 2 screens of Codex with dots, with their attributes (`tests/fixtures/screens-extra/codex-dots.txt` and `codex-dots-2.txt`)
When Loopness reads the input line
Then the input line is empty
And the screen with no dots (`codex-no-dots.txt`) is empty too

### SC613 — Dots and a text

Given the input line `› hello   ⠈  ⠂` of Codex
When Loopness reads the input line
Then the input line has text
And a line with only dots and no placeholder has text too
And for a CLI with no `decoration`, a line with dots has text

### SC344 — The edges of the labels, the screen and the hook events

Given the labels, the screen parser and the hook events at their limits
When Loopness reads them
Then the label of the model `gpt-luna` is `Gpt Luna`, of `claude` is `claude`, and of `claude-5-5` is `5.5`
And the label of a pane with no effort is only the label of the model
And a link (OSC) that ends with BEL or with `ESC \` gives no text
And a sequence that the screen cuts, a sequence that is not a color, and an escape of an other kind give no text
And in `ESC[38;1;2m`, the `2` makes the text dim: a `38` with no `5` or `2` after it is not a color
And a dim text keeps its columns as spaces
And a hook event that is not an object, or that has no event name, gives no change
And a `tool_name` that is not a text gives Busy
And Busy sets the state `busy` and removes the waiting mark, Clear removes the waiting mark, and no action changes nothing
And the hook file of Claude Code gives an error: Claude Code gets its hooks in its start command
And a Mistral Vibe file whose `hooks` is not a list of tables gives an error with the cause
And an Antigravity CLI file that is not a JSON object gives an error with the cause
And a CLI with settings and no status line gets no `statusLine` in its start command

### SC345 — The edges of the hook files

Given a project with services for Grok, Mistral Vibe and Antigravity CLI
When a person runs `loopness update`
Then a work with no worktree folder gets no hook file
And an exclude file of git with no newline at its end gets a newline before the new lines
And with no git on the PATH, the hook files come, and the exclude file of git gets no line
And a hook file of Mistral Vibe that is not valid gives `cannot add the loopness hooks to`
And `cannot make the folder` comes when Loopness cannot make the folder of a hook file
And it comes too for the folder of the rules file of Codex, and for the folder of the exclude file

### SC346 — The edges of the status line

Given a pane of Claude Code with a label
When `loopness statusline claude` gets an input that is not JSON, or JSON with no model
Then the label of the pane does not change
And in the pane of an other CLI, an input with a model does not change the label

### SC347 — The model of an agent that does not exist

Given a project with the agents `architect`, `codereview` and its parts, and the services `g`, `v`, `a` and `w`
When a person runs `loopness model nothing`
Then the command fails, and its error names `nothing` and lists the agents, the parts of `codereview` included

### SC366 — A hook event with no change

Given the variables of a pane of Claude Code, and a tmux that logs its calls
When `loopness hook claude` gets an event that changes nothing
Then Loopness runs no tmux command
And an event with a change runs `tmux set-option`

## The commands with no question

An agent runs `loopness` commands all the time: it reads the facts, sends messages and runs the checks. `[commands]` of `clis.toml` has the 3 lists of the commands 1 time for all CLIs: `allow` (each agent), `allow_architect` (the Architect only) and `ask` (the CLI asks the person). Each CLI gives only the form of its rules. The maintainer decided on 2026-12-29 that `loopness exec` runs with no question too (decision D23).

### SC623 — The same commands on each CLI

Given a project with the Architect, `codereview` and the service `api`, each of them on each of the 5 CLIs
When Loopness makes the start command and the files of the agent
Then each agent has a rule for each command of `allow`, also for `loopness exec`
And only the Architect has the rules for the commands of `allow_architect`
And no agent has a rule for a command of `ask`
And the same applies to the start command of a resume, of a reviewer and of a review part

### SC624 — The rules of Grok Build

In Grok Build 1.0.122, `Bash(x *)` does not cover `x` with no argument, and `Bash(x)` is a prefix with no word border. So each command has 2 rules, for example `Bash(loopness info *)` and `Bash(loopness inf[o])`.

Given the start command of Grok Build for `api`
When the rules match a command in the way of Grok Build
Then `loopness info`, `loopness pane list`, `loopness review status r1` and `loopness exec sh -c 'ls'` are covered
And `loopness reviewer list`, `loopness projects` and `loopness information` are not covered

### SC625 — The config files of Grok Build and Mistral Vibe

Mistral Vibe 3.2.7 reads the nearest `.vibe/config.toml` only. A new file in the folder of an agent hides the file of the person.

Given `api` on Mistral Vibe and `web` on Grok Build, and in the project root a `.vibe/config.toml` and a `.grok/config.toml` of the person
When `loopness init`, `loopness update` and `loopness pane open` run
Then Loopness changes neither file, and it makes no `.vibe/config.toml` and no `.grok/config.toml` in the folders of the agents
And the pane of `api` has its rules in `VIBE_TOOLS__BASH__ALLOWLIST_EXTRA`, and the CLI of `web` has its rules in `--allow` arguments

### SC626 — The rules of the person in Antigravity CLI

`--settings` can replace a key of `settings.json`. So Loopness gives the rules of the person too.

Given a home folder whose `.gemini/antigravity-cli/settings.json` has `permissions` with `allow = ["command(git fetch)"]`, `ask = ["command(git push)"]` and `deny = ["command(rm)"]`
When Loopness makes the start command of `api` on Antigravity CLI
Then `permissions` of `--settings` has the 3 rules of the person in their lists, and the rules of Loopness in `allow`
And the rules of the person come first, and no rule is in a list 2 times
And the text of a rule does not change, also with quotes, spaces or the name of a template part, for example `<roots-toml>`
And the command that resumes a CLI session of `api` has the same `permissions`
And in tmux, a pane, its resume, a reviewer and a part of a review get the rules of the person
And the file of the person does not change
And with no file, with no `permissions` in it, or with a file that is not valid JSON, `permissions` has only the rules of Loopness
