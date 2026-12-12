//! The scenarios of `docs/scenarios/buttons.md` with tmux (SC127 is in `tests/dialog.rs`). A click
//! test needs tmux 3.7 or newer. With an older tmux, it stops with a note, and SC119 tests the
//! fallback.
#![cfg(unix)]

mod common;

use common::{Sandbox, Terminal, TmuxServer, write};
use loopness::detect::program::version_at_least;
use loopness::mux::{Mux, PaneId};
use std::process::{Command, Output};
use std::thread::sleep;
use std::time::{Duration, Instant};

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

/// True when the tmux on the PATH has the buttons. Else the test tells it and checks nothing.
fn buttons_tmux() -> bool {
    let output = Command::new("tmux")
        .arg("-V")
        .output()
        .expect("run tmux -V");
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let ok = version_at_least(version.trim_start_matches("tmux "), "3.7");
    if !ok {
        eprintln!(
            "note: {version} is older than 3.7, so this test checks nothing. SC119 tests the fallback."
        );
    }
    ok
}

/// The project `shop` with the services, its session, and a terminal of `width` x `height` that
/// shows it.
fn session(services: &[&str], width: usize, height: usize) -> (Sandbox, TmuxServer, Terminal) {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", services);
    write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
    let server = TmuxServer::new();
    success(&loopness(&sandbox, &server, &["--no-attach"]));
    // The buttons of the agent panes, with no board: SC161 checks the buttons of the board.
    success(&loopness(&sandbox, &server, &["board", "pane", "close"]));
    let terminal = Terminal::attach(&server, "shop", width, height);
    (sandbox, server, terminal)
}

fn loopness(sandbox: &Sandbox, server: &TmuxServer, args: &[&str]) -> Output {
    sandbox.session(server, "work/shop", args)
}

/// The left edge, the title row, the width and the height of the pane of `agent`.
fn pane(server: &TmuxServer, agent: &str) -> (usize, usize, usize, usize) {
    let panes = server.tmux.panes("shop", &["@loopness-agent"]).unwrap();
    let pane = panes
        .iter()
        .find(|pane| pane.options[0] == agent)
        .unwrap_or_else(|| panic!("no pane of {agent}"));
    // The title line is the row above the pane: its row, from 1, is the top of the pane, from 0.
    (pane.left, pane.top, pane.width, pane.height)
}

/// The column and the row of a button of the pane of `agent`. The title line starts 2 cells after
/// the left edge of the pane, with 1 space. Each button is 3 cells: its padding, its colored cell
/// and its padding. The move button ends 4 cells before the right edge.
fn button(server: &TmuxServer, agent: &str, action: &str) -> (usize, usize) {
    let (left, row, width, _) = pane(server, agent);
    let column = match action {
        "close" => left + 5,
        "minimize" => left + 8,
        "zoom" => left + 11,
        "move" => left + width - 4,
        other => panic!("no button {other}"),
    };
    (column, row)
}

fn click(terminal: &Terminal, server: &TmuxServer, agent: &str, action: &str) {
    let (x, y) = button(server, agent, action);
    terminal.click(x, y);
}

fn pane_id(server: &TmuxServer, agent: &str) -> PaneId {
    let panes = server.tmux.panes("shop", &["@loopness-agent"]).unwrap();
    panes
        .into_iter()
        .find(|pane| pane.options[0] == agent)
        .unwrap_or_else(|| panic!("no pane of {agent}"))
        .id
}

fn agents(server: &TmuxServer) -> Vec<String> {
    server
        .tmux
        .panes("shop", &["@loopness-agent"])
        .map(|panes| {
            panes
                .into_iter()
                .map(|pane| pane.options[0].clone())
                .collect()
        })
        .unwrap_or_default()
}

/// Wait up to 10 seconds until `done` is true.
fn until(what: &str, done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(10), "no {what}");
        sleep(Duration::from_millis(50));
    }
}

/// The process ID of the program in a popup of the server: a child of the server.
fn popup_process(server: &TmuxServer) -> String {
    let server_pid = server.raw(&["display-message", "-p", "-t", "=shop:", "#{pid}"]);
    let start = Instant::now();
    loop {
        let output = Command::new("ps")
            .args(["-A", "-o", "pid=,ppid=,command="])
            .output()
            .expect("run ps");
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        let found = text.lines().find_map(|line| {
            let mut fields = line.split_whitespace();
            let (pid, ppid) = (fields.next()?, fields.next()?);
            let command: Vec<&str> = fields.collect();
            (ppid == server_pid && command.get(1) == Some(&"popup")).then(|| pid.to_string())
        });
        if let Some(pid) = found {
            return pid;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "no popup process"
        );
        sleep(Duration::from_millis(50));
    }
}

