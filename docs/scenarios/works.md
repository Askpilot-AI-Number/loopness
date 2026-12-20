# Scenarios: works

Each scenario has 1 test. The name of the test starts with the ID of the scenario in lower case.
The tests are in `tests/works.rs` (Linux and macOS). They use real git repositories in a temporary folder, with a local bare repository as `origin`. Each test uses a private tmux server, so a command that looks for the session of a work never reads the tmux server of the person. The tests of a session use the fake agent CLI.

A work is a second session for 1 task, with a git worktree for each repository, so 2 tasks can go on at the same time (decision D7).

- **The work folder** is `.loopness/works/<name>/`. Git ignores `works/`. A name has lower case letters, digits, `-` and `_`, and 32 characters or fewer. It starts with a letter or a digit.
- **The branch** of each worktree is `work/<name>`. **The session** is `<project>-<name>`.
- **The code root** of a work is `.loopness/works/<name>/tree/`. The worktree of the repository at `<root>/<R>` is `tree/<R>`, and the worktree of the root repository is `tree/`. So the folder of a service in a work is `tree/<service path>`. A repository with more than 1 service has 1 worktree.
- **The services of a work** are the services whose folder in the code root is in a worktree of the work. A folder of the code root that is not in a worktree (for example `tree/` itself, when only a nested repository has a worktree) is not a service of the work.
- **The worktrees of a work** are the folders of the code root with the `.git` file of a worktree. `work close` and `work list` read them from the folders, not from the config: a worktree of a service that the config does not have any more is still a worktree of the work.
- **The keep rule:** a worktree stays when it has an uncommitted file, or a commit of its HEAD or of its branch that no other branch and no remote has. `work close` removes a worktree, and its branch, only when nothing of the person is lost. `git branch -D` deletes a branch with no commit of its own: `-d` refuses it after a sync, because the local base branch is older.
- **The Architect and codereview** of a work use their main folders. A worktree needs no changed copy of a skill: a skill has no absolute path (decision D8).
- **The state of a work** is `.loopness/works/<name>/state/`: its board, its loop log, its grid and its send lock. The events of the reviews stay in the main `state/`, with the key `work`.
- **How a command finds its work:** each pane of the session of a work has `LOOPNESS_WORK=<name>`. A folder in the code root gives its work too. The session has the option `@loopness-work` for the buttons of the title lines. A pane and a job of the main session have an empty `LOOPNESS_WORK`: tmux 3.7c gives a `run-shell` job the environment of a session, and that can be the session of a work.
- **A session of a project:** the session of a work has the name `<project>-<name>`, and a different project can have that name. Loopness acts on a session only when its option `@loopness-root` is the root of the project.
- **The sync base** is the integration branch of the git flow, else the release branch, on `origin`. git 2.54.0 resolves a relative URL of `origin` from the current folder, so a worktree needs a full URL.
- **`work_copy`:** `[[services]] work_copy = [".env"]` names the files that git ignores and that a new worktree needs. The paths are relative to the service folder, with no `..`.

## Scenarios

### SC226 — Open a work

Given the project `shop` with the service `api`, a git repository on the branch `main`
When a person runs `loopness work open fix api`
Then `.loopness/works/fix/tree/api` is a worktree of `api` on the new branch `work/fix`, at the commit of `main`
And the output says `worktree made: api (new branch work/fix from main)`
And the main folder of `api` has no uncommitted file, so the output has no note of uncommitted files
And the main folder of `api` is still on `main`, with no change
And a second `loopness work open fix api` says `worktree exists: api`
And `loopness work open Fix api` fails: `Fix` is not a work name
And `0-a_b` and a name of 32 characters are work names, and `a.b` and a name of 33 characters are not
And `loopness work open fix2 api docs` fails when the folder of `docs` is not in git, and the work `fix2` gets no worktree and no folder

### SC227 — A repository with 2 services

Given the repository `backend` with the services `api` (path `backend/api`) and `worker` (path `backend/worker`)
When a person runs `loopness work open fix api`
Then `.loopness/works/fix/tree/backend` is the only worktree of `backend`
And `git worktree list` of `backend` has the main folder and the worktree
And `loopness work list` shows the 2 services of the work with the 1 worktree

### SC228 — The files of a new worktree

