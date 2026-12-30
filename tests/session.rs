//! The scenarios of `docs/scenarios/session.md`. They need tmux 3.2 or newer.
#![cfg(unix)]

mod common;

use common::{PROGRAM, Sandbox, TmuxServer, read, wait_for, write};
use loopness::mux::{Mux, PaneId};
use loopness::process;
use std::process::{Output, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

/// The standard output of a run that must work.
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

/// The pane of the Architect. The session has 2 panes: the Architect and the board.
fn architect(server: &TmuxServer, session: &str) -> PaneId {
    let panes = server
        .tmux
        .panes(session, &["@loopness-agent", "@loopness-board"])
        .unwrap();
    assert_eq!(panes.len(), 2, "{panes:?}");
    assert_eq!(panes[1].options[1], "1", "the board: {panes:?}");
    assert_eq!(panes[0].options[0], "architect");
    panes[0].id.clone()
}

#[test]
fn sc93_the_session_of_a_project() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &[]);
    let server = TmuxServer::new();

    success(&sandbox.session(&server, "work/shop", &["--no-attach"]));

    assert!(server.tmux.has_session("shop").unwrap());
    let pane = architect(&server, "shop");
    assert_eq!(
        server.raw(&["display-message", "-p", "-t", &pane.0, "#{window_name}"]),
        "agents"
    );
    wait_for(
        &server.tmux,
        &pane,
        "fake claude: agent=architect cli=claude",
    );
    let folder = server.raw(&[
        "display-message",
        "-p",
        "-t",
        &pane.0,
        "#{pane_current_path}",
    ]);
    assert_eq!(
        folder,
        sandbox
            .real("work/shop/.loopness/the-architect")
            .display()
            .to_string()
    );
    assert_eq!(
        server
            .tmux
            .pane_option(&pane, "@loopness-agent")
            .unwrap()
            .as_deref(),
        Some("architect")
    );
    assert_eq!(
        server
            .tmux
            .pane_option(&pane, "@loopness-model")
            .unwrap()
            .as_deref(),
        Some("Opus 5.6 / high")
    );
    assert_eq!(
        server.raw(&["show-options", "-v", "-t", "=shop:", "mouse"]),
        "on"
    );
    assert_eq!(
        server.raw(&["show-options", "-v", "-t", "=shop:", "status"]),
        "off"
    );
    assert_eq!(
        server.raw(&[
            "show-options",
            "-w",
            "-v",
            "-t",
            "=shop:agents",
            "pane-border-status"
        ]),
        "top"
    );
    assert_eq!(
        server.raw(&[
            "show-options",
            "-w",
            "-v",
            "-t",
            "=shop:agents",
            "remain-on-exit"
        ]),
        "on"
    );
}

#[test]
fn sc94_the_session_runs_already() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &[]);
    let server = TmuxServer::new();
    success(&sandbox.session(&server, "work/shop", &["--no-attach"]));

    success(&sandbox.session(&server, "work/shop", &["--no-attach"]));

    assert_eq!(
        server.raw(&["list-sessions", "-F", "#{session_name}"]),
        "shop"
    );
    architect(&server, "shop");
}

#[test]
fn sc95_the_project_from_the_registry() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &[]);
    sandbox.project("blog", &[]);
    std::fs::create_dir_all(sandbox.path("work/other")).unwrap();
    let server = TmuxServer::new();

    success(&sandbox.session(&server, "work/other", &["--project", "blog", "--no-attach"]));
    assert!(server.tmux.has_session("blog").unwrap());

    let output = sandbox.session(&server, "work/other", &["--no-attach"]);
    assert_eq!(output.status.code(), Some(2));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("shop") && error.contains("blog"), "{error}");
}

#[test]
fn sc96_the_first_run() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &[]);
    let server = TmuxServer::new();
    success(&sandbox.session(&server, "work/shop", &["--no-attach"]));
    wait_for(
        &server.tmux,
        &architect(&server, "shop"),
        "got: /loopness-init",
    );

    let sandbox = Sandbox::complete();
    sandbox.project("shop", &[]);
    write(
        &sandbox.path("work/shop/.loopness/the-architect/.fake-dialog"),
        "",
    );
    let server = TmuxServer::new();
    success(&sandbox.session(&server, "work/shop", &["--no-attach"]));
    let pane = architect(&server, "shop");
    wait_for(&server.tmux, &pane, "enter to confirm");
    sleep(Duration::from_secs(2));
    assert!(
        !server
            .tmux
            .capture(&pane)
            .unwrap()
            .contains("loopness-init")
    );

    let sandbox = Sandbox::complete();
    sandbox.project("shop", &[]);
    write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
    let server = TmuxServer::new();
    success(&sandbox.session(&server, "work/shop", &["--no-attach"]));
    let pane = architect(&server, "shop");
    wait_for(&server.tmux, &pane, "fake claude");
    sleep(Duration::from_secs(2));
    assert!(!server.tmux.capture(&pane).unwrap().contains("got:"));
}

