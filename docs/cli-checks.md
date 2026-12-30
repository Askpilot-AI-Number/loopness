# The checks of the AI agent CLIs

This file holds each fact about an AI agent CLI that the code or `assets/catalog/clis.toml` uses, with the version of the CLI, the date and the source. A CLI changes each month: check a fact again before you change the code that uses it (rule 6 of `AGENTS.md`).

Sources:

- **live**: a check on the computer of the maintainer on 2026-12-11, in a private tmux server (`tmux -L loopness-live -f /dev/null`, tmux 3.7c).
- **help**: the output of `<cli> --help` or of an other command of the CLI that sends no prompt.
- **program text**: a text in the program file of the CLI (for example the name of a hook event).
- **cache**: a model list that the CLI keeps in the home folder of the person.
- **devkit**: a capture or a note of the private tool that Loopness came from, made on 2026-11-29. The version is the same as here, except where the row gives a different version. Loopness has no copy of these files. The facts are written again here and in `tests/fixtures/`.

The checks sent about 10 short prompts, for example "Reply with the word OK." and "Run the shell command: echo hi > note.txt".

## The live check of S11a (2026-12-13)

The sample project (`scripts/sample.sh`) on a private tmux server (`LOOPNESS_TMUX_SOCKET=s11a-live`, tmux 3.7c), with the newer versions of 3 CLIs. Each agent got the prompt "Reply with the word OK." with `loopness send`. The maintainer answered the questions of Codex in its pane.

| CLI | Agent | Start, the trust of its folder, and its model (status line) | `send` | The prompt hook, then `idle` | Reply |
|---|---|---|---|---|---|
| Claude Code 2.1.346 | the Architect | no question, `Opus 5.5 / high` | exit 0 | `busy`, then `idle` | OK |
| Grok Build 1.0.106 | `billing` | no question, `Grok 4.6 / high` | exit 0 | prompt 1, then `idle` | OK |
| Mistral Vibe 3.1.5 | `web` | no question, `Mistral Large 4.0 / high` | exit 0 | prompt 1, then `idle` | OK |
| Antigravity CLI 1.5.30 | `api` | no question, `Gemini 4 Hydrogen (High) / high`; no state before the first prompt (`SessionStart` comes at the first prompt) | exit 0 | prompt 1, then `idle` | OK |
| Codex 0.172.0 | `codereview` (`reviewer open`) | the questions of the update and of the hooks, `Gpt Luna 6 / medium` | exit 4 while a question shows ("waits for a person … Nothing was typed"); exit 0 after the answers | after the trust of the 8 hooks: `busy`, then `idle` (2 hook calls) | OK |

## The loop of S11b (2026-12-13)

`docs/loop-check.md` has the record of 1 full loop in the sample project, with Claude Code 2.1.346, Codex 0.172.0, Grok Build 1.0.112, Mistral Vibe 3.1.5 and Antigravity CLI 1.5.30. Its new facts are in the rows of Codex and Grok Build below.

## The resume check of the workspace (2026-12-21)

The facts of `[clis.resume]` (`docs/scenarios/workspace.md`). Each CLI ran in a new temporary folder on a private tmux server (tmux 3.7c), with the hooks of loopness in their usual form. The hook command added its input to a file. Each CLI got 2 or 3 short prompts: "Reply with the word OK only.", then after the resume "What word did I ask you to reply with? Answer in 1 word." Each resumed CLI answered "OK".

| CLI | The session ID in the hook input | The resume | After the resume | An unknown session ID | `/clear` |
|---|---|---|---|---|---|
| Claude Code 2.1.353 | `session_id` | `claude --resume <ID>` | the same ID; `SessionStart` with `source` `resume` | a UUID: "No conversation found with session ID: <ID>" for about 0.5 seconds, then exit 1. A text that is not a UUID opens the picker "Resume session" | `SessionEnd` (`reason` `clear`) with the old ID, then `SessionStart` (`source` `clear`) with a new ID |
| Codex 0.179.0 | `session_id` | `codex resume <ID>`, then the other arguments: `-m` and `-c model_reasoning_effort=…` work after it | the same ID; `SessionStart` with `source` `resume` | exit 1: "ERROR: No saved session found with ID <ID>. Run `codex resume` without an ID to choose from existing sessions." | a new ID at the next prompt (`SessionStart`, `source` `clear`). No `SessionEnd` |
| Grok Build 1.0.116 | `session_id`, also `sessionId` | `grok --resume <ID>` | the same ID; `SessionStart` with `source` `load` | exit 1: "Error: No saved copy of session <ID> was found remotely." | a new ID at once (`SessionStart`, `source` `new`) |
| Mistral Vibe 3.2.7 | `session_id` | `vibe --resume <ID>` | the same ID; `session_start` with `source` `resume` | no exit: the TUI shows "✕ Error: Failed to resume session: Session not found: <ID>" and an empty input line, with no hook event | `session_end` (`reason` `clear`) with the old ID, then `session_start` (`source` `clear`) with a new ID |
| Antigravity CLI 1.6.1 | `rootConversationId`, also `conversationId` (in a subagent, the ID of the subagent) | `agy --conversation <ID>` | the same ID, but no hook event at the resume: `SessionStart` comes at the first prompt | no exit and no text: a new conversation starts. Only the log of the CLI has "Conversation <ID> not found, ignoring --conversation flag" | a new ID at the next prompt. No hook event at `/clear` |

More facts of the check:

- Codex 0.179.0 refuses `--add-dir` on a resume: "Error: Cannot confirm --add-dir in the current workspace before resuming." The pane ended with exit 1. 5 forms gave the same result: the flag after `resume <ID>`, a folder that exists, the flag before `resume`, no `-c`, and `--no-daemon`.
- On a resume, `-c sandbox_workspace_write.writable_roots=["<folder>"]` makes the folder writable with no question. With no writable root, Codex refused a write to a new folder in the home folder ("outside the permitted writable directories"). A folder that does not exist does not stop the resume. A folder in `/tmp` is writable with no root: the sandbox of Codex permits `/tmp`.
- `--add-dir` adds a folder to the writable roots of the person. `-c` does not: Codex takes the list from 1 place only. `-c` wins over `.codex/config.toml` of the agent folder, and that file wins over `~/.codex/config.toml` (`codex sandbox -c 'sandbox_mode="workspace-write"'`, with a control for each case). In a file, `~/` is the home folder, and a relative path starts at the folder of the file. So the resume command of loopness has the roots of the person and the task folder (`[clis.resume.roots]`). loopness does not read a profile file, `CODEX_HOME`, or the config of a folder between the agent folder and the root of its repository.
- A Codex resume keeps the model of the last turn of the session when the command has no `-m`.
- Mistral Vibe 3.2.7 refuses `--model` and `--thinking` on a resume: "Error: --model only applies to a new session" and "Error: --thinking only applies to a new session" (exit 1). So a resumed Vibe pane keeps the model of its CLI session.
- Grok Build 1.0.116 at `/exit` after `/clear`: `SessionEnd` for the old and for the new ID, then `Stop` for each. The pane can then keep the old ID.
- Each CLI ends with `/exit` and exit 0, and it prints its resume command.