fn zoomed(server: &TmuxServer) -> bool {
    server.raw(&[
        "display-message",
        "-p",
        "-t",
        "=shop:",
        "#{window_zoomed_flag}",
    ]) == "1"
}

#[test]
fn sc118_the_title_line_with_buttons() {
    if !buttons_tmux() {
        return;
    }
    let (sandbox, server, _terminal) = session(&["api"], 200, 50);
    success(&loopness(&sandbox, &server, &["pane", "open", "api"]));

    let title = |agent: &str| {
        let id = pane_id(&server, agent);
        server.raw(&[
            "display-message",
            "-p",
            "-t",
            &id.0,
            "#{E:pane-border-format}",
        ])
    };
    let api = title("api");
    for control in 0..4 {
        assert!(api.contains(&format!("range=control|{control}")), "{api}");
    }
    let architect = title("architect");
    for control in 0..3 {
        assert!(
            architect.contains(&format!("range=control|{control}")),
            "{architect}"
        );
    }
    assert!(!architect.contains("range=control|3"), "{architect}");
    let keys = server.raw(&["list-keys", "-T", "root"]);
    for (control, action) in ["close", "minimize", "zoom", "move"].iter().enumerate() {
        let line = keys
            .lines()
            .find(|line| line.contains(&format!("MouseDown1Control{control} ")))
            .unwrap_or_else(|| panic!("{keys}"));
        assert!(
            line.contains(&format!(
                "button {action} '#{{pane_id}}' '#{{client_name}}'"
            )),
            "{line}"
        );
    }
}

#[test]
fn sc119_an_older_tmux() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api"]);
    write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
    let real = loopness::detect::program::find("tmux").expect("tmux on the PATH");
    sandbox.fake(
        "tmux",
        &format!(
            "for arg in \"$@\"; do [ \"$arg\" = -V ] && {{ printf 'tmux 3.6\\n'; exit 0; }}; done\nexec {} \"$@\"",
            real.display()
        ),
    );
    let server = TmuxServer::new();
    success(&loopness(&sandbox, &server, &["--no-attach"]));
    server.raw(&[
        "resize-window",
        "-t",
        "=shop:agents",
        "-x",
        "100",
        "-y",
        "50",
    ]);
    success(&loopness(&sandbox, &server, &["pane", "open", "api"]));

    let format = server.raw(&[
        "show-options",
        "-w",
        "-v",
        "-t",
        "=shop:agents",
        "pane-border-format",
    ]);
    assert!(!format.contains("range=control"), "{format}");
    assert!(!server.raw(&["list-keys", "-T", "root"]).contains("button"));

    let before = pane(&server, "api").3;
    success(&loopness(&sandbox, &server, &["pane", "minimize", "api"]));
    assert_eq!(pane(&server, "api").3, 1);
    success(&loopness(&sandbox, &server, &["pane", "minimize", "api"]));
    assert_eq!(pane(&server, "api").3, before);
    success(&loopness(&sandbox, &server, &["pane", "zoom", "api"]));
    assert!(zoomed(&server));
    success(&loopness(&sandbox, &server, &["pane", "zoom", "api"]));
    assert!(!zoomed(&server));
}

#[test]
fn sc120_close_a_pane_with_its_button() {
    if !buttons_tmux() {
        return;
    }
    let (sandbox, server, terminal) = session(&["api"], 200, 50);
    success(&loopness(&sandbox, &server, &["pane", "open", "api"]));
    // A default shell that does not run the command, as nushell does with a command of sh.
    server.raw(&["set-option", "-g", "default-shell", "/usr/bin/false"]);

    click(&terminal, &server, "api", "close");
    terminal.wait_for("Close api?");
    terminal.keys(&["Escape"]);
    terminal.keys(&["C-c"]);
    terminal.click(2, 2);
    terminal.click_text("Close api?", "Close api?");
    sleep(Duration::from_millis(500));
    assert!(
        terminal.screen().contains("Close api?"),
        "{}",
        terminal.screen()
    );
    terminal.click_text(" No ", "No");
    terminal.wait_gone("Close api?");
    assert_eq!(agents(&server), ["architect", "api"]);

    click(&terminal, &server, "api", "close");
    terminal.click_text(" Yes ", "Yes");
    until("close of api", || agents(&server) == ["architect"]);
}

