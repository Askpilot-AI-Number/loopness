#!/bin/sh
# The leak scan of the loopness repository.
#
# It reads each file that git tracks, and each new file that git does not ignore. It also reads
# the names of these files. It looks for:
#   - a forbidden word (the word below, and 1 more list in a local file);
#   - a home folder path, a private IPv4 address, an email address, and the patterns of secret keys.
#
# A known safe text is in scripts/scan-allow.txt, 1 literal text for each line. The scan removes
# each such text from a line, then it reads the line again. Only a maintainer adds a text there.
#
# The local word list: the file that LOOPNESS_SCAN_WORDS names, or .local/scan-words.txt.
# 1 word for each line. Git ignores .local/, so the words of that list are not in the repository.
#
# The scan reads the files of the working tree. It does not read commit messages or old commits.
#
# Usage: sh scripts/scan.sh
# Exit codes: 0 = no finding, 1 = 1 finding or more, 2 = the scan cannot run.

set -eu

# With a UTF-8 locale, grep skips a file that has a byte that is not UTF-8.
LC_ALL=C
export LC_ALL

fail() {
  echo "scan: $1" >&2
  exit 2
}

for tool in git grep awk sed xargs tr mktemp wc; do
  command -v "$tool" >/dev/null 2>&1 || fail "the tool '$tool' is not on the PATH"
done

start=$(pwd)
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
git rev-parse --is-inside-work-tree >/dev/null 2>&1 || fail "$root is not a git repository"

allow="scripts/scan-allow.txt"
[ -f "$allow" ] || fail "$allow is missing"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
findings="$tmp/findings"
: >"$findings"

# The local word list. An empty line in a pattern file matches each line, so remove such lines.
words=""
if [ -n "${LOOPNESS_SCAN_WORDS:-}" ]; then
  case "$LOOPNESS_SCAN_WORDS" in
    /*) words=$LOOPNESS_SCAN_WORDS ;;
    *) words="$start/$LOOPNESS_SCAN_WORDS" ;;
  esac
  [ -f "$words" ] || fail "LOOPNESS_SCAN_WORDS names a file that does not exist: $words"
elif [ -f .local/scan-words.txt ]; then
  words=.local/scan-words.txt
fi
: >"$tmp/words"
if [ -n "$words" ]; then
  tr -d '\r' <"$words" | grep -v -e '^#' -e '^[[:space:]]*$' >"$tmp/words" || true
  echo "scan: local word list: $words ($(wc -l <"$tmp/words" | tr -d ' ') words)"
else
  echo "scan: no local word list"
fi

# The files of the scan. The 2 files of the scan hold the patterns and the allowed texts, so they
# are a second group: the scan reads them with no allowed text.
git ls-files -z --cached --others --exclude-standard -- . ':!scripts/scan.sh' ':!scripts/scan-allow.txt' >"$tmp/files" ||
  fail "git cannot list the files"
git ls-files --cached --others --exclude-standard | sed 's|^|(file name) |' >"$tmp/names" ||
  fail "git cannot list the files"

# Remove each allowed text from each input line.
remove_allowed() {
  awk -v allow="$allow" '
    BEGIN {
      while ((getline text < allow) > 0)
        if (text != "" && text !~ /^#/) allowed[++count] = text
    }
    {
      line = $0
      for (i = 1; i <= count; i++)
        while ((at = index(line, allowed[i])) > 0)
          line = substr(line, 1, at - 1) substr(line, at + length(allowed[i]))
      print line
    }'
}

# keep LABEL GREP_OPTION... : add the lines of $tmp/kept that match to the findings.
keep() {
  label=$1
  shift
  status=0
  grep "$@" "$tmp/kept" >"$tmp/hits" || status=$?
  [ "$status" -le 1 ] || fail "grep failed in the check '$label'"
  sed "s|^|$label: |" "$tmp/hits" >>"$findings"
}

# scan LABEL GREP_OPTION...
# Find the lines of each file and each file name that match, remove the allowed texts, and keep
# the lines that still match. grep gives 1 for "no match", and xargs changes that code, so the
# first 2 commands have no status check: `keep` runs the same pattern again and stops on an error.
# /dev/null makes grep print the file name, also for 1 file.
scan() {
  label=$1
  shift
  xargs -0 grep -sIn "$@" -- /dev/null <"$tmp/files" >"$tmp/raw" || true
  grep "$@" "$tmp/names" >>"$tmp/raw" || true
  remove_allowed <"$tmp/raw" >"$tmp/kept" || fail "awk failed in the check '$label'"
  keep "$label" "$@"
}

# scan_own LABEL GREP_OPTION... : the same for the 2 files of the scan, with no allowed text.
scan_own() {
  label=$1
  shift
  grep -sn "$@" -- scripts/scan.sh scripts/scan-allow.txt >"$tmp/kept" || true
  keep "$label" "$@"
}

# check LABEL GREP_OPTION... : both groups of files.
check() {
  scan "$@"
  scan_own "$@"
}

scan "forbidden word" -i -E -e 'askpilot'
check "home folder path" -E -e '/(Users|home)/[A-Za-z0-9._-]+'
check "home folder path" -E -e '[A-Za-z]:\\+Users\\+[A-Za-z0-9._-]+'
check "private IPv4 address" -E -e '(^|[^0-9.])(10\.[0-9]{1,3}|192\.168|172\.(1[6-9]|2[0-9]|3[01]))\.[0-9]{1,3}\.[0-9]{1,3}([^0-9.]|$)'
check "email address" -E -e '[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}'
check "AWS access key" -E -e 'AKIA[0-9A-Z]{16}'
check "GitHub token" -E -e '(gh[pousr]_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{22,})'
check "API key" -E -e '(^|[^A-Za-z0-9])sk-[A-Za-z0-9_-]{20,}'
check "API key" -E -e '[sr]k_(live|test)_[A-Za-z0-9]{16,}'
check "Slack token" -E -e 'xox[baprs]-[A-Za-z0-9-]{10,}'
check "private key" -E -e '-----BEGIN [A-Z ]*PRIVATE KEY'
if [ -s "$tmp/words" ]; then
  check "word of the local list" -i -F -f "$tmp/words"
fi

if [ -s "$findings" ]; then
  cat "$findings" >&2
  echo "scan: $(wc -l <"$findings" | tr -d ' ') finding(s). Remove the text." >&2
  echo "scan: only a maintainer adds a text to $allow, after a check that the text is public." >&2
  exit 1
fi
echo "scan: no finding"
