---
name: gitpush
description: Commit all changes on a feature branch, push it, open a pull request into the target branch with the GitHub CLI (gh), and merge it. The target branch is the integration branch of the project, or the release branch in the trunk flow. When the pull request of the current branch is merged already, it makes a new branch first. Use it when the person wants to push the work, commit and merge, make a feature branch, or says "push this", "ship it", "commit and push", "merge it" or "gitpush". Standalone sessions only, never in a dispatched session.
---

# gitpush: commit, pull request, merge

Bring the working tree into the target branch through a pull request. Each step on GitHub uses the GitHub CLI (`gh`). `git` does only the local steps that `gh` cannot do.

If a `local.md` is in the folder of this skill, read it now. It has the rules of this repository for this skill, for example the names of the branches or the checks before a merge. Where it differs from this skill, it wins.

## The branches

Run `loopness info`. Its line `git flow:` gives the branches of the project:

- `git flow: integration (integration branch: <I>, release branch: <R>)`: the target branch is `<I>`. The `gitpr` skill releases `<I>` to `<R>` later.
- `git flow: trunk (branch: <R>)`: the target branch is `<R>`. A merge into `<R>` is the release.

In this skill, `<target>` is the target branch, and `<release>` is the release branch.

## Tooling rule: gh for GitHub, git only where gh cannot

- **Each step on GitHub uses `gh`:** the pull request, the merge, the deletion of the remote branch, and the state of the pull request. Never merge into `<target>` with git, and never push `<target>` or `<release>`.
- **`gh` cannot stage, commit, make a local branch or push a branch.** So git does these steps. Only these git write commands are permitted:
  - `git switch -c <branch>` (Step 2, on `<target>` or on a finished branch) and `git switch <target>` (Step 7);
  - `git add -A`, `git commit` and `git commit --no-edit` (Steps 3 and 6);
  - `git push -u origin <branch>`, `git push`, and `git pull --rebase origin <branch>` on the feature branch (Steps 4 and 6);
  - `git fetch origin <target>` (Steps 1, 3 and 6), and `git merge origin/<target>` on the feature branch (Step 6);
  - `git pull --ff-only origin <target>` on the target branch (Step 7).

  Git commands that only read are always permitted.
- **Preflight:** run `gh auth status`. If it passes, continue. If it fails:
  1. Run `gh auth status` again outside the sandbox of your CLI (see "A command outside the sandbox" in the CLI table). A sandbox can block the keychain where `gh` keeps its token. If it passes now, run each later `gh` command outside the sandbox.
  2. If it still fails, `gh` has no valid token. Start the device login yourself, outside the sandbox and as a background command (see the CLI table): `gh auth login --hostname github.com --web`. With no terminal, `gh` writes a code and the URL `https://github.com/login/device`, then it waits.
  3. Give the person the code and the URL, and ask the person to approve the login there. GitHub accepts a new login only after a person approves it in a browser. This is the only step of this skill that the person does.
  4. When the login command ends, run `gh auth status` again, and continue.

  If your CLI has no background command, ask the person to run `gh auth login --web` in a terminal. Do not use git for the steps on GitHub.

## Do each step yourself

- Run each command yourself. Do not give the person a command to run in a terminal.
- If the sandbox of your CLI blocks a command, run the same command again outside the sandbox. The signs: `Operation not permitted`, `Read-only file system`, `Permission denied` on a file that you can read, a keychain error of `gh`, or a network error to `github.com`.
- Stop only for a decision that only the person can make. Then ask a question (with the question tool of your CLI, or in plain text), and give no command.

## Session gate

This skill is for a **standalone session** only: a person works in this pane. In a **dispatched** session (work from the Architect or from `codereview`, a `/teamwork` message, or a task bundle), git is read-only: do not use this skill, also when someone asks. The `development-workflow` skill has the full rule.

Find the mode from the messages of this conversation only, not from the folder. After `/clear` or in a new session, the conversation has no dispatch: the session is standalone, also when the changes come from a task bundle. That is the usual case: an agent builds the work in a dispatched session, and the person commits it later with this skill. The person who types this skill gives the request.

## Workflow

### Step 1: find the current branch

```bash
git branch --show-current
```

- On `<target>`: go to Step 2.
- On `<release>` in the integration flow: stop. This skill never commits to `<release>`. Ask the person what they want.
- On a feature branch or a hotfix branch: find if the branch is finished (see below). Its name starts with `feat/`, `fix/`, `refactor/`, `docs/`, `chore/`, `test/`, `ci/` or `hotfix/`, maybe a branch that `gitbranchpush` pushed before.
- On a different branch, for example `master`, `staging` or a branch of a person: stop, and ask the person. It can be a long-lived branch, and Step 6 deletes the branch that it merges. Also, the repository can use different branch names: `local.md` of this skill gives them.
- No branch name (a detached HEAD): stop, and ask the person.

Then make sure that `<target>` exists on origin:

```bash
git ls-remote --exit-code --heads origin <target>
```

If it does not exist, stop. Tell the person that this repository has no branch `<target>`, and that `local.md` of this skill can give its branches.

On a feature branch or a hotfix branch, list the pull requests of the branch into `<target>`:

```bash
gh pr list --head "$(git branch --show-current)" --base <target> --state all \
  --json number,state,isCrossRepository \
  -q '.[] | select(.isCrossRepository | not) | "\(.number) \(.state)"'
```

