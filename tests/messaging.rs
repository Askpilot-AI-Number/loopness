//! The scenarios of `docs/scenarios/messaging.md` with tmux (SC140 is in `tests/dialog.rs`).
#![cfg(unix)]

mod common;

use common::{Sandbox, Terminal, TmuxServer, read, wait_for, write};
use loopness::mux::{Mux, PaneId};
use std::process::Output;
use std::thread::sleep;
use std::time::{Duration, Instant};

/// The exit code and the error output of a run.
fn code(output: &Output) -> (i32, String) {
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn success(output: &Output) -> String {
    assert!(
        output.status.success(),
        "exit {:?}\n{}\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// The project `shop` with the services, and its session in a window of 200 x 50. Each file of
/// `files` goes into the folder of its agent before its pane opens, for example `api/.fake-stuck`.
fn session(services: &[&str], files: &[&str]) -> (Sandbox, TmuxServer) {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", services);
    write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
    for file in files {
        write(&sandbox.path(&format!("work/shop/{file}")), "");
    }
    let server = TmuxServer::new();
    success(&sandbox.session(&server, "work/shop", &["--no-attach"]));
    server.raw(&[
        "resize-window",
        "-t",
        "=shop:agents",
        "-x",
        "200",
        "-y",
        "50",
    ]);
    (sandbox, server)
}

/// Open the panes of the agents, and wait until each fake CLI runs.
fn open(sandbox: &Sandbox, server: &TmuxServer, agents: &[&str]) {
    let mut args = vec!["pane", "open"];
    args.extend(agents);
    success(&sandbox.session_as(server, "work/shop", "architect", &args));
    for agent in agents {
        wait_for(
            &server.tmux,
            &pane(server, agent),
            &format!("agent={agent}"),
        );
    }
}

/// Run loopness as the Architect.
fn architect(sandbox: &Sandbox, server: &TmuxServer, args: &[&str]) -> Output {
    sandbox.session_as(server, "work/shop", "architect", args)
}

fn pane(server: &TmuxServer, agent: &str) -> PaneId {
    let panes = server.tmux.panes("shop", &["@loopness-agent"]).unwrap();
    panes
        .into_iter()
        .find(|pane| pane.options[0] == agent)
        .unwrap_or_else(|| panic!("no pane of {agent}"))
        .id
}

/// The bytes that the fake CLI of `agent` got.
fn input(sandbox: &Sandbox, agent: &str) -> String {
    std::fs::read_to_string(sandbox.path(&format!("work/shop/{agent}/.fake-input")))
        .unwrap_or_default()
}

fn log_lines(sandbox: &Sandbox) -> Vec<String> {
    read(&sandbox.path("work/shop/.loopness/state/loop.log"))
        .lines()
        .map(|line| {
            line.split_once('\t')
                .expect("a time and a text")
                .1
                .to_string()
        })
        .collect()
}

const START: &str = "\x1b[200~";
const END: &str = "\x1b[201~";

#[test]
fn sc129_send_a_message() {
    let (sandbox, server) = session(&["api"], &[]);
    open(&sandbox, &server, &["api"]);

    let output = architect(&sandbox, &server, &["send", "api", "Hello", "api"]);

    assert_eq!(code(&output).0, 0, "{}", code(&output).1);
    wait_for(&server.tmux, &pane(&server, "api"), "got: Hello api");
    assert!(log_lines(&sandbox).contains(&"architect → api: Hello api".to_string()));
}

#[test]
fn sc130_a_long_message_with_newlines() {
    let (sandbox, server) = session(&["api"], &[]);
    open(&sandbox, &server, &["api"]);
    let text: Vec<String> = (1..=40)
        .map(|line| format!("Line {line}: {}", "x".repeat(66)))
        .collect();
    let text = text.join("\n");
    assert!(text.len() >= 3000);

    success(&architect(&sandbox, &server, &["send", "api", &text]));

    let expected = format!("{START}{}{END}\r", text.replace('\n', "\r"));
    assert_eq!(input(&sandbox, "api"), expected);

    // An escape character of the text does not reach the CLI, so the text makes no end marker.
    let (sandbox, server) = session(&["api"], &[]);
    open(&sandbox, &server, &["api"]);
    success(&architect(
        &sandbox,
        &server,
        &["send", "api", "safe\x1b[20\x1b[201~1~\nsecond"],
    ));
    assert_eq!(
        input(&sandbox, "api"),
        format!("{START}safe[20[201~1~\rsecond{END}\r")
    );
}

#[test]
fn sc131_the_text_stays_in_the_input_line() {
    let (sandbox, server) = session(&["api"], &["api/.fake-stuck"]);
    open(&sandbox, &server, &["api"]);

    let output = architect(&sandbox, &server, &["send", "api", "stuck"]);

    assert_eq!(code(&output).0, 3, "{}", code(&output).1);
    let got = input(&sandbox, "api");
    assert_eq!(got.split(END).nth(1), Some("\r\r\r"), "{got:?}");
    // The text is still in the input line: a second send types nothing.
    let output = architect(&sandbox, &server, &["send", "api", "stuck"]);
    assert_eq!(code(&output).0, 4, "{}", code(&output).1);
    assert_eq!(input(&sandbox, "api"), got);

    // A CLI with no second_enter gets 1 Enter.
    let (sandbox, server) = session(&["api"], &["api/.fake-stuck"]);
    let catalog = sandbox.path("home/.config/loopness/clis.toml");
    write(
        &catalog,
        &format!("{}second_enter = false\n", read(&catalog)),
    );
    open(&sandbox, &server, &["api"]);
    let output = architect(&sandbox, &server, &["send", "api", "stuck"]);
    assert_eq!(code(&output).0, 3, "{}", code(&output).1);
    assert_eq!(input(&sandbox, "api").split(END).nth(1), Some("\r"));
}

#[test]
fn sc132_the_pane_waits_for_a_person() {
    let (sandbox, server) = session(&["api", "web"], &["api/.fake-dialog", "web/.fake-quiet"]);
    success(&sandbox.session_as(
        &server,
        "work/shop",
        "architect",
        &["pane", "open", "api", "web"],
    ));
    wait_for(&server.tmux, &pane(&server, "api"), "enter to confirm");
    wait_for(&server.tmux, &pane(&server, "web"), "agent=web");

    let output = architect(&sandbox, &server, &["send", "api", "secret"]);
    assert_eq!(code(&output), (4, code(&output).1));
    sleep(Duration::from_millis(500));
    assert!(
        !server
            .tmux
            .capture(&pane(&server, "api"))
            .unwrap()
            .contains("secret")
    );

    // The waiting mark with no input line on the screen.
    let web = pane(&server, "web");
    server
        .tmux
        .set_pane_option(&web, "@loopness-waiting", "1")
        .unwrap();
    let output = architect(&sandbox, &server, &["send", "web", "secret"]);
    assert_eq!(code(&output).0, 4, "{}", code(&output).1);
    assert_eq!(input(&sandbox, "web"), "");

    // A draft of a person in the input line.
    let (sandbox, server) = session(&["api"], &[]);
    open(&sandbox, &server, &["api"]);
    let api = pane(&server, "api");
    server.raw(&["send-keys", "-t", &api.0, "-l", "half written"]);
    wait_for(&server.tmux, &api, "❯ half written");
    let output = architect(&sandbox, &server, &["send", "api", "hello"]);
    assert_eq!(code(&output).0, 4, "{}", code(&output).1);
    assert_eq!(input(&sandbox, "api"), "half written");

    // The waiting mark with the input line on the screen is old.
    let (sandbox, server) = session(&["api"], &[]);
    open(&sandbox, &server, &["api"]);
    server
        .tmux
        .set_pane_option(&pane(&server, "api"), "@loopness-waiting", "1")
        .unwrap();
    success(&architect(&sandbox, &server, &["send", "api", "go"]));
    wait_for(&server.tmux, &pane(&server, "api"), "got: go");
}

#[test]
fn sc133_a_dispatch_to_a_service_with_uncommitted_files() {
    let (sandbox, server) = session(&["api"], &[]);
    sandbox.git("work/shop/api", &["init", "-q"]);
    write(&sandbox.path("work/shop/api/new.txt"), "a change\n");
    open(&sandbox, &server, &["api"]);

    let output = architect(&sandbox, &server, &["send", "api", "/teamwork", "task-1"]);

    let (exit, error) = code(&output);
    assert_eq!(exit, 5, "{error}");
    assert!(error.contains("1 uncommitted files"), "{error}");
    assert_eq!(input(&sandbox, "api"), "");
    // The log keeps the note of a long message.
    let long = format!("/teamwork {}", "word ".repeat(80));
    assert_eq!(
        code(&architect(&sandbox, &server, &["send", "api", &long])).0,
        5
    );
    let last = log_lines(&sandbox).last().cloned().unwrap_or_default();
    assert!(last.ends_with("(NOT sent: 1 uncommitted files)"), "{last}");
    success(&architect(
        &sandbox,
        &server,
        &["send", "--allow-dirty", "api", "/teamwork task-1"],
    ));
    wait_for(&server.tmux, &pane(&server, "api"), "got: /teamwork task-1");
    success(&architect(&sandbox, &server, &["send", "api", "hello"]));
    wait_for(&server.tmux, &pane(&server, "api"), "got: hello");

    // A service counts only the files of its folder: a nested service repository with a change is
    // not a change of the root service.
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api"]);
    let config = sandbox.path("work/shop/.loopness/loopness.toml");
    let text = read(&config).replace(
        "[[services]]\nname = \"api\"",
        "[[services]]\nname = \"app\"\npath = \".\"\nexec = \"host\"\n\n[[services]]\nname = \"api\"",
    );
    write(&config, &text);
    write(&sandbox.path("work/shop/.loopness/.gitignore"), "state/\n");
    write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
    sandbox.git("work/shop", &["init", "-q"]);
    sandbox.git("work/shop", &["add", ".loopness"]);
    sandbox.git(
        "work/shop",
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "-q",
            "-m",
            "start",
        ],
    );
    sandbox.git("work/shop/api", &["init", "-q"]);
    write(&sandbox.path("work/shop/api/new.txt"), "a change\n");
    let server = TmuxServer::new();
    success(&sandbox.session(&server, "work/shop", &["--no-attach"]));
    success(&sandbox.session_as(&server, "work/shop", "architect", &["pane", "open", "app"]));
    wait_for(&server.tmux, &pane(&server, "app"), "agent=app");
    let output = architect(&sandbox, &server, &["send", "app", "/teamwork task-2"]);
    assert_eq!(code(&output).0, 0, "{}", code(&output).1);
}

#[test]
fn sc134_no_cli_and_no_pane() {
    let (sandbox, server) = session(&["api", "web"], &[]);
    open(&sandbox, &server, &["api"]);
    let api = pane(&server, "api");
    server.raw(&["send-keys", "-t", &api.0, "C-d"]);
    let start = Instant::now();
    while server.raw(&["display-message", "-p", "-t", &api.0, "#{pane_dead}"]) != "1" {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "the fake CLI did not end"
        );
        sleep(Duration::from_millis(50));
    }
    let before = input(&sandbox, "api");

    let output = architect(&sandbox, &server, &["send", "api", "hello"]);

    assert_eq!(code(&output).0, 6, "{}", code(&output).1);
    assert_eq!(input(&sandbox, "api"), before);
    let (exit, error) = code(&architect(&sandbox, &server, &["send", "web", "hello"]));
    assert_eq!(exit, 2);
    assert!(error.contains("`web` has no pane"), "{error}");
}

#[test]
fn sc135_the_skill_call_of_the_recipient() {
    let (sandbox, server) = session(&["api"], &["api/.claude/skills/teamwork/SKILL.md"]);
    let catalog = sandbox.path("home/.config/loopness/clis.toml");
    write(
        &catalog,
        &format!("{}skill_call = \"$<skill>\"\n", read(&catalog)),
    );
    open(&sandbox, &server, &["api"]);

    success(&architect(
        &sandbox,
        &server,
        &["send", "--allow-dirty", "api", "/teamwork task-1"],
    ));
    wait_for(&server.tmux, &pane(&server, "api"), "got: $teamwork task-1");

    success(&architect(&sandbox, &server, &["send", "api", "/other x"]));
    wait_for(&server.tmux, &pane(&server, "api"), "got: /other x");
}

#[test]
fn sc136_broadcast() {
    let (sandbox, server) = session(&["api", "web"], &["web/.fake-dialog"]);
    success(&sandbox.session_as(
        &server,
        "work/shop",
        "architect",
        &["pane", "open", "api", "web"],
    ));
    wait_for(&server.tmux, &pane(&server, "api"), "agent=api");
    wait_for(&server.tmux, &pane(&server, "web"), "enter to confirm");

    let output = architect(&sandbox, &server, &["broadcast", "Stop", "now"]);

    let (exit, error) = code(&output);
    assert_eq!(exit, 4, "{error}");
    assert!(error.contains("web"), "{error}");
    wait_for(&server.tmux, &pane(&server, "api"), "got: Stop now");
    assert!(
        log_lines(&sandbox).contains(&"architect → all: Stop now (NOT sent to web)".to_string()),
        "{:?}",
        log_lines(&sandbox)
    );
    for agent in ["architect", "web"] {
        let screen = server.tmux.capture(&pane(&server, agent)).unwrap();
        assert!(!screen.contains("Stop now"), "{agent}: {screen}");
    }
}

#[test]
fn sc137_capture_and_focus() {
    let (sandbox, server) = session(&["api"], &[]);
    open(&sandbox, &server, &["api"]);
    success(&architect(
        &sandbox,
        &server,
        &["send", "api", "/lines 300"],
    ));
    wait_for(&server.tmux, &pane(&server, "api"), "got: /lines 300");
    let before = input(&sandbox, "api");

    let text =
        success(&sandbox.session_as(&server, "work/shop", "architect", &["capture", "api", "50"]));

    assert!(text.lines().count() <= 50, "{text}");
    assert!(text.contains("row 300"), "{text}");
    assert!(!text.contains("row 200\n"), "{text}");
    assert_eq!(input(&sandbox, "api"), before);

    let active = |agent: &str| {
        server.raw(&[
            "display-message",
            "-p",
            "-t",
            &pane(&server, agent).0,
            "#{pane_active}",
        ]) == "1"
    };
    success(&sandbox.session_as(&server, "work/shop", "architect", &["focus", "architect"]));
    assert!(active("architect"));
    success(&sandbox.session_as(&server, "work/shop", "architect", &["focus", "api"]));
    assert!(active("api") && !active("architect"));
}

#[test]
fn sc138_the_loop_log() {
    let (sandbox, server) = session(&["api"], &[]);
    open(&sandbox, &server, &["api"]);
    success(&sandbox.session_as(&server, "work/shop", "architect", &["send", "api", "hello"]));
    success(&sandbox.session_as(
        &server,
        "work/shop",
        "architect",
        &["log", "plan", "started"],
    ));
    // A program of Loopness with no agent name.
    success(&sandbox.session_program(&server, "work/shop", &["log", "a", "note"]));
    success(&sandbox.session_as(&server, "work/shop", "architect", &["pane", "close", "api"]));
    success(&sandbox.session(&server, "work/shop", &["--stop"]));

    assert_eq!(
        log_lines(&sandbox),
        [
            "the session shop started",
            "api: the pane opened",
            "architect → api: hello",
            "architect: plan started",
            "a person: a note",
            "api: the pane closed",
            "the session shop stopped",
        ]
    );
    let text = success(&sandbox.loopness("work/shop", &["log"]));
    let first = text.lines().next().unwrap_or_default();
    // 2026-12-11 23:15:03  the session shop started
    let bytes = first.as_bytes();
    assert!(
        first.len() > 21
            && bytes[4] == b'-'
            && bytes[10] == b' '
            && bytes[13] == b':'
            && first[19..].starts_with("  the session"),
        "{text}"
    );
}

#[test]
fn sc144_2_senders_at_the_same_time() {
    let (sandbox, server) = session(&["api", "web", "worker"], &[]);
    open(&sandbox, &server, &["api"]);

    std::thread::scope(|scope| {
        let first = scope.spawn(|| {
            sandbox.session_as(&server, "work/shop", "web", &["send", "api", "web is done"])
        });
        sleep(Duration::from_millis(100));
        let second = scope.spawn(|| {
            sandbox.session_as(
                &server,
                "work/shop",
                "worker",
                &["send", "api", "worker is done"],
            )
        });
        for output in [first.join().unwrap(), second.join().unwrap()] {
            assert_eq!(code(&output).0, 0, "{}", code(&output).1);
        }
    });

    // Each message is complete, with its own Enter. The 2 senders can come in each order.
    let web = format!("{START}web is done{END}\r");
    let worker = format!("{START}worker is done{END}\r");
    let got = input(&sandbox, "api");
    assert!(
        got == format!("{web}{worker}") || got == format!("{worker}{web}"),
        "{got:?}"
    );
}

/// It stops the tmux server at the end of its block. A command that waits for a popup of the server
/// then ends.
struct StopServer<'a>(&'a TmuxServer);

