# The session

[← README](../../README.md)

A session shows your agents in 1 tmux window, with a pane for each agent. The reviewers work in hidden windows, and you see their review boxes. `loopness` starts the session of the project with the Architect and the board, or attaches to it. `--no-attach` only starts it, and `--stop` stops it.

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

- The buttons of a title line: red closes the pane, yellow makes it small, green makes it fill the window, blue moves it to a different position. The red button of the Architect closes the full session. A question comes first in a popup.
- A right-click on a button shows what it does, in the last row of the board.
- The buttons need tmux 3.7 or newer. tmux 3.2 to 3.6 shows no buttons: tell the Architect to close, minimize, zoom or move a pane. `loopness --stop` closes the full session.

## The positions of the panes

- The blue button moves a pane. In the Architect pane, the skill `/pane-position` moves a pane too.
- The skill `/pane-save-grid` saves your pane positions, and each new session then uses them.

## More than 1 project

- Each project has its own session. You can run the sessions of 2 or more projects at the same time, on the same Loopness tmux server.
- You can run `loopness` from each folder of your computer. With more than 1 project, add `--project NAME`, or select the project from a list. `loopness projects` lists your projects.
- A project can also run more sessions at the same time, 1 for each task: [Works](works.md) tells how.