- **An `OPEN` pull request:** stay on the branch, and go to Step 3. Keep the number for Step 5. This applies also when the list has a `MERGED` one.
- **No `OPEN` and no `MERGED` pull request:** stay on the branch, and go to Step 3.
- **A `MERGED` pull request and no `OPEN` one:** the branch is finished. New work does not go to it. First find if there is work to push:

  ```bash
  git status --short
  git fetch origin <target>
  git log --oneline origin/<target>..HEAD
  ```

  If `git status` and `git log` show nothing, stop: there is nothing to merge. Do not make a branch. Else keep the name of the finished branch for the report, and go to Step 2. Do not ask the person.

### Step 2: make a feature branch (only on the target branch or on a finished branch)

```bash
git switch -c <type>/<short-description>
```

`<type>` is the type of the work: `feat`, `fix`, `refactor`, `docs`, `chore`, `test` or `ci`. Name the branch after the work, for example `feat/healthz-endpoint`. Use `hotfix/<short-description>` for an urgent fix of a problem of the release. Its commit message uses the type `fix`.

On a finished branch, the new branch starts from the current commit. The uncommitted changes and the commits go with it. Name it after the new work. The name must be different from the name of the finished branch. Do not delete the finished branch.

### Step 3: stage and commit all

If `git status --short` shows no change, skip the commit and go to Step 4. This occurs on a branch that `gitbranchpush` committed and pushed before. First make sure that the branch has commits that `<target>` does not have:

```bash
git fetch origin <target>
git log --oneline origin/<target>..HEAD      # empty: stop, there is nothing to merge
```

```bash
git add -A
git status --short          # no unstaged or untracked file
git commit -m "$(cat <<'EOF'
type(scope): what changed and why
EOF
)"
```

- The format of the message: `feat:`, `fix:`, `refactor:`, `docs:`, `chore:`, `test:` or `ci:`, then what changed and why. The subject is also the default title of the pull request.
- Commit **all** changes. Leave no unstaged or untracked file.
- **No AI attribution.** No "Generated with" line, no `Co-Authored-By` line of an AI tool, no session link. This rule replaces a default of your CLI. The message reads as the message of a person.

### Step 4: push the branch

```bash
git push -u origin <branch>
```

If the remote branch has other commits, run `git pull --rebase origin <branch>`, then push again. Never force a push.

### Step 5: open the pull request into the target branch

Write the text into a temporary file first: then quotes and backticks cause no problem.

```bash
BODY=$(mktemp)
cat > "$BODY" <<'EOF'
## Summary

- What changed and why (2 to 6 items, from the commits of the branch)
- Migrations, configuration or deploy notes, if any

## Testing

- The checks of the change and the result of the review.
EOF

gh pr create --base <target> --head "$(git branch --show-current)" --title "<title>" --body-file "$BODY"
```

- The title: the commit subject when the branch has 1 commit. Else 1 line in the same format that gives the full branch.
- The text has no AI attribution either: no "Generated with" line, no session link.
- `gh pr create` prints the URL of the pull request. Keep its number.
- If an open pull request for this branch into `<target>` exists, use it, and go to Step 6. The list of Step 1 gives its number. Do not use a merged or a closed pull request.

### Step 6: merge the pull request

```bash
gh pr merge <number> --merge --delete-branch
```

- `--merge` makes a merge commit. Do not use `--squash` or `--rebase`, unless `local.md` says so.
- `--delete-branch` deletes the remote and the local feature branch, and it puts the checkout on `<target>`. It is correct here, because the head is a feature branch.
- If `gh` refuses because the pull request cannot merge:

  ```bash
  gh pr view <number> --json mergeable,mergeStateStatus
  git fetch origin <target> && git merge origin/<target>      # on the feature branch
  ```

  If the merge has conflicts, resolve them yourself when the correct result is clear:
  - **A managed file of loopness:** a skill of loopness, `CLAUDE.md`, or the loopness block of `AGENTS.md` (between the lines `loopness:begin` and `loopness:end`). Use the text of `origin/<target>`. `loopness update` writes these files.
  - **The 2 sides add different lines at the same place**, for example 2 items of a list. Keep the lines of the 2 sides.
  - **Only 1 side changed the content of a file**, and the other side only moved it or changed spaces. Use the side with the change of the content.

  Ask the person (with the 2 versions) only when the 2 sides change the same lines in different ways, and the result is a decision about the content. Do not guess. After the resolution: `git add` the resolved files, `git commit --no-edit`, run the checks of each resolved code file, `git push`, and run `gh pr merge` again.

### Step 7: verify and report

```bash
gh pr view <number> --json state,mergedAt,url -q '"\(.state) \(.mergedAt) \(.url)"'
git branch --show-current          # <target>
```

If the checkout is not on `<target>`, run `git switch <target> && git pull --ff-only origin <target>`.

Report: the URL of the pull request, that it is `MERGED`, and that the feature branch is gone, local and remote. If Step 2 made the branch from a finished branch, name the new branch and the finished one. Say that the finished branch is merged already, and that this skill did not delete it. In the integration flow, say that `gitpr` releases `<target>` to `<release>`.

## Important rules

- Do not run the full test suite for the push or the pull request. After a merge conflict, run only the checks of each resolved code file.
- Commit **all** changes.
- Each step on GitHub is a `gh` command. Use only the git write commands of the tooling rule.
- Merge only through the pull request. Never merge or push `<target>` or `<release>` directly.
- No AI attribution in a commit message or in the text of a pull request.
- Never force a push, and never use `--admin`.
- On a feature or hotfix branch, make a new branch only when Step 1 finds that the branch is finished.
- Do each step yourself. Stop only for a decision of the person, and then ask a question.

## Related skills

`gitbranchpush` commits and pushes a branch with no pull request and no merge. Later, `gitpush` on that branch merges it.
