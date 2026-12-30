//! The scenarios of `docs/scenarios/reviewers.md`.
#![cfg(unix)]

mod common;

use common::{Mode, Sandbox, Terminal, TmuxServer, UNTIL_GO, read, wait_for, write};
use loopness::detect::program::version_at_least;
use loopness::mux::{Mux, PaneId};
use loopness::process;
use std::path::Path;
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
    process::output(&mut command).expect("run loopness")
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

/// The pane of the AI agent CLI of `agent`, in each window of the session. A review box has the
/// name of its reviewer too: it is not the pane of the CLI.
fn try_pane(server: &TmuxServer, agent: &str) -> Option<PaneId> {
    named(server, agent, false)
}

/// The review box of the reviewer `agent`.
fn box_of(server: &TmuxServer, agent: &str) -> Option<PaneId> {
    named(server, agent, true)
}

fn named(server: &TmuxServer, agent: &str, review_box: bool) -> Option<PaneId> {
    let panes = server
        .tmux
        .panes("shop", &["@loopness-agent", "@loopness-box"])
        .unwrap();
    panes
        .into_iter()
        .find(|pane| pane.options[0] == agent && (pane.options[1] == "1") == review_box)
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
    assert_eq!(
        server
            .raw(&["display", "-p", "-t", &reviewer.0, "#{window_name}"])
            .trim(),
        "codereview-api"
    );
    let review_box = box_of(&server, "codereview-api").expect("the review box");
    assert!(option(&server, &review_box, "@loopness-title").starts_with("REVIEW: API"));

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
    let (sandbox, server) = session(&["api", "web"], "");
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
    let (code, error) = failure(&run(
        &sandbox,
        &server,
        "architect",
        &["reviewer", "open", "api"],
    ));
    assert_eq!(code, 2);
    assert!(
        error.contains(
            "api has the reviewer `codereview-api` already. 1 service has 1 review at a time."
        ),
        "{error}"
    );
    let (code, error) = failure(&run(
        &sandbox,
        &server,
        "architect",
        &["reviewer", "open", "web", "--name", "api"],
    ));
    assert_eq!(code, 2);
    assert!(
        error.contains("a pane with the name `codereview-api` exists. Give a different --name"),
        "{error}"
    );
}

#[test]
fn sc630_6_reviewers() {
    let services = ["api", "app", "bot", "db", "docs", "web"];
    let (sandbox, server) = session(&services, "");
    for service in services {
        let args = ["reviewer", "open", service];
        success(&run(&sandbox, &server, "architect", &args));
    }

    let list = success(&run(&sandbox, &server, "architect", &["reviewer", "list"]));

    assert!(list.starts_with("Reviewers: 6\n"), "{list}");
    for service in services {
        let line = format!("  codereview-{service}  services: {service} ");
        assert!(list.contains(&line), "{list}");
    }
}

#[test]
fn sc634_a_reviewer_with_no_space_for_its_box() {
    let (sandbox, server) = session(&["api", "web"], "");
    server.raw(&["resize-window", "-t", "=shop:agents", "-x", "2", "-y", "2"]);
    let architect = |args: &[&str]| run(&sandbox, &server, "architect", args);

    let output = success(&architect(&["reviewer", "open", "api"]));

    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(
        lines[..3],
        [
            "Opened: the reviewer `codereview-api` for api.",
            "codereview-api: the window has no space for the review box. The review works with no box.",
            "The lead is in the hidden window codereview-api: `loopness focus codereview-api` shows it.",
        ]
    );
    assert_eq!(lines.len(), 5, "{output}");
    assert!(box_of(&server, "codereview-api").is_none());
    let lead = pane(&server, "codereview-api");
    success(&architect(&["send", "codereview-api", "/codereview api"]));
    wait_for(&server.tmux, &lead, "got: /codereview api");
    success(&architect(&["focus", "codereview-api"]));
    assert_eq!(active_window(&server), "codereview-api");
    let (code, error) = failure(&architect(&["pane", "open", "web"]));
    assert_eq!(code, 2);
    assert!(
        error.contains("no pane has the space for 1 more pane. Make the terminal window larger"),
        "{error}"
    );
    success(&architect(&[
        "reviewer",
        "close",
        "codereview-api",
        "--force",
    ]));
    assert_eq!(windows(&server), ["agents"]);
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
    assert!(list.starts_with("Reviewers: 2\n"), "{list}");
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
    assert!(box_of(&server, "codereview-api").is_none());
    assert!(!windows(&server).contains(&"codereview-api".to_string()));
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

    // `pane close` of a reviewer refuses: it would close the box only.
    reviewer(&sandbox, &server, "api");
    let (code, error) = failure(&run(
        &sandbox,
        &server,
        "architect",
        &["pane", "close", "codereview-api"],
    ));
    assert_eq!(code, 2);
    assert!(
        error.contains("loopness reviewer close codereview-api"),
        "{error}"
    );
    // A box whose lead is gone: it keeps the name, and `reviewer close` closes the box.
    server.raw(&["kill-window", "-t", &pane(&server, "codereview-api").0]);
    let (code, error) = failure(&run(
        &sandbox,
        &server,
        "architect",
        &["reviewer", "open", "web", "--name", "api"],
    ));
    assert_eq!(code, 2);
    assert!(
        error.contains("a pane with the name `codereview-api` exists"),
        "{error}"
    );
    success(&run(
        &sandbox,
        &server,
        "architect",
        &["reviewer", "close", "codereview-api", "--force"],
    ));
    assert!(box_of(&server, "codereview-api").is_none());
    // A reviewer pane in the window of the agents, as before the box: the close keeps the window.
    reviewer(&sandbox, &server, "api");
    let lead = pane(&server, "codereview-api");
    let review_box = box_of(&server, "codereview-api").unwrap();
    // The pane of `api` has the space for the lead: the box can be too small for a split.
    server.raw(&[
        "join-pane",
        "-d",
        "-s",
        &lead.0,
        "-t",
        &pane(&server, "api").0,
    ]);
    server.raw(&["kill-pane", "-t", &review_box.0]);
    assert_eq!(
        server.raw(&["display", "-p", "-t", &lead.0, "#{window_name}"]),
        "agents",
        "the lead is in the window of the agents"
    );
    success(&run(
        &sandbox,
        &server,
        "architect",
        &["reviewer", "close", "codereview-api", "--force"],
    ));
    assert_eq!(windows(&server), ["agents"]);
    assert!(try_pane(&server, "codereview-api").is_none());
    assert!(try_pane(&server, "api").is_some());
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

/// The screen of `pane`, with each wrapped line joined: a hidden window has 80 columns.
fn joined(server: &TmuxServer, pane: &PaneId) -> String {
    server.raw(&["capture-pane", "-p", "-J", "-t", &pane.0])
}

/// The names of the windows of the session.
fn windows(server: &TmuxServer) -> Vec<String> {
    server
        .raw(&["list-windows", "-t", "=shop", "-F", "#{window_name}"])
        .lines()
        .map(str::to_string)
        .collect()
}

/// The window that the session shows now.
fn active_window(server: &TmuxServer) -> String {
    server
        .raw(&["display", "-p", "-t", "=shop:", "#{window_name}"])
        .trim()
        .to_string()
}

/// Run loopness as the agent `agent`, with the variables `env`.
fn run_as(
    sandbox: &Sandbox,
    server: &TmuxServer,
    agent: &str,
    env: &[(&str, &str)],
    args: &[&str],
) -> Output {
    let mut command = sandbox.command(env!("CARGO_BIN_EXE_loopness"));
    command
        .current_dir(sandbox.path("work/shop"))
        .env("LOOPNESS_AGENT", agent)
        .env("LOOPNESS_TMUX_SOCKET", &server.name)
        .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
        .args(args)
        .stdin(Stdio::null());
    for (key, value) in env {
        command.env(key, value);
    }
    process::output(&mut command).expect("run loopness")
}

/// The time between 2 reads of the runner in the tests.
const POLL: [(&str, &str); 1] = [("LOOPNESS_REVIEW_POLL", "0.2")];

/// The service `api` as a git repository with a change of 3 lines of `calc.py`, and the commands
/// `checks` of its profile.
fn change(sandbox: &Sandbox, checks: &[(&str, &str)]) {
    let api = "work/shop/api";
    sandbox.git(api, &["init", "--quiet"]);
    write(&sandbox.path(&format!("{api}/calc.py")), "1\n2\n3\n");
    sandbox.git(api, &["add", "-A"]);
    sandbox.git(api, &["commit", "--quiet", "-m", "first"]);
    write(
        &sandbox.path(&format!("{api}/calc.py")),
        "one\ntwo\nthree\n",
    );
    for (check, command) in checks {
        success(
            &process::output(
                sandbox
                    .command(env!("CARGO_BIN_EXE_loopness"))
                    .current_dir(sandbox.path("work/shop"))
                    .args(["service", "set", "api", &format!("--{check}"), command]),
            )
            .unwrap(),
        );
    }
}

/// The review folder `name` of the codereview folder.
fn review_folder(sandbox: &Sandbox, name: &str) -> std::path::PathBuf {
    sandbox
        .real("work/shop/.loopness/codereview")
        .join("tasks")
        .join(name)
}

/// The session in parts mode: the pane of `api`, its reviewer, a change and the checks.
fn parts_session(extra: &str, checks: &[(&str, &str)]) -> (Sandbox, TmuxServer) {
    let config = format!("[reviewers]\nmode = \"parts\"\nsmall_diff_lines = 1\n{extra}");
    let (sandbox, server) = session(&["api"], &config);
    change(&sandbox, checks);
    open(&sandbox, &server, &["api"]);
    reviewer(&sandbox, &server, "api");
    (sandbox, server)
}

#[test]
fn sc208_the_lead_in_a_hidden_window() {
    let (sandbox, server) = session(&["api"], "");
    open(&sandbox, &server, &["api"]);
    // A session from before this version has no binding of the back button.
    server.raw(&["unbind-key", "-n", "MouseDown1Control6"]);

    reviewer(&sandbox, &server, "api");

    assert!(windows(&server).contains(&"codereview-api".to_string()));
    assert_eq!(active_window(&server), "agents");
    let lead = pane(&server, "codereview-api");
    let format = server.raw(&[
        "show-options",
        "-w",
        "-t",
        &lead.0,
        "-v",
        "pane-border-format",
    ]);
    let version = server.raw(&["-V"]);
    if version_at_least(version.trim().trim_start_matches("tmux "), "3.7") {
        assert!(
            format.contains("range=control|6"),
            "the back button: {format}"
        );
        let keys = server.raw(&["list-keys", "-T", "root"]);
        assert!(
            keys.contains("MouseDown1Control6"),
            "the binding of the back button"
        );
    } else {
        // No buttons before tmux 3.7: the title gives the keys.
        assert!(
            format.contains("back: the tmux prefix, then l"),
            "the hint: {format}"
        );
    }
    success(&run(
        &sandbox,
        &server,
        "architect",
        &["send", "codereview-api", "hello"],
    ));
    wait_for(&server.tmux, &lead, "got: hello");
    let screen = success(&run(
        &sandbox,
        &server,
        "architect",
        &["capture", "codereview-api", "50"],
    ));
    assert!(screen.contains("got: hello"), "{screen}");
    success(&run(
        &sandbox,
        &server,
        "architect",
        &["focus", "codereview-api"],
    ));
    assert_eq!(active_window(&server), "codereview-api");
    success(&sandbox.session_program(&server, "work/shop", &["button", "back", &lead.0, ""]));
    assert_eq!(active_window(&server), "agents");
    let review_box = box_of(&server, "codereview-api").unwrap();
    assert_eq!(
        server
            .raw(&["display", "-p", "-t", "=shop:agents", "#{pane_id}"])
            .trim(),
        review_box.0
    );
}

#[test]
fn sc209_close_a_reviewer_with_parts() {
    // The tests of the gate start a process and give its number.
    let (sandbox, server) = parts_session(
        "",
        &[("tests", "sleep 30 & echo $! > ../gate-sleep.pid; wait")],
    );
    sandbox.link("sleep");
    let (_, before) = server.size("shop", "api");
    success(&run_as(
        &sandbox,
        &server,
        "codereview-api",
        &POLL,
        &["review", "start", "api", "--folder", "r1"],
    ));
    wait_until(20, "the first part window", || {
        windows(&server)
            .iter()
            .any(|name| name.starts_with("codereview-api-"))
    });

    wait_until(20, "the tests of the gate run", || {
        sandbox.path("work/shop/gate-sleep.pid").is_file()
    });

    // The close comes while the parts start.
    success(&run(
        &sandbox,
        &server,
        "architect",
        &["reviewer", "close", "codereview-api", "--force"],
    ));

    assert_eq!(windows(&server), ["agents"]);
    assert!(box_of(&server, "codereview-api").is_none());
    let folder = review_folder(&sandbox, "r1");
    wait_until(10, "the runner stops", || {
        read(&folder.join("state.json")).contains("\"stopped\"")
    });
    sleep(Duration::from_secs(4));
    assert_eq!(
        windows(&server),
        ["agents"],
        "a part started after the close"
    );
    let pid = read(&sandbox.path("work/shop/gate-sleep.pid"));
    wait_until(10, "the tests of the gate stop", || {
        !alive(&sandbox, pid.trim())
    });
    let (_, after) = server.size("shop", "api");
    assert!(after > before, "{after} {before}");
}

/// True when the process `pid` runs.
fn alive(sandbox: &Sandbox, pid: &str) -> bool {
    process::status(
        sandbox
            .command(sandbox.path("bin/sh"))
            .args(["-c", &format!("kill -0 {pid} 2>/dev/null")]),
    )
    .unwrap()
    .success()
}

#[test]
fn sc210_solo_mode() {
    let (sandbox, server) = session(&["api", "web"], "");
    change(&sandbox, &[("lint", "echo ok")]);
    open(&sandbox, &server, &["api"]);
    reviewer(&sandbox, &server, "api");
    let start = |args: &[&str]| {
        let mut all = vec!["review", "start"];
        all.extend(args);
        success(&run(&sandbox, &server, "codereview-api", &all))
    };

    let output = start(&["api", "--folder", "r1"]);

    assert!(
        output.starts_with("mode: solo — the mode of loopness.toml is solo."),
        "{output}"
    );
    let lead = pane(&server, "codereview-api");
    assert_eq!(option(&server, &lead, "@loopness-review-mode"), "solo");
    assert_eq!(
        option(&server, &lead, "@loopness-review-cause"),
        "the mode of loopness.toml is solo"
    );
    // `--parts` replaces the mode of loopness.toml, and the small diff still gives solo mode.
    let output = start(&["api", "--folder", "r1", "--parts"]);
    assert!(
        output.starts_with("mode: solo — 3 changed lines, below the small-diff limit of 80."),
        "{output}"
    );
    let config = sandbox.path("work/shop/.loopness/loopness.toml");
    let text = read(&config);
    write(&config, &format!("{text}\n[reviewers]\nmode = \"parts\"\n"));
    let output = start(&["api", "--folder", "r1"]);
    assert!(
        output.contains("3 changed lines, below the small-diff limit of 80"),
        "{output}"
    );
    write(
        &config,
        &format!("{text}\n[reviewers]\nmode = \"parts\"\nsmall_diff_lines = 1\n"),
    );
    sandbox.git("work/shop/web", &["init", "--quiet"]);
    write(&sandbox.path("work/shop/web/page.txt"), "1\n");
    sandbox.git("work/shop/web", &["add", "-A"]);
    sandbox.git("work/shop/web", &["commit", "--quiet", "-m", "first"]);
    let output = start(&["api", "web", "--folder", "r1"]);
    assert!(output.contains("no check command for web"), "{output}");
    let output = start(&["api", "--folder", "r1", "--solo"]);
    assert!(output.starts_with("mode: solo — --solo."), "{output}");
    // A change with as many lines as `small_diff_lines` is not small.
    write(
        &config,
        &format!("{text}\n[reviewers]\nmode = \"parts\"\nsmall_diff_lines = 3\n"),
    );
    let output = success(&run_as(
        &sandbox,
        &server,
        "codereview-api",
        &POLL,
        &["review", "start", "api", "--folder", "r2"],
    ));
    assert!(
        output.starts_with("mode: parts — 3 changed lines."),
        "{output}"
    );
}

#[test]
fn sc211_parts_mode() {
    let (sandbox, server) = parts_session(
        "",
        &[("lint", "echo ok"), ("tests", "sleep 2; echo '1 passed'")],
    );
    sandbox.link("sleep");
    let bundle = sandbox.path("work/shop/.loopness/the-architect/tasks/b1");
    write(&bundle.join("scenarios.md"), "# Scenarios\n");

    let output = success(&run_as(
        &sandbox,
        &server,
        "codereview-api",
        &POLL,
        &[
            "review",
            "start",
            "api",
            "--folder",
            "r1",
            "--bundle",
            bundle.to_str().unwrap(),
        ],
    ));

    assert!(
        output.starts_with("mode: parts — 3 changed lines."),
        "{output}"
    );
    let folder = review_folder(&sandbox, "r1");
    assert!(read(&folder.join("context.md")).contains("### api"));
    assert!(folder.join("state.json").is_file());
    wait_until(20, "the 3 parts that start with the gate", || {
        let open = windows(&server);
        ["scenarios", "tests", "security"]
            .iter()
            .all(|part| open.contains(&format!("codereview-api-{part}")))
    });
    assert!(
        !windows(&server).contains(&"codereview-api-correctness".to_string()),
        "the correctness part starts after the gate"
    );
    for part in ["scenarios", "tests", "security"] {
        let pane = pane(&server, &format!("codereview-api-{part}"));
        let text = format!("got: /codereview part {part} {}", folder.display());
        wait_until(20, &text, || joined(&server, &pane).contains(&text));
    }
    wait_until(20, "the correctness part", || {
        windows(&server).contains(&"codereview-api-correctness".to_string())
    });
    assert!(read(&folder.join("gate-api/gate.md")).contains("GREEN"));
    // The lead has a draft in its input line: `send` types nothing (exit 4), so the runner sends
    // PARTS DONE again later.
    let lead = pane(&server, "codereview-api");
    server.raw(&["send-keys", "-t", &lead.0, "-l", "a draft"]);
    wait_until(10, "the draft", || {
        joined(&server, &lead).contains("❯ a draft")
    });
    for (part, findings) in [
        ("correctness", 2),
        ("scenarios", 0),
        ("tests", 1),
        ("security", 0),
    ] {
        write(
            &folder.join(format!("part-{part}.md")),
            &format!("F1 a finding\n\nFindings: {findings}.\n"),
        );
    }
    wait_until(20, "the end of each part", || {
        ["correctness", "scenarios", "tests", "security"]
            .iter()
            .all(|part| step(&sandbox, "r1", part)["status"] == "done")
    });
    sleep(Duration::from_secs(2));
    assert!(!joined(&server, &lead).contains("PARTS DONE"));
    server.raw(&["send-keys", "-t", &lead.0, "Enter"]);
    let text = format!(
        "got: PARTS DONE — {} — correctness 2 findings; scenarios 0 findings; tests 1 findings; security 0 findings.",
        folder.display()
    );
    wait_until(10, &text, || joined(&server, &lead).contains(&text));
    // The runner writes the line of the message after its last try: the lead got it 1 time.
    wait_until(10, "the log of the message", || {
        read(&folder.join("runner.log")).contains("message to codereview-api (send exit 0)")
    });
    assert_eq!(joined(&server, &lead).matches("got: PARTS DONE").count(), 1);
    // `state.json` has the time of the start of the runner and of each part, and `runner.log` has
    // a line for the start of each part.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    for name in ["runner", "correctness", "scenarios", "tests", "security"] {
        let started = step(&sandbox, "r1", name)["started"]
            .as_u64()
            .unwrap_or_default();
        assert!(now.saturating_sub(started) < 300, "{name}: {started}");
    }
    let log = read(&folder.join("runner.log"));
    for part in ["correctness", "scenarios", "tests", "security"] {
        assert!(log.contains(&format!(" {part}: started in %")), "{log}");
    }
}