Given the service `api` with `work_copy = [".env"]`, an ignored file `.env`, the skills of Loopness in `.claude/skills`, and the managed file `api/AGENTS.md` in the lock file that the branch does not have
When a person runs `loopness work open fix api`
Then the worktree has the file `.env` of the main folder
And the worktree has the link `.agents/skills` to `../.claude/skills` (Linux and macOS)
And the output names only `api/AGENTS.md`: a managed file that the branch does not have, with "commit them in the main folder"
And when a person removes the link, the next `loopness work open fix api` makes it again
And a `work_copy` path with `..` fails the config check

### SC229 — The session of a work

Given the running session `shop`
When a person runs `loopness --work fix --no-attach`
Then the session `shop-fix` runs, with the Architect pane in `.loopness/the-architect` and the board pane
And the Architect pane of `shop-fix` has `LOOPNESS_WORK=fix`, and the session has `@loopness-work` = `fix`
And the session `shop` does not change
And `loopness --work fix --stop` stops `shop-fix`, and `shop` still runs

### SC230 — A service pane in a work

Given the session `shop-fix` of the work `fix` with no worktree
When the Architect of the work runs `loopness pane open api`
Then the work gets the worktree of `api`, and the pane of `api` starts in `.loopness/works/fix/tree/api`
And `loopness where api` in the work gives that folder
And `loopness where web` in the work fails with the exit code 2: "the work fix has no worktree of web. Click web in the board of the work, or tell the Architect: the worktree comes with the pane."
And `loopness info` in the work shows `work: fix` and the worktree folder of `api`

### SC231 — The state of a work

Given the work `fix` of `api`
When the Architect of the work runs `loopness board add api "Fix the filter"` and `loopness log "a line"`
Then `.loopness/works/fix/state/board.json` has the task, and `.loopness/works/fix/state/loop.log` has the line
And the main board and the main loop log do not change
And the board pane of the work shows the task: it reads the board of the work
And a SHIP task of the work whose commit the board check finds from the worktree folder, with no `LOOPNESS_WORK`, gives the `COMMITTED` message to the Architect of the work
And the event `opened` of a reviewer of the work has `"work":"fix"` in `.loopness/state/reviews.jsonl`

### SC232 — exec and the gate in a work

Given the work `fix` with the services `api` (`host`), `web` (`compose-run`) and `jobs` (`docker-exec`, container `jobs-1`)
When the agent `api` of the work runs `loopness exec pwd`, and the Architect runs `loopness exec --agent web --print npm test` and `loopness exec --agent jobs --print pytest` in the work
Then `pwd` prints the worktree folder of `api`
And the command of `web` runs in its worktree folder
And `docker inspect` gives the compose project `shop`, the service `jobs`, the working folder and the compose file of the main folder of `jobs`
And the command of `jobs` is `docker compose -p shop --project-directory <worktree of jobs> -f <worktree of jobs>/compose.yaml run --rm --no-deps -T --entrypoint "" jobs pytest`
And `loopness gate api` in the work runs the checks in the worktree folder
And a container with no compose labels fails, and the error names `compose-run`

### SC233 — The dirty check of send in a work

Given the session `shop-fix` with the pane of `api` in its worktree
When the main folder of `api` has a changed file, and the Architect of the work sends `/teamwork tasks/x/`
Then the message goes: the worktree is clean
And when the worktree has a changed file, the same send gives the exit code 5

### SC234 — Sync a work

Given the work `fix` of `api`, whose `origin` is a bare repository, with the release branch `main`
When `origin/main` gets 1 new commit, and a person runs `loopness work sync fix`
Then the worktree goes forward to it, and the output says `api: HEAD = origin/main · 1 new commit`
And when the worktree has a commit of its own and `origin/main` gets 1 more commit, the sync fails with the exit code 1, and the output says `fatal: Not possible to fast-forward, aborting. Nothing changed.`
And `loopness work sync fix --merge` then makes a merge commit, and the output says `api: HEAD has origin/main and 2 commits of its own`
And each result line is in the loop log of the work
And when the merge has a conflict, the output names the file with the conflict, and the exit code is 1

### SC235 — Close a work

Given the work `fix` with the clean worktree of `api` and the worktree of `web` with an uncommitted file
And a sync moved the branch of `api` to a new commit of `origin/main`, past the local `main`
When a person runs `loopness work close fix`
Then the worktree of `api` and its branch `work/fix` are removed: each commit of the branch is on `origin`
And the worktree of `web` stays, the output names its uncommitted file, the exit code is 1, and the work folder and its state stay
And after a commit in `web` that no other branch has, the next close keeps `web` too
And when each worktree is clean and has no commit of its own, the close removes the work folder

### SC236 — Remove 1 worktree

