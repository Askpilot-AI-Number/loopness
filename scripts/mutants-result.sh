#!/bin/sh
# The result of a CI job `mutants` (docs/quality.md): a missed mutant fails the job, and a timeout
# alone passes (SC513 to SC515 of docs/scenarios/quality.md).
#
# cargo-mutants 27.1.0 gives the exit code 2 for missed mutants. With 1 timeout or more it gives 3,
# also when it missed a mutant. So the code 3 does not tell the result: missed.txt does.
#
# Usage: sh scripts/mutants-result.sh CODE FOLDER
#   CODE: the exit code of cargo-mutants. FOLDER: its folder mutants.out.
set -eu

code=${1:?the exit code of cargo-mutants is missing}
folder=${2:?the folder mutants.out is missing}
case "$code" in
  2 | 3) ;;
  *) exit "$code" ;;
esac
sed 's/^/MISSED /' "$folder/missed.txt"
sed 's/^/TIMEOUT /' "$folder/timeout.txt"
if [ -s "$folder/missed.txt" ]; then
  echo "A mutant survived: the job fails."
  exit 2
fi
echo "Only timeouts: they pass."