#[test]
fn sc212_a_red_gate() {
    let (sandbox, server) = parts_session(
        "",
        &[
            ("lint", "printf 'calc.py:1:1: E1 a problem\\n'; exit 1"),
            ("tests", "sleep 3; echo ok"),
        ],
    );
    sandbox.link("sleep");
    let start = |folder: &str| {
        success(&run_as(
            &sandbox,
            &server,
            "codereview-api",
            &POLL,
            &["review", "start", "api", "--folder", folder],
        ))
    };

    start("r1");

    // The security part completes before the end of the gate.
    let folder = review_folder(&sandbox, "r1");
    wait_until(20, "the security part", || {
        windows(&server).contains(&"codereview-api-security".to_string())
    });
    write(&folder.join("part-security.md"), "Findings: 0.\n");
    let lead = pane(&server, "codereview-api");
    let text = format!("got: GATE RED — {} — api red", folder.display());
    wait_until(30, &text, || joined(&server, &lead).contains(&text));
    assert_eq!(windows(&server), ["agents", "codereview-api"]);
    let state: serde_json::Value = serde_json::from_str(&read(&folder.join("state.json"))).unwrap();
    for (part, status, detail) in [
        ("correctness", "skipped", "the gate is red"),
        ("scenarios", "skipped", "the bundle has no scenarios.md"),
        ("tests", "skipped", "the gate is red"),
        ("security", "done", ""),
    ] {
        assert_eq!(state["steps"][part]["status"], status, "{part}: {state}");
        assert_eq!(state["steps"][part]["detail"], detail, "{part}: {state}");
    }
    // After the fix round, the lead starts the review again.
    let output = start("r1");
    assert!(output.starts_with("mode: parts"), "{output}");
    success(&run(
        &sandbox,
        &server,
        "codereview-api",
        &["review", "stop", "r1"],
    ));

    // A gate whose tests are not `pass`: the tests part stops, the other parts run.
    let set = |args: &[&str]| {
        let mut all = vec!["service", "set", "api"];
        all.extend(args);
        success(
            &process::output(
                sandbox
                    .command(env!("CARGO_BIN_EXE_loopness"))
                    .current_dir(sandbox.path("work/shop"))
                    .args(&all),
            )
            .unwrap(),
        )
    };
    set(&["--lint", "echo ok", "--tests", "nosuchtool"]);
    start("r2");
    let folder = review_folder(&sandbox, "r2");
    wait_until(20, "the tests part stops", || {
        read(&folder.join("state.json")).contains("the tests of the gate did not pass")
    });
    wait_until(20, "the correctness part", || {
        windows(&server).contains(&"codereview-api-correctness".to_string())
    });
    success(&run(
        &sandbox,
        &server,
        "codereview-api",
        &["review", "stop", "r2"],
    ));

    // A service with no tests command: the tests part does not start.
    set(&["--tests", ""]);
    start("r3");
    let folder = review_folder(&sandbox, "r3");
    wait_until(20, "the parts start", || {
        windows(&server).contains(&"codereview-api-security".to_string())
    });
    assert!(!windows(&server).contains(&"codereview-api-tests".to_string()));
    let state = read(&folder.join("state.json"));
    assert!(state.contains("a service has no tests command"), "{state}");
}

#[test]
fn sc536_a_result_during_the_start_of_a_part() {
    let (sandbox, server) = parts_session(
        "",
        &[
            ("lint", "printf 'calc.py:1:1: E1 a problem\\n'; exit 1"),
            (
                "tests",
                "while [ ! -e ../go ]; do sleep 0.1 || exit 1; done; echo ok",
            ),
        ],
    );
    sandbox.link("sleep");
    // The CLI of a part shows its input line after 1 second: the runner waits for it.
    write(
        &sandbox.path("work/shop/.loopness/codereview/.fake-late"),
        "",
    );
    success(&run_as(
        &sandbox,
        &server,
        "codereview-api",
        &POLL,
        &[
            "review", "start", "api", "--folder", "r1", "--skip", "tests",
        ],
    ));
    let folder = review_folder(&sandbox, "r1");
    wait_until(20, "the security part", || {
        windows(&server).contains(&"codereview-api-security".to_string())
    });

    write(&folder.join("part-security.md"), "Findings: 2.\n");
    write(&sandbox.path("work/shop/go"), "");

    // The gate has its report before the end of the start of the part.
    wait_until(20, "the report of the gate", || {
        folder.join("gate-api/gate.json").is_file()
    });
    let lead = pane(&server, "codereview-api");
    wait_until(30, "GATE RED", || {
        joined(&server, &lead).contains("got: GATE RED")
    });
    let security = step(&sandbox, "r1", "security");
    assert_eq!(security["status"], "done", "{security}");
    assert_eq!(security["findings"], 2);
    assert_eq!(step(&sandbox, "r1", "correctness")["status"], "skipped");
}

/// Each call of tmux with arguments of the shell pattern `call` waits until `file` exists. So a slow
/// computer does not change the order of the steps.
fn hold_tmux(sandbox: &Sandbox, call: &str, file: &Path) {
    let real = loopness::detect::program::find("tmux").expect("tmux");
    let (file, real) = (file.display(), real.display());
    // The program ends when the sandbox is gone.
    let body = format!(
        "case \"$*\" in {call})\n\
         while [ ! -e '{file}' ]; do [ -e \"$0\" ] || exit 1; /bin/sleep 0.05; done ;;\n\
         esac\nexec '{real}' \"$@\""
    );
    sandbox.fake("tmux", &body);
}

#[test]
fn sc213_the_order_of_the_parts_and_the_timeout() {
    let (sandbox, server) = parts_session(
        "part_timeout_minutes = 0.1\n",
        &[("lint", "echo ok"), ("tests", UNTIL_GO)],
    );
    sandbox.link("sleep");
    let bundle = sandbox.path("work/shop/.loopness/the-architect/tasks/b1");
    write(&bundle.join("scenarios.md"), "# Scenarios\n");

    success(&run_as(
        &sandbox,
        &server,
        "codereview-api",
        &POLL,
        &[
            "review",
            "start",
            "api",
            "--folder",
            "r1",
            "--bundle",
            bundle.to_str().unwrap(),
        ],
    ));

    let folder = review_folder(&sandbox, "r1");
    let has = |part: &str| windows(&server).contains(&format!("codereview-api-{part}"));
    // The runner makes its log a short time after the start of the review.
    let log = || std::fs::read_to_string(folder.join("runner.log")).unwrap_or_default();
    // The part has its window and its prompt. Its status can change at each read of the runner.
    let started = |part: &str| {
        let start = format!("{part}: started in ");
        let line = |line: &str| line.contains(&start) && line.ends_with("(send exit 0)");
        log().lines().any(line)
    };
    // `scenarios` and `correctness` must not come to the time limit of 6 seconds on a slow computer. So
    // each result is there before the first read of the runner after the start of the part.
    write(&folder.join("part-scenarios.md"), "Findings: 0.\n");
    write(&folder.join("part-correctness.md"), "F1\n\nFindings: 1.\n");
    // The 3 parts start, and the gate still runs.
    for part in ["scenarios", "tests", "security"] {
        wait_until(60, part, || started(part));
    }
    assert_eq!(step(&sandbox, "r1", "gate")["status"], "running");
    assert_eq!(step(&sandbox, "r1", "correctness")["status"], "waiting");
    assert!(!has("correctness"));
    // The CLI of the lead does not submit PARTS DONE (exit 3): the runner sends it 1 time. The file is also
    // for the CLI of `correctness`, so it comes after the prompt of that part. The Enter to the lead waits
    // for the file.
    let stuck = sandbox.path("work/shop/.loopness/codereview/.fake-stuck");
    let lead = pane(&server, "codereview-api");
    hold_tmux(&sandbox, &format!("*'-t {} Enter'", lead.0), &stuck);
    write(&sandbox.path("work/shop/go"), "");
    wait_until(60, "the correctness part", || started("correctness"));
    assert_eq!(step(&sandbox, "r1", "gate")["status"], "green");
    write(&stuck, "");
    let done = "correctness 1 findings; scenarios 0 findings; tests timeout; security timeout";
    wait_until(30, "PARTS DONE with 2 timeouts", || {
        joined(&server, &lead).contains(done)
    });
    assert!(has("scenarios") && has("correctness"));
    assert!(!has("tests") && !has("security"));
    assert!(read(&folder.join("state.json")).contains("\"timeout\""));
    wait_until(20, "the log of the message", || {
        log().contains("message to codereview-api (send exit")
    });
    let log = log();
    assert!(
        log.contains("message to codereview-api (send exit 3)"),
        "{log}"
    );
    std::fs::remove_file(&stuck).unwrap();
}

#[test]
fn sc214_wait_gate_status_and_stop() {
    let (sandbox, server) = parts_session("", &[("tests", "sleep 3; echo '1 passed'")]);
    sandbox.link("sleep");
    success(&run_as(
        &sandbox,
        &server,
        "codereview-api",
        &POLL,
        &["review", "start", "api", "--folder", "r1"],
    ));
    let folder = review_folder(&sandbox, "r1");
    let wait = |seconds: &str| {
        run(
            &sandbox,
            &server,
            "codereview-api-tests",
            &[
                "review",
                "wait-gate",
                folder.to_str().unwrap(),
                "--seconds",
                seconds,
            ],
        )
    };

    let first = wait("1");

    assert_eq!(
        first.status.code(),
        Some(5),
        "{}",
        String::from_utf8_lossy(&first.stdout)
    );
    let done = wait("20");
    assert_eq!(
        done.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&done.stdout)
    );
    assert!(String::from_utf8_lossy(&done.stdout).contains("gate: green"));
    let status = success(&run(
        &sandbox,
        &server,
        "codereview-api",
        &["review", "status", "r1"],
    ));
    assert!(
        status.contains("gate") && status.contains("security"),
        "{status}"
    );
    wait_until(20, "a part window", || {
        windows(&server)
            .iter()
            .any(|name| name.starts_with("codereview-api-"))
    });
    success(&run(
        &sandbox,
        &server,
        "codereview-api",
        &["review", "stop", "r1"],
    ));
    assert_eq!(windows(&server), ["agents", "codereview-api"]);
    wait_until(10, "the runner stops", || {
        read(&folder.join("state.json")).contains("\"stopped\"")
    });
    // A red gate: exit 3.
    let red = review_folder(&sandbox, "red");
    std::fs::create_dir_all(&red).unwrap();
    write(
        &red.join("state.json"),
        "{\"review\":{\"folder\":\"\",\"lead\":\"\",\"base\":\"HEAD\",\"services\":[],\"bundle\":\"\",\"scenarios\":\"\",\"plans\":[],\"skip\":[],\"codereview\":\"\"},\"mode\":\"parts\",\"cause\":\"\",\"steps\":{\"gate\":{\"status\":\"red\"}}}",
    );
    let output = run(
        &sandbox,
        &server,
        "codereview-api-tests",
        &["review", "wait-gate", "red"],
    );
    assert_eq!(output.status.code(), Some(3));
}

