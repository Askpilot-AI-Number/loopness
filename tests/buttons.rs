//! The scenarios of `docs/scenarios/buttons.md` with tmux (SC127 is in `tests/dialog.rs`). A click
//! test needs tmux 3.7 or newer. With an older tmux, it stops with a note, and SC119 tests the
//! fallback.
#![cfg(unix)]

mod common;

use common::{Mode, PROGRAM, Sandbox, Terminal, TmuxServer, wait_for, write};
use loopness::detect::program::version_at_least;
use loopness::mux::{Mux, PaneId};
use loopness::process;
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
    let output = process::output(Command::new("tmux").arg("-V")).expect("run tmux -V");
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
    sandbox.session_as(server, "work/shop", "architect", args)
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
        let output = process::output(Command::new("ps").args(["-A", "-o", "pid=,ppid=,command="]))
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
    // The colors of the window buttons of macOS: close red, minimize yellow, zoom green, and move
    // blue.
    for (control, color) in ["#ff5f57", "#febc2e", "#28c840", "#0a84ff"]
        .iter()
        .enumerate()
    {
        assert!(
            api.contains(&format!("range=control|{control}]#[fg={color}]")),
            "{api}"
        );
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
    // The popup has the width of the question, 64 cells, in the border of tmux.
    let screen = terminal.screen();
    let top = screen
        .lines()
        .find(|line| line.contains('╭') && line.contains('╮'))
        .unwrap_or_else(|| panic!("no border of the popup: {screen}"));
    let border: String = top
        .chars()
        .skip_while(|cell| *cell != '╭')
        .skip(1)
        .take_while(|cell| *cell != '╮')
        .collect();
    assert_eq!(border, "─".repeat(64), "{screen}");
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

    let text = success(&loopness(&sandbox, &server, &["pane", "zoom", "api"]));
    assert!(zoomed(&server));
    assert!(
        text.starts_with("api: the pane fills the window."),
        "{text}"
    );
    let text = success(&loopness(&sandbox, &server, &["pane", "zoom", "api"]));
    assert!(!zoomed(&server));
    assert_eq!(text, "api: the zoom ended.\n");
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
    process::status(Command::new("kill").args(["-12", &pid])).expect("run kill");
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
        "stty -a > before; {}={} '{}' popup {data}; echo $? > code; stty -a > after; sleep 60",
        PROGRAM.0,
        PROGRAM.1,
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

#[test]
fn sc343_the_other_answers_and_tooltips_of_the_buttons() {
    if !buttons_tmux() {
        return;
    }
    let (sandbox, server, terminal) = session(&["api", "web"], 200, 50);
    success(&loopness(
        &sandbox,
        &server,
        &["pane", "open", "api", "web"],
    ));
    let client = server.raw(&["list-clients", "-F", "#{client_name}"]);
    let client = client.trim().to_string();
    let api = pane_id(&server, "api");
    let hidden = |command: &str, action: &str, pane: &PaneId| {
        success(&sandbox.session_program(
            &server,
            "work/shop",
            &[command, action, &pane.0, &client],
        ));
    };
    // In a session, a job of the tmux server runs a button. Its popup waits for an answer, so the
    // test starts it with no wait, answers, then waits for its end. `TMPDIR`: the folder of the
    // temporary data file of a long popup.
    let button_in = |action: &str, pane: &PaneId, temporary: &std::path::Path| {
        process::start(
            sandbox
                .command(env!("CARGO_BIN_EXE_loopness"))
                .current_dir(sandbox.path("work/shop"))
                .env("LOOPNESS_TMUX_SOCKET", &server.name)
                .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
                .env("TMPDIR", temporary)
                .env(PROGRAM.0, PROGRAM.1)
                .args(["button", action, &pane.0, &client])
                .stdin(std::process::Stdio::null()),
        )
        .expect("run loopness button")
    };
    let temporary = std::env::temp_dir();
    let button = |action: &str, pane: &PaneId| button_in(action, pane, &temporary);
    let ended = |mut child: std::process::Child| {
        assert!(child.wait().unwrap().success());
    };
    // The tooltips of the move button, the clear button, the log button and the back button: with
    // no board pane, the message line of the client shows them.
    for (action, text) in [
        ("move", "Move the pane of api: click a place on the map."),
        ("clear-board", "Remove each task of the board."),
        ("log", "Show the loop log of this session."),
        ("back", "Show the window of the agents again."),
    ] {
        hidden("tooltip", action, &api);
        terminal.wait_for(text);
    }

    // 2 agents work: the question of the close button of the Architect names both, and No keeps
    // the session.
    for agent in ["api", "web"] {
        server
            .tmux
            .set_pane_option(&pane_id(&server, agent), "@loopness-state", "busy")
            .unwrap();
    }
    click(&terminal, &server, "architect", "close");
    terminal.wait_for("2 agents work now, and their work stops: api, web.");
    terminal.click_text(" No ", "No");
    terminal.wait_gone("Close the full session shop?");
    assert!(server.tmux.has_session("shop").unwrap());
    // No to the question of the clear button keeps the tasks.
    success(&loopness(
        &sandbox,
        &server,
        &["board", "add", "api", "A task"],
    ));
    let board = sandbox.path("work/shop/.loopness/state/board.json");
    let tasks = std::fs::read_to_string(&board).unwrap();
    let child = button("clear-board", &api);
    terminal.wait_for("Remove each task of the board?");
    terminal.click_text(" No ", "No");
    terminal.wait_gone("Remove each task of the board?");
    ended(child);
    assert_eq!(std::fs::read_to_string(&board).unwrap(), tasks);
    // Yes clears the board, and the message counts 1 task.
    let child = button("clear-board", &api);
    terminal.wait_for("Remove each task of the board?");
    terminal.click_text(" Yes ", "Yes");
    terminal.wait_for("The board is clear: 1 task moved to the archive.");
    ended(child);
    // A folder of the project with a tab: tmux gives more facts than the button reads.
    let root = server.raw(&["show-options", "-v", "-t", "shop", "@loopness-root"]);
    server.raw(&["set-option", "-t", "shop", "@loopness-root", "/a\tb"]);
    let child = button("zoom", &api);
    terminal.wait_for("Zoom is not permitted");
    terminal.wait_for("Tmux gave no facts for the pane");
    terminal.click_text(" OK ", "OK");
    terminal.wait_gone("Zoom is not permitted");
    ended(child);
    // A refusal that is longer than 8,000 hex digits goes through a temporary file. When the
    // folder cannot take the file, no popup shows, and the button ends.
    let long = format!("/a\t{}", "x".repeat(5000));
    server.raw(&["set-option", "-t", "shop", "@loopness-root", &long]);
    let locked = sandbox.path("locked");
    std::fs::create_dir_all(&locked).unwrap();
    let mode = Mode::set(&locked, 0o555, 0o755);
    ended(button_in("zoom", &api, &locked));
    drop(mode);
    sleep(Duration::from_millis(500));
    assert!(!terminal.screen().contains("Zoom is not permitted"));
    server.raw(&["set-option", "-t", "shop", "@loopness-root", root.trim()]);

    // Back in the window of a lead whose box is gone shows the window of the agents.
    success(&loopness(&sandbox, &server, &["reviewer", "open", "api"]));
    let review_box = || {
        server
            .tmux
            .panes("shop", &["@loopness-agent", "@loopness-box"])
            .unwrap()
            .into_iter()
            .find(|pane| pane.options[0] == "codereview-api" && pane.options[1] == "1")
    };
    until("the review box", || review_box().is_some());
    let lead = server
        .tmux
        .panes("shop", &["@loopness-agent", "@loopness-box"])
        .unwrap()
        .into_iter()
        .find(|pane| pane.options[0] == "codereview-api" && pane.options[1] != "1")
        .expect("the pane of the lead")
        .id;
    server.raw(&["kill-pane", "-t", &review_box().unwrap().id.0]);
    server.raw(&["select-window", "-t", "=shop:codereview-api"]);
    hidden("button", "back", &lead);
    until("the window of the agents", || {
        server
            .raw(&["display", "-p", "-t", "=shop:", "#{window_name}"])
            .trim()
            == "agents"
    });
    // The close button of a review box: a question, then the reviewer closes.
    success(&loopness(&sandbox, &server, &["reviewer", "open", "web"]));
    let web_box = || {
        server
            .tmux
            .panes("shop", &["@loopness-agent", "@loopness-box"])
            .unwrap()
            .into_iter()
            .find(|pane| pane.options[0] == "codereview-web" && pane.options[1] == "1")
    };
    until("the review box of web", || web_box().is_some());
    // No keeps the reviewer, and Yes closes it.
    let child = button("close", &web_box().unwrap().id);
    terminal.wait_for("Close the reviewer codereview-web?");
    terminal.click_text(" No ", "No");
    terminal.wait_gone("Close the reviewer codereview-web?");
    ended(child);
    assert!(web_box().is_some());
    let child = button("close", &web_box().unwrap().id);
    terminal.wait_for("Close the reviewer codereview-web?");
    terminal.click_text(" Yes ", "Yes");
    until("the end of the reviewer of web", || web_box().is_none());
    ended(child);
}

/// The session `shop` with the panes of the Architect, `api` and the board, and a terminal that
/// shows it.
fn board_session() -> (Sandbox, TmuxServer, Terminal) {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api"]);
    write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
    let server = TmuxServer::new();
    success(&loopness(&sandbox, &server, &["--no-attach"]));
    success(&loopness(&sandbox, &server, &["pane", "open", "api"]));
    let terminal = Terminal::attach(&server, "shop", 200, 50);
    terminal.settled(&server, "shop");
    (sandbox, server, terminal)
}

/// `board_session` with the reviewer `codereview-api` and its part `tests` in hidden windows, and
/// the panes of `api`, the lead and the part wait for a person. The last value is the part.
fn three_wait() -> (Sandbox, TmuxServer, Terminal, PaneId) {
    let (sandbox, server, terminal) = board_session();
    // The window of the part comes before the window of the lead: tmux gives the panes in that
    // order, and the popup in the order of the row texts.
    let part = PaneId(server.raw(&[
        "new-window",
        "-d",
        "-P",
        "-F",
        "#{pane_id}",
        "-t",
        "=shop",
        "-n",
        "codereview-api-tests",
        "/bin/sleep 600",
    ]));
    for (option, value) in [
        ("@loopness-agent", "codereview-api-tests"),
        ("@loopness-review-part", "tests"),
        ("@loopness-review-lead", "codereview-api"),
    ] {
        server.tmux.set_pane_option(&part, option, value).unwrap();
    }
    open_reviewer(&sandbox, &server);
    for pane in [&pane_id(&server, "api"), &lead_id(&server), &part] {
        waits(&server, pane, true);
    }
    until("3 on the icon", || icon(&server).contains(" 3 "));
    terminal.settled(&server, "shop");
    (sandbox, server, terminal, part)
}

/// Open the reviewer `codereview-api`, and wait until its review box has the height of its 1 row: the
/// box fits its height after the open, and the board then gets a new size.
fn open_reviewer(sandbox: &Sandbox, server: &TmuxServer) {
    success(&loopness(sandbox, server, &["reviewer", "open", "api"]));
    until("the height of the review box", || {
        let panes = server.tmux.panes("shop", &["@loopness-box"]).unwrap();
        panes
            .iter()
            .any(|pane| pane.options[0] == "1" && pane.height == 1)
    });
}

/// The pane of the lead of `codereview-api`: not its review box.
fn lead_id(server: &TmuxServer) -> PaneId {
    server
        .tmux
        .panes("shop", &["@loopness-agent", "@loopness-box"])
        .unwrap()
        .into_iter()
        .find(|pane| pane.options[0] == "codereview-api" && pane.options[1] != "1")
        .expect("the pane of the lead")
        .id
}

/// Set or remove the waiting mark of a pane, as the hook program of its CLI does.
fn waits(server: &TmuxServer, pane: &PaneId, waits: bool) {
    let change = if waits { "-p" } else { "-pu" };
    let mut args = vec!["set-option", change, "-t", &pane.0, "@loopness-waiting"];
    args.extend(waits.then_some("1"));
    server.raw(&args);
}

fn board(server: &TmuxServer) -> loopness::mux::PaneInfo {
    let panes = server.tmux.panes("shop", &["@loopness-board"]).unwrap();
    panes
        .into_iter()
        .find(|pane| pane.options[0] == "1")
        .expect("the board pane")
}

/// The title line of a pane, with its styles.
fn title_line(server: &TmuxServer, pane: &PaneId) -> String {
    server.raw(&[
        "display-message",
        "-p",
        "-t",
        &pane.0,
        "#{E:pane-border-format}",
    ])
}

/// The right end of the title line of the board pane.
fn icon(server: &TmuxServer) -> String {
    let title = title_line(server, &board(server).id);
    let (_, right) = title.split_once("#[align=right]").expect("a right end");
    right.to_string()
}

/// The column and the row of the number of the icon: 1 digit, 1 space, 1 space of the title line
/// and 2 lines of the border are at the right end.
fn icon_place(server: &TmuxServer) -> (usize, usize) {
    let board = board(server);
    (board.left + board.width - 4, board.top)
}

fn click_icon(server: &TmuxServer, terminal: &Terminal) {
    let (x, y) = icon_place(server);
    terminal.click(x, y);
}

/// The active pane of the window that the client shows.
fn active_pane(server: &TmuxServer) -> String {
    server.raw(&["display-message", "-p", "-t", "=shop:", "#{pane_id}"])
}

/// The icon with the number 0: white on grey, and not bold.
const GREY_ICON: &str = "#[range=control|7]#[fg=#ffffff]#[bg=#585858] 0 #[norange]";

#[test]
fn sc538_the_icon_with_no_pane_that_waits() {
    if !buttons_tmux() {
        return;
    }
    let (sandbox, server, terminal) = board_session();
    open_reviewer(&sandbox, &server);
    terminal.settled(&server, "shop");

    let shown = icon(&server);
    assert!(shown.contains(GREY_ICON), "{shown}");
    // The place on the screen: the number, 2 spaces and 2 lines of the border end the title line.
    let (x, y) = icon_place(&server);
    let screen = terminal.screen();
    let row: Vec<char> = screen.lines().nth(y - 1).unwrap().chars().collect();
    let end: String = row[x - 2..x + 4].iter().collect();
    assert_eq!(end, " 0  ══", "{screen}");
    // The colors on the screen: white on grey.
    let colors = terminal.screen_with_colors();
    let row = colors.lines().nth(y - 1).unwrap();
    assert!(
        row.contains("38;2;255;255;255m\x1b[48;2;88;88;88m 0 "),
        "{row:?}"
    );
    // Each other pane has no icon: also the lead in its hidden window.
    let own = board(&server).id;
    let panes = server.tmux.panes("shop", &[]).unwrap();
    assert_eq!(panes.len(), 5, "{panes:?}");
    for pane in panes.iter().filter(|pane| pane.id != own) {
        let title = title_line(&server, &pane.id);
        assert!(!title.contains("range=control|7"), "{title}");
    }
    let keys = server.raw(&["list-keys", "-T", "root"]);
    for (key, command) in [("MouseDown1", "button"), ("MouseDown3", "tooltip")] {
        let line = keys
            .lines()
            .find(|line| line.contains(&format!("{key}Control7 ")))
            .unwrap_or_else(|| panic!("{keys}"));
        assert!(line.contains(&format!("{command} needs-you ")), "{line}");
    }
    // The board reads its size with `stty size` at a pass, 1 time each 0.5 seconds or less often. This
    // `stty` writes its pane and its arguments into a log: the review box uses `stty` too.
    let log = sandbox.path("stty.log");
    let real = loopness::detect::program::find("stty").expect("the tests need stty");
    sandbox.fake(
        "stty",
        &format!(
            "echo \"$TMUX_PANE $*\" >> '{}'\nexec '{}' \"$@\"",
            log.display(),
            real.display()
        ),
    );
    let passes = || {
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        let line = format!("{} size", own.0);
        text.lines().filter(|read| *read == line).count()
    };
    // Nothing changes: the client gets no output for 3 seconds, more than 1 period of the board. The
    // full frames after the new size of the board come first (3 seconds).
    let written = || server.raw(&["list-clients", "-F", "#{client_written}"]);
    let start = Instant::now();
    let (mut bytes, mut since, mut before) = (written(), Instant::now(), passes());
    while since.elapsed() < Duration::from_secs(3) {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "the client gets output with no end"
        );
        sleep(Duration::from_millis(100));
        let now = written();
        if now != bytes {
            (bytes, since, before) = (now, Instant::now(), passes());
        }
    }
    // In these 3 seconds, the board waits the rest of its period of 2 seconds between 2 passes: 1 or
    // 2 passes. A board that does not wait reads its size 5 times or more.
    let count = passes() - before;
    assert!((1..=3).contains(&count), "{count} passes in 3 seconds");
}

