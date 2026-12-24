#!/bin/sh
# Find the processes that a test run of Loopness left on this computer (docs/quality.md, "A process
# that stays after its test").
#
# A leftover is 1 of these:
#   - a tmux server with the socket name `loopness-test-<pid>-<n>` when no process has the number
#     `<pid>` (the test program), and each program below that server;
#   - a program of `tests/fixtures/` of this clone, and each program below it, when no living test
#     program and no tmux server is above it;
#   - an other program that a test of this clone started, and each program below it, when no living test
#     program and no tmux server is above it. Its command must prove the test:
#       - its own file is in the folder of a `Sandbox` of this clone (`.tmp<inode>-<pid>-XXXXXX`, with
#         the inode number of the folder of the clone), and no process has the number `<pid>`;
#       - or it is a program of `target/` of this clone with a path in such a folder;
#       - or it is a program of `target/` of this clone with a path in a different temporary folder of
#         a test (`.tmpXXXXXX`), and no test program lives.
#     The script does not count a process with no sure proof.
# A process gets 5 seconds to end normally. After that time, the script counts it.
#
# The script never touches a process of a test run that lives, a process of a different user, or a tmux
# server with a different name and the programs below it. 1 exception: a program of `tests/fixtures/`
# that lost its server more than 5 seconds ago counts, also when its test program still lives. Its
# command does not name the test. The script is for macOS and Linux.
#
# On a Linux host, `ps` also shows the processes of a container. A PID in their names is a PID of the
# container, so the script does not count a process of a different PID namespace.
#
# Usage: sh scripts/leftovers.sh [--stop] [--since 'YYYY-MM-DD HH:MM:SS']
#   With no option, it only lists the leftovers: the PID, the start time, the memory, the command.
#   --stop   stop the leftovers, then list the processes that it stopped.
#   --since  only the processes that started at that local time or later. A process below an older
#            leftover belongs to that leftover, so it does not count: without it, the older one can end.
# Exit codes: 0 = no leftover, or --stop stopped each one. 1 = 1 leftover or more. 2 = the script
# cannot run.

set -eu

# `ps` writes the start time with the names of the locale. awk reads bytes that are not UTF-8.
LC_ALL=C
export LC_ALL

fail() {
  echo "leftovers: $1" >&2
  exit 2
}

stop=''
since=0
while [ $# -gt 0 ]; do
  case "$1" in
    --stop) stop=1 ;;
    --since)
      case "${2:-}" in
        [0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]\ [0-9][0-9]:[0-9][0-9]:[0-9][0-9]) ;;
        *) fail "--since needs a time in the form 'YYYY-MM-DD HH:MM:SS'" ;;
      esac
      since=$(echo "$2" | tr -d ' :-')
      shift
      ;;
    *) fail "the option '$1' does not exist. The options are --stop and --since <time>" ;;
  esac
  shift
done

root=$(cd "$(dirname "$0")/.." && pwd -P)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# Write each process that lives as 1 line into $tmp/table, with a tab between the columns: the PID,
# the PID of the parent, the user, the start time (YYYYMMDDHHMMSS), the memory in KB, the command.
table() {
  ps -A -ww -o pid= -o ppid= -o uid= -o stat= -o rss= -o lstart= -o command= >"$tmp/ps" ||
    fail "ps failed"
  awk '
    # $6 to $10 are the start time, for example `Thu Dec 24 11:09:11 2026`. Z is a process that ended.
    $1 ~ /^[0-9]+$/ && $4 !~ /^Z/ {
      month = (index("JanFebMarAprMayJunJulAugSepOctNovDec", $7) + 2) / 3
      split($9, time, ":")
      start = sprintf("%04d%02d%02d%02d%02d%02d", $10, month, $8, time[1], time[2], time[3])
      command = $0
      sub(/^ *([^ ]+ +)([^ ]+ +)([^ ]+ +)([^ ]+ +)([^ ]+ +)([^ ]+ +)([^ ]+ +)([^ ]+ +)([^ ]+ +)[^ ]+ */, "", command)
      gsub(/\t/, " ", command)
      print $1 "\t" $2 "\t" $3 "\t" start "\t" $5 "\t" command
    }' "$tmp/ps" >"$tmp/table"
  [ -s "$tmp/table" ] || fail "ps gave no process"
}

