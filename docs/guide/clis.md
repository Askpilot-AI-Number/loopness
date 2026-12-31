# The AI agent CLIs

[← README](../../README.md)

Loopness works with 5 AI agent CLIs. Each agent can use a different CLI, model and effort level.

| CLI | Vendor | Program |
|---|---|---|
| Claude Code | Anthropic | `claude` |
| Codex | OpenAI | `codex` |
| Grok Build | xAI | `grok` |
| Mistral Vibe | Mistral AI | `vibe` |
| Antigravity CLI | Google | `agy` |

You need your own account for each CLI that you use. [docs/cli-checks.md](../cli-checks.md) has each fact about each CLI, with its version and the date of the check.

## Select a CLI, a model and an effort level

- Each agent can use a different CLI. For example, the Architect can run 1 CLI, and each reviewer a different one.
- A click on the blue cell of an agent in the board opens a popup. You select the CLI, then the model and the effort level. `loopness model AGENT` does the same in a terminal.
- Each CLI has its own flags for the model and the effort level. Loopness knows them, so you only select the values.
- The models of each CLI are in a catalog file. You can add a model or a full CLI in your own catalog file `~/.config/loopness/clis.toml`, and no new Loopness version is necessary. A local entry with the key of a CLI changes only the values that it gives.
- The models of Codex, Grok Build, Mistral Vibe and Antigravity CLI come from your account. The first 3 CLIs keep their model list in a file in your home folder, and Loopness only reads it. Antigravity CLI has no such file, but it has a command:

  | CLI | The model list |
  |---|---|
  | Codex | `~/.codex/models_cache.json` |
  | Grok Build | `~/.grok/models_cache.json` |
  | Mistral Vibe | `~/.vibe/model_catalog_cache.json`, and `~/.vibe/experiment_eval_cache.json` for the models that Vibe hides |
  | Antigravity CLI | the command `agy models`. Loopness keeps its result in `~/.config/loopness/model-lists/antigravity.json` |
  | Claude Code | no file and no command: Loopness has a fixed list |

- The board runs `agy models` 1 time a day in the background, with your login of Antigravity CLI. `loopness init` runs it when you select Antigravity CLI and there is no list from before. When the command fails, for example with no network, the list from before stays, and Loopness tries again after 1 hour. `LOOPNESS_MODEL_CHECK=0` stops these runs: Loopness then uses the list that it has, else its fixed list.
- The popup and `loopness init` offer the models that the CLI lists. A model that the CLI hides stays valid in `loopness.toml`, but the CLI can refuse it: Mistral Vibe does not start with such a model.
- With no such list, or with a file that Loopness cannot read, Loopness uses the fixed list of its own catalog for that CLI.
- Mistral Vibe keeps 1 list for each API key. Loopness reads no API key, so it takes the newest list. If you use 2 Mistral accounts, this can be the list of the other account. Start Vibe with the account that you want, and Vibe then updates the list of that account when it is old.
- A `models` list for a CLI in your own catalog file turns off the list of the account for that CLI: Loopness then offers only your list. Remove `models` from that entry to use the list of the account again.
- If your `models` list for a CLI does not have the default model of Loopness, and the entry has no `default_model`, the first model of your list is the default.

## The state of an agent

- Each CLI tells Loopness its state (busy or idle) through its hooks, and Claude Code, Codex, Grok Build and Mistral Vibe also tell when they wait for you. Antigravity CLI sends no event when it waits: Loopness reads its screen. Claude Code and Codex get the hooks in their start command. Grok Build, Mistral Vibe and Antigravity CLI get a hook file in the agent folder, and Loopness adds that file to `.git/info/exclude`.
- Codex runs a new hook only after you review it. The first Codex pane in a folder shows "Hooks need review": review the Loopness hooks 1 time.
- On a new account, a CLI asks some questions 1 time: for example, Claude Code asks whether you trust each agent folder. Loopness types nothing into a question: answer it in the pane, then tell the Architect that it is answered.

## Resume a CLI session

