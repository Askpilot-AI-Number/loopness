#!/bin/sh
# The quality check of loopness (docs/quality.md). It makes the coverage report of all tests with
# cargo-llvm-cov. Then it checks each function of src/ against the bar and tests/quality.toml
# (SC296 of docs/scenarios/quality.md).
#
# At its end, also after a command that failed, it checks the processes that stay (docs/quality.md). It
# stops the ones of its own run, and it only lists the older ones. They do not change its exit code.
set -eu
cd "$(dirname "$0")/.."
start=$(date '+%Y-%m-%d %H:%M:%S')
check_leftovers() {
  code=$?
  echo "quality: the leftovers of this run:"
  sh scripts/leftovers.sh --stop --since "$start" || true
  echo "quality: the other leftovers (this script does not stop them):"
  sh scripts/leftovers.sh || true
  exit "$code"
}
trap check_leftovers EXIT
report="$PWD/target/quality/lcov.info"
mkdir -p target/quality
cargo llvm-cov --locked --lcov --output-path "$report"
# The start of this branch on origin/main: the debt list must not grow after it (SC297).
base=$(git merge-base HEAD origin/main 2>/dev/null || true)
LOOPNESS_COVERAGE_REPORT="$report" LOOPNESS_QUALITY_BASE="$base" \
  cargo test --locked --test quality -- --ignored --nocapture sc296