#[test]
fn sc539_a_pane_waits() {
    if !buttons_tmux() {
        return;
    }
    let (_sandbox, server, terminal) = board_session();
    let api = pane_id(&server, "api");
    let own = board(&server);
    // The time just after a read of the panes: the board wrote its number over the 9. The next
    // read comes a full period later.
    let after_a_read = || {
        server
            .tmux
            .set_pane_option(&own.id, "@loopness-needs-you", "9")
            .unwrap();
        until("a new number", || !icon(&server).contains(" 9 "));
    };
    let in_time = |start: Instant, text: &str| {
        until(text, || icon(&server).contains(text));
        let time = start.elapsed();
        assert!(time <= Duration::from_secs(3), "{time:?}: {text}");
    };

    after_a_read();
    waits(&server, &api, true);
    let start = Instant::now();
    // A movement of the mouse on the board between 2 reads does not make the next read later.
    sleep(Duration::from_millis(1700));
    terminal.motion(own.left + 10, own.top + 5);

    in_time(
        start,
        "#[range=control|7]#[fg=#ffffff]#[bg=#ff0000]#[bold] 1 #[norange]",
    );
    let (_, y) = icon_place(&server);
    until("the red icon on the screen", || {
        let colors = terminal.screen_with_colors();
        let row = colors.lines().nth(y - 1).unwrap_or_default().to_string();
        row.contains("\x1b[1m\x1b[38;2;255;255;255m\x1b[48;2;255;0;0m 1 ")
    });

    after_a_read();
    waits(&server, &api, false);

    in_time(Instant::now(), GREY_ICON);
}