impl Drop for StopServer<'_> {
    fn drop(&mut self) {
        let _ = self.0.tmux.kill_server();
    }
}

#[test]
fn sc139_the_popup_of_the_loop_log() {
    let (sandbox, server) = session(&["api"], &[]);
    let terminal = Terminal::attach(&server, "shop", 200, 50);

    std::thread::scope(|scope| {
        // The scope waits for the thread of the popup, also after a failed check.
        let _stop = StopServer(&server);
        let popup = scope.spawn(|| sandbox.session(&server, "work/shop", &["log", "--popup"]));
        terminal.wait_for("LOOP LOG");
        terminal.wait_for("the session shop started");
        success(&sandbox.session_as(
            &server,
            "work/shop",
            "architect",
            &["log", "a", "new", "line"],
        ));
        terminal.wait_for("architect: a new line");
        terminal.keys(&["Escape"]);
        sleep(Duration::from_millis(500));
        assert!(
            terminal.screen().contains("LOOP LOG"),
            "{}",
            terminal.screen()
        );
        terminal.keys(&["Enter"]);
        terminal.wait_gone("LOOP LOG");
        success(&popup.join().expect("the popup command"));
    });
}

#[test]
fn sc278_a_sandbox_blocks_the_tmux_server() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api"]);
    sandbox.fake(
        "tmux",
        "case \"$*\" in\n\
         *-V*) printf 'tmux 3.7c\\n' ;;\n\
         *) printf 'error connecting to /tmp/tmux-1/loopness (Operation not permitted)\\n' >&2; exit 1 ;;\n\
         esac",
    );

    let output = sandbox.loopness_as("work/shop", "architect", &["send", "architect", "hi"]);

    let (exit, error) = code(&output);
    assert_eq!(exit, 2, "{error}");
    assert!(
        error.contains("error connecting to /tmp/tmux-1/loopness (Operation not permitted)"),
        "{error}"
    );
    assert!(error.contains("sandbox"), "{error}");
    assert!(!error.contains("does not run"), "{error}");
}