Given the session `shop-fix` of the work `fix` with the panes of `api` and `web`
When the worktree of `api` has an uncommitted file, and a person runs `loopness work remove fix api`
Then the remove fails with the exit code 1, and nothing changes
And while the reviewer `codereview-api` of the work runs, the remove fails too
And with no reviewer and a clean worktree, the pane of `api` closes, the worktree goes, and `web` stays
And a branch `work/fix` with a commit of its own stays in the repository, and the output says so

### SC237 — List the works

Given the work `fix` with the worktree of `api`, and the work `docs` with no worktree
When a person runs `loopness work list`
Then the output shows each work, whether its session runs, and for `api` its path, its uncommitted files and the commits that only its branch has
And when the session of `fix` runs, the output says so

### SC238 — A worktree of the root repository

Given the project root is a git repository with `.loopness/` in it, and the service `site` with the path `.`
When a person runs `loopness work open fix site`, then `loopness info` in `.loopness/works/fix/tree`
Then the output gives the root of the project, not the worktree, and `work: fix`

### SC239 — Close a work from the launcher

Given the running session `shop-fix` of the work `fix` with a clean worktree
When the Architect of the work (`LOOPNESS_WORK=fix`) runs `loopness --work fix --close`
Then the session `shop-fix` stops, and the work folder is removed
And the line `work closed: fix` goes into the main loop log: the work has no folder now

### SC240 — Close keeps the work of a person

Given the work `fix` with the worktrees of `api` and `web`
When the worktree of `web` has an uncommitted file, a person removes `web` from the config, and runs `loopness work close fix`
Then the worktree of `web` stays with its file, the output names its folder, and the exit code is 1
And when the worktree of `api` has a commit on a detached HEAD, `work close` keeps it too

### SC241 — A root repository with a nested repository

Given the project root is a git repository with the service `site` (path `.`), and the service `api` (path `api`) has its own repository in it
When a person runs `loopness work open fix api`
Then `site` is not a service of the work: `loopness where site` in the work fails with the hint of `pane open`
And `loopness work list` shows only the worktree of `api`, and it shows it 1 time when the work has a link to it
And `loopness work close fix` closes the work with the exit code 0
And the lock file has `AGENTS.md`, `api/AGENTS.md` and a file in `.loopness/`, and no branch has them
And `loopness work open root site` then names only `AGENTS.md`: `api/AGENTS.md` is of `api`, and the file in `.loopness/` is of no service

### SC242 — A job of the main session while a work runs

Given the reviewer `codereview-api` of the main session is busy, and the session `shop-fix` of a work runs
When the Architect runs `loopness reviewer close codereview-api` in the project, and the reviewer gets idle
Then the job of the scheduled close closes the reviewer of the main session

### SC243 — A session of a different project

Given the project `shop`, and the project `shop-api` whose main session `shop-api` runs
When a person runs `loopness work close api` and `loopness work list` in `shop`, with the work `api` of `shop`
Then the session `shop-api` still runs, and `work list` says that the session of the work does not run
And `loopness --work api --no-attach` in `shop` fails: the session `shop-api` is of a different project

### SC244 — The close button of the Architect of a work

Given the session `shop-fix` of the work `fix` in a terminal, with tmux 3.7 or newer
When the person clicks the close button of the Architect, then Yes
Then the session `shop-fix` stops, and the line of the close button is in the loop log of the work

## The git state, the live view and the sync at the start (S9b)

- **`loopness work sync NAME [SERVICE…] --events`** writes 1 JSON line for each event: `start` (the work and the worktree labels), `progress` (the label, the part from 0 to 1, and the step), `done` (the label, ok, the text, and the new commits), `end` (ok), and `error` (the text).
- **The fetch of the sync popup and of the sync at the start** has the guards of the fetch of the board: no question of git or of ssh (`GIT_TERMINAL_PROMPT=0`, `GCM_INTERACTIVE=never`, and `ssh -o BatchMode=yes` when the person has no ssh command of their own), its own process group, and a time limit of 60 seconds (`LOOPNESS_FETCH_TIMEOUT`, in seconds). After the limit, Loopness stops git and the processes of git. A plain `loopness work sync` in a terminal has no guards: git can ask the person for a password, as before.
- **The fetch** is `git fetch --progress origin <base>`. git 2.54.0 writes the percent of each phase to its error output also in a pipe: `remote: Counting objects:  50% (5/10)`. A small fetch has only the phases of the remote (`Enumerating`, `Counting`, `Compressing`): git shows a local phase (`Receiving objects`, `Resolving deltas`) only after a delay. The fetch is the part 0.02 to 0.6 of the bar of a worktree.
- **The live view** has 1 row for each worktree: a spinner, then a check mark, a warning sign (nothing changed, or nothing lost) or a cross; the label; a bar of `▇` cells with the part that is done; the percent; and the step or the result. Below the rows: a bar for all the worktrees with the count and the seconds, then the end line. With no color (a test), the rest of a bar is `░`.
- **The sync at the start of a work:** `loopness --work NAME` in a terminal, when the session of the work does not run and the work has a worktree, lists the worktrees and asks whether to bring them forward to the base on origin. Yes shows the live view in the terminal. A sync that fails does not stop the start. `LOOPNESS_WORK_SYNC_AT_START=0` turns the question off.

