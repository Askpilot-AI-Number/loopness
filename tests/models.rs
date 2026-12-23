//! The scenarios SC564 to SC569 of `docs/scenarios/catalog.md`: the model list of the account from a
//! command of the CLI. SC567, and SC568 for `loopness init`, are in `tests/init.rs`.
//!
//! Each test has its own `agy`: no test runs the program of the person.
#![cfg(unix)]

mod common;

use common::{PROGRAM, Sandbox, Terminal, TmuxServer, read, wait_for, write};
use loopness::board::frame;
use loopness::catalog::{self, Clis};
use loopness::config;
use loopness::mux::{Mux, PaneId};
use loopness::process;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

/// The output of `agy models` of SC564, in the form of Antigravity CLI 1.6.2.
const LINES: &str = "printf 'gemini-helium-high\\tGemini Helium (High)\\n\
                     gemini-helium-low\\tGemini Helium (Low)\\n\
                     gemini-4-hydrogen-xhigh\\tGemini Hydrogen (XHigh)\\n'\n\
                     echo 'Fetching available models...' >&2";
/// The kept list of the tests with a run of before.
const OLD: &str = r#"[{ "id": "gemini-old", "efforts": ["high", "low"] }]"#;
const FIXED: [&str; 2] = ["gemini-4-hydrogen", "gemini-helium"];
const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

fn now() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.unwrap().as_secs()
}

/// The project `shop`, and an `agy` that writes its arguments into its log and then runs `body`.
fn shop(body: &str) -> Sandbox {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api"]);
    write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
    sandbox.recorder("agy", body);
    // The stop of a program with its children.
    sandbox.link("kill");
    sandbox
}

/// Start the session of the project `name` on `server`, with the model check on and the variables
/// `extra`. The result is its board pane.
fn start(sandbox: &Sandbox, server: &TmuxServer, name: &str, extra: &[(&str, &str)]) -> PaneId {
    let output = process::output(
        sandbox
            .command(env!("CARGO_BIN_EXE_loopness"))
            .current_dir(sandbox.path(&format!("work/{name}")))
            // The first command starts the tmux server: the board pane gets the variables from it.
            .env("LOOPNESS_TMUX_SOCKET", &server.name)
            .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
            .env("LOOPNESS_MODEL_CHECK", "1")
            .envs(extra.iter().copied())
            .args(["--new", "--no-attach"]),
    )
    .unwrap();
    assert!(output.status.success(), "{output:?}");
    let panes = server.tmux.panes(name, &["@loopness-board"]).unwrap();
    let board = panes.into_iter().find(|pane| pane.options[0] == "1");
    board.expect("the board pane").id
}

/// Wait up to 10 seconds until `done` is true.
fn until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(10), "no {what}");
        sleep(Duration::from_millis(50));
    }
}

fn kept_file(sandbox: &Sandbox) -> PathBuf {
    sandbox.path("home/.config/loopness/model-lists/antigravity.json")
}