#[test]
fn sc97_stop_the_session() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &[]);
    let server = TmuxServer::new();
    success(&sandbox.session(&server, "work/shop", &["--no-attach"]));

    success(&sandbox.session(&server, "work/shop", &["--stop"]));

    assert!(!server.tmux.has_session("shop").unwrap());
}

#[test]
fn sc98_2_projects() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &[]);
    sandbox.project("blog", &[]);
    let server = TmuxServer::new();
    success(&sandbox.session(&server, "work/shop", &["--no-attach"]));

    success(&sandbox.session(&server, "work/blog", &["--no-attach"]));

    let mut names: Vec<String> = server
        .raw(&["list-sessions", "-F", "#{session_name}"])
        .lines()
        .map(String::from)
        .collect();
    names.sort();
    assert_eq!(names, ["blog", "shop"]);
}

#[test]
fn sc99_an_old_tmux() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &[]);
    sandbox.fake("tmux", "printf 'tmux 3.1\\n'");
    let server = TmuxServer::new();

    let output = sandbox.session(&server, "work/shop", &["--no-attach"]);
    assert_eq!(output.status.code(), Some(2));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("3.2"), "{error}");

    let (text, code) = sandbox.doctor("work/shop");
    assert_eq!(code, 1);
    let line = text
        .lines()
        .find(|line| line.contains("tmux 3.1"))
        .unwrap_or_else(|| panic!("{text}"));
    assert!(line.starts_with("  fail") && line.contains("3.2"), "{line}");

    // A tmux built from its git source gives `next-<the next version>` (configure.ac of tmux).
    // The fake version is not newer than the real tmux that runs the commands: Linux CI has tmux
    // 3.4, and a version of 3.7 or newer turns on the buttons, which tmux 3.4 does not have.
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &[]);
    let real = loopness::detect::program::find("tmux").expect("tmux on the PATH");
    sandbox.fake(
        "tmux",
        &format!(
            "for arg in \"$@\"; do [ \"$arg\" = -V ] && {{ printf 'tmux next-3.3\\n'; exit 0; }}; done\nexec {} \"$@\"",
            real.display()
        ),
    );
    success(&sandbox.session(&server, "work/shop", &["--no-attach"]));
    assert!(server.tmux.has_session("shop").unwrap());
}

#[test]
fn sc290_the_first_run_with_a_suggestion() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &[]);
    write(
        &sandbox.path("work/shop/.loopness/the-architect/.fake-suggestion"),
        "",
    );
    let server = TmuxServer::new();

    success(&sandbox.session(&server, "work/shop", &["--no-attach"]));

    wait_for(
        &server.tmux,
        &architect(&server, "shop"),
        "got: /loopness-init",
    );
}

