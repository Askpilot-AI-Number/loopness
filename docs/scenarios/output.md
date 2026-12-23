# Scenarios: the output of the commands (S14)

`src/output.rs` prints the output of each command. The AI agents and the scripts read the output through a pipe, so they get plain text. A person in a terminal gets the banner and few colors (decision D27).

The tests are in `tests/output.rs` (Linux and macOS). A pane of a private tmux server is the terminal of the person.

## Scenarios

### SC377 — The banner

Given a terminal with 80 columns and true color (`COLORTERM=truecolor`)
When a person runs `loopness doctor`
Then the output starts with the 3 bars in the colors of the logo, red, yellow and green, and the word Loopness at their right
And the next text is the version and the name of the command in grey, for example `0.2.0 · doctor`
And the parts of doctor have bold titles, and their lines have a green `✓`, a yellow `•` or a red `✗`
And there is 1 empty line before each part, and 1 at the end

### SC378 — Plain text for agents and scripts

Given a command whose output goes into a pipe
When it runs
Then its output has no banner, no mark and no escape character
And a terminal with `TERM=dumb`, and the pane of an agent (`LOOPNESS_AGENT`), get the same plain text

### SC379 — The terminals with less space or fewer colors

Given a terminal with 76 columns
When a person runs a command
Then the banner has 1 row: `█  █  █  Loopness`, with 2 spaces between the bars and before the word
And with 77 columns, it has 5 rows
And with no `COLORTERM`, the colors are the nearest of the 256 colors
And with `NO_COLOR`, the banner and the marks have no color

### SC380 — The output below the banner

Given a project, and a terminal
When a person runs commands that show facts, steps, tables and results
Then a fact is 2 columns, with its name in grey: `loopness info`
And a new step is green, and a changed step is yellow: `loopness update`
And a result has its mark: `loopness service add`
And an error has a red `✗` with no `loopness:`, and the exit code does not change
And a line that is wider than the terminal goes on in the next row, below its text or its last column
And no word of such a line breaks, and an empty line stays empty

### SC381 — The output that is data

A person cannot run these commands (`docs/scenarios/access.md`). A program of Loopness can run them in a terminal.

Given a project, and a terminal
When a program of Loopness runs `loopness board list --json`, `loopness exec` or `loopness capture`
Then the output has no banner: it is the same text as with a pipe

### SC382 — The help, the version and a wrong command

Given a terminal
When a person runs `loopness --help`, `loopness service --help` or `loopness --version`
Then the output has the banner, then the help or the version
And the exit code is 0
And a command that does not exist, and `loopness service` with no action, have the banner too, and the exit code is 2
And in the terminal of an agent (`LOOPNESS_AGENT=api`), the help is plain text with no banner and no color

### SC383 — The start of a session

`loopness` attaches to the session, and tmux fills the screen at once. So it shows no banner.

Given a terminal
When a person runs `loopness` in a folder with no project
Then the error has the banner
And `loopness --no-attach` and `loopness --stop` have the banner above their result
And the question for the project, and the question for the sync of a work, have the banner above them

### SC400 — The bars of the banner have the height of the L

Given a terminal with 80 columns and true color
When a person runs `loopness doctor`
Then the 5 rows of the banner are exactly these:

```
  ▄▄▄      ▄▄▄      ▄▄▄      ▄▖
  ███      ███      ███      █▌   ▗▄▄▄▖ ▗▄▄▄▖ ▄▄▄▄▖ ▄▄▄▄▖ ▗▄▄▄▖ ▗▄▄▄▄ ▗▄▄▄▄
  ███      ███      ███      █▌   █▌ ▐█ █▌ ▐█ █▌ ▐█ █▌ ▐█ █▙▄▟█ ▜▙▄▄▖ ▜▙▄▄▖
  ███      ███      ███      █▙▄▄ ▜▙▄▟▛ ▜▙▄▟▛ █▙▄▟▛ █▌ ▐█ ▜▙▄▄▄ ▄▄▄▟▛ ▄▄▄▟▛
                                              █▌
```

And the bars in rows 1 to 4 are red, yellow and green
And `install.sh` and `uninstall.sh` show the same 5 rows

### SC578 — A closed output

A person or an agent can read only the first lines of an output, for example with `head`. The command does its full work, and it prints no error text about the output.

Given a project with 20 tasks on its board
When a person runs `loopness board list` with an output that closes after the first line
Then the standard error has no text, and the exit code is 0
And an output that is closed before the first line gives the same result, also for `loopness --help`, `loopness --version`, `loopness info`, `loopness doctor` and `loopness board list --json`
And `loopness board add api "A task"` with a closed output adds the task, with no error text
And `loopness reviewer open api` with a closed output opens the lead and the review box
And a command that fails keeps its exit code and its error text
And a terminal that went away is a closed output too
And when the error output is closed too, for example with `2>&1 | head -1`, the exit code stays the exit code of the work
And a write error that is not a closed output, for example a full disk behind `> file`, does not stop the work: the error output tells it 1 time, and the exit code is 2 when the work gives 0
