#!/bin/sh
# The data of the coverage badge of the README (docs/quality.md): the JSON of a shields.io endpoint
# badge, from the line counts of an LCOV report. The number is rounded down to 1 decimal, so only a
# report with no uncovered line gives 100% (SC401 to SC403 of docs/scenarios/quality.md).
#
# Usage: sh scripts/coverage-badge.sh REPORT
set -eu

fail() {
  echo "coverage-badge: $1" >&2
  exit 1
}

report=${1:?the LCOV report is missing}
[ -f "$report" ] || fail "there is no report $report"
# LF is the number of lines of a file, and LH is the number of its covered lines.
message=$(awk -F: '
  $1 == "LF" { lines += $2 }
  $1 == "LH" { hit += $2 }
  END {
    if (lines == 0) exit
    tenths = int(hit * 1000 / lines)
    if (tenths == 1000) print "100%"
    else printf "%d.%d%%\n", int(tenths / 10), tenths % 10
  }' "$report")
[ -n "$message" ] || fail "$report has no line data"
printf '{"schemaVersion":1,"label":"coverage","message":"%s","color":"28c840"}\n' "$message"