#[test]
fn sc289_send_to_a_pane_with_a_suggestion() {
    let (sandbox, server) = session(&["api"], &["api/.fake-suggestion"]);
    open(&sandbox, &server, &["api"]);

    let output = architect(&sandbox, &server, &["send", "api", "hi"]);

    assert_eq!(code(&output).0, 0, "{}", code(&output).1);
    assert_eq!(input(&sandbox, "api"), format!("{START}hi{END}\r"));
}

#[test]
fn sc606_send_to_a_cli_with_queued_messages() {
    let (sandbox, server) = session(&["api"], &["api/.fake-queue"]);
    open(&sandbox, &server, &["api"]);

    for text in ["one", "two"] {
        let (exit, error) = code(&architect(&sandbox, &server, &["send", "api", text]));
        assert_eq!((exit, error.as_str()), (0, ""), "{text}");
        let screen = server.tmux.capture(&pane(&server, "api")).unwrap();
        assert!(screen.contains("Press up to edit queued messages"));
    }

    // Each message came 1 time, with 1 Enter. `broadcast` uses the same check.
    let queued = format!("{START}one{END}\r{START}two{END}\r");
    assert_eq!(input(&sandbox, "api"), queued);
    let output = architect(&sandbox, &server, &["broadcast", "three"]);
    assert_eq!(code(&output).0, 0, "{}", code(&output).1);
    let queued = format!("{queued}{START}three{END}\r");
    assert_eq!(input(&sandbox, "api"), queued);

    // A draft of a person.
    server.raw(&["send-keys", "-t", &pane(&server, "api").0, "-l", "a draft"]);
    wait_for(&server.tmux, &pane(&server, "api"), "❯ a draft");
    let output = architect(&sandbox, &server, &["send", "api", "four"]);
    assert_eq!(code(&output).0, 4, "{}", code(&output).1);
    assert_eq!(input(&sandbox, "api"), format!("{queued}a draft"));
}

