# Commands

[← README](../../README.md)

These are the commands of version 0.2.0. `loopness COMMAND --help` shows the options of a command.

In a terminal, a command shows the Loopness banner and few colors: green `✓` is OK, yellow `•` is a note, and red `✗` is a problem. `NO_COLOR=1` gives the same output with no color. With a pipe, and in the pane of an agent, the output is plain text: use it in a script. `--json`, `exec` and `capture` give only their data, also in a terminal.

| Command | What it does |
|---|---|
| `loopness init` | Set up a project in the current folder. |
| `loopness` | Start the session of the project, or attach to it. `--no-attach` only starts it. `--stop` stops it. |
| `loopness --work NAME` | Start the session of a work, or attach to it. `--stop` stops it. `--close` ends the work. |
| `loopness work open\|close\|remove\|sync\|list` | Make a work and its worktrees, end it, remove 1 worktree, bring the worktrees forward to origin, or list the works. |
| `loopness doctor` | Check the tools and the project. It changes nothing. |
| `loopness update` | Bring the skills and the rules of the installed version to the project. |
| `loopness diff` | Show the difference between each managed file that you changed and its managed version. |
| `loopness projects` | List your projects. |
| `loopness service add\|list\|remove` | Change the services of the project. |
| `loopness service set NAME --tests CMD ...` | Set the language and the commands of the checks of a service: `--language`, `--lint`, `--format`, `--types`, `--tests`, `--coverage`, `--coverage-report`. |
| `loopness init --done` | Record that `/loopness-init` ran: the next session does not type it. |
| `loopness info` | Show the facts of the project. The agents read them. |
| `loopness where AGENT` | Show the folder of an agent. |
| `loopness model AGENT` | Show or set the CLI, the model and the effort level of an agent. |
| `loopness send AGENT TEXT` | Send a message to the pane of an agent, and make sure that its CLI took it. The exit code tells the result. |
| `loopness broadcast TEXT` | Send a message to each agent pane except your own. |
| `loopness capture AGENT [LINES]` | Print the last lines of the pane of an agent. |
| `loopness focus AGENT` | Make the pane of an agent the active pane. |
| `loopness log [TEXT]` | Print the loop log, or add a line to it. `--popup` shows it in a popup. |
| `loopness pane open\|close\|list` | Open, close or list the agent panes. |
| `loopness pane minimize\|zoom AGENT` | Give a pane 1 row or make it fill the window. Do it again to undo it. |
| `loopness position` | Show the grid of the panes. `position A B` swaps 2 panes. `position A COLUMN ROW` moves 1 pane. |
| `loopness grid save\|show\|apply\|undo` | Save your grid of the panes. Each new session then uses it. |
| `loopness reviewer open\|close\|list` | Open, close or list the reviewer panes. `open SERVICE ...` opens 1 reviewer for the services, `close NAME` closes it after its report (`--force` closes it with no report). |
| `loopness board add\|set\|edit\|rm\|clear\|list\|show` | Add, change and show the tasks of the board. `board check` looks for the commit of each SHIP task now. |
| `loopness board pane open\|close` | Open or close the board pane. |
| `loopness exec COMMAND` | Run a command for a service: in its container, or on your computer. `--agent SERVICE` selects the service. |
| `loopness gate SERVICE` | Run the tool checks of a review, with no AI: lint, format, types, tests and the CRAP check. Exit 0 is green, 3 is red (a problem on a changed line, or a test that fails), 4 is incomplete (a tool stopped). `--out DIR` writes `gate.md` and `gate.json`. |
| `loopness review start\|wait-gate\|status\|stop` | Select the mode of a review, and run parts mode: the gate and 4 part sessions at the same time. The lead reviewer runs it. |
| `loopness review numbers\|index` | Show the numbers of the reviews, or write the task index of past reviews. |
| `loopness pack list\|show\|on\|off\|set` | Show the optional packs, turn a pack on or off, and set its values. |
| `loopness release status` | Show the changes of each service that wait for a release. |
| `loopness self-update` | Install the newest release of Loopness. For a program of Homebrew or of cargo, show the command that updates it. |
