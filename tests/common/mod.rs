//! The test harness: files in a temporary folder, a private tmux server with the fake agent CLI,
//! and a sandbox with fake programs for `loopness doctor`.

// Each test file uses a different part of the harness.
#![allow(dead_code)]

use std::fs;
use std::path::Path;

/// The time limit of a wait for a condition. A slow system does not get to it: the macOS job of
/// GitHub needed more than 20 seconds for 1 wait. A condition that never comes fails the test.
pub const WAIT: std::time::Duration = std::time::Duration::from_secs(60);

/// A home folder that does not exist, for the process of the tests.
pub const NO_HOME: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/no-home");

/// The system runs this function before `main` of each test program, so before its first thread.
/// `config::load`, `config::parse` and `catalog::clis` read the local CLI catalog and the model cache
/// in the home folder: no test reads the files of the person.
///
/// It also sets the default action of SIGINT. A shell that starts the tests with `&` in a script gives
/// them an ignored SIGINT, and each program of a test inherits it. Then SC385 and SC484 fail: `kill
/// -INT` does nothing, and `sh` cannot trap an ignored signal.
#[used]
#[cfg_attr(
    target_vendor = "apple",
    unsafe(link_section = "__DATA,__mod_init_func")
)]
#[cfg_attr(target_os = "linux", unsafe(link_section = ".init_array"))]
#[cfg_attr(windows, unsafe(link_section = ".CRT$XCU"))]
static LEAVE_HOME: extern "C" fn() = {
    #[cfg(unix)]
    unsafe extern "C" {
        fn signal(number: i32, handler: usize) -> usize;
    }
    extern "C" fn leave_home() {
        // SAFETY: the process has only 1 thread before `main`.
        unsafe {
            std::env::set_var("HOME", NO_HOME);
            std::env::remove_var("XDG_CONFIG_HOME");
            // SIGINT is 2 and `SIG_DFL` is 0 on Linux and macOS.
            #[cfg(unix)]
            signal(2, 0);
        }
    }
    leave_home
};

/// The mark of a command that a program of Loopness starts (`docs/scenarios/access.md`).
pub const PROGRAM: (&str, &str) = ("LOOPNESS_PROGRAM", "1");

/// The empty row above the banner, and the 5 rows of the banner (SC400).
pub const BANNER: &str = "
  ▄▄▄      ▄▄▄      ▄▄▄      ▄▖
  ███      ███      ███      █▌   ▗▄▄▄▖ ▗▄▄▄▖ ▄▄▄▄▖ ▄▄▄▄▖ ▗▄▄▄▖ ▗▄▄▄▄ ▗▄▄▄▄
  ███      ███      ███      █▌   █▌ ▐█ █▌ ▐█ █▌ ▐█ █▌ ▐█ █▙▄▟█ ▜▙▄▄▖ ▜▙▄▄▖
  ███      ███      ███      █▙▄▄ ▜▙▄▟▛ ▜▙▄▟▛ █▙▄▟▛ █▌ ▐█ ▜▙▄▄▄ ▄▄▄▟▛ ▄▄▄▟▛
                                              █▌
";

/// The model cache of Codex of the scenarios SC423 to SC434: the form of `~/.codex/models_cache.json`
/// of Codex 0.179.0, with 1 key that Loopness does not read.
pub const MODEL_CACHE: &str = r#"{
  "client_version": "0.179.0",
  "models": [
    { "slug": "gpt-a", "display_name": "A", "visibility": "list", "priority": 2,
      "supported_reasoning_levels": [{ "effort": "low" }, { "effort": "high" }] },
    { "slug": "gpt-b", "display_name": "B", "visibility": "list", "priority": 1,
      "supported_reasoning_levels": [{ "effort": "low" }, { "effort": "medium" }, { "effort": "max" }] },
    { "slug": "gpt-c", "display_name": "C", "visibility": "hide", "priority": 3,
      "supported_reasoning_levels": [{ "effort": "low" }, { "effort": "medium" }] }
  ]
}"#;

/// The path of the model cache of Codex in a home folder.
pub const MODEL_CACHE_FILE: &str = ".codex/models_cache.json";

/// The model file of Grok Build of the scenario SC556: the form of `~/.grok/models_cache.json` of
/// Grok Build 1.0.116.
pub const GROK_CACHE: &str = r#"{
  "grok_version": "1.0.116",
  "models": {
    "grok-5": { "info": { "id": "grok-5", "hidden": false,
      "reasoning_efforts": [{ "value": "xhigh" }, { "value": "high" }, { "value": "low" }] } },
    "grok-old": { "info": { "id": "grok-old", "hidden": true,
      "reasoning_efforts": [{ "value": "high" }] } },
    "grok-4.7": { "info": { "id": "grok-4.7", "hidden": false,
      "reasoning_efforts": [{ "value": "high" }, { "value": "low" }] } }
  }
}"#;

/// The path of the model file of Grok Build in a home folder.
pub const GROK_CACHE_FILE: &str = ".grok/models_cache.json";

/// The path of the model file of Mistral Vibe in a home folder.
pub const VIBE_CACHE_FILE: &str = ".vibe/model_catalog_cache.json";

/// The path of the file with the model catalog filter of Mistral Vibe in a home folder.
pub const VIBE_FILTER_FILE: &str = ".vibe/experiment_eval_cache.json";

/// 1 entry of the model file of Mistral Vibe 3.2.7: its name, its time, and the ID and the efforts
/// of each model.
pub fn vibe_entry(name: &str, time: u64, models: &[(&str, &[&str])]) -> String {
    let models: Vec<serde_json::Value> = models
        .iter()
        .map(|(id, efforts)| {
            serde_json::json!({ "id": id, "parameters": { "reasoning": efforts }, "requires": null })
        })
        .collect();
    let entry = serde_json::json!({
        "stored_at_timestamp": time,
        "payload": { "models": models },
    });
    format!("\"{name}\": {entry}")
}