#[test]
fn sc215_the_rows_of_the_review_box() {
    use loopness::review::boxes::{Color, Lead, rows};
    use loopness::review::parts::{Review, ReviewService, State, Step};
    use std::collections::BTreeMap;

    let pane = Some(PaneId("%9".to_string()));
    let lead = |state: &str, complete: bool, mode: &str| Lead {
        pane: pane.clone(),
        state: state.to_string(),
        complete,
        waiting: false,
        mode: mode.to_string(),
        cause: "the mode of loopness.toml is solo".to_string(),
    };
    let texts = |rows: &[loopness::review::boxes::Row]| -> Vec<String> {
        rows.iter()
            .map(|row| format!("{} {}", row.label, row.text))
            .collect()
    };
    let none = BTreeMap::new();
    // A CLI that waits for a person, or that ended, is not at work.
    let waiting = Lead {
        waiting: true,
        ..lead("busy", false, "")
    };
    assert_eq!(
        texts(&rows(&waiting, None, &none, 0)),
        ["lead waits for a person: click this row"]
    );
    assert_eq!(rows(&waiting, None, &none, 0)[0].color, Color::Yellow);
    assert_eq!(
        texts(&rows(&lead("ended", false, ""), None, &none, 0)),
        ["lead the CLI ended"]
    );
    let working = rows(&lead("busy", false, ""), None, &none, 0);
    assert_eq!(texts(&working), ["lead working"]);
    assert!(working[0].moving);
    assert_eq!(
        texts(&rows(&lead("idle", true, ""), None, &none, 0)),
        ["lead REVIEW COMPLETE sent"]
    );
    assert_eq!(
        texts(&rows(&lead("idle", false, "solo"), None, &none, 0)),
        [
            "lead waits",
            "solo the lead does the gate and the 4 parts (the mode of loopness.toml is solo)"
        ]
    );
    let step = |status: &str, findings: Option<usize>, detail: &str| Step {
        status: status.to_string(),
        findings,
        detail: detail.to_string(),
        started: 100,
        ended: if status == "running" { 0 } else { 130 },
        ..Step::default()
    };
    let mut steps = BTreeMap::new();
    steps.insert("gate".to_string(), step("running", None, ""));
    steps.insert("correctness".to_string(), step("done", Some(2), ""));
    steps.insert("scenarios".to_string(), step("done", Some(0), ""));
    steps.insert(
        "tests".to_string(),
        step("skipped", None, "the lead skipped it"),
    );
    steps.insert(
        "security".to_string(),
        step("timeout", None, "no result in its time"),
    );
    let state = State {
        review: Review {
            folder: "/tmp-review".to_string(),
            services: vec![ReviewService {
                name: "api".to_string(),
                ..ReviewService::default()
            }],
            ..Review::default()
        },
        mode: "parts".to_string(),
        steps,
        ..State::default()
    };
    let mut parts = BTreeMap::new();
    parts.insert(
        "scenarios".to_string(),
        (PaneId("%7".to_string()), "busy".to_string()),
    );
    let mut asks = state.clone();
    asks.steps
        .insert("correctness".to_string(), step("running", None, ""));
    let mut waiting_part = BTreeMap::new();
    waiting_part.insert(
        "correctness".to_string(),
        (PaneId("%6".to_string()), "waiting".to_string()),
    );
    assert_eq!(
        texts(&rows(
            &lead("idle", false, "parts"),
            Some(&asks),
            &waiting_part,
            165
        ))[2],
        "correctness waits for a person: click this row"
    );
    let shown = rows(&lead("idle", false, "parts"), Some(&state), &parts, 165);
    assert_eq!(
        texts(&shown),
        [
            "lead waits for the parts",
            "gate running · 1:05",
            "correctness 2 findings · 0:30",
            "scenarios re-check (no findings)",
            "tests skipped: the lead skipped it",
            "security timeout: no result in its time",
        ]
    );
    assert_eq!(shown[2].color, Color::Yellow);
    assert_eq!(shown[5].color, Color::Red);
    assert!(shown[3].moving);

    // In a session: the box shows the row of the lead, and its height fits its rows.
    let (sandbox, server) = session(&["api"], "");
    change(&sandbox, &[("lint", "echo ok")]);
    open(&sandbox, &server, &["api"]);
    reviewer(&sandbox, &server, "api");
    let review_box = box_of(&server, "codereview-api").unwrap();
    wait_for(&server.tmux, &review_box, "lead");
    let height = || {
        server
            .raw(&["display", "-p", "-t", &review_box.0, "#{pane_height}"])
            .trim()
            .to_string()
    };
    wait_until(10, "1 row", || height() == "1");
    success(&run(
        &sandbox,
        &server,
        "codereview-api",
        &["review", "start", "api", "--folder", "r1"],
    ));
    wait_until(10, "2 rows in solo mode", || height() == "2");
    let config = sandbox.path("work/shop/.loopness/loopness.toml");
    write(
        &config,
        &format!(
            "{}\n[reviewers]\nmode = \"parts\"\nsmall_diff_lines = 1\n",
            read(&config)
        ),
    );
    success(&run_as(
        &sandbox,
        &server,
        "codereview-api",
        &POLL,
        &["review", "start", "api", "--folder", "r2"],
    ));
    wait_until(10, "6 rows in parts mode", || height() == "6");
}

#[test]
fn sc216_a_click_on_a_row_of_the_box() {
    let (sandbox, server) = parts_session("", &[("lint", "echo ok"), ("tests", "echo '1 passed'")]);
    let review_box = box_of(&server, "codereview-api").unwrap();
    let bundle = sandbox.path("work/shop/.loopness/the-architect/tasks/b1");
    write(&bundle.join("scenarios.md"), "# Scenarios\n");
    success(&run_as(
        &sandbox,
        &server,
        "codereview-api",
        &POLL,
        &[
            "review",
            "start",
            "api",
            "--folder",
            "r1",
            "--skip",
            "correctness,tests,security",
            "--bundle",
            bundle.to_str().unwrap(),
        ],
    ));
    wait_until(20, "the window of the scenarios part", || {
        windows(&server).contains(&"codereview-api-scenarios".to_string())
    });
    wait_for(&server.tmux, &review_box, "scenarios   running");
    // A press of the left button on the line of a row: line 1 is the lead, line 4 the scenarios
    // part. A box that starts reads a click only after it set its terminal, so click again.
    let click = |line: usize, window: &str| {
        wait_until(10, window, || {
            server.raw(&["select-window", "-t", "=shop:agents"]);
            server.raw(&[
                "send-keys",
                "-t",
                &review_box.0,
                "-l",
                &format!("\x1b[<0;5;{line}M"),
            ]);
            sleep(Duration::from_millis(300));
            active_window(&server) == window
        });
    };

    click(1, "codereview-api");
    click(4, "codereview-api-scenarios");
}

#[test]
fn sc217_a_part_whose_prompt_does_not_arrive() {
    let (sandbox, server) = parts_session("", &[("lint", "echo ok"), ("tests", "echo '1 passed'")]);
    // Each new CLI in the folder of codereview now shows a question first.
    write(
        &sandbox.path("work/shop/.loopness/codereview/.fake-dialog"),
        "",
    );

    success(&run_as(
        &sandbox,
        &server,
        "codereview-api",
        &POLL,
        &[
            "review",
            "start",
            "api",
            "--folder",
            "r1",
            "--skip",
            "correctness,scenarios,tests",
        ],
    ));

    let folder = review_folder(&sandbox, "r1");
    wait_until(30, "the part is an error", || {
        read(&folder.join("state.json")).contains("the prompt did not arrive")
    });
    let lead = pane(&server, "codereview-api");
    wait_until(30, "PARTS DONE with the error", || {
        joined(&server, &lead).contains("security error")
    });
}

/// The review `r1` in parts mode with the parts tests and security, and the checks `checks`. The CLI
/// of security shows a question at its start: the part has the status `error`. Tests runs.
fn blocked_part(checks: &[(&str, &str)]) -> (Sandbox, TmuxServer) {
    let (sandbox, server) = parts_session("[reviewers.parts.security]\ncli = \"codex\"\n", checks);
    sandbox.link("sleep");
    let question = "printf 'Press enter to confirm\\n'; exec /bin/sleep 600";
    sandbox.fake("question", question);
    sandbox.cli_program("codex", &sandbox.path("bin/question"));
    success(&run_as(
        &sandbox,
        &server,
        "codereview-api",
        &POLL,
        &[
            "review",
            "start",
            "api",
            "--folder",
            "r1",
            "--skip",
            "correctness,scenarios",
        ],
    ));
    wait_until(30, "the error of security", || {
        step(&sandbox, "r1", "security")["status"] == "error"
    });
    let security = step(&sandbox, "r1", "security");
    assert_eq!(security["detail"], NO_PROMPT, "{security}");
    assert_eq!(step(&sandbox, "r1", "tests")["status"], "running");
    (sandbox, server)
}

const NO_PROMPT: &str = "the prompt did not arrive (send exit 4)";

/// Set the state and the waiting mark of the pane of the part `part`, as its hooks do.
fn part_state(server: &TmuxServer, part: &str, state: &str, waiting: &str) {
    let pane = pane(server, &format!("codereview-api-{part}"));
    for (option, value) in [("@loopness-state", state), ("@loopness-waiting", waiting)] {
        server.tmux.set_pane_option(&pane, option, value).unwrap();
    }
}

#[test]
fn sc614_a_part_on_a_cli_with_dots() {
    let (sandbox, server) = parts_session(
        "[reviewers.parts.security]\ncli = \"codex\"\n",
        &[("lint", "echo ok"), ("tests", "echo '1 passed'")],
    );
    let fake = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fake-claude.sh");
    sandbox.cli_program("codex", std::path::Path::new(fake));
    write(
        &sandbox.path("work/shop/.loopness/codereview/.fake-dots"),
        "",
    );

    let skip = "correctness,scenarios,tests";
    let args = ["review", "start", "api", "--folder", "r1", "--skip", skip];
    success(&run_as(&sandbox, &server, "codereview-api", &POLL, &args));

    let folder = review_folder(&sandbox, "r1");
    wait_until(30, "the start of the part", || {
        folder.join("runner.log").is_file()
            && read(&folder.join("runner.log")).contains("security: started in %")
    });
    let log = read(&folder.join("runner.log"));
    assert!(log.contains("codereview-api-security: Codex is ready."));
    assert!(log.contains("(send exit 0)"), "{log}");
    wait_until(20, "the part runs", || {
        step(&sandbox, "r1", "security")["status"] == "running"
    });
    let prompt = format!("part security {}", folder.display());
    let security = pane(&server, "codereview-api-security");
    assert!(joined(&server, &security).contains(&prompt));
}

#[test]
fn sc617_a_prompt_by_hand_while_the_runner_works() {
    let (sandbox, server) = blocked_part(&[("lint", "echo ok"), ("tests", "echo '1 passed'")]);
    let folder = review_folder(&sandbox, "r1");
    // The next second: the new start time is different from the start time of the error.
    sleep(Duration::from_millis(1100));
    let prompted = loopness::review::parts::now();

    part_state(&server, "security", "busy", "");

    wait_until(20, "security runs", || {
        step(&sandbox, "r1", "security")["status"] == "running"
    });
    let security = step(&sandbox, "r1", "security");
    assert!(
        security["started"].as_u64().unwrap() >= prompted,
        "{security}"
    );
    assert_eq!(security["ended"], 0, "{security}");
    assert_eq!(security["detail"], "", "{security}");
    write(&folder.join("part-tests.md"), "Findings: 0.\n");
    wait_until(20, "the end of tests", || {
        step(&sandbox, "r1", "tests")["status"] == "done"
    });
    wait_until(20, "the end of the gate", || {
        step(&sandbox, "r1", "gate")["status"] == "green"
    });
    sleep(Duration::from_secs(1));
    let lead = pane(&server, "codereview-api");
    assert!(!joined(&server, &lead).contains("PARTS DONE"));
    write(&folder.join("part-security.md"), "Findings: 3.\n");
    wait_until(20, "PARTS DONE with the findings", || {
        joined(&server, &lead).contains("; tests 0 findings; security 3 findings.")
    });
}

#[test]
fn sc617_a_prompt_by_hand_during_the_start_of_a_part() {
    let runtimes = "[reviewers.parts.security]\ncli = \"codex\"\n\
                    [reviewers.parts.correctness]\ncli = \"codex\"\n";
    let gate = "while [ ! -e ../go ]; do sleep 0.1 || exit 1; done; echo '1 passed'";
    let (sandbox, server) = parts_session(runtimes, &[("lint", "echo ok"), ("tests", gate)]);
    sandbox.link("sleep");
    // The CLI shows its question after 3 seconds: the start of the part takes that time.
    let question = "/bin/sleep 3; printf 'Press enter to confirm\\n'; exec /bin/sleep 600";
    sandbox.fake("question", question);
    sandbox.cli_program("codex", &sandbox.path("bin/question"));
    let skip = "scenarios,tests";
    let args = ["review", "start", "api", "--folder", "r1", "--skip", skip];
    success(&run_as(&sandbox, &server, "codereview-api", &POLL, &args));
    let status = |part: &str| step(&sandbox, "r1", part)["status"].clone();
    wait_until(30, "the error of security", || {
        status("security") == "error"
    });
    write(&sandbox.path("work/shop/go"), "");
    wait_until(30, "the start of correctness", || {
        windows(&server).contains(&"codereview-api-correctness".to_string())
    });

    part_state(&server, "security", "busy", "");

    wait_until(30, "the error of correctness", || {
        status("correctness") == "error"
    });
    wait_until(20, "security runs", || status("security") == "running");
    let folder = review_folder(&sandbox, "r1");
    write(&folder.join("part-security.md"), "Findings: 1.\n");
    let lead = pane(&server, "codereview-api");
    wait_until(20, "PARTS DONE with the findings", || {
        let screen = joined(&server, &lead);
        screen.contains("— correctness error; ") && screen.contains("; security 1 findings.")
    });
}

#[test]
fn sc618_a_part_with_an_error_that_gets_no_prompt() {
    let (sandbox, server) = blocked_part(&[("lint", "echo ok"), ("tests", "echo '1 passed'")]);
    part_state(&server, "security", "idle", "");

    write(
        &review_folder(&sandbox, "r1").join("part-tests.md"),
        "Findings: 0.\n",
    );

    let lead = pane(&server, "codereview-api");
    wait_until(20, "PARTS DONE with the error", || {
        joined(&server, &lead).contains("; tests 0 findings; security error.")
    });
    let security = step(&sandbox, "r1", "security");
    assert_eq!(security["status"], "error", "{security}");
    assert_eq!(security["detail"], NO_PROMPT, "{security}");
}

