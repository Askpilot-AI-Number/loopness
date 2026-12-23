//! The scenarios of `docs/scenarios/access.md`.
#![cfg(unix)]

mod common;

use common::{Sandbox, Terminal, TmuxServer, read, wait_for, write};
use loopness::detect::program::version_at_least;
use loopness::mux::{Mux, PaneId};
use loopness::process;
use std::path::Path;
use std::process::{Output, Stdio};
use std::time::{Duration, Instant};

/// Each agent command, with arguments that are correct.
const AGENT_COMMANDS: [(&str, &[&str]); 33] = [
    ("send", &["api", "hi"]),
    ("broadcast", &["hi"]),
    ("capture", &["api"]),
    ("focus", &["api"]),
    ("reviewer open", &["api"]),
    ("reviewer list", &[]),
    ("reviewer close", &["codereview-api"]),
    ("review start", &["api", "--folder", "r1"]),
    ("review wait-gate", &["r1"]),
    ("review status", &["r1"]),
    ("review stop", &["r1"]),
    ("review index", &[]),
    ("board add", &["api", "Add login"]),
    ("board set", &["B1", "done"]),
    ("board edit", &["B1", "--title", "Add"]),
    ("board rm", &["B1"]),
    ("board clear", &[]),
    ("board list", &[]),
    ("board show", &[]),
    ("board check", &[]),
    ("board pane", &["close"]),
    ("pane open", &["web"]),
    ("pane close", &["api"]),
    ("pane list", &[]),
    ("pane minimize", &["api"]),
    ("pane zoom", &["api"]),
    ("position", &["api", "1", "1"]),
    ("grid save", &[]),
    ("release status", &[]),
    ("gate", &["api"]),
    ("exec", &["ls"]),
    ("pr status", &[]),
    ("pr merge", &["api"]),
];

/// Each program command that has no own scenario, with arguments that are correct.
const PROGRAM_COMMANDS: [(&str, &[&str]); 11] = [
    ("board watch", &[]),
    ("button", &["close", "%0", "client"]),
    ("tooltip", &["close", "%0", "client"]),
    ("popup", &["00"]),
    ("first-run", &["--pane", "%0", "--cli", "claude"]),
    (
        "restored",
        &[
            "--pane", "%0", "--cli", "claude", "--state", "/nowhere", "RESTORED",
        ],
    ),
    ("workspace-watch", &["--root", "/nowhere"]),
    ("model-check", &["antigravity", "1000", "0"]),
    ("reviewer close-when-idle", &["codereview-api"]),
    ("review run", &["r1"]),
    ("review box", &["codereview-api"]),
];

fn success(output: &Output) -> String {
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Check the error of an internal command: its text, its exit code, and no other output.
fn refused(output: &Output, command: &str) {
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        format!(
            "loopness: `loopness {command}` is an internal command of Loopness. \
             Only Loopness and its agents run it.\n"
        )
    );
    assert_eq!(output.status.code(), Some(2), "{command}");
    assert!(output.stdout.is_empty(), "{command}");
}