/// Write `text` into `path`, and make its parent folders.
pub fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().expect("a file has a parent folder"))
        .expect("make the folder");
    fs::write(path, text).expect("write the file");
}

/// The text of the file at `path`.
pub fn read(path: &Path) -> String {
    fs::read_to_string(path).expect("read the file")
}

/// Copy the loopness program to `to`, and wait until the copy runs. On Linux, a new copy can give
/// "Text file busy" for a short time. The cause: a different test of this process can fork while
/// the copy is open for write, and the child keeps the copy open until it starts its program.
pub fn copy_program(to: &Path) {
    fs::create_dir_all(to.parent().expect("a file has a parent folder")).expect("make the folder");
    fs::copy(env!("CARGO_BIN_EXE_loopness"), to).expect("copy the program");
    for _ in 0..100 {
        match loopness::process::output(std::process::Command::new(to).arg("--version")) {
            Err(error) if error.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            result => {
                result.expect("run the copy");
                return;
            }
        }
    }
    panic!("the copy of loopness stays busy");
}

// The test files with no tmux and no sandbox do not use this part.
#[cfg(unix)]
#[allow(unused_imports)]
pub use unix::*;

#[cfg(unix)]
mod unix {
    use super::{PROGRAM, write};
    use loopness::detect::program;
    use loopness::mux::{Mux, PaneId, Tmux};
    use loopness::process;
    use std::io::{BufRead, BufReader, Read};
    use std::os::fd::OwnedFd;
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
    use std::path::{Path, PathBuf};
    use std::process::{Child, ChildStderr, Command, Output, Stdio};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};
    use std::{env, fs, thread};
    use tempfile::TempDir;

    /// Set the mode of a file or a folder.
    pub fn set_mode(path: &Path, mode: u32) {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).expect("set the mode");
    }

    /// The mode of a file or a folder for a step of a test. The mode `back` comes back at the end
    /// of the step, also when the test fails: a folder with no write mode stops the removal of
    /// the sandbox.
    pub struct Mode(PathBuf, u32);

    impl Mode {
        pub fn set(path: &Path, mode: u32, back: u32) -> Mode {
            set_mode(path, mode);
            Mode(path.to_path_buf(), back)
        }
    }

    impl Drop for Mode {
        fn drop(&mut self) {
            set_mode(&self.0, self.1);
        }
    }

    /// The variable of a coverage build (`docs/quality.md`) as `NAME=value`, when it is set. A test
    /// that clears the environment of loopness gives it on, so the coverage of loopness stays.
    pub fn profile_variable() -> Option<String> {
        env::var("LLVM_PROFILE_FILE")
            .ok()
            .map(|value| format!("LLVM_PROFILE_FILE={value}"))
    }

    /// A private tmux server. It reads no `tmux.conf`. When the test ends, the server stops and its
    /// socket file goes: tmux 3.7c keeps the socket file after `kill-server`.
    pub struct TmuxServer {
        pub tmux: Tmux,
        pub name: String,
        socket: PathBuf,
    }

    /// Run `command` with the streams that the test gave it. `process::output` replaces each stream.
    pub fn output_with_streams(command: &mut Command) -> Output {
        let child = process::start(command).expect("start the command");
        child.wait_with_output().expect("wait for the command")
    }

    /// An output that is closed: a pipe with no reader. The pipe comes from the start of a program that
    /// ended. With `std::io::pipe`, a program that a different test starts at the same time can keep
    /// the reader.
    pub fn closed_pipe() -> OwnedFd {
        let mut child =
            process::start(Command::new("true").stdin(Stdio::piped())).expect("run true");
        let writer = child.stdin.take().expect("the input of the program");
        child.wait().expect("wait for true");
        writer.into()
    }

    impl TmuxServer {
        pub fn new() -> TmuxServer {
            static COUNT: AtomicUsize = AtomicUsize::new(0);
            let name = format!(
                "loopness-test-{}-{}",
                std::process::id(),
                COUNT.fetch_add(1, Ordering::SeqCst)
            );
            let uid = process::output(Command::new("id").arg("-u")).expect("run id -u");
            let uid = String::from_utf8_lossy(&uid.stdout).trim().to_string();
            // The socket folder of tmux: $TMUX_TMPDIR/tmux-<uid>, or /tmp/tmux-<uid>.
            let base = env::var_os("TMUX_TMPDIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/tmp"));
            TmuxServer {
                tmux: Tmux::new(&name, Some(Path::new("/dev/null"))),
                socket: base.join(format!("tmux-{uid}")).join(&name),
                name,
            }
        }

        /// Run tmux on this server with `args`, and give its output.
        pub fn raw(&self, args: &[&str]) -> String {
            let output = process::output(
                Command::new("tmux")
                    .args(["-L", &self.name, "-f", "/dev/null"])
                    .args(args)
                    // The first command starts the server, and each pane gets the variables of the
                    // server. No board of a test goes to GitHub.
                    .env("LOOPNESS_VERSION_CHECK", "0")
                    // No board of a test runs a program of the person for its model list.
                    .env("LOOPNESS_MODEL_CHECK", "0"),
            )
            .expect("run tmux");
            String::from_utf8_lossy(&output.stdout)
                .trim_end()
                .to_string()
        }

        /// The agent panes of the session as columns of agent names, from left to right.
        pub fn columns(&self, session: &str) -> Vec<Vec<String>> {
            // The board is a side pane, not a column.
            // Only the window of the agents: a reviewer and its parts also have hidden windows.
            let all = self
                .tmux
                .panes(session, &["@loopness-agent", "@loopness-board"])
                .expect("list the panes");
            let window = all
                .first()
                .map(|pane| pane.window.clone())
                .unwrap_or_default();
            let panes: Vec<_> = all
                .into_iter()
                .filter(|pane| pane.options[1] != "1" && pane.window == window)
                .collect();
            let cells: Vec<(u32, usize, usize)> = panes
                .iter()
                .map(|pane| {
                    (
                        pane.id.0.trim_start_matches('%').parse().unwrap(),
                        pane.left,
                        pane.top,
                    )
                })
                .collect();
            loopness::session::layout::columns(&cells)
                .into_iter()
                .map(|column| {
                    column
                        .into_iter()
                        .map(|id| {
                            let pane = panes
                                .iter()
                                .find(|pane| pane.id.0 == format!("%{id}"))
                                .unwrap();
                            pane.options[0].clone()
                        })
                        .collect()
                })
                .collect()
        }

        /// The width and the height of the pane of `agent` in the session.
        pub fn size(&self, session: &str, agent: &str) -> (usize, usize) {
            let panes = self
                .tmux
                .panes(session, &["@loopness-agent"])
                .expect("list the panes");
            let pane = panes
                .iter()
                .find(|pane| pane.options[0] == agent)
                .expect("a pane of the agent");
            (pane.width, pane.height)
        }
    }

    impl Drop for TmuxServer {
        fn drop(&mut self) {
            let _ = self.tmux.kill_server();
            let _ = fs::remove_file(&self.socket);
        }
    }

    /// The time limit of a wait of [`Terminal`].
    const TERMINAL_WAIT: Duration = Duration::from_secs(10);

    /// A test terminal (`docs/scenarios/buttons.md`): a pane of a second private tmux server
    /// attaches to a session of `server`. A test sends mouse events and keys to that pane, and
    /// reads its screen.
    ///
    /// A wait fails only after a check that started after its limit. The cause: on macOS, Rust 1.100.1
    /// makes a pipe and its close-on-exec flag in 2 steps. A tmux server that a different test starts
    /// between them holds the pipe, and `raw` then waits until that server ends. Its text is old at
    /// that time.
    pub struct Terminal {
        outer: TmuxServer,
        last_click: std::cell::Cell<Option<Instant>>,
    }

    impl Terminal {
        /// A terminal of `width` x `height` cells that shows the session `session`.
        pub fn attach(server: &TmuxServer, session: &str, width: usize, height: usize) -> Terminal {
            // tmux refuses an attach in a pane of a different tmux server when `TMUX` is set.
            let script = format!(
                "env -u TMUX tmux -L {} -f /dev/null attach -t ={session}; sleep 600",
                server.name
            );
            Terminal::run(server, &script, width, height)
        }

        /// A terminal of `width` x `height` cells that runs the shell script `script`. It is ready
        /// when `server` has a client.
        pub fn run(server: &TmuxServer, script: &str, width: usize, height: usize) -> Terminal {
            let outer = TmuxServer::new();
            // The command goes to tmux as separate arguments, so tmux starts `sh` directly and not
            // the shell of the person (a `zsh -c` of a person ended the pane at once).
            outer.raw(&[
                "new-session",
                "-d",
                "-s",
                "t",
                "-x",
                &width.to_string(),
                "-y",
                &height.to_string(),
                "sh",
                "-c",
                script,
            ]);
            let terminal = Terminal {
                outer,
                last_click: std::cell::Cell::new(None),
            };
            let start = Instant::now();
            loop {
                let late = start.elapsed() >= TERMINAL_WAIT;
                let clients = server.raw(&["list-clients", "-F", "#{client_name}"]);
                if !clients.is_empty() {
                    return terminal;
                }
                assert!(!late, "the terminal did not attach:\n{}", terminal.screen());
                thread::sleep(Duration::from_millis(50));
            }
        }

        /// The screen of the terminal.
        pub fn screen(&self) -> String {
            self.outer.raw(&["capture-pane", "-p", "-t", "=t:"])
        }

        /// The screen of the terminal with its colors: SGR escape sequences.
        pub fn screen_with_colors(&self) -> String {
            self.outer.raw(&["capture-pane", "-p", "-e", "-t", "=t:"])
        }

        /// A press and a release of the left mouse button at the column `x` and the row `y`. They
        /// count from 1.
        pub fn click(&self, x: usize, y: usize) {
            // A second press within `double-click-time` (300 ms) is a second click for tmux, and
            // not `MouseDown1` (tmux 3.7c). Each click of a test is a new click.
            if let Some(last) = self.last_click.get() {
                let wait = Duration::from_millis(500).saturating_sub(last.elapsed());
                thread::sleep(wait);
            }
            self.last_click.set(Some(Instant::now()));
            let event = format!("\x1b[<0;{x};{y}M\x1b[<0;{x};{y}m");
            self.outer.raw(&["send-keys", "-t", "=t:", "-l", &event]);
        }

        /// A movement of the mouse with no button to the column `x` and the row `y`.
        pub fn motion(&self, x: usize, y: usize) {
            let event = format!("\x1b[<35;{x};{y}M");
            self.outer.raw(&["send-keys", "-t", "=t:", "-l", &event]);
        }

        /// A press and a release of the right mouse button at the column `x` and the row `y`.
        pub fn right_click(&self, x: usize, y: usize) {
            let event = format!("\x1b[<2;{x};{y}M\x1b[<2;{x};{y}m");
            self.outer.raw(&["send-keys", "-t", "=t:", "-l", &event]);
        }

        /// 1 step of the mouse wheel at the column `x` and the row `y`, down or up.
        pub fn wheel(&self, x: usize, y: usize, down: bool) {
            let button = if down { 65 } else { 64 };
            let event = format!("\x1b[<{button};{x};{y}M");
            self.outer.raw(&["send-keys", "-t", "=t:", "-l", &event]);
        }

        /// Push the keys, for example `Escape`, `C-c`, `Enter` or `y`.
        pub fn keys(&self, keys: &[&str]) {
            let mut args = vec!["send-keys", "-t", "=t:"];
            args.extend(keys);
            self.outer.raw(&args);
        }

        /// The column and the row (from 1) of the first `text` on the screen in a row that has
        /// `marker`, after waiting up to 10 seconds.
        pub fn find_in(&self, marker: &str, text: &str) -> (usize, usize) {
            let start = Instant::now();
            loop {
                let late = start.elapsed() >= TERMINAL_WAIT;
                let screen = self.screen();
                for (index, line) in screen.lines().enumerate() {
                    if !line.contains(marker) {
                        continue;
                    }
                    if let Some(at) = line.find(text) {
                        return (line[..at].chars().count() + 1, index + 1);
                    }
                }
                assert!(!late, "no `{text}` in a row with `{marker}`:\n{screen}");
                thread::sleep(Duration::from_millis(50));
            }
        }

        /// Wait up to 10 seconds for `text` on the screen.
        pub fn wait_for(&self, text: &str) {
            self.find_in(text, text);
        }

        /// Wait up to 10 seconds until the screen has no `text`.
        pub fn wait_gone(&self, text: &str) {
            let start = Instant::now();
            loop {
                let late = start.elapsed() >= TERMINAL_WAIT;
                let screen = self.screen();
                if !screen.contains(text) {
                    return;
                }
                assert!(!late, "`{text}` stays:\n{screen}");
                thread::sleep(Duration::from_millis(50));
            }
        }

        /// Wait until the screen shows the frame of the board pane of `session` at its size: the
        /// version row is its last row, the first service is 2 rows below `SERVICES`, and the blue
        /// cell of that service is at its column for the width. After a new size, tmux shows the old
        /// frame until the board draws again (tmux 3.7c). In that time, the rows of the old frame
        /// can have a different place, and the board drops each click (SC335).
        pub fn settled(&self, server: &TmuxServer, session: &str) {
            let start = Instant::now();
            loop {
                let late = start.elapsed() >= TERMINAL_WAIT;
                let panes = server.tmux.panes(session, &["@loopness-board"]).unwrap();
                let board = panes
                    .iter()
                    .find(|pane| pane.options[0] == "1")
                    .expect("the board pane");
                let version = self.find_in("loopness v", "loopness v").1;
                let title = self.find_in("SERVICES", "SERVICES").1;
                let first = self.find_in("▇ ", "▇").1;
                let blue = board.left + loopness::board::frame::blue_column(board.width);
                let cell = self
                    .screen()
                    .lines()
                    .nth(first - 1)
                    .and_then(|row| row.chars().nth(blue - 1));
                if version == board.top + board.height && first == title + 2 && cell == Some('▇')
                {
                    return;
                }
                assert!(!late, "{}", self.screen());
                thread::sleep(Duration::from_millis(100));
            }
        }

        /// Click the middle of the first `text` in a row that has `marker`.
        pub fn click_text(&self, marker: &str, text: &str) {
            let (x, y) = self.find_in(marker, text);
            self.click(x + text.chars().count() / 2, y);
        }
    }

    /// The fake AI agent CLI of `docs/scenarios/mux.md`.
    pub fn fake_agent() -> String {
        format!(
            "{}/tests/fixtures/fake-agent.sh",
            env!("CARGO_MANIFEST_DIR")
        )
    }

    /// The tests command of the queue of the gates (`docs/scenarios/gate.md`): it adds a line to
    /// `../starts`, and it runs until the file `../$GO` exists (`../go` with no `GO`). `../$GO.pid` has its
    /// process ID. It ends when the sandbox is gone.
    pub const UNTIL_GO: &str = "echo $$ > \"../${GO:-go}.pid\"; echo start >> ../starts; \
        while [ ! -e \"../${GO:-go}\" ]; do sleep 0.1 || exit 1; done; echo '1 passed'";

    /// A `loopness gate` that runs.
    pub struct Gate {
        child: Child,
        errors: BufReader<ChildStderr>,
    }

    impl Gate {
        /// The next line of its error output. Empty: the gate ended.
        pub fn line(&mut self) -> String {
            let mut line = String::new();
            self.errors.read_line(&mut line).expect("read the gate");
            line
        }

        /// Kill it with `kill -9`.
        pub fn kill(mut self) {
            self.child.kill().expect("kill the gate");
            self.child.wait().expect("wait for the gate");
        }

        /// Wait for its end. The result is its exit code, its output and the rest of its error output.
        pub fn end(mut self) -> (i32, String, String) {
            let mut errors = String::new();
            self.errors
                .read_to_string(&mut errors)
                .expect("read the gate");
            let output = self.child.wait_with_output().expect("wait for the gate");
            let text = String::from_utf8_lossy(&output.stdout).into_owned();
            (output.status.code().unwrap_or(-1), text, errors)
        }
    }

    /// Wait until the screen of the pane shows `text`, and give the screen. Stop the test after
    /// [`WAIT`](super::WAIT).
    pub fn wait_for(mux: &impl Mux, pane: &PaneId, text: &str) -> String {
        let start = Instant::now();
        loop {
            let screen = mux.capture(pane).expect("capture the pane");
            if screen.contains(text) {
                return screen;
            }
            assert!(
                start.elapsed() < super::WAIT,
                "no `{text}` on the screen:\n{screen}"
            );
            thread::sleep(Duration::from_millis(50));
        }
    }

    /// A temporary folder with `bin/` (the only folder of the `PATH`), `home/` (the home folder),
    /// `gitconfig` (the global git config) and `work/` (the current folder of loopness).
    pub struct Sandbox {
        dir: TempDir,
    }

    /// A fake gh that is signed in to the account `octo`, with 2 organizations.
    pub const GH_SIGNED_IN: &str = r#"case "$*" in
  --version) printf 'gh version 2.100.0 (2026-09-03)\n' ;;
  "api user --jq .login") printf 'octo\n' ;;
  "api --paginate user/orgs --jq .[].login") printf 'org-a\norg-b\n' ;;
  *) exit 1 ;;
