#!/bin/sh
# A fake Claude Code for the tests (docs/scenarios/session.md and messaging.md). It shows its agent
# and its CLI, then the input box of Claude Code: a rule, `❯ <text>`, a rule.
#
# It reads the keys as a terminal app does: no line mode and no echo. It adds each byte that it gets
# to the file `.fake-input` of its folder. A bracketed paste shows in the input line. Enter (CR)
# after a closed paste, or after typed text, submits the text: the fake shows `got: <text>` (each
# CR of the text as `|`) and an empty input line. C-d ends the fake.
#
# With a file `.fake-dialog` in its folder, it shows the trust question of Claude Code and waits.
# With a file `.fake-late-dialog`, it shows its input line after 1.5 seconds, then the trust
# question 1 second after the input line. With a file `.fake-dialog-twice` too, the question goes away
# after 1.5 seconds, and `Second question` comes 1 second after the new input line.
# With a file `.fake-stuck`, Enter does not submit: the text stays in the input line. With a file
# `.fake-quiet`, it shows no input line at its start. With a file `.fake-suggestion`, each empty input
# line shows a suggestion in dim text, as Claude Code 2.1.346 does. With a file `.fake-slow`, the
# first Enter of a text does not submit it, and the second Enter does. With a file `.fake-clear`, a
# submit clears the screen, and no input line comes after it. The text `/lines N` prints N rows.
# With a file `.fake-args`, it adds its arguments as 1 line to that file (docs/scenarios/workspace.md).
# With a file `.fake-no-session`, a start with resume arguments (`--resume ID`, or `resume ID` first)
# ends with exit 1, as Claude Code 2.1.353 and Codex 0.179.0 do for a session that they do not have.
# With a file `.fake-resume-error`, such a start shows the error of Mistral Vibe 3.2.7, and it goes on.
# With a file `.fake-late`, it shows its input line 1 second after its start.
# With a file `.fake-queue`, the empty input line after a submit is the input line of Claude Code 2.1.358
# that works and has queued messages: its text and its prompt mark are dim (docs/cli-checks.md).
# With a file `.fake-screen`, it shows the text of that file and waits.
# With a file `.fake-dots`, a pane of Codex shows the input line of Codex 0.179.0 with its dots, which
# never go away (docs/cli-checks.md).
# With a file `.fake-draft`, its input line is empty for 1 second. Then it has a text for 1.5 seconds,
# or for the full time with the word `stay` in the file.
# With a file `.fake-ask`, it shows the text of that file as a dialog 1 time, directly after a text is in
# its input line. With `.fake-slow` too, the dialog comes after the first Enter. The dialog gets each key:
# `y` closes it, and the text is in the input line again.
# With a file `.fake-form`, it draws its input line in the form of the CLI of its pane, each CR of the
# text starts a new row, and a text that changes is drawn at the same place.
#
# No fake stays after its test (docs/quality.md, "A process that stays after its test"):
# - A write to the terminal that fails ends the fake: each such write uses `say`.
# - The fake ends 900 seconds after its start, or after `FAKE_CLAUDE_LIMIT` seconds. For this, it starts
#   itself again 1 time through perl: an alarm stays after `exec`, and the PID stays the same.
#   `FAKE_CLAUDE_END` has that PID and the end time.
if [ "${FAKE_CLAUDE_END%% *}" != "$$" ]; then
  exec /usr/bin/perl -e '
    my $limit = shift;
    $ENV{FAKE_CLAUDE_END} = "$$ " . (time + $limit);
    alarm $limit;
    exec @ARGV' "${FAKE_CLAUDE_LIMIT:-900}" /bin/sh "$0" "$@"
fi
say() { printf "$@" || exit 1; }
say 'fake claude: agent=%s cli=%s\n' "$LOOPNESS_AGENT" "$LOOPNESS_CLI"
[ -z "$LOOPNESS_WORK" ] || say 'fake claude: work=%s\n' "$LOOPNESS_WORK"
[ ! -f .fake-args ] || printf '%s\n' "$*" >> .fake-args
case " $* " in
  *" --resume "* | " resume "*)
    if [ -f .fake-no-session ]; then
      say 'No conversation found with session ID\n'
      exit 1
    fi
    [ ! -f .fake-resume-error ] || say 'Error: Failed to resume session: Session not found\n'
    ;;
esac
if [ -f .fake-late-dialog ]; then
  /bin/sleep 1.5
  say '──────────────────────────────\n❯ \n──────────────────────────────\n'
  /bin/sleep 1
  say 'Quick safety check: Is this a project you created or one you trust?\n'
  say '❯ No, exit\n  Yes, I trust this folder\nenter to confirm · esc to cancel\n'
  if [ -f .fake-dialog-twice ]; then
    /bin/sleep 1.5
    say '\033[2J\033[H──────────────────────────────\n❯ \n──────────────────────────────\n'
    /bin/sleep 1
    say 'Second question\nenter to confirm · esc to cancel\n'
  fi
  exec /bin/sleep 600
fi
if [ -f .fake-dialog ]; then
  say 'Quick safety check: Is this a project you created or one you trust?\n'
  say '❯ No, exit\n  Yes, I trust this folder\nenter to confirm · esc to cancel\n'
  exec /bin/sleep 600
fi
if [ -f .fake-screen ]; then
  /bin/cat .fake-screen || exit 1
  exec /bin/sleep 600
