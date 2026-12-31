# Changelog

## 0.9.0 — 2026-12-31

- **Codex does not ask for a command of the loop with an apostrophe.** Codex cannot read a quoted script with `'\''`, so it asked also for a command with an `allow` rule, and the loop stopped. Now the hook of Loopness reads the command and answers in place of you. It answers only when each command in the text has an `allow` rule. The 1 exception is a `cat` that only prints the text of a message. A form that it cannot read with certainty still gives the dialog, and your own `prompt` and `forbidden` rules win (SC653 to SC665).
- **The tools `git`, `gh`, `docker`, `tmux` and `ps` run with no question in each CLI.** Claude Code, Codex and Antigravity CLI still ask before `docker volume rm`, `docker volume prune`, `docker system prune`, `docker compose down`, `gh repo delete`, `tmux kill-session` and `tmux kill-server`. Loopness cannot give Grok Build and Mistral Vibe a rule that asks before 1 subcommand: they get `git`, `ps` and only named subcommands of the other tools, and Mistral Vibe gets no `tmux` (SC666, SC667). The effect: in Codex, these commands run outside the sandbox, so an agent can reach each file of your account. A rule is no permission to commit, push or merge: the ship rules apply. The guide tells how you get the question back ([The commands with no question](https://github.com/Askpilot-AI-Number/loopness/blob/main/docs/guide/clis.md#the-commands-with-no-question)).
- Run `loopness update` after the installation, then start each running Codex pane again: Codex reads its rules only at its start.
- In your own catalog file, a CLI has the new optional keys `tools` and `no_tools`, `[clis.rules]` has `ask_line`, and there is the new optional table `[clis.approval]`. Your own `allow` lists keep their effect: that CLI gets no rule for a tool (SC668).

## 0.8.1 — 2026-12-30

- Loopness does not press Enter in a dialog that comes after the text of a message. Before, `loopness send` looked for a dialog only before the text, and its Enter came up to 5 seconds later: it could approve a command that nobody read. Now Loopness looks again directly before each Enter, also in `loopness broadcast`, in the messages of the board and in the first message of a session. With a dialog, `loopness send` gives the exit code 3, and the message does not count as delivered (SC645 to SC651). Run `loopness update`: the skills `delegate`, `shiploop` and `communicate` tell the agents the new meaning of the exit code 3.
- Loopness knows the second sign-in screen of Mistral Vibe, "Switching to Mistral account sign-in", and types nothing into it (SC652).

## 0.8.0 — 2026-12-30

- A new Codex pane takes its first message. With some models, for example `gpt-6.3-astra`, Codex shows moving dots in its empty input line for about 16 seconds. Before, Loopness read the dots as your text: `loopness send` gave the exit code 4, and a review part got `error: the prompt did not arrive (send exit 4)` (SC612 to SC614).
- `loopness pane open`, `loopness reviewer open` and the start of a review part say that a CLI is ready only when its input line is empty for the full start time. Before, a text in the input line was ready too (SC615, SC616).
- When a review part has an error and you send its prompt by hand, the review goes on with that part. The review box and `loopness review status` show `running`, the runner waits for the part, and `PARTS DONE` has its findings. Before, the part stayed `error` until the review closed (SC617 to SC620).
- A review part that wrote its complete findings gives these findings, also after an error or a timeout (SC621).
- `loopness review status` says `1 finding`, not `1 findings`.
- Loopness knows the screen "Sign in with your Mistral account" of Mistral Vibe. It types nothing into it: `loopness send` gives the exit code 4 (SC622).
- In your own catalog file, `[clis.screen]` has the new optional key `decoration`: the characters that a CLI draws in its empty input line (SC612).
- Each AI agent CLI runs the commands of the loop with no question. Before, only Claude Code and Codex did: Grok Build, Mistral Vibe and Antigravity CLI asked you for each `loopness` command (SC623 to SC625).
- **`loopness exec` runs with no question too, in each CLI.** The agents run each check with it. The effect: an agent can run each shell command with no question, and in Codex this is outside the sandbox. A `deny` rule of yours for a different command does not see the command inside `loopness exec`. You can change the rules of a CLI in your own catalog file ([The commands with no question](https://github.com/Askpilot-AI-Number/loopness/blob/main/docs/guide/clis.md#the-commands-with-no-question)).
- Your own permission rules stay. For Antigravity CLI, Loopness reads your `allow`, `ask` and `deny` rules and gives them together with its own. It never writes your file (SC626).
- Run `loopness update` after the installation: it writes the new rules file of Codex, and the `AGENTS.md` blocks tell each agent the form of a `loopness` command that runs with no question (SC629).
- In your own catalog file, a CLI has the new optional key `rule_forms`. `[clis.settings]` has the new optional keys `permissions` and `person_settings`, and `[clis.start]` has `allow` and `env`. Your lists `allow` and `allow_architect` of version 0.7.1 keep their effect. A `[clis.rules]` with no list now gets the common list (SC627).
- **No limit of the reviews.** The Architect can open a reviewer for each service at the same time, and each review part starts as soon as it can. `limit` and `part_limit` of `[reviewers]` in `loopness.toml` have no effect now: you can remove them. The start of a session tells you when they are there. `loopness reviewer list` starts with `Reviewers: 2`, not `Reviewers: 2 of 3` (SC630 to SC632). Run `loopness update`: the skill `delegate` tells the Architect the new rule.
- A review starts also when the window has no space for its box. Before, `loopness reviewer open` gave an error, and the hidden window of the reviewer stayed. A session with such a review comes back too (SC634, SC635).
- **The gates wait for each other.** The new key `gate_limit` of `[reviewers]` is the most gates of your computer that run their tests at the same time, in all your projects. The default is 2, and 0 turns the queue off. The review box, `loopness review status` and `loopness review wait-gate` tell when a gate waits. The wait does not count in the time of the gate or of a review part, and it gives no `REVIEWER IDLE` (SC636 to SC641).

## 0.7.1 — 2026-12-25

- The board does not lose a message to the Architect any more. When the input line of the Architect has your text, when its pane waits for you, or when it has no pane, the message waits. The board tries again each 5 seconds, also after a stop and a start of the session, until the Architect gets the message or until it is not true any more. Before, the board sent `CHECKS PASSED`, `MERGED`, `COMMITTED` and `REVIEWER IDLE` 1 time only (SC598 to SC603, SC605).
- The section `WAITS` shows such a message with the row `architect  1 message waits`. A click shows the cause and the next step, and the button `Go to the pane`. The popups of a pull request and of a stuck reviewer say that the Architect got a message only after the delivery (SC604).
- `loopness send` and `loopness broadcast` read a Claude Code with queued messages correctly. Before, they gave the exit code 3 for a message that was in the queue (SC606).
- Loopness does not write its state files through a symbolic link any more. A cloned repository can have such a link in `.loopness/state/` or in a review folder. Before, the start of a session could empty a file outside the project, or add text to it. Now Loopness removes the link, makes its own file, and writes 1 line into the loop log. It does not change a linked folder, `CLAUDE.md`, `AGENTS.md`, `loopness.toml`, the skills or your files in `~/.config/loopness/` (SC607 to SC611).

## 0.7.0 — 2026-12-24

- The board shows what it waits for. The new section `WAITS` above `SERVICES` has 1 row with a moving loader for the pull request of each service with a `pr` task, for example `PR 83: 15 of 21 checks`, and for the commit of each service with a `ship` task. With no wait, the section does not show (SC583 to SC586, SC589 to SC591).
- A click on a row of `WAITS` opens a live popup. It shows each check of the pull request with its result and its time, and the button `Open on GitHub`. For a commit, it shows the folder and the number of the uncommitted files (SC587, SC588).
- The board finds a stuck reviewer. When a reviewer is idle for 30 minutes with no `REVIEW COMPLETE`, and nothing works for its review, the Architect gets the message `REVIEWER IDLE` 1 time. `WAITS` shows a red row, and its popup has the button `Go to the pane`. The new key `idle_minutes` in `[reviewers]` changes the time, and 0 turns the check off. Run `loopness update`: the skill `delegate` tells the Architect what to do (SC592 to SC596).
- The review box always gets the height of its rows. Before, it tried 1 time, and after an error of tmux it kept 1 row, for example only `lead        starting`. Now it tries again each second. When you change its height with the mouse, it gets its height again: minimize it to make it small. The box also stays below its service: before, it could move back to a wrong place directly after `loopness reviewer open` (SC597).

## 0.6.1 — 2026-12-23

- `loopness --stop` works directly after a start. Before, a stop, a second start, `loopness pane list` and `loopness send` could say that the session is of a different project. A stop in the middle of a restore keeps the workspace of before (SC574).
- The workspace of a stop is the last one. Before, the watcher of the workspace could write an older state after `loopness --stop` or after the red button, and the next start then lost a pane (SC575).
- `loopness send` and `loopness broadcast` read a skill call in the form of each CLI of the catalog, for example `$teamwork` of Codex and `/teamwork` of Claude Code, and they type the form of the recipient. The check of the uncommitted files, the ship rules and the review numbers use the same rule. Before, they did not know `$teamwork` as a dispatch (SC576, SC577).
- A command with a closed output, for example `loopness board list | head -1`, does its full work and prints no error. Before, it stopped with the exit code 101. An output that Loopness cannot write, for example to a full disk, gives an error text and the exit code 2, and the command still does its work (SC578).
- On macOS, the runner of a review in parts mode does not wait for the end of the gate before it starts the parts (SC579).
- A popup that is higher than the terminal scrolls with the mouse wheel, Page Up, Page Down, Home, End and the arrow keys, and its buttons always show. A row above the buttons shows the number of the lines above and below. Before, the popup cut its last rows, for example the efforts of the CLI popup in a terminal of 80 x 24 (SC580 to SC582).
- The popup of a question shows its full text. Before, it cut the question and its detail after 4 lines each (SC582).

## 0.6.0 — 2026-12-22

- The new default model of Claude Code is `claude-opus-5-6`, with the effort `high` as before. It applies to each agent on Claude Code whose config names no model. A config with `claude-opus-5-5` keeps that model (SC560).
- If a `models` list of your own catalog file does not have the default model of Loopness, and the entry has no `default_model`, the first model of your list is the default. Before, a config with no model then gave an error (SC563).
- The popup of the board and `loopness init` offer the Grok Build and Mistral Vibe models of your account, as for Codex. Loopness reads them from `~/.grok/models_cache.json` and `~/.vibe/model_catalog_cache.json`. A model that the CLI hides is not in the popup, and it stays valid in `loopness.toml`. With no such file, Loopness uses its fixed list (SC556 to SC559).
- Mistral Vibe hides some models of its list for an account, and it does not start with them. Loopness reads these names from `~/.vibe/experiment_eval_cache.json`, and it does not offer the models (SC562).
- The popup of the board and `loopness init` offer the Antigravity CLI models of your account. The board runs `agy models` 1 time a day in the background, with your login of Antigravity CLI, and it keeps the list in `~/.config/loopness/model-lists/`. `loopness init` runs the command when there is no list, and it waits 5 seconds at most. A failed run keeps the list from before. `LOOPNESS_MODEL_CHECK=0` stops the runs (SC564 to SC569).
- In your own catalog file, the new table `[clis.model_command]` gives the model command of a CLI and the form of its output. A `models` list with no such table turns the command of that CLI off (SC564).
- The fixed lists have new models: `claude-opus-5-6` and `claude-sonnet-5-6` for Claude Code, `mistral-5-0-flash` and `mistral-5-0-nano` for Mistral Vibe, and `gemini-helium` for Antigravity CLI. No model goes away (SC560).
- In your own catalog file, `[clis.model_cache]` has the new keys `newest` and `hidden` and the new table `filter`. A key can be a path, for example `info.hidden`, and `id` is optional. The keys of 0.5.0 stay valid (SC561).
- The CI job `mutants` of Loopness tests the change of its pull request also when the merge comes before its shards start. Before, the diff was then empty, and the job passed with 0 mutants. Now an empty diff fails the job. The new workflow `mutants.yml` runs the mutants of a merged pull request: a person starts it by hand with the merge commit (SC570 to SC573).

## 0.5.0 — 2026-12-22

- The Codex model list of the binary has no `gpt-5.6-terra`: Codex retires it on 2026-12-23. This list applies when Codex has no model cache. A config with that model then gives an error: name an other model, for example `gpt-6-luna` (SC81, SC426, SC428).
- `loopness init` asks for the ship way: `Who commits and merges after SHIP?` with `person`, `ask` and `auto`, directly after the questions of the git flow. The default is the value of `loopness.toml`, else `person`. An answers file gives it as `ship` in `[git]`. init writes the line `ship = "<value>"` in `[git]`, also for `person`, and it keeps the comment of the line (SC546 to SC548).
- `loopness --ship <person|ask|auto>` gives 1 session its own ship way, at a start, at a restore, or with a session that runs. `loopness.toml` does not change. While the session runs, `loopness info`, a ship dispatch, `loopness board set <id> pr` and `loopness pr merge` use the value of the session. `loopness info` then also shows `ship of loopness.toml: <value>`. A stop removes the value. `--ship` with `--work` gives the exit code 2. A session of a different project with the same name gives no value (SC549 to SC555).
- The skill `shiploop` of the Architect tells that only the person changes the ship way, and the skill `loopness-init` names the question of init.
- The "needs you" icon: the right end of the title line of the board shows the number of the panes that wait for you, bright red with 1 pane or more and grey with 0. The reviewers and their parts in the hidden windows count too. A click shows the list of these panes, and a click on a row goes to the pane. The icon needs tmux 3.7 or newer (SC538 to SC545).
- The board reads the state of the panes each 2 seconds, also while the mouse moves on it. Before, a movement of the mouse could make a read 2 seconds later (SC539).

## 0.4.0 — 2026-12-21

- The ship loop: the agents can commit and merge the `SHIP` work through a pull request. The new key `ship` of `[git]` in `loopness.toml` selects the way: `person` (you commit, the default and the way of before), `ask` (the Architect asks you after `SHIP`) or `auto`. The loop needs GitHub and `gh` (SC438, SC455).
- The Architect sends `/shiploop tasks/<bundle>/` to the service. The service runs its checks, commits, pushes a feature branch, opens 1 pull request and reports `PUSHED`. `loopness send` types this message only from the Architect, with `ask` or `auto`, outside a work, for a service with its own repository and a `SHIP` task (SC439 to SC445, SC462).
- `loopness send` and `loopness broadcast` refuse `/gitpush`, `/gitbranchpush`, `/gitpr` and `/gitbranchpr` from an agent, with each value of `ship`: only a person starts these skills. The new exit code 7 tells that the ship rules refused a message (SC443, SC459).
- The board has the new yellow status `pull request`. The board reads the pull request of such a task, and it tells the Architect when the checks passed, when a check failed, when the pull request has no check, and when you merged it (SC446 to SC451, SC457, SC458, SC460, SC463, SC464).
- `loopness pr status` and `loopness pr merge` are the commands of the Architect for the pull request of a service. `pr merge` merges with a merge commit, and it refuses when a check failed or still runs (SC452 to SC456, SC461, SC465).
- The new skill `shiploop` of the Architect runs the loop: the question of `ask`, the fix rounds after a failed check (3 rounds at the most), and the merge. The new skill `shiploop` of a service does the git steps. The instruction files, `delegate`, `product`, `development-workflow` and `loopness-init` tell the agents about the ship loop (SC183, SC466).
- The Architect runs `loopness pr` with no question in Claude Code and Codex (SC179).
- The board shows the branch and the path of the folder of each service below its row. The board of a work also shows the branch and the path of each worktree. A branch is dark yellow or dark green when the main session or the session of the work has a pane of the service. The service list has half of the board pane at most: then its services scroll with the wheel (SC500 to SC511).
- The popup of the board shows the full name of each effort level, for example `persistent`. The effort row continues on the next row when its buttons do not fit. No effort name gets cut (SC435 to SC437).
- The workspace: Loopness keeps the state of each session in `workspace.json` of its state folder, and it updates the file in 2 seconds or less after a change (SC467, SC469). It writes no workspace of half a start, and 1 session has 1 watcher (SC483, SC493, SC494).
- `loopness` with no session that runs restores the stopped session: each pane at its place, the board, the zoom and the focus, and each CLI in its CLI session of before. This works in the main session and in each work, also after a reboot, and in a terminal of a different size (SC467 to SC470, SC474, SC476 to SC478, SC481).
- The hook of each CLI keeps the ID of its CLI session in the pane. `[clis.resume]` of the CLI catalog has the key of the ID and the resume arguments of Claude Code, Codex, Grok Build, Mistral Vibe and Antigravity CLI. A subagent does not change the ID (SC468, SC482, SC490). A resumed Codex keeps your own writable roots (SC492).
- `loopness --new` starts a new session and forgets the workspace. When the session runs, it gives the exit code 2 (SC471).
- A pane or a CLI session that cannot come back does not stop the restore: Loopness shows 1 note for each. A layout that cannot come back gives 1 note too (SC512). A workspace that Loopness cannot read gives a new session, and the file stays as `workspace.unreadable.json` (SC472, SC473, SC479).
- After a restore, the Architect gets `RESTORED <session>: <agent>, <agent> worked at the stop.` when agents worked at the stop. The skill `delegate` tells it to look at their panes and continue the loop (SC475).
- The restore brings each reviewer back: its hidden window, its review box and its parts, each CLI in its CLI session, with the services, the time, the report and the scheduled close of before (SC525 to SC527, SC529, SC530, SC533).
- A review in parts mode that ran at the stop continues after the restore. A complete part keeps its result, and a gate that ran starts again. Each part that worked gets 1 message to continue, and its time limit starts again. The part limit applies after a restore too (SC528, SC531, SC534). In `RESTORED`, a part has the name `<reviewer>/<part>`. A review whose folder or state is not correct does not continue: the reviewer comes back with a note (SC535).
- The runner of a review ends with its session, and it stops its gate. Before, it lived after a stop, and it wrote an error into the state of the review (SC532).
- A CLI that ends at once does not close the hidden window of a reviewer or a part (SC531).
- `loopness --stop` and the popup of the red button of the Architect tell that the next `loopness` restores the session (SC480).
- `loopness` offers a newer version when it starts a session in a terminal. `y` runs the installer of the new release, and the session starts with the new program. For a program of Homebrew or of cargo, it shows the update command. The check waits 3 seconds at most, and `LOOPNESS_VERSION_CHECK=0` stops it (SC517 to SC524).
- The CI job `mutants` of Loopness fails on each missed mutant, also when a timeout occurs in the same job, and its log names each missed mutant and each timeout. The new job `mutants-baseline` runs the tests with no mutant first: if a test fails, the `mutants` jobs do not start (SC513 to SC516).

## 0.3.3 — 2026-12-20

- The popup of the board and `loopness init` offer the Codex models of your account. Loopness reads them from the file in which Codex keeps its model list (`~/.codex/models_cache.json`). Each model of that file is valid in `loopness.toml`, also a model that Codex hides. With no such file, Loopness uses the models of its catalog, as before (SC422 to SC430).
- A `models` list for Codex in your own catalog file `~/.config/loopness/clis.toml` turns off the list of the account. Remove the list to use the models of your account.
- The model row of the popup continues on the next row when its buttons do not fit. No model name gets cut (SC431).
- The popup keeps the model of the agent, also when the CLI does not list it now (SC427, SC433). `loopness init` with no terminal keeps it too (SC432).
- A board that runs reads the model list of the account again, so a new model shows with no new start of the session (SC423).

## 0.3.2 — 2026-12-20

- The commands that only Loopness and its agents use are not for a person now. A person who types one gets an error, and the command changes nothing. The help and the documents show only the commands of a person, and the command reference has them in 2 groups: the main commands and the helper commands (SC404 to SC421).
- After the update, stop each session that runs with `loopness --stop`, and start it again with `loopness`. The cause: a session from before the update starts the new program in the old way, and the new program refuses it. Then the buttons of the title lines and the clicks on a service in the board do not work.

## 0.3.1 — 2026-12-19

- The 3 bars of the logo have the height of the `L`. They have the form of the icons in the title line of a pane: narrow, with more space. This is the same in the banner of `loopness`, `install.sh` and `uninstall.sh`, and in the title of the README (SC400). The banner of 5 rows needs 77 columns (SC379).
- The README starts with the description of Loopness, then 5 badges. The new coverage badge shows the line coverage of `main`: the Quality workflow writes the number to the branch `badges` (SC401 to SC403).
- `loopness init` asks for the GitHub repository of each new service: no, private or public (SC395 to SC399). So 1 run can make a private `api` and a public `web`.
- An item of `new_services` in an answers file can be a table with its own answer: `{ name = "web", github = "public" }`. The keys `github` and `visibility` of `[init]` are the default of the other items. An answers file with only names works as before.
- `github = true` in an answers file needs gh only when 1 or more new services get a repository.
- The Architect sends work to a service whose only uncommitted files are the setup files of Loopness, with no question to you. After `SHIP`, it tells you to commit these files in their own commit. `loopness send` did not change.

## 0.3.0 — 2026-12-19

- `loopness init` asks its questions in a form (S15): 1 question at a time, with the answers to select and a way back (SC388 to SC392). The last page has all the answers. A changed answer asks only the questions that depend on it again.
- The question `Apply this plan?` is a bar over the full width (SC394). The question of a work for its sync uses it too.
- `loopness` with no project, and `loopness update` with a file that you changed, ask in the same form.
- The new services of init are 1 list. 1 question makes the GitHub repositories of all of them: no, private or public.
- A terminal that cannot show the form gets an error that names `--answers FILE`: `TERM=dumb`, or an output that goes into a pipe (`loopness init | tee log`). `--answers FILE` and a run with no terminal did not change.

## 0.2.0 — 2026-12-18

- The look of the commands in a terminal (S14, decision D27): the Loopness banner, then the version and the command, then the output with a few colors. Green `✓` is OK, yellow `•` is a note, and red `✗` is a problem. A long line breaks between 2 words. `--help`, `--version` and the errors have the same look (SC377 to SC383).
- With a pipe and in the pane of an agent, the output of each command is the same plain text as before. `NO_COLOR` gives the look with no color, and `TERM=dumb` gives plain text.
- `install.sh`: the new install command. It runs the installer of the newest release, and it shows the result and the next steps (SC384 to SC386). The installer of `dist` still works.
- `uninstall.sh` has the same look (SC387). With a pipe, its lines have the form `Changed: ~/.zshrc`.
- The documents: the README starts with "How to install" and "How to use". The new page `docs/guide/how-to-use.md` has the full procedure for each case.

## 0.1.0 — 2026-12-18

- The repository: the cargo skeleton with `loopness --version` and `loopness --help`.
- The documents: README, roadmap, architecture, the rules of the repository.
- The leak scan (`scripts/scan.sh`), its pre-push hook, and CI on Linux, macOS and Windows.
- `loopness doctor`. It checks the system, the tools, the git user, the GitHub account, Docker, the AI agent CLIs and the services of the project. It shows the install command of a missing tool. It changes nothing.
- The catalogs `assets/catalog/clis.toml`, `tools.toml` and `languages.toml`. The binary holds each file of `assets/`.
- The project config `.loopness/loopness.toml`, the lock file `.loopness/loopness.lock`, the render of a template and the sync with the lock rules (library only: `init` and `update` come in S2).
- The `Mux` trait with the tmux backend, and a test harness with a private tmux server and a fake AI agent CLI.
- `loopness init`. It asks for the project name, the git flow, the GitHub owner, the services, the exec mode of each service and the AI agent CLI. It can install a missing tool, and it can make a new service with `git init` and a GitHub repository. `--answers FILE` gives the answers, and `--dry-run` shows the plan only.
- The new keys of `loopness.toml`: `[git]`, `[vcs]`, `[agents]`, and `exec` and `container` for each service. Loopness keeps the comments of the person when it writes the file.
- The project registry, and `loopness projects`.
- `loopness update` and `loopness diff`: the managed files of the project.
- `loopness service add|list|remove`, `loopness info` and `loopness where AGENT`.
- The data of the 5 AI agent CLIs in `clis.toml`: the models, the efforts, the start command, the hook events, the status line and the screen marks. `docs/cli-checks.md` has each fact with its version and its date.
- A local CLI catalog `~/.config/loopness/clis.toml`: add a CLI, or change the values of a CLI.
- `loopness hook <cli>` and `loopness statusline <cli>`: they set the state, the number of prompts, the wait mark and the model of an agent pane, in about 5 ms.
- The hook files of Grok Build, Mistral Vibe and Antigravity CLI. `update` and `init` write them, keep the hooks of the person, and add them to `.git/info/exclude`.
- `loopness model AGENT`, and the model and effort questions of `init`. Each agent can have its own CLI, model and effort.
- `loopness`: it starts the tmux session of the project with the Architect pane, or attaches to it. `--project NAME`, `--no-attach` and `--stop`. 2 projects have 2 sessions on the same Loopness tmux server.
- The title line of each pane: the agent, its CLI and its model.
- At the first run of a project, Loopness types `/loopness-init` into the Architect pane after the input line of its CLI shows. It types nothing while the CLI asks a question. The skill comes in S7b.
- `loopness pane open|close|list`. The pane of an agent runs its AI agent CLI. A new pane goes to a new column at the right, or to the bottom of the column with the fewest panes. The other panes keep the ratio of their sizes.
- `loopness position` and `loopness grid save|show|apply|undo`.
- Loopness needs tmux 3.2 or newer. `doctor` shows a `fail` line for an older tmux.
- The buttons of the title line (tmux 3.7 or newer): close, minimize, zoom and move. The close button of the Architect closes the full session.
- The popups: a question with Yes and No, a refusal with the reason, and the move map. A popup stays until the person selects a button.
- `loopness pane minimize AGENT` and `loopness pane zoom AGENT`. With a tmux older than 3.7, these commands and `pane close`, `position` and `--stop` do the actions of the buttons.
- `loopness send AGENT TEXT`: the message goes as a bracketed paste, and Loopness makes sure that the CLI took it. It types nothing into a pane that waits for a person, and the exit code tells the result (0, 3, 4, 5, 6).
- A first word `/<skill>` becomes the skill call of the CLI of the recipient, for example `$teamwork` for Codex.
- `loopness broadcast`, `loopness capture` and `loopness focus`.
- The loop log `.loopness/state/loop.log`: `loopness log` prints it, `loopness log TEXT` adds a line, and `loopness log --popup` shows it in a popup.
- `loopness exec`: a command for a service, on the computer (`host`), in its container (`docker-exec`), or in a new container of its compose service (`compose-run`).
- The board: the task list of the Architect in `.loopness/state/board.json`. `loopness board add|set|edit|rm|clear|list|show`. The board keeps the 3 newest done tasks, and the older ones go to `.loopness/state/board-archive.jsonl`.
- The board pane at the right of the Architect pane: the tasks, the GIT section, and the service list with the state of each pane and the git columns of the git flow. The pane fetches each repository each 2 minutes, and the fetch changes only the `origin/...` refs.
- A click on a service in the board opens its pane, or makes its pane the active pane. A click on the red cell of a task asks, then removes the task. The wheel moves a long task list.
- The commit of a SHIP task: the board sees the commit in the service folder, marks the task as done, and sends `COMMITTED` to the Architect. `loopness board check` checks at once.
- The 2 buttons of the board title line (tmux 3.7 or newer): clear the board, and show the loop log.
- A new session gets the size of the terminal, so the board keeps its width when the terminal attaches.
- The dirty check of `send` does not count the files of `.loopness/` for a service with the path `.`: the Architect writes its task bundles there.
- A saved grid with no board still applies: the board goes to the right of the Architect.
- The CLI, model and effort popup: the blue cell of each agent in the board. Save writes the values into `loopness.toml`, as `loopness model` does.
- The hover row and the tooltips of the board. A right-click on a title-line button shows its tooltip in the board.
- The version check of the board: `git ls-remote --tags` of the Loopness repository each 10 minutes. `LOOPNESS_VERSION_CHECK=0` stops it, and `LOOPNESS_RELEASES` gives a different repository.
- The close button of the Architect writes its loop log line before the session ends. Before, the end of the tmux server could stop the button command first.
- `send` and the board commands share 1 kind of lock file: 2 board changes at the same time do not lose a task.
- The instruction files of each agent folder (the Architect, `codereview` and each service): the Loopness block of the role in `AGENTS.md`, a 1-line `CLAUDE.md` (`@AGENTS.md`), the skills in `.claude/skills`, and the link `.agents/skills` → `../.claude/skills` in `.git/info/exclude`. `init` and `update` install them with the lock rules. A `CLAUDE.md` with text and no `AGENTS.md` becomes `AGENTS.md`.
- The CLI table in each block: how each CLI starts a skill, clears its context, does the plan step, asks the person and starts a subagent. The data is `[[features]]` and `[clis.capabilities]` in `clis.toml`.
- The writing rule (decision D17): `ste = true` in `[agents]`. init asks for it, and the default is on.
- The skills of the Architect: `product`, `delegate`, `communicate`, `discussion`, `clearall`, `pane-position` and `pane-save-grid`.
- Claude Code runs the commands of the loop with no question: `permissions.allow` in its start settings. The Architect also gets `broadcast`, `board`, `pane open`, `position` and `grid`. `loopness exec`, `init`, `update` and `pane close` still ask.
- `loopness service add` tells the person to run `loopness update`.
- The skills of a service: `teamwork`, `development-workflow`, `communicate`, `discussion`, `gitpush`, `gitbranchpush`, `gitpr` and `gitbranchpr`. The git skills read the branches of the git flow from `loopness info`. `discussion` is a shared skill of the Architect and the services.
- The service profile: `[services.checks]` with the commands `lint`, `format`, `types`, `tests` and `coverage`. `loopness service set` writes them, and `loopness info` shows them.
- `local.md` in the folder of a skill: the rules of the repository for that skill. The project owns it.
- 2 more rows of the CLI table: a background command, and a command outside the sandbox.
- The language of a service: `language` in its table. `init` and `service add` find it, and `service set --language` changes it. `loopness info` shows it.
- The language packs of Python, TypeScript and JavaScript, Rust, Go and Java: the skill `language-pack` of a service. Each command of a pack was checked (`docs/pack-checks.md`).
- `/loopness-init`: the first-run setup of the Architect. It checks the project, then sets the language, the commands of the checks and the `local.md` files of each service. It writes a pack from a template for a language with no curated pack.
- `loopness init --done`: the mark that `/loopness-init` ran.
- `loopness reviewer open|list|close`: 1 reviewer pane for each review, with a clean context, directly below the pane of the service. `[reviewers] limit` in `loopness.toml` is the most reviewers at the same time (the default is 3).
- `reviewer close` needs the REVIEW COMPLETE report of the reviewer, or `--force`. A busy reviewer closes when it is idle.
- `loopness send` gives FIXED from a service to the reviewer of that service, and it marks a reviewer when its REVIEW COMPLETE report arrives. A fix round of a reviewer gets no check of uncommitted files.
- The skills of a reviewer: `codereview` (the checks of the service, the 4 parts, the 9 security checks, the fix rounds and REVIEW COMPLETE) and `communicate`. The Architect opens and closes the reviewers, and Claude Code runs `loopness reviewer` of the Architect with no question.
- `loopness gate SERVICE`: the tool checks of a review, with no AI. It runs the commands `lint`, `format`, `types` and `tests` of the service profile at the same time, and it reports only the problems on the changed lines. Exit 0 is green, 3 is red and 4 is incomplete. `--base`, `--only`, `--out DIR` and `--json`.
- The gate reads the locations in the output of the check tools of the 5 language packs. Each form was checked with the real tool (`docs/pack-checks.md`).
- The reviewer runs the gate first. A service can run `loopness gate` with no question of Claude Code.
- The format commands of the Python and Go packs print a diff, so the gate knows each line that the formatter changes.
- Parts mode: `loopness review start` selects the mode of a review. With `[reviewers] mode = "parts"` and a change of `small_diff_lines` or more, a runner runs the gate and 4 part sessions at the same time: correctness, scenarios, tests and security. Each part is in a hidden window. The lead gets 1 message: `GATE RED`, `GATE ERROR` or `PARTS DONE`.
- `loopness review wait-gate`, `status` and `stop`.
- The review box: the place of a reviewer in the grid shows the lead, the gate and each part. The lead works in a hidden window. A click on a row shows its window, and the back button of a hidden window shows the panes again.
- `send`, `capture` and `focus` find a pane in a hidden window too.
- Each part of a review can have its own CLI, model and effort: `[reviewers.parts.<part>]`, and `loopness model codereview.<part>`.
- The reviewers popup: the blue cell of `codereview` in the board selects the CLI, the model and the effort of the lead and of each part.
- The review events in `.loopness/state/reviews.jsonl`, and `loopness review numbers`: the time, the fix rounds, the findings and the verdict of each review.
- The task index `tasks/INDEX.md` of the codereview folder: `loopness review index`, and after each `reviewer close`. The lead writes its review into `review.md` of its task folder.
- A popup with large data gets it in a file: tmux refuses a command of about 16 KiB.
- Works: `loopness --work NAME` starts a second session for 1 task, with a git worktree for each repository on the branch `work/NAME`. `loopness work open|close|remove|sync|list`, and `--work NAME --stop` and `--close`.
- A work has its own board, loop log and grid. `pane open`, `where`, `info`, `exec`, `gate`, `send` and the reviews of a work use its worktrees. A review event has its work.
- A `docker-exec` service runs `docker compose run` on its worktree in a work.
- `work_copy` of a service: the ignored files that a new worktree gets from the main folder.
- The board of a work: a worktree row with the folder and the git columns of each worktree, the name and the folder of the work, a magenta sync cell and a red close cell.
- The sync popup of a worktree: the question, then the live view with a progress bar for each worktree. `loopness work sync --events` gives its events.
- The close popup of a worktree: the uncommitted files, the commits that no remote has, a review that runs, then `loopness work remove`.
- The sync at the start of a work in a terminal: a question, then the live view.
- The CRAP check of `loopness gate`: CRAP = CC² × (1 − coverage)³ + CC for each changed function, with ΔCC against the base. tree-sitter reads Python, TypeScript, JavaScript, Rust, Go and Java, with the rules of `[languages.complexity]` in `languages.toml`. The coverage comes from LCOV, Cobertura XML, JaCoCo XML or the Go profile. The check never makes the gate red.
- `coverage_report` of the service profile (`loopness service set --coverage-report`): with it, the tests check of the gate runs the `coverage` command, so the suite runs 1 time.
- `[crap] limit` in `loopness.toml`: the CRAP limit, with the default 10. `loopness info` shows it.
- The CRAP rules in the skills `development-workflow` and `codereview`, and the coverage report of each language pack.
- A sync of a worktree tries its fetch again for 10 seconds when an other fetch of the same repository locks a ref, for example the fetch of the board.
- The optional packs (decision D22): `sentry`, `langsmith`, `linear` and `release-status`, with their skills, the catalog `assets/catalog/packs.toml` and the config tables `[packs.<pack>]`. `loopness pack list|show|on|off|set` turns them on and sets their values, and `loopness update` installs their skills.
- `loopness release status`: the changes of each service that wait for a release, in the integration flow and in the trunk flow (after the newest version tag).
- The sample project of the end-to-end check: `examples/sample/`, with a Rust, a TypeScript and a Python service (`host`, `compose-run` and `docker-exec`). `scripts/sample.sh` makes it with bare origins and `loopness init`.
- `loopness init --answers` writes the `[services.checks]` and the `work_copy` of the services of the answers file.
- `settle_ms` in `[clis.screen]` of the catalog: `pane open` waits for a question that a CLI shows after its input line. Codex shows "Hooks need review" about 1 second after its input line.
- The live check of the 5 AI agent CLIs, 3 of them with newer versions (`docs/cli-checks.md`). The Linux check (`docs/linux-check.md`) and the WSL checklist (`docs/wsl-check.md`).
- The loop check of S11b: 1 full loop with the 5 AI agent CLIs in the sample project, from the request to the commit (`docs/loop-check.md`).
- Codex gets the commands of the loop as `allow` rules in `.codex/rules/loopness.rules` of its agent folder. They run with no question and outside the sandbox of Codex. A Codex agent can write to the task folder of the Architect, and Codex shows no update question at its start.
- When a sandbox blocks the tmux server, `loopness send` and the other commands of a session show the error of tmux, not "the session does not run". When a sandbox blocks Docker, the gate shows the error of Docker, not "the container does not run".
- The commit check of the board sends 1 message with 1 `COMMITTED` line for each commit.
- Grok Build: the model `grok-4.7`. Grok Build 1.0.112 has no other model. A config with `grok-4.6` or `grok-4.5` is not valid now: write `grok-4.7` in `loopness.toml`.
- `loopness model` and `loopness update` also write the hook files and the rules files into the worktrees of each work.
- The release path (decision D24). `dist` 0.34.0 builds the releases for macOS and Linux (`dist-workspace.toml`, `.github/workflows/release.yml`): only a manual run makes a release, and its default tag `dry-run` publishes nothing. `docs/release.md` has the steps of the first publication.
- `install.ps1`: the installer for Windows. It checks WSL and runs the shell installer in it.
- `loopness self-update`: it runs the installer of the newest release. A program of Homebrew, of cargo or of a build of the source gets the command that updates it.
- CI runs `cargo publish --dry-run --locked` on Linux.
- On a new account, Claude Code shows a suggestion in dim text in its empty input line. `send` and the first run now read the screen with its attributes, and an input line with only dim text is empty (`dim_suggestions` in the catalog). The test round of S12b found it (`docs/release.md`).
- The quality bar of the code of Loopness (S13a, `docs/quality.md`). `sh scripts/quality.sh` checks that each function of `src/` has 100% line coverage and a CRAP of 10 or less, or is in the list `tests/quality.toml`. The CI job `quality` runs it, and the CI job `mutants` runs the mutants of the changed code of each pull request.
- A coverage build of Loopness keeps the coverage of a program that tmux stops, and of `loopness` before it attaches. The tests give the coverage variable to each run of Loopness.
- The repository pins Rust 1.100.1 (`rust-toolchain.toml`, decision D26). The quality check uses cargo-llvm-cov 0.9.4: version 0.9.1 gave wrong counts with Cargo 1.100. The CI job `quality` builds tmux 3.7c, as on macOS.
- 100% line coverage of `session/` (S13b1): tests for its errors, its races with tmux and git, and its limits (SC298 to SC308). The dead branches of `session/` are gone.
- The documents: the README is short, and it links to the user guide `docs/guide/`. The guide has 1 page for each area: install, the project, the loop, the code review, works, the session, the board, the AI agent CLIs, the skills, the packs and the commands.
- The documents: the README and `docs/guide/skills.md` describe each skill of each role. They also tell how the skills test the code.
- The README: each heading has a color mark. Each bold label of a section has a mark of the same color, and the text keeps the font of the page. The colors are the colors of the buttons of a title line.
- The documents write the name of the tool with a capital L: Loopness. A command, a path and a file name keep `loopness`.
- 100% line coverage of `board/` (S13b2a): tests for the board file, the commit check, the frame, the git state, the board pane commands, and the clicks, the messages and the popups of the board, with their errors and races (SC309 to SC321).
- The README has a row of badges: CI, the quality bar, the license, the Rust version, the systems and the 5 AI agent CLIs. The CI job `quality` has its own workflow, so it has its own badge.
- 100% line coverage of `review/` (S13b2b), with 1 named exception: tests for the parsers of the gate, the gate command, the review numbers, the task index, `review start`, the runner with its errors and its stops, and the review box (SC322 to SC333).
- The fix of 4 defects that the tests of S13b found (SC334 to SC337):
  - `work open` with a `work_copy` file that Loopness cannot read tells it and opens the work. Before, it stopped after `git worktree add` and left half a work.
  - The board pane drops a click that comes after a change of its size, before it draws the new frame. Before, the click used a row of the old frame.
  - A click on the gate row of the review box shows `gate.md` in a popup with the title "GATE REPORT". Before, the popup read the report as a loop log, and it showed no line.
  - A time of the loop log or of a review event with a value out of range is not a time: `review numbers --since 2026-13-45` gives an error.
- 100% line coverage of `ui/` (S13b3a): tests for the frames, the keys and the answers of the popups (SC338 to SC340, SC342). SC341 tests the end of a popup whose terminal goes away. SC343 tests the other answers and tooltips of the title-line buttons.
- 100% line coverage of `init/`, `agentcli/` and `packs/` (S13b3b): tests for the edges of the labels, the screen and the hook events (SC344), the hook files (SC345), the status line (SC346), the error of `loopness model` (SC347), the packs and the release status (SC348, SC349), the errors and the answers of `init` (SC350, SC351), and the managed files of `update` (SC352).
- 100% line coverage of the other modules (S13b4). Each function of `src/` now has 100% line coverage, with 1 named exception. The tests:
  - the config, the registry, the service commands and the lock of a command (SC353 to SC356);
  - `send`, `broadcast` and the loop log (SC357, SC358), and `doctor` (SC359);
  - `exec`, also with Docker on a worktree (SC360, SC361), the sync and the local catalog (SC362, SC363);
  - a session with no tmux config of loopness, the answers of tmux with the wrong form, and a hook event with no change (SC364 to SC366);
  - git and gh (SC367), `self-update` (SC368) and `update --on-conflict keep` (SC369);
  - the end of the board pane when its terminal goes away, at each run (SC370).
- The fix of a defect that the tests of S13b4 found (SC371). An answers file can give a check that changes the checks table of a service, and that table can be in 1 line. Then `init` fails with the error of `service set`. Before, it said "Done", and the config did not get the check.
- CRAP 10 for `review/` (S13c1): 9 functions with a CC above 10 move named steps into new functions, with no change of behavior. The debt list has 36 entries now. New cases of 8 scenarios catch the mutants of the moved code that survived (SC200, SC203, SC210, SC225, SC259, SC322, SC332, SC333). 2 lines have no mutant now.
- CRAP 10 for `ui/`, `agentcli/` and `assets/` (S13c2): 10 functions with a CC above 10 move named steps into new functions, with no change of behavior. The debt list has 26 entries now. New cases of 6 scenarios catch the mutants of the moved code that survived (SC140, SC167, SC250, SC338, SC340, SC343).
- CRAP 10 for `board/` and `messaging/` (S13c3): 8 functions with a CC above 10 move named steps into new functions, with no change of behavior. The debt list has 18 entries now. New cases of 4 scenarios catch the mutants of the moved code that survived (SC150, SC151, SC252, SC311). The new SC372 checks the wait between 2 passes of the board pane.
- CRAP 10 for the other modules (S13c4): 18 functions with a CC above 10 move named steps into new functions, with no change of behavior. The commands of `src/cli.rs` are in 5 groups now, and the help of each command did not change. The debt list is empty: each function of `src/` meets the bar, with 1 named exception. New cases of 8 scenarios catch the mutants of the moved code that survived (SC51, SC56, SC170, SC173, SC194, SC226, SC254, SC303).
- The mutants of `review/` (S13d1). A test catches each of its 906 mutants, or the mutant is unviable, excluded with its reason, or gone with a simpler line. New cases of 16 scenarios catch the 59 mutants that survived 2 runs. The scenarios: SC199, SC203, SC205, SC211, SC213, SC224, SC256, SC257, SC258, SC260, SC322, SC323, SC328, SC329, SC332 and SC333. 4 lines with no effect are simpler and have no mutant. `.cargo/mutants.toml` excludes 3 mutants that no test can show, each with its reason.
- The mutants of `ui/` (S13d2). A test catches each of its 908 mutants, or the mutant is unviable, excluded with its reason, or gone with a simpler line. New cases of 15 scenarios catch the 119 mutants that survived. The scenarios: SC118, SC120, SC127, SC140, SC162, SC163, SC168, SC220, SC248, SC249, SC250, SC336, SC338, SC340 and SC341. 3 changes with no effect remove 11 mutants. The footer of a popup has 1 negative button or none, and the move map draws 1 empty row under each row of places. The CLI popup reads each area from 3000 as an effort. The log popup reads its keys with the reader of the board pane, so its 1 survivor moves to `board/` (S13d4). `.cargo/mutants.toml` excludes 1 mutant whose test would be slow and racy, with its reason.
- The fix of a defect that a mutant of `src/session/work.rs` showed (S13d3). A service can be in the project root, with the repository of a different service in it. Then `work open` of the root service named the managed files of the nested service too. It told the person to commit them in the main folder. Now it names only the files of the services that it opens (SC241).
- The mutants of `src/session/work.rs` (S13d3). New cases of 6 scenarios catch the mutants that survived: SC226, SC228, SC241, SC248, SC253 and SC308. 1 line with no effect is simpler and has no mutant. The other mutants of S13d are skipped: CI runs the mutants of the changed code of each pull request.
- `uninstall.sh`, with a 1-line command. It removes the program of the installer, its files and its lines in the shell profiles. It keeps the project list and the files of each project. It does not run while a session of Loopness runs (SC373 to SC376).
- The first public release: the repository is public, and the installer comes from GitHub Releases. crates.io and Homebrew come later.