esac"#;

    /// A fake gh with no account: gh 2.100.0 gives the exit code 4.
    pub const GH_SIGNED_OUT: &str = r#"case "$*" in
  --version) printf 'gh version 2.100.0 (2026-09-03)\n' ;;
  *) printf 'To get started with GitHub CLI, please run:  gh auth login\n' >&2; exit 4 ;;
esac"#;

    /// A fake gh that cannot get to GitHub.
    pub const GH_NO_NETWORK: &str = r#"case "$*" in
  --version) printf 'gh version 2.100.0 (2026-09-03)\n' ;;
  *) printf 'error connecting to api.github.com\ncheck your internet connection\n' >&2; exit 1 ;;
esac"#;

    /// A fake Docker with a server that runs.
    pub const DOCKER_RUNS: &str = r#"case "$1" in
  --version) printf 'Docker version 29.8.0, build 88096ef\n' ;;
  version) printf '29.8.0\n' ;;
esac"#;

    /// A fake Docker with a server that does not run.
    pub const DOCKER_STOPPED: &str = r#"case "$1" in
  --version) printf 'Docker version 29.8.0, build 88096ef\n' ;;
  version) printf 'Cannot connect to the Docker daemon\n' >&2; exit 1 ;;
esac"#;

    impl Sandbox {
        /// A sandbox with only the required parts: the real git and sh, a fake tmux, a fake Claude
        /// Code and a git user. No package manager, no gh and no Docker. `init` runs an install
        /// command with sh.
        pub fn complete() -> Sandbox {
            // The name tells `scripts/leftovers.sh` the clone (the inode number of its folder) and the
            // test program: a process with this path in its command is of this test.
            let clone = fs::metadata(env!("CARGO_MANIFEST_DIR")).expect("the folder of the clone");
            let prefix = format!(".tmp{}-{}-", clone.ino(), std::process::id());
            let folder = tempfile::Builder::new().prefix(&prefix).tempdir();
            let sandbox = Sandbox {
                dir: folder.expect("make a temporary folder"),
            };
            for folder in ["bin", "home", "work"] {
                fs::create_dir_all(sandbox.path(folder)).expect("make a folder");
            }
            let git = program::find("git").expect("the tests need git on the PATH");
            symlink(git, sandbox.path("bin/git")).expect("link git");
            let sh = program::find("sh").expect("the tests need sh on the PATH");
            symlink(sh, sandbox.path("bin/sh")).expect("link sh");
            sandbox.fake("tmux", "printf 'tmux 3.7c\\n'");
            sandbox.fake("claude", "printf '2.1.345 (Claude Code)\\n'");
            sandbox.git_config("[user]\n\tname = Test Person\n\temail = test-person@localhost\n");
            sandbox
        }

        /// The path of `relative` in the sandbox.
        pub fn path(&self, relative: &str) -> PathBuf {
            self.dir.path().join(relative)
        }

        /// Put the program `name` into `bin/`: a shell script with the body `body`.
        pub fn fake(&self, name: &str, body: &str) {
            // A new file, not a write through a link: that write changes the real program.
            let new = self.path(&format!("bin/.{name}.new"));
            let _ = fs::remove_file(&new);
            // `cp` writes the program, not this process. A program that a different test starts at
            // the same time gets a copy of each open file of this process until its `exec`. Linux
            // does not run a program that is open for writing: "Text file busy".
            let text = self.path(&format!("bin/.{name}.text"));
            write(&text, &format!("#!/bin/sh\n{body}\n"));
            let copied = process::status(Command::new("cp").arg(&text).arg(&new));
            assert!(copied.expect("run cp").success(), "copy the program");
            fs::set_permissions(&new, fs::Permissions::from_mode(0o755))
                .expect("make the program executable");
            self.replace(&new, name);
        }

        /// Put the file `new` in the place of the program `name` in 1 step: a process that loopness
        /// starts at the same time, for example the git thread of a board, finds a program.
        fn replace(&self, new: &Path, name: &str) {
            fs::rename(new, self.path(&format!("bin/{name}"))).expect("replace the program");
        }

        /// Put the program `name` into `bin/`: a shell script that writes its arguments as 1 line
        /// into `calls/<name>.log`, then runs `body`.
        pub fn recorder(&self, name: &str, body: &str) {
            let log = self.path(&format!("calls/{name}.log"));
            fs::create_dir_all(log.parent().expect("the log has a folder"))
                .expect("make the folder");
            self.fake(
                name,
                &format!("printf '%s\\n' \"$*\" >> '{}'\n{body}", log.display()),
            );
        }

        /// The argument lines of each run of the recorder `name`.
        pub fn calls(&self, name: &str) -> Vec<String> {
            fs::read_to_string(self.path(&format!("calls/{name}.log")))
                .map(|text| text.lines().map(str::to_string).collect())
                .unwrap_or_default()
        }

        /// The absolute path of `relative` with no symbolic link in it. loopness gets its current
        /// folder in this form: on macOS, `/var` is a link to `/private/var`.
        pub fn real(&self, relative: &str) -> PathBuf {
            fs::canonicalize(self.path(relative)).expect("the path exists")
        }

        /// Run loopness with `args` in `folder` of the sandbox, with no terminal.
        pub fn loopness(&self, folder: &str, args: &[&str]) -> Output {
            self.loopness_as(folder, "", args)
        }

        /// `loopness` as the agent `agent`. An empty agent is a person.
        pub fn loopness_as(&self, folder: &str, agent: &str, args: &[&str]) -> Output {
            process::output(
                self.command(env!("CARGO_BIN_EXE_loopness"))
                    .env("LOOPNESS_AGENT", agent)
                    .current_dir(self.path(folder))
                    .args(args)
                    .stdin(Stdio::null()),
            )
            .expect("run loopness")
        }

        /// Start `loopness ARGS` in a terminal of `server`, in `folder` of the sandbox, with only the
        /// environment of the sandbox. After loopness ends, the pane shows `exit=<code>`.
        pub fn terminal(&self, server: &TmuxServer, folder: &str, args: &[&str]) -> PaneId {
            self.terminal_with(server, folder, &[], args)
        }

        /// `terminal` with the variables `extra` (`NAME=value`) too.
        pub fn terminal_with(
            &self,
            server: &TmuxServer,
            folder: &str,
            extra: &[String],
            args: &[&str],
        ) -> PaneId {
            let script = format!("{} {}", env!("CARGO_BIN_EXE_loopness"), args.join(" "));
            self.terminal_script(server, folder, extra, &script)
        }

        /// Run the shell script `script` in a terminal, as `terminal_with`.
        pub fn terminal_script(
            &self,
            server: &TmuxServer,
            folder: &str,
            extra: &[String],
            script: &str,
        ) -> PaneId {
            let script = format!("{script}; printf 'exit=%s\\n' \"$?\"; /bin/sleep 600");
            let environment = [
                format!("PATH={}", self.path("bin").display()),
                format!("HOME={}", self.path("home").display()),
                format!("GIT_CONFIG_GLOBAL={}", self.path("gitconfig").display()),
            ];
            let profile = profile_variable();
            let mut command = vec!["/usr/bin/env", "-i", "TERM=xterm"];
            command.extend(environment.iter().map(String::as_str));
            command.extend(profile.as_deref());
            command.extend(extra.iter().map(String::as_str));
            command.extend(["GIT_CONFIG_NOSYSTEM=1", "/bin/sh", "-c", &script]);
            let folder = self.path(folder);
            let folder = folder.to_string_lossy();
            let mut start = vec!["new-session", "-d", "-s", "loopness", "-c", &folder];
            start.extend(["-P", "-F", "#{pane_id}", "--"]);
            start.extend(command);
            let pane = server.raw(&start);
            assert!(!pane.is_empty(), "start loopness in a terminal");
            PaneId(pane)
        }

        /// Put a `tmux` into `bin/` that runs the real tmux. Before the first call whose arguments
        /// match the shell pattern `glob`, it runs the real tmux with `before` on the server of
        /// `LOOPNESS_TMUX_SOCKET`: a change that a person or an other command makes between 2 calls
        /// of loopness.
        pub fn tmux_before(&self, glob: &str, before: &str) {
            let real = program::find("tmux").expect("the tests need tmux on the PATH");
            let marker = self.path("tmux-before.done");
            let _ = fs::remove_file(&marker);
            self.fake(
                "tmux",
                &format!(
                    "case \"$*\" in\n{glob})\n  if [ ! -e '{marker}' ]; then\n    : > '{marker}'\n    \
                     '{real}' -L \"$LOOPNESS_TMUX_SOCKET\" -f /dev/null {before} >/dev/null 2>&1\n  \
                     fi ;;\nesac\nexec '{real}' \"$@\"",
                    marker = marker.display(),
                    real = real.display(),
                ),
            );
        }

        /// Put a `tmux` into `bin/` that runs the real tmux. After the first call whose arguments
        /// match the shell pattern `glob`, it runs the shell script `after`. Only then the caller
        /// goes on, so a slow computer does not change the order of the steps. In the script,
        /// `tmux` is the real tmux on the server of `LOOPNESS_TMUX_SOCKET`. From that call on,
        /// `calls("tmux")` has each call that ended.
        pub fn tmux_after(&self, glob: &str, after: &str) {
            let real = program::find("tmux").expect("the tests need tmux on the PATH");
            let (marker, log) = (self.path("tmux-after.done"), self.path("calls/tmux.log"));
            let _ = fs::remove_file(&marker);
            write(&log, "");
            self.fake(
                "tmux",
                &format!(
                    "tmux() {{ '{real}' -L \"$LOOPNESS_TMUX_SOCKET\" -f /dev/null \"$@\"; }}\n\
                     case \"$*\" in\n{glob})\n  if [ ! -e '{marker}' ]; then\n    : > '{marker}'\n    \
                     '{real}' \"$@\" || exit\n    {after}\n    printf '%s\\n' \"$*\" > '{log}'\n    exit 0\n  \
                     fi ;;\nesac\n'{real}' \"$@\"\ncode=$?\nprintf '%s\\n' \"$*\" >> '{log}'\nexit $code",
                    marker = marker.display(),
                    log = log.display(),
                    real = real.display(),
                ),
            );
        }

        /// [`Sandbox::tmux_after`] that waits until the pane `pane` shows `text`. After
        /// [`WAIT`](super::WAIT), the call of tmux fails, and its error names the text. The wait
        /// also ends when the sandbox is gone.
        pub fn tmux_shows_after(&self, glob: &str, pane: &str, text: &str) {
            let tries = super::WAIT.as_millis() / 50;
            self.tmux_after(
                glob,
                &format!(
                    "n=0\n    until case \"$(tmux capture-pane -p -t '{pane}')\" in *'{text}'*) true ;; *) false ;; esac\n    \
                     do\n      [ -e \"$0\" ] || exit 1\n      n=$((n + 1))\n      if [ $n -gt {tries} ]; then\n        \
                     echo 'the test: no `{text}` on the screen of {pane}' >&2\n        exit 1\n      fi\n      \
                     /bin/sleep 0.05\n    done"
                ),
            );
        }

        /// The number of Enter presses in the pane `pane` after the fixed point of
        /// [`Sandbox::tmux_after`].
        pub fn enters(&self, pane: &PaneId) -> usize {
            let enter = format!("send-keys -t {} Enter", pane.0);
            let calls = self.calls("tmux");
            calls.iter().filter(|call| call.ends_with(&enter)).count()
        }

        /// Wait until loopness read the screen of `pane` `count` times after the fixed point of
        /// [`Sandbox::tmux_after`], or until it pressed Enter there.
        pub fn wait_for_looks(&self, pane: &PaneId, count: usize) {
            let look = format!("capture-pane -e -p -t {}", pane.0);
            let looks = || {
                let calls = self.calls("tmux");
                calls.iter().filter(|call| call.ends_with(&look)).count()
            };
            let start = Instant::now();
            while looks() < count && self.enters(pane) == 0 {
                assert!(start.elapsed() < super::WAIT, "no look at {}", pane.0);
                thread::sleep(Duration::from_millis(50));
            }
        }

        /// Put a `tmux` into `bin/` that runs the real tmux. The answer of the first call whose
        /// arguments match the shell pattern `glob` comes only after [`Sandbox::tmux_goes_on`]: the
        /// caller stops between 2 calls until then. The wait ends when the sandbox is gone: a test that
        /// fails leaves no process.
        pub fn tmux_holds(&self, glob: &str) {
            let real = program::find("tmux").expect("the tests need tmux on the PATH");
            let (held, go) = (self.path("tmux-held"), self.path("tmux-go"));
            let _ = fs::remove_file(&held);
            let _ = fs::remove_file(&go);
            self.fake(
                "tmux",
                &format!(
                    "case \"$*\" in\n{glob})\n  if [ ! -e '{held}' ]; then\n    \
                     answer=$('{real}' \"$@\")\n    code=$?\n    : > '{held}'\n    \
                     while [ ! -e '{go}' ]; do [ -d '{folder}' ] || exit 1; /bin/sleep 0.05; done\n    \
                     printf '%s\\n' \"$answer\"\n    exit $code\n  fi ;;\nesac\nexec '{real}' \"$@\"",
                    held = held.display(),
                    go = go.display(),
                    folder = self.path("").display(),
                    real = real.display(),
                ),
            );
        }

        /// True when a call of the `tmux` of [`Sandbox::tmux_holds`] has its answer and waits.
        pub fn tmux_is_held(&self) -> bool {
            self.path("tmux-held").exists()
        }

        /// The call of [`Sandbox::tmux_holds`] continues.
        pub fn tmux_goes_on(&self) {
            write(&self.path("tmux-go"), "");
        }

        /// Put the real program `name` into `bin/`, in place of a fake.
        pub fn link(&self, name: &str) {
            let new = self.path(&format!("bin/.{name}.new"));
            let _ = fs::remove_file(&new);
            let real =
                program::find(name).unwrap_or_else(|| panic!("the tests need {name} on the PATH"));
            symlink(real, &new).expect("link the program");
            self.replace(&new, name);
        }

        /// A project `name` in `work/<name>` with the Architect on Claude Code and the services
        /// `services`, each with its folder. The fake Claude Code of the tests takes the place of
        /// Claude Code, and the project is in the registry.
        pub fn project(&self, name: &str, services: &[&str]) {
            let mut config = format!(
                "schema = 1\n\n[project]\nname = \"{name}\"\n\n[git]\nflow = \"trunk\"\nrelease = \"main\"\n\n\
                 [agents]\ncli = \"claude\"\n"
            );
            for service in services {
                config.push_str(&format!(
                    "\n[[services]]\nname = \"{service}\"\npath = \"{service}\"\nexec = \"host\"\n"
                ));
                fs::create_dir_all(self.path(&format!("work/{name}/{service}")))
                    .expect("make the service folder");
            }
            write(
                &self.path(&format!("work/{name}/.loopness/loopness.toml")),
                &config,
            );
            for folder in ["the-architect", "codereview"] {
                fs::create_dir_all(self.path(&format!("work/{name}/.loopness/{folder}")))
                    .expect("make the folder");
            }
            let fake = format!(
                "{}/tests/fixtures/fake-claude.sh",
                env!("CARGO_MANIFEST_DIR")
            );
            write(
                &self.path("home/.config/loopness/clis.toml"),
                &format!("[[clis]]\nkey = \"claude\"\nprogram = \"{fake}\"\n"),
            );
            let registry = self.path("home/.config/loopness/projects.toml");
            let mut text = fs::read_to_string(&registry).unwrap_or_default();
            text.push_str(&format!(
                "\n[[projects]]\nname = \"{name}\"\nroot = \"{}\"\n",
                self.real(&format!("work/{name}")).display()
            ));
            write(&registry, &text);
            self.link("tmux");
            // The program in a popup sets its terminal with stty. The fake AI agent CLI also uses
            // stty and tr.
            for program in ["stty", "tr"] {
                self.link(program);
            }
        }

        /// The CLI `key` of the catalog runs the program `program` of the tests. Its other values stay
        /// the values of the catalog, for example the marks of its screen.
        pub fn cli_program(&self, key: &str, program: &Path) {
            let path = self.path("home/.config/loopness/clis.toml");
            let entry = format!(
                "\n[[clis]]\nkey = \"{key}\"\nprogram = \"{}\"\n",
                program.display()
            );
            write(&path, &(super::read(&path) + &entry));
        }

        /// The service `service` of the project `shop` uses the CLI `key`, and the fake Claude Code
        /// of the tests takes the place of that CLI.
        pub fn service_cli(&self, service: &str, key: &str) {
            let fake = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
            self.cli_program(key, &fake);
            let path = self.path("work/shop/.loopness/loopness.toml");
            let old = format!("path = \"{service}\"\n");
            let text = super::read(&path).replace(&old, &format!("{old}cli = \"{key}\"\n"));
            write(&path, &text);
        }

        /// Run loopness with `args` in `folder`, on the private tmux server `server`.
        pub fn session(&self, server: &TmuxServer, folder: &str, args: &[&str]) -> Output {
            self.session_as(server, folder, "", args)
        }

        /// Run loopness as the agent `agent` (`LOOPNESS_AGENT`, as in its pane), with `args` in
        /// `folder`, on the private tmux server `server`. An empty agent is a person.
        pub fn session_as(
            &self,
            server: &TmuxServer,
            folder: &str,
            agent: &str,
            args: &[&str],
        ) -> Output {
            self.session_with(server, folder, ("LOOPNESS_AGENT", agent), args)
        }

        /// Run loopness as a program of Loopness (`docs/scenarios/access.md`), with `args` in
        /// `folder`, on the private tmux server `server`.
        pub fn session_program(&self, server: &TmuxServer, folder: &str, args: &[&str]) -> Output {
            self.session_with(server, folder, PROGRAM, args)
        }

        fn session_with(
            &self,
            server: &TmuxServer,
            folder: &str,
            (name, value): (&str, &str),
            args: &[&str],
        ) -> Output {
            process::output(
                self.command(env!("CARGO_BIN_EXE_loopness"))
                    .env(name, value)
                    .current_dir(self.path(folder))
                    .env("LOOPNESS_TMUX_SOCKET", &server.name)
                    .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
                    .args(args)
                    .stdin(Stdio::null()),
            )
            .expect("run loopness")
        }

        /// Start `loopness gate ARGS` in `folder` with the variables `env`, and do not wait for its end.
        /// A check that does not end stops after 2 minutes: then the test fails and does not hang.
        pub fn start_gate(&self, folder: &str, env: &[(&str, &str)], args: &[&str]) -> Gate {
            let mut command = self.command(env!("CARGO_BIN_EXE_loopness"));
            command
                .current_dir(self.path(folder))
                .env("LOOPNESS_AGENT", "a-gate-of-a-test")
                .env("LOOPNESS_GATE_TIMEOUT", "120")
                .envs(env.iter().copied())
                .arg("gate")
                .args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            let mut child = process::start(&mut command).expect("start the gate");
            let errors = BufReader::new(child.stderr.take().expect("the error output"));
            Gate { child, errors }
        }

        /// Add the text `extra` to the config of the project `name`.
        pub fn add_config(&self, name: &str, extra: &str) {
            let path = self.path(&format!("work/{name}/.loopness/loopness.toml"));
            write(&path, &format!("{}\n{extra}", super::read(&path)));
        }

        /// The number of starts of [`UNTIL_GO`] in the project `name`.
        pub fn starts(&self, name: &str) -> usize {
            fs::read_to_string(self.path(&format!("work/{name}/starts")))
                .map_or(0, |text| text.lines().count())
        }

        /// Make the project `blog` with the service `db`: a git repository with a changed file, and
        /// the tests command [`UNTIL_GO`]. `extra` is the end of its config.
        pub fn blog(&self, extra: &str) {
            self.project("blog", &["db"]);
            self.link("sleep");
            let file = self.path("work/blog/db/a.txt");
            self.repository("work/blog/db");
            write(&file, "1\n");
            self.git("work/blog/db", &["add", "-A"]);
            self.git("work/blog/db", &["commit", "--quiet", "-m", "first"]);
            write(&file, "one\n");
            let set = ["service", "set", "db", "--tests", UNTIL_GO];
            let output = self.loopness("work/blog", &set);
            assert!(output.status.success(), "{output:?}");
            self.add_config("blog", extra);
        }

        /// Make `folder` a new git repository.
        pub fn repository(&self, folder: &str) {
            fs::create_dir_all(self.path(folder)).expect("make the folder");
            self.git(folder, &["init", "--quiet"]);
        }

        /// Remove the program `name` from `bin/`.
        pub fn remove(&self, name: &str) {
            fs::remove_file(self.path(&format!("bin/{name}"))).expect("remove the program");
        }

        pub fn git_config(&self, text: &str) {
            write(&self.path("gitconfig"), text);
        }

        /// A command with only the environment of the sandbox.
        pub fn command(&self, program: impl AsRef<std::ffi::OsStr>) -> Command {
            let mut command = Command::new(program);
            command
                .env_clear()
                .env("PATH", self.path("bin"))
                .env("HOME", self.path("home"))
                .env("GIT_CONFIG_GLOBAL", self.path("gitconfig"))
                .env("GIT_CONFIG_NOSYSTEM", "1")
                // No test goes to GitHub: SC169 turns the version check on with a local repository.
                .env("LOOPNESS_VERSION_CHECK", "0")
                // Only the tests of the model command turn the model check on.
                .env("LOOPNESS_MODEL_CHECK", "0");
            if let Some(profile) = env::var_os("LLVM_PROFILE_FILE") {
                command.env("LLVM_PROFILE_FILE", profile);
            }
            command
        }

        /// Run git in `folder` of the sandbox.
        pub fn git(&self, folder: &str, args: &[&str]) {
            let status = process::status(
                self.command(self.path("bin/git"))
                    .current_dir(self.path(folder))
                    .args(args),
            )
            .expect("run git");
            assert!(status.success(), "git {args:?} failed");
        }

        /// Run `loopness doctor` in `folder` of the sandbox. The result is the output and the exit code.
        pub fn doctor(&self, folder: &str) -> (String, i32) {
            let output = process::output(
                self.command(env!("CARGO_BIN_EXE_loopness"))
                    .current_dir(self.path(folder))
                    .arg("doctor"),
            )
            .expect("run loopness doctor");
            let text = String::from_utf8_lossy(&output.stdout).into_owned();
            (
                text,
                output.status.code().expect("loopness has an exit code"),
            )
        }
    }
}
