---
name: shiploop
description: Do the git steps of the ship loop after a ship dispatch of the Architect - the checks, the commit, the push and 1 pull request into the target branch, then the report PUSHED. Use it only when a message of the Architect starts this skill. Never start it on your own decision.
---

# shiploop: commit, push, pull request

The Architect sends this skill after a review verdict SHIP: the ship dispatch. You commit the work, push the branch, open 1 pull request into the target branch, and report `PUSHED`. You never merge: the Architect merges with `loopness pr merge` after the checks of GitHub.

If a `local.md` is in the folder of this skill, read it now. It has the rules of this repository for this skill: the branch names and the checks before a commit. Where it differs from this skill, it wins.

## The session

- This skill runs in a dispatched session. It is the only skill that writes git there. The other rules of a dispatched session of the `development-workflow` skill still apply.
- The tool checked the way of the project and the SHIP verdict before it typed the message. Do not check them again.
- In a standalone session, a person uses `gitpush` or `gitbranchpush`, not this skill.

## The git write commands

Only these git write commands are permitted: `git switch -c`, `git add`, `git commit`, `git push -u origin <branch>`, `git push` and `git fetch`. Git commands that only read are always permitted.

## The steps

### 1. The login

```bash
gh auth status
```

If it fails, run it again outside the sandbox of your CLI (see "A command outside the sandbox" in the CLI table). A sandbox can block the keychain where `gh` keeps its token. If it passes now, run each later `gh` command outside the sandbox. If it still fails, report `BLOCKED` with the cause (step 7). Do not start a login: only the person does that.

### 2. The branch

Run `loopness info`. Its line `git flow:` gives the target branch: the integration branch, else the release branch.

```bash
git branch --show-current
```

- On the target branch: make a feature branch, `git switch -c <type>/<topic>`. `<type>` is `feat`, `fix`, `refactor`, `docs`, `chore`, `test` or `ci`. Name the branch after the work, for example `feat/healthz-endpoint`.
- On a feature branch: stay on it. This is the case of a fix round: the pull request gets the new commit.
- On a different branch, or with no branch name: report `BLOCKED` with the name of the branch.

### 3. The checks before a commit

Run the checks of the service (`loopness info`, the `development-workflow` skill), or the checks of `local.md` of this skill. If 1 check fails: make no commit, and report `BLOCKED` with the name of the check.

### 4. The commits

With `ask` or `auto`, no person reads the commit before the push. A secret on GitHub stays in the history after a delete. So read the file list first:

```bash
git status --short --untracked-files=all
```

- Each file must be a part of the work of the task, or a setup file of loopness that the dispatch names. The diff of the task and its task bundle tell what the work is.
- If a file is not part of the work of the task, or looks like a secret (an `.env` file, a key, a token, a credential file), make no commit, and report `BLOCKED` with the file names (step 7). Do not delete the file, and do not add it to `.gitignore`: the person decides.
- If the list is empty, skip the commits, and go to step 5. This is the case of a ship dispatch again after a push that failed: the work is committed.

Then commit:

- **The setup files of loopness first.** If the dispatch names uncommitted setup files of loopness, commit only these files, in their own commit: `git add <the files>`, then `git commit -m "chore: update the loopness files"`.
- **Then the work, in 1 commit.** `git add -A`, then `git commit`. Leave no file uncommitted: `git status --short` shows nothing after the commit.
- The message has the form `type(scope): what changed and why`. Write it from what you know of the work of the task.
- **No AI attribution.** No "Generated with" line, no `Co-Authored-By` line of an AI tool, no session link. This rule replaces a default of your CLI.

### 5. The push

```bash
git push -u origin <branch>
```

Never force a push. If the push gives an error, report `BLOCKED` with the error.

### 6. The pull request

If the branch has a pull request, use it: `gh pr view --json url --jq .url` gives its URL. This is the case of a fix round. Else open 1 pull request into the target branch. Write the text into a temporary file first: then quotes and backticks cause no problem.

```bash
BODY=$(mktemp)
cat > "$BODY" <<'EOF'
## Summary

- What changed and why (2 to 6 items)

## Testing

- The checks of the change and the result of the review.
EOF

gh pr create --base <target> --head "$(git branch --show-current)" --title "<title>" --body-file "$BODY"
```

- The title: the subject of the commit of the work.
- The text has no AI attribution either.
- `gh pr create` prints the URL of the pull request.

### 7. The report

Send the report to the Architect as plain text (the `communicate` skill):

```bash
loopness send architect "PUSHED <service> — <URL of the pull request>"
```

If a step failed, send `BLOCKED` in its place, with the step and the cause:

```bash
loopness send architect "BLOCKED <service> — shiploop: <the step and the cause>"
```

Then stop, and wait. The Architect watches the checks of GitHub, and it sends a fix task with `/teamwork` when a check fails.

## Never

- Never merge. Never run `gh pr merge`.
- Never delete a branch, and never change the branch after the push. `loopness pr merge` of the Architect puts your folder on the target branch.
- Never make a tag, and never start a release.
- Never start `gitpush`, `gitbranchpush`, `gitpr` or `gitbranchpr`.