#[test]
fn sc540_the_panes_of_the_hidden_windows_count() {
    if !buttons_tmux() {
        return;
    }
    let (sandbox, server, _terminal, part) = three_wait();
    // A task that waits for the person, and an agent pane of a different session that waits.
    success(&loopness(
        &sandbox,
        &server,
        &["board", "add", "api", "Choose", "--status", "you"],
    ));
    let other = PaneId(server.raw(&[
        "new-session",
        "-d",
        "-P",
        "-F",
        "#{pane_id}",
        "-s",
        "shop-fix",
        "/bin/sleep 600",
    ]));
    let set = |pane: &PaneId, name: &str, value: &str| {
        server.tmux.set_pane_option(pane, name, value).unwrap();
    };
    set(&other, "@loopness-agent", "web");
    waits(&server, &other, true);
    let own = board(&server).id;
    // The next write of the board has the number again.
    let written = || {
        set(&own, "@loopness-needs-you", "9");
        until("a new number", || !icon(&server).contains(" 9 "));
        icon(&server)
    };
    let shown = written();
    assert!(shown.contains(" 3 "), "{shown}");

    // The program of the part ends, and its pane stays: the mark does not count any more.
    server.raw(&["set-option", "-w", "-t", &part.0, "remain-on-exit", "on"]);
    let pid = server.raw(&["display-message", "-p", "-t", &part.0, "#{pane_pid}"]);
    let killed = process::status(Command::new("kill").arg(&pid)).unwrap();
    assert!(killed.success());
    until("the end of the program", || {
        server.raw(&["display-message", "-p", "-t", &part.0, "#{pane_dead}"]) == "1"
    });
    let shown = written();
    assert!(shown.contains(" 2 "), "{shown}");
}