### The session ID in a subagent and in a different thread

The same day, each CLI ran 1 subagent ("Reply with the word OK only."), with a hook command on each event of the catalog and on `SubagentStart` and `SubagentStop`. The hook keeps an ID only from an event of the main session.

| CLI | The hook events of the subagent | The ID in them | How loopness finds them |
|---|---|---|---|
| Claude Code 2.1.353 | `PreToolUse`, `PostToolUse` and `SubagentStop`, with `agent_id` | the ID of the main session | no condition necessary |
| Codex 0.179.0 | `SubagentStart` and `SubagentStop`, with `agent_id` | the ID of the main session | no condition necessary. The thread that makes the session title has its own ID and `"transcript_path": null`: `ignore_null` |
| Grok Build 1.0.116 | `UserPromptSubmit`, `SubagentStop` and `SessionEnd` | the ID of the subagent | `subagentType` has a value: `child_key` |
| Mistral Vibe 3.2.7 | `pre_agent`, `pre_llm`, `post_llm` and `post_agent` | the ID of the subagent (`child-…`) | `parent_session_id` is not null: `child_key` |
| Antigravity CLI 1.6.1 | each event, also `SessionStart` and `Stop` | `conversationId` has the ID of the subagent, and `rootConversationId` has the ID of the main conversation | `session_key` is `rootConversationId` |

## Claude Code 2.1.345

| Fact | Source |
|---|---|
| `--model <model>` takes an alias or a full model name. `claude-haiku-5-5` works. | help, live |
| `--effort <level>`: low, medium, high, xhigh, max. | help, live |
| `-n <name>` gives the session a name. | help |
| `--settings <file-or-json>` adds settings for 1 session. Hooks and `statusLine` in it work. | help, live |
| The trust question shows in a new folder: "Quick safety check: Is this a project you created or one you trust?", with the footer "enter to confirm · esc to cancel" (lower case; 2.1.332 had "Enter to confirm"). The first option is "No, exit". | live |
| After a person trusts a folder, its subfolders get no trust question. | live |
| Hook events of a turn: `SessionStart` (source `startup`), `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop`. | live |
| An approval dialog gives `PermissionRequest` at once, then `Notification` with `notification_type = "permission_prompt"`. | live |
| Esc in an approval dialog gives `Interrupt` (`reason = "permission_denied"`), and no `Stop`. | live |
| The events `PostToolUseFailure`, the tool `AskUserQuestion` (its dialog waits for a person), and the notification types `worker_permission_prompt`, `elicitation_dialog`, `elicitation_url_dialog` and `agent_needs_input` exist. | program text |
| A notification of an other type, for example `idle_prompt`, does not tell that a dialog waits. | live, program text |
| `/clear` gives `SessionEnd` (reason `clear`), then `SessionStart` (source `clear`). | live |
| A read-only command such as `date` runs with no approval dialog, also in the manual mode. | live |
| The approval dialog has "Do you want to proceed?" and the footer "… · esc to cancel". | live |
| The busy screen has "esc to interrupt". The input line is `❯` under a rule of `─`. | live |
| The status line input has `model.id`, `model.display_name` and `effort.level`. | live |
| Claude Code reads the skills of `.claude/skills`, also when it is a link to `.agents/skills`. It does not read `.agents/skills`. | live |
| A skill starts with `/<name>`: the `/` menu shows `/skill-probe … (project)` for a skill of `.claude/skills`. | live |
| A bracketed paste arrives as 1 prompt: the input line shows `[Pasted text #N +K lines]` until Enter. 40 lines of 55 characters gave 1 prompt, and the model counted 40 lines. | live |
| In a bracketed paste, Claude Code drops each LF, and it keeps each CR as a new line. `alpha one LF bravo two` arrived as `alpha onebravo two`. With CR, each line stayed. | live |
| A second Enter on an empty input line changes nothing: with Claude Code idle, and with Claude Code busy ("esc to interrupt" on the screen). The turn ended normally, and the prompt count did not change. | live |
| The model IDs of the Claude 5 family: `claude-fable-5-2`, `claude-opus-5-5`, `claude-sonnet-5-5`, `claude-haiku-5-5`. | help (full model names), live (haiku) |
| 2.1.346 on a new account shows a suggestion in dim text (SGR 2) in its empty input line: `Try "fix typecheck errors"` at the start, and the next message after a reply, for example `check billing progress`. The words change. So `dim_suggestions = true`: Loopness reads the screen with its attributes (`capture-pane -e`), and an input line with only dim text is empty. | live (S12b: a Linux container and a new macOS account; `capture-pane -e` gave `ESC[2mTry "fix typecheck errors"ESC[0m` and `ESC[2mcheck billing progressESC[0m`), program text |
| 2.1.346 on a new account asks 1 time in each new agent folder whether you trust it. A trusted parent folder of your own account hides this question. | live (S12b) |

## Claude Code 2.1.355

The check of 2026-12-22, with `claude -p` and the prompt "Reply with the word OK.".

| Fact | Source |
|---|---|
| `--model claude-opus-5-6` and `--model claude-sonnet-5-6` start, each with `--effort` low, medium, high, xhigh and max: 10 of 10 replies OK, with no warning. `modelUsage` of the JSON output names the same model. | live |
| An unknown effort gives a warning, and Claude Code uses its default effort: "Unknown --effort value 'bogus' — ignoring it and using the default effort. Valid values: low, medium, high, xhigh, max." | live |

## Claude Code 2.1.358

