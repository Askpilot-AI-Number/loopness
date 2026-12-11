//! The tmux backend of [`Mux`]. It runs `tmux -L <socket>`, so it never uses the default tmux
//! server of the person.
//!
//! The flags were checked with tmux 3.7c on 2026-12-11.

use super::{Mux, PaneId, PaneOption};
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// 1 tmux server, by the name of its socket.
#[derive(Debug, Clone)]
pub struct Tmux {
    /// None: the server of the current pane (`$TMUX`).
    socket: Option<String>,
    config: Option<PathBuf>,
}

impl Tmux {
    /// The server with the socket name `socket`. If `config` has a path, a server that starts reads
    /// that file in place of the `tmux.conf` of the person (`-f`).
    pub fn new(socket: &str, config: Option<&Path>) -> Tmux {
        Tmux {
            socket: Some(socket.to_string()),
            config: config.map(Path::to_path_buf),
        }
    }

    /// The server of the pane that this program runs in. tmux finds it from `$TMUX`.
    pub fn current() -> Tmux {
        Tmux {
            socket: None,
            config: None,
        }
    }

    fn run(&self, args: &[&str]) -> Result<Output> {
        let mut command = Command::new("tmux");
        if let Some(socket) = &self.socket {
            command.arg("-L").arg(socket);
        }
        if let Some(config) = &self.config {
            command.arg("-f").arg(config);
        }
        command
            .args(args)
            .stdin(Stdio::null())
            .output()
            .context("cannot start tmux. Is tmux on the PATH?")
    }

    /// Run tmux, and give its output. An exit code that is not 0 is an error.
    fn ok(&self, args: &[&str]) -> Result<String> {
        let output = self.run(args)?;
        if !output.status.success() {
            bail!(
                "tmux {} failed: {}",
                args.first().unwrap_or(&""),
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

impl Mux for Tmux {
    fn has_session(&self, name: &str) -> Result<bool> {
        // `=` makes the name an exact match, not a prefix. A name with `.` or `:` does not work
        // here: tmux reads them as the separators of a pane and a window. S4 makes sure that the
        // session names have neither.
        Ok(self
            .run(&["has-session", "-t", &format!("={name}")])?
            .status
            .success())
    }

    fn new_session(&self, name: &str, dir: &Path, command: &[&str]) -> Result<PaneId> {
        let dir = dir
            .to_str()
            .context("the folder of a session must be UTF-8")?;
        // With the command in more than 1 argument, tmux runs the program directly, with no shell.
        let mut args = vec![
            "new-session",
            "-d",
            "-s",
            name,
            "-c",
            dir,
            "-P",
            "-F",
            "#{pane_id}",
            "--",
        ];
        args.extend_from_slice(command);
        Ok(PaneId(self.ok(&args)?.trim().to_string()))
    }

    fn send_text(&self, pane: &PaneId, text: &str) -> Result<()> {
        // `-l` types each character, so `Enter` and `C-c` are text. But tmux removes a `;` at the end
        // of an argument: it reads it as the end of a command. So loopness types the text with no
        // `;` at its end, and then types each such `;` as the hexadecimal key 3b.
        let body = text.trim_end_matches(';');
        if !body.is_empty() {
            self.ok(&["send-keys", "-t", &pane.0, "-l", "--", body])?;
        }
        let count = text.len() - body.len();
        if count > 0 {
            let mut args = vec!["send-keys", "-t", &pane.0, "-H"];
            args.extend(std::iter::repeat_n("3b", count));
            self.ok(&args)?;
        }
        Ok(())
    }

    fn send_enter(&self, pane: &PaneId) -> Result<()> {
        self.ok(&["send-keys", "-t", &pane.0, "Enter"]).map(drop)
    }

    fn capture(&self, pane: &PaneId) -> Result<String> {
        self.ok(&["capture-pane", "-p", "-t", &pane.0])
    }

    fn set_pane_option(&self, pane: &PaneId, name: &str, value: &str) -> Result<()> {
        self.ok(&["set-option", "-p", "-t", &pane.0, name, value])
            .map(drop)
    }

    fn pane_option(&self, pane: &PaneId, name: &str) -> Result<Option<String>> {
        // `-q` gives no error for an option that nobody set: the output is then empty.
        let value = self.ok(&["show-options", "-p", "-v", "-q", "-t", &pane.0, name])?;
        let value = value.trim_end_matches('\n');
        Ok((!value.is_empty()).then(|| value.to_string()))
    }

    fn update_pane_options(&self, pane: &PaneId, changes: &[PaneOption]) -> Result<()> {
        // 1 tmux call: the commands have a `;` argument between them (tmux 3.7c).
        let mut args: Vec<&str> = Vec::new();
        for change in changes {
            if !args.is_empty() {
                args.push(";");
            }
            match change {
                PaneOption::Set(name, value) => {
                    args.extend(["set-option", "-p", "-t", &pane.0, name, value])
                }
                PaneOption::Format(name, format) => {
                    args.extend(["set-option", "-p", "-F", "-t", &pane.0, name, format])
                }
                PaneOption::Unset(name) => {
                    args.extend(["set-option", "-p", "-u", "-t", &pane.0, name])
                }
            }
        }
        if args.is_empty() {
            return Ok(());
        }
        self.ok(&args).map(drop)
    }

    fn kill_server(&self) -> Result<()> {
        self.ok(&["kill-server"]).map(drop)
    }
}
