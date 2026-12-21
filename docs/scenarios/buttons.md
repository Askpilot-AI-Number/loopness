# Scenarios: the buttons of the title line and the popups

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/buttons.rs` (Linux and macOS). SC127, and 1 test of SC541 and of SC543, use no tmux: they are in `tests/dialog.rs`, and they run on each system.

- The title line of each agent pane has 4 buttons: close (red), minimize (yellow) and zoom (green) at the left, and move (blue) at the right end. The pane of the Architect has no move button.
- A button is a mouse range of tmux (`#[range=control|N]`). tmux 3.7 added these ranges to the title line of a pane (the CHANGES file of tmux). With a tmux older than 3.7, the title line has no buttons. Then commands do the same actions: `pane close`, `pane minimize`, `pane zoom`, `position` and `loopness --stop`.
- The title line of the board pane has the "needs you" icon at its right end: 1 space, the number of the panes of the session that wait for a person, and 1 space. It is bright red (`#ff0000`) with 1 pane or more, and grey (`#585858`) with 0.
- A pane waits when the pane of an agent has the waiting mark (`@loopness-waiting` = 1) and its program runs. The Architect, each service, and each reviewer lead and each part in a hidden window count. A review box and a task of the board do not count. At each read of the panes, the board pane compares the number with its pane option `@loopness-needs-you`, and it writes the option only when the number is different: tmux 3.7c draws the full screen of each client again for each write.
- A click runs the hidden command `loopness button`. A question or a refusal shows in a popup in the middle of the screen. The popup stays until the person selects a button: Escape, C-c and a click out of the popup buttons do nothing.
- The tests of a click use a test terminal: a pane of a second private tmux server attaches to the session. A test sends the mouse events to that pane, and reads its screen. A click test needs tmux 3.7 or newer. With an older tmux, it stops with a note, and SC119 tests the fallback.

## Scenarios

### SC118 — The title line with buttons

Given tmux 3.7 or newer, and the session `shop` with the panes of the Architect and `api`
When the session starts
Then the title line of `api` has the close, minimize, zoom and move buttons
And the title line of the Architect has the close, minimize and zoom buttons, and no move button
And the server binds a click on each of the 4 buttons to `loopness button`, with the pane and the client
And the buttons have the colors of the window buttons of macOS: close `#ff5f57`, minimize `#febc2e`, zoom `#28c840` and move `#0a84ff`

### SC119 — An older tmux

Given a tmux that gives `tmux 3.6` for `tmux -V`
When the session starts
Then the title lines have no button, and the server has no binding for a button
And `loopness pane minimize api` and `loopness pane zoom api` work

### SC120 — Close a pane with its button

Given the session with the panes of the Architect and `api`, in a test terminal
When a person clicks the close button of `api`
Then a popup asks "Close api?" with the buttons Yes and No
And the popup is 64 cells wide in the border of tmux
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
When Loopness draws each one for a size
Then the rows fit the size, and each button has its area
And a press of the left mouse button in an area gives the answer of the area
And the keys give the answers: `y` and `n` for a question, Enter and `o` for a refusal
And Escape, C-c, an arrow key and a press out of the areas give no answer
And the question is 64 x 7 cells, or 64 x 9 with a detail of 1 line. The refusal is 64 x 11
And the move map is 74 x 17 cells with 3 columns, and 98 x 17 with 4 columns
And a title is in the middle of its row, and Yes and No have their exact areas, with each label in the middle
And each place of the move map has its exact area and cells, also in a popup that is narrower than its size

### SC128 — The program of a popup

The program of a popup sets the terminal of the popup. A terminal has flow control by default: C-s stops its output, and on Linux the program then stops too. This test runs the program in a pane, so it needs no tmux 3.7.

Given the program of a question in a pane
When a person pushes C-s, then `y`
Then the program ends with the answer Yes
And the terminal has its settings from before: `icanon`, `echo`, `isig` and `ixon`

### SC338 — The edges of the popups and of their keys

Given the popups at their limits
When Loopness draws them and reads their keys
Then a refusal with no reason has no reason rows, and a refusal with no title has 1 empty row
And when its terminal goes away, the move map answers Cancel, and the question and the refusal answer No
And the half blocks above a button have the color of the button on the color of the footer
And in the log popup, Page Up (`ESC [5~`) moves the view
And the arrow down, Home and End also move it in the form `ESC O`
And the arrow up moves the view 1 row up, in the form `ESC [A` and in the form `ESC OA`
And an unknown key or sequence does nothing, and the start of a sequence waits for its end
And a report of the terminal (`ESC [0n`) gives no answer
And a popup of 3 rows has 1 row of body and the footer
And in a popup that is narrower than its size, No comes after Yes
And the place 35 of a move map has no area: its code would be 100, the code of Yes

