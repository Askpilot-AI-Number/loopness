//! The scenarios of `docs/scenarios/mux.md`. They need tmux.
#![cfg(unix)]

mod common;

use common::{TmuxServer, fake_agent, wait_for};
use loopness::mux::{Mux, PaneId, PaneSpec};

/// A session `name` on `server` with the fake agent CLI, after the agent is ready.
fn start(server: &TmuxServer, name: &str) -> PaneId {
    let agent = fake_agent();
    let pane = server
        .tmux
        .new_session(name, &std::env::temp_dir(), &["sh", &agent])
        .expect("make the session");
    wait_for(&server.tmux, &pane, "fake agent ready");
    pane
}

#[test]
fn sc34_a_session_on_a_private_server() {
    let server = TmuxServer::new();
    assert!(!server.tmux.has_session("alpha").unwrap());

    start(&server, "alpha");
    assert!(server.tmux.has_session("alpha").unwrap());

    server.tmux.kill_server().unwrap();
    assert!(!server.tmux.has_session("alpha").unwrap());
}

#[test]
fn sc35_send_a_message_and_read_the_screen() {
    let server = TmuxServer::new();
    let pane = start(&server, "alpha");

    server.tmux.send_text(&pane, "hello").unwrap();
    server.tmux.send_enter(&pane).unwrap();

    wait_for(&server.tmux, &pane, "got: hello");
}

#[test]
fn sc36_key_names_and_a_semicolon_are_text() {
    let server = TmuxServer::new();
    let pane = start(&server, "alpha");

    for text in ["Enter C-c ;", ";;", "a\\;"] {
        server.tmux.send_text(&pane, text).unwrap();
        server.tmux.send_enter(&pane).unwrap();
        wait_for(&server.tmux, &pane, &format!("got: {text}\n"));
    }
}

#[test]
fn sc37_a_pane_option() {
    let server = TmuxServer::new();
    let pane = start(&server, "alpha");

    server
        .tmux
        .set_pane_option(&pane, "@loopness-test", "busy")
        .unwrap();

    assert_eq!(
        server
            .tmux
            .pane_option(&pane, "@loopness-test")
            .unwrap()
            .as_deref(),
        Some("busy")
    );
    assert_eq!(
        server.tmux.pane_option(&pane, "@loopness-none").unwrap(),
        None
    );
}

#[test]
fn sc529_a_new_window_that_is_not_complete() {
    let server = TmuxServer::new();
    start(&server, "alpha");
    let spec = PaneSpec {
        dir: std::env::temp_dir(),
        command: vec!["sleep".to_string(), "60".to_string()],
        env: Vec::new(),
    };

    let error = server.tmux.new_window("alpha", "a.b", &spec).unwrap_err();

    assert!(
        error.to_string().starts_with("tmux new-window failed"),
        "{error}"
    );
    let windows = || server.raw(&["list-windows", "-t", "=alpha", "-F", "#{window_name}"]);
    assert_eq!(windows().lines().count(), 1, "{}", windows());
    // With no session, tmux makes no window.
    assert!(server.tmux.new_window("beta", "a", &spec).is_err());
    server.tmux.new_window("alpha", "a", &spec).unwrap();
    assert_eq!(windows().lines().count(), 2, "{}", windows());
}
