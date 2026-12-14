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

### SC298 — A layout text that is not valid

Given a layout text with no checksum, or with a first part of 4 characters that are not all hex digits (`99x9,0,0,5`)
When loopness reads it
Then it gets the same cells as from the text with the checksum
And a text with more text at the end, with no number, or with no `,` gives an error that names the character
And a JSON layout with a version other than 2, a pane ID with no `%`, or a cell type that is not known gives an error that names it

### SC299 — A nested layout

Given a column with a row in it, and a column of the panes 1 and 2 in that row at the left of the pane 3
When loopness adds a pane below the pane 1
Then the new pane goes into the column of the panes 1 and 2
And the cell of the pane 3 in the outer column needs 4 rows: 2 for the top pane 1, 1 for the pane 2, and 1 border line
And a new height of the pane 1 changes only the column of the panes 1 and 2

### SC300 — The limits of a layout

Given the layouts of small windows
When loopness changes them
Then a column with no other pane is gone when its last pane closes
And a window with fewer than 1 character for each pane and each border line is too narrow, and a window with fewer rows than that has too few rows
And a window of exactly that size works
And a new pane next to a pane that is not in the layout, and a new height of such a pane, give an error that names the pane
And a new height of a pane that is alone in its column gives an error
And when each other cell of the column is at its smallest height, the cell below gives the rows, and for the last cell, the cell above
And when the rounding loses a row, the largest cell gets it
And when the column has no row for the smallest heights, loopness gives an error: a pane at the top of the window needs 2 rows