#[test]
fn sc619_a_red_gate_stops_a_part_with_a_prompt_by_hand() {
    let (sandbox, server) = blocked_part(&[
        ("lint", "printf 'calc.py:1:1: E1 a problem\\n'; exit 1"),
        (
            "tests",
            "while [ ! -e ../go ]; do sleep 0.1 || exit 1; done; echo ok",
        ),
    ]);
    part_state(&server, "security", "busy", "");
    wait_until(20, "security runs", || {
        step(&sandbox, "r1", "security")["status"] == "running"
    });

    write(&sandbox.path("work/shop/go"), "");

    let lead = pane(&server, "codereview-api");
    wait_until(30, "GATE RED", || {
        joined(&server, &lead).contains("got: GATE RED")
    });
    assert_eq!(windows(&server), ["agents", "codereview-api"]);
    let security = step(&sandbox, "r1", "security");
    assert_eq!(security["status"], "skipped", "{security}");
    assert_eq!(security["detail"], "the gate is red", "{security}");
}

#[test]
fn sc620_a_part_with_an_error_after_the_end_of_the_runner() {
    let (sandbox, server) = blocked_part(&[("lint", "echo ok"), ("tests", "echo '1 passed'")]);
    let folder = review_folder(&sandbox, "r1");
    write(&folder.join("part-tests.md"), "Findings: 2.\n");
    let lead = pane(&server, "codereview-api");
    wait_until(30, "PARTS DONE", || {
        read(&folder.join("runner.log")).contains("message to codereview-api (send exit 0)")
    });
    assert!(joined(&server, &lead).contains("security error"));
    let state = read(&folder.join("state.json"));
    let review_box = box_of(&server, "codereview-api").unwrap();
    // The row of security in the box, with no mark, and its line of `review status`.
    let row = || {
        let screen = server.tmux.capture(&review_box).unwrap();
        let line = screen.lines().find(|line| line.contains("security"));
        line.map_or(String::new(), |line| {
            line.trim().chars().skip(2).collect::<String>()
        })
    };
    let status = |review: &str| {
        let output = run(
            &sandbox,
            &server,
            "codereview-api",
            &["review", "status", review],
        );
        let text = success(&output);
        let line = text.lines().find(|line| line.contains("security"));
        line.unwrap().trim().to_string()
    };
    let shows = |text: &str, line: &str| {
        let wanted = format!("security    {text}");
        wait_until(10, &wanted, || row() == wanted);
        assert_eq!(status("r1"), format!("security     {line}"));
        assert_eq!(read(&folder.join("state.json")), state);
    };
    let error = format!("error: {NO_PROMPT}");
    let error_line = format!("error ({NO_PROMPT})");
    let waits = "waits for a person: click this row";

    shows(&error, &error_line);
    part_state(&server, "security", "busy", "");
    shows("running", "running");
    // A different review of the same lead: the pane is not the pane of its part.
    let other = review_folder(&sandbox, "r2");
    let text = state.replace(&folder.display().to_string(), &other.display().to_string());
    write(&other.join("state.json"), &text);
    assert_eq!(status("r2"), format!("security     {error_line}"));
    part_state(&server, "security", "busy", "1");
    shows(waits, "running");
    let file = folder.join("part-security.md");
    write(&file, "F1 a finding\n\nFindings: 1.\n");
    part_state(&server, "security", "idle", "");
    shows("1 finding", "done, 1 finding");
    part_state(&server, "security", "busy", "");
    shows("re-check (1 finding)", "done, 1 finding");
    write(&file, "F1 a finding\n");
    part_state(&server, "security", "idle", "");
    shows(&error, &error_line);
    // The CLI ends while its last state is busy.
    part_state(&server, "security", "busy", "");
    shows("running", "running");
    let security = pane(&server, "codereview-api-security");
    server.raw(&["respawn-pane", "-k", "-t", &security.0, "true"]);
    shows(&error, &error_line);

    // With no session, no pane has a state. The complete file counts.
    success(&sandbox.session(&server, "work/shop", &["--stop"]));
    assert_eq!(status("r1"), format!("security     {error_line}"));
    write(&file, "Findings: 2.\n");
    assert_eq!(status("r1"), "security     done, 2 findings");
}

#[test]
fn sc219_a_part_starts_with_its_runtime() {
    let (sandbox, server) = parts_session(
        "[reviewers.parts.tests]\nmodel = \"claude-haiku-5-5\"\neffort = \"low\"\n",
        &[("lint", "echo ok"), ("tests", "echo '1 passed'")],
    );

    success(&run_as(
        &sandbox,
        &server,
        "codereview-api",
        &POLL,
        &[
            "review",
            "start",
            "api",
            "--folder",
            "r1",
            "--skip",
            "correctness,scenarios",
        ],
    ));

    wait_until(20, "the 2 parts", || {
        let open = windows(&server);
        open.contains(&"codereview-api-tests".to_string())
            && open.contains(&"codereview-api-security".to_string())
    });
    // A part key is not a pane name.
    let (code, _) = failure(&run(
        &sandbox,
        &server,
        "architect",
        &["pane", "open", "codereview.tests"],
    ));
    assert_eq!(code, 2);
    let model = |part: &str| {
        option(
            &server,
            &pane(&server, &format!("codereview-api-{part}")),
            "@loopness-model",
        )
    };
    assert!(
        model("tests").starts_with("Haiku 5.5"),
        "{}",
        model("tests")
    );
    assert!(
        model("security").starts_with("Opus 5.6"),
        "{}",
        model("security")
    );
}

/// The rules of the person in Antigravity CLI (`docs/scenarios/agentcli.md`, SC626).
#[test]
fn sc626_a_reviewer_and_a_part_have_the_rules_of_the_person() {
    let (sandbox, server) = session(
        &["api"],
        "[agents.codereview]\ncli = \"antigravity\"\n\
         [reviewers]\nmode = \"parts\"\nsmall_diff_lines = 1\n",
    );
    let fake = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fake-claude.sh");
    sandbox.cli_program("antigravity", std::path::Path::new(fake));
    let catalog = sandbox.path("home/.config/loopness/clis.toml");
    let screen = "[clis.screen]\ninput = \"box\"\nprompt_mark = \"❯\"\n";
    write(&catalog, &(read(&catalog) + screen));
    write(
        &sandbox.path("home/.gemini/antigravity-cli/settings.json"),
        r#"{"permissions": {"deny": ["command(rm)"]}}"#,
    );
    let args = sandbox.path("work/shop/.loopness/codereview/.fake-args");
    write(&args, "");
    let starts = || {
        let text = read(&args);
        let rule = r#""deny":["command(rm)"]"#;
        assert!(text.lines().all(|line| line.contains(rule)), "{text}");
        text.lines().count()
    };
    change(&sandbox, &[("lint", "echo ok"), ("tests", "echo ok")]);
    open(&sandbox, &server, &["api"]);

    reviewer(&sandbox, &server, "api");

    assert_eq!(starts(), 1);
    success(&run_as(
        &sandbox,
        &server,
        "codereview-api",
        &POLL,
        &[
            "review",
            "start",
            "api",
            "--folder",
            "r1",
            "--skip",
            "correctness,scenarios,tests",
        ],
    ));
    wait_until(20, "the security part", || starts() == 2);
}

/// The events of `.loopness/state/reviews.jsonl`.
fn events(sandbox: &Sandbox) -> Vec<serde_json::Value> {
    read(&sandbox.path("work/shop/.loopness/state/reviews.jsonl"))
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn sc223_the_events_of_a_review() {
    let (sandbox, server) = session(&["api"], "");
    change(&sandbox, &[("lint", "echo ok")]);
    open(&sandbox, &server, &["api"]);
    reviewer(&sandbox, &server, "api");

    success(&run(
        &sandbox,
        &server,
        "architect",
        &["send", "codereview-api", "/codereview review api"],
    ));
    success(&run(
        &sandbox,
        &server,
        "codereview-api",
        &["review", "start", "api", "--folder", "r1"],
    ));
    success(&run(
        &sandbox,
        &server,
        "api",
        // A signed report, as the communicate skill of a service says.
        &["send", "codereview", "[api] FIXED api"],
    ));
    success(&run(
        &sandbox,
        &server,
        "codereview-api",
        &[
            "send",
            "architect",
            "REVIEW COMPLETE — tasks/x/ — codereview-api\nFindings: 3 raised, 2 fixed, 1 accepted as-is.\nVerdict: SHIP — the fixes pass.",
        ],
    ));
    success(&run(
        &sandbox,
        &server,
        "architect",
        &["reviewer", "close", "codereview-api"],
    ));

    let events = events(&sandbox);
    let kinds: Vec<&str> = events
        .iter()
        .map(|event| event["event"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        ["opened", "dispatch", "mode", "fixed", "report", "closed"]
    );
    assert!(
        events
            .iter()
            .all(|event| event["reviewer"] == "codereview-api")
    );
    assert_eq!(events[0]["services"], serde_json::json!(["api"]));
    assert_eq!(events[2]["mode"], "solo");
    assert_eq!(events[4]["findings"], serde_json::json!([3, 2, 1]));
    assert_eq!(events[4]["verdict"], "SHIP");
}

#[test]
fn sc225_the_task_index() {
    let (sandbox, server) = session(&["api", "web"], "");
    let tasks = sandbox.path("work/shop/.loopness/codereview/tasks");
    write(
        &tasks.join("2026-12-10-api-filters/api.md"),
        "| # | File:Line | Severity | Description |\n|---|---|---|---|\n| 1 | `calc.py:3` | High | a bug |\n| 2 | `calc.py:9` | Medium | a gap |\n",
    );
    write(
        &tasks.join("2026-12-10-api-filters/review.md"),
        "| 1 | `calc.py:3` | High | a bug |\n\nVerdict: SHIP\n",
    );
    write(&tasks.join("2026-12-11-web-login/web.md"), "No finding.\n");
    // A folder with no name after the date is not a task folder.
    write(&tasks.join("2026-12-13-/api.md"), "No finding.\n");

    let output = success(&run(&sandbox, &server, "architect", &["review", "index"]));

    assert!(output.contains("2 reviews"), "{output}");
    let index = read(&tasks.join("INDEX.md"));
    let rows: Vec<&str> = index
        .lines()
        .filter(|line| line.starts_with("| 2026"))
        .collect();
    assert_eq!(rows.len(), 2, "{index}");
    assert!(
        rows[0].starts_with("| 2026-12-11 | web | login | — | — |"),
        "{index}"
    );
    assert!(
        rows[1].starts_with("| 2026-12-10 | api | filters | 1H 1M | SHIP |"),
        "{index}"
    );
    // The close of a reviewer writes the index again.
    write(&tasks.join("2026-12-12-api-new/api.md"), "No finding.\n");
    open(&sandbox, &server, &["api"]);
    reviewer(&sandbox, &server, "api");
    success(&run(
        &sandbox,
        &server,
        "architect",
        &["reviewer", "close", "codereview-api", "--force"],
    ));
    assert!(read(&tasks.join("INDEX.md")).contains("| 2026-12-12 | api | new |"));
}

#[test]
fn sc328_the_edges_of_review_start() {
    let (sandbox, server) = parts_session(
        "",
        &[("lint", "echo ok"), ("tests", "sleep 5; echo '1 passed'")],
    );
    sandbox.link("sleep");
    // A new file of 2 lines: git does not know it yet.
    write(&sandbox.path("work/shop/api/new.py"), "alpha\nbeta\n");
    let start = |agent: &str, args: &[&str]| {
        let mut all = vec!["review", "start"];
        all.extend(args);
        run_as(&sandbox, &server, agent, &POLL, &all)
    };
    let refused = |agent: &str, args: &[&str], text: &str| {
        let (code, error) = failure(&start(agent, args));
        assert_ne!(code, 0);
        assert!(error.contains(text), "{error}");
    };
    refused(
        "architect",
        &["api", "--folder", "r1"],
        "`architect` is not a reviewer",
    );
    refused(
        "codereview-api",
        &["api", "--folder", "r1", "--skip", "nope"],
        "`nope` is not a part. The parts: correctness, scenarios, tests, security",
    );
    refused(
        "codereview-api",
        &["nothing", "--folder", "r1"],
        "`nothing` is not a service of the project. The services: api",
    );

    // `api` 2 times, and 2 plans: 3 changed lines and the 2 lines of the new file.
    let (first, second) = (sandbox.path("plan-1.md"), sandbox.path("plan-2.md"));
    let output = success(&start(
        "codereview-api",
        &[
            "api",
            "api",
            "--folder",
            "r1",
            "--plan",
            first.to_str().unwrap(),
            "--plan",
            second.to_str().unwrap(),
        ],
    ));
    assert!(
        output.starts_with("mode: parts — 5 changed lines."),
        "{output}"
    );
    let folder = review_folder(&sandbox, "r1");
    let context = read(&folder.join("context.md"));
    assert_eq!(context.matches("### api").count(), 1, "{context}");
    assert!(
        context.contains(&format!("`{}`, `{}`", first.display(), second.display())),
        "{context}"
    );
    refused(
        "codereview-api",
        &["api", "--folder", "r1"],
        "a runner works for",
    );
    wait_until(20, "a part window", || {
        windows(&server)
            .iter()
            .any(|name| name.starts_with("codereview-api-"))
    });
    refused(
        "codereview-api",
        &["api", "--folder", "r2"],
        "the parts of your review are open already",
    );
    // A runner is old when its last sign of life is 30 seconds and 3 polls ago: then the start goes
    // on to the open parts. A poll of 0 gives the default poll. The start reads the time in whole
    // seconds, so the test starts again when the second changed during a start.
    let now = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    };
    for (poll, age, text) in [
        ("0.2", 30, "the parts of your review are open already"),
        ("2", 33, "a runner works for"),
        ("0", 40, "a runner works for"),
    ] {
        let name = format!("old-{age}");
        let mut error = String::new();
        for _ in 0..10 {
            let before = now();
            write(
                &review_folder(&sandbox, &name).join("state.json"),
                &format!(
                    "{{\"review\":{{\"folder\":\"\",\"lead\":\"codereview-api\",\"base\":\"HEAD\",\"services\":[],\"bundle\":\"\",\"scenarios\":\"\",\"plans\":[],\"skip\":[],\"codereview\":\"\"}},\"mode\":\"parts\",\"cause\":\"\",\"steps\":{{\"runner\":{{\"status\":\"running\"}}}},\"alive\":{}}}",
                    before - age
                ),
            );
            let code;
            (code, error) = failure(&run_as(
                &sandbox,
                &server,
                "codereview-api",
                &[("LOOPNESS_REVIEW_POLL", poll)],
                &["review", "start", "api", "--folder", &name],
            ));
            assert_ne!(code, 0);
            if now() == before {
                break;
            }
        }
        assert!(error.contains(text), "poll {poll}, {age} seconds: {error}");
    }
    success(&run(
        &sandbox,
        &server,
        "codereview-api",
        &["review", "stop", "r1"],
    ));
    wait_until(10, "no part window", || {
        windows(&server) == ["agents", "codereview-api"]
    });

    // A review folder that Loopness cannot make, and a context and a state that it cannot write.
    let tasks = review_folder(&sandbox, "");
    write(&tasks.join("file"), "");
    refused(
        "codereview-api",
        &["api", "--folder", "file/sub"],
        "cannot make the folder",
    );
    std::fs::create_dir_all(tasks.join("r3/context.md")).unwrap();
    refused(
        "codereview-api",
        &["api", "--folder", "r3"],
        "cannot write the context of",
    );
    std::fs::create_dir_all(tasks.join("r4/state.json")).unwrap();
    refused(
        "codereview-api",
        &["api", "--folder", "r4"],
        "cannot write the state of",
    );
}

/// The step `name` of `state.json` of the review folder `folder`.
fn step(sandbox: &Sandbox, folder: &str, name: &str) -> serde_json::Value {
    let path = review_folder(sandbox, folder).join("state.json");
    let state: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap_or_default())
            .unwrap_or_default();
    state["steps"][name].clone()
}