#[test]
fn sc541_the_popup_of_the_icon() {
    if !buttons_tmux() {
        return;
    }
    let (_sandbox, server, terminal, _part) = three_wait();
    let active = active_pane(&server);

    click_icon(&server, &terminal);

    terminal.wait_for("NEEDS YOU  3");
    let row = |text: &str| terminal.find_in(text, text).1;
    // The row of the lead is the row after `api`, and the row of the part is the last row.
    let (_, heading) = terminal.find_in("NEEDS YOU  3", "NEEDS YOU  3");
    let part = row("codereview-api · tests");
    assert_eq!(part, heading + 6, "{}", terminal.screen());
    let screen = terminal.screen();
    let inside = |line: usize| -> String {
        let text = screen.lines().nth(line - 1).unwrap();
        let after = text.split_once('│').expect("the border of the popup").1;
        after.split('│').next().unwrap().trim().to_string()
    };
    assert_eq!(inside(part - 2), "api");
    assert_eq!(inside(part - 1), "codereview-api");
    assert_eq!(inside(part), "codereview-api · tests");
    terminal.keys(&["Escape"]);
    terminal.keys(&["C-c"]);
    terminal.click(2, 2);
    terminal.click_text("NEEDS YOU  3", "NEEDS YOU  3");
    sleep(Duration::from_millis(500));
    let screen = terminal.screen();
    assert!(screen.contains("NEEDS YOU  3"), "{screen}");

    terminal.click_text(" Close ", "Close");

    terminal.wait_gone("NEEDS YOU  3");
    assert_eq!(active_pane(&server), active);
}