/// The standard error and the exit code 2 of a run that must fail.
fn failure(output: &Output) -> String {
    assert_eq!(
        output.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// The pane of the agent `agent` in the session `shop`.
fn pane_of(server: &TmuxServer, agent: &str) -> PaneId {
    server
        .tmux
        .panes("shop", &["@loopness-agent"])
        .unwrap()
        .into_iter()
        .find(|pane| pane.options[0] == agent)
        .expect("a pane of the agent")
        .id
}

#[test]
fn sc304_the_edges_of_the_session() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api", "web"]);
    write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
    let server = TmuxServer::new();
    let run = |args: &[&str]| sandbox.session(&server, "work/shop", args);
    let architect = |args: &[&str]| sandbox.session_as(&server, "work/shop", "architect", args);
    let program = |args: &[&str]| sandbox.session_program(&server, "work/shop", args);

    // No session yet.
    let text = success(&run(&["--stop"]));
    assert!(text.contains("The session shop does not run."), "{text}");
    let error = failure(&architect(&["pane", "list"]));
    assert!(
        error.contains("the session shop does not run. `loopness` starts it."),
        "{error}"
    );
    let error = failure(&run(&["--project", "nope", "--no-attach"]));
    assert!(
        error.contains("no project `nope` in the registry. The projects: shop"),
        "{error}"
    );

    // The board does not open: the session starts with no board.
    sandbox.tmux_before("*split-window*", "resize-window -t =shop:agents -x 2 -y 2");
    let output = run(&["--no-attach"]);
    success(&output);
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("the board pane did not open"), "{error}");
    sandbox.link("tmux");

    // The session ends while loopness checks that it is of the project.
    sandbox.tmux_before("*display-message*loopness-root*", "kill-session -t =shop");
    let error = failure(&run(&["--no-attach"]));
    assert!(
        error.contains("the session shop is the session of a different project"),
        "{error}"
    );
    sandbox.link("tmux");

    // The hidden command `first-run`: a CLI that is not in the catalog, a pane that is gone, and a
    // pane with no input line until the end of its time. `--new`: the watcher of the first start can
    // have written a workspace with no board.
    success(&run(&["--new", "--no-attach"]));
    let error = failure(&program(&["first-run", "--pane", "%0", "--cli", "nope"]));
    assert!(error.contains("no CLI `nope` in the catalog"), "{error}");
    success(&program(&[
        "first-run",
        "--pane",
        "%999",
        "--cli",
        "claude",
    ]));
    let board = server
        .tmux
        .panes("shop", &["@loopness-board"])
        .unwrap()
        .into_iter()
        .find(|pane| pane.options[0] == "1")
        .expect("the board")
        .id;
    let start = std::time::Instant::now();
    let output = process::output(
        sandbox
            .command(env!("CARGO_BIN_EXE_loopness"))
            .current_dir(sandbox.path("work/shop"))
            .env("LOOPNESS_TMUX_SOCKET", &server.name)
            .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
            .env("LOOPNESS_FIRST_RUN_TIMEOUT", "1")
            .env(PROGRAM.0, PROGRAM.1)
            .args(["first-run", "--pane", &board.0, "--cli", "claude"]),
    )
    .unwrap();
    success(&output);
    assert!(start.elapsed() >= Duration::from_secs(1));
    assert!(
        start.elapsed() < Duration::from_secs(10),
        "the variable sets the time"
    );

    // No Architect pane: a new pane gets its place, and with no agent pane, the pane commands
    // give an error.
    success(&architect(&["pane", "open", "api"]));
    server.raw(&["kill-pane", "-t", &pane_of(&server, "architect").0]);
    let text = success(&architect(&["pane", "open", "web"]));
    assert!(text.contains("web: the pane is open"), "{text}");
    assert!(!text.contains("did not get its place"), "{text}");
    for agent in ["api", "web"] {
        server.raw(&["kill-pane", "-t", &pane_of(&server, agent).0]);
    }
    let error = failure(&architect(&["pane", "list"]));
    assert!(
        error.contains("the session shop has no agent pane"),
        "{error}"
    );

    // The folder of an agent is gone. `--new`: the workspace has the panes of the last read of the
    // watcher, because the stop finds no agent pane.
    success(&run(&["--stop"]));
    success(&run(&["--new", "--no-attach"]));
    std::fs::remove_dir_all(sandbox.path("work/shop/api")).unwrap();
    let error = failure(&architect(&["pane", "open", "api"]));
    assert!(
        error.contains("the folder of `api` does not exist"),
        "{error}"
    );

    // A person starts loopness in a folder with no project, and selects the project.
    success(&run(&["--stop"]));
    let env = [
        format!("LOOPNESS_TMUX_SOCKET={}", server.name),
        "LOOPNESS_TMUX_CONFIG=/dev/null".to_string(),
        "LOOPNESS_VERSION_CHECK=0".to_string(),
    ];
    let terminal = TmuxServer::new();
    sandbox.link("stty");
    // Ctrl-C selects no project.
    let pane = sandbox.terminal_with(&terminal, "work", &env, &["--no-attach"]);
    wait_for(&terminal.tmux, &pane, "Which project?");
    terminal.raw(&["send-keys", "-t", &pane.0, "C-c"]);
    let screen = wait_for(&terminal.tmux, &pane, "exit=2");
    assert!(screen.contains("✗ you selected no project"), "{screen}");
    terminal.raw(&["kill-session", "-t", "=loopness"]);
    // A terminal that cannot show the question gets the list of the projects in the error.
    let mut dumb = env.to_vec();
    dumb.push("TERM=dumb".to_string());
    let pane = sandbox.terminal_with(&terminal, "work", &dumb, &["--no-attach"]);
    let screen = wait_for(&terminal.tmux, &pane, "exit=2");
    assert!(screen.contains("loopness: no project: "), "{screen}");
    terminal.raw(&["kill-session", "-t", "=loopness"]);
    let pane = sandbox.terminal_with(&terminal, "work", &env, &["--no-attach"]);
    wait_for(&terminal.tmux, &pane, "Which project?");
    terminal.raw(&["send-keys", "-t", &pane.0, "1", "Enter"]);
    wait_for(&terminal.tmux, &pane, "exit=0");
    assert!(server.tmux.has_session("shop").unwrap());
}