#[test]
fn sc356_the_lock_of_a_command() {
    use loopness::statefile::LockFile;
    let folder = tempfile::TempDir::new().unwrap();
    let path = folder.path().join("state/send.lock");
    let take = |path: &std::path::Path| {
        LockFile::take(
            path,
            Duration::from_millis(200),
            Duration::from_secs(60),
            "a different message",
        )
    };

    // A lock that a different command has: the error after the wait.
    let first = take(&path).unwrap();
    let error = format!("{:#}", take(&path).err().unwrap());
    assert_eq!(
        error,
        format!(
            "a different message takes too long: the lock {} stays",
            path.display()
        )
    );
    drop(first);
    assert!(!path.exists());
    // A lock of a command that stopped 2 hours ago goes.
    let old = std::time::SystemTime::now() - Duration::from_secs(7200);
    std::fs::File::create(&path)
        .unwrap()
        .set_modified(old)
        .unwrap();
    let again = take(&path).unwrap();
    drop(again);
    assert!(!path.exists());
    // A folder that takes no write: the error comes at once, and it is not the error of a lock.
    let mode = common::Mode::set(path.parent().unwrap(), 0o555, 0o755);
    let error = format!("{:#}", take(&path).err().unwrap());
    drop(mode);
    assert!(error.starts_with("cannot make "), "{error}");
    // A lock in a folder that loopness cannot make.
    write(&folder.path().join("file"), "");
    let error = format!(
        "{:#}",
        take(&folder.path().join("file/send.lock")).err().unwrap()
    );
    assert!(error.starts_with("cannot make the folder "), "{error}");
}