/// Write a kept list with the last good run and the last run of `good` and `run` seconds before now.
fn keep(sandbox: &Sandbox, good: u64, run: u64, models: &str) {
    let (good, run) = (now() - good, now() - run);
    let text = format!(r#"{{ "good": {good}, "run": {run}, "models": {models} }}"#);
    let file = kept_file(sandbox);
    let new = file.with_extension("new");
    write(&new, &text);
    std::fs::rename(new, file).unwrap();
}

/// The number at `key` of the kept list. None with no file.
fn number(sandbox: &Sandbox, key: &str) -> Option<u64> {
    let text = std::fs::read(kept_file(sandbox)).ok()?;
    let file: serde_json::Value = serde_json::from_slice(&text).unwrap();
    file[key].as_u64()
}

/// The CLI catalog with the kept lists of the sandbox.
fn clis(sandbox: &Sandbox, local: Option<&Path>) -> Clis {
    let clis = catalog::clis_with(local).unwrap();
    clis.with_kept_lists(kept_file(sandbox).parent().unwrap())
}

/// The models of Antigravity CLI in the popup of `api`, each with its efforts.
fn offered_in(clis: &Clis) -> Vec<(String, Vec<String>)> {
    let text = "schema = 1\n[project]\nname = \"shop\"\n[git]\nflow = \"trunk\"\nrelease = \"main\"\n\
                [agents]\ncli = \"claude\"\n[[services]]\nname = \"api\"\npath = \"api\"\nexec = \"host\"\n";
    let config = config::parse(text, Path::new("loopness.toml")).unwrap();
    let data = loopness::ui::model::choice(&config, clis, "api", false, "r.json".into()).unwrap();
    let cli = data.clis.into_iter().find(|cli| cli.key == "antigravity");
    let models = cli.unwrap().models.into_iter();
    let entry = clis.get("antigravity").unwrap();
    models
        .map(|model| (model.id.clone(), entry.efforts_of(&model.id).to_vec()))
        .collect()
}

fn offered(sandbox: &Sandbox) -> Vec<(String, Vec<String>)> {
    offered_in(&clis(sandbox, None))
}

fn ids(sandbox: &Sandbox) -> Vec<String> {
    offered(sandbox).into_iter().map(|(id, _)| id).collect()
}

fn model(id: &str, efforts: &[&str]) -> (String, Vec<String>) {
    let efforts = efforts.iter().map(|effort| effort.to_string());
    (id.to_string(), efforts.collect())
}

/// Do 1 run with the internal command: the limit in milliseconds, and the time of the last run that
/// the caller saw.
fn check(sandbox: &Sandbox, limit: &str, seen: u64) {
    let output = process::output(
        sandbox
            .command(env!("CARGO_BIN_EXE_loopness"))
            .env(PROGRAM.0, PROGRAM.1)
            .args(["model-check", "antigravity", limit, &seen.to_string()]),
    )
    .unwrap();
    assert!(output.status.success(), "{output:?}");
}

/// True when the process `pid` lives.
fn lives(pid: &str) -> bool {
    let output = process::output(Command::new("kill").args(["-0", pid]));
    output.expect("run kill").status.success()
}

/// An `agy` that does not end. It writes the IDs of its parent, of itself and of its child.
fn endless(sandbox: &Sandbox) -> String {
    let pids = sandbox.path("pids");
    format!(
        "/bin/sleep 600 &\necho \"$PPID $$ $!\" > '{0}.new'\n/bin/ln '{0}.new' '{0}'\nwait",
        pids.display()
    )
}

/// The process IDs of [`endless`], after its start.
fn pids(sandbox: &Sandbox) -> Vec<String> {
    let file = sandbox.path("pids");
    until("start of agy", || file.exists());
    let text = read(&file);
    text.split_whitespace().map(str::to_string).collect()
}

/// The row of the screen with the 2 models of Antigravity CLI.
fn model_row(screen: &str) -> String {
    let mut rows = screen.lines();
    let row = rows.find(|row| row.contains("Gemini Helium") && row.contains("Hydrogen"));
    row.unwrap_or_else(|| panic!("no row of the models: {screen}"))
        .to_string()
}

#[test]
fn sc564_the_first_list() {
    let sandbox = shop("");
    let go = sandbox.path("go");
    sandbox.recorder(
        "agy",
        &format!(
            "while [ ! -e '{}' ]; do /bin/sleep 0.05; done\n{LINES}",
            go.display()
        ),
    );
    let server = TmuxServer::new();
    let board = start(&sandbox, &server, "shop", &[]);
    server.raw(&[
        "resize-window",
        "-t",
        "=shop:agents",
        "-x",
        "200",
        "-y",
        "50",
    ]);
    let terminal = Terminal::attach(&server, "shop", 200, 50);
    let title = "AI agent CLI, model and effort of api";
    let popup = || {
        terminal.settled(&server, "shop");
        let panes = server.tmux.panes("shop", &[]).unwrap();
        let board = panes.into_iter().find(|pane| pane.id == board).unwrap();
        let (_, y) = terminal.find_in("▇ api", "▇ api");
        terminal.click(board.left + frame::blue_column(board.width), y);
        terminal.wait_for(title);
        terminal.click_text("Claude Code  ", "Antigravity CLI");
        terminal.wait_for("Gemini Helium");
        let screen = terminal.screen();
        terminal.keys(&["c"]);
        terminal.wait_gone(title);
        screen
    };

    // The board draws, and the program did not end.
    wait_for(&server.tmux, &board, "SERVICES");
    until("run of agy", || !sandbox.calls("agy").is_empty());
    let screen = popup();
    let row = model_row(&screen);
    assert!(row.find("Hydrogen") < row.find("Helium"), "{row}");
    assert!(screen.contains("medium"), "{screen}");
    assert_eq!(ids(&sandbox), FIXED);
    assert_eq!(number(&sandbox, "good"), Some(0));

    write(&go, "");
    until("kept list", || number(&sandbox, "good") > Some(0));
    assert_eq!(
        offered(&sandbox),
        [
            model("gemini-helium", &["low", "high"]),
            model("gemini-4-hydrogen", &["xhigh"])
        ]
    );
    // The board reads the list again before it shows the popup.
    let screen = popup();
    let row = model_row(&screen);
    assert!(row.find("Helium") < row.find("Hydrogen"), "{row}");
    assert!(!screen.contains("medium"), "{screen}");
    assert_eq!(sandbox.calls("agy"), ["models"]);
    // The file has no label of the account, and the folder has no other file.
    assert!(!read(&kept_file(&sandbox)).contains("Gemini"));
    let folder = std::fs::read_dir(kept_file(&sandbox).parent().unwrap()).unwrap();
    assert_eq!(folder.count(), 1);
}

#[test]
fn sc564_the_program_gets_no_terminal_and_no_input() {
    let sandbox = shop(
        "if (: < /dev/tty) 2>/dev/null; then echo terminal-high; fi\n\
         if read -r line; then echo input-high; fi\necho model-high",
    );
    let server = TmuxServer::new();

    start(&sandbox, &server, "shop", &[]);

    until("kept list", || number(&sandbox, "good") > Some(0));
    assert_eq!(offered(&sandbox), [model("model", &["high"])]);
}

#[test]
fn sc564_a_label_that_is_not_utf_8() {
    let sandbox =
        shop("printf 'gemini-helium-high\\tGemini \\377 Helium\\ngemini-4-hydrogen-low\\tB\\n'");

    check(&sandbox, "10000", 0);

    assert_eq!(
        offered(&sandbox),
        [
            model("gemini-helium", &["high"]),
            model("gemini-4-hydrogen", &["low"])
        ]
    );
}

#[test]
fn sc564_the_kept_list_and_a_local_catalog() {
    let sandbox = shop("");
    keep(&sandbox, HOUR, HOUR, OLD);
    let merged = clis(&sandbox, None);
    let entry = merged.get("antigravity").unwrap();
    // A model that only the fixed list has: valid, but not offered.
    assert!(entry.model("gemini-helium").is_some_and(|m| m.hidden));
    assert_eq!(offered_in(&merged), [model("gemini-old", &["low", "high"])]);

    let local = sandbox.path("local.toml");
    let entry = "[[clis]]\nkey = \"antigravity\"\nmodels = [{ id = \"mine\" }]\n";
    write(&local, entry);
    let merged = clis(&sandbox, Some(&local));
    let offered = offered_in(&merged);
    let ids: Vec<&str> = offered.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["mine"]);
    let command = |clis: &Clis| clis.get("antigravity").unwrap().model_command.is_some();
    assert!(!command(&merged));

    // An entry with its own command keeps it.
    let table = "[clis.model_command]\nargs = [\"list\"]\nend = \" \"\neffort = \"/\"\n";
    write(&local, &format!("{entry}{table}"));
    let merged = clis(&sandbox, Some(&local));
    assert!(command(&merged));
    assert_eq!(offered_in(&merged), [model("gemini-old", &["low", "high"])]);
    // The data gives the form of the output.
    sandbox.recorder("agy", "echo 'a-high/low label'; echo 'b-high'");
    let home = sandbox.path("home/.config/loopness/clis.toml");
    write(&home, &format!("{entry}{table}"));
    check(&sandbox, "10000", number(&sandbox, "run").unwrap());
    assert_eq!(sandbox.calls("agy"), ["list"]);
    assert_eq!(
        offered_in(&clis(&sandbox, None)),
        [model("a-high", &["low"])]
    );
}

