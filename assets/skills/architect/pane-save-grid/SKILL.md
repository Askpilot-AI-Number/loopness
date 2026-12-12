---
name: pane-save-grid
description: Save the positions and the sizes of the agent panes of the loopness session as the default grid of each new session of this project on this computer. "/pane-save-grid" saves the grid of the session. "/pane-save-grid show" prints the saved grid, "/pane-save-grid apply" gives the session the saved grid again, and "/pane-save-grid undo" gets back the grid from before the last save. Use it when the person types /pane-save-grid, or asks to save the pane grid or the pane layout as the default.
---

# pane-save-grid: save the grid of the panes

Each person puts the agent panes in a different grid: the position of each pane, the width of each column and the height of each pane. This skill saves that grid. Each new session of this project then starts with it.

The saved grid is local to this computer. It is the file `.loopness/state/grid.json` of the project, and git does not keep the `state/` folder. So no person gets the grid of a different person.

To move a pane in the session, use the `pane-position` skill. It does not save.

## Arguments

| Command | Result |
|---|---|
| `/pane-save-grid` | Save the grid of the session as the default. |
| `/pane-save-grid show` | Print the saved grid. Change nothing. |
| `/pane-save-grid apply` | Give the session the saved grid again: positions and sizes. |
| `/pane-save-grid undo` | Make the grid from before the last save the saved grid again. |

## How it works

- The saved grid is the layout of the window, with the agent name in place of each pane. The board has no place in it: it is a side pane at the right of the Architect pane.
- `save` keeps the grid from before as `.loopness/state/grid.previous.json`.
- A new session gets the saved grid. When `loopness pane open` or `loopness pane close` changes the panes, and each agent with a pane is in the saved grid, the window gets the saved grid of these agents.
- When a pane has an agent that the saved grid does not have, the layout rules of loopness place the panes, not the saved grid.

## Procedure

1. Run the command of the person. No argument means `save`.

   ```bash
   loopness grid save
   loopness grid show
   loopness grid apply
   loopness grid undo
   ```

2. Read the exit code and the first line of the output.

   | Result | Meaning |
   |---|---|
   | exit 0 and `Saved: ...` | The grid is the new default. |
   | exit 0 and `Done: ...` | `apply` gave the session the saved grid, or `undo` put the earlier grid back. |
   | exit 0 and `Nothing to do: ...` | `apply` changed nothing. The message gives the cause. |
   | a different exit code and `no saved grid` | No grid is saved. Run `save` first. |
   | a different exit code and `no grid from before` | `undo` has no earlier grid. |
   | a different exit code and a different message | A failure. Show the message and stop. |

3. Tell the person the result in 1 or 2 lines. After a `save`, give the grid as a small table: 1 column of the table for each column of panes, with the agents from the top to the bottom.

## Rules

- `save` replaces the saved grid with the grid of the session now. Run it only when the person asks for it. Do not run it for a test: a test changes the default.
- `apply` changes the sizes and the positions of the panes of the session. Run it only when the person asks for it. The agents continue to run.
- Do not commit `.loopness/state/grid.json`. The grid of a person is local.
