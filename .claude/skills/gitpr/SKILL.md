---
name: gitpr
description: Release the integration branch to the release branch with the GitHub CLI (gh) - open a pull request from the integration branch into the release branch, write a description of the release, find the next version from the earlier release pull requests and propose it as the title, ask the person to confirm the title, then merge the pull request. Use it when the person wants to release, "merge the integration branch into the release branch", "make the release pull request", "cut a version", or says "gitpr". Only for the integration flow. Standalone sessions only, never in a dispatched session.
---

# gitpr: release the integration branch

Bring the work of `origin/<integration>` to `<release>` through a pull request whose **title is the version of the release**. Each step uses `gh`. `git` only reads the local folder. Nothing local changes: no tags, no version in a file, no commit. The title of the pull request is the version.

## The branches

Run `loopness info`. Its line `git flow:` gives the branches:

- `git flow: integration (integration branch: <integration>, release branch: <release>)`: continue.
- `git flow: trunk (branch: <release>)`: stop. The project has 1 branch, and `gitpush` merges into it: there is no separate release. Tell the person.

## The rules of this repository

If a `local.md` is in the folder of this skill, read it now. It wins over this skill where they differ. It can give, for example:

- the form of the title, for example `vX.Y.Z [deploy:api]`;
- the deploy flags in the title, and what each flag deploys;
- the workflow that runs after the merge, and how to check it.

With no `local.md`, the title is `vX.Y.Z`. Never make up a flag: only `local.md` gives flags.

## Session gate

This skill is for a **standalone session** only: a person works in this pane. In a **dispatched** session (work from the Architect or from `codereview`, a `/teamwork` message, or a task bundle), do not use this skill, also when someone asks. Find the mode from the messages of this conversation only, not from the folder. The `development-workflow` skill has the full rule.

## Do each step yourself

- Run each command yourself. Do not give the person a command to run in a terminal.
- If the sandbox of your CLI blocks a command, run the same command again outside the sandbox (see "A command outside the sandbox" in the CLI table).
- Stop only for a decision that only the person can make, and then ask a question.

## Workflow

### Step 0: preflight

```bash
gh auth status
REPO=$(gh repo view --json nameWithOwner -q .nameWithOwner)
```

If `gh auth status` fails, do the preflight of the `gitpush` skill: outside the sandbox, then the device login. Do not use git for the steps on GitHub.

### Step 1: what goes into the release?

```bash
gh api "repos/$REPO/compare/<release>...<integration>" \
  --jq '{ahead: .ahead_by, behind: .behind_by,
         commits: [.commits[].commit.message | split("\n")[0]],
         files: [.files[].filename]}'
```

- `ahead` is 0: there is nothing to release. Say so, and stop.
- `behind` above 0 is usual: `<release>` has the merge commits of the earlier releases. It needs no action.
- Leave out the lines `Merge branch …` and `Merge pull request #…`. The other subjects are the material of the release notes.
- **A check of the local folder** (`gh` cannot see it):

  ```bash
  git status --porcelain
  git log --oneline origin/<integration>..HEAD
  ```

  A line here is **not** in this release. Tell the person, and ask: run `/gitpush` first, or release with no change?
- **An open release pull request:**

  ```bash
  gh pr list --base <release> --head <integration> --state open --json number,title,url
  ```

  If one is open, use it: change it in Step 4 with `gh pr edit`, and do not make a second one.

### Step 2: find the version

```bash
gh pr list --base <release> --state merged --limit 50 --json title,mergedAt \
  --jq '.[] | "\(.mergedAt[:10])  \(.title)"' | head -5
LAST=$(gh pr list --base <release> --state merged --limit 50 --json title --jq '.[].title' \
  | grep -oE '\bv[0-9]+\.[0-9]+\.[0-9]+' | sort -V | tail -1)
```

- `LAST` is the highest `vMAJOR.MINOR.PATCH` in the titles of the earlier releases. If there is none, propose `v0.1.0`.
- Propose the next version from the content of the release:
  - a commit subject of the release starts with `feat`: a **MINOR** step, `vX.(Y+1).0`;
  - else: a **PATCH** step, `vX.Y.(Z+1)`;
  - a **MAJOR** step only when the person asks for it.

### Step 3: ask the person for the title: a stop that you must do

Show, in this order:

1. The last release: `<title>` (`<date>`).
2. The proposed title, in the form of `local.md`, or `vX.Y.Z`.
3. What a merge with that title does, if `local.md` says it (for example a deploy).
4. The content of the release: 1 line for each commit, and the important files (migrations, workflows, Docker files, the lock file of the dependencies).

Then ask: **"Use this title, or give a different one?"**, and **wait for the answer** (with the question tool of your CLI, or in plain text). Never make or merge the pull request with a title that the person did not confirm: the title can start a deploy.

The confirmation of the title is the approval of the pull request **and** of its merge. Do not ask again, unless Step 5 finds a problem.

### Step 4: write the description, and open the pull request

```bash
BODY=$(mktemp)
cat > "$BODY" <<'EOF'
## <title>

### Changes

**Features**
- 1 item for each `feat` commit, in plain words

**Fixes**
- 1 item for each `fix` commit

**Other**
- refactors, documents, chores, CI

### Important files
- migrations, workflows, Docker files, the lock file, configuration: only when the release has them

### Deploy
- what this title starts, if local.md says it
- what to watch after the deploy
EOF

gh pr create --base <release> --head <integration> --title "$TITLE" --body-file "$BODY"
# for an open release pull request:
# gh pr edit <number> --title "$TITLE" --body-file "$BODY"
```

- The items come from the commit subjects, and from the commit texts when they add something. Group them. Do not paste a raw `git log`.
- **No AI attribution:** not in the title, not in the text, no session link.

### Step 5: check that it can merge

```bash
gh pr view <number> --json mergeable,mergeStateStatus,url
```

- `mergeable` must be `MERGEABLE`. `UNKNOWN` means that GitHub still calculates: wait some seconds, and run it again.
- `CONFLICTING`: **stop and report.** Never resolve a conflict between `<integration>` and `<release>` yourself.

### Step 6: merge

```bash
gh pr merge <number> --merge
```

Use exactly these flags:

- `--merge` makes a merge commit, and GitHub writes the title of the pull request into it. A deploy workflow can read that text.
- **Never `--delete-branch`:** the head branch is `<integration>`, and that flag deletes it.
- No `--subject` and no `--body`: the defaults put the title into the commit.
- No `--admin` and no `--auto`.

### Step 7: check the runs of the merge

```bash
OID=$(gh pr view <number> --json mergeCommit -q .mergeCommit.oid)
gh api "repos/$REPO/commits/$OID" --jq .commit.message       # has the title
gh run list --commit "$OID" --json databaseId,name,status,conclusion,url
```

- A run can need 10 to 30 seconds to show. Run the last command again 1 or 2 times before you say that no run started.
- If `local.md` tells how to check the deploy, do that check.
- `gh run view <id>` shows the jobs of a run.

### Step 8: report

The URL of the pull request, the title, the SHA of the merge commit, each run with its state, and each step that is left for the person.

## Important rules

- The title is the version `vX.Y.Z`, with the flags of `local.md` only.
- Ask for the title each time. Never merge with a title that the person did not confirm.
- `--merge` only. Never `--delete-branch`, `--squash`, `--rebase` or `--admin`.
- Nothing local: no tags, no change of a file, no commit, no switch to `<release>`.
- No AI attribution in the title or the text of the pull request.
- A release goes 1 way: after the merge, `<integration>` stays as it is. Do not merge `<release>` back.
