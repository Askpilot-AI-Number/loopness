# The board

[← README](../../README.md)

The board is the side pane of the Architect. It shows the tasks, the state of each agent and the git state of each service.

## The rows

- The task list: each task with its service and its status, from "planned" to "done". The Architect keeps it current. A click on the red cell of a task removes it, after a question.
- The service list: 1 row for each service. The cell before the name is green when the service has a pane, red when its pane waits for you, and dark gray with no pane.
- Below each service come 2 lines: the branch of its folder, then the path of its folder, with `~` for your home folder. A checkout of a commit shows `detached at <commit>`, and a folder that git cannot read shows `-`. The branch is dark yellow when the main session has a pane of the service, else gray. A path with no room keeps its end.
- The service list has half of the rows of the board pane at most. When it needs more rows, only the rows of the services scroll, and the last of them tells the lines above and below. The title, `architect`, `codereview` and the version row stay.
- The section `WAITS` is directly above the service list. It has 1 row for each thing that the board waits for: the checks or the merge of a pull request, or your commit. The row `architect` at the top shows a message that the Architect cannot get now ([A message that waits](#a-message-that-waits)). A red row shows a reviewer that is stuck ([A stuck reviewer](#a-stuck-reviewer)). The orange loader of the row moves while the board waits. The row tells the state, for example `PR 83: 15 of 21 checks`, and the time of the wait at its right end. With no wait, the section does not show. It has 1/4 of the rows of the board pane at most, then its rows scroll.
- The git columns of each service come from your git flow: the commits that are not on the remote, the commits that are not released, and the number of uncommitted files. The board fetches each repository each 2 minutes. The fetch changes only the `origin/...` refs, never your branches or your files.
- The row below the mouse pointer is dark gray, and the last row tells what the button below the pointer does.
- The last row shows the Loopness version. It is red when the Loopness repository has a newer release tag. The board checks each 10 minutes: `LOOPNESS_VERSION_CHECK=0` stops the check, and `LOOPNESS_RELEASES` gives a different repository, for example a mirror.

## The clicks and the wheel

- A click on a service opens its pane, or makes its pane the active pane. A click on a branch line or a path line does nothing.
- The mouse wheel moves the list below the pointer: the task list, the rows of `WAITS`, or the rows of the services. An arrow key moves the task list.
- A click on a row of `WAITS` opens a popup that shows what the board waits for and what comes next. It changes while it is open, and it stays open until you close it.
  - For a pull request: the task, the branch, the URL, and each check with its result and its time. The failed checks come first. `Open on GitHub`, or the key `o`, opens the pull request in your browser with `gh`. You can close the popup before the browser opens.
  - For a commit: the folder, the number of the uncommitted files, and the task.
  - For a message to the Architect: the message, the cause, and what you can do. `Go to the pane`, or the key `g`, shows the pane of the Architect.
  - For a stuck reviewer: its services, since when it is idle, and the time of the message to the Architect. `Go to the pane`, or the key `g`, shows its pane, also in a hidden window.
- A click on the blue cell at the end of a row opens the popup for the CLI, the model and the effort level of that agent. The pane of the agent gets the new values at the next start of its CLI, also at the restore of a stopped session.
- The blue cell of `codereview` opens the reviewers popup: a top row selects the lead reviewer or 1 of the 4 review parts, and each one can have its own CLI, model and effort level. A part with the values of the lead follows a change of the lead.
- In a small terminal, the rows of a popup scroll, and its buttons always show. Use the mouse wheel, Page Up, Page Down, Home, End or the arrow keys. The row above the buttons shows the number of the lines above and below.
- The 2 buttons at the left of its title line (tmux 3.7 or newer): red clears the board, and magenta shows the loop log.
- The "needs you" icon is at the right end of the title line (tmux 3.7 or newer): a rectangle with the number of the panes that wait for you. It is bright red with 1 pane or more, and grey with 0. The Architect, the services, and the reviewers with their parts in the hidden windows count. A task of the board does not count.
- A click on the icon shows the list of these panes. A click on a row goes to its pane, also in a hidden window, and Close closes the list. The icon of the board of a work counts the panes of that work only.
- The restore of a stopped session opens the board at its place. A board that you closed stays closed.

## A stuck reviewer

A reviewer can wait for a test run that does not end. Then the loop stops, and no agent sees it. The board checks this while its pane is open:

- A reviewer is stuck when it is idle for 30 minutes with no `REVIEW COMPLETE`, and its services, its parts and the gate of its parts mode do not work in that time. A pane that waits for you does not count: the "needs you" icon shows it. When a service works and its pane closes, the 30 minutes start at that moment.
- The Architect gets the message `REVIEWER IDLE` 1 time, and it looks for the cause. When the reviewer works and is idle for 30 minutes again, the Architect gets a second message.
- The section `WAITS` shows the red row `codereview-api  idle for 34 min`. The row has no loader, because nothing works there. It goes away when the reviewer works again.
- Loopness never closes and never restarts the reviewer.
- `[reviewers] idle_minutes` in `loopness.toml` changes the time, and 0 turns the check off: [The code review](code-review.md#a-reviewer-that-is-stuck).

## A message that waits

The board sends the Architect a message about a commit, the checks of a pull request, a merge and a stuck reviewer. It never types into your text: when the input line of the Architect has a draft, or its pane waits for you, the message waits.

- `WAITS` shows the row `architect  1 message waits`. Its popup shows the cause and the next step, for example `submit or delete the text in the input line of the Architect`. When no agent has a pane, stop and start the session: the start restores the Architect.
- The popup of a pull request and of a stuck reviewer also tells when its message still waits.
- The board tries again each 5 seconds. When the pane is ready, the Architect gets all the messages that wait in 1 message.
- A message that is not true any more goes away, for example `CHECKS PASSED` after a new commit. The loop log has a line `message dropped: ...` for it.
- A message also waits through a stop and a start of the session. The board pane sends it: with a closed board pane, it waits until you open the board.

## The commit of a task

- When you commit the work of a `SHIP` task, the board sees the commit, marks the task as done, and tells the Architect. The board does this check each 30 seconds.

## The pull request of a task

- With the ship way `ask` or `auto`, a `SHIP` task gets the yellow status `pull request` when the Architect sends the ship dispatch. It stays in the `READY` section.
- The board reads the pull request of each such task, 1 time in 30 seconds at the most. It tells the Architect when the checks passed, when a check failed, when the pull request has no check after 120 seconds, and when you merged it.
- When the board cannot read GitHub, the row of `WAITS` shows `cannot read GitHub`, and its popup shows the cause. The checks of the last good read stay in the popup.
- A commit does not end such a task. Only the merge of the Architect ends it.

## The board of a work

A work has its own board, with a row for each worktree. [Works](works.md#the-board-of-a-work) tells more.
