//! The scenarios of `docs/scenarios/workspace.md` (SC482 and SC492 are in `tests/agentcli.rs`). They need tmux
//! 3.2 or newer. SC467, SC480 and SC495 click a button: they need tmux 3.7.
#![cfg(unix)]

mod common;

use common::{PROGRAM, Sandbox, Terminal, TmuxServer, profile_variable, read, wait_for, write};
use loopness::detect::program::version_at_least;
use loopness::mux::{Mux, PaneId};
use loopness::process;
use std::io::Write as _;
use std::process::{Child, Command, Output, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

/// The period of the workspace watcher in the tests, in seconds.
const PERIOD: &str = "0.2";
const CONFIG: &str = "work/shop/.loopness/loopness.toml";
const WORKSPACE: &str = "work/shop/.loopness/state/workspace.json";
const LOG: &str = "work/shop/.loopness/state/loop.log";
const ARCHITECT: &str = "work/shop/.loopness/the-architect";

fn success(output: &Output) -> String {
    assert!(
        output.status.success(),
        "exit {:?}\n{}\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    text(output)
}

/// The standard output and the error output.
fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// True when the tmux on the PATH has the buttons. Else the test tells it and checks nothing.
fn buttons_tmux() -> bool {
    let output = process::output(Command::new("tmux").arg("-V")).expect("tmux -V");
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let ok = version_at_least(version.trim_start_matches("tmux "), "3.7");
    if !ok {
        eprintln!("note: {version} is older than 3.7, so this test checks nothing.");
    }
    ok
}

/// The fake AI agent CLI of the tests.
fn fake() -> String {
    format!(
        "{}/tests/fixtures/fake-claude.sh",
        env!("CARGO_MANIFEST_DIR")
    )
}

/// The project `shop`: the Architect and `api` on Claude Code, `web` on Codex. The fake CLI takes
/// the place of both CLIs, and it keeps its arguments in `.fake-args` of each folder.
fn shop() -> Sandbox {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api", "web"]);
    write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
    let config = read(&sandbox.path(CONFIG)).replace(
        "name = \"web\"\npath = \"web\"\n",
        "name = \"web\"\npath = \"web\"\ncli = \"codex\"\n",
    );
    write(&sandbox.path(CONFIG), &config);
    let catalog = sandbox.path("home/.config/loopness/clis.toml");
    let mut text = read(&catalog);
    text.push_str(&format!(
        "\n[[clis]]\nkey = \"codex\"\nprogram = \"{}\"\n[clis.screen]\ninput = \"box\"\n\
         prompt_mark = \"❯\"\nbusy_marks = [\"esc to interrupt\"]\n\
         dialog_marks = [\"enter to confirm\"]\n",
        fake()
    ));
    write(&catalog, &text);
    for folder in [ARCHITECT, "work/shop/api", "work/shop/web"] {
        write(&sandbox.path(&format!("{folder}/.fake-args")), "");
    }
    sandbox
}

/// Run loopness in `folder` on the private server, as the agent `agent` (empty: a person).
fn loopness(
    sandbox: &Sandbox,
    server: &TmuxServer,
    folder: &str,
    agent: &str,
    args: &[&str],
) -> Output {
    process::output(&mut command(sandbox, server, folder, agent, args)).expect("run loopness")
}

/// The command of `loopness`, with no terminal.
fn command(
    sandbox: &Sandbox,
    server: &TmuxServer,
    folder: &str,
    agent: &str,
    args: &[&str],
) -> Command {
    let mut command = sandbox.command(env!("CARGO_BIN_EXE_loopness"));
    command
        .current_dir(sandbox.path(folder))
        .env("LOOPNESS_TMUX_SOCKET", &server.name)
        .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
        .env("LOOPNESS_WORKSPACE_PERIOD", PERIOD)
        .env("LOOPNESS_AGENT", agent)
        .args(args)
        .stdin(Stdio::null());
    command
}

/// The number of the watchers of the session of the project folder `folder`, or of its work.
fn watchers(sandbox: &Sandbox, folder: &str, work: Option<&str>) -> usize {
    watcher_pids(sandbox, folder, work).len()
}

/// The process IDs of the watchers. `ps` of Linux can show a program that a watcher starts with the
/// command line of the watcher, until its `exec`. So wait with `until` for a number of watchers.
fn watcher_pids(sandbox: &Sandbox, folder: &str, work: Option<&str>) -> Vec<String> {
    let mut wanted = format!(
        "{} workspace-watch --root {}",
        env!("CARGO_BIN_EXE_loopness"),
        sandbox.real(folder).display()
    );
    if let Some(work) = work {
        wanted.push_str(&format!(" --work {work}"));
    }
    let output = process::output(Command::new("ps").args(["-axww", "-o", "pid=,command="]));
    String::from_utf8_lossy(&output.expect("run ps").stdout)
        .lines()
        .filter_map(|line| line.trim().split_once(' '))
        .filter(|(_, command)| command.trim() == wanted)
        .map(|(pid, _)| pid.to_string())
        .collect()
}

/// The entry of the CLI `key` in the local catalog: the fake CLI with its screen.
fn fake_entry(key: &str, screen: &str) -> String {
    format!(
        "\n[[clis]]\nkey = \"{key}\"\nprogram = \"{}\"\n[clis.screen]\ninput = \"box\"\n\
         prompt_mark = \"❯\"\ndialog_marks = [\"enter to confirm\"]\n{screen}",
        fake()
    )
}

fn person(sandbox: &Sandbox, server: &TmuxServer, args: &[&str]) -> Output {
    loopness(sandbox, server, "work/shop", "", args)
}

fn architect(sandbox: &Sandbox, server: &TmuxServer, args: &[&str]) -> Output {
    loopness(sandbox, server, "work/shop", "architect", args)
}

/// Run `loopness ARGS` in a terminal of `width` x `height`, in `folder`. The result is the screen
/// after the end of loopness.
fn in_terminal(
    sandbox: &Sandbox,
    server: &TmuxServer,
    folder: &str,
    args: &[&str],
    (width, height): (usize, usize),
) -> String {
    let outer = TmuxServer::new();
    let mut env = vec![
        "TERM=xterm".to_string(),
        format!("PATH={}", sandbox.path("bin").display()),
        format!("HOME={}", sandbox.path("home").display()),
        format!("GIT_CONFIG_GLOBAL={}", sandbox.path("gitconfig").display()),
        "GIT_CONFIG_NOSYSTEM=1".to_string(),
        format!("LOOPNESS_TMUX_SOCKET={}", server.name),
        "LOOPNESS_TMUX_CONFIG=/dev/null".to_string(),
        "LOOPNESS_VERSION_CHECK=0".to_string(),
        format!("LOOPNESS_WORKSPACE_PERIOD={PERIOD}"),
    ];
    env.extend(profile_variable());
    let script = format!(
        "cd '{}' && /usr/bin/env -i {} {} {}; printf 'exit=%s\\n' \"$?\"; /bin/sleep 600",
        sandbox.path(folder).display(),
        env.join(" "),
        env!("CARGO_BIN_EXE_loopness"),
        args.join(" ")
    );
    let (width, height) = (width.to_string(), height.to_string());
    outer.raw(&[
        "new-session",
        "-d",
        "-s",
        "t",
        "-x",
        &width,
        "-y",
        &height,
        "sh",
        "-c",
        &script,
    ]);
    let pane = PaneId(outer.raw(&["list-panes", "-t", "=t", "-F", "#{pane_id}"]));
    let screen = wait_for(&outer.tmux, &pane, "exit=");
    assert!(screen.contains("exit=0"), "{screen}");
    screen
}

/// The pane of `agent` in the session.
fn pane_of(server: &TmuxServer, session: &str, agent: &str) -> PaneId {
    server
        .tmux
        .panes(session, &["@loopness-agent"])
        .expect("list the panes")
        .into_iter()
        .find(|pane| pane.options[0] == agent)
        .unwrap_or_else(|| panic!("no pane of {agent}"))
        .id
}

/// Each pane of the window of the agents: its name (`@board` for the board), its place and its
/// size, in the order of the names.
fn geometry(server: &TmuxServer, session: &str) -> Vec<(String, usize, usize, usize, usize)> {
    let mut panes: Vec<_> = server
        .tmux
        .panes(session, &["@loopness-agent", "@loopness-board"])
        .expect("list the panes")
        .into_iter()
        .map(|pane| {
            let name = if pane.options[1] == "1" {
                "@board".to_string()
            } else {
                pane.options[0].clone()
            };
            (name, pane.left, pane.top, pane.width, pane.height)
        })
        .collect();
    panes.sort();
    panes
}

/// The names of the panes of the session, in the order of the names.
fn names(server: &TmuxServer, session: &str) -> Vec<String> {
    geometry(server, session)
        .into_iter()
        .map(|pane| pane.0)
        .collect()
}

/// Run `loopness hook <cli>` in the pane of `agent`, with the hook input `input`.
fn hook(
    sandbox: &Sandbox,
    server: &TmuxServer,
    session: &str,
    agent: &str,
    cli: &str,
    input: &str,
) {
    let socket = server.raw(&[
        "display-message",
        "-p",
        "-t",
        &format!("={session}:"),
        "#{socket_path}",
    ]);
    let pane = pane_of(server, session, agent);
    let mut child = process::start(
        sandbox
            .command(env!("CARGO_BIN_EXE_loopness"))
            .args(["hook", cli])
            .env("LOOPNESS_CLI", cli)
            .env("TMUX_PANE", &pane.0)
            .env("TMUX", format!("{socket},0,0"))
            .stdin(Stdio::piped()),
    )
    .expect("run the hook");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());
}

/// The CLI session ID in the pane of `agent` of the session `shop`.
fn session_of(server: &TmuxServer, agent: &str) -> Option<String> {
    let pane = pane_of(server, "shop", agent);
    server
        .tmux
        .pane_option(&pane, "@loopness-cli-session")
        .unwrap()
}

/// Click the red button of the Architect in the session `session`, and answer yes.
fn close_with_button(server: &TmuxServer, session: &str) {
    let terminal = Terminal::attach(server, session, 200, 50);
    let (x, y) = close_button(server, session);
    terminal.click(x, y);
    terminal.wait_for(&format!("Close the full session {session}?"));
    terminal.click_text(" Yes ", "Yes");
    until("end of the session", || {
        !server.tmux.has_session(session).unwrap_or(false)
    });
}

/// The hook of the start of the CLI session `id` in the pane of `agent`.
fn cli_session(
    sandbox: &Sandbox,
    server: &TmuxServer,
    session: &str,
    agent: &str,
    cli: &str,
    id: &str,
) {
    let input =
        format!(r#"{{"hook_event_name":"SessionStart","source":"startup","session_id":"{id}"}}"#);
    hook(sandbox, server, session, agent, cli, &input);
    let pane = pane_of(server, session, agent);
    assert_eq!(
        server
            .tmux
            .pane_option(&pane, "@loopness-cli-session")
            .unwrap()
            .as_deref(),
        Some(id)
    );
}

/// The argument lines of the fake CLI in `folder`.
fn args_of(sandbox: &Sandbox, folder: &str) -> Vec<String> {
    read(&sandbox.path(&format!("{folder}/.fake-args")))
        .lines()
        .map(str::to_string)
        .collect()
}

fn last_args(sandbox: &Sandbox, folder: &str) -> String {
    args_of(sandbox, folder).pop().unwrap_or_default()
}

/// Wait for a start of the fake CLI in `folder` with no resume arguments: the restore does not wait
/// for the new CLI session.
fn fresh_start(sandbox: &Sandbox, folder: &str) {
    until(&format!("a new CLI session in {folder}"), || {
        !last_args(sandbox, folder).contains("resume")
    });
}

/// Wait up to `WAIT` until `done` is true.
fn until(what: &str, done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < common::WAIT, "no {what}");
        sleep(Duration::from_millis(50));
    }
}