#[test]
fn sc565_1_run_a_day() {
    let sandbox = shop(LINES);
    sandbox.project("store", &["web"]);
    write(&sandbox.path("work/store/.loopness/state/initialized"), "");
    keep(&sandbox, 2 * HOUR, 2 * HOUR, OLD);
    let server = TmuxServer::new();
    let board = start(&sandbox, &server, "shop", &[]);
    wait_for(&server.tmux, &board, "SERVICES");
    let board = start(&sandbox, &server, "store", &[]);
    wait_for(&server.tmux, &board, "SERVICES");
    // The boards look each 2 seconds.
    sleep(Duration::from_millis(2500));
    assert_eq!(sandbox.calls("agy"), [""; 0]);
    assert_eq!(ids(&sandbox), ["gemini-old"]);

    keep(&sandbox, 25 * HOUR, 25 * HOUR, OLD);

    until("new list", || ids(&sandbox)[0] == "gemini-helium");
    // Each of the 2 boards looks again.
    sleep(Duration::from_millis(2500));
    assert_eq!(sandbox.calls("agy"), ["models"]);

    // 2 sessions that see the same old list at the same time.
    keep(&sandbox, DAY, DAY, OLD);
    let seen = number(&sandbox, "run").unwrap();
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let _ = process::output(
                    sandbox
                        .command(env!("CARGO_BIN_EXE_loopness"))
                        .env(PROGRAM.0, PROGRAM.1)
                        .args(["model-check", "antigravity", "10000", &seen.to_string()]),
                );
            });
        }
    });
    until("second run", || sandbox.calls("agy").len() > 1);
    until("second list", || number(&sandbox, "good") > Some(seen));
    assert_eq!(sandbox.calls("agy").len(), 2);
    // A run that a different session did after the look at the file.
    check(&sandbox, "10000", seen);
    assert_eq!(sandbox.calls("agy").len(), 2);
}