### SC245 — The git state of a worktree

Given the worktree of `api` in the work `fix`, with 1 commit of its own, 1 new commit on `origin/main` after a fetch, and 1 uncommitted file
When the board reads the git state of the worktrees of the work
Then the state of `api` has the branch column `(1, 1)` and the files `1`

### SC248 — The events of a sync

Given the worktree of `api` in the work `fix`, 1 commit behind `origin/main`
When a person runs `loopness work sync fix --events`
Then each line of the output is a JSON event: `start` with the label `api`, `progress` steps of `api` with a fetch step that has the percent of a phase of git (`fetch: counting objects 100%`), `done` with `ok`, the text `HEAD = origin/main · 1 new commit` and 1 new commit, then `end` with `ok`
And the step `fetch: counting objects 100%` has the part 0.136 of the bar
And the progress line `remote: Counting objects:  50% (5/10)` gives the phase `Counting objects` at 50 percent, and a line with no percent gives none
And `Counting objects` at 50 percent is 0.15 of the fetch, and a phase that is not in the list gives no part

### SC253 — The sync at the start of a work

Given the work `fix` with the worktree of `api` 1 commit behind `origin/main`, and no session of the work
When a person runs `loopness --work fix --no-attach` in a terminal, and answers `y`
Then the terminal shows the question, then the live view and the line `1 of 1 worktrees are at origin/main`, and the session `shop-fix` runs
And the question stays on the screen, with the answer (SC394)
And the worktree is at `origin/main`
And a terminal that cannot show the question (`TERM=dumb`) starts the session with no sync
And with `LOOPNESS_WORK_SYNC_AT_START=0`, the start asks no question
And when the output goes to a file, the start asks no question
And in a terminal of 80 columns, a sync that fails (the worktree has a commit of its own, and origin has a new commit) shows each row of the view 1 time, also when its end line is wider than the terminal

### SC254 — A fetch that waits

Given the worktree of `api` in the work `fix`, whose `origin` is an ssh URL, and an `ssh` program that waits
When a person runs `loopness work sync fix --events` with `LOOPNESS_FETCH_TIMEOUT=2`
Then the sync ends after the limit: the `done` event of `api` is not ok, and its text says that git gave no answer in 2 seconds and that nothing changed
And `ssh` ran 1 time, with the option `BatchMode=yes`: the sync tries a fetch again only after a lock (SC262)
And the `ssh` process is stopped

### SC262 — A sync during an other fetch

Evidence: in CI (2026-12-13), the first fetch of the board of a new work session and the fetch of `work sync` ran at the same time, and git refused the second update of `refs/remotes/origin/main` (SC235). A sync with the sync cell during the fetch of the board (every 2 minutes) can meet the same lock. The review ran the 2 fetches at the same time 200 times with git 2.54.0: each time, 1 of them failed with `cannot lock ref '…': is at X but expected Y`. A lock file of an other fetch gives `cannot lock ref '…': Unable to create '….lock': File exists`. The test uses the lock file, because it gives the same failure at a known time.

Given the worktree of `api` in the work `fix`, 1 commit behind `origin/main`, and the lock file `refs/remotes/origin/main.lock` of an other fetch in the repository of `api`
When a person runs `loopness work sync fix api`, and the lock goes after 1 second
Then the sync tries the fetch again, and it is good: `api: HEAD = origin/main · 1 new commit`
And the sync tries again for 10 seconds at most from the first lock. Then its text is the line of git with `cannot lock ref`. git 2.54.0 gives `cannot lock ref` and `(unable to update local ref)` for such a fetch.

### SC281 — A CLI change in a work

In the review of S11b: `loopness model` and `loopness update` wrote the hook files and the rules files only into the main folders. A worktree got them only when `work open` made it. So a service that changed to Codex in an open work had no rules in its worktree, and its commands of the loop asked the person again.