- The hook of each CLI gives Loopness the ID of its CLI session, and the restore of a session starts each CLI with its resume arguments ([The session](session.md#stop-and-restore)). `[clis.resume]` of the catalog has the key of the ID and the arguments. Your own catalog can give the same table for a CLI of your own.
- Mistral Vibe takes no model and no effort on a resume: a resumed Vibe pane keeps the model of its CLI session. A model that you select in the popup then applies to its next new CLI session.
- Antigravity CLI starts a new conversation with no message when it does not have the ID. Then Loopness cannot tell you that the conversation did not resume.

## The features of each CLI

- A CLI does not have each feature. Each `AGENTS.md` block has a table that tells the agent how each CLI does each feature, for example the plan step or a question to you. A skill says what to do when the CLI does not have a feature.

## The commands with no question

An agent runs `loopness` commands all the time. Each of the 5 CLIs runs the commands of the loop with no question:

- **Each agent** can read the facts of the project, send a message, read a pane, run the gate and a review, and run a command in the place where a service runs its commands.
- **Only the Architect** can also change the board, send a message to all agents, open and move the panes, open and close the reviewers, and use the pull request commands of the ship loop with no question.
- **The CLI still asks you** before these commands: `init`, `update`, `self-update`, `projects`, `service`, `model`, `work`, `pack on`, `pack off` and `pack set`. It also asks before `loopness --stop`, and before an agent closes, minimizes or zooms a pane.

The tools of the loop also run with no question: `git`, `gh`, `docker`, `tmux` and `ps`. The CLI still asks you before these commands: `docker volume rm`, `docker volume prune`, `docker system prune`, `docker compose down`, `gh repo delete`, `tmux kill-session` and `tmux kill-server`.

| CLI | What it gets for the tools |
|---|---|
| Claude Code, Codex, Antigravity CLI | A rule for each tool, and a rule that asks before each of the 7 commands |
| Grok Build | `git`, `ps`, and named subcommands of `docker`, `gh` and `tmux`, for example `docker ps`. Loopness cannot give it a rule that asks, so its permission mode decides about each other subcommand |
| Mistral Vibe | `git`, `ps`, and named subcommands of `docker` and `gh`. It refuses `tmux` with its own deny list |

- **A rule is no permission to commit, push or merge.** The ship rules of the loop apply ([The loop](the-loop.md)).
- **Warning: in Codex, a command with a rule runs outside the sandbox. So an agent with `docker` or `git` can reach each file of your account.**
- **The 7 commands prevent a mistake. They are not a security border.** A rule looks only at the start of a command: `docker compose -f x.yml down` and `tmux -L x kill-server` run with no question.
- **You can get the question back.** Then start the CLI again:
  - Claude Code: add an `ask` or a `deny` rule to your settings, for example `Bash(git push *)`.
  - Codex: add `prefix_rule(pattern = ["git", "push"], decision = "prompt")` to a file of your own in `~/.codex/rules/`, for example `default.rules`.
  - Grok Build: add an `ask` or a `deny` rule to `[permission]` in your `~/.grok/config.toml`, for example `ask = ["Bash(git push *)"]`.
  - Mistral Vibe: set `sensitive_patterns = ["sudo", "docker"]` in `[tools.bash]` of your `~/.vibe/config.toml`. Vibe then asks before each `docker` command: this list takes only the name of a program. Your list replaces the list of Vibe, so keep `sudo` in it.
  - Antigravity CLI: add an `ask` or a `deny` rule to `~/.gemini/antigravity-cli/settings.json`, for example `command(git push)`.
  - Each CLI: give it its own lists in your own catalog file, as below. They replace the rules for the tools too.
- **After an update of Loopness, run `loopness update`, then start each running Codex pane again.** Codex reads its rules only at its start.

Codex asks also for a command with a rule when it cannot read each word of it, for example when a quoted script has an apostrophe. Then Loopness answers in place of you, but only when each command in the text has an `allow` rule and none of them is 1 of the 7 commands. The 1 exception is a `cat` that only prints the text of a message: it needs no `allow` rule. In each other case you see the dialog of Codex. Your own rules win: when a rules file of yours has a `prompt` or a `forbidden` rule and names the program, Loopness does not answer. This applies to that `cat` too.

**Warning: an agent can run each shell command with no question, not only the checks.** The cause is the rule for the Loopness command that runs a command of a service: it takes each command. In Codex, such a command also runs outside the sandbox. If you have a `deny` rule for a different command, for example `rm`, your CLI does not see that command inside the Loopness command. You can change the rules of a CLI in your own catalog file, as below.

| CLI | How it gets the rules |
|---|---|
| Claude Code | In its start settings (`--settings`) |
| Codex | In the file `.codex/rules/loopness.rules` of its agent folder |
| Grok Build | In its start command (`--allow`) |
| Mistral Vibe | In the variable `VIBE_TOOLS__BASH__ALLOWLIST_EXTRA` of its pane |
| Antigravity CLI | In its start settings (`--settings`) |

- Your own permission rules stay. Loopness does not change `~/.vibe/config.toml`, `~/.grok/config.toml` or a config file of your project, and it makes no such file in an agent folder.
- For Antigravity CLI, Loopness reads the `permissions` of `~/.gemini/antigravity-cli/settings.json` at each start of the CLI, and gives your `allow`, `ask` and `deny` rules together with its own. It never writes that file. The rules go into the start command, and tmux refuses a command of about 16 KB: with some hundred rules of your own, the pane does not open, and the error is "command too long". Then remove rules that you do not need from that file.
- If you export `VIBE_TOOLS__BASH__ALLOWLIST_EXTRA` yourself, the value of Loopness replaces it in the panes. Put your own commands into `~/.vibe/config.toml`.
- The rules cover only a `loopness` command that is alone in its call. With a pipe, a redirect, a loop, a `cd` before it, or a variable before it or in it, the CLI asks you, or the command fails in the sandbox. A pipe, a redirect or a variable is correct inside the quoted shell line that an agent gives to the Loopness command for a service. The `AGENTS.md` blocks tell this to the agents.
- Codex runs a command in a sandbox, which blocks the tmux server and Docker. Its rules run a `loopness` command outside the sandbox. The sandbox of Antigravity CLI blocks the tmux server. So in Antigravity CLI, the agent sets `BypassSandbox: true` for each `loopness` command.
- `[commands]` of the Loopness catalog has the lists, and your own catalog file cannot change it. But your file can give 1 CLI its own lists: `allow` and `allow_architect` in `[clis.settings]` (full rules, for example `Bash(loopness info *)`) or in `[clis.rules]` (commands, for Codex). That CLI then uses only these lists, with no rule for the tools. A `[clis.rules]` of your own with no list needs the key `ask_line`: without it, Codex gets no rule for the tools. For Grok Build and Mistral Vibe, a `[clis.start]` with no `allow` and no `env` gives no rules: the CLI then asks you before each `loopness` command. A local table replaces the full table of the CLI, so copy its other keys too.
- `init` and `update` write the rules file of Codex, and Loopness adds it to `.git/info/exclude`. After an update of Loopness, run `loopness update`: the file then has the new commands. A Codex agent can also write to the task folder of the Architect (`--add-dir`). When Codex resumes a CLI session, it gets this folder as a writable root, together with your own `writable_roots` of `~/.codex/config.toml` or of `.codex/config.toml` in the agent folder. Loopness does not read the roots of a Codex profile or of an other `CODEX_HOME`.
- Codex shows no update question at its start: Loopness turns its update check off. Update Codex yourself.
