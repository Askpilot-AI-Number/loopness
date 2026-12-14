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

## The state of an agent

- Each CLI tells Loopness its state (busy or idle) through its hooks, and Claude Code, Codex, Grok Build and Mistral Vibe also tell when they wait for you. Antigravity CLI sends no event when it waits: Loopness reads its screen. Claude Code and Codex get the hooks in their start command. Grok Build, Mistral Vibe and Antigravity CLI get a hook file in the agent folder, and Loopness adds that file to `.git/info/exclude`.
- Codex runs a new hook only after you review it. The first Codex pane in a folder shows "Hooks need review": review the Loopness hooks 1 time.
- On a new account, a CLI asks some questions 1 time: for example, Claude Code asks whether you trust each agent folder. Loopness types nothing into a question: answer it in the pane, then tell the Architect that it is answered.

## The features of each CLI

- A CLI does not have each feature. Each `AGENTS.md` block has a table that tells the agent how each CLI does each feature, for example the plan step or a question to you. A skill says what to do when the CLI does not have a feature.

## The commands with no question

- Claude Code gets the commands of the loop as allowed commands in its start settings. Each agent can run `loopness info`, `where`, `doctor`, `diff`, `send`, `capture`, `focus`, `log`, `pane list`, `gate`, `review`, `pack list` and `pack show` with no question. Only the Architect can also run `broadcast`, `board`, `pane open`, `position`, `grid`, `reviewer` and `release status` with no question. `loopness exec`, `init`, `update`, `service`, `pack on`, `pack off`, `pack set`, `model`, `pane close` and `--stop` still ask you. Your own permission rules stay.
- Codex gets the same commands as rules in `.codex/rules/loopness.rules` of its agent folder. They run with no question and outside the sandbox of Codex: the sandbox blocks the tmux server and Docker. `init` and `update` write the file, and Loopness adds it to `.git/info/exclude`. A Codex agent can also write to the task folder of the Architect (`--add-dir`).
- Codex shows no update question at its start: Loopness turns its update check off. Update Codex yourself.