/// 1 run of the board pane with the model command `body` and the limit `limit` in seconds fails, and
/// the kept list of before stays.
fn fails(body: &str, limit: &str) {
    let sandbox = shop(body);
    keep(&sandbox, 2 * DAY, 2 * DAY, OLD);
    let good = number(&sandbox, "good");
    let server = TmuxServer::new();
    let begin = now();

    let limit = [("LOOPNESS_MODEL_TIMEOUT", limit)];
    let board = start(&sandbox, &server, "shop", &limit);

    until("run", || number(&sandbox, "run") >= Some(begin));
    // The program that does not end runs until its limit of 1 second.
    sleep(Duration::from_millis(3000));
    assert_eq!(sandbox.calls("agy"), ["models"], "{body}");
    assert_eq!(number(&sandbox, "good"), good, "{body}");
    assert_eq!(offered(&sandbox), [model("gemini-old", &["low", "high"])]);
    let screen = wait_for(&server.tmux, &board, "SERVICES");
    let log = read(&sandbox.path("work/shop/.loopness/state/loop.log"));
    for text in [screen, log] {
        assert!(!text.contains("agy") && !text.contains("model"), "{text}");
    }
}

#[test]
fn sc566_the_command_fails() {
    let cases = [
        (format!("{LINES}\nexit 1"), "10"),
        (
            "echo 'Please sign in to view available models.'".into(),
            "10",
        ),
        (format!("{LINES}\nexec /bin/sleep 600"), "1"),
    ];
    std::thread::scope(|scope| {
        for (body, limit) in &cases {
            scope.spawn(|| fails(body, limit));
        }
    });
}

