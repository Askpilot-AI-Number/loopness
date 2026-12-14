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
# question 1 second after the input line.
# With a file `.fake-stuck`, Enter does not submit: the text stays in the input line. With a file
# `.fake-quiet`, it shows no input line at its start. With a file `.fake-suggestion`, each empty input
# line shows a suggestion in dim text, as Claude Code 2.1.346 does. The text `/lines N` prints N rows.
printf 'fake claude: agent=%s cli=%s\n' "$LOOPNESS_AGENT" "$LOOPNESS_CLI"
[ -z "$LOOPNESS_WORK" ] || printf 'fake claude: work=%s\n' "$LOOPNESS_WORK"
if [ -f .fake-late-dialog ]; then
  /bin/sleep 1.5
  printf '──────────────────────────────\n❯ \n──────────────────────────────\n'
  /bin/sleep 1
  printf 'Quick safety check: Is this a project you created or one you trust?\n'
  printf '❯ No, exit\n  Yes, I trust this folder\nenter to confirm · esc to cancel\n'
  exec /bin/sleep 600
fi
if [ -f .fake-dialog ]; then
  printf 'Quick safety check: Is this a project you created or one you trust?\n'
  printf '❯ No, exit\n  Yes, I trust this folder\nenter to confirm · esc to cancel\n'
  exec /bin/sleep 600
fi
rule='──────────────────────────────'
start=$(printf '\033[200~')
end=$(printf '\033[201~')
cr=$(printf '\r')
eot=$(printf '\004')
box() { printf '%s\n❯ %s\n%s\n' "$rule" "$1" "$rule"; }
# An empty input box: with `.fake-suggestion`, a suggestion in dim text, as Claude Code 2.1.346
# shows at its start and after each reply.
empty_box() {
  if [ -f .fake-suggestion ]; then
    printf '%s\n❯ \033[2mcheck the progress\033[0m\n%s\n' "$rule" "$rule"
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
stty -icanon -echo -icrnl min 1 time 0
[ -f .fake-quiet ] || empty_box
buffer=''
while :; do
  # The `x` keeps a newline at the end of the input.
  chunk=$(dd bs=65536 count=1 2>/dev/null; printf x)
  chunk=${chunk%x}
  [ -z "$chunk" ] && exit 0
  printf '%s' "$chunk" >> .fake-input
  [ "$chunk" = "$eot" ] && exit 0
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
      if [ -z "$open" ] && [ ! -f .fake-stuck ]; then
        text=$(text_of "$buffer")
        case "$text" in
          "/lines "*)
            i=1
            while [ "$i" -le "${text#/lines }" ]; do printf 'row %d\n' "$i"; i=$((i + 1)); done
            ;;
        esac
        printf 'got: %s\n' "$text"
        buffer=''
        empty_box
        continue
      fi
      ;;
  esac
  box "$(text_of "$buffer")"
done
