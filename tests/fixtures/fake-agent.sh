#!/bin/sh
# A fake AI agent CLI for the tests (docs/scenarios/mux.md).
# It shows "fake agent ready". Then for each line that it reads, it shows "got: <line>".
printf 'fake agent ready\n'
while printf '> ' && IFS= read -r line; do
  printf 'got: %s\n' "$line"
done