#[test]
fn sc121_close_a_busy_pane() {
    if !buttons_tmux() {
        return;
    }
    let (sandbox, server, terminal) = session(&["api"], 200, 50);
    success(&loopness(&sandbox, &server, &["pane", "open", "api"]));
    let id = pane_id(&server, "api");
    server
        .tmux
        .set_pane_option(&id, "@loopness-state", "busy")
        .unwrap();

    click(&terminal, &server, "api", "close");

    terminal.wait_for("api is busy. Stop its work and close the pane?");
    terminal.keys(&["y"]);
    until("close of api", || agents(&server) == ["architect"]);
}

#[test]
fn sc122_the_close_button_of_the_architect() {
    if !buttons_tmux() {
        return;
    }
    let (sandbox, server, terminal) = session(&["api"], 200, 50);
    success(&loopness(&sandbox, &server, &["pane", "open", "api"]));
    let id = pane_id(&server, "api");
    server
        .tmux
        .set_pane_option(&id, "@loopness-state", "busy")
        .unwrap();

    click(&terminal, &server, "architect", "close");

    terminal.wait_for("Close the full session shop?");
    terminal.wait_for("1 agent works now, and its work stops: api.");
    terminal.click_text(" Yes ", "Yes");
    until("end of the session", || {
        !server.tmux.has_session("shop").unwrap()
    });
    // The button writes the log line after the end of the session.
    until("log line", || {
        std::fs::read_to_string(sandbox.path("work/shop/.loopness/state/loop.log"))
            .unwrap_or_default()
            .contains("\tthe session shop stopped with the close button of the Architect\n")
    });
}

#[test]
fn sc123_minimize() {
    if !buttons_tmux() {
        return;
    }
    let (sandbox, server, terminal) = session(&["api", "web"], 100, 50);
    success(&loopness(
        &sandbox,
        &server,
        &["pane", "open", "api", "web"],
    ));
    assert_eq!(server.columns("shop"), [["architect", "api", "web"]]);
    let height = |agent: &str| pane(&server, agent).3;
    let (api, ratio) = (
        height("api"),
        height("architect") as f64 / height("web") as f64,
    );

    click(&terminal, &server, "api", "minimize");
    until("minimize of api", || height("api") == 1);
    let now = height("architect") as f64 / height("web") as f64;
    assert!(
        (now - ratio).abs() < 0.1,
        "the ratio was {ratio}, and it is {now}"
    );
    click(&terminal, &server, "api", "minimize");
    until("the height of api from before", || height("api") == api);

    success(&loopness(&sandbox, &server, &["pane", "minimize", "api"]));
    assert_eq!(height("api"), 1);
    success(&loopness(&sandbox, &server, &["pane", "minimize", "api"]));
    assert_eq!(height("api"), api);

    // The minimize button of a zoomed pane ends the zoom first.
    success(&loopness(&sandbox, &server, &["pane", "zoom", "api"]));
    click(&terminal, &server, "api", "minimize");
    until("minimize of the zoomed api", || {
        !zoomed(&server) && height("api") == 1
    });
}

#[test]
fn sc124_a_refusal() {
    if !buttons_tmux() {
        return;
    }
    let (sandbox, server, terminal) = session(&["api"], 200, 50);
    success(&loopness(&sandbox, &server, &["pane", "open", "api"]));
    let before = (pane(&server, "architect"), pane(&server, "api"));

    click(&terminal, &server, "api", "minimize");

    terminal.wait_for("Minimize is not permitted");
    terminal.wait_for("The pane of api is the only pane in its column.");
    terminal.keys(&["Enter"]);
    terminal.wait_gone("Minimize is not permitted");
    assert_eq!((pane(&server, "architect"), pane(&server, "api")), before);
}

#[test]
fn sc125_zoom() {
    if !buttons_tmux() {
        return;
    }
    let (sandbox, server, terminal) = session(&["api"], 200, 50);
    success(&loopness(&sandbox, &server, &["pane", "open", "api"]));

    click(&terminal, &server, "api", "zoom");
    until("zoom", || zoomed(&server));
    // In the zoom, the pane fills the window: its buttons are at the left edge.
    click(&terminal, &server, "api", "zoom");
    until("end of the zoom", || !zoomed(&server));

    success(&loopness(&sandbox, &server, &["pane", "zoom", "api"]));
    assert!(zoomed(&server));
    success(&loopness(&sandbox, &server, &["pane", "zoom", "api"]));
    assert!(!zoomed(&server));
}