#[test]
fn sc542_a_click_on_a_row_of_the_popup() {
    if !buttons_tmux() {
        return;
    }
    let (_sandbox, server, terminal, part) = three_wait();
    let api = pane_id(&server, "api");
    assert_ne!(active_pane(&server), api.0);
    // The first row is 2 rows above the row of the part.
    let first_row = || {
        let (x, y) = terminal.find_in("codereview-api · tests", "codereview-api · tests");
        terminal.click(x, y - 2);
    };

    click_icon(&server, &terminal);
    first_row();

    terminal.wait_gone("NEEDS YOU");
    until("the focus of api", || active_pane(&server) == api.0);

    click_icon(&server, &terminal);
    terminal.click_text("codereview-api · tests", "codereview-api · tests");

    terminal.wait_gone("NEEDS YOU");
    until("the window of the part", || active_pane(&server) == part.0);

    // The pane of a row closes while the popup is open.
    server.tmux.focus(&api).unwrap();
    terminal.settled(&server, "shop");
    click_icon(&server, &terminal);
    terminal.wait_for("NEEDS YOU  3");
    server.raw(&["kill-pane", "-t", &part.0]);
    terminal.click_text("codereview-api · tests", "codereview-api · tests");
    terminal.wait_for("Needs-you is not permitted");
    terminal.wait_for("The pane of codereview-api · tests closed.");
    // No error of tmux with the ID of the pane.
    let screen = terminal.screen();
    assert!(!screen.contains(&part.0), "{screen}");
    terminal.click_text(" OK ", "OK");
    terminal.wait_gone("Needs-you is not permitted");
    assert_eq!(active_pane(&server), api.0);
}

