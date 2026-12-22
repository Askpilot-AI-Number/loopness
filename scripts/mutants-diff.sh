#!/bin/sh
# The diff of a pull request for the CI job `mutants` (docs/quality.md): from the first parent of its
# merge commit to that commit. This diff does not change when `main` changes (SC570 to SC573 of
# docs/scenarios/quality.md).
#
# Usage: COMMIT=<commit> sh scripts/mutants-diff.sh
#   COMMIT: the ID of the merge commit, 40 characters 0-9 and a-f. It can be a text from outside, so
#   an error does not print a value that is not an ID.
set -eu

fail() {
  echo "mutants-diff: $1" >&2
  exit 1
}

no_id="COMMIT is not a commit ID: 40 characters 0-9 and a-f"
# Not `a-f`: in some locales, this range has capital letters too.
case "$COMMIT" in
  *[!0123456789abcdef]*) fail "$no_id" ;;
esac
[ "${#COMMIT}" -eq 40 ] || fail "$no_id"
# Only a merge commit has a second parent.
git rev-parse --quiet --verify "$COMMIT^2" > /dev/null ||
  fail "$COMMIT is not a merge commit of this repository. Give the merge commit of a pull request."
if git diff --quiet "$COMMIT^1" "$COMMIT"; then
  fail "$COMMIT has no change against its first parent. A pull request always has a change."
fi
git diff "$COMMIT^1" "$COMMIT"
