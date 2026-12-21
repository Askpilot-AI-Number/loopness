# Works: more tasks at the same time

[← README](../../README.md)

A work is a second session of the same project for 1 task. Its services work in git worktrees, so the work never changes the files of your main folders. You can run more works at the same time: each one has its own branch, its own agents and its own board.

## Why worktrees

A git worktree is a second working folder of the same repository, on a different branch. 2 agents in 2 worktrees can change the same file at the same time, and neither one sees the change of the other. You merge the branches when each task is complete.

```
my-project/
  api/  web/                          loopness                    your main folders and branches
  .loopness/works/
    add-login/tree/api/  web/         loopness --work add-login   the branch work/add-login
    fix-invoice/tree/api/  web/       loopness --work fix-invoice the branch work/fix-invoice
```

Each `loopness` command in the sketch starts its own tmux session, with its own Architect, its own board and its own loop log. A service gets its worktree when the work opens its pane.

## Start, sync and close a work

```sh
loopness --work add-login            # make the work and start its session
loopness work sync add-login         # bring its worktrees forward to origin
loopness --work add-login --stop     # stop the session; the worktrees stay
loopness --work add-login            # restore the stopped session of the work
loopness --work add-login --close    # remove the clean worktrees and their branches
loopness work list                   # show each work
```

## The details

- Each repository of the work gets a git worktree on the branch `work/NAME`, from the current branch of its main folder. Your main folders do not change. A repository with more than 1 service gets 1 worktree.
- The worktrees are in `.loopness/works/NAME/tree/`, in the same layout as the project. Git ignores this folder.
- The work has its own tmux session (`<project>-NAME`), its own Architect pane, its own board and its own loop log. The Architect and the reviewers use their main folders, so a task bundle and a review are in the same place for each work.
- The session starts with the Architect and the board. A click on `api` in the board of the work gives `api` its worktree and opens its pane there. The Architect of the work can do the same.
- In a work, `loopness where api`, the checks, the messages and the reviews use the worktree of `api`. A `docker-exec` service runs `docker compose run` on its worktree: its container has the code of the main folder. A `compose-run` service with the path `.` needs a top-level `name:` in its compose file: with no name, compose takes the name of the folder, and the worktree folder of the root repository is `tree`.
- `work_copy = [".env"]` in a service of `loopness.toml` names the files that git ignores and that a new worktree needs. `loopness work open` copies them from the main folder. When it cannot read a file, it tells it, and the work opens with no copy of that file: copy it by hand.
- `loopness work sync NAME` brings each worktree forward to the integration branch on `origin` (the release branch in the trunk flow). It makes only a fast-forward. `--merge` makes a merge commit.
- Each work has its own workspace in `.loopness/works/NAME/state/`. `loopness --work NAME`, or `loopness` in a worktree folder of the work, restores the stopped session of the work, with each CLI in its worktree. `--new` starts a new session of the work.
- `loopness --work NAME --stop` stops the session, and the worktrees stay. When the work is complete and committed, `loopness --work NAME --close` removes the clean worktrees and their branches. It deletes nothing that is not committed or not pushed: such a worktree stays, and the command names its files and commits.
- `loopness work remove NAME api` removes 1 worktree, and `loopness work list` shows each work.

## The board of a work

- The board of a work shows 2 more lines below each service with a worktree: the branch of the worktree, then a gray worktree row with the path of the worktree and its git columns. The name of the work and its folder are above the version row.
- The branch of the main folder is dark yellow when the main session of the project has a pane of the service. The branch of the worktree is dark green when the session of the work has a pane of the service. Else a branch is gray.
- A click on the magenta cell of a service syncs its worktree: a question, then a progress bar for the fetch and the merge. A click on the red cell of a worktree row closes the worktree: the popup shows the uncommitted files and the commits that no remote has first. A worktree with an uncommitted file cannot close.
- When the session of a work starts in a terminal, Loopness asks whether to bring its worktrees forward to origin first. `LOOPNESS_WORK_SYNC_AT_START=0` turns the question off.
- The sync of the popup and of the start asks no question for a password: a remote that needs one fails at once. A fetch that gets no answer stops after 60 seconds (`LOOPNESS_FETCH_TIMEOUT`, in seconds, also for the fetch of the board). A plain `loopness work sync` in a terminal can ask you for a password.
