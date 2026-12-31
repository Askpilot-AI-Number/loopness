# The session

[← README](../../README.md)

A session shows your agents in 1 tmux window, with a pane for each agent. The reviewers work in hidden windows, and you see their review boxes. `loopness` starts the session of the project, or attaches to it. `--no-attach` only starts it, and `--stop` stops it. The next `loopness` restores the stopped session: see "Stop and restore" below.

```
┌───────────────┬─────────┬────────────────┬────────────────┐
│ architect     │  board  │ api            │ web            │
│               │         │                │                │
│ you talk with │ tasks   │ builds its     │ builds its     │
│ the Architect │ agents  │ part           │ part           │
│ here          │ git     ├────────────────┼────────────────┤
│               │         │ codereview-api │ codereview-web │
└───────────────┴─────────┴────────────────┴────────────────┘
```

## The panes

- Loopness uses its own tmux server. Your other tmux sessions, your key bindings and your tmux options do not change.
- The Architect pane is at the left, with [the board](board.md) next to it. Each service pane opens when the work needs it: you click the service in the board, or the Architect opens it.
- The review box of a reviewer is directly below the pane of its service: [The code review](code-review.md) tells more.
- The title line of each pane shows the name of the agent, its CLI, its model and its effort level.
- A new pane goes to a new column at the right when each column keeps 60 characters. Else it goes to the bottom of the column with the fewest panes. The other panes keep the ratio of their sizes.

## The buttons of a title line

- The buttons of a title line: red closes the pane, yellow makes it small, green makes it fill the window, blue moves it to a different position. The red button of the Architect closes the full session, and the next `loopness` restores it. A question comes first in a popup.
- A right-click on a button shows what it does, in the last row of the board.
- The buttons need tmux 3.7 or newer. tmux 3.2 to 3.6 shows no buttons: tell the Architect to close, minimize, zoom or move a pane. `loopness --stop` closes the full session.

## Stop and restore

- Loopness keeps the state of the session in `.loopness/state/workspace.json`: each pane, its place and size, the zoom, the focus, and the ID of the CLI session of each agent. It writes the file when the session changes, in 2 seconds or less, and before a stop.
- `loopness` with no session that runs restores the session: each pane comes back at its place, and each CLI continues its conversation of before. In a terminal of a different size, each pane keeps its part of the window. A stop of your computer gives the same result.
- `loopness --new` starts a new session with only the Architect and the board, and forgets the state of before. When the session runs, `--new` gives an error and changes nothing.
- `loopness --ship <person|ask|auto>` gives the session its own ship way ([The project](project.md#the-ship-way)). The workspace does not keep it: after a stop, `loopness` restores the session with the key `ship` of `loopness.toml`.
- Loopness shows a note for each pane that does not come back fully. A CLI session that the CLI cannot resume gives a new CLI session in the same pane. A service that you removed from `loopness.toml`, or whose folder is gone, does not come back, and its neighbor gets its space. When the pane of the Architect was closed before the stop, the Architect comes back, but the panes lose their places of before.
- Each reviewer comes back too, with its review box, its window and the windows of its parts. A review that ran at the stop continues: [The code review](code-review.md#after-a-stop-of-the-session) tells how.
- When agents worked at the stop, the Architect gets the message `RESTORED <session>: <agent>, <agent> worked at the stop.` after its CLI is ready. Their work stopped with the session: the Architect looks at their panes and continues the loop. A part of a review has the name `<reviewer>/<part>` in the message, for example `codereview-api/tests`.
- A `workspace.json` that this Loopness cannot read, for example after an update to a newer format, gives a new session with a note. The old file stays as `workspace.unreadable.json`.

## The update offer

- When `loopness` starts a session in a terminal, it looks for a newer version of Loopness first. With a newer version, it asks a question before the session starts:

  ```text
  loopness v0.10.0 is available. The installed version is v0.9.0.
  Update now? [y/N]
  ```

- `y` or `yes` runs the installer of the new version, as [`loopness self-update`](commands.md#loopness-self-update) does. Then the session starts with the new version. Enter and each other answer start the session with the installed version. The question comes again at the next start of a session.
- When the update fails, Loopness shows the cause and waits for Enter. Then the session starts with the installed version.
- For a program of Homebrew or of cargo, Loopness shows the command that updates it, and asks `Start the session with v0.9.0? [Y/n]`. `n` ends the command with no session.
- An attach to a session that runs, `--no-attach`, `--stop` and a start with no terminal on the input or the output ask no question.
- The check waits 3 seconds at most. With no network, the session starts with no question. `LOOPNESS_VERSION_CHECK=0` stops the check, and `LOOPNESS_RELEASES` gives a different repository, as for [the board](board.md).

## The positions of the panes

- The blue button moves a pane. In the Architect pane, the skill `/pane-position` moves a pane too.
- The skill `/pane-save-grid` saves your pane positions, and each new session then uses them.

## More than 1 project

- Each project has its own session. You can run the sessions of 2 or more projects at the same time, on the same Loopness tmux server.
- You can run `loopness` from each folder of your computer. With more than 1 project, add `--project NAME`, or select the project from a list. `loopness projects` lists your projects.
- A project can also run more sessions at the same time, 1 for each task: [Works](works.md) tells how.