/// The words of `command`, then `args`.
fn line<'a>(command: &'a str, args: &[&'a str]) -> Vec<&'a str> {
    command.split(' ').chain(args.iter().copied()).collect()
}

/// Wait up to 20 seconds until `done` is true.
fn until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(20), "no {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The project `shop` with `services` and its session in a window of 200 x 50.
fn session(services: &[&str]) -> (Sandbox, TmuxServer) {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", services);
    write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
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

fn architect(sandbox: &Sandbox, server: &TmuxServer, args: &[&str]) -> Output {
    sandbox.session_as(server, "work/shop", "architect", args)
}

fn pane(server: &TmuxServer, option: &str, value: &str) -> Option<PaneId> {
    let panes = server.tmux.panes("shop", &[option]).unwrap();
    panes
        .into_iter()
        .find(|pane| pane.options[0] == value)
        .map(|pane| pane.id)
}

fn agent(server: &TmuxServer, name: &str) -> PaneId {
    pane(server, "@loopness-agent", name).unwrap_or_else(|| panic!("no pane of {name}"))
}

/// Click the close button of the pane of `name`: the first button of its title line (SC120).
fn click_close(terminal: &Terminal, server: &TmuxServer, name: &str) {
    let place = server.raw(&[
        "display-message",
        "-p",
        "-t",
        &agent(server, name).0,
        "#{pane_left} #{pane_top}",
    ]);
    let (left, top) = place.split_once(' ').unwrap();
    terminal.click(
        left.parse::<usize>().unwrap() + 5,
        top.parse::<usize>().unwrap(),
    );
}

fn log(sandbox: &Sandbox) -> String {
    read(&sandbox.path("work/shop/.loopness/state/loop.log"))
}

/// Make the service folder `api` a git repository with 1 commit.
fn repository(sandbox: &Sandbox) {
    let api = "work/shop/api";
    sandbox.git(api, &["init", "--quiet", "-b", "main"]);
    write(&sandbox.path("work/shop/api/calc.py"), "1\n");
    commit(sandbox, api, "start");
}

fn commit(sandbox: &Sandbox, folder: &str, message: &str) {
    sandbox.git(folder, &["add", "-A"]);
    sandbox.git(folder, &["commit", "--quiet", "-m", message]);
}

/// The project `shop` with the work `fix`, which has the worktree of `api`. `origin/main` has 1
/// commit more than the worktree.
fn work() -> (Sandbox, TmuxServer) {
    let (sandbox, server) = session(&["api", "web"]);
    repository(&sandbox);
    let api = "work/shop/api";
    sandbox.git("", &["init", "--quiet", "--bare", "-b", "main", "api.git"]);
    let origin = sandbox.path("api.git").display().to_string();
    sandbox.git(api, &["remote", "add", "origin", &origin]);
    sandbox.git(api, &["push", "--quiet", "origin", "main"]);
    success(&sandbox.session(&server, "work/shop", &["work", "open", "fix", "api"]));
    write(&sandbox.path("work/shop/api/new.py"), "2\n");
    commit(&sandbox, api, "new");
    sandbox.git(api, &["push", "--quiet", "origin", "main"]);
    (sandbox, server)
}

/// The worktree of `api` in the work `fix`.
const TREE: &str = "work/shop/.loopness/works/fix/tree/api";

/// The commands of the list in the help `text`.
fn commands(text: &str) -> Vec<String> {
    text.lines()
        .skip_while(|line| *line != "Commands:")
        .skip(1)
        .take_while(|line| !line.is_empty())
        .filter(|line| line.starts_with("  ") && !line.starts_with("   "))
        .map(|line| line.split_whitespace().next().unwrap().to_string())
        .collect()
}

/// Each pane of the server with its place, its size, and 1 for the active pane. The default text of
/// `list-panes` also has the history size, and the board pane changes it when it draws.
fn panes(server: &TmuxServer) -> String {
    let format = "#{session_name}:#{window_index}.#{pane_index} #{pane_id} #{pane_width}x#{pane_height} #{pane_active}";
    server.raw(&["list-panes", "-a", "-F", format])
}

/// The commands that `loopness --help` shows to a person.
const PERSON_COMMANDS: [&str; 15] = [
    "doctor",
    "init",
    "update",
    "diff",
    "projects",
    "self-update",
    "service",
    "pack",
    "info",
    "model",
    "where",
    "review",
    "log",
    "work",
    "help",
];

#[test]
fn sc404_a_person_types_a_program_command() {
    let (sandbox, server) = session(&["api"]);
    let before = (log(&sandbox), panes(&server));

    for (command, args) in PROGRAM_COMMANDS {
        for caller in ["", "architect"] {
            let output = sandbox.session_as(&server, "work/shop", caller, &line(command, args));
            refused(&output, command);
        }
    }

    assert_eq!((log(&sandbox), panes(&server)), before);
    // In a terminal, the error has the banner with the name of the command, as each error.
    let terminal = TmuxServer::new();
    let pane = sandbox.terminal(&terminal, "work/shop", &["board", "watch"]);
    let screen = wait_for(&terminal.tmux, &pane, "exit=2");
    assert!(
        screen.contains(&format!("{} · board watch", loopness::VERSION)),
        "{screen}"
    );
    assert!(
        screen.contains("✗ `loopness board watch` is an"),
        "{screen}"
    );
}

#[test]
fn sc405_loopness_starts_a_program_command() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api", "web"]);
    let server = TmuxServer::new();
    success(&sandbox.session(&server, "work/shop", &["--no-attach"]));

    let board = pane(&server, "@loopness-board", "1").expect("the board pane");
    wait_for(&server.tmux, &board, "SERVICES");
    let architect_pane = agent(&server, "architect");
    wait_for(&server.tmux, &architect_pane, "got: /loopness-init");
    let version = server.tmux.version().unwrap();
    if version_at_least(&version, "3.7") {
        success(&architect(
            &sandbox,
            &server,
            &["pane", "open", "api", "web"],
        ));
        let terminal = Terminal::attach(&server, "shop", 200, 50);
        click_close(&terminal, &server, "api");
        terminal.wait_for("Close api?");
        terminal.click_text(" Yes ", "Yes");
        until("close of the pane", || {
            pane(&server, "@loopness-agent", "api").is_none()
        });
    }

    // A shell of a person in the session does not have the mark.
    let file = sandbox.path("shell.env");
    let script = format!("env > '{0}.new'; mv '{0}.new' '{0}'", file.display());
    server.raw(&["new-window", "-d", "-t", "=shop:", "sh", "-c", &script]);
    until("environment of the shell", || file.is_file());
    let shell = read(&file);
    assert!(shell.contains("TMUX_PANE="), "{shell}");
    assert!(!shell.contains("LOOPNESS_PROGRAM"), "{shell}");
}

#[test]
fn sc406_a_person_types_an_agent_command() {
    let (sandbox, server) = session(&["api", "web"]);
    success(&architect(&sandbox, &server, &["pane", "open", "api"]));
    let api = agent(&server, "api");
    let state = || {
        (
            log(&sandbox),
            panes(&server),
            server.tmux.capture(&api).unwrap(),
        )
    };
    let before = state();

    for (command, args) in AGENT_COMMANDS {
        let output = sandbox.session(&server, "work/shop", &line(command, args));
        refused(&output, command);
    }
    // Also with no argument: the error comes before the check of the arguments.
    refused(&sandbox.session(&server, "work/shop", &["send"]), "send");

    assert_eq!(state(), before);
    assert!(
        !sandbox
            .path("work/shop/.loopness/state/board.json")
            .exists()
    );
}

#[test]
fn sc407_an_agent_runs_an_agent_command() {
    let (sandbox, server) = session(&["api"]);
    success(&architect(&sandbox, &server, &["pane", "open", "api"]));

    let output = architect(&sandbox, &server, &["send", "api", "hi"]);

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    wait_for(&server.tmux, &agent(&server, "api"), "got: hi");
}

#[test]
fn sc408_the_board_sends_a_message() {
    let (sandbox, server) = session(&["api"]);
    repository(&sandbox);
    success(&architect(&sandbox, &server, &["board", "pane", "close"]));
    let add = ["board", "add", "api", "Add login", "-s", "ship"];
    success(&architect(&sandbox, &server, &add));
    write(&sandbox.path("work/shop/api/login.py"), "1\n");
    commit(&sandbox, "work/shop/api", "Add the login form");

    // The board pane checks the commits at its start.
    success(&architect(&sandbox, &server, &["board", "pane", "open"]));

    wait_for(
        &server.tmux,
        &agent(&server, "architect"),
        "got: COMMITTED api:",
    );
}

#[test]
fn sc409_a_click_in_the_board_opens_a_pane() {
    let (sandbox, server) = session(&["api"]);
    // The CLI of the agent writes its environment first.
    let file = sandbox.path("agent.env");
    let fake = format!(
        "{}/tests/fixtures/fake-claude.sh",
        env!("CARGO_MANIFEST_DIR")
    );
    sandbox.fake(
        "cli",
        &format!("/usr/bin/env > '{}'\nexec '{fake}'", file.display()),
    );
    write(
        &sandbox.path("home/.config/loopness/clis.toml"),
        &format!(
            "[[clis]]\nkey = \"claude\"\nprogram = \"{}\"\n",
            sandbox.path("bin/cli").display()
        ),
    );
    let terminal = Terminal::attach(&server, "shop", 200, 50);
    terminal.settled(&server, "shop");

    terminal.click_text("▇ api", "api");

    until("pane of api", || {
        pane(&server, "@loopness-agent", "api").is_some()
    });
    wait_for(&server.tmux, &agent(&server, "api"), "agent=api");
    let environment = read(&file);
    assert!(environment.contains("LOOPNESS_AGENT=api"), "{environment}");
    assert!(!environment.contains("LOOPNESS_PROGRAM"), "{environment}");
}

#[test]
fn sc410_the_runner_runs_the_gate() {
    let (sandbox, server) = session(&["api"]);
    repository(&sandbox);
    write(&sandbox.path("work/shop/api/calc.py"), "one\ntwo\n");
    let config = sandbox.path("work/shop/.loopness/loopness.toml");
    let parts = "\n[reviewers]\nmode = \"parts\"\nsmall_diff_lines = 1\n";
    write(&config, &format!("{}{parts}", read(&config)));
    let file = sandbox.path("gate.env");
    let lint = format!("/usr/bin/env > '{}'", file.display());
    let set = ["service", "set", "api", "--lint", &lint];
    success(&sandbox.session(&server, "work/shop", &set));
    success(&architect(&sandbox, &server, &["reviewer", "open", "api"]));

    let start = ["review", "start", "api", "--folder", "r1"];
    let output = success(&sandbox.session_as(&server, "work/shop", "codereview-api", &start));
    assert!(output.starts_with("mode: parts"), "{output}");

    let report = sandbox.path("work/shop/.loopness/codereview/tasks/r1/gate-api/gate.md");
    until("gate report", || report.is_file());
    assert!(read(&report).contains("GREEN"), "{}", read(&report));
    let environment = read(&file);
    assert!(environment.contains("PATH="), "{environment}");
    assert!(!environment.contains("LOOPNESS_PROGRAM"), "{environment}");
}

#[test]
fn sc411_an_agent_in_a_standalone_session() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api"]);

    let command = ["exec", "sh", "-c", "echo ok"];
    let output = sandbox.loopness_as("work/shop", "api", &command);

    assert_eq!(success(&output), "ok\n");
    let command = ["exec", "--agent", "api", "sh", "-c", "echo ok"];
    refused(&sandbox.loopness("work/shop", &command), "exec");
}

