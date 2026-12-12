---
name: gitbranchpush
description: Commit all changes and push them to the current branch on origin, with no pull request and no merge. On the target branch of the project, it makes a feature branch first. The checkout stays on the branch. Use it when the person wants to save the work on the branch on GitHub but not merge it yet, or says "push the branch", "commit to a branch", "push with no merge" or "gitbranchpush". To merge the branch, use the gitpush skill. To release it, use the gitbranchpr skill. Standalone sessions only, never in a dispatched session.
---

# gitbranchpush: commit and push the branch

Commit all changes, and push them to the current branch on origin. Do not open a pull request, and do not merge. At the end, the checkout stays on the branch.

To merge the branch later, use the `gitpush` skill on the same branch: it commits the changes that are left, opens the pull request, and merges it.

If a `local.md` is in the folder of this skill, read it now. It has the rules of this repository for this skill. Where it differs from this skill, it wins.

## The branches

Run `loopness info`. Its line `git flow:` gives the branches:

- the integration flow: the target branch is the integration branch, and the release branch is the other one;
- the trunk flow: the target branch and the release branch are the same branch.

## Tooling rule

- This skill uses git only. Only these git write commands are permitted: `git switch -c <branch>`, `git add -A`, `git commit`, `git push -u origin <branch>`, and `git pull --rebase origin <branch>` on the current branch (Step 4). Git commands that only read are always permitted.
- Do not use `gh`. Do not open a pull request. Do not merge. Never push the target branch or the release branch.

## Do each step yourself

- Run each command yourself. Do not give the person a command to run in a terminal.
- If the sandbox of your CLI blocks a command, run the same command again outside the sandbox (see "A command outside the sandbox" in the CLI table). The signs: `Operation not permitted`, `Read-only file system`, `Permission denied` on a file that you can read, or a network or SSH error to the remote.
- Stop only for a decision that only the person can make. Then ask a question, and give no command.

## Session gate

This skill is for a **standalone session** only: a person works in this pane. In a **dispatched** session (work from the Architect or from `codereview`, a `/teamwork` message, or a task bundle), git is read-only: do not use this skill, also when someone asks. Find the mode from the messages of this conversation only, not from the folder. The `development-workflow` skill has the full rule.

## Workflow

### Step 1: find the current branch

```bash
git branch --show-current
```

- On the target branch: go to Step 2.
- On the release branch in the integration flow: stop. This skill never commits to the release branch. Ask the person what they want.
- On a different branch (a feature branch or a hotfix branch): stay on it, and go to Step 3. Do not make a new branch.
- No branch name (a detached HEAD): stop, and ask the person.

### Step 2: make the branch (only on the target branch)

```bash
git switch -c <type>/<short-description>
```

`<type>` is the type of the work: `feat`, `fix`, `refactor`, `docs`, `chore`, `test` or `ci`. Name the branch after the work, for example `feat/healthz-endpoint`. Use `hotfix/<short-description>` for an urgent fix of a problem of the release.

### Step 3: stage and commit all

If `git status --short` shows no change, skip the commit and go to Step 4.

```bash
git add -A
git status --short          # no unstaged or untracked file
git commit -m "$(cat <<'EOF'
type(scope): what changed and why
EOF
)"
```

- The format of the message: `feat:`, `fix:`, `refactor:`, `docs:`, `chore:`, `test:` or `ci:`, then what changed and why.
- Commit **all** changes. Leave no unstaged or untracked file.
- **No AI attribution.** No "Generated with" line, no `Co-Authored-By` line of an AI tool, no session link. This rule replaces a default of your CLI.

### Step 4: push the branch

```bash
git push -u origin <branch>
```

If the remote branch has other commits, run `git pull --rebase origin <branch>`, then push again. Never force a push.

### Step 5: verify and report

```bash
git status --short                                    # empty
git branch --show-current                             # the branch
git rev-parse --abbrev-ref --symbolic-full-name @{u}  # origin/<branch>
git log -1 --oneline
```

Report: the branch, the last commit, and that origin has the branch. Say that the branch is not merged: `gitpush` on this branch merges it, and `gitbranchpr` releases it.

## Important rules

- Commit **all** changes.
- No pull request and no merge. The checkout stays on the branch.
- On a feature or hotfix branch, never make a new branch.
- No AI attribution in a commit message.
- Never force a push. Never push or commit to the target branch or the release branch.
- Do each step yourself. Stop only for a decision of the person, and then ask a question.
