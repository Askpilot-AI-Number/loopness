# Scenarios: the AI agent CLIs

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/agentcli.rs`. SC653 to SC664 are in `tests/approval.rs`, and the reader of a command has its tests in `tests/shell.rs`. The tests with tmux run on Linux and macOS.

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
And after them, the file has the tools of SC666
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

## The answer to a question of Codex

Codex 0.179.0 uses an `allow` rule only when it can read each word of a command as plain text. An agent writes an apostrophe in a quoted script as `'\''`, and Codex cannot read that. So it shows its dialog for a `loopness` command with a rule, the agent waits, and the loop stops. Before the dialog, Codex runs the hook of the event `PermissionRequest`, and the hook can answer. `[clis.approval]` of the catalog has the facts of Codex.

The words:

- **The answer** is this text on stdout, and nothing else: `{"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow"}}}`.
- **No answer** is an empty stdout. Codex then shows its dialog.
- **The rules file** is `.codex/rules/loopness.rules` of the agent folder.
- **The tools** are `git`, `gh`, `docker`, `tmux` and `ps`.
- **The `ask` forms** are `docker volume rm`, `docker volume prune`, `docker system prune`, `docker compose down`, `gh repo delete`, `tmux kill-session` and `tmux kill-server`.

The rules:

- The hook answers only when each command has an `allow` rule and none has a `prompt` rule.
- The hook gives no answer to a form that it cannot read with certainty. It never answers `deny`. A wrong `allow` is worse than a question.
- A rule of the person wins.

The reader (`src/agentcli/shell.rs`) accepts these forms. Each other form gives no answer:

- **Commands** with `&&`, `||`, `;`, `|` or a new line between them. 1 new line after `&&`, `||` or `|` is permitted, and a `;` or a new line at the end too. An empty command, an empty line between 2 commands (also after `&&`, `||` or `|`), and an operator at the start or at the end give no answer.
- **Unquoted characters:** ASCII letters, digits and `_ - . / : , @ % + =`. Spaces and tabs separate words. A word gives no answer when it starts with an unquoted `=`, also after an empty text: zsh reads `''=git` as the path of `git`.
- **The first word** of a command has only unquoted characters, and no `=`.
- **Single quotes:** each character up to the next `'` is text.
- **Double quotes:** `\$`, `` \` ``, `\"` and `\\` give the second character. `\` and a new line give nothing. `\` before a different character stays. A `$` that does not start `$(`, and a backtick, give no answer.
- **`\` outside quotes:** the next character is text. `\` and a new line give nothing.
- **A heredoc:** `<<'WORD'` or `<<"WORD"` after a command, where WORD has letters, digits and `_`. 1 heredoc for each line. Its text starts on the next line and ends with a line that is exactly WORD. A quoted new line after `<<'WORD'` on the same line gives no answer. `2<<'WORD'` gives no answer too: the shells read the `2` as the number of the input.
- **`"$( … )"`** in double quotes only, 1 level deep, with the same forms. Its commands need the rules too. A text of only `cat` and 1 heredoc needs no `allow` rule, but a rule that asks before `cat` counts, because the shell runs `cat`.
- **A heredoc in `"$( … )"`:** bash 3.2 (`sh` and `bash` of macOS) looks for the `)` in the text of the heredoc too. With the text `a ) "; curl x; "`, it runs `curl x`. So the text gives no answer when bash 3.2 can find a different end: for example with a `)` that has no `(`, a `"` with no pair, or `$(`. Pairs of parentheses, quotes and backticks are correct. 1 apostrophe with no pair is correct when no other apostrophe comes after it: bash 3.2 gives a syntax error and runs nothing.
- A NUL character gives no answer, and outside quotes each control character other than a tab and a new line.

### SC653 — An apostrophe in a script

Given an agent pane on Codex, and a rules file with the rule for `loopness exec`
When the event `PermissionRequest` comes with `tool_name` = `Bash` and the command `loopness exec sh -c '…'\''…'\''…'`, with 3 lines in the script
Then stdout has the answer, and the exit code is 0
And the reader gives the words of each accepted form

### SC654 — A different form around it

Given the pane and the command of SC653
When the text also has 1 of these outside the quotes: `; rm -rf x`, `$(curl x)`, a backtick, `> file`, `$X`, `& `, a glob, a comment, `X=1` before the command, or a `for` loop
Then there is no answer, and the exit code is 0
And the pane has `@loopness-waiting`
And each form that the reader does not accept gives no command
And `sh`, `bash` and `zsh` read each accepted form with the same words, and they run no other program

### SC655 — A message in a heredoc

Given a rules file with the rules for `git` and `gh`
When the command is `git commit -m "$(cat <<'EOF'`, some lines with `'`, `"`, `$X` and a backtick, `EOF`, `)"`
Then stdout has the answer
And `gh pr create --head "$(git branch --show-current)" --title "x"` gets the answer too
And with `$(curl x)` in the place of `$(cat …)` or of `$(git branch --show-current)`, there is no answer
And with `$(cat file)`, there is no answer
And a text that bash 3.2 can read in a different way gives no answer
And with a `prompt` or a `forbidden` rule of the person for `cat`, or a `prompt` rule for `cat` in the rules file, there is no answer

### SC656 — The `ask` forms

Given the rules file that `loopness update` writes
When the command is 1 of the 7 `ask` forms: alone, after `git status && `, in `"$( … )"`, or with `'a'\''b'` as its last argument
Then there is no answer

### SC657 — An unknown word

For the shell, `docker "$(printf volume)" rm x` is `docker volume rm x`. So a word with `$( … )` is no word of an `allow` rule, and it is each word of a `prompt` rule.

Given the rules file that `loopness update` writes
When the command is `docker "$(git branch --show-current)" rm x`
Then there is no answer
And `git log "$(git branch --show-current)"` gets the answer: no `prompt` rule starts with `git`

### SC658 — The Architect and a service

Given the Architect and the service `api` on Codex, each with its own rules file
When the command is `loopness board add api 'it'\''s'`
Then the hook answers in the pane of the Architect
And there is no answer in the pane of `api`

### SC659 — An other folder

The `cwd` of the input is the folder of the tool call. The agent selects it. So the agent folder is `#{pane_start_path}` of the pane.

Given `cwd` of the input, and the folder of the hook process, are a folder with its own `.codex/rules/loopness.rules` that permits `curl`
When the command is `curl x`
Then there is no answer: only the file of the agent folder counts
And when the rules file, or a folder in `.codex/rules` of the agent folder, is a link, there is no answer: it can be the file of a different agent
And when the start path of the pane is not absolute, there is no answer

### SC660 — A rule of the person

Codex reads the `*.rules` files of each config folder. An answer `allow` wins over a `prompt` rule there. So Loopness looks at these files too: `$CODEX_HOME/rules` (else `~/.codex/rules`), `/etc/codex/rules`, and `.codex/rules` of the agent folder and of each folder above it. A file stops the answer when it has the text `prompt` or `forbidden`, and also the program of 1 of the commands in quotes.

Given `prefix_rule(pattern = ["git", "push"], decision = "prompt")` in `~/.codex/rules/default.rules`
When the command is `git push origin 'a'\''b'`
Then there is no answer
And the command of SC653 still gets the answer
And the same applies to a file with `forbidden`, to `$CODEX_HOME/rules`, and to a different file in `.codex/rules` of the agent folder or of a folder above it
And a file of the person that has only `allow` rules changes nothing: it gives no `allow` to the hook, and it stops no answer
And a rules file that Loopness cannot read gives no answer
And when the start path of the pane is a link, the folders above the link and above the real folder both count
And a `$CODEX_HOME` that is not absolute gives no answer
And the rules file of Loopness in a folder above stops no answer: a service can be the root of the project, and the folder of the Architect is in it

### SC661 — A network question

Codex sends a network question with `tool_name` = `Bash`, the command, and the description `network-access <target>`. That question is about a host, not about the command.

Given the command of SC653, and `tool_input.description` = `network-access https://example.com:443`
When the event comes
Then there is no answer
And a different `tool_name`, for example `apply_patch` or `write_stdin`, gets no answer too
And an input that has the text of a path as 1 key, for example `"tool_input.command"`, gets no answer: it has 2 meanings
And a description that is not a text gets no answer

### SC662 — No waiting mark

Given the pane of SC653 with the state `busy`
When the hook answers
Then the pane has no `@loopness-waiting`, its state is `busy`, and it has the ID of the CLI session

### SC663 — An input that is not usable

Given 1 of these: an input that is not JSON, no command in the input, no rules file, a rules file of Loopness or of the person that is not a regular file (for example a named pipe), a rules file with a line that is not a comment and not a rule in the form of Loopness, no agent pane, no home folder, or an error of tmux
When `loopness hook codex` runs
Then there is no output, and the exit code is 0
And the hook ends: it does not read a named pipe

### SC664 — The other events and the other CLIs

Antigravity CLI stops a tool when a hook prints `{}`. Codex keeps a hash of each trusted hook: with a different text of the hook command, it asks each person for a review again.

Given each recorded hook input of `tests/fixtures/hooks/`
When `loopness hook <cli>` runs with it
Then stdout is empty, except for the event of SC653
And the text of `-c hooks=…` in the start command of Codex is the same as in version 0.8.1

### SC665 — A long command

Given commands of 250,000 characters, for example 1 long quoted word, many short commands with `;`, only `'`, only `\`, and only `"$(`
When the reader reads each of them
Then the time is less than 1 second for each one, and no stack overflow occurs

## The rules for the tools

`[tools]` of `clis.toml` has the lists 1 time for all CLIs. A CLI with a rule that asks gets the wide form (`tools = "wide"`): 1 `allow` rule for each tool, and 1 rule that asks for each `ask` form. A CLI with no such rule gets only named subcommands (`tools = "named"`).

### SC666 — The tools on each CLI

Given the Architect, `codereview` and `api`, each of them on each of the 5 CLIs
When `loopness update` runs, and Loopness makes the start command, also for a resume, a reviewer and a review part
Then Claude Code and Antigravity CLI have an `allow` rule for each of the 5 tools, and an `ask` rule for each of the 7 `ask` forms, in `--settings`
And the rules file of Codex has a line with `decision = "allow"` for each tool, and a line with `decision = "prompt"` for each `ask` form
And Grok Build has `git`, `ps` and the named subcommands of `docker`, `gh` and `tmux`
And Mistral Vibe has `git`, `ps` and the named subcommands of `docker` and `gh`, and no entry for `tmux`
And no CLI has a rule for `npm`, `curl` or `python3`
And no CLI has an explicit `ask` rule for a `loopness` command

### SC667 — No entry covers an `ask` form

Given the rules of Grok Build and of Mistral Vibe
When each `ask` form, alone and with the argument `x`, matches the rules in the way of the CLI
Then no rule covers it
And `docker ps`, `docker compose up -d`, `gh pr view 1`, `git push` and `ps -ax` are covered

### SC668 — The rules of the person stay

Given a home folder whose `.gemini/antigravity-cli/settings.json` has `ask = ["command(git push)"]` and `deny = ["command(docker)"]`
When Loopness makes the start command of `api` on Antigravity CLI
Then the lists `ask` and `deny` of `--settings` have these rules, and `ask` has the 7 `ask` forms after them, with no rule 2 times
And a CLI with own `allow` lists in a local catalog has exactly its own rules: no rule for a tool, and no `ask` form (`tests/catalog.rs`)
And a local catalog of version 0.8.1 gives no error. A local `[clis.rules]` with no `ask_line` and no own list gets no tool: its file cannot ask before an `ask` form