Given the work `fix` with a worktree of `api`, and `api` on Claude Code
When the person runs `loopness model api --cli codex`
Then the folder of `api` and its worktree have `.codex/rules/loopness.rules`, and the output names the 2 files
And after the file of the worktree is removed, `loopness update` writes it again

### SC306 — The edges of work open

Given a project with `api`, `web` in the repository of `api`, and `ext`, a link to a repository outside the project
When a person runs `work open` and `work close` at their limits
Then `work close` of a work that does not exist gives an error with the works, or `none`
And `work list` with no work tells that `work open` makes one
And `work open` with a service that does not exist gives an error with the services
And a service whose repository is not in the project gives an error
And a folder in the place of a worktree that is not a worktree gives an error
And `work open fix api web` makes 1 worktree for the repository of the 2 services
And it tells the number of files that are not committed in the main folder
And it copies a folder of `work_copy` with its files, and skips a file that the worktree has and a file that does not exist

### SC307 — The git edges of work open

Given a project with the service `api` on Codex
When the branch of the work exists, the worktree continues it
And when the main folder has the branch of the work, git cannot make the worktree, and Loopness gives the error of git
And when the main folder has no branch, the new branch starts from its HEAD
And a file in the place of the worktree and no folder for the worktree each give an error
And when the branch has files in the places of the rules file of Codex and of the skills link, `work open` tells that the hook files were not written and the skills links were not made
And it names the first 3 managed files that the branch does not have, and the number of the others
And a managed file in `.loopness/` is of no service

### SC308 — The edges of close, remove and sync

Given a work `fix` with a worktree of `api`
When a person runs `work remove`, `work sync` and `work close` at their limits
Then `work remove` and `work sync` of a service with no worktree give an error
And `work sync` of a work that does not exist gives an error, also as an error event with `--events`
And a sync of a worktree that has the base tells that there are no new commits
And a worktree on a different branch stays as it is, and the sync tells it
And when git cannot start for the fetch, the sync tells it
And with the integration flow, the base is the integration branch
And the facts of the close popup have the commits of the worktree, and a service with no worktree gives an error
And when the branch of the work is gone, `work close` removes the worktree and tells that the branch stays
And when git cannot count the commits, the worktree stays
And when git cannot remove a worktree, `work close` and `work remove` give the error of git, or `git failed` when git gives no text
And when git cannot count the commits, `work remove` keeps the branch
And when Loopness cannot remove the folder of the work, `work close` gives an error
And at the start of a work with no worktree, Loopness asks no question
And `loopness --work NAME` makes the work, and `loopness --work NAME --stop` makes no work
And for 2 worktrees, the question names them, and a no gives no sync
And a slow fetch with a phase of git that the view does not show ends, and the start continues

### SC313 — The ssh command and the stop of a fetch

Given a work whose repository has an ssh remote
When the sync fetches with the ssh command of the person in `GIT_SSH_COMMAND`
Then git uses that command, and Loopness adds no `BatchMode`
And when no `kill` program is on the `PATH`, the stop of a fetch that waits tries the signals, then stops git itself
And the sync tells that git gave no answer

### SC320 — The popups of a work in the board

Given the board of a work with a worktree of `api`
When a person uses the sync cell and the close cell of the board
Then a click on the folder of the worktree, not on its red cell, opens nothing
And a second click while a popup shows opens no second popup
And No in the sync popup and in the close popup changes nothing
And a sync that fails tells that it did not complete, and a remove that git refuses tells that the worktree stays
And when the agent of `api` works and a review of `api` runs, the sync popup warns about both
And after the new panes change the size of the board, the sync cell and the close cell open their popups
And when the client goes before the popup shows, the board tells the error of tmux
And with no client, the board tells that it has no client

### SC334 — A file to copy that Loopness cannot read

Given the service `api` with `work_copy = ["secret.txt"]`, and a `secret.txt` that Loopness cannot read
When the person runs `loopness work open fix api`
Then the output has the line "api: cannot copy secret.txt from the main folder:" with the cause
And the work is complete: the worktree has the files of the agents, and the loop log has the line of the worktree

### SC361 — The errors of a Docker command on a worktree

Given the work `fix` with the service `jobs` in the exec mode `docker-exec`
When the Architect runs `loopness exec --agent jobs --print pytest` in the work
Then a container that docker cannot read gives `cannot read the container` with the error of docker
And a container with too few labels gives `docker inspect gave no labels`
And a compose folder that is not in the repository of the service gives an error with the 2 paths
And a folder of the service that is not in a git repository gives `is not in a git repository`