#[test]
fn sc566_the_next_run_comes_after_1_hour() {
    let sandbox = shop(LINES);
    keep(&sandbox, 2 * DAY, 59 * MINUTE, OLD);
    let server = TmuxServer::new();
    let board = start(&sandbox, &server, "shop", &[]);
    wait_for(&server.tmux, &board, "SERVICES");
    sleep(Duration::from_millis(2500));
    assert_eq!(sandbox.calls("agy"), [""; 0]);

    // The board pane runs, and the hour ends.
    keep(&sandbox, 2 * DAY, 61 * MINUTE, OLD);

    until("new list", || ids(&sandbox)[0] == "gemini-helium");
    assert_eq!(sandbox.calls("agy"), ["models"]);
    assert_eq!(number(&sandbox, "good"), number(&sandbox, "run"));

    // A file that loopness cannot read, also with a wrong type in it.
    for text in ["not JSON", r#"{ "good": 1, "run": 1, "models": [1] }"#] {
        write(&kept_file(&sandbox), text);
        assert_eq!(ids(&sandbox), FIXED);
        until("new run", || ids(&sandbox)[0] == "gemini-helium");
    }
    assert_eq!(sandbox.calls("agy").len(), 3);
}

#[test]
fn sc566_the_limit_ends_the_program_and_its_children() {
    let sandbox = shop("");
    sandbox.recorder("agy", &endless(&sandbox));
    let begin = Instant::now();

    check(&sandbox, "1000", 0);

    assert!(begin.elapsed() >= Duration::from_secs(1));
    let pids = pids(&sandbox);
    assert_eq!(pids.len(), 3);
    until("end of agy", || !pids.iter().any(|pid| lives(pid)));
    assert_eq!(ids(&sandbox), FIXED);
}

#[test]
fn sc566_a_board_pane_that_closes_leaves_no_process() {
    let sandbox = shop("");
    sandbox.recorder("agy", &endless(&sandbox));
    let server = TmuxServer::new();
    // The limit is longer than the wait of this test.
    let board = start(
        &sandbox,
        &server,
        "shop",
        &[("LOOPNESS_MODEL_TIMEOUT", "60")],
    );
    let pids = pids(&sandbox);
    assert!(pids.iter().all(|pid| lives(pid)), "{pids:?}");

    server.tmux.kill_pane(&board).unwrap();

    until("end of agy", || !pids.iter().any(|pid| lives(pid)));
}

#[test]
fn sc568_no_run() {
    let sandbox = shop(LINES);
    let server = TmuxServer::new();
    let board = start(&sandbox, &server, "shop", &[("LOOPNESS_MODEL_CHECK", "0")]);
    wait_for(&server.tmux, &board, "SERVICES");
    sleep(Duration::from_millis(1500));
    assert_eq!(sandbox.calls("agy"), [""; 0]);
    assert!(!kept_file(&sandbox).exists());
    drop(server);

    // The check is on, but the PATH has no `agy`.
    sandbox.remove("agy");
    let server = TmuxServer::new();
    let board = start(&sandbox, &server, "shop", &[]);
    let version = concat!("loopness v", env!("CARGO_PKG_VERSION"));
    wait_for(&server.tmux, &board, version);
    sleep(Duration::from_millis(1500));
    let screen = wait_for(&server.tmux, &board, version);
    assert!(!screen.contains("agy"), "{screen}");
    assert!(!kept_file(&sandbox).exists());
}

#[test]
fn sc569_a_model_with_no_effort() {
    let sandbox = shop(
        "printf 'gemini-3.8-flash\\tGemini 3.8 Flash\\ngemini-helium-high\\tGemini Helium (High)\\n\
         -high\\tNo model\\n'",
    );
    let server = TmuxServer::new();

    start(&sandbox, &server, "shop", &[]);

    until("kept list", || number(&sandbox, "good") > Some(0));
    assert_eq!(offered(&sandbox), [model("gemini-helium", &["high"])]);
}
