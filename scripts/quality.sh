#!/bin/sh
# The quality check of loopness (docs/quality.md). It makes the coverage report of all tests with
# cargo-llvm-cov. Then it checks each function of src/ against the bar and tests/quality.toml
# (SC296 of docs/scenarios/quality.md).
set -eu
cd "$(dirname "$0")/.."
report="$PWD/target/quality/lcov.info"
mkdir -p target/quality
cargo llvm-cov --locked --lcov --output-path "$report"
# The start of this branch on origin/main: the debt list must not grow after it (SC297).
base=$(git merge-base HEAD origin/main 2>/dev/null || true)
LOOPNESS_COVERAGE_REPORT="$report" LOOPNESS_QUALITY_BASE="$base" \
  cargo test --locked --test quality -- --ignored --nocapture sc296