#[test]
fn sc364_a_session_with_no_tmux_config_of_loopness() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api"]);
    write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
    let server = TmuxServer::new();

    // A person starts loopness with no LOOPNESS_TMUX_CONFIG: the server reads the tmux.conf of the
    // person, and the panes get no such variable.
    let env = [
        format!("LOOPNESS_TMUX_SOCKET={}", server.name),
        "LOOPNESS_VERSION_CHECK=0".to_string(),
    ];
    let terminal = TmuxServer::new();
    let pane = sandbox.terminal_with(&terminal, "work/shop", &env, &[]);
    wait_for(&terminal.tmux, &pane, "agent=architect");
    let environment = server.raw(&["show-environment", "-t", "shop"]);
    assert!(
        environment.contains(&format!("LOOPNESS_TMUX_SOCKET={}", server.name)),
        "{environment}"
    );
    assert!(
        !environment.contains("LOOPNESS_TMUX_CONFIG"),
        "{environment}"
    );

    // loopness in a pane of its own server changes the session of the client: no nested client.
    let window = server.raw(&[
        "new-window",
        "-P",
        "-F",
        "#{pane_id}",
        "-t",
        "shop",
        "-c",
        sandbox.path("work/shop").to_str().unwrap(),
        &format!(
            "{}; echo exit=$?; sleep 600",
            env!("CARGO_BIN_EXE_loopness")
        ),
    ]);
    wait_for(&server.tmux, &PaneId(window), "exit=0");
}

#[test]
fn sc574_a_stop_directly_after_a_start() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api"]);
    write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
    let server = TmuxServer::new();
    let run = |args: &[&str]| sandbox.session(&server, "work/shop", args);
    let architect = |args: &[&str]| sandbox.session_as(&server, "work/shop", "architect", args);
    // The workspace of a session with the pane of `api`: the start below restores it.
    success(&run(&["--no-attach"]));
    success(&architect(&["pane", "open", "api"]));
    success(&run(&["--stop"]));
    let file = sandbox.path("work/shop/.loopness/state/workspace.json");
    let workspace = read(&file);
    assert!(workspace.contains("\"api\""), "{workspace}");
    let root = sandbox.real("work/shop").display().to_string();

    for (session, work) in [("shop", ""), ("shop-fix", "fix")] {
        let with = |flag: &'static str| match work {
            "" => vec![flag],
            _ => vec!["--work", work, flag],
        };
        // The start stops after its first option of the session.
        sandbox.tmux_holds("*' mouse on'");
        let mut start = process::start(
            sandbox
                .command(env!("CARGO_BIN_EXE_loopness"))
                .current_dir(sandbox.path("work/shop"))
                .env("LOOPNESS_TMUX_SOCKET", &server.name)
                .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
                // The watcher reads the session 1 time, at its start.
                .env("LOOPNESS_WORKSPACE_PERIOD", "60")
                .args(with("--no-attach"))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null()),
        )
        .unwrap();
        let begin = Instant::now();
        while !sandbox.tmux_is_held() {
            assert!(begin.elapsed() < common::WAIT, "no start of {session}");
            sleep(Duration::from_millis(20));
        }

        let target = format!("={session}:");
        let marks = "#{@loopness-root}|#{@loopness-work}";
        assert_eq!(
            server.raw(&["display-message", "-p", "-t", &target, marks]),
            format!("{root}|{work}")
        );
        let text = success(&run(&with("--no-attach")));
        let runs = format!("The session {session} runs.");
        assert!(text.contains(&runs), "{text}");
        for args in [&["pane", "list"][..], &["send", "api", "hello"]] {
            let error = String::from_utf8_lossy(&architect(args).stderr).into_owned();
            assert!(!error.contains("different project"), "{args:?}: {error}");
        }
        let text = success(&run(&with("--stop")));
        let stopped = format!("The session {session} stopped.");
        assert!(text.contains(&stopped), "{text}");
        assert!(!server.tmux.has_session(session).unwrap());

        sandbox.tmux_goes_on();
        start.wait().unwrap();
        assert!(!server.tmux.has_session(session).unwrap());
    }

    sandbox.link("tmux");
    assert_eq!(read(&file), workspace);
    success(&run(&["--no-attach"]));
    pane_of(&server, "api");
}

