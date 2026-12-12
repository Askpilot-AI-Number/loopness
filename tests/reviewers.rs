//! The scenarios of `docs/scenarios/reviewers.md`.
#![cfg(unix)]

mod common;

use common::{Sandbox, TmuxServer, read, wait_for, write};
use loopness::mux::{Mux, PaneId};
use std::process::{Output, Stdio};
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

/// The exit code and the error output of a run that fails.
fn failure(output: &Output) -> (i32, String) {
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// The project `shop` with the services and the config text `extra`, and its session in a window
/// of 200 x 50.
fn session(services: &[&str], extra: &str) -> (Sandbox, TmuxServer) {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", services);
    if !extra.is_empty() {
        let path = sandbox.path("work/shop/.loopness/loopness.toml");
        write(&path, &format!("{}\n{extra}", read(&path)));
    }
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

/// Run loopness as the agent `agent`, in the project folder.
fn run(sandbox: &Sandbox, server: &TmuxServer, agent: &str, args: &[&str]) -> Output {
    sandbox.session_as(server, "work/shop", agent, args)
}

/// Run loopness as the Architect, with the variables `env`.
fn run_with(sandbox: &Sandbox, server: &TmuxServer, env: &[(&str, &str)], args: &[&str]) -> Output {
    let mut command = sandbox.command(env!("CARGO_BIN_EXE_loopness"));
    command
        .current_dir(sandbox.path("work/shop"))
        .env("LOOPNESS_AGENT", "architect")
        .env("LOOPNESS_TMUX_SOCKET", &server.name)
        .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
        .args(args)
        .stdin(Stdio::null());
    for (key, value) in env {
        command.env(key, value);
    }
    command.output().expect("run loopness")
}

/// Open the panes of the agents, and wait until each fake CLI runs.
fn open(sandbox: &Sandbox, server: &TmuxServer, agents: &[&str]) {
    let mut args = vec!["pane", "open"];
    args.extend(agents);
    success(&run(sandbox, server, "architect", &args));
    for agent in agents {
        wait_for(
            &server.tmux,
            &pane(server, agent),
            &format!("agent={agent}"),
        );
    }
}

fn pane(server: &TmuxServer, agent: &str) -> PaneId {
    try_pane(server, agent).unwrap_or_else(|| panic!("no pane of {agent}"))
}

fn try_pane(server: &TmuxServer, agent: &str) -> Option<PaneId> {
    let panes = server.tmux.panes("shop", &["@loopness-agent"]).unwrap();
    panes
        .into_iter()
        .find(|pane| pane.options[0] == agent)
        .map(|pane| pane.id)
}

/// Open the reviewer of `service`, and wait until its fake CLI runs.
fn reviewer(sandbox: &Sandbox, server: &TmuxServer, service: &str) -> String {
    let output = success(&run(
        sandbox,
        server,
        "architect",
        &["reviewer", "open", service],
    ));
    let name = format!("codereview-{service}");
    wait_for(&server.tmux, &pane(server, &name), &format!("agent={name}"));
    output
}

/// The REVIEW COMPLETE report of the reviewer `name`.
fn report(sandbox: &Sandbox, server: &TmuxServer, name: &str) {
    success(&run(
        sandbox,
        server,
        name,
        &[
            "send",
            "architect",
            &format!("REVIEW COMPLETE — tasks/x/ — {name}"),
        ],
    ));
}

fn option(server: &TmuxServer, pane: &PaneId, name: &str) -> String {
    server
        .tmux
        .pane_option(pane, name)
        .unwrap()
        .unwrap_or_default()
}

fn log(sandbox: &Sandbox) -> String {
    read(&sandbox.path("work/shop/.loopness/state/loop.log"))
}

/// Wait until `check` is true. Stop the test after `seconds`.
fn wait_until(seconds: u64, what: &str, check: impl Fn() -> bool) {
    let start = Instant::now();
    while !check() {
        assert!(start.elapsed() < Duration::from_secs(seconds), "{what}");
        sleep(Duration::from_millis(100));
    }
}

#[test]
fn sc190_open_a_reviewer() {
    let (sandbox, server) = session(&["api", "web"], "");
    // With the board, the window has no width for more than 1 column (as in tests/panes.rs).
    success(&run(
        &sandbox,
        &server,
        "architect",
        &["board", "pane", "close"],
    ));
    open(&sandbox, &server, &["api", "web"]);
    let columns = server.columns("shop");
    let api_column = columns
        .iter()
        .position(|c| c.contains(&"api".to_string()))
        .unwrap()
        + 1;
    success(&run(
        &sandbox,
        &server,
        "architect",
        &["position", "web", &api_column.to_string(), "2"],
    ));

    let output = reviewer(&sandbox, &server, "api");

    assert!(
        output.contains("directly below the pane of api"),
        "{output}"
    );
    let columns = server.columns("shop");
    let column = columns
        .iter()
        .find(|column| column.contains(&"api".to_string()))
        .unwrap();
    assert_eq!(column, &["api", "codereview-api", "web"], "{columns:?}");
    let reviewer = pane(&server, "codereview-api");
    let folder = server
        .tmux
        .display(&reviewer.0, "#{pane_current_path}")
        .unwrap();
    assert_eq!(
        std::fs::canonicalize(folder).unwrap(),
        sandbox.real("work/shop/.loopness/codereview")
    );
    assert!(
        option(&server, &reviewer, "@loopness-title").starts_with("REVIEW: API"),
        "{}",
        option(&server, &reviewer, "@loopness-title")
    );
    assert!(log(&sandbox).contains("reviewer opened: codereview-api for api"));

    success(&run(
        &sandbox,
        &server,
        "architect",
        &["pane", "close", "web"],
    ));
    let output = success(&run(
        &sandbox,
        &server,
        "architect",
        &["reviewer", "open", "web", "--name", "second"],
    ));
    assert!(output.contains("the place of a new pane"), "{output}");
    wait_for(
        &server.tmux,
        &pane(&server, "codereview-second"),
        "agent=codereview-second",
    );
}

#[test]
fn sc191_the_refusals_of_open() {
    let (sandbox, server) = session(&["api", "web"], "[reviewers]\nlimit = 1\n");
    open(&sandbox, &server, &["api"]);

    let (code, error) = failure(&run(
        &sandbox,
        &server,
        "architect",
        &["reviewer", "open", "nope"],
    ));

    assert_eq!(code, 2);
    assert!(error.contains("api, web"), "{error}");
    let (code, error) = failure(&run(
        &sandbox,
        &server,
        "architect",
        &["reviewer", "open", "api", "--name", "Bad_Name"],
    ));
    assert_eq!(code, 2);
    assert!(error.contains("lower case letters"), "{error}");
    reviewer(&sandbox, &server, "api");
    let (_, error) = failure(&run(
        &sandbox,
        &server,
        "architect",
        &["reviewer", "open", "api"],
    ));
    assert!(
        error.contains("has the reviewer `codereview-api`"),
        "{error}"
    );
    let (_, error) = failure(&run(
        &sandbox,
        &server,
        "architect",
        &["reviewer", "open", "web"],
    ));
    assert!(
        error.contains("the limit of 1 reviewers is reached"),
        "{error}"
    );
}

#[test]
fn sc192_fixed_goes_to_the_reviewer_of_the_service() {
    let (sandbox, server) = session(&["api", "web"], "");
    for service in ["api", "web"] {
        sandbox.git(
            &format!("work/shop/{service}"),
            &["init", "--quiet", "-b", "main"],
        );
        write(
            &sandbox.path(&format!("work/shop/{service}/new.txt")),
            "uncommitted work\n",
        );
    }
    open(&sandbox, &server, &["api", "web"]);
    reviewer(&sandbox, &server, "api");

    success(&run(
        &sandbox,
        &server,
        "api",
        &["send", "codereview", "FIXED api"],
    ));

    wait_for(
        &server.tmux,
        &pane(&server, "codereview-api"),
        "got: FIXED api",
    );
    success(&run(
        &sandbox,
        &server,
        "codereview-api",
        &["send", "api", "/teamwork tasks/fix/"],
    ));
    wait_for(
        &server.tmux,
        &pane(&server, "api"),
        "got: /teamwork tasks/fix/",
    );
    let (code, error) = failure(&run(
        &sandbox,
        &server,
        "codereview-api",
        &["send", "web", "/teamwork tasks/other/"],
    ));
    assert_eq!(code, 5, "{error}");
    assert!(error.contains("uncommitted files"), "{error}");
    let (code, error) = failure(&run(
        &sandbox,
        &server,
        "web",
        &["send", "codereview", "FIXED web"],
    ));
    assert_eq!(code, 2);
    assert!(error.contains("`codereview` has no pane"), "{error}");
    let ended = pane(&server, "codereview-api");
    server.raw(&["send-keys", "-t", &ended.0, "C-d"]);
    wait_until(10, "the CLI of the reviewer ends", || {
        server
            .raw(&["display", "-p", "-t", &ended.0, "#{pane_dead}"])
            .trim()
            == "1"
    });
    let (code, error) = failure(&run(
        &sandbox,
        &server,
        "api",
        &["send", "codereview", "FIXED api"],
    ));
    assert_eq!(code, 6, "{error}");
    assert!(
        error.contains("loopness reviewer close codereview-api --force"),
        "{error}"
    );
}

#[test]
fn sc193_the_review_complete_mark() {
    let (sandbox, server) = session(&["api", "web"], "");
    open(&sandbox, &server, &["api", "web"]);
    reviewer(&sandbox, &server, "api");
    reviewer(&sandbox, &server, "web");

    success(&run(
        &sandbox,
        &server,
        "codereview-api",
        &[
            "send",
            "architect",
            "[codereview-api] REVIEW COMPLETE — tasks/x/ — codereview-api",
        ],
    ));
    success(&run(
        &sandbox,
        &server,
        "codereview-web",
        &["send", "architect", "a question"],
    ));

    let list = success(&run(&sandbox, &server, "architect", &["reviewer", "list"]));
    assert!(list.starts_with("Reviewers: 2 of 3"), "{list}");
    let line = |name: &str| {
        list.lines()
            .find(|line| line.trim_start().starts_with(name))
            .unwrap_or_else(|| panic!("no line of {name}: {list}"))
            .to_string()
    };
    assert!(
        line("codereview-api ").contains("REVIEW COMPLETE sent"),
        "{list}"
    );
    assert!(line("codereview-web ").contains("review in work"), "{list}");
}

#[test]
fn sc194_close_a_reviewer() {
    let (sandbox, server) = session(&["api", "web"], "");
    open(&sandbox, &server, &["api"]);
    let (_, alone) = server.size("shop", "api");
    reviewer(&sandbox, &server, "api");
    let (_, shared) = server.size("shop", "api");
    assert!(shared < alone, "{shared} {alone}");
    let reviewer_pane = pane(&server, "codereview-api");
    success(&run(
        &sandbox,
        &server,
        "architect",
        &[
            "send",
            "codereview-api",
            "loopness send architect \"REVIEW COMPLETE — not sent\"",
        ],
    ));
    wait_for(&server.tmux, &reviewer_pane, "got: loopness send architect");

    let (code, error) = failure(&run(
        &sandbox,
        &server,
        "architect",
        &["reviewer", "close", "codereview-api"],
    ));

    assert_eq!(code, 2);
    assert!(error.contains("sent no REVIEW COMPLETE report"), "{error}");
    let (_, error) = failure(&run(
        &sandbox,
        &server,
        "architect",
        &["reviewer", "close", "api"],
    ));
    assert!(error.contains("is not a reviewer pane"), "{error}");
    server
        .tmux
        .set_pane_option(&reviewer_pane, "@loopness-state", "busy")
        .unwrap();
    let (_, error) = failure(&run(
        &sandbox,
        &server,
        "architect",
        &["reviewer", "close", "codereview-api"],
    ));
    assert!(
        error.contains("is busy and sent no REVIEW COMPLETE report"),
        "{error}"
    );
    server
        .tmux
        .set_pane_option(&reviewer_pane, "@loopness-state", "idle")
        .unwrap();
    report(&sandbox, &server, "codereview-api");
    let output = success(&run(
        &sandbox,
        &server,
        "architect",
        &["reviewer", "close", "codereview-api"],
    ));
    assert!(
        output.contains("Closed: the reviewer `codereview-api`"),
        "{output}"
    );
    assert!(try_pane(&server, "codereview-api").is_none());
    let (_, after) = server.size("shop", "api");
    assert_eq!(after, alone);
    reviewer(&sandbox, &server, "web");
    success(&run(
        &sandbox,
        &server,
        "architect",
        &["reviewer", "close", "codereview-web", "--force"],
    ));
    assert!(try_pane(&server, "codereview-web").is_none());
    let log = log(&sandbox);
    assert!(log.contains("reviewer closed: codereview-api\n"), "{log}");
    assert!(
        log.contains("reviewer closed: codereview-web (forced)"),
        "{log}"
    );
}

#[test]
fn sc195_the_scheduled_close() {
    let (sandbox, server) = session(&["api", "web"], "");
    open(&sandbox, &server, &["api", "web"]);
    reviewer(&sandbox, &server, "api");
    report(&sandbox, &server, "codereview-api");
    let api = pane(&server, "codereview-api");
    server
        .tmux
        .set_pane_option(&api, "@loopness-state", "busy")
        .unwrap();
    let step = [("LOOPNESS_REVIEW_CLOSE_STEP", "0.2")];

    let first = success(&run_with(
        &sandbox,
        &server,
        &step,
        &["reviewer", "close", "codereview-api"],
    ));
    let mark = option(&server, &api, "@loopness-review-close");
    sleep(Duration::from_millis(1100));
    let second = success(&run_with(
        &sandbox,
        &server,
        &step,
        &["reviewer", "close", "codereview-api"],
    ));

    for output in [&first, &second] {
        assert!(
            output.contains("Scheduled: the reviewer codereview-api closes when it is idle."),
            "{output}"
        );
    }
    assert!(!mark.is_empty());
    assert_eq!(option(&server, &api, "@loopness-review-close"), mark);
    assert!(try_pane(&server, "codereview-api").is_some());
    server
        .tmux
        .set_pane_option(&api, "@loopness-state", "idle")
        .unwrap();
    wait_until(10, "the job closes the idle reviewer", || {
        try_pane(&server, "codereview-api").is_none()
    });
    wait_until(10, "the log line of the job", || {
        log(&sandbox).contains("reviewer codereview-api closed (scheduled)")
    });

    reviewer(&sandbox, &server, "web");
    report(&sandbox, &server, "codereview-web");
    let web = pane(&server, "codereview-web");
    server
        .tmux
        .set_pane_option(&web, "@loopness-state", "busy")
        .unwrap();
    let limit = [
        ("LOOPNESS_REVIEW_CLOSE_STEP", "0.2"),
        ("LOOPNESS_REVIEW_CLOSE_LIMIT", "1"),
    ];
    success(&run_with(
        &sandbox,
        &server,
        &limit,
        &["reviewer", "close", "codereview-web"],
    ));
    wait_until(10, "the job stops after its limit", || {
        log(&sandbox).contains("reviewer codereview-web still busy after 1 seconds; not closed")
    });
    assert!(try_pane(&server, "codereview-web").is_some());

    server.raw(&["new-session", "-d", "-s", "other"]);
    success(&run_with(
        &sandbox,
        &server,
        &step,
        &["reviewer", "close", "codereview-web"],
    ));
    success(&run(&sandbox, &server, "architect", &["--stop"]));
    sleep(Duration::from_millis(1500));
    assert_eq!(
        server
            .raw(&["display", "-p", "-t", "=other:", "#{pane_mode}"])
            .trim(),
        "",
        "a pane of an other session shows the end of the job"
    );
}

#[test]
fn sc197_the_skill_call_of_a_reviewer() {
    let (sandbox, server) = session(&["api"], "");
    write(
        &sandbox.path("work/shop/.loopness/codereview/.claude/skills/codereview/SKILL.md"),
        "",
    );
    let catalog = sandbox.path("home/.config/loopness/clis.toml");
    write(
        &catalog,
        &format!("{}skill_call = \"$<skill>\"\n", read(&catalog)),
    );
    open(&sandbox, &server, &["api"]);

    let output = reviewer(&sandbox, &server, "api");

    assert!(
        output.contains("loopness send codereview-api \"/codereview …\""),
        "{output}"
    );
    success(&run(
        &sandbox,
        &server,
        "architect",
        &["send", "codereview-api", "/codereview review api"],
    ));
    wait_for(
        &server.tmux,
        &pane(&server, "codereview-api"),
        "got: $codereview review api",
    );
}