The check of the queued messages on 2026-12-24: a pane of 100 x 40 and of 24 x 40 cells in a private tmux server, a prompt that gives a long answer, then 2 messages in the turn, then a draft. `tests/fixtures/screens-extra/claude-queued.txt`, `claude-queued-narrow.txt` and `claude-queued-draft.txt` are the recorded screens.

| Fact | Source |
|---|---|
| A message in a turn goes into a queue. The queue shows above the input box, with `Queued · ctrl+x ctrl+s to send now`. Then the input line shows `Press up to edit queued messages` in dim text (SGR 2). | live |
| While Claude Code works, its prompt mark is dim too: `ESC[2m❯ ESC[39mPress up to edit queued messagesESC[0m` with a queue, and `ESC[2m❯ ESC[0m` with an empty input line. A draft is `ESC[2m❯ ESC[0ma draft`: only the mark is dim. So Loopness keeps the prompt mark when it drops the dim text. | live |
| A narrow pane cuts the text: `Press up to edit queu…` in 24 columns. So Loopness reads the attribute, not the words. | live |

The same check of the other CLIs on 2026-12-24. No one shows a text of its queue in the input line, so they need no change:

| CLI | 2 messages in a turn | The input line |
|---|---|---|
| Codex 0.179.0 | The turn gets the message at once. | empty: `Ask Codex to do anything` |
| Grok Build 1.0.116 | A list above the input box: `#1 Message one…`. | empty |
| Mistral Vibe 3.2.7 | Rows above the input box, with `Queued — Enter to steer · Ctrl+C to cancel last queued message`. | empty |
| Antigravity CLI 1.6.4 | Rows above the input box, with `(alt+m to send immediately)`. `Press up to edit queued messages` is in the row below the box. | empty |

## Codex 0.179.0

The check of the model cache on 2026-12-20, with the installed version and with its source: the tag `rust-v0.179.0` of `github.com/openai/codex`.

| Fact | Source |
|---|---|
| Codex keeps the models of the account in `models_cache.json` of its home folder (`~/.codex`). The file is a JSON table with `fetched_at`, `etag`, `client_version`, `identity` and the list `models`. | cache, `MODEL_CACHE_FILE` in `codex-rs/models-manager/src/manager.rs` |
| A model has its ID in `slug`, its efforts in `supported_reasoning_levels` (a list of tables with the key `effort`), and the keys `visibility` and `priority`. | cache |
| The model picker of Codex shows only the models with `visibility = "list"`. The account of the check has 13 models: 9 with `list` and 4 with `hide`. | cache, `show_in_picker` in `codex-rs/protocol/src/openai_models.rs` |
| Codex puts the models in the order of `priority`, from low to high. | `remote_models.sort_by_key` in `codex-rs/models-manager/src/manager.rs` |
| The efforts are different for each model: `gpt-6.3-astra` has low, medium, high, xhigh, max, ultra and persistent, and `gpt-6-luna` has low, medium, high, xhigh and max. | cache |
| The cache hides `gpt-5.6-terra`, a model of the catalog of Loopness. | cache |

The check of the model cache on 2026-12-22, with the installed version 0.179.0. The cache has `fetched_at` 2026-12-21.

| Fact | Source |
|---|---|
| Codex retires `gpt-5.6-terra`. Its entry has `visibility = "hide"`, `upgrade.retirement_at = "2026-12-23T20:00:00Z"` and `upgrade.model = "gpt-6.1-terra"`. Its `upgrade.migration_markdown` is "GPT-5.6 Terra retires on December 23, 2026. Switch to GPT-6.1 Terra to continue working in Codex." So the catalog of Loopness does not have this model. | cache |
| 8 models other than `gpt-5.6-terra` have `ultra` in their own efforts: 7 listed and 1 hidden. `gpt-6-luna` and `gpt-5.6-luna` do not have `ultra`. So the efforts of Codex in the catalog do not have `ultra`: a model of the cache has the efforts of the cache. | cache |

The check of the dots on 2026-12-29, with the installed version 0.179.0 on macOS and tmux 3.7c. Codex ran on a private tmux server.

| Fact | Source |
|---|---|
| With `gpt-6.3-astra`, the empty input line has Braille dots around the placeholder. The dots come only in an attached session whose terminal gives its background color. | live |
| The line had no dot at 1 and 2 seconds, it had dots from 3 to 14 seconds, and it had no dot at 18 and 22 seconds. | live |
| 11 screens had only the 8 characters U+2801, U+2802, U+2804, U+2808, U+2810, U+2820, U+2840 and U+2880. The placeholder is dim, and the dots are not dim. `tests/fixtures/screens-extra/` has 3 of the screens. | live |

The live check of SC614 on the same day: a temporary project with the services `api` and `web` on Codex with `gpt-6.3-astra` and the effort `low`, on a private tmux server (`LOOPNESS_TMUX_SOCKET`). A second private server with `window-style 'bg=#101010,fg=#e0e0e0'` attached to it. The prompt was "Reply with the word OK."

| Agent | `loopness pane open` | The input line directly before the message | `loopness send` | The prompt hook, then `idle` | Reply |
|---|---|---|---|---|---|
| `api` | "Codex is ready." after 2.2 seconds | dots around the placeholder | exit 0 | prompt 1, then `idle` | OK |
| `web` | "Codex is ready." after 2.3 seconds | dots around the placeholder | exit 0 | prompt 1, then `idle` | OK |

## Codex 0.172.0

