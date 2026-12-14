# Scenarios: the AI agent CLIs

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/agentcli.rs`. The tests with tmux run on Linux and macOS.

- `docs/cli-checks.md` has the facts of each CLI, with its version and the date of the check.
- `tests/fixtures/hooks/<cli>.jsonl` has the hook events of each CLI from the checks, each with the action that loopness takes.
- `tests/fixtures/screens/<cli>/<state>.txt` has the screens of each CLI from the checks.
- The runtime of an agent is its CLI, its model and its effort.
- A hook action changes the pane options of the pane of the agent:
  - `prompt`: `@loopness-state` is `busy`, `@loopness-prompts` gets 1 more, and `@loopness-waiting` goes.
  - `busy` or `idle`: `@loopness-state` gets that value, and `@loopness-waiting` goes.
  - `wait`: `@loopness-waiting` is `1`.
  - `clear`: `@loopness-waiting` goes.
  - `none`: no change.

## Scenarios

### SC79 — The start command

Given an agent `api` in the folder `/work/shop/api`, with each CLI in turn, a model and an effort
When loopness makes the start command of the agent
Then the program, the arguments and the environment are the verified start command of that CLI
And the environment has `LOOPNESS_CLI` with the key of the CLI and `LOOPNESS_AGENT` with `api`
And with the session name `reviewer`, the start command of Claude Code has `-n reviewer`

### SC80 — The runtime of an agent

Given a config with `[agents] cli = "claude"`, `model = "claude-opus-5-5"` and `effort = "high"`
And the service `api` with `cli = "codex"`, the service `web` with `effort = "low"`, and `[agents.architect]` with `model = "claude-fable-5-2"`
When loopness gets the runtime of each agent
Then `api` has Codex with the default model and effort of Codex, not the Claude model of `[agents]`
And `web` has Claude Code, `claude-opus-5-5` and `low`
And `architect` has Claude Code, `claude-fable-5-2` and `high`
And `codereview` has Claude Code, `claude-opus-5-5` and `high`

### SC81 — A model or an effort that is not valid

Given a config with the service `web` with `cli = "vibe"`, `model = "mistral-medium-latest"` and `effort = "low"`
When loopness reads the config
Then the read fails, and the error names the key and the efforts of that model (`none`, `high`)
And a model that is not in the catalog also gives an error that names the key

### SC82 — The action of each hook event

Given the hook events of each CLI in `tests/fixtures/hooks/`
When loopness gets the action of each event
Then the action is the action of the fixture

### SC83 — The hook in a pane

Given a pane of a private tmux server with `LOOPNESS_CLI=claude`
When Claude Code sends `UserPromptSubmit`, then `PermissionRequest`, then `Stop` to `loopness hook claude`
Then after the first event, `@loopness-state` is `busy` and `@loopness-prompts` is `1`
And after the second event, `@loopness-waiting` is `1`
And after the third event, `@loopness-state` is `idle` and `@loopness-waiting` has no value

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

Given the model IDs `claude-opus-5-5`, `claude-sonnet-5-5[1m]`, `gpt-6-luna`, `claude-haiku-5-5-20271001` and the display name `Gemini 4 Hydrogen (Low)`
When loopness makes the label of each
Then the labels are `Opus 5.5`, `Sonnet 5.5 [1m]`, `Gpt Luna 6`, `Haiku 5.5` and `Gemini 4 Hydrogen (Low)`
And with the effort `high`, the label of `claude-opus-5-5` is `Opus 5.5 / high`

### SC88 — The screen of a pane

Given the captured screens of each CLI in `tests/fixtures/screens/`
When loopness reads each screen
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
Then each folder has the hook file of its CLI with the loopness hooks, and the hooks of the person stay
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
When loopness makes the start command for Codex, Grok Build, Mistral Vibe and Antigravity CLI
Then the command trusts the folder: `-c projects={"/work/shop/api"={trust_level="trusted"}}`, `--trust`, `--trust`, and `trustedWorkspaces` in `--settings`
And for the folder `/work/it's "a" b\c`, the TOML of the Codex trust is valid and has that folder as its key
And the start command of Claude Code has no trust part: a person trusts a folder 1 time, and its subfolders get no trust question

## The sandbox of Codex (S11b)

Codex runs each command in its sandbox. The sandbox blocks the socket of the tmux server and of Docker, and each write outside the agent folder. In the loop of S11b, each `loopness send` and `loopness gate` of a Codex reviewer failed or asked the person. Codex 0.172.0 reads the `.rules` files in `.codex/rules/` of a trusted folder. It runs a command with a rule `allow` with no question and outside the sandbox. `--add-dir` makes a folder writable (`docs/cli-checks.md`).

### SC276 — The rules file of Codex

Given a project with the Architect and `api` on Codex, and `api` in a git repository
When `loopness update` runs
Then the folder of the Architect and the folder of `api` have the file `.codex/rules/loopness.rules`, with 1 `prefix_rule` with `decision = "allow"` for each command of the loop
And the commands are the commands that Claude Code runs with no question, and only the file of the Architect has the commands of the Architect
And `.git/info/exclude` of the repository of `api` has the path of the file
And a second `loopness update` changes nothing

### SC277 — The task folder and the update check of Codex

Given the agent `api` on Codex in the project `/work/shop`
When loopness makes the start command
Then the command has `--add-dir /work/shop/.loopness/the-architect/tasks`: the agent writes the `.communication.md` of a task bundle with no question
And the command has `-c check_for_update_on_startup=false`: Codex shows no update question at its start

### SC288 — A suggestion in the empty input line of Claude Code

In the test round of S12b, Claude Code 2.1.346 on a new account showed a suggestion in dim text (SGR 2) in its empty input line. At the start, the suggestion was for example `Try "fix typecheck errors"`. After a reply, it was the next message, for example `check billing progress`. loopness read it as the text of a person. So `send` typed nothing (exit 4), and the first run could not type `/loopness-init`. The words of a suggestion change, so loopness reads the attribute of the text (`capture-pane -e`): `dim_suggestions = true` in `[clis.screen]`.

Given the screen of Claude Code with its attributes, with `❯ check billing progress` in dim text in its input line (`tests/fixtures/screens-extra/claude-suggestion.txt`)
When loopness reads the input line
Then the input line is empty
And the line `❯ Try "fix typecheck errors"` in dim text is empty too
And the line `❯ check billing progress` in normal text has text, and a typed `che` before a dim `ck billing progress` has text
And a color code such as `38;5;244`, `38;2;1;2;3` or `38:2::1:2:2`, and the double underline `4:2` of tmux 3.7c, do not make text dim
And for a CLI with no `dim_suggestions`, the dim line has text
