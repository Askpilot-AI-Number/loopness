# Scenarios: the multiplexer

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/mux.rs`. They run on Linux and macOS, with tmux.

- Each test starts its own tmux server with `tmux -L <name>`. It never uses the tmux server of the person, and it reads no `tmux.conf`.
- The fake agent CLI `tests/fixtures/fake-agent.sh` shows `fake agent ready`. Then for each line that it reads, it shows `got: <line>`.

## Scenarios

### SC34 — A session on a private server

Given a private tmux server with no session `alpha`
When loopness makes the session `alpha` with the fake agent CLI
Then the session `alpha` exists on that server
And after loopness stops the server, the session `alpha` does not exist

### SC35 — Send a message and read the screen

Given a session with the fake agent CLI
When loopness types the text `hello` into the pane, and then pushes Enter
Then the screen of the pane shows `got: hello`

### SC36 — tmux key names and a semicolon are text

tmux reads `Enter` and `C-c` as key names. tmux 3.7c also removes a `;` at the end of an argument, because it reads it as the end of a command.

Given a session with the fake agent CLI
When loopness types the texts `Enter C-c ;`, `;;` and `a\;`, each followed by Enter
Then the screen of the pane shows `got: Enter C-c ;`, `got: ;;` and `got: a\;`

### SC37 — A pane option

Given a session with 1 pane
When loopness sets the pane option `@loopness-test` to `busy`
Then loopness reads `busy` from the option
And the pane option `@loopness-none`, which nobody set, has no value