#[test]
fn sc632_the_old_limits_of_the_reviewers() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api", "web"]);
    write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
    let config = sandbox.path("work/shop/.loopness/loopness.toml");
    let plain = read(&config);
    sandbox.add_config("shop", "[reviewers]\nlimit = 1\npart_limit = 1\n");
    let server = TmuxServer::new();
    let run = |args: &[&str]| success(&sandbox.session(&server, "work/shop", args));
    let list = || {
        let args = ["reviewer", "list"];
        success(&sandbox.session_as(&server, "work/shop", "architect", &args))
    };
    let both = "`limit` and `part_limit` of [reviewers] in loopness.toml have no effect now. You can remove them.\n";

    let output = run(&["--no-attach"]);

    assert_eq!(output.matches(both).count(), 1, "{output}");
    for service in ["api", "web"] {
        let open = ["reviewer", "open", service];
        success(&sandbox.session_as(&server, "work/shop", "architect", &open));
    }
    for output in [run(&["--no-attach"]), list(), run(&["--stop"])] {
        assert!(!output.contains("no effect"), "{output}");
    }
    // The session comes back.
    let output = run(&["--no-attach"]);
    assert!(output.contains("is restored"), "{output}");
    assert_eq!(output.matches(both).count(), 1, "{output}");
    run(&["--stop"]);

    for key in ["limit", "part_limit"] {
        write(&config, &format!("{plain}\n[reviewers]\n{key} = \"x\"\n"));
        let output = run(&["--no-attach"]);
        let note = format!(
            "`{key}` of [reviewers] in loopness.toml has no effect now. You can remove it.\n"
        );
        assert_eq!(output.matches(&note).count(), 1, "{output}");
        run(&["--stop"]);
    }
    write(&config, &plain);
    let output = run(&["--no-attach"]);
    assert!(!output.contains("no effect"), "{output}");
}

/// The first run. The message `RESTORED` is in `tests/workspace.rs`.
#[test]
fn sc651_a_dialog_after_the_text_of_the_first_run() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &[]);
    let folder = "work/shop/.loopness/the-architect";
    let ask = "\x1b[2J\x1b[HDo you want to proceed?\nesc to cancel\nDIALOG SHOWN\n";
    write(&sandbox.path(&format!("{folder}/.fake-ask")), ask);
    let server = TmuxServer::new();
    let first = "=shop:agents.0";
    sandbox.tmux_shows_after("*'send-keys '*/loopness-init*", first, "DIALOG SHOWN");

    success(&sandbox.session(&server, "work/shop", &["--no-attach"]));

    let pane = architect(&server, "shop");
    // 2 looks at the dialog before the answer of the person.
    sandbox.wait_for_looks(&pane, 2);
    assert_eq!(sandbox.enters(&pane), 0);
    let input = || read(&sandbox.path(&format!("{folder}/.fake-input")));
    assert_eq!(input(), "/loopness-init");
    server.raw(&["send-keys", "-t", &pane.0, "-l", "y"]);
    wait_for(&server.tmux, &pane, "got: /loopness-init");
    assert_eq!(input(), "/loopness-inity\r");

    // The hook tells a question after the text, and the input line stays. The Enter comes only when
    // the hook clears the mark.
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &[]);
    let server = TmuxServer::new();
    let hook = format!("tmux set-option -p -t {first} @loopness-waiting 1");
    sandbox.tmux_after("*'send-keys '*/loopness-init*", &hook);
    success(&sandbox.session(&server, "work/shop", &["--no-attach"]));
    let pane = architect(&server, "shop");
    sandbox.wait_for_looks(&pane, 3);
    assert_eq!(sandbox.enters(&pane), 0);
    server.raw(&["set-option", "-p", "-u", "-t", &pane.0, "@loopness-waiting"]);
    wait_for(&server.tmux, &pane, "got: /loopness-init");
}