fi
rule='──────────────────────────────'
start=$(printf '\033[200~')
end=$(printf '\033[201~')
cr=$(printf '\r')
eot=$(printf '\004')
dots() { [ "$LOOPNESS_CLI" = codex ] && [ -f .fake-dots ]; }
# The text with each `|` as a new row that starts with `$2`.
rows() { printf '%s' "$1" | START=$2 /usr/bin/perl -pe 's/\|/\n$ENV{START}/g'; }
form() {
  case "$LOOPNESS_CLI" in
    codex) say '› %s\n\n  a model · a folder\n' "$(rows "$1" '  ')" ;;
    grok) say '  ╭%s\n  │ ❯ %s\n  ╰%s\n' "$rule" "$(rows "$1" '  │   ')" "$rule" ;;
    vibe | antigravity) say '%s\n> %s\n%s\n' "$rule" "$(rows "$1" '  ')" "$rule" ;;
    *) say '%s\n❯ %s\n%s\n' "$rule" "$(rows "$1" '  ')" "$rule" ;;
  esac
}
box() {
  if dots; then
    say '› %s   ⠈  ⠂\n' "$1"
  elif [ -f .fake-form ]; then
    form "$1"
  else
    say '%s\n❯ %s\n%s\n' "$rule" "$1" "$rule"
  fi
}
# An empty input box: with `.fake-suggestion`, a suggestion in dim text, as Claude Code 2.1.346
# shows at its start and after each reply.
empty_box() {
  if dots; then
    say '›⠁\033[2mAsk Codex to do anything\033[0m⡀   ⠈  ⠂\n'
  elif [ -f .fake-queue ] && [ -n "$submitted" ]; then
    say '%s\n\033[2m❯ \033[39mPress up to edit queued messages\033[0m\n%s\n' "$rule" "$rule"
  elif [ -f .fake-suggestion ]; then
    say '%s\n❯ \033[2mcheck the progress\033[0m\n%s\n' "$rule" "$rule"
  else
    box ''
  fi
}
# The text of the input: no paste markers, no CR at its end, and each other CR as `|`.
text_of() {
  t=$1
  while :; do
    case "$t" in
      *"$start"*) t="${t%%"$start"*}${t#*"$start"}" ;;
      *"$end"*) t="${t%%"$end"*}${t#*"$end"}" ;;
      *) break ;;
    esac
  done
  while :; do
    case "$t" in
      *"$cr") t="${t%"$cr"}" ;;
      *) break ;;
    esac
  done
  printf '%s' "$t" | tr '\r' '|'
}
# Read the bytes that are there, up to 65536. The reader is a different process, and it does not get
# the alarm of the fake. So it sets its own alarm for the same end time.
read_input() {
  /usr/bin/perl -e '
    my $left = (split " ", $ENV{FAKE_CLAUDE_END})[1] - time;
    alarm($left > 0 ? $left : 1);
    sysread STDIN, my $bytes, 65536;
    print $bytes'
}
stty -icanon -echo -icrnl min 1 time 0
[ ! -f .fake-late ] || /bin/sleep 1
[ -f .fake-quiet ] || empty_box
if [ -f .fake-draft ]; then
  /bin/sleep 1
  box 'a draft'
  read -r draft < .fake-draft
  if [ "$draft" != stay ]; then
    /bin/sleep 1.5
    empty_box
  fi
fi
buffer=''
while :; do
  # The `x` keeps a newline at the end of the input.
  chunk=$(read_input; printf x)
  chunk=${chunk%x}
  [ -z "$chunk" ] && exit 0
  printf '%s' "$chunk" >> .fake-input
  [ "$chunk" = "$eot" ] && exit 0
  if [ -n "$asks" ]; then
    case "$chunk" in
      y)
        asks=''
        say '\033[2J\033[H'
        box "$(text_of "$buffer")"
        ;;
      "$cr") say 'the dialog got Enter\n' ;;
      *) buffer="$buffer$chunk" ;;
    esac
    continue
  fi
  buffer="$buffer$chunk"
  # A paste that is open: its last start marker has no end marker after it.
  open=''
  case "$buffer" in
    *"$start"*)
      case "${buffer##*"$start"}" in
        *"$end"*) ;;
        *) open=1 ;;
      esac
      ;;
  esac
  case "$buffer" in
    *"$cr")
      if [ -z "$open" ] && [ ! -f .fake-stuck ] && [ -f .fake-slow ] && [ -z "$slowed" ]; then
        slowed=1
      elif [ -z "$open" ] && [ ! -f .fake-stuck ]; then
        slowed=''
        submitted=1
        text=$(text_of "$buffer")
        case "$text" in
          "/lines "*)
            i=1
            while [ "$i" -le "${text#/lines }" ]; do say 'row %d\n' "$i"; i=$((i + 1)); done
            ;;
        esac
        buffer=''
        if [ -f .fake-clear ]; then
          say '\033[2J\033[Hgot: %s\n' "$text"
        else
          say 'got: %s\n' "$text"
          empty_box
        fi
        continue
      fi
      ;;
  esac
  [ ! -f .fake-form ] || say '\033[2J\033[H'
  box "$(text_of "$buffer")"
  if [ -f .fake-ask ] && [ -z "$open$asked" ] && { [ ! -f .fake-slow ] || [ -n "$slowed" ]; }; then
    asks=1
    asked=1
    /bin/cat .fake-ask || exit 1
  fi
done
