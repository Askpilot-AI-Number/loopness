#!/bin/sh
# The installer of loopness for macOS, Linux and WSL. It runs the shell installer of the newest
# release (`loopness-installer.sh` of dist 0.34.0, docs/release.md), and shows its result.
#
#   curl --proto '=https' --tlsv1.2 -LsSf https://github.com/Askpilot-AI-Number/loopness/raw/main/install.sh | sh
#
# The variables of that installer work here too, for example LOOPNESS_INSTALL_DIR.

set -eu

# The same banner and the same marks as the commands of loopness (`src/output.rs`). With a pipe, the
# output is plain text. `uninstall.sh` has the same 3 functions.
look() {
  ok='' note='' fail='' bold='' dim='' off='' indent=''
  pretty=
  if [ ! -t 1 ] || [ "${TERM:-}" = dumb ]; then
    return
  fi
  pretty=1 indent='  '
  esc=$(printf '\033')
  bold="${esc}[1m" dim="${esc}[2m" off="${esc}[0m"
  if [ -n "${NO_COLOR:-}" ]; then
    red="$off" yellow="$off" green="$off"
  else
    case "${COLORTERM:-}" in
      truecolor | 24bit)
        red="${esc}[38;2;237;106;94m" yellow="${esc}[38;2;244;191;79m" green="${esc}[38;2;97;197;84m"
        ;;
      *) red="${esc}[38;5;203m" yellow="${esc}[38;5;221m" green="${esc}[38;5;77m" ;;
    esac
  fi
  ok="${green}✓${off} " note="${yellow}•${off} " fail="${red}✗${off} "
  columns=$(stty size 2>/dev/null </dev/tty | cut -d' ' -f2)
  # A terminal with no size, for example a serial console, gives 0 columns.
  if [ "${columns:-0}" -eq 0 ]; then
    columns=77
  fi
  echo
  if [ "$columns" -lt 77 ]; then
    echo "  ${red}█${off}  ${yellow}█${off}  ${green}█${off}  ${bold}Loopness${off}"
  else
    while IFS='|' read -r bar row; do
      echo "  ${red}${bar}${off}      ${yellow}${bar}${off}      ${green}${bar}${off}      ${bold}${row}${off}"
    done <<'BANNER'
▄▄▄|▄▖
███|█▌   ▗▄▄▄▖ ▗▄▄▄▖ ▄▄▄▄▖ ▄▄▄▄▖ ▗▄▄▄▖ ▗▄▄▄▄ ▗▄▄▄▄
███|█▌   █▌ ▐█ █▌ ▐█ █▌ ▐█ █▌ ▐█ █▙▄▟█ ▜▙▄▄▖ ▜▙▄▄▖
███|█▙▄▄ ▜▙▄▟▛ ▜▙▄▟▛ █▙▄▟▛ █▌ ▐█ ▜▙▄▄▄ ▄▄▄▟▛ ▄▄▄▟▛
   |                 █▌
BANNER
  fi
  echo
  echo "  ${dim}$1${off}"
  echo
}

# A result: its mark, its name and its detail. With plain text: `name: detail`.
row() {
  if [ -n "$pretty" ]; then
    printf '    %s%-12s%s\n' "$1" "$2" "${dim}$3${off}"
  else
    echo "$2: $3"
  fi
}

# A path with `~` in place of the home folder.
short() {
  case "$1" in
    "$HOME"/*) echo "~${1#"$HOME"}" ;;
    *) echo "$1" ;;
  esac
}

stop() {
  # With the error output in a file: no escape code.
  [ -t 2 ] || fail=
  echo "${indent}${fail}install: $1" >&2
  exit "$2"
}

# A step of the person: its command and its description.
step() {
  count=$((count + 1))
  echo "${indent}  $count  ${bold}$1${off}${2:+  ${dim}$2${off}}"
}

# `sh` reads a script from a pipe in parts. With a function, a download that stops runs nothing.
install() {
  url=https://github.com/Askpilot-AI-Number/loopness/releases/latest/download/loopness-installer.sh
  look installer
  if [ -z "${HOME:-}" ]; then
    stop "HOME is not set" 1
  fi
  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
  # dash runs no EXIT trap after a signal.
  trap 'exit 130' INT
  trap 'exit 143' TERM
  if [ -n "$pretty" ]; then
    printf '    %s' "${dim}Downloading the newest release…${off}"
  fi
  code=0
  # A curl of snap cannot write into the temporary folder. The installer of dist has the same rule.
  curl=$(command -v curl) || curl=
  case "$curl" in
    */snap/*) curl= ;;
  esac
  if [ -n "$curl" ]; then
    curl --proto '=https' --tlsv1.2 -fsSL -o "$work/installer.sh" "$url" 2>"$work/log" || code=$?
  else
    wget -qO "$work/installer.sh" "$url" 2>"$work/log" || code=$?
  fi
  downloaded=$code
  if [ "$code" -eq 0 ]; then
    # Its output goes to the person only when it fails.
    LOOPNESS_PRINT_QUIET=0 sh "$work/installer.sh" >"$work/log" 2>&1 </dev/null || code=$?
  fi
  if [ -n "$pretty" ]; then
    printf '\r%s' "${esc}[K"
  fi
  if [ "$code" -ne 0 ]; then
    cat "$work/log" >&2
    if [ "$downloaded" -ne 0 ]; then
      stop "cannot download $url" "$code"
    fi
    stop "the installer of the release failed (exit code $code)" "$code"
  fi

  # The lines of the installer of dist 0.34.0.
  release=$(sed -n 's/^downloading //p' "$work/log")
  folder=$(sed -n 's/^installing to //p' "$work/log")
  "$folder/loopness" --version >/dev/null || stop "$folder/loopness does not run on this computer" 1
  row "$ok" Downloaded "$release"
  row "$ok" Installed "$(short "$folder/loopness")"

  profiles=
  for profile in "$HOME/.profile" "$HOME/.bashrc" "$HOME/.bash_profile" "$HOME/.bash_login" \
    "${ZDOTDIR:-$HOME}/.zshrc" "${ZDOTDIR:-$HOME}/.zshenv"; do
    if grep -qF "loopness/env.sh" "$profile" 2>/dev/null; then
      profiles="$profiles${profiles:+, }$(short "$profile")"
    fi
  done
  terminal=
  case ":$PATH:" in
    *":$folder:"*) ;;
    *)
      if [ -n "$profiles" ]; then
        terminal=1
        row "$ok" PATH "$profiles"
      else
        row "$note" PATH "add $(short "$folder") to the PATH of your shell"
      fi
      ;;
  esac
  # For example: a different `loopness` comes first on the PATH.
  sed -n 's/.*WARN[^:]*: *//p' "$work/log" | while IFS= read -r warning; do
    echo "${indent}  ${note}$warning"
  done

  count=0
  echo
  echo "${indent}${bold}Next${off}"
  if [ -n "$terminal" ]; then
    step "Open a new terminal window."
  fi
  step "loopness doctor" "checks your computer"
  step "loopness init  " "in the folder that holds your repositories"
  if [ -n "$pretty" ]; then
    echo
  fi
}

install