/// The mark of the session `shop` whose start is complete (`@loopness-ready`).
fn ready(server: &TmuxServer) -> String {
    server.raw(&["display", "-p", "-t", "=shop:", "#{@loopness-ready}"])
}

/// Wait until the workspace file has each text of `texts`.
fn workspace_has(sandbox: &Sandbox, path: &str, texts: &[&str]) {
    until(&format!("workspace with {texts:?}"), || {
        let text = std::fs::read_to_string(sandbox.path(path)).unwrap_or_default();
        texts.iter().all(|wanted| text.contains(wanted))
    });
}

/// The lines of the loop log with `text`.
fn log_lines(sandbox: &Sandbox, text: &str) -> usize {
    std::fs::read_to_string(sandbox.path(LOG))
        .unwrap_or_default()
        .lines()
        .filter(|line| line.contains(text))
        .count()
}

/// The agent `agent` of the session `shop` works.
fn set_busy(server: &TmuxServer, agent: &str) {
    let pane = pane_of(server, "shop", agent);
    let set = server
        .tmux
        .set_pane_option(&pane, "@loopness-state", "busy");
    set.unwrap();
}

/// The session `shop` with the panes of `api` and `web`, and the CLI sessions A1, A2 and A3.
fn three_agents(sandbox: &Sandbox, server: &TmuxServer) {
    success(&person(sandbox, server, &["--no-attach"]));
    success(&architect(sandbox, server, &["pane", "open", "api", "web"]));
    cli_session(sandbox, server, "shop", "architect", "claude", "A1");
    cli_session(sandbox, server, "shop", "api", "claude", "A2");
    cli_session(sandbox, server, "shop", "web", "codex", "A3");
    workspace_has(sandbox, WORKSPACE, &["\"A1\"", "\"A2\"", "\"A3\""]);
}

/// The column and the row of the close button of the Architect pane (`tests/buttons.rs`).
fn close_button(server: &TmuxServer, session: &str) -> (usize, usize) {
    let panes = server.tmux.panes(session, &["@loopness-agent"]).unwrap();
    let pane = panes
        .iter()
        .find(|pane| pane.options[0] == "architect")
        .expect("the pane");
    (pane.left + 5, pane.top)
}

/// The rules of the person in Antigravity CLI (`docs/scenarios/agentcli.md`, SC626).
#[test]
fn sc626_a_pane_and_its_resume_have_the_rules_of_the_person() {
    let sandbox = shop();
    sandbox.service_cli("web", "antigravity");
    let config = read(&sandbox.path(CONFIG)).replace("cli = \"codex\"\n", "");
    write(&sandbox.path(CONFIG), &config);
    let catalog = sandbox.path("home/.config/loopness/clis.toml");
    let screen = "[clis.screen]\ninput = \"box\"\nprompt_mark = \"❯\"\n";
    write(&catalog, &(read(&catalog) + screen));
    write(
        &sandbox.path("home/.gemini/antigravity-cli/settings.json"),
        r#"{"permissions": {"deny": ["command(rm)"]}}"#,
    );
    let rule = r#""deny":["command(rm)"]"#;
    let server = TmuxServer::new();
    success(&person(&sandbox, &server, &["--no-attach"]));

    success(&architect(&sandbox, &server, &["pane", "open", "web"]));

    let args = last_args(&sandbox, "work/shop/web");
    assert!(args.contains(rule), "{args}");
    let input = r#"{"hookEventName":"PreInvocation","invocationNum":0,"rootConversationId":"G1"}"#;
    hook(&sandbox, &server, "shop", "web", "antigravity", input);
    workspace_has(&sandbox, WORKSPACE, &["\"G1\""]);
    success(&person(&sandbox, &server, &["--stop"]));
    success(&person(&sandbox, &server, &["--no-attach"]));
    let args = last_args(&sandbox, "work/shop/web");
    assert!(args.ends_with("--conversation G1"), "{args}");
    assert!(args.contains(rule), "{args}");
}

#[test]
fn sc467_stop_and_restore() {
    if !buttons_tmux() {
        return;
    }
    let sandbox = shop();
    let server = TmuxServer::new();
    // With no workspace, the start is the start of today.
    let screen = in_terminal(&sandbox, &server, "work/shop", &["--no-attach"], (200, 50));
    assert!(!screen.contains("is restored"), "{screen}");
    assert_eq!(names(&server, "shop"), ["@board", "architect"]);
    assert!(!last_args(&sandbox, ARCHITECT).contains("--resume"));
    success(&architect(
        &sandbox,
        &server,
        &["pane", "open", "api", "web"],
    ));
    success(&architect(
        &sandbox,
        &server,
        &["position", "api", "2", "1"],
    ));
    success(&architect(
        &sandbox,
        &server,
        &["position", "web", "2", "2"],
    ));
    let columns = server.columns("shop");
    assert_eq!(columns, [vec!["architect"], vec!["api", "web"]]);
    let before = geometry(&server, "shop");
    cli_session(&sandbox, &server, "shop", "architect", "claude", "A1");
    cli_session(&sandbox, &server, "shop", "api", "claude", "A2");
    cli_session(&sandbox, &server, "shop", "web", "codex", "A3");
    workspace_has(&sandbox, WORKSPACE, &["\"A1\"", "\"A2\"", "\"A3\""]);

    close_with_button(&server, "shop");
    let screen = in_terminal(&sandbox, &server, "work/shop", &["--no-attach"], (200, 50));

    assert!(
        screen.contains("The session shop is restored: 3 agents."),
        "{screen}"
    );
    assert_eq!(server.columns("shop"), columns);
    assert_eq!(geometry(&server, "shop"), before);
    assert!(last_args(&sandbox, ARCHITECT).contains("--resume A1"));
    assert!(last_args(&sandbox, "work/shop/api").contains("--resume A2"));
    assert!(last_args(&sandbox, "work/shop/web").starts_with("resume A3 "));
    assert_eq!(log_lines(&sandbox, "the session shop is restored"), 1);
    // A board that the person closed stays closed.
    success(&architect(&sandbox, &server, &["board", "pane", "close"]));
    until("the workspace with no board", || {
        !read(&sandbox.path(WORKSPACE)).contains("\"@board\"")
    });
    success(&person(&sandbox, &server, &["--stop"]));
    success(&person(&sandbox, &server, &["--no-attach"]));
    assert_eq!(names(&server, "shop"), ["api", "architect", "web"]);
    // The Architect is not the first pane of the window.
    success(&architect(
        &sandbox,
        &server,
        &["position", "api", "architect"],
    ));
    let columns = server.columns("shop");
    assert_eq!(columns, [vec!["api"], vec!["architect", "web"]]);
    success(&person(&sandbox, &server, &["--stop"]));
    let saved: serde_json::Value = serde_json::from_str(&read(&sandbox.path(WORKSPACE))).unwrap();
    assert_eq!(saved["panes"][0]["name"], "api");
    success(&person(&sandbox, &server, &["--no-attach"]));
    assert!(last_args(&sandbox, ARCHITECT).contains("--resume A1"));
    assert!(last_args(&sandbox, "work/shop/api").contains("--resume A2"));
    assert_eq!(server.columns("shop"), columns);
}

#[test]
fn sc468_the_cli_session_after_clear() {
    let sandbox = shop();
    let server = TmuxServer::new();
    success(&person(&sandbox, &server, &["--no-attach"]));
    success(&architect(&sandbox, &server, &["pane", "open", "api"]));
    cli_session(&sandbox, &server, "shop", "api", "claude", "A2");
    let clear = r#"{"hook_event_name":"SessionStart","source":"clear","session_id":"A4"}"#;
    hook(&sandbox, &server, "shop", "api", "claude", clear);
    workspace_has(&sandbox, WORKSPACE, &["\"A4\""]);

    success(&person(&sandbox, &server, &["--stop"]));
    success(&person(&sandbox, &server, &["--no-attach"]));

    assert!(last_args(&sandbox, "work/shop/api").contains("--resume A4"));
}

#[test]
fn sc469_the_workspace_is_current_with_no_stop_command() {
    let sandbox = shop();
    let server = TmuxServer::new();
    success(&person(&sandbox, &server, &["--no-attach"]));
    server.raw(&[
        "resize-window",
        "-t",
        "=shop:agents",
        "-x",
        "200",
        "-y",
        "50",
    ]);
    success(&architect(&sandbox, &server, &["pane", "open", "api"]));
    success(&architect(&sandbox, &server, &["pane", "open", "web"]));
    success(&architect(
        &sandbox,
        &server,
        &["position", "api", "2", "1"],
    ));
    let columns = server.columns("shop");
    assert_eq!(columns, [vec!["architect", "web"], vec!["api"]]);
    sleep(Duration::from_secs(1));

    server.raw(&["kill-server"]);
    success(&person(&sandbox, &server, &["--no-attach"]));

    assert_eq!(server.columns("shop"), columns);
}

#[test]
fn sc470_each_start_path() {
    let sandbox = shop();
    let server = TmuxServer::new();
    three_agents(&sandbox, &server);
    let columns = server.columns("shop");
    success(&person(&sandbox, &server, &["--stop"]));
    std::fs::create_dir_all(sandbox.path("work/other")).unwrap();

    let text = success(&loopness(
        &sandbox,
        &server,
        "work/other",
        "",
        &["--project", "shop", "--no-attach"],
    ));

    assert!(
        text.contains("The session shop is restored: 3 agents."),
        "{text}"
    );
    assert_eq!(server.columns("shop"), columns);
    assert!(last_args(&sandbox, "work/shop/web").starts_with("resume A3 "));
    success(&person(&sandbox, &server, &["--stop"]));
    let text = success(&loopness(
        &sandbox,
        &server,
        "work/shop/api",
        "",
        &["--no-attach"],
    ));
    assert!(
        text.contains("The session shop is restored: 3 agents."),
        "{text}"
    );
    assert_eq!(server.columns("shop"), columns);
    assert!(last_args(&sandbox, "work/shop/api").contains("--resume A2"));
    // `--no-attach`: no client.
    assert_eq!(server.raw(&["list-clients"]), "");
}

