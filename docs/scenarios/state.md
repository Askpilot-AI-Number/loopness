# Scenarios: the state files

Each scenario has 1 test or more. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/state.rs`. SC607 and SC609 also have tests in `tests/workspace.rs` (the workspace), `tests/reviewers.rs` (a review folder), `tests/gate.rs` (the report of the gate) and `tests/panes.rs` (the grid). They run on Linux and macOS.

- A state file is a file that only loopness writes: the files of the state folder of a session (`.loopness/state/`, or `.loopness/works/<work>/state/`), the files of loopness in a review folder, the report of the gate, and the index of the reviews.
- A cloned repository can have a symbolic link in the place of a state file: a `.gitignore` does not stop a file that is already in git. loopness never writes through such a link.
- When a state file is a symbolic link, loopness removes the link and makes its own file. It does not copy the text of the target, and it does not change the target.
- The loop log then gets 1 line, for example ``removed a symbolic link: `.loopness/state/board.json` is a file of loopness``. For a file of a state folder, it is the loop log of that folder. For a file of a review folder, it is the loop log of the main session.
- A folder that is a symbolic link stays as it is, and loopness writes into it. The same is true for the files of a person: `CLAUDE.md`, `AGENTS.md`, `loopness.toml`, `loopness.lock`, the skills and the files of `~/.config/loopness/`.
- On Windows, loopness does not look for a symbolic link.

## Scenarios

### SC607 — The lock files

`File::create` on a symbolic link empties its target.

Given `.loopness/state/workspace.lock` is a symbolic link to `notes.txt` with 5 lines
When a session starts and stops
Then `notes.txt` has its 5 lines, `workspace.lock` is a normal file, and the workspace is saved
And the loop log has 1 line that names `workspace.lock`
And the same applies to `.runner.lock` of a review folder, to the other files of loopness in that folder, and to the report of the gate
And a report folder in `.loopness` that `--out` gives as a relative path gives the same lines, and a report folder outside `.loopness` gives no line
And when `board.lock` is a symbolic link, a change of the board does not wait for it, also when the link has no target
And when loopness cannot remove a link, it writes nothing through it, and the command gives an error

### SC608 — The files that grow

The append mode on a symbolic link adds text to its target.

Given `loop.log`, `board-archive.jsonl` and `reviews.jsonl` are symbolic links to files outside the project
When loopness writes a line into each one
Then the targets do not change, and each file is a normal file with the new line
And a link with no target makes no file at its target
And when 2 commands find the same link, the second one does not remove the new file of the first one

### SC609 — The temporary files

A state file that loopness replaces gets its text through a temporary file, and a person can guess its name: it has the process ID.

Given a symbolic link with the name of the temporary file of a process
When this process writes the board, the waits, the workspace or the state of a review
Then the target of the link does not change, and the new file is complete
And when the state file itself is a symbolic link, for example the board or the saved grid, the target does not change, and the new file has no text of the target
And when the state folder is a symbolic link, the link stays, and the files go into its folder

### SC610 — 2 commands at the same time

Given 2 loopness commands that write the loop log and the board at the same time
When each one writes 100 times
Then no line and no task is lost, and no line is mixed

### SC611 — A write around the module

1 module, `src/statefile.rs`, does each write of a state file.

Given the source files of `src/`
When a line outside the module opens a file for a write, or writes or copies a file
Then the test fails, except for a line of its list: each line of the list has its cause