#[test]
fn sc126_the_move_map() {
    if !buttons_tmux() {
        return;
    }
    let (sandbox, server, terminal) = session(&["api", "web", "worker"], 200, 50);
    success(&loopness(
        &sandbox,
        &server,
        &["pane", "open", "api", "web"],
    ));
    assert_eq!(server.columns("shop"), [["architect"], ["api"], ["web"]]);

    click(&terminal, &server, "api", "move");
    terminal.wait_for("Move api");
    terminal.wait_for("+ new column");
    // The Architect is not a place.
    terminal.click_text("+ new column", "architect");
    sleep(Duration::from_millis(500));
    assert!(
        terminal.screen().contains("Move api"),
        "{}",
        terminal.screen()
    );
    terminal.click_text("Cancel", "Cancel");
    terminal.wait_gone("Move api");
    assert_eq!(server.columns("shop"), [["architect"], ["api"], ["web"]]);

    // A signal stops the program of the map, and tmux gives its number: no pane moves. The
    // signal 12 (SIGUSR2 on Linux, SIGSYS on macOS) ends a program, and Rust does not catch it.
    click(&terminal, &server, "api", "move");
    terminal.wait_for("Move api");
    let pid = popup_process(&server);
    Command::new("kill")
        .args(["-12", &pid])
        .status()
        .expect("run kill");
    terminal.wait_gone("Move api");
    sleep(Duration::from_millis(500));
    assert_eq!(server.columns("shop"), [["architect"], ["api"], ["web"]]);

    click(&terminal, &server, "api", "move");
    // The first row of the map has the Architect, api, web and "+ new column".
    terminal.click_text("+ new column", "web");
    until("swap of api and web", || {
        server.columns("shop") == [["architect"], ["web"], ["api"]]
    });

    click(&terminal, &server, "api", "move");
    terminal.click_text("+ bottom", "+ bottom");
    until("move of api", || {
        server.columns("shop") == [vec!["architect", "api"], vec!["web"]]
    });

    // The move button of a zoomed pane ends the zoom first, and Cancel gives it back.
    success(&loopness(&sandbox, &server, &["pane", "zoom", "api"]));
    click(&terminal, &server, "api", "move");
    terminal.wait_for("Move api");
    assert!(!zoomed(&server));
    terminal.click_text("Cancel", "Cancel");
    until("the zoom from before", || zoomed(&server));
    success(&loopness(&sandbox, &server, &["pane", "zoom", "api"]));

    // The panes change while the map is open: the click gives a refusal, and no pane moves.
    click(&terminal, &server, "api", "move");
    terminal.wait_for("Move api");
    success(&loopness(&sandbox, &server, &["pane", "open", "worker"]));
    let before = server.columns("shop");
    terminal.click_text("+ new column", "+ new column");
    terminal.wait_for("Move is not permitted");
    terminal.wait_for("changed while the map was open");
    terminal.keys(&["Enter"]);
    terminal.wait_gone("Move is not permitted");
    assert_eq!(server.columns("shop"), before);
}

#[test]
fn sc128_the_program_of_a_popup() {
    let server = TmuxServer::new();
    let folder = tempfile::TempDir::new().unwrap();
    let popup = r#"{"kind":"question","question":"Close api?","detail":""}"#;
    let data: String = popup.bytes().map(|byte| format!("{byte:02x}")).collect();
    let script = format!(
        "stty -a > before; '{}' popup {data}; echo $? > code; stty -a > after; sleep 60",
        env!("CARGO_BIN_EXE_loopness")
    );
    let dir = folder.path().to_string_lossy().into_owned();
    server.raw(&[
        "new-session",
        "-d",
        "-s",
        "p",
        "-x",
        "80",
        "-y",
        "20",
        "-c",
        &dir,
        "sh",
        "-c",
        &script,
    ]);
    let pane = PaneId("=p:".to_string());
    common::wait_for(&server.tmux, &pane, "Close api?");

    // C-s (XOFF) stops the output of a terminal with flow control.
    server.raw(&["send-keys", "-t", "=p:", "C-s"]);
    server.raw(&["send-keys", "-t", "=p:", "y"]);

    let code = folder.path().join("code");
    until("the end of the popup program", || code.is_file());
    sleep(Duration::from_millis(200));
    assert_eq!(common::read(&code).trim(), "100");
    // The terminal has its settings back. (macOS also sets the state bit PENDIN, which is not a
    // setting.)
    let settings = |file: &str| -> Vec<String> {
        let text = common::read(&folder.path().join(file));
        let words: Vec<&str> = text.split_whitespace().collect();
        ["icanon", "echo", "isig", "ixon"]
            .iter()
            .map(|flag| {
                let on = words.contains(flag);
                assert!(
                    on || words.contains(&format!("-{flag}").as_str()),
                    "{flag}: {text}"
                );
                format!("{flag}={on}")
            })
            .collect()
    };
    assert_eq!(settings("after"), settings("before"));
    assert!(settings("before").contains(&"icanon=true".to_string()));
}