#[test]
fn sc357_the_edges_of_send_and_broadcast() {
    let (sandbox, server) = session(&["api", "web"], &["api/.fake-slow"]);
    // No agent pane but the Architect: broadcast has no pane to send to.
    let output = architect(&sandbox, &server, &["broadcast", "hi"]);
    let (exit, error) = code(&output);
    assert_eq!(exit, 2, "{error}");
    assert!(error.contains("no agent pane to send to"), "{error}");
    open(&sandbox, &server, &["api", "web"]);

    // A CLI that submits at the second Enter.
    let output = architect(&sandbox, &server, &["send", "api", "one"]);
    let (exit, error) = code(&output);
    assert_eq!(exit, 0, "{error}");
    assert!(error.contains("`api` needed 2 Enter presses."), "{error}");
    wait_for(&server.tmux, &pane(&server, "api"), "got: one");
    // A CLI that submits at the first Enter: no such line.
    let output = architect(&sandbox, &server, &["send", "web", "one"]);
    let (exit, error) = code(&output);
    assert_eq!(exit, 0, "{error}");
    assert!(!error.contains("needed 1 Enter"), "{error}");
    // A broadcast whose text stays in the input line of `api`.
    write(&sandbox.path("work/shop/api/.fake-stuck"), "");
    let output = architect(&sandbox, &server, &["broadcast", "two"]);
    let (exit, error) = code(&output);
    assert_eq!(exit, 3, "{error}");
    assert!(
        error.contains("did not submit in api: the text is still in the input line."),
        "{error}"
    );
    wait_for(&server.tmux, &pane(&server, "web"), "got: two");
    // A broadcast to `web`, whose screen shows no input line after the submit. `api` has text in
    // its input line, so it gets nothing.
    write(&sandbox.path("work/shop/web/.fake-clear"), "");
    let output = architect(&sandbox, &server, &["broadcast", "three"]);
    let (exit, error) = code(&output);
    assert_eq!(exit, 4, "{error}");
    assert!(
        error.contains("no input line of the CLI to check it: web"),
        "{error}"
    );
    assert!(error.contains("nothing typed in api"), "{error}");

    // A pane whose CLI the catalog does not have.
    let api = pane(&server, "api");
    server
        .tmux
        .set_pane_option(&api, "@loopness-cli", "nothing")
        .unwrap();
    let output = architect(&sandbox, &server, &["send", "api", "four"]);
    let (exit, error) = code(&output);
    assert_ne!(exit, 0);
    assert!(
        error.contains(&format!(
            "the pane {} has the CLI `nothing`, which the catalog does not have",
            api.0
        )),
        "{error}"
    );

    // A pane of an agent that the project does not have gets the text as it is. The prompt count
    // that the hook of the CLI writes tells the submit, also when the text stays on the screen.
    let (sandbox, server) = session(&["api"], &["api/.fake-stuck"]);
    open(&sandbox, &server, &["api"]);
    let api = pane(&server, "api");
    server
        .tmux
        .set_pane_option(&api, "@loopness-agent", "ghost")
        .unwrap();
    sandbox.tmux_before(
        "*send-keys*Enter*",
        &format!("set-option -p -t {} @loopness-prompts 1", api.0),
    );
    let output = architect(&sandbox, &server, &["broadcast", "five"]);
    let (exit, error) = code(&output);
    assert_eq!(exit, 0, "{error}");
    assert!(input(&sandbox, "api").contains("five"));
    // The text stays in the input line: a broadcast has no pane to type in.
    let output = architect(&sandbox, &server, &["broadcast", "six"]);
    let (exit, error) = code(&output);
    assert_eq!(exit, 4, "{error}");
    assert!(error.contains("nothing typed in ghost"), "{error}");
    assert!(!input(&sandbox, "api").contains("six"));
}

#[test]
fn sc358_the_edges_of_the_loop_log() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api"]);
    let log = sandbox.path("work/shop/.loopness/state/loop.log");

    // No log yet: nothing to show.
    assert_eq!(success(&sandbox.loopness("work/shop", &["log"])), "");
    // A log that loopness cannot open: the line goes, and the command works.
    std::fs::create_dir_all(&log).unwrap();
    success(&sandbox.loopness_as("work/shop", "architect", &["log", "plan"]));
    assert!(log.is_dir());
    std::fs::remove_dir(&log).unwrap();
    // The offset of `date`, and a `date` that gives no offset: the time stays in UTC.
    write(&log, "2026-12-11T22:15:03Z\ta person: plan\n");
    sandbox.fake("date", "printf '+0100\\n'");
    assert_eq!(
        success(&sandbox.loopness("work/shop", &["log"])),
        "2026-12-11 23:15:03  a person: plan\n"
    );
    sandbox.fake("date", "printf 'UTC\\n'");
    assert_eq!(
        success(&sandbox.loopness("work/shop", &["log"])),
        "2026-12-11 22:15:03  a person: plan\n"
    );

    // The popup of the log: a session that does not run, and a session with no terminal.
    let server = TmuxServer::new();
    let output = sandbox.session(&server, "work/shop", &["log", "--popup"]);
    let (exit, error) = code(&output);
    assert_ne!(exit, 0);
    assert!(
        error.contains("the session shop does not run. `loopness` starts it."),
        "{error}"
    );
    success(&sandbox.session(&server, "work/shop", &["--no-attach"]));
    let output = sandbox.session(&server, "work/shop", &["log", "--popup"]);
    let (exit, error) = code(&output);
    assert_ne!(exit, 0);
    assert!(
        error.contains("no terminal shows the session shop. `loopness` in the project shows it."),
        "{error}"
    );
}