#[test]
fn sc412_log_with_a_text() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &[]);
    let file = sandbox.path("work/shop/.loopness/state/loop.log");
    let lines: String = (1..=60)
        .map(|number| format!("2026-12-20T10:00:00Z\tline {number}\n"))
        .collect();
    write(&file, &lines);

    for args in [
        &["log", "note"][..],
        &["log", "--popup", "note"],
        &["log", "-x"],
    ] {
        refused(&sandbox.loopness("work/shop", args), "log TEXT");
    }

    assert_eq!(read(&file), lines);
    let output = success(&sandbox.loopness("work/shop", &["log"]));
    assert_eq!(output.lines().count(), 50);
    assert!(output.contains("  line 11\n") && output.ends_with("  line 60\n"));
    success(&sandbox.loopness_as("work/shop", "api", &["log", "note"]));
    assert!(read(&file).ends_with("\tapi: note\n"));
}

#[test]
fn sc413_init_done() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &[]);
    let mark = sandbox.path("work/shop/.loopness/state/initialized");

    let output = sandbox.loopness("work/shop", &["init", "--done"]);

    refused(&output, "init --done");
    assert!(!mark.exists());
    let output = sandbox.loopness_as("work/shop", "architect", &["init", "--done"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(mark.is_file());
}

#[test]
fn sc414_work_sync_events() {
    let (sandbox, server) = work();
    let new = sandbox.path(&format!("{TREE}/new.py"));
    let sync = ["work", "sync", "fix", "api"];

    let mut events = sync.to_vec();
    events.push("--events");
    for caller in ["", "architect"] {
        let output = sandbox.session_as(&server, "work/shop", caller, &events);
        refused(&output, "work sync --events");
    }

    assert!(!new.exists(), "no sync starts");
    // The sync popup of the board reads the events of the command.
    success(&sandbox.session(&server, "work/shop", &["--work", "fix", "--no-attach"]));
    sandbox.git(TREE, &["reset", "--quiet", "--hard", "HEAD"]);
    let terminal = Terminal::attach(&server, "shop-fix", 200, 50);
    terminal.wait_for("tree/api");
    terminal.settled(&server, "shop-fix");
    let board = server.raw(&[
        "list-panes",
        "-s",
        "-t",
        "=shop-fix",
        "-F",
        "#{@loopness-board} #{pane_left} #{pane_width}",
    ]);
    let board: Vec<usize> = board
        .lines()
        .find_map(|line| line.strip_prefix("1 "))
        .expect("the board pane")
        .split(' ')
        .map(|number| number.parse().unwrap())
        .collect();
    let (_, row) = terminal.find_in("▇ api", "api");
    terminal.click(
        board[0] + loopness::board::frame::sync_column(board[1]),
        row,
    );
    terminal.wait_for("WORK SYNC  api");
    terminal.keys(&["y"]);
    terminal.wait_for("1 of 1 worktrees are at origin/main");
    assert!(new.is_file());
    terminal.keys(&["Enter"]);
    terminal.wait_gone("WORK SYNC  api");
    // A person runs the sync with no events.
    let output = success(&sandbox.session(&server, "work/shop", &sync));
    assert!(output.contains("origin/main"), "{output}");
}

#[test]
fn sc415_a_person_types_hook_or_statusline() {
    let sandbox = Sandbox::complete();
    for command in ["hook", "statusline"] {
        let server = TmuxServer::new();

        let pane = sandbox.terminal(&server, "work", &[command, "claude"]);

        let screen = wait_for(&server.tmux, &pane, "exit=2");
        let text = format!("✗ `loopness {command}` is an internal command of Loopness.");
        assert!(screen.contains(&text), "{screen}");
        // The help of the 2 commands gives the same error.
        refused(&sandbox.loopness("work", &["help", command]), command);
    }
}

#[test]
fn sc416_a_cli_runs_the_hook_outside_a_session() {
    let sandbox = Sandbox::complete();
    for command in ["hook", "statusline"] {
        let mut child = process::start(
            sandbox
                .command(env!("CARGO_BIN_EXE_loopness"))
                .args([command, "claude"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped()),
        )
        .expect("run loopness");
        let mut input = child.stdin.take().unwrap();
        std::io::Write::write_all(&mut input, br#"{"hook_event_name":"UserPromptSubmit"}"#)
            .expect("write the event");
        drop(input);

        let output = child.wait_with_output().unwrap();

        assert_eq!(output.status.code(), Some(0));
        assert!(output.stdout.is_empty() && output.stderr.is_empty());
    }
}

#[test]
fn sc417_the_help_in_the_terminal_of_a_person() {
    let sandbox = Sandbox::complete();
    let help = |args: &[&str]| success(&sandbox.loopness("work", args));

    assert_eq!(commands(&help(&["--help"])), PERSON_COMMANDS);
    assert_eq!(commands(&help(&["help"])), PERSON_COMMANDS);
    assert_eq!(commands(&help(&["review", "--help"])), ["numbers", "help"]);
    for (args, usage, hidden) in [
        (&["init", "--help"][..], "loopness init [OPTIONS]", "--done"),
        (&["log", "--help"], "loopness log [OPTIONS]", "[TEXT]"),
        (
            &["work", "sync", "--help"],
            "loopness work sync [OPTIONS] <NAME> [SERVICES]...",
            "--events",
        ),
    ] {
        let text = help(args);
        assert!(text.contains(&format!("Usage: {usage}\n")), "{text}");
        assert!(!text.contains(hidden), "{text}");
    }
    for (args, command) in [
        (&["send", "--help"][..], "send"),
        (&["help", "send"], "send"),
        (&["board", "--help"], "board"),
        (&["board", "help", "add"], "board add"),
        (&["review", "start", "--help"], "review start"),
        (&["help", "review", "start"], "review start"),
        (&["init", "--done=1"], "init --done"),
        (&["work", "sync", "fix", "--events=1"], "work sync --events"),
    ] {
        refused(&sandbox.loopness("work", args), command);
    }
    // clap suggests a hidden command too (clap 4.6.10): an error names only the person commands.
    for (args, names, internal) in [
        (&["sned"][..], None, "'send'"),
        (&["review", "strat"], None, "'start'"),
        (&["init", "--don"], None, "'--done'"),
        (&["work", "sync", "fix", "--event"], None, "'--events'"),
        (&["--", "send", "api", "hi"], None, "subcommand 'send'"),
        (&["review", "--", "start"], None, "subcommand 'start'"),
        (&["--allow-dirt", "send"], None, "'send --allow-dirty'"),
        (&["--", "where", "api"], Some("'where'"), "'send'"),
        (&["wrok"], Some("'work'"), "'popup'"),
        (&["init", "--dry-rum"], Some("'--dry-run'"), "'--done'"),
    ] {
        let output = sandbox.loopness("work", args);
        assert_eq!(output.status.code(), Some(2));
        let text = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(!text.contains(internal), "{text}");
        assert_eq!(text.contains("tip:"), names.is_some(), "{text}");
        assert!(text.contains(names.unwrap_or("error:")), "{text}");
    }
}

#[test]
fn sc421_an_argument_that_is_not_utf_8() {
    use std::os::unix::ffi::OsStrExt;
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api"]);
    let wrong = std::ffi::OsStr::from_bytes(b"/tmp/\xff.toml");
    let run = |args: &[&str]| {
        let output = process::output(
            sandbox
                .command(env!("CARGO_BIN_EXE_loopness"))
                .current_dir(sandbox.path("work/shop"))
                .args(args)
                .arg(wrong)
                .stdin(Stdio::null()),
        )
        .expect("run loopness");
        assert!(output.stdout.is_empty(), "{output:?}");
        let error = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(!error.contains("panicked"), "{error}");
        (output.status.code(), error)
    };

    let (code, error) = run(&["where"]);
    assert_eq!(code, Some(2), "{error}");
    assert!(error.contains("invalid UTF-8"), "{error}");
    let (code, error) = run(&["init", "--dry-run", "--answers"]);
    assert_eq!(code, Some(2), "{error}");
    assert!(error.contains("cannot read /tmp/"), "{error}");
    let (code, error) = run(&[]);
    assert_eq!(code, Some(2), "{error}");
    assert!(error.starts_with("error: "), "{error}");
    assert_eq!(run(&["hook"]), (Some(0), String::new()));
}

#[test]
fn sc418_the_help_in_an_agent_pane() {
    let sandbox = Sandbox::complete();
    let help = |args: &[&str]| success(&sandbox.loopness_as("work", "api", args));

    let list = commands(&help(&["--help"]));

    for (command, _) in AGENT_COMMANDS {
        let name = command.split(' ').next().unwrap().to_string();
        assert!(list.contains(&name), "{name}: {list:?}");
    }
    for name in PERSON_COMMANDS {
        assert!(list.contains(&name.to_string()), "{name}: {list:?}");
    }
    for name in ["button", "tooltip", "popup", "first-run", "hook"] {
        assert!(!list.contains(&name.to_string()), "{name}: {list:?}");
    }
    for (group, hidden) in [
        ("board", "watch"),
        ("reviewer", "close-when-idle"),
        ("review", "box"),
        ("review", "run"),
    ] {
        let list = commands(&help(&[group, "--help"]));
        assert!(!list.contains(&hidden.to_string()), "{list:?}");
    }
    assert!(help(&["send", "--help"]).contains("Usage: loopness send [OPTIONS] <AGENT> <TEXT>..."));
    assert!(help(&["init", "--help"]).contains("--done"));
    assert!(help(&["log", "--help"]).contains("[TEXT]..."));
    assert!(!help(&["work", "sync", "--help"]).contains("--events"));
}

/// Each name of an internal command in `text`. The names of 1 word count only as `loopness <name>`
/// and in backticks: `hook`, and a group such as `board`, are also words of the domain.
fn internal_names(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let commands = AGENT_COMMANDS.iter().chain(&PROGRAM_COMMANDS);
    let mut names: Vec<&str> = commands.map(|(command, _)| *command).collect();
    names.extend(["grid show", "grid apply", "grid undo", "hook", "statusline"]);
    // The groups that have only internal commands.
    names.extend(["reviewer", "board", "pane", "grid", "release", "pr"]);
    let ends =
        |rest: &str| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '-' || c == '_');
    for name in names {
        let group = ["hook", "reviewer", "board", "pane", "grid", "release", "pr"].contains(&name);
        let mut forms = vec![format!("loopness {name}")];
        if !group {
            forms.push(format!("`{name}"));
        }
        for form in forms {
            for (at, _) in text.match_indices(&form) {
                let line = text[..at].rfind('\n').map_or(0, |at| at + 1);
                let rest = &text[at + form.len()..];
                let code = rest.starts_with(['`', ' ']);
                if if form.starts_with('`') {
                    code
                } else {
                    ends(rest)
                } {
                    let end = text[at..].find('\n').map_or(text.len(), |end| at + end);
                    found.push(format!("{form}: {}", &text[line..end]));
                }
            }
        }
    }
    for option in ["--done", "--events", "[TEXT]", "loopness log TEXT"] {
        if text.contains(option) {
            found.push(option.to_string());
        }
    }
    found
}

#[test]
fn sc419_a_text_of_a_person_command() {
    let (sandbox, server) = work();

    let output = process::output(
        sandbox
            .command(env!("CARGO_BIN_EXE_loopness"))
            .current_dir(sandbox.path("work/shop"))
            .env("LOOPNESS_TMUX_SOCKET", &server.name)
            .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
            .env("LOOPNESS_WORK", "fix")
            .args(["where", "web"]),
    )
    .expect("run loopness");

    assert_eq!(output.status.code(), Some(2));
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(
        text.contains("the work fix has no worktree of web"),
        "{text}"
    );
    assert_eq!(internal_names(&text), [""; 0]);
    // The help of each person command.
    let help = |args: &[&str]| success(&sandbox.loopness("work", args));
    let mut pages = vec![help(&["--help"]), help(&["work", "open", "--help"])];
    for command in PERSON_COMMANDS.iter().filter(|command| **command != "help") {
        let page = help(&[command, "--help"]);
        for action in commands(&page).iter().filter(|action| *action != "help") {
            pages.push(help(&[command, action, "--help"]));
        }
        pages.push(page);
    }
    for page in pages {
        assert_eq!(internal_names(&page), [""; 0], "{page}");
    }
}

#[test]
fn sc419_the_refusal_of_the_close_button() {
    let (sandbox, server) = session(&["api"]);
    if !version_at_least(&server.tmux.version().unwrap(), "3.7") {
        return;
    }
    success(&architect(&sandbox, &server, &["pane", "open", "api"]));
    let terminal = Terminal::attach(&server, "shop", 200, 50);
    click_close(&terminal, &server, "api");
    terminal.wait_for("Close api?");

    // The agent starts its work while the question is open.
    let api = agent(&server, "api");
    let state = "@loopness-state";
    server.tmux.set_pane_option(&api, state, "busy").unwrap();
    terminal.click_text(" Yes ", "Yes");

    terminal.wait_for("works now: its pane is busy.");
    assert_eq!(internal_names(&terminal.screen()), [""; 0]);
    assert!(pane(&server, "@loopness-agent", "api").is_some());
    // An agent gets the command that closes the pane.
    let output = architect(&sandbox, &server, &["pane", "close", "api"]);
    assert_eq!(output.status.code(), Some(2));
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(
        text.contains("`loopness pane close api --force` closes it."),
        "{text}"
    );
}

#[test]
fn sc420_the_documents() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<_> = std::fs::read_dir(root.join("docs/guide"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    for file in [
        "README.md",
        "docs/ARCHITECTURE.md",
        "docs/ROADMAP.md",
        "CONTRIBUTING.md",
        "AGENTS.md",
    ] {
        files.push(root.join(file));
    }

    let mut found = Vec::new();
    for file in &files {
        let mut text = read(file);
        if file.ends_with("AGENTS.md") {
            // The loopness block is for the agents.
            let start = text.find("<!-- loopness:begin").expect("the block");
            text.truncate(start);
        }
        let name = file.strip_prefix(root).unwrap().display().to_string();
        // In a table, `|` is `\|`.
        let names = internal_names(&text.replace("\\|", "|"));
        found.extend(names.iter().map(|text| format!("{name}: {text}")));
    }

    assert!(found.is_empty(), "{}", found.join("\n"));

    // The command reference: 1 section for each command, in 2 groups. The first paragraph of the
    // page tells `loopness help`.
    let text = read(&root.join("docs/guide/commands.md"));
    let groups: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("## "))
        .collect();
    assert_eq!(groups, ["The main commands", "The helper commands"]);
    let mut sections: Vec<&str> = text
        .split_once("## The main commands")
        .expect("the first group")
        .1
        .lines()
        .filter_map(|line| line.strip_prefix("### `loopness"))
        .map(|line| line.trim_end_matches('`').trim())
        .collect();
    let mut wanted: Vec<&str> = PERSON_COMMANDS[..14].to_vec();
    wanted.push("");
    sections.sort_unstable();
    wanted.sort_unstable();
    assert_eq!(sections, wanted);
}