| Fact | Source |
|---|---|
| `-m <model>`, and `-c key=value` with a TOML value. `-c 'model_reasoning_effort="low"'` sets the effort. | help, live |
| `-c 'projects={"<folder>"={trust_level="trusted"}}'` trusts the folder for 1 session: no trust question. | live |
| `-c features.hooks=true` with `-c hooks=…` makes Codex find the hooks (it then asks for their review). | live |
| `--no-alt-screen` keeps the TUI in the normal screen. | help |
| 0.172.0 shows its input line about 400 ms after its start, and the question "Hooks need review" about 1 second later. So `settle_ms = 2000` in `[clis.screen]`: `pane open` waits for it after the input line. | live (2026-12-13, a private tmux server, a new test hook `true`) |
| The hooks run with the environment of the pane: `LOOPNESS_CLI`, `LOOPNESS_AGENT`, `TMUX` and `TMUX_PANE`, and the `PATH`. | live (2026-12-13) |
| Codex records the trust of each hook in `~/.codex/config.toml`: `[hooks.state."/<session-flags>/config.toml:<event>:0:0"]` with `trusted_hash`. So the trust stays for the next start, and only a new or changed hook asks again. The command `/hooks` shows the hooks of each event and their review, with the keys "t trust all · enter review · esc close". | live (2026-12-13) |
| After the review of the first question, Codex trusted 6 of the 8 hooks of Loopness, but not `Stop` and `Interrupt`. `/hooks` then showed "2 hooks need review", and `t` trusted them. Without the trust of `Stop`, the state stays `busy` after a reply. | live (2026-12-13) |
| `-c check_for_update_on_startup=false` stops the question "Update available" and the update box at the start. Loopness sets it (the decision of the maintainer in S11b): each new reviewer pane showed the question. The person updates Codex. | program text, live (2026-12-13) |
| After "Skip until next version" in the update question, Codex shows only a box "Update available!" with no question. It keeps the choice in `~/.codex/version.json` (`dismissed_version`). | live (2026-12-13) |
| The sandbox of Codex (`workspace-write`) blocks the socket of the tmux server ("error connecting to <socket> (Operation not permitted)") and of Docker ("permission denied while trying to connect to the docker API at …"). It blocks a write outside the agent folder and `/tmp` ("operation not permitted"). | live (2026-12-13, `codex sandbox`, `codex exec`) |
| Codex reads the `*.rules` files of `.codex/rules/` in a trusted folder. A line `prefix_rule(pattern = ["tmux", "-L", "x"], decision = "allow")` runs a matching command with no question and outside the sandbox: the command reached the tmux server. With no rule, the same command failed. `codex execpolicy check --rules <file> <command>` shows the decision. A `#` line is a comment. | live (2026-12-13, `codex exec`, `codex execpolicy check`) |
| `--add-dir <folder>` makes a folder writable in the sandbox. A folder that does not exist at the start works too: a command made it, then wrote into it. | live (2026-12-13, `codex exec`, a folder outside `/tmp`) |
| The model asks to run a command outside the sandbox with "Would you like to run the following command?", "Environment: local" and "Reason: …". `PermissionRequest` comes before it, and `@loopness-waiting` stayed set for 6 minutes. | live (2026-12-13, a private tmux server) |
| With `-c` options, Codex shows the warning "Running without the shared background server: command-line configuration overrides (-c, --enable, --disable, or --search) requires embedded mode." It changes nothing for Loopness. | live (2026-12-13) |
| Hooks from `-c hooks=…` need a review by a person: the screen "Hooks need review" with "1. Review hooks / 2. Trust all and continue / 3. Continue without trusting (hooks won't run)" and the footer "enter confirm · esc skip". Loopness never skips this review (the maintainer's rule), and it does not use `--dangerously-bypass-hook-trust`. Codex keeps the trust for the next start (S11a, below). | help, live |
| The trust question of a folder: "Trust this folder?", "1. Trust and continue", "enter continue · esc back". | devkit |
| At the start, Codex can show an update dialog ("Update available! … enter continue · esc skip"). A typed text and Enter go into it. | live |
| `-a` takes `on-request` or `never`. | help |
| The input line is the last row that starts with `›`. An empty input line shows "Ask Codex to do anything". The busy screen has "esc to interrupt". | live |
| The models and efforts of the account are in `~/.codex/models_cache.json`: `gpt-6-luna`, `gpt-5.6-terra` (also `ultra`), `gpt-5.6-luna`; efforts low, medium, high, xhigh, max. | cache |
| Hook events: `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PermissionRequest` (before the approval dialog), `PostToolUse`, `Stop`, `Interrupt` (Esc or a rejected approval), `SessionEnd`. | devkit |
| The thread that makes the session title runs the hooks too, with `"transcript_path": null`. | devkit |
| The approval dialog has "Would you like to run the following command?" and "Press enter to confirm". | devkit |
| Codex reads the skills of `.agents/skills`. A skill starts with `$<name>`. | live |

## Grok Build 1.0.116

The check of the model list on 2026-12-22. The account of the check has 1 model, `grok-4.7`, and no hidden model.

| Fact | Source |
|---|---|
| Grok Build keeps the models of the account in `~/.grok/models_cache.json`. `models` is an object with 1 key for each model. `info.hidden` is true or false, and `info.reasoning_efforts` is a list of tables with the key `value`. The efforts have the order xhigh, high, medium, low. | cache |
| `-m` takes the key of the object or `info.model`: "unknown model id (not in models() by key or .model field)". For `grok-4.7`, the key, `info.id` and `info.model` have the same text, and `grok models` shows it. Loopness uses the key. | program text, cache, help |
| `hidden` hides a model from the model picker, but `-m` still selects it: "Hide this model from the picker; `models.default` skips it, but `-m` still selects it." | program text |

## Grok Build 1.0.92

Grok Build was not signed in on the computer of the check. So no prompt was possible, and the facts of a turn come from the devkit captures.

| Fact | Source |
|---|---|
| `-m <model>`, `--reasoning-effort` (alias `--effort`), `--no-alt-screen`. | help |
| `--trust` is accepted, but the help does not show it. After 1 start with `--trust`, `grok inspect` shows "Project trusted: yes", also with no flag. | live |
| With no account: `grok models` shows `grok-4.6` (the default) and `grok-4.5`. | help |
| With no account, the TUI shows "Approve in your browser to finish signing in." | live |
| A project hook file `.grok/hooks/<name>.json` in a trusted folder is found (`grok inspect`). Its form is the form of the Claude Code hooks. | live |
| Hook events: `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop`, `StopCancelled`, `SessionEnd`, and `Notification` with `notification_type` `permission_prompt` (an approval) or `idle_prompt`. Each event has `hook_event_name` and `hookEventName`. The devkit also handled `StopFailure`. | devkit |
| The approval dialog: "Always allow:", "Tab:next option", "e:edit pattern". | devkit |
| The input box: `╭`, `│ ❯ <text> │`, `╰`. Busy marks: "Thinking…", "Responding…", "Running…", "Ctrl+c:cancel". Trust question: "Do you trust the contents of this directory". | devkit |
| Grok Build reads the skills of `.agents/skills`. | live (`grok inspect`) |
| A skill starts with `/<name>`: the `/` menu shows `/skill-probe` for a skill of `.agents/skills`. | live (1.0.106) |
| Efforts: low, medium, high, xhigh. | devkit |
| 1.0.112: `grok models` lists only `grok-4.7` (the default). With `-m grok-4.6`, the TUI starts with Grok 4.7 and shows no error. After `/clear`, the pane showed "Couldn't switch model: Invalid params: "unknown model id"" and "--effort/--reasoning-effort: current model does not support reasoning effort". | live (1.0.112, 2026-12-13) |
| 1.0.112: `-m grok-4.7` takes the efforts low, medium, high and xhigh. The input box shows `Grok 4.7 (<effort>)`. | live (1.0.112, 2026-12-13) |
| 1.0.112: the banner "Help improve Grok [Opt out] [Opt in]" shows above the input line. It is not a dialog: `/clear` went in with exit 0. | live (1.0.112, the loop of S11b) |

## Mistral Vibe 3.2.7

The check of the model list on 2026-12-22, with the installed version and its Python source (the package `vibe`).

| Fact | Source |
|---|---|
| Vibe keeps the models of the account in `~/.vibe/model_catalog_cache.json`: 1 entry for each API key, with `stored_at_timestamp` (seconds) and `payload.models`. A model has `id`, `parameters.reasoning` (a list of texts) and `requires`. | cache, `core/utils/keyed_json_cache.py` |
| Vibe uses an entry for 30 days. At its start, it writes a new entry when the entry is older than 10 minutes. | `core/model_catalog/_constants.py`, `app_server/_model_catalog_service.py`, live |
| `--model` does not take each `id` of the file. `mistral-medium-latest` and `zai-glm-5-3-flash` were in the file, and Vibe refused them: "Unknown model: mistral-medium-latest. Available: …". With `-p`, the exit code is 1. The TUI shows "Failed to initialize: session/start failed", and it stays open with no session. The other 5 models of the file work. | live |
| The cause is the model catalog filter: the feature `vibe_cli_model_catalog_filter` in `~/.vibe/experiment_eval_cache.json`. The vendor sends it for an account. Vibe removes each model of its list `hide` from the picker and from `--model`. | `core/config/_catalog_filter.py`, cache, live |
| The value of the feature is the `force` of the first rule that has one, else `defaultValue`. The value is an object, as in the file of the account, or a text that holds the JSON of the object: Vibe parses the text. The path is `payload.features.<feature>` in the entry of the API key, with `stored_at_timestamp` as in the model file. | `FeatureDefinition.resolved_value` in `core/experiments/models.py`, `_as_json_value` in `core/config/layers/growthbook.py`, `core/experiments/cache.py` |
| The filter can also name a model by an alias of the model file. The filter of the account names only IDs, so Loopness compares the ID only. | `_apply_catalog_filter` in `core/config/_catalog_filter.py`, cache |
| `requires` with `kind = "higher_plan"`: the picker shows the model to offer the plan, and Vibe refuses each turn on it ("… requires a plan upgrade"). With a different value, Vibe drops the model. No model of the account has a value in `requires`. | `core/config/layers/model_catalog.py`, `app_server/_unified_harness_backend_adapter.py`, cache |
| `zai-glm-5-3-flash-vibe-free` was in the file of 2026-12-21. The file of 2026-12-22 does not have it, and Vibe refuses it. So the fixed list of Loopness does not have it. | cache, live |

The check of the sign-in screen on 2026-12-29, with the installed version.

| Fact | Source |
|---|---|
| After the first reply, Vibe can show "Sign in with your Mistral account" in place of its input box, with the footer "Enter sign in  Ctrl+C quit". An Enter there starts the sign-in. The mark of the dialog is `Enter sign in` (`tests/fixtures/screens-extra/vibe-sign-in.txt`). | live |
| An Enter in that screen gives the screen "Switching to Mistral account sign-in", with the footer "Enter open  c copy  Esc cancel". The mark of the dialog is `Enter open`. Nobody may press Enter there again, so `tests/fixtures/screens-extra/vibe-sign-in-open.txt` is made from these facts: it is not a recorded screen. | live (the 2 texts), program text of `vibe/_bin/vibe-rs` (the title only: the program does not have the footer as 1 text) |

## Mistral Vibe 3.1.5

| Fact | Source |
|---|---|
| `--model <alias>` and `--thinking <level>` apply to the new session only. The levels: off, low, medium, high, xhigh, max, or a level that the model lists. | help, live |
| `--trust` trusts the folder for 1 run. The project hooks of `.vibe/hooks.toml` then run. | help, live |
| At the start, Vibe can show an update dialog ("A new Vibe release is available") with the focus on "Update now". Esc does not close it. | live |
| Vibe warns when tmux has the mouse off. | live |
| Hook events of a turn: `session_start`, `pre_agent` (the prompt), `pre_llm`, `post_llm`, `pre_tool`, `post_tool`, `post_agent`, then `notification` with `notification_type = "turn_completed"`. | live |
| An approval dialog gives `notification` with `notification_type = "approval_requested"`. | live |
| `session_end` comes at the end of a session, and `turn_failed` after a turn that failed. | devkit |
| The trust question of a folder: "Trust this folder?", "1. Trust folder", "←→ navigate  Enter select". | devkit |
| The approval dialog: "Permission for the … tool", "1. Allow once", and the footer "↑↓/jk navigate  Enter select  Esc reject". After Esc, the model can ask again at once. | live |
| The input line: `>` under a rule that ends with the model and the mode. The busy screen has "Esc/Ctrl+C to interrupt)". | live |
| Models and thinking levels (`~/.vibe/model_catalog_cache.json`): `mistral-large-4-0` (low, medium, high), `mistral-medium-latest` (none, high), `zai-glm-5-3` (low, high, max), `zai-glm-5-3-flash` (low, high, max), `deepseek-v4-1-flash-1017` (none, low, high, max). | cache |
| Vibe reads the skills of `.agents/skills`. | live |
| A skill starts with `/<name>`. The file `vibe/app_server/_skill_invocation.py` of the installed package starts with "User-invoked skills: a leading ``/name`` command". | program text |
| 3.2.3: `pane open` said "ready", `send` gave exit 0, the reply came, and the state went back to `idle`. The input line was the same as in 3.1.5. | live (S12b, a new macOS account) |

## Antigravity CLI 1.6.2

| Fact | Source |
|---|---|
| `agy models` lists `gemini-helium` and `gemini-4-hydrogen`, each with the efforts low, medium, high and xhigh in the ID: `gemini-helium-high`, a tab, then the label. | live (2026-12-22) |
| `--model gemini-helium` with `--effort` low, medium, high and xhigh: 4 of 4 replies OK with `-p`. | live (2026-12-22) |
| `agy models` with no terminal (a new session, `setsid`) and with an empty input gives the exit code 0, 1 line for each model and effort, and the line "Fetching available models..." on the standard error. It needs about 2 seconds, and it uses the network and the login of the person. | live (2026-12-22) |
| With no login, `agy models` tells "Please sign in to view available models. Launch the CLI without arguments to sign in." The change log in the program says that `agy models` does not open `/dev/tty`. Nobody signed out for a live check, so the exit code with no login is not known. A run with no model line is a failed run, also with the exit code 0. | program text (1.6.2) |

## Antigravity CLI 1.5.29

Antigravity CLI updated itself from 1.5.20 to 1.5.29 between 2026-12-11 morning and the checks. The live facts are from 1.5.29.

| Fact | Source |
|---|---|
| `--model`, `--effort` (none, low, medium, high, xhigh, max), `--settings <json>` (settings for 1 session, never saved), `--mode` (accept-edits, auto, plan). | help |
| `--settings '{"trustedWorkspaces":["<folder>"]}'` trusts the folder: no trust question. A `statusLine` in it works. | live |
| `agy models` lists `gemini-4-hydrogen-high`, `-xhigh`, `-medium`, `-low`. `--model gemini-4-hydrogen --effort low` gives "Gemini 4 Hydrogen (Low)". | help, live |
| `--effort` with `gemini-3.8-flash` gives the warning "--effort is not supported for model …", and agy uses its default model. | live |
| The project hook file `.agents/hooks.json`: an object of named entries, each with `enabled` and the events. `PreToolUse` and `PostToolUse` take a list of `{ "matcher": "*", "hooks": [...] }`; the other events take a list of handlers. A handler has `type`, `command` and `timeout`. | live |
| No hook event comes when agy waits for an approval: only the screen shows it. | live, devkit |
| Hook events (key `hookEventName`): `SessionStart` (at the first prompt), `PreInvocation` (`invocationNum` 0 = the prompt), `PostInvocation`, `PreToolUse`, `PostToolUse`, `Stop`. After Esc, no `Stop` comes. `/clear` gives no event. | live |
| The status line input has `model.id` = the display name ("Gemini 4 Hydrogen (Low)") and `model.effort`. At the start, `model` is null. | live |
| The approval dialog: "Run this command?", "1. Yes, run command", "↑/↓ Navigate", and "esc to cancel". | live |
| The input line: `>` under a rule. An empty input line can show "(shift+tab to cycle)". The busy screen has "Generating...". | live |
| The trust question of a folder: "Do you trust the contents of this project?", "↑/↓ Navigate · enter Confirm". | devkit (1.5.20) |
| Antigravity CLI reads the skills of `.agents/skills`. | live |
| A skill starts with `/<name>`. The program has `SkillsManager.GetCachedSlashSkills` and "The user has explicitly invoked the (%s) skill". The live check stopped at the trust question of a new folder: Loopness does not answer it for the person. | program text |

## The commands with no question (2026-12-29)

The checks ran on macOS with tmux 3.7c, on private tmux servers and in temporary folders. The first table is from a probe program that only prints its arguments. The command form is `<program> exec sh -c 'd=$(mktemp -d) && echo "$d" ; rm -rf "$d"'`.

| CLI | Fact | Source |
|---|---|---|
| Codex 0.179.0 | A line `prefix_rule` for the first 2 words ran the command form with no question, and the program reached the tmux socket. With no rule, the sandbox blocked the socket. | live (`codex exec`) |
| Claude Code 2.1.358 | The rule `Bash(loopness exec *)` in `--settings` ran the command form. With no rule, Claude Code refused the call. | live (`claude -p --permission-mode default`) |
| Grok Build 1.0.122 | `--allow 'Bash(<program> exec *)'` ran the command form, with `-p` and in a pane. With no rule, Grok Build refused the call. | live (the refusal: `-p`) |
| Grok Build 1.0.122 | A rule with no wildcard is a prefix with no word border. `[...]` in a rule is a glob, and a glob matches the full command. The rules of `--allow` and of each config file are 1 set, with deny before ask before allow. | `22-permissions-and-safety.md` of its guide |
| Grok Build 1.0.122 | "Sandbox mode is off by default". | `18-sandbox.md` of its guide |
| Mistral Vibe 3.2.7 | `VIBE_TOOLS__BASH__ALLOWLIST_EXTRA='["<program> exec"]'` ran the command form, with `-p` and in a pane. With no variable, Vibe refused the call. | live (the refusal: `-p`) |
| Mistral Vibe 3.2.7 | An entry matches the same command, or a command that starts with the entry and a space. | `_matches_pattern` in `vibe/core/tools/builtins/bash.py` |
| Mistral Vibe 3.2.7 | The variable adds to the lists of `~/.vibe/config.toml` and of the project file. | `_merge_allowlist_additions` in `vibe/core/config/builder.py`, run with 3 sample files |
| Mistral Vibe 3.2.7 | A `.vibe/config.toml` in the agent folder hides the file of a parent folder, with its `denylist`. | `_discover_config_file` in `vibe/core/config/layers/project.py` |
| Mistral Vibe 3.2.7 | The setting `experimental_enable_sandbox` is off by default. | `vibe/core/config/vibe_schema.py` |
| Antigravity CLI 1.6.5 | `agy --settings '<json>' -p "/permissions"` shows the rules of `--settings` in the scope `global`. A `deny` rule in `--settings` refused the command. | live |
| Antigravity CLI 1.6.5 | A rule has a word border: `agy --settings '{"permissions":{"allow":["command(<program> pr)"]}}' --mode accept-edits -p ...` ran `<program> pr list`, and it refused `<program> projects list`. | live |
| Antigravity CLI 1.6.5 | In its sandbox, a command does not reach the tmux socket. With `BypassSandbox: true`, it does. | live |
| Antigravity CLI 1.6.5 | NOT PROVED: if the `permissions` of `--settings` add to the `permissions` of `settings.json`, or replace them. So Loopness gives the rules of the person too. | — |

The live check of SC623 used the built program and a temporary project, with 1 agent on each CLI. Each agent ran `loopness info`, then the command form with `loopness exec`. No CLI asked a question for these 2 commands. The settings files of the 5 CLIs in the home folder did not change.

| CLI | The mode | The 2 commands | A command with no rule |
|---|---|---|---|
| Claude Code 2.1.358 (the Architect) | `--permission-mode default` | no question. `loopness exec` had `--agent <service>`: the Architect is not a service | `loopness projects`: "Do you want to proceed?" |
| Codex 0.179.0 | the default | no question | not checked |
| Grok Build 1.0.122 | auto-review, from the settings of the person | no question: "allow" after 4 and 6 ms in its event log | `loopness projects`: "allow" after 3243 ms, from the automatic review, not from a rule |
| Mistral Vibe 3.2.7 | `-p --approval-policy ask` | no question | see below |
| Antigravity CLI 1.6.5 | `--mode accept-edits` | no question. So the effect of an `allow` rule of `--settings` is proved | `loopness projects`: "Run this command?" |

- **Claude Code:** the start command had `--strict-mcp-config` too, because the home folder of the check has an `.mcp.json` file and Claude Code asked about it.
- **Mistral Vibe:** the variable was in the environment of its pane, with the 14 commands. The 2 commands ran with `-p`, not in the pane: the pane showed the sign-in screen before the first turn. `~/.vibe/config.toml` of the check has the entry `loopness`, so this run does not prove the effect of the variable. The first table does.
- **Mistral Vibe, the sign-in screen:** it can also come directly after the start. In 1 run, it came between the look of `loopness send` at the screen and the Enter. Then Enter started the sign-in, with the screen "Switching to Mistral account sign-in" and the footer "Enter open  c copy  Esc cancel". Now `loopness send` looks again directly before each Enter (SC645), and `Enter open` is a mark of a dialog (SC652).
- **Codex, a variable in an argument:** `loopness capture "$LOOPNESS_AGENT" 3` got no rule, and the sandbox blocked the tmux socket ("Operation not permitted"). `loopness capture codexsvc 3` passed. So the skills write the name of the agent in the command.

## The questions of Codex and the tools (2026-12-30)

The checks ran on macOS with tmux 3.7c, on private tmux servers and in a temporary project. "source" is the source of Codex 0.179.0 (`rust-v0.179.0`).

| CLI | Fact | Source |
|---|---|---|
| Codex 0.179.0 | It uses a `prefix_rule` only when it can read each word of the command as plain text. It cannot read a `\` outside quotes or an escape in double quotes. So `loopness exec sh -c '…'\''…'\''…'` with `require_escalated` gave the dialog "Would you like to run the following command?", also with a rule `allow` (Loopness 0.8.1). | `try_parse_word_only_commands_sequence` in `codex-rs/shell-command/src/bash.rs`, live |
| Codex 0.179.0 | In a word, it refuses these unquoted characters: `{ } * ? [ ] \ ~ ^ # $` and the backtick, and `=` at the start. | `is_literal_word_or_number` in `bash.rs` |
| Codex 0.179.0 | The input of `PermissionRequest`: `tool_name` is `Bash`, `tool_input.command` is the raw text, `tool_input.description` is the justification of the model, and `tool_input.sandbox_permissions` is `require_escalated`. `tests/fixtures/hooks/codex.jsonl` has a recorded input. | `permission_request_payload` in `codex-rs/core/src/tools/approvals.rs`, live |
| Codex 0.179.0 | A network question also has `Bash`, with the description `network-access <target>`. | the same function |
| Codex 0.179.0 | A hook of `-c hooks=…` can answer `allow`: the command ran with no dialog. Any `deny` wins, and the exit code 2 with a text on stderr is a `deny`. | `codex-rs/hooks/src/events/permission_request.rs`, live |
| Codex 0.179.0 | An `allow` of the hook wins over a rule `prompt` of the person. So Loopness looks at the rules files of the person before it answers. Codex reads the `*.rules` files of each config folder. | `policy_files` and the approval code in `codex-rs/core/src/exec_policy.rs` |
| Codex 0.179.0 | A rule looks at the first words only: `docker compose -f x.yml down` and `tmux -L x kill-server` match `allow`. The 7 `ask` forms give `prompt`. | `codex execpolicy check` |
| Codex 0.179.0 | The model can select the shell of a command, and the hook input does not tell the shell. LIMIT: if PowerShell is on macOS or Linux, it reads quotes in a different way than the reader of Loopness. We accept this: an agent can already run each program with `loopness exec`. | source |
| Antigravity CLI 1.6.5 | With `allow = ["command(ps)"]` and `ask = ["command(ps -p)"]`, `ps -x` ran and `ps -p 1` needed a permission. So an `ask` rule wins over an `allow` rule. | live |
| Grok Build 1.0.122 | It has `--allow` and `--deny`, and no `--ask`. `GROK_CONFIG` ignores `permission`. `[permission]` of `~/.grok/config.toml` has the lists `deny`, `ask` and `allow`, and they win in this order. | `05-configuration.md` and `22-permissions-and-safety.md` of its guide, live |
| Mistral Vibe 3.2.7 | Its own deny list has `tmux`, and it reads the deny list first. | `_get_default_denylist` in `vibe/core/tools/builtins/bash.py` |
| Mistral Vibe 3.2.7 | `sensitive_patterns` of its `bash` tool (default `["sudo"]`) asks before a command, and it wins over the allow list. It compares only the first word: `docker` works, and `git push` has no effect. An own `sensitive_patterns` or `denylist` replaces the default list. | `_is_sensitive` and `_is_unconditionally_allowed` in `bash.py`, and a run of this code |
| tmux 3.7c | `#{pane_start_path}` is the folder of `-c`, also after `respawn-pane -c`. When this folder is a link, the text is the path of the link, and `#{pane_current_path}` is the real folder. For a pane that does not exist, the text is empty and the exit code is 0. | live |

How the shells read a command (the reader of `src/agentcli/shell.rs`), checked with programs that only print their arguments:

| Shell | Fact |
|---|---|
| bash 3.2.57 (`sh` and `bash` of macOS) | It knows no heredoc in a `$( … )`. It counts the parentheses and the quotes of the text to find the `)`. With the text `a ) "; curl x; "` or `one ) two`, then `curl x` in backticks, it ran `curl x`. With 1 apostrophe that has no pair, it gave a syntax error and ran nothing. |
| zsh 5.9 | It reads `=git` and `''=git` as the path of `git`. |
| bash 3.2.57, zsh 5.9 and dash | `git log x 2<<'E' rm` gives the words `log`, `x` and `rm`: the `2` is the number of the input. |
| bash 3.2.57 and 5.2.37, zsh 5.9 and dash | In 13,500 runs of random texts that the reader accepts, no shell ran a command that the reader did not give. |

The live check used the built program:

| CLI | The commands | Result |
|---|---|---|
| Codex 0.179.0 | the command of SC653, and `git commit` with a heredoc | no dialog, and the hook answered |
| Codex 0.179.0 | `docker volume rm <no such name> 'a'\''b'` | the dialog, answered with Esc |
| Claude Code (`-p --permission-mode default`, with the start arguments of Loopness) | `git status`, `docker ps` | no refusal |
| Grok Build 1.0.122 and Antigravity CLI 1.6.5, in their panes | `git status`, `docker ps` | no question |
| Mistral Vibe 3.2.7 (`-p --approval-policy ask`, with the variable of Loopness; its pane showed the sign-in screen) | `git status`, `docker ps` | both ran. With no variable, Vibe refused `docker ps` |

## Instruction files, skills and features (2026-12-12)

Session S7a checked these facts with the installed versions: Claude Code 2.1.346, Codex 0.172.0, Grok Build 1.0.106, Mistral Vibe 3.1.5, Antigravity CLI 1.5.29. The live checks ran in the print mode of each CLI, in a probe folder with an `AGENTS.md`, a 1-line `CLAUDE.md` (`@AGENTS.md`), a skill in `.claude/skills`, and the link `.agents/skills` → `../.claude/skills`. A prompt asked for a word of `AGENTS.md` and for the skills, with no tool.

| Fact | Source |
|---|---|
| Claude Code: a `CLAUDE.md` with the line `@AGENTS.md` loads `AGENTS.md`. With no `CLAUDE.md`, Claude Code does not read `AGENTS.md`. | live (with no tool) |
| Claude Code does not load an instruction file from a folder that looks like the scratchpad of a session (`claude/s/<12 digits>/scratchpad`). Its debug log says so. A check must use a different folder. | live (`--debug-file`) |
| Claude Code: a skill of a real `.claude/skills` folder starts with `/<name>`. | live |
| Claude Code: `--settings '{"permissions":{"allow":[…]}}'` lets the commands of the rules run with no question. `Bash(loopness send *)` and `Bash(loopness board:*)` both match, also a command with no argument (`loopness info` matches `Bash(loopness info *)`). A command with no rule (`loopness exec api ls`) gets no approval in the default mode. | live (`--permission-mode default`) |
| Claude Code: the rules of `--settings` add to the rules of the person: a rule of `.claude/settings.local.json` of the folder and a rule of `--settings` both applied in 1 session. | live |
| Claude Code: the tools `EnterPlanMode` and `ExitPlanMode` (the plan step; the person approves the plan in a dialog), `AskUserQuestion` and `Agent` (subagents). | live (the tools of an interactive session) |
| Codex, Mistral Vibe and Antigravity CLI read the `AGENTS.md` of the folder, and the skills of `.agents/skills` when it is a link to `../.claude/skills`. | live |
| Grok Build reads `AGENTS.md` and `CLAUDE.md` of each folder from the git root to the working folder, in a trusted folder. It does not read a folder that git ignores. | live (`grok inspect`) |
| Grok Build shows a skill of `.claude/skills` as `[claude] [disabled]`. With the link `.agents/skills`, the skill is a project skill. | live (`grok inspect`) |
| `/clear` starts a new conversation in each CLI. Codex: "clear the terminal and start a new chat". | program text (Codex, Grok Build, Vibe), live (Claude Code, Antigravity CLI: S3) |
| Codex: the tool `spawn_agent` (subagents). Only the person can start Plan mode: "explicit user input can enter Plan mode". | live (the tool list), program text |
| Grok Build: the tools `enter_plan_mode`, `exit_plan_mode`, `ask_user_question` and `spawn_subagent`. | live (the tool list) |
| Mistral Vibe: the tools `ask_user_question` and `task` (a subagent), in `vibe/core/tools/builtins/`. Vibe has no plan tool. | program text |
| Antigravity CLI: the tools `ask_question` and `invoke_subagent`. Plan is a start mode (`--mode plan`), not a tool of the agent. | live (the tool list), help |
| Claude Code: when a `CLAUDE.md` of a parent folder imports a file outside the working folder (for example the `@AGENTS.md` of a service at the project root, for the Architect in `.loopness/the-architect`), Claude Code asks 1 time at the start: "Allow external CLAUDE.md file imports?". The `@AGENTS.md` of the working folder itself is not an external import. `loopness send` sees the question as a dialog ("enter to confirm"). | live |
| The shell tool of each CLI, for the features "a background command" and "outside the sandbox": Claude Code `Bash` has `run_in_background` and `dangerouslyDisableSandbox`. Codex `exec_command` has `yield_time_ms` and `sandbox_permissions` (`use_default` or `require_escalated`) with a `justification`, and `write_stdin` reads a running command. Grok Build `run_terminal_command` has `block_until_ms`, and `get_command_or_subagent_output` reads a running command; it has no parameter for the sandbox. Antigravity CLI `run_command` has `WaitMsBeforeAsync` and `BypassSandbox`, and `manage_task` acts on a running task. | live (the tool list of each CLI, 2026-12-12) |
| Mistral Vibe 3.1.5: the shell tool `bash` has only `command` and `timeout` (`BashArgs` in `vibe/core/tools/builtins/bash.py`): no background command and no sandbox parameter. | program text |

## gh 2.100.0 (2026-12-12)

The git skills of a service use these commands of `gh`. Each flag is in the help of the installed version.

| Fact | Source |
|---|---|
| `gh pr create --base <branch> --head <branch> --title <text> --body-file <file>`. | help |
| `gh pr merge <number> --merge --delete-branch`: `--delete-branch` deletes the local and the remote branch after the merge. | help |
| `gh pr view <number> --json <fields> --jq <expression>`, and `gh api <path> --jq <expression>`. | help |
| `gh auth login --hostname github.com --web` opens the login in a browser. | help |