### SC341 — A popup whose terminal goes away

Given each kind of popup: the question, the log, the text file, the model, the reviewers, the sync and the close of a worktree
When its output goes away, or its input ends
Then the popup ends with the answer of a terminal that went away: No for the question, the log and the text file, else Cancel
And a key with no answer first does nothing
And a sync whose folder does not exist, or that is not a project, shows its error
And outside a project, that error is the last line of the error output of the sync. It starts with `loopness: no project`
And the sync popup reads the size of its terminal each second: after a resize, it draws its frame for the new size
And it reads the size 1 time each second, not at each frame of its spinner
And a close of a worktree whose folder does not exist shows its error
And a Save that cannot write the file of its answer gives Cancel

### SC342 — The data of a popup that is not valid

Given the hidden command `loopness popup`
When its data has an odd number of hex digits, or its data file does not exist
Then the command gives an error with the cause

### SC343 — The other answers and tooltips of the buttons

Given a session with the panes of `api` and `web`, and no board pane
When a person uses the buttons of the title lines
Then the message line of the client shows the tooltips of the move button, the clear button, the log button and the back button
And the question of the close button of the Architect names 2 agents that work, and No keeps the session
And No to the question of the clear button keeps the tasks
And Yes clears 1 task with the message "The board is clear: 1 task moved to the archive."
And when tmux gives more facts for the pane than the button reads, the button gives a refusal with the cause
And when the data of the refusal needs a temporary file that the folder cannot take, no popup shows, and the button ends
And Back in the window of a lead whose box is gone shows the window of the agents
And the close button of a review box asks a question: No keeps the reviewer, and Yes closes it

### SC538 — The icon with no pane that waits

Given tmux 3.7 or newer, and the session `shop` with the panes of the Architect, `api` and the board, and no pane waits
When the session runs
Then the right end of the title line of the board pane shows ` 0 ` in white on grey (`#585858`)
And the title line of each other pane has no such icon
And while nothing changes and the mouse does not move, the client gets no output for more than 1 period of the board (2 seconds)
And in this time, the board waits the rest of its period between 2 reads of the panes: it makes no other pass

### SC539 — A pane waits

Given the session of SC538
When the CLI of `api` waits for a person
Then in 3 seconds or less, the icon shows ` 1 ` in white bold on bright red (`#ff0000`)
And when `api` does not wait any more, the icon shows ` 0 ` on grey again in 3 seconds or less
And a movement of the mouse on the board between 2 reads of the panes does not make this time longer

### SC540 — The panes of the hidden windows count

Given the session of SC538 with the reviewer `codereview-api`, and `api`, the lead of the reviewer and its part `tests` wait
When the board pane reads the panes
Then the icon shows ` 3 `
And a task of the board with the status `you` does not change the number
And a pane whose program ended and a pane of a different session do not change the number

### SC541 — The popup of the icon

Given the state of SC540, in a test terminal
When the person clicks the icon
Then a popup shows the heading `NEEDS YOU  3`, the rows `api`, `codereview-api` and `codereview-api · tests`, and the button Close
And Escape and a click out of the rows and the button do not close the popup
And a click on Close closes the popup, and the active pane does not change

### SC542 — A click on a row of the popup

Given the popup of SC541
When the person clicks the row `api`
Then the popup closes, and the pane of `api` is the active pane
And after a click on the row `codereview-api · tests`, the client shows the hidden window of that part
And a click on the row of a pane that closed gives a refusal that tells that the pane of that row closed

### SC543 — The popup with no pane that waits

Given the session of SC538, in a test terminal
When the person clicks the icon
Then a popup shows the heading `NEEDS YOU  0`, the text `No pane waits for you.`, and the button Close

### SC544 — The tooltip of the icon

Given the session of SC538, in a test terminal
When the person right-clicks the icon
Then the board pane shows the tooltip `Show the panes that wait for you.`

### SC545 — The icon with an older tmux

Given a tmux that gives `tmux 3.6` for `tmux -V`
When the session starts
Then the title line of the board pane has no icon, and the server has no binding for it
And the default bindings of tmux do not change: tmux 3.8a has its own `MouseDown1Control7`, and tmux 3.7c does not