#[test]
fn sc576_a_dispatch_in_the_form_of_each_cli() {
    let (sandbox, server) = session(&["api"], &[]);
    let api = "work/shop/api";
    sandbox.git(api, &["init", "-q"]);
    write(&sandbox.path(&format!("{api}/.gitignore")), ".fake-*\n");
    let skill = format!("{api}/.claude/skills/teamwork/SKILL.md");
    write(&sandbox.path(&skill), "a skill\n");
    sandbox.git(api, &["add", "-A"]);
    sandbox.git(api, &["commit", "-q", "-m", "start"]);
    for file in ["a.txt", "b.txt", "c.txt"] {
        write(&sandbox.path(&format!("{api}/{file}")), "a change\n");
    }
    open(&sandbox, &server, &["api"]);
    let catalog = sandbox.path("home/.config/loopness/clis.toml");
    let claude = read(&catalog);
    let form = |form: &str| write(&catalog, &format!("{claude}skill_call = \"{form}\"\n"));
    let refused = |text: &str| {
        let output = architect(&sandbox, &server, &["send", "api", text]);
        let (exit, error) = code(&output);
        assert_eq!(exit, 5, "{text}: {error}");
        assert!(error.contains("3 uncommitted files"), "{text}: {error}");
        assert_eq!(input(&sandbox, "api"), "", "{text}");
    };

    refused("$teamwork tasks/x/");
    refused("/teamwork tasks/x/");
    refused("  $teamwork tasks/x/");
    refused("$teamwork");
    form(":<skill>");
    refused(":teamwork tasks/x/");

    let mut all = String::new();
    let mut typed = |text: &str, wanted: &str| {
        let args = ["send", "--allow-dirty", "api", text];
        success(&architect(&sandbox, &server, &args));
        all.push_str(&format!("{START}{wanted}{END}\r"));
        assert_eq!(input(&sandbox, "api"), all, "{text}");
    };
    // The catalog of the binary: the pane of `api` runs Claude Code.
    write(&catalog, &claude);
    typed("$teamwork tasks/x/", "/teamwork tasks/x/");
    typed("  $teamwork tasks/x/", "/teamwork tasks/x/");
    typed("$teamwork", "/teamwork");
    typed("  a text", "  a text");
    // The form of Codex.
    form("$<skill>");
    typed("$teamwork tasks/x/", "$teamwork tasks/x/");
    typed("/teamwork tasks/x/", "$teamwork tasks/x/");
}

#[test]
fn sc622_the_sign_in_screen_of_mistral_vibe() {
    let (sandbox, server) = session(&["api"], &[]);
    sandbox.service_cli("api", "vibe");
    let screen = include_str!("fixtures/screens-extra/vibe-sign-in.txt");
    write(&sandbox.path("work/shop/api/.fake-screen"), screen);
    // The recorded screen has 148 columns.
    server.raw(&["resize-window", "-t", "=shop:agents", "-x", "400"]);
    let text = success(&architect(&sandbox, &server, &["pane", "open", "api"]));
    assert!(text.contains("asks a question"), "{text}");
    let api = pane(&server, "api");
    wait_for(&server.tmux, &api, "Enter sign in  Ctrl+C quit");
    let before = server.tmux.capture(&api).unwrap();

    let output = architect(&sandbox, &server, &["send", "api", "secret"]);

    let (exit, error) = code(&output);
    assert_eq!(exit, 4, "{error}");
    assert!(error.contains("a dialog"), "{error}");
    sleep(Duration::from_millis(500));
    assert_eq!(server.tmux.capture(&api).unwrap(), before);
}

/// The dialog of the tests that comes after the text, as Claude Code draws it: in the place of the
/// input line.
const ASK: &str =
    "\x1b[2J\x1b[HDo you want to proceed?\n❯ 1. Yes\n  2. No\nesc to cancel\nDIALOG SHOWN\n";

/// The pane of `agent` shows the dialog `ask` after it gets a text. Loopness goes on after the text
/// only when the dialog is on the screen.
fn asks_after_the_text(sandbox: &Sandbox, server: &TmuxServer, agent: &str, ask: &str) {
    write(&sandbox.path(&format!("work/shop/{agent}/.fake-ask")), ask);
    let pane = pane(server, agent).0;
    let paste = format!("*'send-keys -t {pane} -l '*");
    sandbox.tmux_shows_after(&paste, &pane, "DIALOG SHOWN");
}

#[test]
fn sc645_a_dialog_comes_after_the_text() {
    let (sandbox, server) = session(&["api"], &[]);
    open(&sandbox, &server, &["api"]);
    asks_after_the_text(&sandbox, &server, "api", ASK);

    let output = architect(&sandbox, &server, &["send", "api", "hello"]);

    let (exit, error) = code(&output);
    assert_eq!(input(&sandbox, "api"), format!("{START}hello{END}"));
    assert_eq!(exit, 3, "{error}");
    assert!(
        error.contains("a dialog came after the text, and loopness pressed no Enter in it"),
        "{error}"
    );
    assert!(error.contains("loopness capture api 30"), "{error}");
    assert!(!error.contains("Enter presses"), "{error}");
    let last = log_lines(&sandbox).last().cloned().unwrap_or_default();
    assert_eq!(last, "architect → api: hello (NOT submitted)");
}