# Write the leftovers of $tmp/table into $tmp/found.
find_leftovers() {
  inode=$(ls -di "$root" | awk '{ print $1 }')
  ROOT="$root" awk -F '\t' -v inode="$inode" -v user="$(id -u)" -v since="$since" '
    # cargo 1.100.1 puts a test program into `build/<package>/<hash>/out/`, and older versions into
    # `deps/`.
    function is_test(command) {
      return command ~ /\/(deps|out)\/[A-Za-z0-9_]+-[0-9a-f]+( |$)/
    }
    # True when `text` has a path in the folder of a `Sandbox` of this clone whose test program is gone.
    function in_sandbox(text, part) {
      if (!match(text, "/[.]tmp" inode "-[0-9]+-[A-Za-z0-9]+(/|$| )")) return 0
      split(substr(text, RSTART, RLENGTH), part, "-")
      return !(part[2] in parent)
    }
    # True when `text` has a path in a folder with a name of the crate `tempfile`: 6 characters.
    function in_folder(text, c) {
      c = "[A-Za-z0-9]"
      return text ~ ("/[.]tmp" c c c c c c "(/|$| )")
    }
    # What a process with this command says about the programs below it: `keep` (they belong to a tmux
    # server or a test program that lives), `leftover`, or nothing.
    function kind(command, name, part, file) {
      if (command ~ /^([^ ]*\/)?tmux( |$)/) {
        if (command !~ /^([^ ]*\/)?tmux (-u )?-L loopness-test-[0-9]+-[0-9]+( |$)/) return "keep"
        name = command
        sub(/^[^ ]* (-u )?-L loopness-test-/, "", name)
        split(name, part, "-")
        return (part[1] in parent) ? "keep" : "leftover"
      }
      name = command
      sub(/^([^ ]*\/)?(sh|bash|dash) /, "", name)
      if (index(name, ENVIRON["ROOT"] "/tests/fixtures/") == 1) return "leftover"
      if (is_test(command)) return "keep"
      file = name
      sub(/ .*/, "", file)
      if (file ~ /^\// && in_sandbox(file)) return "leftover"
      if (index(name, ENVIRON["ROOT"] "/target/") != 1) return ""
      # The clone itself can be in a temporary folder: its path proves nothing.
      name = substr(name, length(ENVIRON["ROOT"] "/target/"))
      if (in_sandbox(name) || (!testing && in_folder(name))) return "leftover"
      return ""
    }
    { pid[NR] = $1; parent[$1] = $2; start[$1] = $4; row[NR] = $0; if (is_test($6)) testing = 1 }
    END {
      for (i = 1; i <= NR; i++) {
        split(row[i], column, "\t")
        says[pid[i]] = kind(column[6])
      }
      for (i = 1; i <= NR; i++) {
        split(row[i], column, "\t")
        if (column[3] != user || column[4] + 0 < since + 0) continue
        # The first tmux server or test program above the process decides.
        leftover = 0
        for (at = pid[i]; at in parent; at = parent[at]) {
          if (says[at] == "keep") { leftover = 0; break }
          if (says[at] == "leftover") {
            # An older leftover, also with its new programs, is not of the time of --since.
            if (start[at] + 0 < since + 0) { leftover = 0; break }
            leftover = 1
          }
          if (parent[at] == at) break
        }
        if (leftover) print row[i]
      }
    }' "$tmp/table" >"$tmp/rows"
  # macOS has no /proc: there, both values are empty.
  own=$(readlink /proc/self/ns/pid 2>/dev/null || true)
  while IFS= read -r row; do
    space=$(readlink "/proc/${row%%[!0-9]*}/ns/pid" 2>/dev/null || true)
    [ "$space" != "$own" ] || printf '%s\n' "$row"
  done <"$tmp/rows" >"$tmp/found"
}

# Read the processes again, and write the lines of the file $1 whose process still lives into the
# file $2. A process is the same when its PID, its start time and its command are the same.
living() {
  table
  awk -F '\t' '
    { key = $1 "\t" $4 "\t" $6 }
    FNR == NR { lives[key] = 1; next }
    key in lives' "$tmp/table" "$1" >"$2"
}

# Send the signal $1 to each process of $tmp/found that still lives, and give them up to 5 seconds.
# $tmp/left then has the processes that did not end.
stop_all() {
  living "$tmp/found" "$tmp/left"
  while read -r pid rest; do
    # The process can end between the table and the signal.
    kill "-$1" "$pid" 2>/dev/null || true
  done <"$tmp/left"
  for second in 1 2 3 4 5; do
    [ -s "$tmp/left" ] || return 0
    sleep 1
    living "$tmp/found" "$tmp/left"
  done
}

# Print the processes of the file $1.
list() {
  awk -F '\t' '{
    start = substr($4, 1, 4) "-" substr($4, 5, 2) "-" substr($4, 7, 2) " " \
      substr($4, 9, 2) ":" substr($4, 11, 2) ":" substr($4, 13, 2)
    printf "%s  %s  %d MB  %s\n", $1, start, $5 / 1024, substr($6, 1, 120)
  }' "$1"
}

table
find_leftovers
if [ -s "$tmp/found" ]; then
  sleep 5
  living "$tmp/found" "$tmp/left"
  mv "$tmp/left" "$tmp/found"
fi
if [ ! -s "$tmp/found" ]; then
  echo "leftovers: none" >&2
  exit 0
fi

if [ -z "$stop" ]; then
  list "$tmp/found"
  exit 1
fi

stop_all TERM
[ ! -s "$tmp/left" ] || stop_all KILL
# $tmp/left can be empty, so FNR == NR does not tell the first file.
awk 'FILENAME == ARGV[1] { left[$0] = 1; next } !($0 in left)' "$tmp/left" "$tmp/found" >"$tmp/stopped"
echo "leftovers: stopped $(wc -l <"$tmp/stopped" | tr -d ' ')" >&2
list "$tmp/stopped"
[ -s "$tmp/left" ] || exit 0
echo "leftovers: these processes did not end:" >&2
list "$tmp/left" >&2
exit 1
