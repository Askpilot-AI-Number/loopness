# Scenarios: the buttons of the title line and the popups

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/buttons.rs` (Linux and macOS). SC127 uses no tmux: its test is in `tests/dialog.rs`, and it runs on each system.

- The title line of each agent pane has 4 buttons: close (red), minimize (yellow) and zoom (green) at the left, and move (blue) at the right end. The pane of the Architect has no move button.
- A button is a mouse range of tmux (`#[range=control|N]`). tmux 3.7 added these ranges to the title line of a pane (the CHANGES file of tmux). With a tmux older than 3.7, the title line has no buttons. Then commands do the same actions: `pane close`, `pane minimize`, `pane zoom`, `position` and `loopness --stop`.
- A click runs the hidden command `loopness button`. A question or a refusal shows in a popup in the middle of the screen. The popup stays until the person selects a button: Escape, C-c and a click out of the popup buttons do nothing.
- The tests of a click use a test terminal: a pane of a second private tmux server attaches to the session. A test sends the mouse events to that pane, and reads its screen. A click test needs tmux 3.7 or newer. With an older tmux, it stops with a note, and SC119 tests the fallback.

## Scenarios

### SC118 — The title line with buttons

Given tmux 3.7 or newer, and the session `shop` with the panes of the Architect and `api`
When the session starts
Then the title line of `api` has the close, minimize, zoom and move buttons
And the title line of the Architect has the close, minimize and zoom buttons, and no move button
And the server binds a click on each of the 4 buttons to `loopness button`, with the pane and the client

### SC119 — An older tmux

Given a tmux that gives `tmux 3.6` for `tmux -V`
When the session starts
Then the title lines have no button, and the server has no binding for a button
And `loopness pane minimize api` and `loopness pane zoom api` work

### SC120 — Close a pane with its button

Given the session with the panes of the Architect and `api`, in a test terminal
When a person clicks the close button of `api`
Then a popup asks "Close api?" with the buttons Yes and No
And Escape, C-c, a click out of the popup and a click in the popup out of its buttons do not close the popup
And the popup shows also when the default shell of tmux does not run the command of `sh` (for example nushell): tmux runs the popup program with no shell
And a click on No closes the popup, and the pane of `api` stays
And a second click on the close button, then a click on Yes, closes the pane of `api`

### SC121 — Close a busy pane

Given the pane of `api` is busy
When a person clicks its close button
Then the popup tells that `api` is busy and that its work stops
And the key `y` closes the pane

### SC122 — The close button of the Architect

Given the session `shop` with the Architect and `api`, and `api` is busy
When a person clicks the close button of the Architect
Then the popup asks to close the full session `shop`, and it names `api` as busy
And a click on Yes stops the session, and the loop log has the line of the close

### SC123 — Minimize

Given the Architect, `api` and `web` in 1 column
When a person clicks the minimize button of `api`
Then the pane of `api` has 1 row, and the Architect and `web` keep the ratio of their heights
And a second click gives `api` its height from before
And `loopness pane minimize api` does the same 2 steps
And the minimize button of a zoomed pane ends the zoom first

### SC124 — A refusal

Given the Architect in column 1 and `api` alone in column 2
When a person clicks the minimize button of `api`
Then a popup tells "Minimize is not permitted" and that `api` is the only pane in its column
And Enter closes the popup, and no pane changed

### SC125 — Zoom

Given the panes of the Architect and `api`
When a person clicks the zoom button of `api`
Then the pane of `api` fills the window
And a second click ends the zoom
And `loopness pane zoom api` does the same 2 steps

### SC126 — The move map

Given the Architect in column 1, `api` in column 2 and `web` in column 3
When a person clicks the move button of `api`
Then a popup shows the map of the window: `web` and "+ new column" are places, and the Architect is not a place
And a click on `web` makes `api` and `web` change positions
And a click on "+ bottom" under the column of the Architect moves only `api` to the bottom of column 1
And a click on the Architect and a click on Cancel change nothing
And when a signal stops the program of the map, no pane moves: tmux gives the number of the signal as the exit code, and no place has such a number
And the move button of a zoomed pane ends the zoom first, and Cancel gives the zoom back
And when the panes change while the map is open, a click on a place gives a refusal, and no pane moves

### SC127 — The frames of the popups

Given the question, the refusal and the move map
When loopness draws each one for a size
Then the rows fit the size, and each button has its area
And a press of the left mouse button in an area gives the answer of the area
And the keys give the answers: `y` and `n` for a question, Enter and `o` for a refusal
And Escape, C-c, an arrow key and a press out of the areas give no answer

### SC128 — The program of a popup

The program of a popup sets the terminal of the popup. A terminal has flow control by default: C-s stops its output, and on Linux the program then stops too. This test runs the program in a pane, so it needs no tmux 3.7.

Given the program of a question in a pane
When a person pushes C-s, then `y`
Then the program ends with the answer Yes
And the terminal has its settings from before: `icanon`, `echo`, `isig` and `ixon`