#[test]
fn sc646_a_question_that_only_the_hook_tells() {
    // The hook sets the mark after the text, and the screen still shows the input line.
    let (sandbox, server) = session(&["api"], &[]);
    open(&sandbox, &server, &["api"]);
    let api = pane(&server, "api");
    let paste = format!("*'send-keys -t {} -l '*", api.0);
    let hook = format!("tmux set-option -p -t {} @loopness-waiting 1", api.0);
    sandbox.tmux_after(&paste, &hook);

    let output = architect(&sandbox, &server, &["send", "api", "hello"]);

    assert_eq!(sandbox.enters(&api), 0);
    // The fake has the paste when it shows the text.
    wait_for(&server.tmux, &api, "❯ hello");
    assert_eq!(input(&sandbox, "api"), format!("{START}hello{END}"));
    assert_eq!(code(&output).0, 3, "{}", code(&output).1);

    // An old mark with an input line on the screen, then an old mark with no input line after the
    // text.
    let old_mark = || {
        let (sandbox, server) = session(&["api"], &[]);
        open(&sandbox, &server, &["api"]);
        let api = pane(&server, "api");
        let tmux = &server.tmux;
        tmux.set_pane_option(&api, "@loopness-waiting", "1")
            .unwrap();
        (sandbox, server)
    };
    let (sandbox, server) = old_mark();
    success(&architect(&sandbox, &server, &["send", "api", "go"]));
    assert_eq!(input(&sandbox, "api"), format!("{START}go{END}\r"));
    let (sandbox, server) = old_mark();
    let unknown = "\x1b[2J\x1b[HA question with no mark\nDIALOG SHOWN\n";
    asks_after_the_text(&sandbox, &server, "api", unknown);
    let output = architect(&sandbox, &server, &["send", "api", "go"]);
    assert_eq!(code(&output).0, 3, "{}", code(&output).1);
    assert_eq!(input(&sandbox, "api"), format!("{START}go{END}"));
}

#[test]
fn sc647_a_dialog_before_the_second_enter() {
    let (sandbox, server) = session(&["api"], &["api/.fake-slow"]);
    open(&sandbox, &server, &["api"]);
    let ask = "Do you want to proceed?\nDIALOG SHOWN\n";
    write(&sandbox.path("work/shop/api/.fake-ask"), ask);
    let api = pane(&server, "api").0;
    let enter = format!("*'send-keys -t {api} Enter'");
    sandbox.tmux_shows_after(&enter, &api, "DIALOG SHOWN");

    let output = architect(&sandbox, &server, &["send", "api", "hello"]);

    let (exit, error) = code(&output);
    assert_eq!(input(&sandbox, "api"), format!("{START}hello{END}\r"));
    assert_eq!(exit, 3, "{error}");
    assert!(error.contains("a dialog came after the text"), "{error}");
}

/// After an Enter in the pane of `agent`, Loopness goes on only when the fake took the text.
fn submits_before_the_check(sandbox: &Sandbox, server: &TmuxServer, agent: &str) {
    let pane = pane(server, agent).0;
    let enter = format!("*'send-keys -t {pane} Enter'");
    sandbox.tmux_shows_after(&enter, &pane, "got: ");
}

/// The recorded screens of Codex: a dialog in the place of the input line. Its selected option
/// starts with the prompt mark of Codex. Each message quotes the options and the footer.
#[test]
fn sc648_a_message_that_quotes_a_dialog_of_codex() {
    let trust = include_str!("fixtures/screens/codex/trust.txt").trim_end();
    let approval = include_str!("fixtures/screens/codex/approval.txt").trim_end();
    // With a longer reason, the question is not in the last 8 rows.
    let rows = "\n  The reason has\n  more than 1 row\n  in a narrow pane\n  and goes on";
    let long = approval.replace("Environment: local", &format!("Environment: local{rows}"));
    for screen in [trust, long.as_str()] {
        let quote = screen.rsplit_once("› ").unwrap().1;
        for asks in [true, false] {
            let (sandbox, server) = session(&["api"], &["api/.fake-form"]);
            sandbox.service_cli("api", "codex");
            server.raw(&["resize-window", "-t", "=shop:agents", "-x", "400"]);
            open(&sandbox, &server, &["api"]);
            if asks {
                let ask = format!("\x1b[2J\x1b[H{screen}\nDIALOG SHOWN\n");
                asks_after_the_text(&sandbox, &server, "api", &ask);
            } else {
                submits_before_the_check(&sandbox, &server, "api");
            }

            let output = architect(&sandbox, &server, &["send", "api", quote]);

            let (exit, error) = code(&output);
            let (wanted, enter) = if asks { (3, "") } else { (0, "\r") };
            let typed = format!("{START}{}{END}{enter}", quote.replace('\n', "\r"));
            assert_eq!(input(&sandbox, "api"), typed, "{asks}: {error}");
            assert_eq!(exit, wanted, "{asks}: {error}");
        }
    }
}