#[test]
fn sc329_the_gate_of_the_runner_gives_an_error() {
    let (sandbox, server) = parts_session(
        "",
        &[("lint", "echo ok"), ("tests", "sleep 5; echo '1 passed'")],
    );
    sandbox.link("sleep");
    let no_parts = |what: &str| {
        wait_until(20, what, || {
            windows(&server) == ["agents", "codereview-api"]
        });
    };

    // The gate does not start: the runner runs a copy of Loopness, and an update removes the copy
    // after the start of the runner. Before the gate, the runner calls `has-session` 1 time. With
    // no program, the runner cannot tell the lead: its state keeps the cause. With no bundle and 2
    // skipped parts, no part starts before the end of the gate.
    let copy = sandbox.path("copy/loopness");
    common::copy_program(&copy);
    let armed = sandbox.path("armed");
    let real = loopness::detect::program::find("tmux").expect("tmux");
    sandbox.fake(
        "tmux",
        &format!(
            "case \"$*\" in\n*run-shell*) : > '{armed}' ;;\n*has-session*) if [ -e '{armed}' ]; then /bin/rm -f '{armed}' '{copy}'; fi ;;\nesac\nexec '{real}' \"$@\"",
            armed = armed.display(),
            copy = copy.display(),
            real = real.display()
        ),
    );
    success(
        &process::output(
            sandbox
                .command(&copy)
                .current_dir(sandbox.path("work/shop"))
                .env("LOOPNESS_AGENT", "codereview-api")
                .env("LOOPNESS_TMUX_SOCKET", &server.name)
                .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
                .env(POLL[0].0, POLL[0].1)
                .args([
                    "review",
                    "start",
                    "api",
                    "--folder",
                    "r1",
                    "--skip",
                    "tests,security",
                ])
                .stdin(Stdio::null()),
        )
        .unwrap(),
    );
    wait_until(20, "the end of the runner", || {
        step(&sandbox, "r1", "runner")["status"] == "done"
    });
    sandbox.link("tmux");
    assert!(!copy.exists());
    let gate = step(&sandbox, "r1", "gate");
    assert_eq!(gate["status"], "error", "{gate}");
    assert_eq!(
        gate["services"]["api"]["detail"],
        "api: the gate did not start"
    );
    no_parts("the runner closes the parts");

    // The gate ends with no report: it cannot start the shell of its checks.
    std::fs::remove_file(sandbox.path("bin/sh")).unwrap();
    success(&run_as(
        &sandbox,
        &server,
        "codereview-api",
        &POLL,
        &["review", "start", "api", "--folder", "r2"],
    ));
    let lead = pane(&server, "codereview-api");
    wait_until(30, "GATE ERROR", || {
        joined(&server, &lead).contains("got: GATE ERROR")
    });
    sandbox.link("sh");
    let text = joined(&server, &lead).replace('\n', "");
    assert!(
        text.contains("Remove the cause and run loopness review start again"),
        "{text}"
    );
    assert!(text.contains("— api error. The parts stopped."), "{text}");
    assert!(
        text.contains("/gate-api/gate.md. api: loopness: cannot start `sh`"),
        "{text}"
    );
    let gate = step(&sandbox, "r2", "gate");
    assert!(
        gate["services"]["api"]["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("cannot start `sh`")),
        "{gate}"
    );
    no_parts("the runner closes the parts");

    // A draft of a person stays in the input line of the lead: the runner tries 20 times, and then
    // it logs the exit code 4. With a poll of 0.05 seconds, the 20 tries take some seconds. The
    // draft comes after the end of the send of the last message: after its Enter, that send can
    // press Enter again when the input line has text.
    wait_until(10, "the end of the last message", || {
        std::fs::read_to_string(review_folder(&sandbox, "r2").join("runner.log"))
            .unwrap_or_default()
            .contains("message to codereview-api (send exit")
    });
    std::fs::remove_file(sandbox.path("bin/sh")).unwrap();
    server.raw(&["send-keys", "-t", &lead.0, "-l", "a draft"]);
    wait_until(10, "the draft", || {
        joined(&server, &lead).contains("❯ a draft")
    });
    success(&run_as(
        &sandbox,
        &server,
        "codereview-api",
        &[("LOOPNESS_REVIEW_POLL", "0.05")],
        &["review", "start", "api", "--folder", "r4"],
    ));
    let log = review_folder(&sandbox, "r4").join("runner.log");
    wait_until(30, "the last try", || {
        std::fs::read_to_string(&log)
            .unwrap_or_default()
            .contains("message to codereview-api (send exit")
    });
    sandbox.link("sh");
    let text = read(&log);
    assert!(
        text.contains("message to codereview-api (send exit 4): GATE ERROR"),
        "{text}"
    );
    let tries = read(&sandbox.path("work/shop/.loopness/state/loop.log"))
        .lines()
        .filter(|line| line.contains("(NOT sent: the input line has text)"))
        .count();
    assert_eq!(tries, 20);
    no_parts("the runner closes the parts");
    server.raw(&["send-keys", "-t", &lead.0, "Enter"]);
    wait_until(10, "the draft goes", || {
        joined(&server, &lead).contains("got: a draft")
    });

    // The runner cannot write its state: it tells the lead. As in `r1`, no part starts before the end
    // of the gate: the start of a part makes a lock file, and its error has a different text.
    success(&run_as(
        &sandbox,
        &server,
        "codereview-api",
        &POLL,
        &[
            "review",
            "start",
            "api",
            "--folder",
            "r3",
            "--skip",
            "tests,security",
        ],
    ));
    // The runner writes the step of the gate: then it runs, and its log file is open.
    wait_until(20, "the runner runs", || {
        step(&sandbox, "r3", "gate")["status"] == "running"
    });
    let folder = review_folder(&sandbox, "r3");
    let mode = Mode::set(&folder, 0o555, 0o755);
    wait_until(30, "REVIEW RUNNER ERROR", || {
        joined(&server, &lead).contains("got: REVIEW RUNNER ERROR")
    });
    drop(mode);
    let text = joined(&server, &lead).replace('\n', "");
    assert!(text.contains("cannot write"), "{text}");
}

#[test]
fn sc330_a_stop_while_the_parts_start() {
    let (sandbox, server) = parts_session(
        "",
        &[("lint", "echo ok"), ("tests", "sleep 5; echo '1 passed'")],
    );
    sandbox.link("sleep");
    let start = |folder: &str| {
        success(&run_as(
            &sandbox,
            &server,
            "codereview-api",
            &POLL,
            &["review", "start", "api", "--folder", folder],
        ));
    };
    // The runner stops, and no part window stays.
    let stopped = |folder: &str| {
        wait_until(20, "the stop of the runner", || {
            step(&sandbox, folder, "runner")["status"] == "stopped"
        });
        wait_until(10, "no part window", || {
            windows(&server) == ["agents", "codereview-api"]
        });
    };
    let stop_file = |folder: &str| review_folder(&sandbox, folder).join("stop");
    let write_stop = |folder: &str| format!("run-shell \": > '{}'\"", stop_file(folder).display());

    // Run the shell command `before` 1 time, when the runner of `folder` reads the part panes in its
    // first round: `state.json` has the last part then. The next step of the runner is the start of a
    // part. The review box reads the part panes too: it is not the runner.
    let in_the_round = |folder: &str, before: &str| {
        let real = loopness::detect::program::find("tmux").expect("tmux");
        let folder = review_folder(&sandbox, folder);
        sandbox.fake(
            "tmux",
            &format!(
                "case \"$*\" in *'#{{@loopness-review-part}}'*)\n  \
                 case \"$(/bin/ps -ww -o args= -p $PPID)\" in *'review run {folder}'*)\n    \
                 if [ ! -e '{done}' ] && /usr/bin/grep -q '\"security\"' '{folder}/state.json'; then\n      \
                 : > '{done}'\n      {before}\n    fi ;;\n  esac ;;\nesac\nexec '{real}' \"$@\"",
                folder = folder.display(),
                done = folder.join("hook.done").display(),
                real = real.display(),
            ),
        );
    };

    // Before the start of a part: the runner reads the part panes, then the stop.
    in_the_round("r1", &format!(": > '{}'", stop_file("r1").display()));
    start("r1");
    stopped("r1");
    assert!(review_folder(&sandbox, "r1").join("hook.done").exists());
    let log = read(&review_folder(&sandbox, "r1").join("runner.log"));
    assert!(!log.contains("started in"), "{log}");
    sandbox.link("tmux");

    // While the start of a part waits for the lock of a stop: the test takes the lock. 1 second
    // after the read of the part panes, a process writes the stop and gives the lock back.
    let lock = review_folder(&sandbox, "r2").join(".parts.lock");
    write(&lock, "");
    in_the_round(
        "r2",
        &format!(
            "( /bin/sleep 1; : > '{}'; /bin/rm -f '{}' ) >/dev/null 2>&1 &",
            stop_file("r2").display(),
            lock.display()
        ),
    );
    start("r2");
    stopped("r2");
    assert!(!lock.exists());
    let log = read(&review_folder(&sandbox, "r2").join("runner.log"));
    assert!(!log.contains("started in"), "{log}");
    sandbox.link("tmux");

    // While the window of a part opens.
    sandbox.tmux_before("*new-window*", &write_stop("r3"));
    start("r3");
    stopped("r3");
    assert!(sandbox.path("tmux-before.done").exists());

    // A stop closes the window of the first part while the runner sets it up: the step of the
    // runner on that window fails, and the runner ends as stopped.
    sandbox.tmux_before(
        "*set-option*@loopness-review-part*",
        &format!(
            "kill-window -t '=shop:codereview-api-tests' \\; {}",
            write_stop("r4")
        ),
    );
    start("r4");
    stopped("r4");
    assert!(sandbox.path("tmux-before.done").exists());
    let log = read(&review_folder(&sandbox, "r4").join("runner.log"));
    assert!(log.contains("runner: stopped ("), "{log}");
    sandbox.link("tmux");
}

#[test]
fn sc331_the_edges_of_status_stop_and_wait_gate() {
    let (sandbox, server) = parts_session("", &[("lint", "echo ok")]);
    let review = |args: &[&str]| {
        let mut all = vec!["review"];
        all.extend(args);
        run(&sandbox, &server, "codereview-api", &all)
    };
    let state = |folder: &str, steps: &str| {
        write(
            &review_folder(&sandbox, folder).join("state.json"),
            &format!(
                "{{\"review\":{{\"folder\":\"\",\"lead\":\"codereview-api\",\"base\":\"HEAD\",\"services\":[],\"bundle\":\"\",\"scenarios\":\"\",\"plans\":[],\"skip\":[],\"codereview\":\"\"}},\"mode\":\"parts\",\"cause\":\"a cause\",\"steps\":{{{steps}}}}}"
            ),
        );
    };
    // The window of a part of a different reviewer: a stop of `codereview-api` keeps it.
    let other = server.raw(&[
        "new-window",
        "-d",
        "-P",
        "-F",
        "#{pane_id}",
        "-t",
        "=shop",
        "-n",
        "codereview-web-tests",
        "/bin/sleep 600",
    ]);
    let other = other.trim();
    server.raw(&[
        "set-option",
        "-p",
        "-t",
        other,
        "@loopness-review-part",
        "tests",
    ]);
    server.raw(&[
        "set-option",
        "-p",
        "-t",
        other,
        "@loopness-review-lead",
        "codereview-web",
    ]);
    // A runner that does not run: nothing to stop.
    state("s1", r#""runner":{"status":"done"}"#);
    assert_eq!(success(&review(&["stop", "s1"])).trim(), "nothing to stop");
    // A stop file that Loopness cannot write.
    state("s2", r#""runner":{"status":"running"}"#);
    std::fs::create_dir_all(review_folder(&sandbox, "s2").join("stop")).unwrap();
    let (_, error) = failure(&review(&["stop", "s2"]));
    assert!(error.contains("cannot stop the runner of"), "{error}");
    // The status shows only the steps of the state.
    state("s3", r#""gate":{"status":"green"}"#);
    let status = success(&review(&["status", "s3"]));
    assert!(status.contains("mode parts (a cause)"), "{status}");
    assert!(status.contains("gate"), "{status}");
    assert!(!status.contains("security"), "{status}");
    // The detail of a service, and no tests result.
    state(
        "s4",
        r#""gate":{"status":"error","services":{"api":{"verdict":"error","tests":"","detail":"api: a cause"}}}"#,
    );
    let text = String::from_utf8_lossy(&review(&["wait-gate", "s4"]).stdout).into_owned();
    assert!(
        text.contains("api: error, tests no result — api: a cause."),
        "{text}"
    );
    // A folder with no state.
    let (_, error) = failure(&review(&["wait-gate", "s5"]));
    assert!(error.contains("no state.json in"), "{error}");

    // `api` has no tests command: the runner skips the tests part, and the tests result of the
    // gate (`skip`) does not skip it again.
    success(&run_as(
        &sandbox,
        &server,
        "codereview-api",
        &POLL,
        &["review", "start", "api", "--folder", "r1"],
    ));
    // The correctness part starts after the check of the tests result of the gate.
    wait_until(20, "the correctness part", || {
        step(&sandbox, "r1", "correctness")["status"] == "running"
    });
    assert_eq!(step(&sandbox, "r1", "gate")["status"], "green");
    let tests = step(&sandbox, "r1", "tests");
    assert_eq!(tests["status"], "skipped", "{tests}");
    assert_eq!(tests["detail"], "a service has no tests command", "{tests}");
    success(&review(&["stop", "r1"]));
    assert!(windows(&server).contains(&"codereview-web-tests".to_string()));
}

#[test]
fn sc332_the_edges_of_the_rows_of_the_review_box() {
    use loopness::review::boxes::{Color, Lead, Row, render, rows};
    use loopness::review::parts::{Review, ReviewService, State, Step};
    use std::collections::BTreeMap;

    let texts = |rows: &[Row]| -> Vec<String> {
        rows.iter()
            .map(|row| format!("{} {}", row.label, row.text))
            .collect()
    };
    let none = BTreeMap::new();
    assert_eq!(
        texts(&rows(&Lead::default(), None, &none, 0)),
        ["lead the lead pane is closed"]
    );
    let lead = |mode: &str| Lead {
        pane: Some(PaneId("%9".to_string())),
        state: "idle".to_string(),
        mode: mode.to_string(),
        ..Lead::default()
    };
    assert_eq!(
        texts(&rows(&lead("solo"), None, &none, 0))[1],
        "solo the lead does the gate and the 4 parts"
    );
    // A done part with no start has no time, a skipped part with no detail does not apply, and a
    // part with an error and no detail shows its state.
    let state = |gate: &str| {
        let mut steps = BTreeMap::new();
        let step = |status: &str, findings: Option<usize>| Step {
            status: status.to_string(),
            findings,
            ..Step::default()
        };
        steps.insert("gate".to_string(), step(gate, None));
        steps.insert("correctness".to_string(), step("done", Some(0)));
        steps.insert("scenarios".to_string(), step("done", Some(1)));
        steps.insert("tests".to_string(), step("skipped", None));
        steps.insert("security".to_string(), step("error", None));
        State {
            review: Review {
                folder: "/tmp-review".to_string(),
                services: vec![ReviewService {
                    name: "api".to_string(),
                    ..ReviewService::default()
                }],
                ..Review::default()
            },
            mode: "parts".to_string(),
            steps,
            ..State::default()
        }
    };
    let shown = |gate: &str| texts(&rows(&lead("parts"), Some(&state(gate)), &none, 100));
    assert_eq!(shown("")[1], "gate waiting");
    assert_eq!(
        shown("red")[1],
        "gate red: the review goes back to the service"
    );
    assert_eq!(shown("incomplete")[1], "gate incomplete: a check stopped");
    assert_eq!(shown("error")[1], "gate error: the gate cannot run");
    assert_eq!(shown("lost")[1], "gate lost");
    assert_eq!(
        shown("green")[2..],
        [
            "correctness no findings",
            "scenarios 1 finding",
            "tests skipped: does not apply",
            "security error",
        ]
    );
    // A done part with no finding is green.
    assert_eq!(
        rows(&lead("parts"), Some(&state("green")), &none, 100)[2].color,
        Color::Green
    );
    // The lead waits, or it waits for the parts while the gate runs, a part waits or runs, or a
    // part pane is busy. With no state, a busy part pane does not count.
    let lead_text = |state: Option<&State>, parts: &BTreeMap<String, (PaneId, String)>| {
        texts(&rows(&lead("parts"), state, parts, 100))[0].clone()
    };
    assert_eq!(lead_text(Some(&state("green")), &none), "lead waits");
    assert_eq!(
        lead_text(Some(&state("running")), &none),
        "lead waits for the parts"
    );
    for status in ["waiting", "running"] {
        let mut works = state("green");
        works.steps.get_mut("tests").unwrap().status = status.to_string();
        assert_eq!(
            lead_text(Some(&works), &none),
            "lead waits for the parts",
            "{status}"
        );
    }
    let mut busy = BTreeMap::new();
    busy.insert(
        "tests".to_string(),
        (PaneId("%5".to_string()), "busy".to_string()),
    );
    assert_eq!(
        lead_text(Some(&state("green")), &busy),
        "lead waits for the parts"
    );
    assert_eq!(lead_text(None, &busy), "lead waits");
    // A lead pane with no state yet starts.
    let starting = Lead {
        state: String::new(),
        ..lead("parts")
    };
    assert_eq!(texts(&rows(&starting, None, &none, 0))[0], "lead starting");
    // The lines with no color.
    let lines = render(&rows(&lead("parts"), None, &none, 0), 40, 0, false);
    assert_eq!(lines, [" ▇ lead        waits"]);
    // With color, the mark has the color of its state, and a row that runs has the color of the
    // loader. The loader starts again after its 10 frames: frame 13 is frame 3.
    let running = rows(&lead("parts"), Some(&state("running")), &none, 100);
    let lines = render(&running[1..2], 60, 13, true);
    assert!(
        lines[0].starts_with("\x1b[1;38;5;214m ▅ \x1b[0;97mgate"),
        "{lines:?}"
    );
    let red = rows(&lead("parts"), Some(&state("red")), &none, 100);
    let lines = render(&red[1..2], 60, 0, true);
    assert!(
        lines[0].starts_with("\x1b[1;38;5;196m ▇ \x1b[0;1;97mgate"),
        "{lines:?}"
    );
}

#[test]
fn sc333_the_review_box_in_the_session() {
    // The tests check of the gate waits for the file `go` of the test. When the test stops
    // early, the sandbox folder goes, and its `sleep` goes too. Then `sleep` fails, and the loop
    // ends: it does not use all the CPU.
    let (sandbox, server) = parts_session(
        "",
        &[
            ("lint", "echo ok"),
            (
                "tests",
                "while [ ! -e ../go ]; do sleep 0.1 || exit 1; done; echo '1 passed'",
            ),
        ],
    );
    sandbox.link("sleep");
    let terminal = Terminal::attach(&server, "shop", 200, 50);
    // Outside a pane, the box does not start: its size would change the current pane of tmux.
    let (_, error) = failure(&sandbox.session_program(
        &server,
        "work/shop",
        &["review", "box", "codereview-api"],
    ));
    assert!(error.contains("the review box runs in its pane"), "{error}");
    let review_box = box_of(&server, "codereview-api").unwrap();
    let lead = pane(&server, "codereview-api");
    let height = || {
        server
            .raw(&["display", "-p", "-t", &review_box.0, "#{pane_height}"])
            .trim()
            .to_string()
    };
    // A minimized box keeps its size when its rows change: it keeps 1 row in solo mode, which has
    // 2 rows. The box reads each second.
    wait_until(10, "the box of 1 row", || height() == "1");
    server.raw(&[
        "set-option",
        "-p",
        "-t",
        &review_box.0,
        "@loopness-height",
        "5",
    ]);
    success(&run(
        &sandbox,
        &server,
        "codereview-api",
        &["review", "start", "api", "--folder", "r0", "--solo"],
    ));
    sleep(Duration::from_secs(2));
    assert_eq!(height(), "1");
    server.raw(&[
        "set-option",
        "-p",
        "-u",
        "-t",
        &review_box.0,
        "@loopness-height",
    ]);
    let bundle = sandbox.path("work/shop/.loopness/the-architect/tasks/b1");
    write(&bundle.join("scenarios.md"), "# Scenarios\n");
    // A part window of a different reviewer with a CLI that waits for a person, at a window index
    // after the part windows of `api`: the box of `api` does not show it.
    let other = server.raw(&[
        "new-window",
        "-d",
        "-P",
        "-F",
        "#{pane_id}",
        "-t",
        "=shop:99",
        "-n",
        "codereview-web-scenarios",
        "/bin/sleep 600",
    ]);
    let other = other.trim().to_string();
    for (option, value) in [
        ("@loopness-review-part", "scenarios"),
        ("@loopness-review-lead", "codereview-web"),
        ("@loopness-waiting", "1"),
    ] {
        server.raw(&["set-option", "-p", "-t", &other, option, value]);
    }
    success(&run_as(
        &sandbox,
        &server,
        "codereview-api",
        &POLL,
        &[
            "review",
            "start",
            "api",
            "--folder",
            "r1",
            "--skip",
            "correctness,tests,security",
            "--bundle",
            bundle.to_str().unwrap(),
        ],
    ));
    wait_for(&server.tmux, &review_box, "scenarios   running");
    // The loader of a row that runs moves: its mark changes.
    let mark = || {
        server
            .tmux
            .capture(&review_box)
            .unwrap()
            .lines()
            .find(|line| line.contains("scenarios   running"))
            .and_then(|line| line.trim_start().chars().next())
    };
    let first = mark();
    assert!(first.is_some());
    wait_until(2, "a new mark of the loader", || {
        mark().is_some_and(|next| Some(next) != first)
    });
    server.raw(&["kill-window", "-t", &other]);
    // A press on the line `line` of the box: line 2 is the gate.
    let press = |line: usize| {
        server.raw(&[
            "send-keys",
            "-t",
            &review_box.0,
            "-l",
            &format!("\x1b[<0;5;{line}M"),
        ]);
    };
    // The gate runs and has no report yet: a click on its row does nothing. A click below the rows
    // does nothing.
    press(2);
    press(20);
    sleep(Duration::from_millis(500));
    assert!(!terminal.screen().contains('╭'), "{}", terminal.screen());
    // With its report, a click on the gate row shows the report in a popup. Enter closes it.
    write(&sandbox.path("work/shop/go"), "");
    let report = review_folder(&sandbox, "r1").join("gate-api/gate.md");
    wait_until(20, "the report of the gate", || report.is_file());
    press(2);
    terminal.wait_for("GATE REPORT · api");
    terminal.wait_for("# Gate: api — GREEN");
    terminal.keys(&["Enter"]);
    terminal.wait_gone("GATE REPORT · api");
    // With no tmux client, a click on the gate row opens no popup, and the box goes on. The part
    // waits for a person. The box reads each second, and the click does not make the next read
    // come later: a later read comes 2 seconds or more after the click.
    server.raw(&["detach-client", "-s", "=shop"]);
    let part = pane(&server, "codereview-api-scenarios");
    server.raw(&["set-option", "-p", "-t", &part.0, "@loopness-waiting", "1"]);
    let pressed = Instant::now();
    press(2);
    wait_for(&server.tmux, &review_box, "scenarios   waits for a person");
    assert!(
        pressed.elapsed() < Duration::from_millis(1900),
        "{:?}",
        pressed.elapsed()
    );
    // The lead waits for a person: the box tells it.
    let text = server.tmux.capture(&review_box).unwrap();
    assert!(!text.contains("lead        waits for a person"), "{text}");
    server.raw(&["set-option", "-p", "-t", &lead.0, "@loopness-waiting", "1"]);
    wait_for(&server.tmux, &review_box, "lead        waits for a person");
    server.raw(&["set-option", "-p", "-u", "-t", &lead.0, "@loopness-waiting"]);

    // In a zoomed window, the box keeps its size when its rows change.
    let before = height();
    server.raw(&["resize-pane", "-Z", "-t", &pane(&server, "api").0]);
    success(&run(
        &sandbox,
        &server,
        "codereview-api",
        &["review", "start", "api", "--folder", "r2", "--solo"],
    ));
    wait_for(&server.tmux, &review_box, "solo");
    sleep(Duration::from_millis(1500));
    assert_eq!(height(), before);
    server.raw(&["resize-pane", "-Z", "-t", &pane(&server, "api").0]);

    // The CLI of the lead ends, then its pane closes: the box tells it, then the box ends. The box
    // is alone in its window first: it keeps the size of the window when its rows change.
    server.raw(&["respawn-pane", "-k", "-t", &lead.0, "true"]);
    wait_for(&server.tmux, &review_box, "the CLI ended");
    server.raw(&["break-pane", "-d", "-s", &review_box.0]);
    let alone = height();
    server.raw(&["kill-pane", "-t", &lead.0]);
    wait_for(&server.tmux, &review_box, "the lead pane is closed");
    assert_eq!(height(), alone);
    // The window of the box has no `remain-on-exit`: the pane of a box that ended goes.
    wait_until(15, "the end of the box", || {
        !server
            .raw(&["list-panes", "-a", "-F", "#{pane_id}"])
            .lines()
            .any(|pane| pane == review_box.0)
    });
}

#[test]
fn sc305_the_edges_of_the_reviewers() {
    // The limit of a scheduled close, for a person.
    assert_eq!(
        loopness::session::reviewer::limit_text(1800.0),
        "30 minutes"
    );
    assert_eq!(loopness::session::reviewer::limit_text(5.0), "5 seconds");

    let (sandbox, server) = session(&["api", "web"], "");
    let architect = |args: &[&str]| run(&sandbox, &server, "architect", args);
    let refused = |args: &[&str], text: &str| {
        let (code, error) = failure(&architect(args));
        assert_eq!(code, 2, "{args:?}: {error}");
        assert!(error.contains(text), "{args:?}: {error}");
    };
    refused(
        &["reviewer", "close", "codereview-x"],
        "no pane with the name `codereview-x`. The reviewers: none",
    );

    // A service 2 times: 1 reviewer for it.
    success(&architect(&["reviewer", "open", "api", "api"]));
    let lead = pane(&server, "codereview-api");
    wait_for(&server.tmux, &lead, "agent=codereview-api");
    refused(
        &["reviewer", "close", "codereview-x"],
        "The reviewers: codereview-api",
    );
    refused(
        &["reviewer", "open", "web", "--name", "api"],
        "a pane with the name `codereview-api` exists",
    );

    // The list shows the state and a scheduled close. A close job with no schedule ends, and the
    // reviewer stays.
    server.raw(&["set-option", "-p", "-t", &lead.0, "@loopness-state", "idle"]);
    server.raw(&[
        "set-option",
        "-p",
        "-t",
        &lead.0,
        "@loopness-review-close",
        "1",
    ]);
    let text = success(&architect(&["reviewer", "list"]));
    assert!(text.contains("state: idle"), "{text}");
    assert!(text.contains("close scheduled"), "{text}");
    server.raw(&[
        "set-option",
        "-p",
        "-u",
        "-t",
        &lead.0,
        "@loopness-review-close",
    ]);
    success(&sandbox.session_program(
        &server,
        "work/shop",
        &["reviewer", "close-when-idle", "codereview-api"],
    ));
    assert!(try_pane(&server, "codereview-api").is_some());
    // The job of a reviewer with no pane ends.
    success(&sandbox.session_program(
        &server,
        "work/shop",
        &["reviewer", "close-when-idle", "codereview-gone"],
    ));

    // A REVIEW COMPLETE from an agent with a pane that is not a reviewer marks nothing.
    open(&sandbox, &server, &["web"]);
    success(&run(
        &sandbox,
        &server,
        "web",
        &["send", "architect", "REVIEW COMPLETE — tasks/x/ — web"],
    ));
    let events = read(&sandbox.path("work/shop/.loopness/state/reviews.jsonl"));
    assert!(!events.contains("\"report\""), "{events}");
    success(&architect(&["pane", "close", "web"]));

    // A person closed the box: the close closes the window of the lead.
    let review_box = box_of(&server, "codereview-api").expect("the box");
    server.raw(&["kill-pane", "-t", &review_box.0]);
    success(&architect(&[
        "reviewer",
        "close",
        "codereview-api",
        "--force",
    ]));
    assert!(try_pane(&server, "codereview-api").is_none());

    // A pane opens while loopness places the box.
    sandbox.tmux_before(
        "*'list-panes -t @'*'pane_dead}'",
        "split-window -d -t =shop:agents",
    );
    let text = success(&architect(&["reviewer", "open", "web"]));
    assert!(
        text.contains("codereview-web: the box did not get its place"),
        "{text}"
    );
    sandbox.link("tmux");

    // No folder of codereview.
    std::fs::remove_dir_all(sandbox.path("work/shop/.loopness/codereview")).unwrap();
    refused(
        &["reviewer", "open", "api"],
        "the folder of `codereview` does not exist",
    );

    // A tmux older than 3.7: the title line of the window of the lead tells the keys of the back.
    let (sandbox, server) = session(&["api"], "");
    let real = loopness::detect::program::find("tmux").expect("tmux on the PATH");
    sandbox.fake(
        "tmux",
        &format!(
            "for arg in \"$@\"; do [ \"$arg\" = -V ] && {{ printf 'tmux 3.6\\n'; exit 0; }}; done\nexec {} \"$@\"",
            real.display()
        ),
    );
    reviewer(&sandbox, &server, "api");
    let format = server.raw(&[
        "show-options",
        "-w",
        "-v",
        "-t",
        "=shop:codereview-api",
        "pane-border-format",
    ]);
    assert!(
        format.ends_with("back: the tmux prefix, then l"),
        "{format}"
    );
}

#[test]
fn sc579_the_parts_start_while_the_gate_runs() {
    let config = "[reviewers]\nmode = \"parts\"\nsmall_diff_lines = 1\n";
    let (sandbox, server) = session(&["api", "web"], config);
    sandbox.link("sleep");
    // Each gate waits for the file `go`. Its tests then have no tool.
    let tests =
        "echo start >> ../gates; while [ ! -e ../go ]; do sleep 0.1 || exit 1; done; nosuchtool";
    for service in ["api", "web"] {
        let folder = format!("work/shop/{service}");
        sandbox.git(&folder, &["init", "--quiet"]);
        write(&sandbox.path(&format!("{folder}/calc.py")), "1\n2\n3\n");
        sandbox.git(&folder, &["add", "-A"]);
        sandbox.git(&folder, &["commit", "--quiet", "-m", "first"]);
        write(&sandbox.path(&format!("{folder}/calc.py")), "one\n");
        success(&sandbox.loopness("work/shop", &["service", "set", service, "--tests", tests]));
    }
    open(&sandbox, &server, &["api", "web"]);
    let lead = "codereview-api-web";
    let open = ["reviewer", "open", "api", "web", "--name", "api-web"];
    success(&run(&sandbox, &server, "architect", &open));
    wait_for(&server.tmux, &pane(&server, lead), &format!("agent={lead}"));
    let bundle = sandbox.path("work/shop/.loopness/the-architect/tasks/b1");
    write(&bundle.join("scenarios.md"), "# Scenarios\n");
    let bundle = bundle.display().to_string();
    let args = [
        "review", "start", "api", "web", "--folder", "r1", "--bundle", &bundle,
    ];

    success(&run_as(&sandbox, &server, lead, &POLL, &args));

    let gates = sandbox.path("work/shop/gates");
    wait_until(60, "the 2 gates", || {
        std::fs::read_to_string(&gates).unwrap_or_default() == "start\nstart\n"
    });
    let status = |part: &str| step(&sandbox, "r1", part)["status"].clone();
    for part in ["scenarios", "tests", "security"] {
        wait_until(60, part, || status(part) == "running");
    }
    assert_eq!(status("gate"), "running");
    assert_eq!(status("correctness"), "waiting");
    let window = |part: &str| windows(&server).contains(&format!("{lead}-{part}"));
    assert!(window("tests"));

    // The end of the gates, while the tests part works.
    write(&sandbox.path("work/shop/go"), "");
    wait_until(60, "the end of the tests part", || {
        status("tests") == "skipped"
    });
    assert_eq!(
        step(&sandbox, "r1", "tests")["detail"],
        "the tests of the gate did not pass"
    );
    assert!(!window("tests"));
    for part in ["scenarios", "security"] {
        assert_eq!(status(part), "running");
        assert!(window(part), "{part}");
    }
    assert_eq!(status("gate"), "green");
}

/// Put a `tmux` into `bin/` that writes each `select-layout` call as 1 line into `calls/layouts`. The
/// first `errors` calls end with an error and change nothing.
fn count_layouts(sandbox: &Sandbox, errors: usize) {
    let real = loopness::detect::program::find("tmux").expect("tmux");
    let calls = sandbox.path("calls/layouts");
    write(&calls, "");
    sandbox.fake(
        "tmux",
        &format!(
            "case \" $* \" in\n*' select-layout '*)\n  echo call >> '{calls}'\n  count=0\n  \
             while read -r line; do count=$((count + 1)); done < '{calls}'\n  \
             if [ \"$count\" -le {errors} ]; then echo 'no layout' >&2; exit 1; fi ;;\n\
             esac\nexec '{real}' \"$@\"",
            calls = calls.display(),
            real = real.display(),
        ),
    );
}

#[test]
fn sc597_the_height_of_the_review_box() {
    let (sandbox, server) = session(&["api"], "");
    change(&sandbox, &[("lint", "echo ok")]);
    open(&sandbox, &server, &["api"]);
    reviewer(&sandbox, &server, "api");
    let review_box = box_of(&server, "codereview-api").expect("the review box");
    let height = || server.raw(&["display", "-p", "-t", &review_box.0, "#{pane_height}"]);
    let layouts = || read(&sandbox.path("calls/layouts")).lines().count();
    wait_until(10, "the box of 1 row", || height() == "1");
    // The box has its height: it asks for no layout.
    count_layouts(&sandbox, 1);
    sleep(Duration::from_millis(2500));
    assert_eq!(layouts(), 0);

    success(&run(
        &sandbox,
        &server,
        "codereview-api",
        &["review", "start", "api", "--folder", "r1"],
    ));

    // The first change of the height gives an error.
    wait_until(10, "the lost try", || layouts() >= 1);
    // The next read tries again. The count of the calls below shows that it was the second try: a limit
    // of real time would fail on a slow computer.
    wait_until(30, "the box of 2 rows", || height() == "2");
    let screen = wait_for(&server.tmux, &review_box, "the mode of loopness.toml");
    assert!(screen.contains("lead        starting"), "{screen}");
    assert!(
        screen.contains("solo        the lead does the gate"),
        "{screen}"
    );
    sleep(Duration::from_millis(2500));
    assert_eq!(layouts(), 2, "no new height");

    // A box that a person minimized keeps its 1 row, and a box with a wrong height in a zoomed window
    // keeps it until the zoom ends.
    success(&run(
        &sandbox,
        &server,
        "architect",
        &["pane", "minimize", "codereview-api"],
    ));
    wait_until(10, "the minimized box", || height() == "1");
    let minimized = layouts();
    sleep(Duration::from_millis(2500));
    assert_eq!((height().as_str(), layouts()), ("1", minimized));
    let api = pane(&server, "api").0;
    server.raw(&["resize-pane", "-Z", "-t", &api]);
    server.raw(&[
        "set-option",
        "-p",
        "-u",
        "-t",
        &review_box.0,
        "@loopness-height",
    ]);
    sleep(Duration::from_millis(2500));
    assert_eq!((height().as_str(), layouts()), ("1", minimized));
    server.raw(&["resize-pane", "-Z", "-t", &api]);
    wait_until(10, "the box of 2 rows after the zoom", || height() == "2");
}

/// Start the review of `api` in solo mode: its box needs 2 rows.
fn solo_review(sandbox: &Sandbox, server: &TmuxServer) {
    let args = ["review", "start", "api", "--folder", "r1"];
    success(&run(sandbox, server, "codereview-api", &args));
}

/// The box of the review of `api` needs 1 more row. `change` runs directly after the box read the
/// layout for its new height, and before it writes. The result: the height of the box.
fn change_before_the_write(
    sandbox: &Sandbox,
    server: &TmuxServer,
    change: impl Fn(&PaneId) -> String,
) -> impl Fn() -> String {
    self::change(sandbox, &[("lint", "echo ok")]);
    open(sandbox, server, &["api", "web"]);
    reviewer(sandbox, server, "api");
    let review_box = box_of(server, "codereview-api").expect("the review box");
    let (tmux, own) = (server.tmux.clone(), review_box.0.clone());
    let height = move || tmux.display(&own, "#{pane_height}").unwrap();
    wait_until(10, "the box of 1 row", || height() == "1");
    // Only the box reads the marks of the minimized panes in a list, after it read the layout.
    sandbox.tmux_before("*list-panes*@loopness-height*", &change(&review_box));
    solo_review(sandbox, server);
    let done = sandbox.path("tmux-before.done");
    wait_until(10, "the change before the write", || done.exists());
    height
}

#[test]
fn sc597_a_move_before_the_box_writes() {
    let (sandbox, server) = session(&["api", "web"], "");
    let web = || pane(&server, "web").0;

    let height = change_before_the_write(&sandbox, &server, |own| {
        format!("swap-pane -d -s {} -t {}", own.0, web())
    });

    // The next read of the box tries again.
    wait_until(30, "the box of 2 rows", || height() == "2");
    sleep(Duration::from_millis(2500));
    assert_eq!(height(), "2");
    // Before the move, the box was between the 2 services.
    let column = ["architect", "api", "web", "codereview-api"];
    assert_eq!(server.columns("shop"), [column]);
}

#[test]
fn sc597_a_zoom_before_the_box_writes() {
    let (sandbox, server) = session(&["api", "web"], "");
    let api = || pane(&server, "api").0;
    let zoomed = || server.raw(&["display", "-p", "-t", &api(), "#{window_zoomed_flag}"]);

    let height = change_before_the_write(&sandbox, &server, |_| {
        format!("resize-pane -Z -t {}", api())
    });

    sleep(Duration::from_millis(2500));
    assert_eq!(zoomed(), "1");
    server.raw(&["resize-pane", "-Z", "-t", &api()]);
    wait_until(30, "the box of 2 rows after the zoom", || height() == "2");
}

/// A person moves `web` to `api` with `join-pane` and `flags`. Then the list of the panes in tmux can
/// have an other order than the layout. The box of `api` gets 1 more row, and each pane keeps its
/// place. The result: the columns.
fn columns_after_a_join(flags: &[&str]) -> Vec<Vec<String>> {
    let (sandbox, server) = session(&["api", "web"], "");
    server.raw(&["resize-window", "-t", "=shop:agents", "-x", "300"]);
    change(&sandbox, &[("lint", "echo ok")]);
    open(&sandbox, &server, &["api", "web"]);
    reviewer(&sandbox, &server, "api");
    let review_box = box_of(&server, "codereview-api").expect("the review box");
    let height = || server.raw(&["display", "-p", "-t", &review_box.0, "#{pane_height}"]);
    wait_until(10, "the box of 1 row", || height() == "1");
    let (api, web) = (pane(&server, "api").0, pane(&server, "web").0);
    let join = [&["join-pane", "-d"], flags, &["-s", &web, "-t", &api]].concat();
    server.raw(&join);
    let columns = server.columns("shop");

    solo_review(&sandbox, &server);

    wait_until(30, "the box of 2 rows", || height() == "2");
    sleep(Duration::from_millis(2500));
    assert_eq!(height(), "2");
    assert_eq!(server.columns("shop"), columns);
    columns
}

#[test]
fn sc597_a_box_after_a_join_with_full_height() {
    let columns = columns_after_a_join(&["-f", "-h"]);
    assert!(columns.contains(&vec!["web".to_string()]), "{columns:?}");
}

#[test]
fn sc597_a_box_after_a_join_above() {
    let columns = columns_after_a_join(&["-b", "-v"]);
    let column = ["web", "api", "codereview-api"].map(str::to_string);
    assert!(columns.contains(&column.to_vec()), "{columns:?}");
}

#[test]
fn sc597_a_minimized_service_above_its_box() {
    let (sandbox, server) = session(&["api"], "");
    // The service and its box are alone in their column: no other pane can take the rows.
    server.raw(&["resize-window", "-t", "=shop:agents", "-x", "400"]);
    change(&sandbox, &[("lint", "echo ok")]);
    open(&sandbox, &server, &["api"]);
    reviewer(&sandbox, &server, "api");
    let review_box = box_of(&server, "codereview-api").expect("the review box");
    let height_of = |pane: &PaneId| -> usize {
        let height = server.raw(&["display", "-p", "-t", &pane.0, "#{pane_height}"]);
        height.trim().parse().unwrap()
    };
    let api = pane(&server, "api");
    wait_until(10, "the box of 1 row", || height_of(&review_box) == 1);
    let before = height_of(&api);
    assert!(before > 40, "{before}");
    let minimize = || {
        let args = ["pane", "minimize", "api"];
        success(&run(&sandbox, &server, "architect", &args));
    };

    minimize();

    // The box reads each second. It has all the other rows, and it does not give them to `api`.
    for _ in 0..7 {
        assert_eq!(height_of(&api), 1);
        assert_eq!(height_of(&review_box), before);
        sleep(Duration::from_millis(500));
    }
    // The rows of the box change: `api` stays minimized. Then the person opens it again.
    solo_review(&sandbox, &server);
    wait_for(&server.tmux, &review_box, "the mode of loopness.toml");
    sleep(Duration::from_millis(2500));
    assert_eq!(height_of(&api), 1);
    minimize();
    wait_until(10, "the box of 2 rows", || height_of(&review_box) == 2);
    assert_eq!(height_of(&api), before - 1);
    // The mark can stay on a pane that has its rows again: only a pane of 1 row is minimized. So `api`
    // takes the rows when the box has too many.
    let mark = ["set-option", "-p", "-t", &api.0, "@loopness-height", "5"];
    server.raw(&mark);
    server.raw(&["resize-pane", "-t", &review_box.0, "-y", "6"]);
    wait_until(10, "the box of 2 rows again", || {
        height_of(&review_box) == 2
    });
    assert_eq!(height_of(&api), before - 1);
}

#[test]
fn sc597_a_box_at_the_top_of_a_column() {
    let (sandbox, server) = session(&["api", "web", "app"], "");
    server.raw(&["resize-window", "-t", "=shop:agents", "-x", "300"]);
    change(&sandbox, &[("lint", "echo ok")]);
    // `api` has no pane: the box gets the place of a new pane, and `app` comes below it.
    reviewer(&sandbox, &server, "api");
    open(&sandbox, &server, &["web"]);
    open(&sandbox, &server, &["app"]);
    let review_box = box_of(&server, "codereview-api").expect("the review box");
    let fact = |name: &str| {
        let format = format!("#{{{name}}}");
        server.raw(&["display", "-p", "-t", &review_box.0, &format])
    };
    // The title line of the box is the first row of the window.
    assert_eq!(fact("pane_top"), "1");

    solo_review(&sandbox, &server);

    wait_until(10, "the box of 2 rows", || fact("pane_height") == "2");
    let screen = wait_for(&server.tmux, &review_box, "the mode of loopness.toml");
    assert!(screen.contains("lead        starting"), "{screen}");
    // The height is correct: the box asks for no more.
    count_layouts(&sandbox, 0);
    sleep(Duration::from_millis(2500));
    assert_eq!(read(&sandbox.path("calls/layouts")), "");
    assert_eq!(fact("pane_height"), "2");
}

/// A link at `name` of the folder `folder` to a new file with 5 lines. The result is that file.
fn link_in(folder: &std::path::Path, target: &std::path::Path, name: &str) -> std::path::PathBuf {
    let target = target.join(name);
    write(&target, "1\n2\n3\n4\n5\n");
    std::fs::create_dir_all(folder.join(name).parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&target, folder.join(name)).unwrap();
    target
}

#[test]
fn sc607_the_files_of_a_review_folder() {
    let (sandbox, server) = parts_session("", &[("lint", "sleep 30")]);
    sandbox.link("sleep");
    sandbox.link("ln");
    let folder = review_folder(&sandbox, "r1");
    let outside = sandbox.path("outside");
    let names = [".runner.lock", "gate.stop", "context.md", "message.txt"];
    let targets = names.map(|name| link_in(&folder, &outside, name));
    // `exec` keeps the process ID of the shell: SC609 for `state.json`. The second name is the name
    // of version 0.7.0.
    let state = link_in(&outside, &outside.join("target"), "state.json");
    let script = format!(
        "for name in .state-$$.tmp .state.json.$$; do ln -s '{}' '{}'/$name; done; \
         exec '{}' review start api --folder r1 --skip scenarios,tests,security",
        state.display(),
        folder.display(),
        env!("CARGO_BIN_EXE_loopness")
    );
    let mut start = sandbox.command("sh");
    start
        .args(["-c", &script])
        .current_dir(sandbox.path("work/shop"))
        .env("LOOPNESS_AGENT", "codereview-api")
        .env("LOOPNESS_TMUX_SOCKET", &server.name)
        .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
        .env(POLL[0].0, POLL[0].1)
        .stdin(Stdio::null());
    success(&process::output(&mut start).unwrap());
    wait_until(20, "the gate runs", || {
        step(&sandbox, "r1", "gate")["status"] == "running"
    });
    // Links with no target: the runner stops when it sees a target.
    let stops = ["stop", "gate.stop"].map(|name| {
        let target = link_in(&folder, &outside.join("stops"), name);
        std::fs::remove_file(&target).unwrap();
        target
    });
    success(&run(
        &sandbox,
        &server,
        "codereview-api",
        &["review", "stop", "r1"],
    ));
    wait_until(20, "the end of the runner", || {
        step(&sandbox, "r1", "runner")["status"] == "stopped"
    });

    for target in targets.iter().chain([&state]) {
        assert_eq!(read(target), "1\n2\n3\n4\n5\n", "{}", target.display());
    }
    for target in stops {
        assert!(!target.exists(), "{}", target.display());
    }
    for name in [
        ".runner.lock",
        "context.md",
        "state.json",
        "stop",
        "gate.stop",
    ] {
        let meta = std::fs::symlink_metadata(folder.join(name)).unwrap();
        assert!(meta.is_file(), "{name}");
    }
    let log = log(&sandbox);
    let line = "removed a symbolic link: `.loopness/codereview/tasks/r1/.runner.lock` is a file of loopness";
    assert_eq!(log.matches(line).count(), 1, "{log}");
}

/// The processes whose command line has the text `text`.
fn processes(text: &str) -> Vec<String> {
    let mut ps = std::process::Command::new("ps");
    let list = success(&process::output(ps.args(["-A", "-ww", "-o", "args="])).unwrap());
    let lines = list.lines().filter(|line| line.contains(text));
    lines.map(str::to_string).collect()
}

/// Start the review `folder` of `api` in parts mode, and wait until its gate waits for a place. `poll`:
/// the time between 2 reads of the runner.
fn review_that_waits(sandbox: &Sandbox, server: &TmuxServer, folder: &str, poll: &str) {
    let start = ["review", "start", "api", "--folder", folder];
    let poll = [(POLL[0].0, poll)];
    success(&run_as(sandbox, server, "codereview-api", &poll, &start));
    wait_until(60, "the wait of the gate", || {
        step(sandbox, folder, "gate")["detail"] == "waits for a free place"
    });
}

#[test]
fn sc636_a_third_gate_waits() {
    let (sandbox, server) = parts_session("", &[("tests", UNTIL_GO)]);
    sandbox.blog("");
    let first = sandbox.start_gate("work/shop", &[("GO", "first")], &["api"]);
    let second = sandbox.start_gate("work/blog", &[], &["db"]);
    wait_until(60, "the 2 gates", || {
        (sandbox.starts("shop"), sandbox.starts("blog")) == (1, 1)
    });

    let mut third = sandbox.start_gate("work/shop", &[("GO", "third")], &["api", "--json"]);

    let line = "loopness: gate api: waits for a free place. 2 gates run on this computer.\n";
    assert_eq!(third.line(), line);
    assert_eq!(sandbox.starts("shop"), 1);
    write(&sandbox.path("work/blog/go"), "");
    assert_eq!(second.end().0, 0);
    wait_until(60, "the start of the third gate", || {
        sandbox.starts("shop") == 2
    });

    // The gate of a review in parts mode.
    review_that_waits(&sandbox, &server, "r1", POLL[0].1);
    let gate = step(&sandbox, "r1", "gate");
    assert_eq!(gate["status"], "running");
    let review_box = box_of(&server, "codereview-api").expect("the review box");
    let screen = wait_for(&server.tmux, &review_box, "waits for a free place");
    let row = screen.lines().find(|line| line.contains("gate"));
    assert!(
        row.is_some_and(|row| row
            .trim_end()
            .ends_with("gate        waits for a free place")),
        "{screen}"
    );
    let lead = |args: &[&str]| run(&sandbox, &server, "codereview-api", args);
    let status = success(&lead(&["review", "status", "r1"]));
    assert!(
        status.contains("  gate         running (waits for a free place)\n"),
        "{status}"
    );
    let wait = lead(&["review", "wait-gate", "r1", "--seconds", "1"]);
    assert_eq!(wait.status.code(), Some(5));
    let text = String::from_utf8_lossy(&wait.stdout).into_owned();
    assert!(text.contains("The gate waits for a free place."), "{text}");

    write(&sandbox.path("work/shop/third"), "");
    let (code, output, errors) = third.end();
    assert_eq!((code, errors.as_str()), (0, ""));
    let report: serde_json::Value = serde_json::from_str(&output).expect("only JSON");
    assert_eq!(report["verdict"], "green", "{output}");

    // The third gate gave its place to the gate of the review.
    wait_until(60, "the gate of the review", || sandbox.starts("shop") == 3);
    wait_until(60, "the end of the wait", || {
        step(&sandbox, "r1", "gate")["detail"] == ""
    });
    let runs = step(&sandbox, "r1", "gate");
    assert_eq!(runs["status"], "running");
    assert!(runs["started"].as_u64() >= gate["started"].as_u64());
    let wait = lead(&["review", "wait-gate", "r1", "--seconds", "1"]);
    assert_eq!(wait.status.code(), Some(5));
    let text = String::from_utf8_lossy(&wait.stdout).into_owned();
    assert!(text.contains("The gate still runs."), "{text}");
    write(&sandbox.path("work/shop/go"), "");
    wait_until(60, "the verdict", || {
        step(&sandbox, "r1", "gate")["status"] == "green"
    });
    write(&sandbox.path("work/shop/first"), "");
    assert_eq!(first.end().0, 0);
}

#[test]
fn sc638_the_wait_costs_no_time_of_a_part() {
    let extra = "gate_limit = 1\npart_timeout_minutes = 0.1\n";
    let (sandbox, server) = parts_session(extra, &[("tests", UNTIL_GO)]);
    sandbox.link("sleep");
    let first = sandbox.start_gate("work/shop", &[("GO", "first")], &["api"]);
    wait_until(60, "the first gate", || sandbox.starts("shop") == 1);
    // The time of a part is 6 seconds, and the runner reads each 5 seconds: the wait before the first
    // read and after the last read does not count too.
    review_that_waits(&sandbox, &server, "r1", "5");
    let status = |part: &str| step(&sandbox, "r1", part)["status"].clone();
    for part in ["tests", "security"] {
        wait_until(60, part, || status(part) == "running");
    }

    sleep(Duration::from_secs(9));

    for part in ["tests", "security"] {
        assert_eq!(status(part), "running");
    }
    let before = step(&sandbox, "r1", "gate")["started"].as_u64().unwrap();
    // After the verdict, the runner opens the window of the correctness part. It stands still there until
    // the results of the 2 parts are in their files: a slow computer does not give them a timeout.
    let results = sandbox.path("work/shop/results");
    hold_tmux(&sandbox, "*new-window*", &results);
    // The gate of the review ends directly after its wait: only the wait is longer than 6 seconds.
    write(&sandbox.path("work/shop/go"), "");
    write(&sandbox.path("work/shop/first"), "");
    assert_eq!(first.end().0, 0);
    wait_until(60, "the verdict", || status("gate") == "green");
    let folder = review_folder(&sandbox, "r1");
    for part in ["tests", "security"] {
        assert_eq!(status(part), "running");
        write(&folder.join(format!("part-{part}.md")), "Findings: 0.\n");
    }
    write(&results, "");
    let gate = step(&sandbox, "r1", "gate");
    assert!(gate["started"].as_u64().unwrap() >= before + 9, "{gate}");
    let report = read(&folder.join("gate-api/gate.json"));
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    let seconds = report["seconds"].as_f64().unwrap();
    assert!(seconds < 9.0, "{report}");
    for part in ["tests", "security"] {
        wait_until(60, part, || status(part) == "done");
    }
    // After the wait, the time of a part goes on.
    wait_until(60, "the timeout of the correctness part", || {
        status("correctness") == "timeout"
    });
}

#[test]
fn sc640_a_stop_during_the_wait() {
    let (sandbox, server) = parts_session("gate_limit = 1\n", &[("tests", UNTIL_GO)]);
    sandbox.link("sleep");
    let first = sandbox.start_gate("work/shop", &[("GO", "first")], &["api"]);
    wait_until(60, "the first gate", || sandbox.starts("shop") == 1);
    let gone = |folder: &str| {
        let folder = review_folder(&sandbox, folder).display().to_string();
        let what = format!("the end of the processes of {folder}");
        wait_until(60, &what, || {
            let list = processes(&folder);
            list.iter().all(|line| !line.contains(" gate "))
        });
    };

    // A stop of the lead.
    review_that_waits(&sandbox, &server, "r1", POLL[0].1);
    let folder = review_folder(&sandbox, "r1").display().to_string();
    assert!(!processes(&folder).is_empty());
    let lead = |args: &[&str]| success(&run(&sandbox, &server, "codereview-api", args));
    lead(&["review", "stop", "r1"]);
    gone("r1");
    // The close of the reviewer.
    review_that_waits(&sandbox, &server, "r2", POLL[0].1);
    let close = ["reviewer", "close", "codereview-api", "--force"];
    success(&run(&sandbox, &server, "architect", &close));
    gone("r2");
    // A gate that the reviewer started itself: its pane closes.
    reviewer(&sandbox, &server, "api");
    let mut own = sandbox.start_gate("work/shop", &own_gate(&server), &["api"]);
    let line = "loopness: gate api: waits for a free place. 1 gate runs on this computer.\n";
    assert_eq!(own.line(), line);
    success(&run(&sandbox, &server, "architect", &close));
    let (code, output, errors) = own.end();
    assert_eq!((code, output.as_str()), (2, ""));
    assert!(
        errors.contains("the review stopped: the gate did not start its checks"),
        "{errors}"
    );
    // The stop of the session.
    reviewer(&sandbox, &server, "api");
    review_that_waits(&sandbox, &server, "r3", POLL[0].1);
    success(&sandbox.session(&server, "work/shop", &["--stop"]));
    gone("r3");

    assert_eq!(sandbox.starts("shop"), 1, "no check started");
    write(&sandbox.path("work/shop/first"), "");
    assert_eq!(first.end().0, 0);
    assert_eq!(sandbox.starts("shop"), 1, "no check started");
}

/// The variables of a gate that the reviewer `codereview-api` starts itself.
fn own_gate(server: &TmuxServer) -> [(&'static str, &str); 3] {
    [
        ("LOOPNESS_AGENT", "codereview-api"),
        ("LOOPNESS_TMUX_SOCKET", server.name.as_str()),
        ("LOOPNESS_TMUX_CONFIG", "/dev/null"),
    ]
}

#[test]
fn sc642_a_short_error_of_tmux_during_the_wait() {
    let (sandbox, server) = parts_session("gate_limit = 1\n", &[("tests", UNTIL_GO)]);
    sandbox.link("sleep");
    let first = sandbox.start_gate("work/shop", &[("GO", "first")], &["api"]);
    wait_until(60, "the first gate", || sandbox.starts("shop") == 1);
    let own = sandbox.start_gate("work/shop", &own_gate(&server), &["api"]);
    let lead = pane(&server, "codereview-api");
    let waited = || option(&server, &lead, "@loopness-gate-waited").parse::<u64>();
    wait_until(60, "the time of the wait", || waited().is_ok());

    // Each call of tmux gives an error while the file `down` exists.
    let real = loopness::detect::program::find("tmux").expect("tmux");
    let (down, called) = (sandbox.path("down"), sandbox.path("called"));
    write(&down, "");
    sandbox.fake(
        "tmux",
        &format!(
            "if [ -e '{}' ]; then\n  : > '{}'\n  echo 'no server running on x' >&2\n  exit 1\nfi\nexec '{}' \"$@\"",
            down.display(),
            called.display(),
            real.display()
        ),
    );
    wait_until(60, "a call with an error", || called.exists());
    sleep(Duration::from_secs(3));
    let before = waited().unwrap();
    std::fs::remove_file(&down).unwrap();

    wait_until(60, "a new time of the wait", || {
        waited().is_ok_and(|time| time > before)
    });

    success(&sandbox.session(&server, "work/shop", &["--stop"]));
    let (code, output, errors) = own.end();
    assert_eq!((code, output.as_str()), (2, ""));
    assert!(
        errors.contains("the review stopped: the gate did not start its checks"),
        "{errors}"
    );
    assert_eq!(sandbox.starts("shop"), 1, "no check started");
    write(&sandbox.path("work/shop/first"), "");
    assert_eq!(first.end().0, 0);
}

#[test]
fn sc643_a_gate_of_the_runner_uses_no_pane() {
    let (sandbox, server) = parts_session("gate_limit = 1\n", &[("tests", UNTIL_GO)]);
    sandbox.link("sleep");
    let first = sandbox.start_gate("work/shop", &[("GO", "first")], &["api"]);
    wait_until(60, "the first gate", || sandbox.starts("shop") == 1);
    review_that_waits(&sandbox, &server, "r1", POLL[0].1);
    sleep(Duration::from_secs(2));
    let architect = pane(&server, "architect");
    assert_eq!(option(&server, &architect, "@loopness-gate-waited"), "");

    server.raw(&["kill-pane", "-t", &architect.0]);

    // More than 1 step of the gate and more than 1 read of the runner.
    sleep(Duration::from_secs(3));
    let gate = step(&sandbox, "r1", "gate");
    assert_eq!(gate["status"], "running");
    assert_eq!(gate["detail"], "waits for a free place");
    write(&sandbox.path("work/shop/go"), "");
    write(&sandbox.path("work/shop/first"), "");
    assert_eq!(first.end().0, 0);
    wait_until(60, "the verdict", || {
        step(&sandbox, "r1", "gate")["status"] == "green"
    });
}

#[test]
fn sc644_the_stop_of_a_gate_that_waits_for_the_lock_of_the_queue() {
    let (sandbox, server) = parts_session("", &[("tests", UNTIL_GO)]);
    sandbox.link("sleep");
    let folder = sandbox.path("home/.config/loopness/gates");
    std::fs::create_dir_all(&folder).unwrap();
    let turn = std::fs::File::create(folder.join("turn.lock")).unwrap();
    turn.lock().unwrap();

    review_that_waits(&sandbox, &server, "r1", POLL[0].1);
    let stop = ["review", "stop", "r1"];
    success(&run(&sandbox, &server, "codereview-api", &stop));

    let folder = review_folder(&sandbox, "r1").display().to_string();
    wait_until(60, "the end of the gate", || {
        let list = processes(&folder);
        list.iter().all(|line| !line.contains(" gate "))
    });
    assert_eq!(sandbox.starts("shop"), 0, "no check started");
    drop(turn);
}

/// A dialog comes after the text of the report of a reviewer. The other cases are in
/// `tests/ship.rs`.
#[test]
fn sc650_a_report_with_no_enter() {
    let (sandbox, server) = session(&["api"], "");
    reviewer(&sandbox, &server, "api");
    let ask = "\x1b[2J\x1b[HDo you want to proceed?\nDIALOG SHOWN\n";
    let folder = "work/shop/.loopness/the-architect";
    write(&sandbox.path(&format!("{folder}/.fake-ask")), ask);
    let architect = pane(&server, "architect").0;
    let paste = format!("*'send-keys -t {architect} -l '*");
    sandbox.tmux_shows_after(&paste, &architect, "DIALOG SHOWN");

    let text = "REVIEW COMPLETE — tasks/x/ — api";
    let args = ["send", "architect", text];
    let (code, error) = failure(&run(&sandbox, &server, "codereview-api", &args));

    assert_eq!(code, 3, "{error}");
    let typed = format!("\x1b[200~{text}\x1b[201~");
    assert_eq!(read(&sandbox.path(&format!("{folder}/.fake-input"))), typed);
    let close = ["reviewer", "close", "codereview-api"];
    let (code, error) = failure(&run(&sandbox, &server, "architect", &close));
    assert_eq!(code, 2, "{error}");
    assert!(error.contains("sent no REVIEW COMPLETE report"), "{error}");
}
