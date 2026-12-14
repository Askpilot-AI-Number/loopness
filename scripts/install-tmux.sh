#!/bin/sh
# Build tmux 3.7c, as on macOS, for the CI jobs `quality` and `mutants` (docs/quality.md). Ubuntu
# has tmux 3.4, and the buttons of the title line need tmux 3.7: the coverage and the mutants of
# that code need the same tmux on each system. The checksum is of the release file of 2026-12-14.
set -eu
version=3.7c
sum=7c60cae9a0e25288e2e24750aafc9e8800fc7fd4555e447e1b29ee4201cfb3bf
sudo apt-get update
sudo apt-get install -y libevent-dev libncurses-dev bison pkg-config
cd "${RUNNER_TEMP:-/tmp}"
curl --proto '=https' -LsSf -o "tmux-$version.tar.gz" \
  "https://github.com/tmux/tmux/releases/download/$version/tmux-$version.tar.gz"
echo "$sum  tmux-$version.tar.gz" | sha256sum -c -
tar xzf "tmux-$version.tar.gz"
cd "tmux-$version"
./configure --prefix=/usr/local
make -j4
sudo make install
tmux -V
