# Scenarios: the layout of a window

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/layout.rs`. They use no tmux, so they run on each system.

- tmux gives the layout of a window as a text: `<checksum>,<width>x<height>,<x>,<y>` for each cell, a pane number after a pane, `{…}` for cells from left to right, `[…]` for cells from top to bottom.
- tmux 3.8 gives the layout as JSON: `{"V":2,"L":<cell>}` (the CHANGES file and `layout-custom.c` of tmux 3.8). It still reads the text. loopness reads the 2 forms, and it gives tmux the text.
- A column is the panes with the same left edge.
- The rules of a new pane: a new column at the right, when each agent pane keeps 60 characters. Else the bottom of the column with the fewest panes, but not the column of the Architect. The column of the Architect only when each other column is full. A column is full when 1 more pane gives a pane fewer than 10 rows.

## Scenarios

### SC100 — The layout text

Given the layout text of a window with 3 panes in 2 columns
When loopness reads it and writes it again
Then the text is the same, with the same checksum as tmux
And the JSON layout of tmux 3.8 gives the same tree and the same text

### SC101 — The column of a new pane

Given windows with these columns and sizes
When loopness selects the place of a new pane
Then a window with the width for 1 more column gets a new column
And a window with no such width gets the column with the fewest panes, not the column of the Architect
And when each other column is full, the column of the Architect gets the pane
And when each column is full, the column with the fewest panes gets it, and the column of the Architect is the last choice

### SC102 — The ratio of the other panes

Given a column of 2 panes with the heights 30 and 10
When loopness adds a pane at the bottom of the column
Then the new pane gets 1 of 3 of the height of the column
And the 2 other panes keep the ratio 3 to 1

### SC103 — The width for a column

Given a window of 120 characters with 1 column
When loopness checks the width for 1 more column
Then the window has no width for it: each column gets fewer than 60 characters
And a window of 121 characters has the width