#[test]
fn sc648_a_blank_first_row_before_the_words_of_a_dialog() {
    for (cli, text) in [
        ("claude", "\nesc to cancel"),
        ("codex", "\n\nHooks need review"),
    ] {
        let (sandbox, server) = session(&["api"], &["api/.fake-form"]);
        if cli == "codex" {
            sandbox.service_cli("api", cli);
        }
        open(&sandbox, &server, &["api"]);
        submits_before_the_check(&sandbox, &server, "api");

        let output = architect(&sandbox, &server, &["send", "api", text]);

        assert_eq!(code(&output).0, 0, "{cli}: {}", code(&output).1);
        let typed = format!("{START}{}{END}\r", text.replace('\n', "\r"));
        assert_eq!(input(&sandbox, "api"), typed, "{cli}");
    }
}

#[test]
fn sc648_a_message_with_the_words_of_a_dialog() {
    let clis = loopness::catalog::clis().unwrap();
    let keys: Vec<&str> = clis.clis.iter().map(|cli| cli.key.as_str()).collect();
    for asks in [false, true] {
        let files: Vec<String> = keys.iter().map(|key| format!("{key}/.fake-form")).collect();
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        let (sandbox, server) = session(&keys, &files);
        for key in keys.iter().filter(|key| **key != "claude") {
            sandbox.service_cli(key, key);
        }
        let close = ["board", "pane", "close"];
        success(&architect(&sandbox, &server, &close));
        server.raw(&["resize-window", "-t", "=shop:agents", "-x", "400"]);
        open(&sandbox, &server, &keys);
        for cli in &clis.clis {
            let key = cli.key.as_str();
            let marks = &cli.screen.dialog_marks;
            // A first line that is longer than the pane, then each mark on its own line.
            let text = format!("{}\n{}", "a long line ".repeat(30), marks.join("\n"));
            if asks {
                let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/screens");
                let ask = read(std::path::Path::new(&format!(
                    "{folder}/{key}/approval.txt"
                )));
                let ask = format!("{}\nDIALOG SHOWN\n", ask.trim_end());
                asks_after_the_text(&sandbox, &server, key, &ask);
            } else {
                submits_before_the_check(&sandbox, &server, key);
            }

            let output = architect(&sandbox, &server, &["send", key, &text]);

            let (exit, error) = code(&output);
            let (wanted, enter) = if asks { (3, "") } else { (0, "\r") };
            let typed = format!("{START}{}{END}{enter}", text.replace('\n', "\r"));
            assert_eq!(input(&sandbox, key), typed, "{key} {asks}: {error}");
            assert_eq!(exit, wanted, "{key} {asks}: {error}");
        }
    }

    // Such a text that the CLI does not take is not delivered.
    let (sandbox, server) = session(&["api"], &["api/.fake-stuck", "api/.fake-form"]);
    open(&sandbox, &server, &["api"]);
    let output = architect(&sandbox, &server, &["send", "api", "Push esc to cancel"]);
    let (exit, error) = code(&output);
    assert_eq!(exit, 3, "{error}");
    assert!(error.contains("after 3 Enter presses"), "{error}");

    // The same for a text that the CLI draws in a different form: with no `.fake-form`, the fake
    // draws each new row as `|`.
    let (sandbox, server) = session(&["api"], &["api/.fake-stuck"]);
    open(&sandbox, &server, &["api"]);
    let output = architect(&sandbox, &server, &["send", "api", "one\ntwo"]);
    wait_for(&server.tmux, &pane(&server, "api"), "❯ one|two");
    let (exit, error) = code(&output);
    assert_eq!(exit, 3, "{error}");
    assert!(error.contains("after 3 Enter presses"), "{error}");
}

#[test]
fn sc649_broadcast_with_a_dialog_after_the_text() {
    let (sandbox, server) = session(&["api", "web"], &[]);
    open(&sandbox, &server, &["api", "web"]);
    asks_after_the_text(&sandbox, &server, "web", ASK);

    let output = architect(&sandbox, &server, &["broadcast", "Stop now"]);

    let (exit, error) = code(&output);
    assert_eq!(input(&sandbox, "web"), format!("{START}Stop now{END}"));
    assert_eq!(input(&sandbox, "api"), format!("{START}Stop now{END}\r"));
    assert_eq!(exit, 3, "{error}");
    assert!(
        error.contains("a dialog came after the text in web"),
        "{error}"
    );
    assert!(!error.contains("did not submit in"), "{error}");
}

/// The screen comes only after an Enter in the first sign-in screen, and nobody may press that
/// Enter. So the fixture is made from the recorded facts (`docs/cli-checks.md`), not from a
/// recorded screen.
#[test]
fn sc652_the_second_sign_in_screen_of_mistral_vibe() {
    let (sandbox, server) = session(&["api"], &[]);
    sandbox.service_cli("api", "vibe");
    let screen = include_str!("fixtures/screens-extra/vibe-sign-in-open.txt");
    write(&sandbox.path("work/shop/api/.fake-screen"), screen);
    // The screen has 148 columns.
    server.raw(&["resize-window", "-t", "=shop:agents", "-x", "400"]);
    success(&architect(&sandbox, &server, &["pane", "open", "api"]));
    let api = pane(&server, "api");
    wait_for(&server.tmux, &api, "Enter open  c copy  Esc cancel");
    let real = loopness::detect::program::find("tmux").unwrap();
    sandbox.recorder("tmux", &format!("exec '{}' \"$@\"", real.display()));

    let output = architect(&sandbox, &server, &["send", "api", "secret"]);

    let (exit, error) = code(&output);
    let calls = sandbox.calls("tmux");
    assert!(calls.iter().any(|call| call.contains("capture-pane")));
    let keys: Vec<&String> = calls.iter().filter(|c| c.contains("send-keys")).collect();
    assert!(keys.is_empty(), "{keys:?}");
    assert_eq!(exit, 4, "{error}");
    assert!(error.contains("a dialog"), "{error}");
}
