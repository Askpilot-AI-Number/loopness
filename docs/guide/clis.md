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

- Claude Code gets the commands of the loop as allowed commands in its start settings. Each agent can read the facts of the project, send a message, read a pane and run a review with no question. Only the Architect can also change the board, open and move the panes, and open and close the reviewers with no question. The CLI still asks you before an agent runs a command of a service, closes a pane, stops the session, or changes the project, for example with `loopness init`, `update`, `service`, `pack on` or `model`. Your own permission rules stay.
- Codex gets the same commands as rules in `.codex/rules/loopness.rules` of its agent folder. They run with no question and outside the sandbox of Codex: the sandbox blocks the tmux server and Docker. `init` and `update` write the file, and Loopness adds it to `.git/info/exclude`. A Codex agent can also write to the task folder of the Architect (`--add-dir`). When Codex resumes a CLI session, it gets this folder as a writable root, together with your own `writable_roots` of `~/.codex/config.toml` or of `.codex/config.toml` in the agent folder. Loopness does not read the roots of a Codex profile or of an other `CODEX_HOME`.
- Codex shows no update question at its start: Loopness turns its update check off. Update Codex yourself.
