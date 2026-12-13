//! The scenarios of `docs/scenarios/panes.md`. They need tmux 3.2 or newer.
#![cfg(unix)]

mod common;

use common::{Sandbox, TmuxServer, read, wait_for, write};
use loopness::mux::{Mux, PaneId};
use std::process::Output;

/// The output of a run that must work.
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

/// A project `shop` with the services, and its session in a window of 200 x 50. The scenarios of
/// this file check the layout rules with no board: the session closes it. SC157 checks the rules
/// with the board.
fn session(services: &[&str]) -> (Sandbox, TmuxServer) {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", services);
    write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
    let server = TmuxServer::new();
    success(&sandbox.session(&server, "work/shop", &["--no-attach"]));
    success(&sandbox.session(&server, "work/shop", &["board", "pane", "close"]));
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

fn loopness(sandbox: &Sandbox, server: &TmuxServer, args: &[&str]) -> Output {
    sandbox.session(server, "work/shop", args)
}

fn pane_of(server: &TmuxServer, agent: &str) -> PaneId {
    let panes = server.tmux.panes("shop", &["@loopness-agent"]).unwrap();
    panes
        .into_iter()
        .find(|pane| pane.options[0] == agent)
        .expect("a pane of the agent")
        .id
}

fn names(columns: &[&[&str]]) -> Vec<Vec<String>> {
    columns
        .iter()
        .map(|column| column.iter().map(|name| name.to_string()).collect())
        .collect()
}

#[test]
fn sc104_a_new_column() {
    let (sandbox, server) = session(&["api"]);

    success(&loopness(&sandbox, &server, &["pane", "open", "api"]));

    assert_eq!(server.columns("shop"), names(&[&["architect"], &["api"]]));
    let pane = pane_of(&server, "api");
    wait_for(&server.tmux, &pane, "fake claude: agent=api cli=claude");
    let folder = server.raw(&[
        "display-message",
        "-p",
        "-t",
        &pane.0,
        "#{pane_current_path}",
    ]);
    assert_eq!(folder, sandbox.real("work/shop/api").display().to_string());
    assert_eq!(
        server.size("shop", "api").1,
        49,
        "the full height of the window, under its title line"
    );
}

#[test]
fn sc105_no_width_for_a_column() {
    let (sandbox, server) = session(&["api", "web", "worker"]);
    success(&loopness(
        &sandbox,
        &server,
        &["pane", "open", "api", "web"],
    ));
    assert_eq!(server.columns("shop").len(), 3);

    success(&loopness(&sandbox, &server, &["pane", "open", "worker"]));

    assert_eq!(
        server.columns("shop"),
        names(&[&["architect"], &["api", "worker"], &["web"]])
    );

    let (sandbox, server) = session(&["api", "web"]);
    server.raw(&[
        "resize-window",
        "-t",
        "=shop:agents",
        "-x",
        "100",
        "-y",
        "50",
    ]);
    success(&loopness(
        &sandbox,
        &server,
        &["pane", "open", "api", "web"],
    ));
    assert_eq!(
        server.columns("shop"),
        names(&[&["architect", "api", "web"]])
    );
    let heights: Vec<usize> = ["architect", "api", "web"]
        .iter()
        .map(|agent| server.size("shop", agent).1)
        .collect();
    let (low, high) = (heights.iter().min().unwrap(), heights.iter().max().unwrap());
    assert!(high - low <= 1, "the heights are not the same: {heights:?}");
}

#[test]
fn sc106_a_pane_that_is_there() {
    let (sandbox, server) = session(&["api"]);
    success(&loopness(&sandbox, &server, &["pane", "open", "api"]));
    let pane = pane_of(&server, "api");

    let text = success(&loopness(&sandbox, &server, &["pane", "open", "api"]));
    assert!(text.contains("open already"), "{text}");
    assert_eq!(server.columns("shop"), names(&[&["architect"], &["api"]]));

    wait_for(&server.tmux, &pane, "fake claude");
    server.raw(&["send-keys", "-t", &pane.0, "C-d"]);
    let dead = || server.raw(&["display-message", "-p", "-t", &pane.0, "#{pane_dead}"]) == "1";
    for _ in 0..50 {
        if dead() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(dead(), "the fake CLI did not end");
    success(&loopness(&sandbox, &server, &["pane", "open", "api"]));
    assert!(!dead(), "the CLI did not start again");
    assert_eq!(pane_of(&server, "api"), pane);
}

#[test]
fn sc107_the_cli_asks_a_question() {
    let (sandbox, server) = session(&["api"]);
    write(&sandbox.path("work/shop/api/.fake-dialog"), "");

    let text = success(&loopness(&sandbox, &server, &["pane", "open", "api"]));

    assert!(text.contains("asks a question"), "{text}");
    let screen = server.tmux.capture(&pane_of(&server, "api")).unwrap();
    let last = screen.lines().rev().find(|line| !line.trim().is_empty());
    assert_eq!(last, Some("enter to confirm · esc to cancel"), "{screen}");
}

#[test]
fn sc275_a_question_after_the_input_line() {
    let (sandbox, server) = session(&["api"]);
    // The screen of Claude Code from the catalog, with the time in which it can still ask.
    let catalog = loopness::assets::get("catalog/clis.toml").unwrap();
    let catalog = std::str::from_utf8(catalog).unwrap();
    let claude = &catalog[catalog.find("key = \"claude\"").unwrap()..];
    let screen = &claude[claude.find("[clis.screen]").unwrap()..];
    let screen = &screen[..screen.find("\n[").unwrap()];
    let local = sandbox.path("home/.config/loopness/clis.toml");
    write(
        &local,
        &format!("{}\n{screen}\nsettle_ms = 2000\n", read(&local)),
    );
    write(&sandbox.path("work/shop/api/.fake-late-dialog"), "");

    let text = success(&loopness(&sandbox, &server, &["pane", "open", "api"]));

    assert!(text.contains("asks a question"), "{text}");
    assert!(!text.contains("is ready"), "{text}");
    let screen = server.tmux.capture(&pane_of(&server, "api")).unwrap();
    let last = screen.lines().rev().find(|line| !line.trim().is_empty());
    assert_eq!(last, Some("enter to confirm · esc to cancel"), "{screen}");
}

#[test]
fn sc108_close_a_pane() {
    let (sandbox, server) = session(&["api", "web"]);
    success(&loopness(
        &sandbox,
        &server,
        &["pane", "open", "api", "web"],
    ));
    let before = server.size("shop", "architect").0 as f64 / server.size("shop", "api").0 as f64;

    success(&loopness(&sandbox, &server, &["pane", "close", "web"]));

    assert_eq!(server.columns("shop"), names(&[&["architect"], &["api"]]));
    let after = server.size("shop", "architect").0 as f64 / server.size("shop", "api").0 as f64;
    assert!(
        (before - after).abs() < 0.05,
        "the ratio changed: {before} to {after}"
    );

    let output = loopness(&sandbox, &server, &["pane", "close", "architect"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("loopness --stop"));

    server
        .tmux
        .set_pane_option(&pane_of(&server, "api"), "@loopness-state", "busy")
        .unwrap();
    let output = loopness(&sandbox, &server, &["pane", "close", "api"]);
    assert_eq!(output.status.code(), Some(2));
    success(&loopness(
        &sandbox,
        &server,
        &["pane", "close", "api", "--force"],
    ));
    assert_eq!(server.columns("shop"), names(&[&["architect"]]));

    success(&loopness(&sandbox, &server, &["pane", "open", "api"]));
    let pane = pane_of(&server, "api");
    wait_for(&server.tmux, &pane, "fake claude");
    server
        .tmux
        .set_pane_option(&pane, "@loopness-state", "busy")
        .unwrap();
    server.raw(&["send-keys", "-t", &pane.0, "C-d"]);
    let dead = || server.raw(&["display-message", "-p", "-t", &pane.0, "#{pane_dead}"]) == "1";
    for _ in 0..50 {
        if dead() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(dead(), "the fake CLI did not end");
    success(&loopness(&sandbox, &server, &["pane", "close", "api"]));
    assert_eq!(server.columns("shop"), names(&[&["architect"]]));
}

#[test]
fn sc109_the_list_of_the_panes() {
    let (sandbox, server) = session(&["api", "web"]);
    success(&loopness(&sandbox, &server, &["pane", "open", "api"]));

    let text = success(&loopness(&sandbox, &server, &["pane", "list"]));

    let row = |agent: &str| -> Vec<String> {
        let line = text
            .lines()
            .find(|line| line.split_whitespace().next() == Some(agent))
            .unwrap_or_else(|| panic!("{text}"));
        line.split_whitespace().map(String::from).collect()
    };
    assert_eq!(row("architect")[1], pane_of(&server, "architect").0);
    assert_eq!(row("api")[2], "claude");
    assert_eq!(row("web")[1], "-");
}

#[test]
fn sc110_the_grid() {
    let (sandbox, server) = session(&["api", "web"]);
    success(&loopness(
        &sandbox,
        &server,
        &["pane", "open", "api", "web"],
    ));

    let text = success(&loopness(&sandbox, &server, &["position"]));

    assert_eq!(text, "column row agent\n1 1 architect\n2 1 api\n3 1 web\n");
}

#[test]
fn sc111_swap_2_panes() {
    let (sandbox, server) = session(&["api", "web"]);
    success(&loopness(
        &sandbox,
        &server,
        &["pane", "open", "api", "web"],
    ));

    success(&loopness(&sandbox, &server, &["position", "api", "web"]));

    assert_eq!(
        server.columns("shop"),
        names(&[&["architect"], &["web"], &["api"]])
    );
}

#[test]
fn sc112_move_1_pane() {
    let (sandbox, server) = session(&["api", "web"]);
    success(&loopness(
        &sandbox,
        &server,
        &["pane", "open", "api", "web"],
    ));

    success(&loopness(&sandbox, &server, &["position", "web", "2", "2"]));
    assert_eq!(
        server.columns("shop"),
        names(&[&["architect"], &["api", "web"]])
    );

    success(&loopness(&sandbox, &server, &["position", "web", "3", "1"]));
    assert_eq!(
        server.columns("shop"),
        names(&[&["architect"], &["api"], &["web"]])
    );
}

#[test]
fn sc113_a_position_that_is_not_possible() {
    let (sandbox, server) = session(&["api"]);
    success(&loopness(&sandbox, &server, &["pane", "open", "api"]));

    let output = loopness(&sandbox, &server, &["position", "api", "5", "5"]);

    assert_eq!(output.status.code(), Some(2));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains("column 1 has 1 rows, column 2 has 1 rows"),
        "{error}"
    );
    assert!(
        error.contains("column 3, row 1 for a new column"),
        "{error}"
    );
}

#[test]
fn sc114_save_the_grid() {
    let (sandbox, server) = session(&["api", "web"]);
    success(&loopness(
        &sandbox,
        &server,
        &["pane", "open", "api", "web"],
    ));

    success(&loopness(&sandbox, &server, &["grid", "save"]));
    let text = success(&loopness(&sandbox, &server, &["grid", "show"]));

    let saved = common::read(&sandbox.path("work/shop/.loopness/state/grid.json"));
    for agent in ["architect", "api", "web"] {
        assert!(
            saved.contains(&format!("\"agent\": \"{agent}\"")),
            "{saved}"
        );
        assert!(
            text.lines()
                .any(|line| line.trim_start().starts_with(&format!("{agent}  "))),
            "{text}"
        );
    }
}

#[test]
fn sc115_a_new_session_gets_the_saved_grid() {
    let (sandbox, server) = session(&["api", "web"]);
    success(&loopness(
        &sandbox,
        &server,
        &["pane", "open", "api", "web"],
    ));
    success(&loopness(&sandbox, &server, &["position", "api", "1", "1"]));
    assert_eq!(
        server.columns("shop"),
        names(&[&["api", "architect"], &["web"]])
    );
    server.raw(&["resize-pane", "-t", &pane_of(&server, "web").0, "-x", "60"]);
    success(&loopness(&sandbox, &server, &["grid", "save"]));
    let saved = server.size("shop", "web").0 as f64 / server.size("shop", "api").0 as f64;
    assert!(
        saved < 0.5,
        "the saved columns must have different widths: {saved}"
    );
    success(&loopness(&sandbox, &server, &["--stop"]));

    // The new session has the board, and the saved grid has none: the board goes to the right of
    // the Architect.
    success(&loopness(&sandbox, &server, &["--no-attach"]));
    server.raw(&[
        "resize-window",
        "-t",
        "=shop:agents",
        "-x",
        "200",
        "-y",
        "50",
    ]);
    success(&loopness(
        &sandbox,
        &server,
        &["pane", "open", "web", "api"],
    ));

    assert_eq!(
        server.columns("shop"),
        names(&[&["api", "architect"], &["web"]])
    );
    let panes = server
        .tmux
        .panes("shop", &["@loopness-agent", "@loopness-board"])
        .unwrap();
    let architect = panes.iter().find(|p| p.options[0] == "architect").unwrap();
    let board = panes.iter().find(|p| p.options[1] == "1").unwrap();
    assert_eq!(board.left, architect.left + architect.width + 1);
    assert_eq!((board.top, board.height), (architect.top, architect.height));
    let now = server.size("shop", "web").0 as f64 / server.size("shop", "api").0 as f64;
    assert!(
        (saved - now).abs() < 0.05,
        "the ratio of the saved grid is {saved}, the window has {now}"
    );
}

#[test]
fn sc116_an_agent_that_is_not_in_the_saved_grid() {
    let (sandbox, server) = session(&["api", "web"]);
    success(&loopness(&sandbox, &server, &["pane", "open", "api"]));
    success(&loopness(&sandbox, &server, &["position", "api", "1", "1"]));
    success(&loopness(&sandbox, &server, &["grid", "save"]));
    success(&loopness(&sandbox, &server, &["--stop"]));

    success(&loopness(&sandbox, &server, &["--no-attach"]));
    success(&loopness(&sandbox, &server, &["board", "pane", "close"]));
    server.raw(&[
        "resize-window",
        "-t",
        "=shop:agents",
        "-x",
        "200",
        "-y",
        "50",
    ]);
    success(&loopness(
        &sandbox,
        &server,
        &["pane", "open", "web", "api"],
    ));

    assert_eq!(
        server.columns("shop"),
        names(&[&["architect"], &["web"], &["api"]])
    );

    let (sandbox, server) = session(&["api"]);
    write(
        &sandbox.path("work/shop/.loopness/state/grid.json"),
        "{\"w\": 1}",
    );
    let text = success(&loopness(&sandbox, &server, &["pane", "open", "api"]));
    assert!(text.contains("grid.json"), "{text}");
    assert!(text.contains("api: Claude Code is ready."), "{text}");
    assert_eq!(server.columns("shop"), names(&[&["architect"], &["api"]]));
}

#[test]
fn sc117_undo_a_save() {
    let (sandbox, server) = session(&["api", "web"]);
    success(&loopness(
        &sandbox,
        &server,
        &["pane", "open", "api", "web"],
    ));
    let path = sandbox.path("work/shop/.loopness/state/grid.json");
    success(&loopness(&sandbox, &server, &["grid", "save"]));
    let first = common::read(&path);
    success(&loopness(&sandbox, &server, &["position", "web", "2", "2"]));
    success(&loopness(&sandbox, &server, &["grid", "save"]));
    let second = common::read(&path);
    assert_ne!(first, second);

    success(&loopness(&sandbox, &server, &["grid", "undo"]));
    assert_eq!(common::read(&path), first);
    success(&loopness(&sandbox, &server, &["grid", "undo"]));
    assert_eq!(common::read(&path), second);
}
