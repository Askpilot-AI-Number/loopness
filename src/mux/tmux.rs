//! The tmux backend of [`Mux`]. It runs `tmux -L <socket>`, so it never uses the default tmux
//! server of the person.
//!
//! The flags were checked with tmux 3.7c on 2026-12-11.

use super::{Mux, PaneId, PaneInfo, PaneOption, PaneSpec, Scope};
use crate::access::{ENV_PROGRAM, MARK};
use crate::process;
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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
        // With no UTF-8 locale, tmux prints a tab of a format as `_` and a character such as `·`
        // as an escape. `-u` stops that (tmux 3.7c).
        command.arg("-u");
        if let Some(socket) = &self.socket {
            command.arg("-L").arg(socket);
        }
        if let Some(config) = &self.config {
            command.arg("-f").arg(config);
        }
        process::output(command.args(args)).context("cannot start tmux. Is tmux on the PATH?")
    }

    /// The loopness server: `LOOPNESS_TMUX_SOCKET` (the default is `loopness`), with the
    /// `tmux.conf` of the person, or the file of `LOOPNESS_TMUX_CONFIG`.
    pub fn loopness() -> Tmux {
        let socket =
            std::env::var("LOOPNESS_TMUX_SOCKET").unwrap_or_else(|_| "loopness".to_string());
        let config = std::env::var_os("LOOPNESS_TMUX_CONFIG").map(PathBuf::from);
        Tmux {
            socket: Some(socket),
            config,
        }
    }

    /// The environment of a pane of this server: the 2 variables of [`Tmux::loopness`], so that a
    /// command in the pane uses the same server.
    pub fn pane_environment(&self) -> Vec<(String, String)> {
        // Only the server of loopness starts a pane (`session::Project::environment`): it has a
        // socket.
        let socket = self
            .socket
            .clone()
            .expect("the loopness server has a socket");
        let mut env = vec![("LOOPNESS_TMUX_SOCKET".to_string(), socket)];
        if let Some(config) = &self.config {
            env.push((
                "LOOPNESS_TMUX_CONFIG".to_string(),
                config.to_string_lossy().into_owned(),
            ));
        }
        env
    }

    /// The arguments of the folder, the environment and the command of a new pane.
    fn spec_args(spec: &PaneSpec) -> Result<Vec<String>> {
        let dir = spec
            .dir
            .to_str()
            .context("the folder of a pane must be UTF-8")?;
        let mut args = vec!["-c".to_string(), dir.to_string()];
        for (name, value) in &spec.env {
            args.push("-e".to_string());
            args.push(format!("{name}={value}"));
        }
        Ok(args)
    }

    /// Run tmux with `head`, the arguments of `spec`, `tail`, then `--` and the command of `spec`.
    fn ok_spec(&self, head: &[&str], spec: &PaneSpec, tail: &[&str]) -> Result<String> {
        let spec_args = Tmux::spec_args(spec)?;
        let mut args: Vec<&str> = head.to_vec();
        args.extend(spec_args.iter().map(String::as_str));
        args.extend_from_slice(tail);
        args.push("--");
        args.extend(spec.command.iter().map(String::as_str));
        self.ok(&args)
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
        let output = self.run(&["has-session", "-t", &format!("={name}")])?;
        if output.status.success() {
            return Ok(true);
        }
        // tmux 3.7c: "error connecting to <socket> (No such file or directory)" when no server
        // runs, and "(Operation not permitted)" when a sandbox blocks the socket (S11b).
        let error = String::from_utf8_lossy(&output.stderr);
        let error = error.trim();
        if error.starts_with("error connecting to")
            && !error.ends_with("(No such file or directory)")
        {
            bail!(
                "cannot connect to the tmux server: {error}. A sandbox of an AI agent CLI can \
                 block the server: run the command outside the sandbox"
            );
        }
        Ok(false)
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

    fn capture_escaped(&self, pane: &PaneId) -> Result<String> {
        self.ok(&["capture-pane", "-e", "-p", "-t", &pane.0])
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

    fn version(&self) -> Result<String> {
        // `tmux -V` needs no server.
        let text = self.ok(&["-V"])?;
        let version = text.split_whitespace().nth(1).unwrap_or_default();
        Ok(version.to_string())
    }

    fn create_session(
        &self,
        name: &str,
        window: &str,
        size: Option<(usize, usize)>,
        spec: &PaneSpec,
        options: &[(&str, &str)],
    ) -> Result<PaneId> {
        let mut args = vec!["new-session", "-d", "-s", name, "-n", window];
        let size = size.map(|(width, height)| (width.to_string(), height.to_string()));
        if let Some((width, height)) = &size {
            args.extend(["-x", width, "-y", height]);
        }
        let spec_args = Tmux::spec_args(spec)?;
        args.extend(spec_args.iter().map(String::as_str));
        args.extend(["-P", "-F", "#{pane_id}", "--"]);
        args.extend(spec.command.iter().map(String::as_str));
        // The options are in the same call: the session of a program that ends at once is gone before
        // the next call, and no other command sees the session before its options (tmux 3.7c).
        let target = format!("={name}:{window}");
        args.extend([
            ";",
            "set-option",
            "-w",
            "-t",
            &target,
            "remain-on-exit",
            "on",
        ]);
        let session = format!("={name}:");
        for (option, value) in options {
            args.extend([";", "set-option", "-t", &session, option, value]);
        }
        let id = self.ok(&args)?;
        Ok(PaneId(id.trim().to_string()))
    }

    fn split(
        &self,
        target: &PaneId,
        side: bool,
        percent: Option<usize>,
        spec: &PaneSpec,
    ) -> Result<PaneId> {
        let direction = if side { "-h" } else { "-v" };
        let mut args = vec!["split-window", "-d", direction, "-t", &target.0];
        // `-l` with `%` came in tmux 3.1 (the CHANGES file of tmux; checked with tmux 3.7c).
        let size = percent.map(|percent| format!("{percent}%"));
        if let Some(size) = &size {
            args.extend(["-l", size]);
        }
        let id = self.ok_spec(&args, spec, &["-P", "-F", "#{pane_id}"])?;
        Ok(PaneId(id.trim().to_string()))
    }

    fn respawn(&self, pane: &PaneId, spec: &PaneSpec) -> Result<()> {
        self.ok_spec(&["respawn-pane", "-k", "-t", &pane.0], spec, &[])
            .map(drop)
    }

    fn kill_pane(&self, pane: &PaneId) -> Result<()> {
        self.ok(&["kill-pane", "-t", &pane.0]).map(drop)
    }

    fn new_window(&self, session: &str, name: &str, spec: &PaneSpec) -> Result<PaneId> {
        // `-d`: the window of the person stays the window that it sees (checked with tmux 3.7c).
        let target = format!("={session}:");
        let mut args = vec!["new-window", "-d", "-t", &target, "-n", name];
        let spec_args = Tmux::spec_args(spec)?;
        args.extend(spec_args.iter().map(String::as_str));
        args.extend(["-P", "-F", "#{pane_id}", "--"]);
        args.extend(spec.command.iter().map(String::as_str));
        // The option is in the same call, as in `create_session`: the window of a program that ends
        // at once is gone before the next call (tmux 3.7c).
        let window = format!("={session}:={name}");
        args.extend([";", "set-option", "-w", "-t", &window]);
        args.extend(["remain-on-exit", "on"]);
        let output = self.run(&args)?;
        let pane = PaneId(String::from_utf8_lossy(&output.stdout).trim().to_string());
        if !output.status.success() {
            // tmux makes the window before the option fails, for example for a name with a `.`.
            if !pane.0.is_empty() {
                let _ = self.kill_window(&pane);
            }
            let error = String::from_utf8_lossy(&output.stderr);
            bail!("tmux new-window failed: {}", error.trim());
        }
        Ok(pane)
    }

    fn kill_window(&self, pane: &PaneId) -> Result<()> {
        self.ok(&["kill-window", "-t", &pane.0]).map(drop)
    }

    fn kill_session(&self, name: &str) -> Result<()> {
        self.ok(&["kill-session", "-t", &format!("={name}")])
            .map(drop)
    }

    fn panes(&self, session: &str, options: &[&str]) -> Result<Vec<PaneInfo>> {
        let mut format = String::from(
            "#{pane_id}\t#{window_id}\t#{pane_left}\t#{pane_top}\t#{pane_width}\t#{pane_height}\t#{pane_dead}",
        );
        for option in options {
            format.push_str(&format!("\t#{{{option}}}"));
        }
        // A window ID (`@3`) gives the panes of that window, and a name the panes of the session.
        let text = if session.starts_with('@') {
            self.ok(&["list-panes", "-t", session, "-F", &format])?
        } else {
            self.ok(&[
                "list-panes",
                "-s",
                "-t",
                &format!("={session}"),
                "-F",
                &format,
            ])?
        };
        let mut panes = Vec::new();
        for line in text.lines() {
            let fields: Vec<&str> = line.split('\t').collect();
            let number = |index: usize| {
                fields
                    .get(index)
                    .and_then(|field| field.parse().ok())
                    .unwrap_or_default()
            };
            panes.push(PaneInfo {
                id: PaneId(fields[0].to_string()),
                window: fields.get(1).copied().unwrap_or_default().to_string(),
                left: number(2),
                top: number(3),
                width: number(4),
                height: number(5),
                dead: fields.get(6) == Some(&"1"),
                options: (0..options.len())
                    .map(|i| fields.get(7 + i).copied().unwrap_or_default().to_string())
                    .collect(),
            });
        }
        Ok(panes)
    }

    fn layout(&self, window: &str) -> Result<(String, usize, usize)> {
        let text = self.ok(&[
            "display-message",
            "-p",
            "-t",
            window,
            "#{window_layout}\t#{window_width}\t#{window_height}",
        ])?;
        let fields: Vec<&str> = text.trim_end().split('\t').collect();
        let [layout, width, height] = fields[..] else {
            bail!("tmux gave no layout for the window {window}");
        };
        Ok((layout.to_string(), width.parse()?, height.parse()?))
    }

    fn select_layout(&self, window: &str, text: &str) -> Result<()> {
        self.ok(&["select-layout", "-t", window, text]).map(drop)
    }

    fn change_layout(
        &self,
        window: &str,
        from: &str,
        swaps: &[(u32, u32)],
        to: &str,
    ) -> Result<()> {
        // In a format, `,` and `}` end a value, and `#` before them stops that. In a zoom, the visible
        // layout is different from the layout (tmux 3.4 and 3.7c). The checksum alone is not
        // sufficient: it has 16 bits.
        let from = from.replace(',', "#,").replace('}', "#}");
        let same = format!("#{{==:#{{window_visible_layout}},{from}}}");
        let mut write = String::new();
        for (a, b) in swaps {
            write.push_str(&format!("swap-pane -d -s '%{a}' -t '%{b}' ; "));
        }
        write.push_str(&format!("select-layout -t {window} '{to}'"));
        self.ok(&["if-shell", "-F", "-t", window, &same, &write])
            .map(drop)
    }

    fn swap(&self, a: &PaneId, b: &PaneId) -> Result<()> {
        self.ok(&["swap-pane", "-d", "-s", &a.0, "-t", &b.0])
            .map(drop)
    }

    fn set_option(&self, scope: Scope, name: &str, value: &str) -> Result<()> {
        match scope {
            Scope::Server => self.ok(&["set-option", "-s", name, value]),
            // `set-option -t` reads a pane target: `=shop` alone finds no session, `=shop:` does
            // (tmux 3.7c).
            Scope::Session(session) => {
                self.ok(&["set-option", "-t", &format!("={session}:"), name, value])
            }
            Scope::Window(window) => self.ok(&["set-option", "-w", "-t", window, name, value]),
        }
        .map(drop)
    }

    fn run_background(&self, command: &str) -> Result<()> {
        self.ok(&["run-shell", "-b", command]).map(drop)
    }

    fn display(&self, target: &str, format: &str) -> Result<String> {
        let text = self.ok(&["display-message", "-p", "-t", target, format])?;
        Ok(text.trim_end_matches('\n').to_string())
    }

    fn client_size(&self, client: &str) -> Result<(usize, usize)> {
        let text = self.ok(&[
            "display-message",
            "-p",
            "-c",
            client,
            "#{client_width} #{client_height}",
        ])?;
        let mut numbers = text.split_whitespace().map(str::parse::<usize>);
        match (numbers.next(), numbers.next()) {
            (Some(Ok(width)), Some(Ok(height))) => Ok((width, height)),
            _ => bail!("tmux gave no size for the client {client}: {text}"),
        }
    }

    fn popup(&self, client: &str, width: usize, height: usize, command: &[&str]) -> Result<i32> {
        // `-E` closes the popup when its command ends, and tmux then ends with the exit code of
        // the command. `-b rounded`, `-s` and `-S` came in tmux 3.3 (checked with tmux 3.7c).
        // A command of more than 1 argument runs with no shell: tmux runs 1 string with the
        // default shell of the person (`cmd-display-menu.c` of tmux 3.7c). `-e` (tmux 3.3) gives
        // the mark to the program of the popup only (checked with tmux 3.7c).
        let (width, height) = (width.to_string(), height.to_string());
        let mark = format!("{ENV_PROGRAM}={MARK}");
        let mut args = vec![
            "display-popup",
            "-c",
            client,
            "-E",
            "-x",
            "C",
            "-y",
            "C",
            "-w",
            &width,
            "-h",
            &height,
            "-b",
            "rounded",
            "-s",
            "bg=#000000,fg=colour231",
            "-S",
            "fg=colour231",
            "-e",
            &mark,
        ];
        args.extend(command);
        let output = self.run(&args)?;
        if output.status.code() == Some(1) && !output.stderr.is_empty() {
            bail!(
                "tmux display-popup failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        Ok(output.status.code().unwrap_or(0))
    }

    fn bind_mouse(&self, key: &str, command: &str) -> Result<()> {
        // `-t =` is the pane of the mouse event (tmux 3.7c).
        self.ok(&[
            "bind-key",
            "-T",
            "root",
            key,
            "run-shell",
            "-b",
            "-t",
            "=",
            command,
        ])
        .map(drop)
    }

    fn zoom(&self, pane: &PaneId) -> Result<()> {
        self.ok(&["resize-pane", "-Z", "-t", &pane.0]).map(drop)
    }

    fn message(&self, client: &str, text: &str) -> Result<()> {
        // tmux reads `#` in a message as the start of a format.
        let text = text.replace('#', "##");
        self.ok(&["display-message", "-c", client, "-d", "4000", &text])
            .map(drop)
    }

    fn capture_lines(&self, pane: &PaneId, lines: usize) -> Result<String> {
        let start = format!("-{lines}");
        self.ok(&["capture-pane", "-p", "-S", &start, "-t", &pane.0])
    }

    fn focus(&self, pane: &PaneId) -> Result<()> {
        self.ok(&["select-window", "-t", &pane.0])?;
        self.ok(&["select-pane", "-t", &pane.0]).map(drop)
    }

    fn clients(&self, session: &str) -> Result<Vec<String>> {
        let target = format!("={session}");
        let text = self.ok(&[
            "list-clients",
            "-t",
            &target,
            "-F",
            "#{client_activity}\t#{client_name}",
        ])?;
        let mut clients: Vec<(u64, String)> = text
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .map(|(time, name)| (time.parse().unwrap_or(0), name.to_string()))
            .collect();
        clients.sort_by_key(|client| std::cmp::Reverse(client.0));
        Ok(clients.into_iter().map(|(_, name)| name).collect())
    }

    fn attach(&self, name: &str) -> Result<()> {
        let target = format!("={name}");
        // In a pane of this server: change the session of the client.
        let ours = self
            .ok(&["display-message", "-p", "#{socket_path}"])
            .unwrap_or_default();
        let current = std::env::var("TMUX").unwrap_or_default();
        if !ours.trim().is_empty() && current.split(',').next() == Some(ours.trim()) {
            return self.ok(&["switch-client", "-t", &target]).map(drop);
        }
        let mut command = Command::new("tmux");
        // `session::start` attaches to the server of loopness: it has a socket.
        command.arg("-L").arg(
            self.socket
                .as_deref()
                .expect("the loopness server has a socket"),
        );
        if let Some(config) = &self.config {
            command.arg("-f").arg(config);
        }
        // With no $TMUX, a start in a pane of a different tmux server works: a nested client.
        command
            .args(["attach-session", "-t", &target])
            .env_remove("TMUX");
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            #[cfg(coverage)]
            let _saved = crate::coverage::save();
            let error = command.exec();
            Err(error).context("cannot start tmux attach-session")
        }
        #[cfg(not(unix))]
        {
            let status =
                process::status(&mut command).context("cannot start tmux attach-session")?;
            if !status.success() {
                bail!("tmux attach-session failed");
            }
            Ok(())
        }
    }
}
