---
name: gitbranchpr
description: Release the current branch of this folder to the release branch with the GitHub CLI (gh) - open a pull request from the current branch (for example a feature or hotfix branch) into the release branch, write a description of the release, find the next version from the earlier release pull requests and propose it as the title, ask the person to confirm the title, then merge the pull request. Use it when the person wants to release the current branch with no integration branch, "pull request from this branch to the release branch", "release this branch", or says "gitbranchpr". To release the integration branch, use the gitpr skill. Standalone sessions only, never in a dispatched session.
---

# gitbranchpr: release the current branch

Bring the work of the current branch of this folder (`origin/<branch>`) to `<release>` through a pull request whose **title is the version of the release**. This skill is the same as the `gitpr` skill, with the current branch in place of the integration branch. Load `gitpr`, and do its steps with the changes below.

## The branches

Run `loopness info`. Its line `git flow:` gives `<release>`: the release branch, in the integration flow and in the trunk flow. In the integration flow, it also gives `<integration>`.

## Changes to the steps of gitpr

- **The rules of this repository:** read the `local.md` of this skill if it exists, else the `local.md` of `gitpr`.
- **The trunk flow:** this skill also works in the trunk flow. Do not stop where `gitpr` stops for the trunk flow.
- **Step 0b, the branch of the release:**

  ```bash
  BRANCH=$(git branch --show-current)
  ```

  - `BRANCH` is empty (a detached HEAD): stop and report.
  - `BRANCH` is `<release>`: there is nothing to release. Say so, and stop.
  - `BRANCH` is `<integration>`: stop. Tell the person that the `gitpr` skill releases the integration branch.
  - Do not change the branch of this folder: no `git switch` and no `git checkout`.

- **Step 1:** compare `<release>...$BRANCH`, not `<release>...<integration>`:

  ```bash
  gh api "repos/$REPO/compare/<release>...$BRANCH" --jq '{ahead: .ahead_by, behind: .behind_by}'
  ```

  - The command gives `404 Not Found`: the branch is not on GitHub. Tell the person, and ask: run `/gitbranchpush` first? Then stop.
  - The local check is `git log --oneline "origin/$BRANCH..HEAD"`. If it shows a commit, ask: run `/gitbranchpush` first, or release with no change?
  - Look for an open pull request with `--head "$BRANCH"`.
- **Step 4:** `gh pr create --base <release> --head "$BRANCH" ...`.
- **Step 5:** for `CONFLICTING`, stop and report. Never resolve a conflict between the branch and `<release>` yourself.
- **Step 6:** never `--delete-branch`. The head is the branch of this folder, and that flag deletes it.
- **Step 8:** in the integration flow, also tell the person how many commits of the branch `<integration>` does not have. This pull request does not put them on `<integration>`.

  ```bash
  gh api "repos/$REPO/compare/<integration>...$BRANCH" --jq .ahead_by
  ```

## Important rules

The rules of `gitpr` apply. After the merge, the branch and `<integration>` stay as they are: do not merge `<release>` back.
