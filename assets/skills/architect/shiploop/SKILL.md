---
name: shiploop
description: Run the ship loop of a task after the review - the commit, the pull request, the GitHub checks, the fix rounds and the merge. Use it after a REVIEW COMPLETE report with SHIP, when a service reports PUSHED, and when the board sends CHECKS PASSED, CHECKS FAILED, CHECKS NONE or MERGED. The line ship of loopness info selects the way - person, ask or auto.
---

# shiploop: commit, pull request, checks, merge

The ship loop brings the SHIP work of 1 service into the target branch: the service commits and opens a pull request, GitHub runs the checks, and you merge it with `loopness pr merge`. This skill has the steps of the Architect. The service has its own `shiploop` skill for the git steps.

```
REVIEW COMPLETE (SHIP) ──► ship dispatch ──► PUSHED <service> — <URL>
                                                       │
                       board: CHECKS PASSED / CHECKS NONE ──► loopness pr merge ──► /clear
                       board: CHECKS FAILED ──► fix task ──► review ──► SHIP ──► ship dispatch again
```

## 1. Find the way

`loopness info` has the line `ship:`. Read it for each SHIP. Do not use it from memory: the person can change the key `ship` of `[git]` in `loopness.toml`, or give the session its own way with `loopness --ship`. Then `loopness info` has 1 more line, `ship of loopness.toml: <value>`. The line `ship:` is the way of the session: it applies.

Only the person changes the way. Never run `loopness --ship`, and never change the key `ship` of `loopness.toml`. If you think that a different way is better, tell the person.

| Value | What you do after SHIP |
|---|---|
| `person` | The ship loop does not run. The SHIP report of the `delegate` skill applies: tell the person that the work is ready to commit. Never send a ship dispatch. |
| `ask` | Ask 1 question for each service of the review: "Ship `<service>`: commit, pull request, merge. Yes or no?" A "yes" starts the loop for that task only. A "no" gives the rules of `person` for that task. |
| `auto` | Start the loop at once. Tell the person in the SHIP report. |

## 2. The ship dispatch

After REVIEW COMPLETE with SHIP, the task of the service has the status `ship` (the `delegate` skill). Then send the ship dispatch:

```bash
loopness send <service> "/shiploop tasks/<bundle>/"
```

- Always write `/shiploop`. `loopness send` makes the skill call of the CLI of the recipient.
- If the folder of the service has uncommitted setup files of loopness, name them in the message (the section "The setup files of loopness" of the `delegate` skill). The service commits them in their own commit, first.
- The message has no workflow suffix.
- Send no `/clear` to the pane before the ship dispatch. The service agent writes the commit message from what it knows.

`loopness send` types a ship dispatch only when the sender is the Architect, `ship` is `ask` or `auto`, the session is not the session of a work, the service has its own repository, and the service has 1 task or more with the status `ship`.

### The exit codes of the ship dispatch

| Exit code | Meaning | What to do |
|---|---|---|
| 0 | The CLI took the message. The tool set each `ship` task of the service to `pr`. | Wait for the messages (section 3). |
| 3 | The text is still in the input line, or a dialog came after the text: `send` pressed no Enter in it. | Run `loopness capture <service> 30`. If the CLI took the message, run `loopness board set <id> pr`. With a dialog, press no key and tell the person. |
| 7 | Nothing typed: the ship rules refuse the message. | Read the cause in the error, and tell the person. Do not send a different text. |

The other codes are in the table of the `delegate` skill.

## 3. The wait

Do not poll. 2 messages come:

- `PUSHED <service> — <URL of the pull request>` from the service.
- 1 line of the board, when the checks of the pull request ended.

The line of the board can name more than 1 task. Then it ends with `Board items B1, B2.`, not with `Board item B1.`

```
CHECKS PASSED <service>: pull request <n>, <k> checks. Board item <id>.
CHECKS FAILED <service>: pull request <n>: <check>, <check>. Board item <id>.
CHECKS NONE <service>: pull request <n> has no check. Board item <id>.
MERGED <service>: pull request <n>, not by the loop. Board item <id>.
```

A `BLOCKED` report of the service comes in place of `PUSHED`: for example a check before the commit failed, or `gh` has no login. Then go to section 6.

