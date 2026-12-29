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
    success(&sandbox.session_as(
        &server,
        "work/shop",
        "architect",
        &["board", "pane", "close"],
    ));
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
    sandbox.session_as(server, "work/shop", "architect", args)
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

/// The session with `api` on Codex, whose fake shows the input line of Codex with dots. `draft` is
/// the text of its file `.fake-draft`.
fn codex_session(draft: Option<&str>) -> (Sandbox, TmuxServer) {
    let (sandbox, server) = session(&["api"]);
    sandbox.service_cli("api", "codex");
    write(&sandbox.path("work/shop/api/.fake-dots"), "");
    if let Some(draft) = draft {
        write(&sandbox.path("work/shop/api/.fake-draft"), draft);
    }
    (sandbox, server)
}

#[test]
fn sc614_the_start_does_not_wait_for_the_end_of_the_dots() {
    let (sandbox, server) = codex_session(None);

    let start = std::time::Instant::now();
    let text = success(&loopness(&sandbox, &server, &["pane", "open", "api"]));

    let seconds = start.elapsed().as_secs();
    assert!(text.contains("api: Codex is ready."), "{text}");
    assert!((2..16).contains(&seconds), "{seconds} seconds");
    let api = pane_of(&server, "api");
    let screen = server.tmux.capture(&api).unwrap();
    assert!(screen.contains("›⠁Ask Codex to do anything⡀"), "{screen}");
    success(&loopness(&sandbox, &server, &["send", "api", "first"]));
    wait_for(&server.tmux, &api, "got: first");
}

#[test]
fn sc615_a_text_starts_the_time_again() {
    let (sandbox, server) = codex_session(Some("\n"));

    let start = std::time::Instant::now();
    let text = success(&loopness(&sandbox, &server, &["pane", "open", "api"]));

    // 1 second empty, 1.5 seconds with a text, and 2 seconds empty.
    let time = start.elapsed();
    assert!(text.contains("api: Codex is ready."), "{text}");
    assert!(time.as_millis() >= 4500, "{time:?}");
}

