#!/bin/sh
# Make the sample project of the end-to-end check (S11, `examples/sample/README.md`).
#
#   sh scripts/sample.sh <folder>
#
# The folder must not exist. It gets:
#   <folder>/origins/<service>.git   a bare `origin` for each service, with `main` and `develop`
#   <folder>/sample/                 the project: billing, web, api and .loopness/
#
# The script runs `loopness init` in <folder>/sample. Give the program with LOOPNESS (the default
# is `loopness` of the PATH), and the folder of the registry with XDG_CONFIG_HOME. In the live
# check of S11a, the 5 AI agent CLIs kept their sign-in with a different XDG_CONFIG_HOME. The
# commits use the git user of the person.
set -eu
unset CDPATH

if [ "$#" -ne 1 ]; then
  echo "usage: sh scripts/sample.sh <folder>" >&2
  exit 2
fi
target=$1
if [ -e "$target" ]; then
  echo "sample.sh: $target exists. Give a new folder." >&2
  exit 2
fi
here=$(cd "$(dirname "$0")/.." && pwd)
loopness=${LOOPNESS:-loopness}
# A relative path of the program: the script changes its folder later.
case $loopness in
  */*) loopness=$(cd "$(dirname "$loopness")" && pwd)/$(basename "$loopness") ;;
esac
# Check the program and the git user before the script makes a folder.
if ! "$loopness" --version >/dev/null 2>&1; then
  echo "sample.sh: cannot run $loopness. Give the program with LOOPNESS." >&2
  exit 2
fi
if ! git var GIT_COMMITTER_IDENT >/dev/null 2>&1; then
  echo "sample.sh: git has no user. Set user.name and user.email (git config --global)." >&2
  exit 2
fi

mkdir -p "$target/origins"
target=$(cd "$target" && pwd)
mkdir "$target/sample"
cp -R "$here/examples/sample/billing" "$here/examples/sample/web" "$here/examples/sample/api" \
  "$target/sample/"

for service in billing web api; do
  git init --quiet --bare --initial-branch=main "$target/origins/$service.git"
  cd "$target/sample/$service"
  git init --quiet
  git checkout --quiet -b main
  git remote add origin "$target/origins/$service.git"
  git add --all
  git commit --quiet -m "Start the $service service"
  git push --quiet origin main
  git checkout --quiet -b develop
done

cd "$target/sample"
"$loopness" init --answers "$here/examples/sample/answers.toml"
"$loopness" model codereview --cli codex

# Commit the files of loopness in each service: a dispatch refuses a service with uncommitted
# files.
for service in billing web api; do
  cd "$target/sample/$service"
  git add --all
  git commit --quiet -m "Add the files of loopness"
  git push --quiet origin develop
done
echo "The sample project is in $target/sample."