## 4. `CHECKS PASSED` or `CHECKS NONE`: merge

```bash
loopness pr merge <service>
```

- **Exit code 0:** the pull request is merged, and the task is `done` (trunk flow) or `integrated` (integration flow). The folder of the service is on the target branch. Send `/clear` to the service: `loopness send <service> /clear`. Tell the person the pull request and the merge commit.
- **Exit code 2:** read the cause.
  - If the cause tells you to run the command again, keep the task `pr`, and run `loopness pr merge <service>` again 1 time. For example: GitHub merged the pull request, but a local step after the merge failed.
  - For each other cause, or for a second exit code 2: set the task to `you` with the cause, `loopness board set <id> you -n "<cause>"`. Tell the person. Do not resolve a conflict, and do not merge in an other way.

**The way back after the answer of the person.** `loopness pr merge` accepts only a `pr` task, and a task gets `pr` only from `ship`. So run these 3 commands in 1 turn, with no other step between them:

```bash
loopness board set <id> ship
loopness board set <id> pr
loopness pr merge <service>
```

The new status `ship` records the HEAD of the folder. The board sets a `ship` task to `done` only after a new commit in a clean folder, so the 3 commands do not end the task. If `pr merge` gives the exit code 2 again, set the task to `you` again.

## 5. `CHECKS FAILED`: the fix round

1. Run `loopness pr status <service>`. It gives each check with its result. With the exit code 2, the branch of the service has no pull request: tell the person, and set the task to `you`.
2. Set the task to `build`: `loopness board set <id> build`.
3. Send a fix task with `/teamwork` in the same bundle, with the workflow suffix of the `delegate` skill. Give the checks that failed, the URL of the pull request, and that the work is committed on its branch.
4. After DONE: send a review of the uncommitted fix to a new reviewer (`loopness reviewer open <service>`, the `delegate` skill).
5. After SHIP: set the task to `ship`, and send the ship dispatch again (section 2). The service then commits on the same branch, and the pull request gets the new commit.

**The limit.** After 3 failed rounds of 1 pull request, set the task to `you`, and ask the person. A loop with no limit can use tokens with no end.

## 6. A `BLOCKED` report of the service

The report gives the step and the cause. The ship dispatch set the task to `pr`, but the service opened no pull request, or it opened none for the new commit.

**A check before the commit failed.** The work is not committed: it is the reviewed SHIP work, with the files of the folder.

1. Set the task to `build` first: `loopness board set <id> build`.
2. Send a fix task with `/teamwork` in the same bundle, with the workflow suffix of the `delegate` skill. Give the check that failed. Do not write that the work is committed. The folder has uncommitted files, so send with `--allow-dirty`: `loopness send --allow-dirty <service> "<message>"`.
3. After DONE: a review of the fix by a new reviewer. After SHIP: set the task to `ship`, and send the ship dispatch again (section 2). The limit of section 5 applies.

**The login, the push, the branch, or a file that is not part of the work.** A fix task cannot correct these causes: they need the person.

1. Set the task to `you` with the cause: `loopness board set <id> you -n "<cause>"`. Tell the person the cause and the file names of the report.
2. After the answer of the person: set the task to `ship` (`loopness board set <id> ship`), and send the ship dispatch again (section 2). The service commits what is not committed, and it pushes the branch.

## 7. `MERGED … not by the loop`

A person merged the pull request. Run `loopness pr merge <service>`: it does only the local steps. Then send `/clear` to the service, as in section 4.

## 8. No message

A call of `gh` can stop the watch of the board. If no line of the board comes in the usual time of the checks of that repository, run `loopness pr status <service>`. If each check ended, tell the person that the watch does not run.

## 9. More than 1 service

Each service has its own loop. The loops run at the same time. Send 1 ship dispatch to each service, and act on each line of the board for its service.

## Never

- Never send `/gitpush`, `/gitbranchpush`, `/gitpr` or `/gitbranchpr` to a pane. Only a person starts these skills. `loopness send` refuses them with the exit code 7.
- Never run `gh pr merge` or a git write command yourself. `loopness pr merge` is the only merge of the loop.
- Never start a release. A tag and a release workflow are not part of this loop.
- Never send a ship dispatch when `ship` is `person`, or for a task that the person did not approve with `ask`.
