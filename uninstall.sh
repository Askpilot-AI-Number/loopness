#!/bin/sh
# The uninstaller of loopness for macOS, Linux and WSL. It removes what the shell installer of a
# release made (`loopness-installer.sh` of dist 0.34.0, docs/release.md): the program, the receipt,
# the files that set the PATH, and their lines in the shell profiles.
#
#   curl --proto '=https' --tlsv1.2 -LsSf https://github.com/Askpilot-AI-Number/loopness/raw/main/uninstall.sh | sh
#
# It keeps the project list, your own catalog and the files of each project.

set -eu

# `sh` reads a script from a pipe in parts. With a function, a download that stops runs nothing.
uninstall() {
  config="${XDG_CONFIG_HOME:-$HOME/.config}/loopness"
  receipt="$config/loopness-receipt.json"
  if [ ! -f "$receipt" ]; then
    echo "uninstall: there is no $receipt, so loopness did not come from its installer." >&2
    echo "For a program of cargo, run \`cargo uninstall loopness\`." >&2
    echo "For a program of Homebrew, run \`brew uninstall loopness\`." >&2
    exit 1
  fi
  # With a different layout, for example `LOOPNESS_INSTALL_DIR=$CARGO_HOME`, the program is not
  # directly in the folder of the receipt.
  case "$(cat "$receipt")" in
    *'"install_prefix":"/'*'"install_layout":"flat"'*) ;;
    *)
      echo "uninstall: $receipt does not give the folder of the program. Nothing changed." >&2
      exit 1
      ;;
  esac
  program="$(sed -n 's/.*"install_prefix":"\([^"]*\)".*/\1/p' "$receipt")/loopness"

  # The agents of a session run `loopness` on each tool call, and `loopness --stop` ends a session.
  # A tmux server with `exit-empty off` runs with no session.
  sessions=$(tmux -L loopness list-sessions -F '#{session_name}' 2>/dev/null) || sessions=
  if [ -n "$sessions" ]; then
    echo "uninstall: loopness runs these sessions:" >&2
    echo "$sessions" >&2
    echo "Run \`loopness --stop\` in the folder of each project, then run the uninstaller again." >&2
    exit 1
  fi

  # The installer makes the line of a profile with the same `sed`.
  line=". \"$(echo "$config/env.sh" | sed "s,$HOME,\$HOME,")\""
  for profile in "$HOME/.profile" "$HOME/.bashrc" "$HOME/.bash_profile" "$HOME/.bash_login" \
    "${ZDOTDIR:-$HOME}/.zshrc" "${ZDOTDIR:-$HOME}/.zshenv"; do
    if ! grep -qxF "$line" "$profile" 2>/dev/null; then
      if grep -qF "loopness/env.sh" "$profile" 2>/dev/null; then
        echo "Remove the line with loopness/env.sh from $profile: it is not the line of the installer."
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
      echo "uninstall: cannot write $profile. Its new text is in $text." >&2
      exit 1
    }
    rm -f "$text"
    echo "Changed $profile"
  done

  # The receipt goes last, with its own `rm`: an uninstall that stops can run again.
  rm -f "$program" "$config/env.sh" "$config/env.fish" \
    "$HOME/.config/fish/conf.d/loopness.env.fish"
  rm -f "$receipt"
  rmdir "$config" 2>/dev/null || true
  echo "Removed $program"
  if [ -d "$config" ]; then
    echo "Your own files stay in $config"
  fi
  echo "The files of loopness in your projects stay: .loopness/, the skills and the hook files."
}

uninstall
