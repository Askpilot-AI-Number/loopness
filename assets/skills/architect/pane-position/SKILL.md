---
name: pane-position
description: Change the position of an agent pane in the loopness session. "/pane-position <agent1> <agent2>" makes 2 panes change positions. "/pane-position <agent> <column> <row>" moves 1 pane to a position of the grid, and it can make a new column or add a pane at the bottom of a column. Use it when the person types /pane-position, or asks to swap or move agent panes, for example "swap the api and web panes" or "move web to a new column".
---

# pane-position: change the position of a pane

The agent panes are in 1 window, in a grid of columns. This skill changes the position of a pane in that grid. It changes nothing else: the agents continue to run, and the agent names stay the same. So `loopness send` and `loopness capture` work as before.

## Arguments

| Command | Result |
|---|---|
| `/pane-position <agent1> <agent2>` | The 2 panes change positions. |
| `/pane-position <agent> <column> <row>` | The pane moves to the position. |
| `/pane-position` | Show the grid. Change nothing. |

- An agent is the name of an agent: `architect`, the name of a service, or the name of a reviewer pane (`codereview-<service>`). If the person uses a different name, find the agent with `loopness pane list`.
- Column 1 is the left column. Row 1 is the top row of its column.

## What a move does

| Position | Result |
|---|---|
| A position that has a pane | Only this pane moves. It goes to the position, and the pane that was there and the panes below it go down 1 row. |
| Row = the number of rows of the column + 1 | Only this pane moves. It goes to the bottom of that column. |
| Column = the number of columns + 1, and row 1 | Only this pane moves. It makes a new column at the right, with the full height of the window. |
| A different position | A failure. The message gives the positions that are possible. |

- The form with a column and a row moves 1 pane only. To make 2 panes change positions, use the form with 2 agent names.
- A column that loses its last pane goes away, and the columns at its right get a lower number.
- The board is a side pane at the right of the Architect pane. It has no column and no row, and it stays next to the Architect pane.
- While the board is open, the Architect does not move. `loopness board pane close` closes the board.

## Procedure

1. Run the command with the arguments of the person:

   ```bash
   loopness position <agent1> <agent2>
   loopness position <agent> <column> <row>
   loopness position
   ```

   The person can also click the move button at the right end of the title line of a pane: a popup shows a map of the window.

2. Read the exit code and the first line of the output.

   | Result | Meaning |
   |---|---|
   | exit 0 and `Done: ...` | The panes changed positions, or 1 pane moved. |
   | exit 0 and `Nothing to do: ...` | The pane is at the position already, or the 2 names are the same pane. |
   | exit 0 and the lines `column row agent` | The grid: the column and the row of each pane. |
   | a different exit code | A failure. The message gives the cause, for example an agent with no pane, or a position that is not possible. |

3. Tell the person the result in 1 or 2 lines: which panes changed positions, or which pane moved, and the new position of each. After a failure, give the message and stop. Do not try a different position yourself.

## Rules

- For more than 1 change, run the command 1 time for each change, in the order that the person gave.
- Do not start, stop or resize a pane with this skill.
- To keep the grid for each new session, use the `pane-save-grid` skill.