#[test]
fn sc543_the_popup_with_no_pane_that_waits() {
    if !buttons_tmux() {
        return;
    }
    let (_sandbox, server, terminal) = board_session();

    click_icon(&server, &terminal);

    terminal.wait_for("NEEDS YOU  0");
    terminal.wait_for("No pane waits for you.");
    terminal.click_text(" Close ", "Close");
    terminal.wait_gone("NEEDS YOU  0");
}

#[test]
fn sc544_the_tooltip_of_the_icon() {
    if !buttons_tmux() {
        return;
    }
    let (_sandbox, server, terminal) = board_session();
    let (x, y) = icon_place(&server);

    terminal.right_click(x, y);

    let shown = wait_for(
        &server.tmux,
        &board(&server).id,
        "Show the panes that wait for you.",
    );
    assert!(shown.contains("Show the panes that wait for you."));
}

#[test]
fn sc545_the_icon_with_an_older_tmux() {
    // tmux 3.8a has a default binding for the mouse range of the icon, and tmux 3.7c has none. The
    // fake tmux makes one after the start of the session. A tmux with no such key refuses it.
    const TMUX_BINDING: [&str; 5] = ["bind-key", "-T", "root", "MouseDown1Control7", "break-pane"];
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api"]);
    write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
    let real = loopness::detect::program::find("tmux").expect("tmux on the PATH");
    sandbox.fake(
        "tmux",
        &format!(
            "for arg in \"$@\"; do [ \"$arg\" = -V ] && {{ printf 'tmux 3.6\\n'; exit 0; }}; done\n\
             case \"$*\" in *new-session*)\n  {real} \"$@\" || exit\n  \
             {real} -L \"$LOOPNESS_TMUX_SOCKET\" {} >/dev/null 2>&1\n  exit 0 ;;\nesac\n\
             exec {real} \"$@\"",
            TMUX_BINDING.join(" "),
            real = real.display()
        ),
    );
    let server = TmuxServer::new();

    success(&loopness(&sandbox, &server, &["--no-attach"]));

    let title = title_line(&server, &board(&server).id);
    assert!(title.contains("BOARD"), "{title}");
    assert!(!title.contains("range=control"), "{title}");
    assert!(!title.contains(" 0 "), "{title}");
    let keys = server.raw(&["list-keys", "-T", "root"]);
    assert!(!keys.contains("needs-you"), "{keys}");
    // The bindings are the bindings of a server of the same tmux where loopness did not run.
    let other = TmuxServer::new();
    other.raw(&["new-session", "-d", "/bin/sleep 600"]);
    other.raw(&TMUX_BINDING);
    assert_eq!(keys, other.raw(&["list-keys", "-T", "root"]));
}