#[test]
fn sc471_a_new_session() {
    let sandbox = shop();
    let server = TmuxServer::new();
    three_agents(&sandbox, &server);
    success(&person(&sandbox, &server, &["--stop"]));

    let text = success(&person(&sandbox, &server, &["--new", "--no-attach"]));

    assert!(!text.contains("restored"), "{text}");
    assert_eq!(names(&server, "shop"), ["@board", "architect"]);
    assert!(!last_args(&sandbox, ARCHITECT).contains("--resume"));
    until("the workspace of the new session", || {
        let text = std::fs::read_to_string(sandbox.path(WORKSPACE)).unwrap_or_default();
        text.contains("\"architect\"") && !text.contains("\"api\"") && !text.contains("\"A1\"")
    });
    // The session runs: `--new` changes nothing.
    let output = person(&sandbox, &server, &["--new", "--no-attach"]);
    assert_eq!(output.status.code(), Some(2));
    let error = text_of_error(&output);
    assert!(
        error.contains(
            "the session shop runs. `loopness --new` starts a new session only when no session runs"
        ),
        "{error}"
    );
    assert_eq!(names(&server, "shop"), ["@board", "architect"]);
    // `--new` with no workspace.
    success(&person(&sandbox, &server, &["--stop"]));
    std::fs::remove_file(sandbox.path(WORKSPACE)).unwrap();
    success(&person(&sandbox, &server, &["--new", "--no-attach"]));
    assert_eq!(names(&server, "shop"), ["@board", "architect"]);
}