#[test]
fn sc616_the_other_ends_of_the_wait() {
    let (sandbox, server) = codex_session(Some("stay\n"));

    let text = success(&loopness(&sandbox, &server, &["pane", "open", "api"]));

    assert!(
        text.contains("api: Codex did not show its input line in 30 seconds."),
        "{text}"
    );
    let (sandbox, server) = session(&["api"]);
    write(&sandbox.path("work/shop/api/.fake-suggestion"), "");
    let text = success(&loopness(&sandbox, &server, &["pane", "open", "api"]));
    assert!(text.contains("api: Claude Code is ready."), "{text}");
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

    server
        .tmux
        .set_pane_option(&pane_of(&server, "api"), "@loopness-waiting", "1")
        .unwrap();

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
    // The last column: the pane of `api` waits for a person.
    assert_eq!(row("api")[4], "yes");
    assert_eq!(row("architect")[4], "-");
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
    success(&loopness(&sandbox, &server, &["--new", "--no-attach"]));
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

    success(&loopness(&sandbox, &server, &["--new", "--no-attach"]));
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

/// The output and the exit code 2 of a run that must fail.
fn failure(output: &Output) -> String {
    assert_eq!(
        output.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn sc609_the_grid_file_is_a_link() {
    let (sandbox, server) = session(&["api"]);
    let state = sandbox.path("work/shop/.loopness/state");
    let target = sandbox.path("outside/notes.txt");
    let grid = state.join("grid.json");
    for text in [Some("a text of a person\n"), None] {
        let _ = std::fs::remove_file(&target);
        let _ = std::fs::remove_file(&grid);
        if let Some(text) = text {
            write(&target, text);
        }
        std::os::unix::fs::symlink(&target, &grid).unwrap();

        success(&loopness(&sandbox, &server, &["grid", "save"]));

        assert_eq!(std::fs::read_to_string(&target).ok().as_deref(), text);
        assert!(std::fs::symlink_metadata(&grid).unwrap().is_file());
        assert!(read(&grid).contains("architect"));
        // The grid from before is not the text of the target.
        let previous = std::fs::symlink_metadata(state.join("grid.previous.json"));
        assert!(previous.is_err());
    }
}

#[test]
fn sc301_the_edges_of_the_grid() {
    let (sandbox, server) = session(&["api", "web"]);
    let run = |args: &[&str]| loopness(&sandbox, &server, args);
    let grid = sandbox.path("work/shop/.loopness/state/grid.json");
    let previous = sandbox.path("work/shop/.loopness/state/grid.previous.json");

    // No saved grid.
    let error = failure(&run(&["grid", "show"]));
    assert!(
        error.contains("no saved grid: .loopness/state/grid.json does not exist."),
        "{error}"
    );
    let text = success(&run(&["grid", "apply"]));
    assert!(text.contains("Nothing to do: no saved grid"), "{text}");
    success(&run(&["pane", "open", "api", "web"]));
    success(&run(&["position", "web", "2", "2"]));
    success(&run(&["grid", "save"]));
    let first = read(&grid);
    let error = failure(&run(&["grid", "undo"]));
    assert!(
        error.contains("no grid from before: .loopness/state/grid.previous.json does not exist"),
        "{error}"
    );
    // Only the grid from before: it becomes the saved grid.
    success(&run(&["grid", "save"]));
    std::fs::remove_file(&grid).unwrap();
    success(&run(&["grid", "undo"]));
    assert_eq!(read(&grid), first);
    assert!(!previous.exists());

    // The panes of the column of the services closed: the grid has the Architect only.
    success(&run(&["pane", "close", "api"]));
    success(&run(&["pane", "close", "web"]));
    let text = success(&run(&["grid", "apply"]));
    assert!(
        text.contains("Done: the window has the saved grid."),
        "{text}"
    );

    // The board, and no Architect: nothing to do.
    success(&run(&["pane", "open", "api"]));
    success(&run(&["board", "pane", "open"]));
    server.raw(&["kill-pane", "-t", &pane_of(&server, "architect").0]);
    let text = success(&run(&["grid", "apply"]));
    assert!(text.contains("Nothing to do"), "{text}");
    // The board writes into the state folder: it closes before the steps below.
    success(&run(&["board", "pane", "close"]));

    // A pane opens between the 2 tmux commands of the save.
    sandbox.tmux_before("*window_layout*", "split-window -d -t =shop:agents");
    let error = failure(&run(&["grid", "save"]));
    assert!(
        error.contains("has no agent"),
        "a pane with no agent: {error}"
    );

    // No folder for the grid, and loopness cannot make it.
    let state = sandbox.path("work/shop/.loopness/state");
    let dot = sandbox.path("work/shop/.loopness");
    let kept = sandbox.path("state-kept");
    std::fs::rename(&state, &kept).unwrap();
    set_mode(&dot, 0o555);
    let output = run(&["grid", "save"]);
    set_mode(&dot, 0o755);
    std::fs::rename(&kept, &state).unwrap();
    let error = failure(&output);
    assert!(error.contains("cannot make the folder"), "{error}");
}

#[test]
fn sc302_the_edges_of_the_panes() {
    let (sandbox, server) = session(&["api", "web"]);
    let run = |args: &[&str]| loopness(&sandbox, &server, args);

    // An agent with no pane.
    for action in ["close", "minimize", "zoom"] {
        let error = failure(&run(&["pane", action, "web"]));
        assert!(error.contains("`web` has no pane"), "{action}: {error}");
    }

    // The list shows the state of a pane, and a pane whose CLI ended.
    success(&run(&["pane", "open", "api", "web"]));
    let api = pane_of(&server, "api");
    server.raw(&["set-option", "-p", "-t", &api.0, "@loopness-state", "idle"]);
    let web = pane_of(&server, "web");
    server.raw(&["send-keys", "-t", &web.0, "C-d"]);
    let start = std::time::Instant::now();
    while server.raw(&["display", "-p", "-t", &web.0, "#{pane_dead}"]) != "1" {
        assert!(start.elapsed().as_secs() < 10, "the CLI of web runs");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let list = success(&run(&["pane", "list"]));
    let row = |agent: &str| {
        list.lines()
            .find(|line| line.starts_with(&format!("{agent} ")))
            .unwrap_or_default()
            .to_string()
    };
    assert!(row("api").contains(" idle "), "{list}");
    assert!(row("web").contains(" ended "), "{list}");

    // A saved grid that applies: the close gives the panes their places from the grid, also their
    // order. A saved grid that loopness cannot read: the close tells it.
    success(&run(&["grid", "save"]));
    success(&run(&["position", "architect", "api"]));
    assert_eq!(
        server.columns("shop"),
        names(&[&["api"], &["architect"], &["web"]])
    );
    let text = success(&run(&["pane", "close", "web"]));
    assert_eq!(text.trim(), "web: the pane is closed.");
    assert_eq!(server.columns("shop"), names(&[&["architect"], &["api"]]));
    let grid = sandbox.path("work/shop/.loopness/state/grid.json");
    write(&grid, "{\"w\": 1}");
    let text = success(&run(&["pane", "close", "api"]));
    assert!(
        text.contains("loopness did not use the saved grid"),
        "{text}"
    );
    std::fs::remove_file(&grid).unwrap();

    // A pane opens while loopness places a new pane.
    sandbox.tmux_before(
        "*'list-panes -t @'*'pane_dead}'",
        "split-window -d -t =shop:agents",
    );
    let text = success(&run(&["pane", "open", "api"]));
    assert!(
        text.contains(
            "api: the pane did not get its place (the panes of the window changed during the \
             command)"
        ),
        "{text}"
    );

    // The pane closes before its CLI is ready.
    let (sandbox, server) = session(&["api"]);
    sandbox.tmux_before("*capture-pane*", "kill-pane -t '=shop:agents.{right}'");
    let text = success(&loopness(&sandbox, &server, &["pane", "open", "api"]));
    assert!(
        text.contains("api: the pane closed before its CLI was ready."),
        "{text}"
    );

    // A window with no space for 1 more pane.
    let (sandbox, server) = session(&["api"]);
    server.raw(&["resize-window", "-t", "=shop:agents", "-x", "2", "-y", "2"]);
    let error = failure(&loopness(&sandbox, &server, &["pane", "open", "api"]));
    assert!(
        error.contains("no pane has the space for 1 more pane"),
        "{error}"
    );
}

#[test]
fn sc303_the_edges_of_position() {
    let (sandbox, server) = session(&["api", "web"]);
    let run = |args: &[&str]| loopness(&sandbox, &server, args);
    success(&run(&["pane", "open", "api", "web"]));
    assert_eq!(
        server.columns("shop"),
        names(&[&["architect"], &["api"], &["web"]])
    );
    let says = |args: &[&str], text: &str| {
        let output = success(&run(args));
        assert!(output.contains(text), "{args:?}: {output}");
    };
    let refuses = |args: &[&str], text: &str| {
        let error = failure(&run(args));
        assert!(error.contains(text), "{args:?}: {error}");
    };

    refuses(
        &["position", "db", "api"],
        "no pane of `db`. The agents with a pane: architect, api, web",
    );
    refuses(
        &["position", "api", "x", "1"],
        "the column and the row must be numbers",
    );
    refuses(
        &["position", "api", "2", "1", "1"],
        "give no argument, 2 agents, or an agent, a column and a row",
    );
    refuses(
        &["position", "api", "2", "9"],
        "Use a position that exists, or row 2 for the bottom of column 2",
    );
    refuses(
        &["position", "api", "5", "1"],
        "Use a column from 1 to 3, or column 4, row 1 for a new column",
    );
    says(
        &["position", "api", "api"],
        "Nothing to do: `api` and `api` are the same pane.",
    );
    says(
        &["position", "api", "2", "1"],
        "Nothing to do: `api` is at column 2, row 1 already.",
    );

    // In its own column: the pane moves 1 row at a time.
    success(&run(&["position", "web", "2", "2"]));
    says(
        &["position", "web", "2", "1"],
        "Done: `web` moved to column 2, row 1.",
    );
    assert_eq!(
        server.columns("shop"),
        names(&[&["architect"], &["web", "api"]])
    );
    says(
        &["position", "api", "2", "3"],
        "Nothing to do: `api` is the last pane of column 2 already.",
    );

    // A new column: from a column of 2 panes, then for a pane alone in its column.
    success(&run(&["position", "api", "3", "1"]));
    let widths: Vec<usize> = ["architect", "web", "api"]
        .iter()
        .map(|agent| server.size("shop", agent).0)
        .collect();
    assert_eq!(widths, [66, 66, 66], "the 3 columns get the same width");
    success(&run(&["position", "web", "4", "1"]));
    assert_eq!(
        server.columns("shop"),
        names(&[&["architect"], &["api"], &["web"]])
    );
    says(
        &["position", "web", "4", "1"],
        "Nothing to do: `web` is alone in the last column already.",
    );
    // With the board: the board keeps its part of the column of the Architect.
    server.raw(&[
        "resize-window",
        "-t",
        "=shop:agents",
        "-x",
        "260",
        "-y",
        "50",
    ]);
    success(&run(&["board", "pane", "open"]));
    success(&run(&["position", "web", "2", "2"]));
    says(&["position", "web", "3", "1"], "Done: `web` moved.");
    success(&run(&["board", "pane", "close"]));
    // The limit of the board. Each case first makes 3 columns of the same width, so the board gets
    // the same part of the Architect pane each time. In a window of 219 characters, the board gets
    // 23 characters of the new column 1. In a window of 220, it keeps exactly 24.
    let board_at = |width: &str| {
        server.raw(&[
            "resize-window",
            "-t",
            "=shop:agents",
            "-x",
            width,
            "-y",
            "50",
        ]);
        success(&run(&["position", "web", "2", "2"]));
        success(&run(&["position", "web", "3", "1"]));
        success(&run(&["board", "pane", "open"]));
        success(&run(&["position", "web", "2", "2"]));
    };
    board_at("219");
    refuses(
        &["position", "web", "3", "1"],
        "no space for column 3: the board needs 24 characters, and it gets 23",
    );
    success(&run(&["board", "pane", "close"]));
    board_at("220");
    says(&["position", "web", "3", "1"], "Done: `web` moved.");
    success(&run(&["board", "pane", "close"]));

    // A window with no space for 1 more column. At 122 characters, each column gets exactly 40.
    success(&run(&["position", "web", "2", "2"]));
    server.raw(&[
        "resize-window",
        "-t",
        "=shop:agents",
        "-x",
        "122",
        "-y",
        "50",
    ]);
    says(&["position", "web", "3", "1"], "Done: `web` moved.");
    success(&run(&["position", "web", "2", "2"]));
    server.raw(&[
        "resize-window",
        "-t",
        "=shop:agents",
        "-x",
        "110",
        "-y",
        "50",
    ]);
    refuses(
        &["position", "web", "3", "1"],
        "no space for column 3: each column gets 36 characters, and the minimum is 40",
    );
}

fn set_mode(path: &std::path::Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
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

#[test]
fn sc365_answers_of_tmux_with_the_wrong_form() {
    let (sandbox, server) = session(&["api"]);
    let terminal = common::Terminal::attach(&server, "shop", 120, 40);
    terminal.wait_for("agent=architect");
    // A tmux that gives a layout and a size of a client with the wrong form.
    let real = loopness::detect::program::find("tmux").unwrap();
    sandbox.fake(
        "tmux",
        &format!(
            "case \"$*\" in\n  *window_layout*|*client_width*) echo x; exit 0 ;;\nesac\nexec '{}' \"$@\"",
            real.display()
        ),
    );

    let output = loopness(&sandbox, &server, &["pane", "open", "api"]);
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(
        error.contains("tmux gave no layout for the window"),
        "{error}"
    );
    let output = loopness(&sandbox, &server, &["log", "--popup"]);
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(
        error.contains("tmux gave no size for the client"),
        "{error}"
    );
}

#[test]
fn sc625_the_config_files_of_grok_build_and_mistral_vibe() {
    let (sandbox, server) = session(&["api", "web"]);
    // The fake of Mistral Vibe keeps the variable of its rules, and the fake of Grok Build keeps its
    // arguments.
    let local = sandbox.path("home/.config/loopness/clis.toml");
    // Each fake shows the input line of Claude Code.
    let screen = "[clis.screen]\ninput = \"box\"\nprompt_mark = \"❯\"\n";
    sandbox.service_cli("web", "grok");
    write(&local, &(read(&local) + screen));
    write(&sandbox.path("work/shop/web/.fake-args"), "");
    let fake = format!(
        "{}/tests/fixtures/fake-claude.sh",
        env!("CARGO_MANIFEST_DIR")
    );
    sandbox.fake(
        "vibe",
        &format!(
            "printf '%s' \"$VIBE_TOOLS__BASH__ALLOWLIST_EXTRA\" > .rules\nexec '{fake}' \"$@\""
        ),
    );
    sandbox.cli_program("vibe", &sandbox.path("bin/vibe"));
    write(&local, &(read(&local) + screen));
    let config = sandbox.path("work/shop/.loopness/loopness.toml");
    let text = read(&config).replace("path = \"api\"\n", "path = \"api\"\ncli = \"vibe\"\n");
    write(&config, &text);
    let files = [
        (".vibe/config.toml", "[tools.bash]\ndenylist = [\"rm\"]\n"),
        (
            ".grok/config.toml",
            "[permission]\ndeny = [\"Bash(rm *)\"]\n",
        ),
    ];
    for (file, text) in files {
        write(&sandbox.path(&format!("work/shop/{file}")), text);
    }

    let answers = sandbox.path("answers.toml");
    write(&answers, "[project]\nname = \"shop\"\n");
    let answers = answers.to_str().unwrap();
    success(&loopness(
        &sandbox,
        &server,
        &["init", "--answers", answers],
    ));
    success(&loopness(&sandbox, &server, &["update"]));
    let text = success(&loopness(
        &sandbox,
        &server,
        &["pane", "open", "api", "web"],
    ));
    assert_eq!(text.matches("is ready").count(), 2, "{text}");

    let runtime = read(&config);
    assert!(runtime.contains("cli = \"vibe\"") && runtime.contains("cli = \"grok\""));
    for (file, text) in files {
        assert_eq!(read(&sandbox.path(&format!("work/shop/{file}"))), text);
        for folder in [
            "api",
            "web",
            ".loopness/the-architect",
            ".loopness/codereview",
        ] {
            let path = sandbox.path(&format!("work/shop/{folder}/{file}"));
            assert!(!path.exists(), "{}", path.display());
        }
    }
    let rules: Vec<String> =
        serde_json::from_str(&read(&sandbox.path("work/shop/api/.rules"))).unwrap();
    assert!(rules.contains(&"loopness exec".to_string()), "{rules:?}");
    let args = read(&sandbox.path("work/shop/web/.fake-args"));
    assert!(args.contains("--allow Bash(loopness exec *)"), "{args}");
}
