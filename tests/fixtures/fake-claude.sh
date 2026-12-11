#!/bin/sh
# A fake Claude Code for the tests (docs/scenarios/session.md). It shows its agent and its CLI, then
# the input box of Claude Code: a rule, `❯ `, a rule. For each line that it reads, it shows
# `got: <line>` and the box again. With a file `.fake-dialog` in its folder, it shows the trust
# question of Claude Code and waits.
printf 'fake claude: agent=%s cli=%s\n' "$LOOPNESS_AGENT" "$LOOPNESS_CLI"
if [ -f .fake-dialog ]; then
  printf 'Quick safety check: Is this a project you created or one you trust?\n'
  printf '❯ No, exit\n  Yes, I trust this folder\nenter to confirm · esc to cancel\n'
  exec /bin/sleep 600
fi
box() { printf '%s\n❯ \n%s\n' '──────────────────────────────' '──────────────────────────────'; }
box
while IFS= read -r line; do
  printf 'got: %s\n' "$line"
  box
done