fn text_of_error(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn sc472_a_cli_session_that_does_not_resume() {
    let sandbox = shop();
    let catalog = sandbox.path("home/.config/loopness/clis.toml");
    let mut text = read(&catalog);
    text.push_str(&format!(
        "\n[[clis]]\nkey = \"plain\"\nlabel = \"Plain CLI\"\nprogram = \"{}\"\nversion_args = [\"--version\"]\n\
         url = \"https://example.com\"\nmodels = [{{ id = \"plain-1\" }}]\nefforts = [\"high\"]\n\
         default_model = \"plain-1\"\ndefault_effort = \"high\"\nskills_dir = \".agents/skills\"\n\
         skill_call = \"/<skill>\"\npaste_wait_ms = [500, 500, 5000]\n[clis.start]\n[clis.hooks]\n\
         delivery = \"settings\"\nevent_key = \"hook_event_name\"\n[clis.resume]\nsession_key = \"session_id\"\n\
         [clis.screen]\ninput = \"box\"\nprompt_mark = \"❯\"\n",
        fake()
    ));
    write(&catalog, &text);
    // The Codex of the test shows the error of a failed resume as Mistral Vibe does.
    let text = read(&catalog).replacen(
        "[clis.screen]\n",
        "[clis.resume]\nsession_key = \"session_id\"\nargs = [\"resume\", \"<session>\"]\nfirst = true\n\
         failed_marks = [\"Failed to resume session\"]\n[clis.screen]\n",
        1,
    );
    write(&catalog, &text);
    let config = read(&sandbox.path(CONFIG)).replace(
        "[[services]]\nname = \"api\"\n",
        "[agents.architect]\ncli = \"plain\"\n\n[[services]]\nname = \"api\"\n",
    );
    write(&sandbox.path(CONFIG), &config);
    let server = TmuxServer::new();
    success(&person(&sandbox, &server, &["--no-attach"]));
    success(&architect(
        &sandbox,
        &server,
        &["pane", "open", "api", "web"],
    ));
    // The Architect: a CLI with no resume arguments. `api`: no CLI session ID.
    cli_session(&sandbox, &server, "shop", "architect", "plain", "P1");
    cli_session(&sandbox, &server, "shop", "web", "codex", "A3");
    workspace_has(&sandbox, WORKSPACE, &["\"P1\"", "\"A3\""]);
    let columns = server.columns("shop");
    success(&person(&sandbox, &server, &["--stop"]));
    // The person deleted the Codex session A3.
    write(&sandbox.path("work/shop/web/.fake-no-session"), "");

    let text = success(&person(&sandbox, &server, &["--no-attach"]));

    assert!(
        text.contains("web: its CLI session did not resume. A new CLI session started."),
        "{text}"
    );
    assert_eq!(server.columns("shop"), columns);
    fresh_start(&sandbox, "work/shop/web");
    let web = args_of(&sandbox, "work/shop/web");
    assert!(web[web.len() - 2].starts_with("resume A3 "), "{web:?}");
    assert!(!web[web.len() - 1].contains("resume"), "{web:?}");
    let pane = pane_of(&server, "shop", "web");
    wait_for(&server.tmux, &pane, "fake claude: agent=web");
    for agent in ["api", "architect"] {
        assert!(
            text.contains(&format!(
                "{agent}: its CLI session did not resume. A new CLI session started."
            )),
            "{text}"
        );
    }
    assert!(!last_args(&sandbox, ARCHITECT).contains("P1"));
    // The old IDs are gone: the next start does not use them.
    assert_eq!(session_of(&server, "architect"), None);
    assert_eq!(session_of(&server, "web"), None);
    // A CLI that shows that the resume failed.
    cli_session(&sandbox, &server, "shop", "web", "codex", "A5");
    workspace_has(&sandbox, WORKSPACE, &["\"A5\""]);
    success(&person(&sandbox, &server, &["--stop"]));
    std::fs::remove_file(sandbox.path("work/shop/web/.fake-no-session")).unwrap();
    write(&sandbox.path("work/shop/web/.fake-resume-error"), "");
    let text = success(&person(&sandbox, &server, &["--no-attach"]));
    assert!(
        text.contains("web: its CLI session did not resume. A new CLI session started."),
        "{text}"
    );
    fresh_start(&sandbox, "work/shop/web");
    let web = args_of(&sandbox, "work/shop/web");
    assert!(web[web.len() - 2].starts_with("resume A5 "), "{web:?}");
    assert!(!web[web.len() - 1].contains("resume"), "{web:?}");
}

#[test]
fn sc473_a_pane_that_cannot_come_back() {
    let sandbox = shop();
    let server = TmuxServer::new();
    three_agents(&sandbox, &server);
    server.raw(&[
        "resize-window",
        "-t",
        "=shop:agents",
        "-x",
        "200",
        "-y",
        "50",
    ]);
    success(&architect(
        &sandbox,
        &server,
        &["position", "api", "2", "1"],
    ));
    success(&architect(
        &sandbox,
        &server,
        &["position", "web", "2", "2"],
    ));
    assert_eq!(
        server.columns("shop"),
        [vec!["architect"], vec!["api", "web"]]
    );
    workspace_has(&sandbox, WORKSPACE, &["\"w\": 200"]);
    let column = server
        .columns("shop")
        .into_iter()
        .find(|column| column.contains(&"api".to_string()))
        .unwrap();
    let at = column.iter().position(|agent| agent == "api").unwrap();
    assert_eq!(
        column.get(at + 1).map(String::as_str),
        Some("web"),
        "{column:?}"
    );
    let (api_before, web_before) = (server.size("shop", "api"), server.size("shop", "web"));
    success(&person(&sandbox, &server, &["--stop"]));
    let workspace = read(&sandbox.path(WORKSPACE));
    let config = read(&sandbox.path(CONFIG));
    let start = config.find("\n[[services]]\nname = \"web\"").expect("web");
    write(&sandbox.path(CONFIG), &config[..start]);

    let text = in_terminal(&sandbox, &server, "work/shop", &["--no-attach"], (200, 50));

    assert!(
        text.contains("web: its pane did not come back: no agent `web`"),
        "{text}"
    );
    assert_eq!(names(&server, "shop"), ["@board", "api", "architect"]);
    // `api` gets the rows of `web` and of the border line between them.
    let api = server.size("shop", "api");
    assert_eq!(api, (api_before.0, api_before.1 + web_before.1 + 1));

    // A service whose folder is gone.
    success(&person(&sandbox, &server, &["--stop"]));
    write(&sandbox.path(CONFIG), &config);
    write(&sandbox.path(WORKSPACE), &workspace);
    std::fs::remove_dir_all(sandbox.path("work/shop/web")).unwrap();
    let text = in_terminal(&sandbox, &server, "work/shop", &["--no-attach"], (200, 50));
    assert!(
        text.contains("web: its pane did not come back: the folder of `web` does not exist"),
        "{text}"
    );
    assert_eq!(names(&server, "shop"), ["@board", "api", "architect"]);
}

#[test]
fn sc474_a_work() {
    let sandbox = shop();
    for repository in ["api", "web"] {
        let folder = format!("work/shop/{repository}");
        std::fs::remove_file(sandbox.path(&format!("{folder}/.fake-args"))).unwrap();
        sandbox.git(&folder, &["init", "--quiet", "-b", "main"]);
        write(&sandbox.path(&format!("{folder}/README.md")), "start\n");
        sandbox.git(&folder, &["add", "--all"]);
        sandbox.git(&folder, &["commit", "--quiet", "-m", "start"]);
        let origin = sandbox.path(&format!("origins/{repository}.git"));
        std::fs::create_dir_all(&origin).unwrap();
        sandbox.git(
            "origins",
            &[
                "init",
                "--quiet",
                "--bare",
                "-b",
                "main",
                &origin.to_string_lossy(),
            ],
        );
        sandbox.git(
            &folder,
            &["remote", "add", "origin", &origin.to_string_lossy()],
        );
        sandbox.git(&folder, &["push", "--quiet", "origin", "main"]);
        sandbox.git(&folder, &["fetch", "--quiet", "origin"]);
    }
    let server = TmuxServer::new();
    success(&person(
        &sandbox,
        &server,
        &["work", "open", "fix", "api", "web"],
    ));
    let tree = |service: &str| format!("work/shop/.loopness/works/fix/tree/{service}");
    for folder in ["work/shop/api".to_string(), tree("api"), tree("web")] {
        write(&sandbox.path(&format!("{folder}/.fake-args")), "");
    }
    // The main session with `api`.
    success(&person(&sandbox, &server, &["--no-attach"]));
    success(&architect(&sandbox, &server, &["pane", "open", "api"]));
    cli_session(&sandbox, &server, "shop", "api", "claude", "M2");
    workspace_has(&sandbox, WORKSPACE, &["\"M2\""]);
    success(&person(&sandbox, &server, &["--stop"]));
    // The session of the work with `api` and `web`.
    let work_state = "work/shop/.loopness/works/fix/state/workspace.json";
    success(&person(
        &sandbox,
        &server,
        &["--work", "fix", "--no-attach"],
    ));
    let work_architect = |args: &[&str]| {
        process::output(
            sandbox
                .command(env!("CARGO_BIN_EXE_loopness"))
                .current_dir(sandbox.path("work/shop"))
                .env("LOOPNESS_TMUX_SOCKET", &server.name)
                .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
                .env("LOOPNESS_AGENT", "architect")
                .env("LOOPNESS_WORK", "fix")
                .args(args)
                .stdin(Stdio::null()),
        )
        .unwrap()
    };
    success(&work_architect(&["pane", "open", "api", "web"]));
    cli_session(&sandbox, &server, "shop-fix", "api", "claude", "W2");
    cli_session(&sandbox, &server, "shop-fix", "web", "codex", "W3");
    workspace_has(&sandbox, work_state, &["\"W2\"", "\"W3\""]);
    success(&person(&sandbox, &server, &["--work", "fix", "--stop"]));

    let text = success(&person(
        &sandbox,
        &server,
        &["--work", "fix", "--no-attach"],
    ));

    assert!(
        text.contains("The session shop-fix is restored: 3 agents."),
        "{text}"
    );
    assert_eq!(
        names(&server, "shop-fix"),
        ["@board", "api", "architect", "web"]
    );
    assert!(last_args(&sandbox, &tree("api")).contains("--resume W2"));
    assert!(last_args(&sandbox, &tree("web")).starts_with("resume W3 "));
    // In the worktree folder of `api`.
    success(&person(&sandbox, &server, &["--work", "fix", "--stop"]));
    let text = success(&loopness(
        &sandbox,
        &server,
        &tree("api"),
        "",
        &["--no-attach"],
    ));
    assert!(
        text.contains("The session shop-fix is restored: 3 agents."),
        "{text}"
    );
    let api = args_of(&sandbox, &tree("api"));
    assert_eq!(api.len(), 3, "{api:?}");
    assert!(api[2].contains("--resume W2"), "{api:?}");
    // In the project folder: the main session.
    let text = success(&person(&sandbox, &server, &["--no-attach"]));
    assert!(
        text.contains("The session shop is restored: 2 agents."),
        "{text}"
    );
    assert!(last_args(&sandbox, "work/shop/api").contains("--resume M2"));
    // The question of the sync stays.
    success(&person(&sandbox, &server, &["--work", "fix", "--stop"]));
    sandbox.link("stty");
    let terminal = TmuxServer::new();
    let env = [
        format!("LOOPNESS_TMUX_SOCKET={}", server.name),
        "LOOPNESS_TMUX_CONFIG=/dev/null".to_string(),
        "LOOPNESS_VERSION_CHECK=0".to_string(),
    ];
    let pane = sandbox.terminal_with(
        &terminal,
        "work/shop",
        &env,
        &["--work", "fix", "--no-attach"],
    );
    wait_for(
        &terminal.tmux,
        &pane,
        "Bring the 2 worktrees forward to origin/main now?",
    );
    terminal.raw(&["send-keys", "-t", &pane.0, "n", "Enter"]);
    let screen = wait_for(&terminal.tmux, &pane, "exit=0");
    assert!(screen.contains("is restored: 3 agents."), "{screen}");
}

#[test]
fn sc475_the_agents_that_worked_at_the_stop() {
    let sandbox = shop();
    let server = TmuxServer::new();
    three_agents(&sandbox, &server);
    let busy = |agents: &[&str]| {
        for agent in agents {
            let pane = pane_of(&server, "shop", agent);
            server
                .tmux
                .set_pane_option(&pane, "@loopness-state", "busy")
                .unwrap();
        }
        until("the busy agents in the workspace", || {
            let text = std::fs::read_to_string(sandbox.path(WORKSPACE)).unwrap_or_default();
            text.matches("\"busy\"").count() == agents.len()
        });
    };
    busy(&["api", "web"]);
    success(&person(&sandbox, &server, &["--stop"]));

    success(&person(&sandbox, &server, &["--no-attach"]));

    for agent in ["architect", "api", "web"] {
        let pane = pane_of(&server, "shop", agent);
        assert_eq!(
            server
                .tmux
                .pane_option(&pane, "@loopness-state")
                .unwrap()
                .as_deref(),
            Some("idle"),
            "{agent}"
        );
    }
    assert!(last_args(&sandbox, "work/shop/api").contains("--resume A2"));
    let pane = pane_of(&server, "shop", "architect");
    wait_for(
        &server.tmux,
        &pane,
        "got: RESTORED shop: api, web worked at the stop.",
    );
    sleep(Duration::from_secs(1));
    assert_eq!(
        server
            .tmux
            .capture(&pane)
            .unwrap()
            .matches("got: RESTORED")
            .count(),
        1
    );
    until("the log line", || {
        log_lines(&sandbox, "RESTORED shop: api, web worked at the stop.") == 1
    });
    // A pane that is gone gets no message, and the log gets no line.
    let state = sandbox
        .path("work/shop/.loopness/state")
        .display()
        .to_string();
    let args = [
        "restored",
        "--pane",
        "%999",
        "--cli",
        "claude",
        "--state",
        &state,
        "RESTORED shop: gone",
    ];
    success(
        &process::output(
            command(&sandbox, &server, "work/shop", "", &args).env(PROGRAM.0, PROGRAM.1),
        )
        .unwrap(),
    );
    assert_eq!(log_lines(&sandbox, "RESTORED shop: gone"), 0);
    // No busy agent: no message.
    workspace_has(&sandbox, WORKSPACE, &["\"A1\""]);
    until("no busy agent in the workspace", || {
        !read(&sandbox.path(WORKSPACE)).contains("\"busy\"")
    });
    success(&person(&sandbox, &server, &["--stop"]));
    success(&person(&sandbox, &server, &["--no-attach"]));
    let pane = pane_of(&server, "shop", "architect");
    wait_for(&server.tmux, &pane, "fake claude");
    sleep(Duration::from_secs(2));
    assert!(!server.tmux.capture(&pane).unwrap().contains("RESTORED"));
    // The Architect works too: its name is in the list.
    busy(&["architect", "api"]);
    success(&person(&sandbox, &server, &["--stop"]));
    success(&person(&sandbox, &server, &["--no-attach"]));
    until("the message with the Architect", || {
        log_lines(
            &sandbox,
            "RESTORED shop: architect, api worked at the stop.",
        ) == 1
    });
    let pane = pane_of(&server, "shop", "architect");
    wait_for(&server.tmux, &pane, "got: RESTORED shop: architect, api");
}

#[test]
fn sc476_the_model_and_the_effort_of_a_pane() {
    let sandbox = shop();
    let server = TmuxServer::new();
    success(&person(&sandbox, &server, &["--no-attach"]));
    success(&architect(&sandbox, &server, &["pane", "open", "api"]));
    cli_session(&sandbox, &server, "shop", "api", "claude", "A2");
    // The popup writes the selection into the config.
    let config = read(&sandbox.path(CONFIG)).replace(
        "name = \"api\"\npath = \"api\"\n",
        "name = \"api\"\npath = \"api\"\nmodel = \"claude-sonnet-5-5\"\neffort = \"max\"\n",
    );
    write(&sandbox.path(CONFIG), &config);
    workspace_has(
        &sandbox,
        WORKSPACE,
        &["\"claude-sonnet-5-5\"", "\"effort\": \"max\""],
    );

    success(&person(&sandbox, &server, &["--stop"]));
    success(&person(&sandbox, &server, &["--no-attach"]));

    let args = last_args(&sandbox, "work/shop/api");
    assert!(
        args.contains("--model claude-sonnet-5-5 --effort max"),
        "{args}"
    );
    assert!(args.contains("--resume A2"), "{args}");
    let pane = pane_of(&server, "shop", "api");
    assert_eq!(
        server
            .tmux
            .pane_option(&pane, "@loopness-model")
            .unwrap()
            .as_deref(),
        Some("Sonnet 5.5 / max")
    );
}

#[test]
fn sc477_the_zoom_the_focus_and_a_small_pane() {
    let sandbox = shop();
    let server = TmuxServer::new();
    in_terminal(&sandbox, &server, "work/shop", &["--no-attach"], (100, 50));
    success(&architect(
        &sandbox,
        &server,
        &["pane", "open", "api", "web"],
    ));
    success(&architect(
        &sandbox,
        &server,
        &["position", "api", "1", "2"],
    ));
    success(&architect(
        &sandbox,
        &server,
        &["position", "web", "1", "3"],
    ));
    assert_eq!(server.columns("shop"), [vec!["architect", "api", "web"]]);
    cli_session(&sandbox, &server, "shop", "api", "claude", "A2");
    success(&architect(&sandbox, &server, &["pane", "minimize", "api"]));
    let small = server.size("shop", "api");
    server.raw(&["select-pane", "-t", &pane_of(&server, "shop", "web").0]);
    success(&architect(&sandbox, &server, &["pane", "zoom", "web"]));
    workspace_has(
        &sandbox,
        WORKSPACE,
        &["\"zoom\": \"web\"", "\"focus\": \"web\""],
    );
    success(&person(&sandbox, &server, &["--stop"]));

    in_terminal(&sandbox, &server, "work/shop", &["--no-attach"], (100, 50));

    assert_eq!(
        server.raw(&[
            "display-message",
            "-p",
            "-t",
            "=shop:agents",
            "#{window_zoomed_flag}"
        ]),
        "1"
    );
    let web = pane_of(&server, "shop", "web");
    assert_eq!(
        server.raw(&["display-message", "-p", "-t", &web.0, "#{pane_active}"]),
        "1"
    );
    success(&architect(&sandbox, &server, &["pane", "zoom", "web"]));
    assert_eq!(server.size("shop", "api"), small);
    let text = success(&architect(&sandbox, &server, &["pane", "minimize", "api"]));
    assert!(
        text.contains("api: the pane has its height from before."),
        "{text}"
    );
    // The focus with no zoom.
    let format = "#{window_zoomed_flag} #{pane_active}";
    let focus = || {
        let api = pane_of(&server, "shop", "api");
        server.raw(&["display-message", "-p", "-t", &api.0, format])
    };
    server.raw(&["select-pane", "-t", &pane_of(&server, "shop", "api").0]);
    assert_eq!(focus(), "0 1");
    success(&person(&sandbox, &server, &["--stop"]));
    success(&person(&sandbox, &server, &["--no-attach"]));
    assert_eq!(focus(), "0 1");
}

#[test]
fn sc478_a_terminal_of_a_different_size() {
    let sandbox = shop();
    let root = sandbox.real("work/shop");
    let folder = |path: &str| root.join(path).display().to_string();
    let pane = |name: &str, kind: &str, path: &str| {
        format!(
            r#"{{"name":"{name}","kind":"{kind}","window":"agents","cli":"claude","model":"claude-opus-5-5","effort":"high","folder":"{}"}}"#,
            folder(path)
        )
    };
    let workspace = format!(
        r#"{{"version":1,"panes":[{},{},{}],"layout":{{"w":200,"h":50,"kind":"row","cells":[{{"w":66,"h":50,"agent":"architect"}},{{"w":33,"h":50,"agent":"@board"}},{{"w":99,"h":50,"agent":"api"}}]}},"focus":"architect"}}"#,
        pane("architect", "agent", ".loopness/the-architect"),
        pane("@board", "board", ""),
        pane("api", "agent", "api"),
    );
    write(&sandbox.path(WORKSPACE), &workspace);
    let server = TmuxServer::new();

    in_terminal(&sandbox, &server, "work/shop", &["--no-attach"], (120, 40));

    assert_eq!(server.columns("shop"), [vec!["architect"], vec!["api"]]);
    let (width, _) = server.size("shop", "api");
    assert!(width.abs_diff(60) <= 1, "{width}");
}

#[test]
fn sc479_a_workspace_that_loopness_cannot_read() {
    let sandbox = shop();
    let server = TmuxServer::new();
    let old = r#"{"version":99,"panes":[]}"#;
    write(&sandbox.path(WORKSPACE), old);

    let text = success(&person(&sandbox, &server, &["--no-attach"]));

    let notes = text
        .lines()
        .filter(|line| line.contains("workspace"))
        .count();
    assert_eq!(notes, 1, "{text}");
    let note = "the workspace .loopness/state/workspace.json cannot be read: the version 99 is not known. A new session started, and the old file is .loopness/state/workspace.unreadable.json.";
    assert!(text.contains(note), "{text}");
    assert_eq!(names(&server, "shop"), ["@board", "architect"]);
    let kept = "work/shop/.loopness/state/workspace.unreadable.json";
    assert_eq!(read(&sandbox.path(kept)), old);
    // A file that is not JSON.
    workspace_has(&sandbox, WORKSPACE, &["\"architect\""]);
    success(&person(&sandbox, &server, &["--stop"]));
    write(&sandbox.path(WORKSPACE), "not json");
    let text = success(&person(&sandbox, &server, &["--no-attach"]));
    assert!(text.contains("is not valid JSON"), "{text}");
    assert_eq!(names(&server, "shop"), ["@board", "architect"]);
    assert_eq!(read(&sandbox.path(kept)), "not json");
    // A file that is not text.
    success(&person(&sandbox, &server, &["--stop"]));
    std::fs::write(sandbox.path(WORKSPACE), [0xff]).unwrap();
    let text = success(&person(&sandbox, &server, &["--no-attach"]));
    assert!(
        text.contains("cannot be read: cannot read the file."),
        "{text}"
    );
    assert_eq!(std::fs::read(sandbox.path(kept)).unwrap(), [0xff]);
}

#[test]
fn sc480_the_text_of_the_stop() {
    if !buttons_tmux() {
        return;
    }
    let sandbox = shop();
    let server = TmuxServer::new();
    in_terminal(&sandbox, &server, "work/shop", &["--no-attach"], (200, 50));
    let terminal = Terminal::attach(&server, "shop", 200, 50);
    let (x, y) = close_button(&server, "shop");

    terminal.click(x, y);

    terminal.wait_for("Close the full session shop?");
    // The popup wraps the sentence "The next start of `loopness` restores the session."
    terminal.wait_for("The next start of");
    terminal.wait_for("`loopness` restores the session.");
    terminal.keys(&["n"]);
    terminal.wait_gone("Close the full session shop?");
    drop(terminal);
    let text = success(&person(&sandbox, &server, &["--stop"]));
    assert!(
        text.contains(
            "The session shop stopped. `loopness` restores it, and `loopness --new` starts a new session."
        ),
        "{text}"
    );
}

#[test]
fn sc481_a_pane_whose_cli_ended() {
    let sandbox = shop();
    let server = TmuxServer::new();
    success(&person(&sandbox, &server, &["--no-attach"]));
    success(&architect(&sandbox, &server, &["pane", "open", "api"]));
    cli_session(&sandbox, &server, "shop", "api", "claude", "A2");
    let pane = pane_of(&server, "shop", "api");
    // C-d ends the fake CLI.
    server.raw(&["send-keys", "-t", &pane.0, "C-d"]);
    until("the end of the CLI", || {
        server.raw(&["display-message", "-p", "-t", &pane.0, "#{pane_dead}"]) == "1"
    });
    workspace_has(&sandbox, WORKSPACE, &["\"A2\""]);
    success(&person(&sandbox, &server, &["--stop"]));
    // A CLI that needs 1 second for its input line: the restore waits for it.
    write(&sandbox.path("work/shop/api/.fake-late"), "");

    let text = success(&person(&sandbox, &server, &["--no-attach"]));

    assert!(
        !text.contains("api: its CLI session did not resume"),
        "{text}"
    );
    assert!(last_args(&sandbox, "work/shop/api").contains("--resume A2"));
    let pane = pane_of(&server, "shop", "api");
    assert_eq!(
        server.raw(&["display-message", "-p", "-t", &pane.0, "#{pane_dead}"]),
        "0"
    );
    let screen = server.tmux.capture(&pane).unwrap();
    assert!(screen.contains('❯'), "the restore waits: {screen}");
    // A CLI that shows a dialog: the restore does not wait for 30 seconds.
    success(&person(&sandbox, &server, &["--stop"]));
    write(&sandbox.path("work/shop/api/.fake-dialog"), "");
    let start = Instant::now();
    let text = success(&person(&sandbox, &server, &["--no-attach"]));
    assert!(start.elapsed() < Duration::from_secs(20));
    assert!(
        !text.contains("api: its CLI session did not resume"),
        "{text}"
    );
}

#[test]
fn sc483_the_watcher_of_a_session() {
    let sandbox = shop();
    let server = TmuxServer::new();
    let work_state = "work/shop/.loopness/works/fix/state/workspace.json";
    success(&person(&sandbox, &server, &["--no-attach"]));
    success(&person(
        &sandbox,
        &server,
        &["--work", "fix", "--no-attach"],
    ));
    workspace_has(&sandbox, work_state, &["\"architect\""]);
    until("1 watcher for each session", || {
        watchers(&sandbox, "work/shop", None) == 1
            && watchers(&sandbox, "work/shop", Some("fix")) == 1
    });

    success(&person(&sandbox, &server, &["--work", "fix", "--stop"]));
    let stopped = read(&sandbox.path(work_state));

    until("the end of the watcher of the work", || {
        watchers(&sandbox, "work/shop", Some("fix")) == 0
    });
    assert_eq!(read(&sandbox.path(work_state)), stopped);
    until("1 watcher of the main session", || {
        watchers(&sandbox, "work/shop", None) == 1
    });
    // A new main session, while the server runs: the watcher of the session before ends.
    success(&person(
        &sandbox,
        &server,
        &["--work", "fix", "--no-attach"],
    ));
    success(&person(&sandbox, &server, &["--stop"]));
    success(&person(&sandbox, &server, &["--no-attach"]));
    success(&architect(&sandbox, &server, &["pane", "open", "api"]));
    workspace_has(&sandbox, WORKSPACE, &["\"api\""]);
    until("1 watcher of the new main session", || {
        watchers(&sandbox, "work/shop", None) == 1
    });
    // A config that is not valid does not end the watcher.
    let config = read(&sandbox.path(CONFIG));
    write(&sandbox.path(CONFIG), "not toml");
    sleep(Duration::from_secs(1));
    write(&sandbox.path(CONFIG), &config);
    success(&architect(&sandbox, &server, &["pane", "open", "web"]));
    workspace_has(&sandbox, WORKSPACE, &["\"web\""]);
    // With no session, a watcher ends.
    success(&person(&sandbox, &server, &["--stop"]));
    let root = sandbox.real("work/shop").display().to_string();
    let mut watcher = process::start(
        command(
            &sandbox,
            &server,
            "work/shop",
            "",
            &["workspace-watch", "--root", &root],
        )
        .env(PROGRAM.0, PROGRAM.1),
    )
    .unwrap();
    let start = Instant::now();
    while watcher.try_wait().unwrap().is_none() {
        if start.elapsed() > Duration::from_secs(10) {
            watcher.kill().unwrap();
            panic!("the watcher with no session does not end");
        }
        sleep(Duration::from_millis(50));
    }
}

#[test]
fn sc484_a_restore_that_stops_early() {
    let sandbox = shop();
    let server = TmuxServer::new();
    success(&person(&sandbox, &server, &["--no-attach"]));
    success(&architect(&sandbox, &server, &["pane", "open", "api"]));
    cli_session(&sandbox, &server, "shop", "api", "claude", "A2");
    set_busy(&server, "api");
    success(&person(&sandbox, &server, &["--stop"]));
    write(&sandbox.path("work/shop/api/.fake-quiet"), "");

    let mut restore = process::start(
        command(&sandbox, &server, "work/shop", "", &["--no-attach"]).stdout(Stdio::null()),
    )
    .unwrap();
    until("the pane of api", || {
        server.tmux.has_session("shop").unwrap_or(false)
            && names(&server, "shop").contains(&"api".to_string())
    });
    assert!(restore.try_wait().unwrap().is_none(), "the restore waits");
    let id = restore.id().to_string();
    assert!(
        process::status(Command::new("kill").args(["-INT", &id]))
            .unwrap()
            .success()
    );
    assert!(!restore.wait().unwrap().success());

    let pane = pane_of(&server, "shop", "architect");
    wait_for(
        &server.tmux,
        &pane,
        "got: RESTORED shop: api worked at the stop.",
    );
    until("1 watcher", || watchers(&sandbox, "work/shop", None) == 1);
    success(&architect(&sandbox, &server, &["pane", "open", "web"]));
    workspace_has(&sandbox, WORKSPACE, &["\"web\""]);
}

#[test]
fn sc485_a_number_sign_in_the_path() {
    let sandbox = shop();
    let folder = "work/C#Shop";
    std::fs::rename(sandbox.path("work/shop"), sandbox.path(folder)).unwrap();
    let state = format!("{folder}/.loopness/state");
    let server = TmuxServer::new();
    let run = |agent: &str, args: &[&str]| {
        success(&loopness(&sandbox, &server, folder, agent, args));
    };
    run("", &["--no-attach"]);
    run("architect", &["pane", "open", "api"]);
    workspace_has(&sandbox, &format!("{state}/workspace.json"), &["\"api\""]);
    set_busy(&server, "api");
    run("", &["--stop"]);

    run("", &["--no-attach"]);

    let pane = pane_of(&server, "shop", "architect");
    wait_for(
        &server.tmux,
        &pane,
        "got: RESTORED shop: api worked at the stop.",
    );
    until("the log line", || {
        read(&sandbox.path(&format!("{state}/loop.log"))).contains("RESTORED shop: api")
    });
}

#[test]
fn sc486_a_question_after_the_input_line() {
    let sandbox = shop();
    let catalog = sandbox.path("home/.config/loopness/clis.toml");
    let text = read(&catalog);
    let codex = text.find("\n[[clis]]\nkey = \"codex\"").unwrap();
    let claude = fake_entry("claude", "settle_ms = 2000\n");
    write(&catalog, &format!("{claude}{}", &text[codex..]));
    let server = TmuxServer::new();
    success(&person(&sandbox, &server, &["--no-attach"]));
    success(&architect(&sandbox, &server, &["pane", "open", "api"]));
    set_busy(&server, "api");
    success(&person(&sandbox, &server, &["--stop"]));
    let question = sandbox.path(&format!("{ARCHITECT}/.fake-late-dialog"));
    write(&question, "");

    success(&person(&sandbox, &server, &["--no-attach"]));

    let pane = pane_of(&server, "shop", "architect");
    wait_for(&server.tmux, &pane, "enter to confirm");
    sleep(Duration::from_secs(2));
    assert!(!server.tmux.capture(&pane).unwrap().contains("RESTORED"));
    // The time limit ends while the question shows.
    let state = sandbox
        .path("work/shop/.loopness/state")
        .display()
        .to_string();
    let args = [
        "restored",
        "--pane",
        &pane.0,
        "--cli",
        "claude",
        "--state",
        &state,
        "RESTORED late",
    ];
    success(
        &process::output(
            command(&sandbox, &server, "work/shop", "", &args)
                .env(PROGRAM.0, PROGRAM.1)
                .env("LOOPNESS_FIRST_RUN_TIMEOUT", "1"),
        )
        .unwrap(),
    );
    let api = pane_of(&server, "shop", "api");
    let mark = server.tmux.pane_option(&api, "@loopness-worked").unwrap();
    assert_eq!(mark.as_deref(), Some("1"));
    assert_eq!(log_lines(&sandbox, "RESTORED late"), 0);
    // The question goes away, and a second question comes 1 second after the new input line.
    success(&person(&sandbox, &server, &["--stop"]));
    let twice = sandbox.path(&format!("{ARCHITECT}/.fake-dialog-twice"));
    write(&twice, "");
    success(&person(&sandbox, &server, &["--no-attach"]));
    let pane = pane_of(&server, "shop", "architect");
    let screen = wait_for(&server.tmux, &pane, "Second question");
    assert!(!screen.contains("RESTORED"), "{screen}");
    // The message did not arrive, so the next start sends it.
    success(&person(&sandbox, &server, &["--stop"]));
    std::fs::remove_file(question).unwrap();
    success(&person(&sandbox, &server, &["--no-attach"]));
    let pane = pane_of(&server, "shop", "architect");
    wait_for(
        &server.tmux,
        &pane,
        "got: RESTORED shop: api worked at the stop.",
    );
}

#[test]
fn sc487_a_workspace_with_wrong_values() {
    let sandbox = shop();
    let server = TmuxServer::new();
    three_agents(&sandbox, &server);
    let columns = server.columns("shop");
    success(&person(&sandbox, &server, &["--stop"]));
    let mut saved: serde_json::Value =
        serde_json::from_str(&read(&sandbox.path(WORKSPACE))).unwrap();
    saved["layout"]["w"] = serde_json::json!(u64::MAX);
    saved["layout"]["cells"][1]["h"] = serde_json::json!(u64::MAX);
    let panes = saved["panes"].as_array_mut().unwrap();
    for pane in panes.iter_mut() {
        match pane["name"].as_str().unwrap() {
            "api" => pane["session"] = serde_json::json!("--dangerously-skip-permissions"),
            "web" => pane["session"] = serde_json::json!(5),
            _ => {}
        }
    }
    panes.push(serde_json::json!({
        "name": "x\u{1b}]0;TITLE\u{7}", "kind": "agent", "window": "agents",
        "options": {"@loopness-state": "busy"},
    }));
    panes.push(serde_json::json!({
        "name": "tests", "kind": "part", "window": "hidden",
        "options": {"@loopness-review-lead": "codereview-\u{1b}]0;TITLE\u{7}api"},
    }));
    write(&sandbox.path(WORKSPACE), &saved.to_string());

    let text = success(&person(&sandbox, &server, &["--no-attach"]));

    for agent in ["api", "web"] {
        let note = format!("{agent}: its CLI session did not resume.");
        assert!(text.contains(&note), "{text}");
        assert!(!last_args(&sandbox, &format!("work/shop/{agent}")).contains("resume"));
    }
    assert!(!last_args(&sandbox, "work/shop/api").contains("dangerously"));
    assert!(last_args(&sandbox, ARCHITECT).contains("--resume A1"));
    assert!(!text.contains(['\u{1b}', '\u{7}']), "{text:?}");
    assert!(
        text.contains("x--0-TITLE-: its pane did not come back"),
        "{text}"
    );
    assert!(
        text.contains("codereview-]0;TITLEapi: its pane did not come back"),
        "{text}"
    );
    assert_eq!(server.columns("shop"), columns);
}

#[test]
fn sc488_a_restore_before_the_first_run() {
    let sandbox = shop();
    std::fs::remove_file(sandbox.path("work/shop/.loopness/state/initialized")).unwrap();
    let server = TmuxServer::new();
    success(&person(&sandbox, &server, &["--no-attach"]));
    let pane = pane_of(&server, "shop", "architect");
    wait_for(&server.tmux, &pane, "got: /loopness-init");
    cli_session(&sandbox, &server, "shop", "architect", "claude", "A1");
    success(&person(&sandbox, &server, &["--stop"]));

    success(&person(&sandbox, &server, &["--no-attach"]));

    let pane = pane_of(&server, "shop", "architect");
    sleep(Duration::from_secs(2));
    let screen = server.tmux.capture(&pane).unwrap();
    assert!(!screen.contains("loopness-init"), "{screen}");
    success(&person(&sandbox, &server, &["--stop"]));
    write(&sandbox.path(&format!("{ARCHITECT}/.fake-no-session")), "");
    success(&person(&sandbox, &server, &["--no-attach"]));
    let pane = pane_of(&server, "shop", "architect");
    wait_for(&server.tmux, &pane, "got: /loopness-init");
}

#[test]
fn sc489_the_label_of_a_cli_that_takes_no_model_on_a_resume() {
    let sandbox = shop();
    let catalog = sandbox.path("home/.config/loopness/clis.toml");
    let text = read(&catalog) + &fake_entry("vibe", "");
    write(&catalog, &text);
    let vibe = read(&sandbox.path(CONFIG)).replace("cli = \"codex\"", "cli = \"vibe\"");
    write(&sandbox.path(CONFIG), &vibe);
    let server = TmuxServer::new();
    success(&person(&sandbox, &server, &["--no-attach"]));
    success(&architect(&sandbox, &server, &["pane", "open", "web"]));
    let start = r#"{"hook_event_name":"session_start","session_id":"A3","parent_session_id":null}"#;
    hook(&sandbox, &server, "shop", "web", "vibe", start);
    let label = || {
        let pane = pane_of(&server, "shop", "web");
        server
            .tmux
            .pane_option(&pane, "@loopness-model")
            .unwrap()
            .unwrap_or_default()
    };
    assert_eq!(label(), "Mistral Large 4.0 / high");
    success(&person(&sandbox, &server, &["--stop"]));
    let changed = vibe.replace("cli = \"vibe\"", "cli = \"vibe\"\nmodel = \"zai-glm-5-3\"");
    write(&sandbox.path(CONFIG), &changed);

    success(&person(&sandbox, &server, &["--no-attach"]));

    assert_eq!(last_args(&sandbox, "work/shop/web"), "--trust --resume A3");
    assert_eq!(label(), "Mistral Large 4.0 / high");
    success(&person(&sandbox, &server, &["--stop"]));
    write(&sandbox.path("work/shop/web/.fake-no-session"), "");
    success(&person(&sandbox, &server, &["--no-attach"]));
    assert_eq!(label(), "Zai Glm 5.3 / high");
    // No CLI session at the stop, and a different model in the config.
    assert_eq!(session_of(&server, "web"), None);
    success(&person(&sandbox, &server, &["--stop"]));
    write(&sandbox.path(CONFIG), &vibe);
    success(&person(&sandbox, &server, &["--no-attach"]));
    assert_eq!(label(), "Mistral Large 4.0 / high");
}

#[test]
fn sc490_a_new_cli_session_in_a_pane_whose_cli_ended() {
    let sandbox = shop();
    let server = TmuxServer::new();
    success(&person(&sandbox, &server, &["--no-attach"]));
    success(&architect(&sandbox, &server, &["pane", "open", "api"]));
    cli_session(&sandbox, &server, "shop", "api", "claude", "A2");
    workspace_has(&sandbox, WORKSPACE, &["\"A2\""]);
    let pane = pane_of(&server, "shop", "api");
    server.raw(&["send-keys", "-t", &pane.0, "C-d"]);
    until("the end of the CLI", || {
        server.raw(&["display-message", "-p", "-t", &pane.0, "#{pane_dead}"]) == "1"
    });

    success(&architect(&sandbox, &server, &["pane", "open", "api"]));

    until("a workspace with no old session", || {
        !read(&sandbox.path(WORKSPACE)).contains("\"A2\"")
    });
}

#[test]
fn sc491_a_cli_that_ends_at_once() {
    let sandbox = shop();
    let server = TmuxServer::new();
    success(&person(&sandbox, &server, &["--no-attach"]));
    cli_session(&sandbox, &server, "shop", "architect", "claude", "A1");
    success(&person(&sandbox, &server, &["--stop"]));
    write(&sandbox.path(&format!("{ARCHITECT}/.fake-no-session")), "");
    // A shell that needs no time to start its script: the CLI ends in some milliseconds.
    for _ in 0..3 {
        let text = success(&person(&sandbox, &server, &["--no-attach"]));

        assert!(
            text.contains("The session shop is restored: 1 agents."),
            "{text}"
        );
        assert!(
            text.contains("architect: its CLI session did not resume."),
            "{text}"
        );
        fresh_start(&sandbox, ARCHITECT);
        cli_session(&sandbox, &server, "shop", "architect", "claude", "A1");
        success(&person(&sandbox, &server, &["--stop"]));
    }
}

#[test]
fn sc493_a_start_directly_after_a_stop() {
    let sandbox = shop();
    let server = TmuxServer::new();
    let with_period = |args: &[&str], program: &str| {
        let mut command = command(&sandbox, &server, "work/shop", "", args);
        command
            .env(PROGRAM.0, program)
            .env("LOOPNESS_WORKSPACE_PERIOD", "5");
        command
    };
    success(&process::output(&mut with_period(&["--no-attach"], "")).unwrap());
    // `dash` as `/bin/sh` keeps the old watcher alive after the end of the server, and `bash` does
    // not. So the test starts a watcher that no server ends. It writes the file after it read the
    // session, then it sleeps.
    std::fs::remove_file(sandbox.path(WORKSPACE)).ok();
    let root = sandbox.real("work/shop").display().to_string();
    let mut old = process::start(&mut with_period(
        &["workspace-watch", "--root", &root],
        PROGRAM.1,
    ))
    .unwrap();
    workspace_has(&sandbox, WORKSPACE, &["\"architect\""]);

    success(&person(&sandbox, &server, &["--stop"]));
    success(&person(&sandbox, &server, &["--no-attach"]));
    let start = Instant::now();
    while old.try_wait().unwrap().is_none() {
        if start.elapsed() > Duration::from_secs(10) {
            old.kill().unwrap();
            panic!("the watcher of the old session does not end");
        }
        sleep(Duration::from_millis(50));
    }
    until("1 watcher", || watchers(&sandbox, "work/shop", None) == 1);
}

#[test]
fn sc494_the_end_of_the_server_directly_after_a_start() {
    let sandbox = shop();
    let server = TmuxServer::new();
    let file = sandbox.path(WORKSPACE);
    let seen = sandbox.path("seen");
    // Each new pane opens after 1 second, 5 periods of the watcher. `seen` gets the workspace of that
    // time. `end` comes before the real tmux.
    let slow = |end: &str| {
        let real = loopness::detect::program::find("tmux").expect("tmux on the PATH");
        write(&seen, "");
        sandbox.fake(
            "tmux",
            &format!(
                "case \"$*\" in *split-window*)\n  /bin/sleep 1\n  /bin/cat '{}' >> '{}' 2>/dev/null\n  \
                 echo split >> '{}'\n  {end} ;;\nesac\nexec '{}' \"$@\"",
                file.display(),
                seen.display(),
                seen.display(),
                real.display()
            ),
        );
    };

    slow("");
    success(&person(&sandbox, &server, &["--no-attach"]));
    let started = Instant::now();
    assert_eq!(read(&seen), "split\n", "no workspace before the board");
    assert_eq!(ready(&server), "1", "the mark of the start");
    workspace_has(&sandbox, WORKSPACE, &["\"@board\""]);
    // The mark of the start gives the workspace, not the limit of 5 seconds.
    assert!(started.elapsed() < Duration::from_secs(3));

    success(&architect(&sandbox, &server, &["pane", "open", "api"]));
    workspace_has(&sandbox, WORKSPACE, &["\"@board\"", "\"api\""]);
    server.tmux.kill_server().unwrap();
    slow("");
    let before = read(&file);
    success(&person(&sandbox, &server, &["--no-attach"]));
    server.tmux.kill_server().unwrap();
    assert_eq!(read(&seen), format!("{before}split\n").repeat(2));
    sandbox.link("tmux");
    success(&person(&sandbox, &server, &["--no-attach"]));
    assert_eq!(ready(&server), "1", "the mark of the restore");
    assert_eq!(names(&server, "shop"), ["@board", "api", "architect"]);
    success(&architect(&sandbox, &server, &["pane", "open", "web"]));
    // The time has no command of the test: 1 period of the watcher and 1 snapshot.
    let started = Instant::now();
    workspace_has(&sandbox, WORKSPACE, &["\"web\""]);
    // The mark of the restore gives the workspace, not the limit of 5 seconds.
    assert!(started.elapsed() < Duration::from_secs(3));

    // A start that stops before the board opens.
    success(&person(&sandbox, &server, &["--stop"]));
    slow("exit 1");
    let mut start = process::start(
        command(
            &sandbox,
            &server,
            "work/shop",
            "",
            &["--new", "--no-attach"],
        )
        .stdout(Stdio::null()),
    )
    .unwrap();
    until("the session", || {
        server.tmux.has_session("shop").unwrap_or(false)
            && names(&server, "shop").contains(&"architect".to_string())
    });
    start.kill().unwrap();
    start.wait().unwrap();
    assert!(!file.exists(), "no workspace before the limit");
    workspace_has(&sandbox, WORKSPACE, &["\"architect\""]);
}

#[test]
fn sc495_the_red_button_keeps_the_last_change() {
    if !buttons_tmux() {
        return;
    }
    let sandbox = shop();
    let server = TmuxServer::new();
    // The watcher reads the session at its start, and then after 60 seconds.
    let slow = |args: &[&str]| {
        let mut command = command(&sandbox, &server, "work/shop", "", args);
        success(&process::output(command.env("LOOPNESS_WORKSPACE_PERIOD", "60")).unwrap());
    };
    slow(&["--no-attach"]);
    sleep(Duration::from_secs(1));
    success(&architect(&sandbox, &server, &["pane", "open", "web"]));
    let before = std::fs::read_to_string(sandbox.path(WORKSPACE)).unwrap_or_default();
    assert!(!before.contains("\"web\""), "{before}");

    close_with_button(&server, "shop");

    let main = read(&sandbox.path(WORKSPACE));
    // The red button of a work.
    let work_state = "work/shop/.loopness/works/fix/state/workspace.json";
    slow(&["--work", "fix", "--no-attach"]);
    std::fs::remove_file(sandbox.path(work_state)).ok();
    close_with_button(&server, "shop-fix");
    assert!(read(&sandbox.path(work_state)).contains("\"architect\""));
    assert_eq!(read(&sandbox.path(WORKSPACE)), main);

    slow(&["--no-attach"]);
    assert_eq!(names(&server, "shop"), ["@board", "architect", "web"]);
}

#[test]
fn sc496_the_watcher_writes_only_a_change() {
    use std::os::unix::fs::MetadataExt as _;
    let sandbox = shop();
    let server = TmuxServer::new();
    success(&person(&sandbox, &server, &["--no-attach"]));
    workspace_has(&sandbox, WORKSPACE, &["\"@board\"", "\"architect\""]);
    // Each write makes a new file.
    let file = || {
        let data = std::fs::metadata(sandbox.path(WORKSPACE)).unwrap();
        (data.ino(), data.modified().unwrap())
    };
    sleep(Duration::from_secs(1));
    let before = file();

    // 10 periods of the watcher.
    sleep(Duration::from_secs(2));

    assert_eq!(file(), before);
    success(&architect(&sandbox, &server, &["pane", "open", "web"]));
    workspace_has(&sandbox, WORKSPACE, &["\"web\""]);
}

#[test]
fn sc497_the_facts_of_each_pane_in_the_workspace() {
    let sandbox = shop();
    let server = TmuxServer::new();
    success(&person(&sandbox, &server, &["--no-attach"]));
    success(&architect(&sandbox, &server, &["pane", "open", "api"]));
    success(&architect(&sandbox, &server, &["reviewer", "open", "api"]));

    success(&person(&sandbox, &server, &["--stop"]));

    let saved: serde_json::Value = serde_json::from_str(&read(&sandbox.path(WORKSPACE))).unwrap();
    let pane = |name: &str, kind: &str| {
        let panes = saved["panes"].as_array().unwrap();
        panes
            .iter()
            .find(|pane| pane["name"] == name && pane["kind"] == kind)
            .unwrap_or_else(|| panic!("no {kind} {name}: {saved}"))
    };
    for (name, kind, window) in [
        ("architect", "agent", "agents"),
        ("@board", "board", "agents"),
        ("api", "agent", "agents"),
        ("codereview-api", "box", "agents"),
        ("codereview-api", "lead", "hidden"),
    ] {
        assert_eq!(pane(name, kind)["window"], window, "{name} {kind}");
    }
    for (name, kind, folder) in [
        ("architect", "agent", ARCHITECT),
        ("api", "agent", "work/shop/api"),
        ("@board", "board", "work/shop"),
    ] {
        let folder = sandbox.real(folder).display().to_string();
        assert_eq!(pane(name, kind)["folder"], folder, "{name}");
    }
}

#[test]
fn sc498_a_pane_of_3_rows() {
    let sandbox = shop();
    let server = TmuxServer::new();
    success(&person(&sandbox, &server, &["--no-attach"]));
    success(&architect(&sandbox, &server, &["pane", "open", "api"]));
    success(&architect(
        &sandbox,
        &server,
        &["position", "api", "1", "2"],
    ));
    cli_session(&sandbox, &server, "shop", "api", "claude", "A2");
    let api = pane_of(&server, "shop", "api");
    server.raw(&["resize-pane", "-t", &api.0, "-y", "3"]);
    assert_eq!(server.size("shop", "api").1, 3);
    success(&person(&sandbox, &server, &["--stop"]));
    write(&sandbox.path("work/shop/api/.fake-quiet"), "");

    let mut restore = process::start(
        command(&sandbox, &server, "work/shop", "", &["--no-attach"]).stdout(Stdio::null()),
    )
    .unwrap();

    until("the pane of api with 3 rows", || {
        server.tmux.has_session("shop").unwrap_or(false)
            && names(&server, "shop").contains(&"api".to_string())
            && server.size("shop", "api").1 == 3
    });
    // The limit of a small pane is 5 seconds.
    sleep(Duration::from_secs(8));
    let ended = restore.try_wait().unwrap();
    restore.kill().ok();
    restore.wait().unwrap();
    assert!(ended.is_none(), "the restore waits");
}

#[test]
fn sc499_a_cli_that_the_person_changed_after_the_stop() {
    let sandbox = shop();
    let server = TmuxServer::new();
    three_agents(&sandbox, &server);
    success(&person(&sandbox, &server, &["--stop"]));
    let config = read(&sandbox.path(CONFIG)).replace("cli = \"codex\"\n", "");
    write(&sandbox.path(CONFIG), &config);

    let text = success(&person(&sandbox, &server, &["--no-attach"]));

    assert!(
        text.contains("web: its CLI session did not resume. A new CLI session started."),
        "{text}"
    );
    until("the new start of web", || {
        args_of(&sandbox, "work/shop/web").len() == 2
    });
    let args = last_args(&sandbox, "work/shop/web");
    assert!(!args.contains("resume"), "{args}");
}

#[test]
fn sc512_a_workspace_with_no_architect() {
    let sandbox = shop();
    let server = TmuxServer::new();
    three_agents(&sandbox, &server);
    server.raw(&["kill-pane", "-t", &pane_of(&server, "shop", "architect").0]);
    let api = pane_of(&server, "shop", "api");
    server.raw(&["select-pane", "-t", &api.0]);
    success(&person(&sandbox, &server, &["--stop"]));
    let saved = read(&sandbox.path(WORKSPACE));
    assert!(!saved.contains("\"architect\""), "{saved}");

    let text = success(&person(&sandbox, &server, &["--no-attach"]));

    let layout = "the layout did not come back: the workspace has no place for architect.";
    let architect = "architect: its CLI session did not resume. A new CLI session started.";
    for note in [layout, architect] {
        assert_eq!(text.matches(note).count(), 1, "{text}");
    }
    assert_eq!(text.matches(" did not ").count(), 2, "{text}");
    assert!(
        text.contains("The session shop is restored: 3 agents."),
        "{text}"
    );
    let all = ["@board", "api", "architect", "web"];
    assert_eq!(names(&server, "shop"), all);
    let args = last_args(&sandbox, "work/shop/api");
    assert!(args.contains("--resume A2"), "{args}");
    let api = pane_of(&server, "shop", "api");
    assert_eq!(
        server.raw(&["display-message", "-p", "-t", &api.0, "#{pane_active}"]),
        "1"
    );

    // The new workspace has a place for the Architect.
    success(&person(&sandbox, &server, &["--stop"]));
    let text = success(&person(&sandbox, &server, &["--no-attach"]));
    assert!(!text.contains("the layout did not come back"), "{text}");
    assert_eq!(names(&server, "shop"), all);

    // The zoom comes back with no layout too.
    server.raw(&["kill-pane", "-t", &pane_of(&server, "shop", "architect").0]);
    let api = pane_of(&server, "shop", "api");
    server.raw(&["resize-pane", "-Z", "-t", &api.0]);
    success(&person(&sandbox, &server, &["--stop"]));
    let text = success(&person(&sandbox, &server, &["--no-attach"]));
    assert!(text.contains(layout), "{text}");
    let api = pane_of(&server, "shop", "api");
    let format = "#{window_zoomed_flag} #{pane_active}";
    assert_eq!(
        server.raw(&["display-message", "-p", "-t", &api.0, format]),
        "1 1"
    );
}

/// A watcher that read the session `shop` and did not write its workspace yet. The end of a server
/// does not stop it.
fn held_watcher(sandbox: &Sandbox, server: &TmuxServer) -> Child {
    let root = sandbox.real("work/shop").display().to_string();
    // The last call of a snapshot.
    sandbox.tmux_holds("*window_zoomed_flag*");
    let args = ["workspace-watch", "--root", &root];
    let watcher =
        process::start(command(sandbox, server, "work/shop", "", &args).env(PROGRAM.0, PROGRAM.1))
            .unwrap();
    until("the read of the watcher", || sandbox.tmux_is_held());
    watcher
}

/// The watcher of `held_watcher` continues and ends. It does not change the workspace, which has
/// `web`.
fn writes_nothing(sandbox: &Sandbox, mut watcher: Child) {
    let workspace = read(&sandbox.path(WORKSPACE));
    assert!(workspace.contains("\"web\""), "{workspace}");
    sandbox.tmux_goes_on();
    watcher.wait().unwrap();
    assert_eq!(read(&sandbox.path(WORKSPACE)), workspace);
}

#[test]
fn sc575_the_save_of_a_stop_is_the_last_write() {
    let sandbox = shop();
    let server = TmuxServer::new();
    // The watcher of the session reads it at its start, and then after 60 seconds.
    let start = |args: &[&str]| {
        let mut command = command(&sandbox, &server, "work/shop", "", args);
        let command = command.env("LOOPNESS_WORKSPACE_PERIOD", "60");
        success(&process::output(command).unwrap());
    };
    start(&["--no-attach"]);
    let watcher = held_watcher(&sandbox, &server);
    success(&architect(&sandbox, &server, &["pane", "open", "web"]));

    success(&person(&sandbox, &server, &["--stop"]));

    writes_nothing(&sandbox, watcher);

    // A write that runs now has the lock: a stop waits for its end.
    start(&["--no-attach"]);
    let lock = std::fs::File::create(sandbox.path("work/shop/.loopness/state/workspace.lock"));
    let lock = lock.unwrap();
    lock.lock().unwrap();
    let mut stop = process::start(
        command(&sandbox, &server, "work/shop", "", &["--stop"]).stdout(Stdio::null()),
    )
    .unwrap();
    sleep(Duration::from_millis(1000));
    assert!(server.tmux.has_session("shop").unwrap());
    lock.unlock().unwrap();
    assert!(stop.wait().unwrap().success());
    assert!(!server.tmux.has_session("shop").unwrap());
    // A write that does not end: the stop does not wait for it.
    start(&["--no-attach"]);
    lock.lock().unwrap();
    let begin = Instant::now();
    success(&person(&sandbox, &server, &["--stop"]));
    assert!(begin.elapsed() < Duration::from_secs(8));
    assert!(!server.tmux.has_session("shop").unwrap());
    lock.unlock().unwrap();

    if !buttons_tmux() {
        return;
    }
    start(&["--new", "--no-attach"]);
    let watcher = held_watcher(&sandbox, &server);
    success(&architect(&sandbox, &server, &["pane", "open", "web"]));

    close_with_button(&server, "shop");

    writes_nothing(&sandbox, watcher);
}

/// A link at `name` of the state folder to a file with 5 lines. The result is that file.
fn state_link(sandbox: &Sandbox, name: &str) -> std::path::PathBuf {
    let target = sandbox.path("outside/notes.txt");
    write(&target, NOTES);
    let place = sandbox.path("work/shop/.loopness/state").join(name);
    let _ = std::fs::remove_file(&place);
    std::os::unix::fs::symlink(&target, place).unwrap();
    target
}

const NOTES: &str = "1\n2\n3\n4\n5\n";

#[test]
fn sc607_the_lock_of_the_workspace() {
    let (sandbox, server) = (shop(), TmuxServer::new());
    let target = state_link(&sandbox, "workspace.lock");

    success(&person(&sandbox, &server, &["--no-attach"]));
    success(&person(&sandbox, &server, &["--stop"]));

    assert_eq!(read(&target), NOTES);
    let lock = sandbox.path("work/shop/.loopness/state/workspace.lock");
    assert!(std::fs::symlink_metadata(lock).unwrap().is_file());
    let saved: serde_json::Value = serde_json::from_str(&read(&sandbox.path(WORKSPACE))).unwrap();
    assert_eq!(saved["panes"][0]["name"], "architect");
    let log = read(&sandbox.path(LOG));
    let line = "removed a symbolic link: `.loopness/state/workspace.lock` is a file of loopness";
    assert_eq!(log.matches(line).count(), 1, "{log}");
}

#[test]
fn sc609_the_temporary_file_of_the_workspace() {
    let (sandbox, server) = (shop(), TmuxServer::new());
    // The watcher reads the session at its start, and then after 60 seconds: only the stop writes.
    let mut start = command(&sandbox, &server, "work/shop", "", &["--no-attach"]);
    success(&process::output(start.env("LOOPNESS_WORKSPACE_PERIOD", "60")).unwrap());
    success(&architect(&sandbox, &server, &["pane", "open", "web"]));
    let target = state_link(&sandbox, "workspace.json");
    let place = sandbox.path("work/shop/.loopness/state");
    // `exec` keeps the process ID of the shell. The second name is the name of version 0.7.0.
    let script = format!(
        "cd '{}' && for name in .workspace-$$.tmp workspace.json.$$.tmp; do ln -s '{}' $name; done; \
         exec '{}' --stop",
        place.display(),
        target.display(),
        env!("CARGO_BIN_EXE_loopness")
    );
    sandbox.link("ln");
    let mut stop = sandbox.command("sh");
    stop.args(["-c", &script])
        .env("LOOPNESS_TMUX_SOCKET", &server.name)
        .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
        .stdin(Stdio::null());
    success(&process::output(&mut stop).unwrap());

    assert_eq!(read(&target), NOTES);
    let file = sandbox.path(WORKSPACE);
    assert!(std::fs::symlink_metadata(&file).unwrap().is_file());
    let saved: serde_json::Value = serde_json::from_str(&read(&file)).unwrap();
    let panes = saved["panes"].as_array().unwrap();
    assert!(panes.iter().any(|pane| pane["name"] == "web"), "{saved}");
}

/// The session of `shop` whose agent `api` worked, for a run of the hidden command `restored`: the
/// sandbox, the server, and the panes of the Architect and of `api`.
fn worked() -> (Sandbox, TmuxServer, PaneId, PaneId) {
    let sandbox = shop();
    let server = TmuxServer::new();
    success(&person(&sandbox, &server, &["--no-attach"]));
    success(&architect(&sandbox, &server, &["pane", "open", "api"]));
    let api = pane_of(&server, "shop", "api");
    let tmux = &server.tmux;
    tmux.set_pane_option(&api, "@loopness-worked", "1").unwrap();
    let pane = pane_of(&server, "shop", "architect");
    (sandbox, server, pane, api)
}

/// Run `restored` with the text `RESTORED late` and the time limit `limit` in seconds.
fn restore_late(sandbox: &Sandbox, server: &TmuxServer, pane: &PaneId, limit: &str) {
    let state = sandbox.path("work/shop/.loopness/state");
    let state = state.display().to_string();
    let mut args = vec!["restored", "--pane", &pane.0, "--cli", "claude"];
    args.extend(["--state", &state, "RESTORED late"]);
    let mut command = command(sandbox, server, "work/shop", "", &args);
    command.env(PROGRAM.0, PROGRAM.1);
    command.env("LOOPNESS_FIRST_RUN_TIMEOUT", limit);
    success(&process::output(&mut command).unwrap());
}

/// The mark of `api`, and the number of the log lines of the delivery.
fn delivered(sandbox: &Sandbox, server: &TmuxServer, api: &PaneId) -> (Option<String>, usize) {
    let mark = server.tmux.pane_option(api, "@loopness-worked").unwrap();
    let line = "RESTORED late The text went to the Architect.";
    (mark, log_lines(sandbox, line))
}

/// The message `RESTORED`. The first run is in `tests/session.rs`.
#[test]
fn sc651_a_dialog_after_the_text_of_a_restore() {
    // The person answers the dialog, or the dialog stays for the full time.
    for (answers, limit) in [(true, "60"), (false, "4")] {
        let (sandbox, server, pane, api) = worked();
        let ask = "\x1b[2J\x1b[HDo you want to proceed?\nesc to cancel\nDIALOG SHOWN\n";
        write(&sandbox.path(&format!("{ARCHITECT}/.fake-ask")), ask);
        let typed = format!("*'send-keys -t {} -l '*", pane.0);
        sandbox.tmux_shows_after(&typed, &pane.0, "DIALOG SHOWN");
        let input = || read(&sandbox.path(&format!("{ARCHITECT}/.fake-input")));

        std::thread::scope(|scope| {
            let run = scope.spawn(|| restore_late(&sandbox, &server, &pane, limit));
            sandbox.wait_for_looks(&pane, 2);
            assert_eq!(sandbox.enters(&pane), 0);
            assert_eq!(input(), "RESTORED late");
            if answers {
                server.raw(&["send-keys", "-t", &pane.0, "-l", "y"]);
            }
            run.join().unwrap();
        });

        let (mark, lines) = delivered(&sandbox, &server, &api);
        if answers {
            wait_for(&server.tmux, &pane, "got: RESTORED late");
            assert_eq!(input(), "RESTORED latey\r");
            assert_eq!((mark, lines), (None, 1));
        } else {
            assert_eq!(sandbox.enters(&pane), 0);
            assert_eq!(input(), "RESTORED late");
            assert_eq!((mark.as_deref(), lines), (Some("1"), 0));
        }
    }
}

/// The hook sets the waiting mark after the text, the input line keeps the text, and the mark
/// stays.
#[test]
fn sc651_a_mark_of_the_hook_that_stays() {
    let (sandbox, server, pane, api) = worked();
    let typed = format!("*'send-keys -t {} -l '*", pane.0);
    let hook = format!("tmux set-option -p -t {} @loopness-waiting 1", pane.0);
    sandbox.tmux_after(&typed, &hook);

    restore_late(&sandbox, &server, &pane, "4");

    assert_eq!(sandbox.enters(&pane), 0);
    let (mark, lines) = delivered(&sandbox, &server, &api);
    assert_eq!((mark.as_deref(), lines), (Some("1"), 0));
}

/// The screens that Loopness reads after the text, 1 for each look. The last one stays. No look has
/// the full text alone in the input line in the time limit.
#[test]
fn sc651_the_screen_directly_before_the_enter() {
    const RULE: &str = "────────────";
    let input_line = |text: &str| format!("{RULE}\n❯ {text}\n{RULE}\n");
    let dialog = "Do you want to proceed?\n".to_string();
    let (whole, part) = (input_line("RESTORED late"), input_line("RESTORED"));
    // The name, the screens, and the seconds that a look after the first one takes.
    let cases = [
        ("a part", vec![dialog.clone(), part.clone()], 0),
        ("no text", vec![dialog.clone(), input_line("")], 0),
        (
            "an extra row",
            vec![dialog.clone(), input_line("RESTORED late\n  extra")],
            0,
        ),
        (
            "a second dialog",
            vec![dialog.clone(), part, format!("{whole}{dialog}")],
            0,
        ),
        ("a slow look", vec![dialog, whole], 4),
    ];
    std::thread::scope(|scope| {
        for (name, screens, slow) in &cases {
            scope.spawn(move || {
                let (sandbox, server, pane, api) = worked();
                for (index, screen) in screens.iter().enumerate() {
                    write(&sandbox.path(&format!("look-{index}")), screen);
                }
                let last = screens.len() - 1;
                let real = loopness::detect::program::find("tmux").unwrap();
                let id = &pane.0;
                let folder = sandbox.path("");
                // The file `looks` is there after the text. It has the number of the looks.
                sandbox.recorder(
                    "tmux",
                    &format!(
                        "cd '{folder}'\ncase \"$*\" in\n\
                         *'send-keys -t {id} -l '*) '{real}' \"$@\" || exit; echo 0 > looks; exit 0 ;;\n\
                         *'capture-pane -e -p -t {id}') if [ -e looks ]; then\n\
                         read -r n < looks; echo $((n + 1)) > looks\n\
                         [ $n = 0 ] || /bin/sleep {slow}\n[ $n -le {last} ] || n={last}\n\
                         exec /bin/cat look-$n\nfi ;;\nesac\nexec '{real}' \"$@\"",
                        folder = folder.display(),
                        real = real.display(),
                    ),
                );

                restore_late(&sandbox, &server, &pane, "4");

                let looks: usize = read(&sandbox.path("looks")).trim().parse().unwrap();
                assert!(looks > last, "{name}: {looks} looks");
                assert_eq!(sandbox.enters(&pane), 0, "{name}");
                let (mark, lines) = delivered(&sandbox, &server, &api);
                assert_eq!((mark.as_deref(), lines), (Some("1"), 0), "{name}");
            });
        }
    });
}
