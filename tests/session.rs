//! The scenarios of `docs/scenarios/session.md`. They need tmux 3.2 or newer.
#![cfg(unix)]

mod common;

use common::{Sandbox, TmuxServer, wait_for, write};
use loopness::mux::{Mux, PaneId};
use std::process::Output;
use std::thread::sleep;
use std::time::Duration;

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
        Some("Opus 5.5 / high")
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
