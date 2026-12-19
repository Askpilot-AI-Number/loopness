#!/bin/sh
# The uninstaller of loopness for macOS, Linux and WSL. It removes what the shell installer of a
# release made (`loopness-installer.sh` of dist 0.34.0, docs/release.md): the program, the receipt,
# the files that set the PATH, and their lines in the shell profiles.
#
#   curl --proto '=https' --tlsv1.2 -LsSf https://github.com/Askpilot-AI-Number/loopness/raw/main/uninstall.sh | sh
#
# It keeps the project list, your own catalog and the files of each project.

set -eu

# The same banner and the same marks as the commands of loopness (`src/output.rs`). With a pipe, the
# output is plain text. `install.sh` has the same 3 functions.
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

# The first line of an error. The next lines go to the error output too.
problem() {
  # With the error output in a file: no escape code.
  [ -t 2 ] || fail=
  echo "${indent}${fail}uninstall: $1" >&2
}

# `sh` reads a script from a pipe in parts. With a function, a download that stops runs nothing.
uninstall() {
  look uninstaller
  config="${XDG_CONFIG_HOME:-$HOME/.config}/loopness"
  receipt="$config/loopness-receipt.json"
  if [ ! -f "$receipt" ]; then
    problem "there is no $receipt, so loopness did not come from its installer."
    echo "${indent}For a program of cargo, run \`cargo uninstall loopness\`." >&2
    echo "${indent}For a program of Homebrew, run \`brew uninstall loopness\`." >&2
    exit 1
  fi
  # With a different layout, for example `LOOPNESS_INSTALL_DIR=$CARGO_HOME`, the program is not
  # directly in the folder of the receipt.
  case "$(cat "$receipt")" in
    *'"install_prefix":"/'*'"install_layout":"flat"'*) ;;
    *)
      problem "$receipt does not give the folder of the program. Nothing changed."
      exit 1
      ;;
  esac
  program="$(sed -n 's/.*"install_prefix":"\([^"]*\)".*/\1/p' "$receipt")/loopness"

  # The agents of a session run `loopness` on each tool call, and `loopness --stop` ends a session.
  # A tmux server with `exit-empty off` runs with no session.
  sessions=$(tmux -L loopness list-sessions -F '#{session_name}' 2>/dev/null) || sessions=
  if [ -n "$sessions" ]; then
    problem "loopness runs these sessions:"
    echo "$sessions" | sed "s/^/$indent/" >&2
    echo "${indent}Run \`loopness --stop\` in the folder of each project, then run the uninstaller again." >&2
    exit 1
  fi

  # The installer makes the line of a profile with the same `sed`.
  line=". \"$(echo "$config/env.sh" | sed "s,$HOME,\$HOME,")\""
  for profile in "$HOME/.profile" "$HOME/.bashrc" "$HOME/.bash_profile" "$HOME/.bash_login" \
    "${ZDOTDIR:-$HOME}/.zshrc" "${ZDOTDIR:-$HOME}/.zshenv"; do
    if ! grep -qxF "$line" "$profile" 2>/dev/null; then
      if grep -qF "loopness/env.sh" "$profile" 2>/dev/null; then
        echo "${indent}${note}Remove the line with loopness/env.sh from $profile: it is not the line of the installer."
      fi
      continue
    fi
    # The installer adds an empty line, then its line: remove both.
    text=$(mktemp)
    awk -v line="$line" '
      $0 == line { empty = 0; next }
      empty { print ""; empty = 0 }
      $0 == "" { empty = 1; next }
      { print }
      END { if (empty) print "" }' "$profile" >"$text"
    # Not `mv`: a profile can be a link to a different folder.
    cat "$text" >"$profile" || {
      problem "cannot write $profile. Its new text is in $text."
      exit 1
    }
    rm -f "$text"
    row "$ok" Changed "$(short "$profile")"
  done

  # The receipt goes last, with its own `rm`: an uninstall that stops can run again.
  rm -f "$program" "$config/env.sh" "$config/env.fish" \
    "$HOME/.config/fish/conf.d/loopness.env.fish"
  rm -f "$receipt"
  rmdir "$config" 2>/dev/null || true
  row "$ok" Removed "$(short "$program")"
  if [ -n "$pretty" ]; then
    echo
  fi
  if [ -d "$config" ]; then
    echo "${indent}${dim}Your own files stay in $config${off}"
  fi
  echo "${indent}${dim}The files of loopness in your projects stay:${off}"
  echo "${indent}${dim}.loopness/, the skills and the hook files.${off}"
  if [ -n "$pretty" ]; then
    echo
  fi
}

uninstall
