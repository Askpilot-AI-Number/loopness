//! The scenarios of `docs/scenarios/output.md`.
#![cfg(unix)]

mod common;

use common::{
    BANNER, PROGRAM, Sandbox, TmuxServer, WAIT, closed_pipe, output_with_streams, read, wait_for,
    write,
};
use loopness::mux::{Mux, PaneId};
use loopness::output;
use loopness::process;
use std::io::{BufRead as _, BufReader};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixDatagram;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

const RED: &str = "\x1b[38;2;237;106;94m";
const YELLOW: &str = "\x1b[38;2;244;191;79m";
const GREEN: &str = "\x1b[38;2;97;197;84m";

/// The banner with 5 rows and the name `name` of the command, as tmux gives its text.
fn banner(name: &str) -> String {
    format!("{BANNER}\n  {} · {name}\n\n", loopness::VERSION)
}

/// The banner of a terminal with less than 77 columns.
fn banner_small(name: &str) -> String {
    format!(
        "\n  █  █  █  Loopness\n\n  {} · {name}\n\n",
        loopness::VERSION
    )
}

/// Each row of the pane, also the rows that went up. With `colors`, the text has its SGR codes.
fn rows(server: &TmuxServer, pane: &PaneId, colors: bool) -> String {
    let mut args = vec!["capture-pane", "-p", "-S", "-", "-t", &pane.0];
    if colors {
        args.push("-e");
    }
    server.raw(&args)
}

/// Run `loopness ARGS` in a terminal of `width` columns, in `folder` of the sandbox, with the
/// variables `extra`. The result is the text, then the text with its SGR codes.
fn run_wide(
    sandbox: &Sandbox,
    folder: &str,
    width: usize,
    extra: &[&str],
    args: &[&str],
) -> (String, String) {
    let server = TmuxServer::new();
    server.raw(&["new-session", "-d", "-s", "keep", "sleep 600"]);
    server.raw(&["set-option", "-g", "default-size", &format!("{width}x50")]);
    let extra: Vec<String> = extra.iter().map(|text| text.to_string()).collect();
    let pane = sandbox.terminal_with(&server, folder, &extra, args);
    wait_for(&server.tmux, &pane, "exit=");
    (rows(&server, &pane, false), rows(&server, &pane, true))
}

/// `run_wide` with 100 columns and true color.
fn run(sandbox: &Sandbox, folder: &str, args: &[&str]) -> (String, String) {
    run_wide(sandbox, folder, 100, &["COLORTERM=truecolor"], args)
}

/// `run_wide` with the mark of a program of Loopness: it can run each command, also in a terminal.
fn run_program(sandbox: &Sandbox, width: usize, args: &[&str]) -> (String, String) {
    let mark = format!("{}={}", PROGRAM.0, PROGRAM.1);
    run_wide(sandbox, "work/shop", width, &[&mark], args)
}

/// The output of `loopness ARGS` as an agent in the project `shop`.
fn agent(sandbox: &Sandbox, args: &[&str]) -> String {
    let output = sandbox.loopness_as("work/shop", "architect", args);
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// The output of `loopness ARGS` with a pipe.
fn piped(sandbox: &Sandbox, folder: &str, args: &[&str]) -> String {
    String::from_utf8_lossy(&sandbox.loopness(folder, args).stdout).into_owned()
}

#[test]
fn sc377_the_banner() {
    let sandbox = Sandbox::complete();

    let (text, colors) = run_wide(&sandbox, "work", 80, &["COLORTERM=truecolor"], &["doctor"]);

    assert!(text.starts_with(&banner("doctor")), "{text}");
    let name = format!("  \x1b[2m{} · doctor\x1b[0m", loopness::VERSION);
    for part in [
        name.as_str(),
        "\n\n  \x1b[1mSystem\x1b[0m\n",
        &format!("\n    {GREEN}✓\x1b[39m git "),
        &format!("\n    {YELLOW}•\x1b[39m no project: "),
        &format!("\n\n  {GREEN}✓\x1b[39m \x1b[1mNo problem.\x1b[0m\n\nexit=0"),
    ] {
        assert!(colors.contains(part), "{part:?}: {colors}");
    }
    // 1 empty line between the parts, and no plain title: the banner has the version.
    assert!(!text.contains("\n\n\n"), "{text}");
    assert!(!text.contains("loopness 0"), "{text}");

    // A problem with more than 1 line: each line starts below the first one.
    sandbox.project("shop", &["api"]);
    write(
        &sandbox.path("work/shop/.loopness/loopness.toml"),
        "schema = [\n",
    );
    let extra = ["COLORTERM=truecolor"];
    let (text, colors) = run_wide(&sandbox, "work/shop", 300, &extra, &["doctor"]);
    let fail = format!("\n    {RED}✗\x1b[39m ");
    let problem = colors.split_once(&fail).expect(&colors).1;
    let problem: Vec<&str> = problem.split("\n\n").next().unwrap().lines().collect();
    assert!(problem.len() > 1, "{text}");
    for line in &problem[1..] {
        assert!(line.starts_with("      "), "{line:?}: {text}");
    }
    let end = format!("\n\n  {RED}✗\x1b[39m \x1b[1m1 problem.\x1b[0m\n\nexit=1");
    assert!(colors.contains(&end), "{colors}");
}

#[test]
fn sc400_the_bars_have_the_height_of_the_l() {
    let sandbox = Sandbox::complete();

    let (text, colors) = run_wide(&sandbox, "work", 80, &["COLORTERM=truecolor"], &["doctor"]);

    assert!(text.starts_with(&format!("{BANNER}\n")), "{text}");
    let rows: Vec<&str> = colors.lines().skip(1).collect();
    for (row, bar) in rows.iter().zip(["▄▄▄", "███", "███", "███"]) {
        let bars = format!(
            "  {RED}{bar}\x1b[39m      {YELLOW}{bar}\x1b[39m      {GREEN}{bar}\x1b[39m      \x1b[1m"
        );
        assert!(row.starts_with(&bars), "{row:?}");
    }
}

#[test]
fn sc378_plain_text_for_agents_and_scripts() {
    let sandbox = Sandbox::complete();

    let plain = piped(&sandbox, "work", &["doctor"]);

    let start = format!("loopness {}\n\nSystem\n  ok    ", loopness::VERSION);
    assert!(plain.starts_with(&start), "{plain}");
    assert!(plain.ends_with("\n\nNo problem.\n"), "{plain}");
    for sign in ["\x1b", "█", "✓", "•"] {
        assert!(!plain.contains(sign), "{plain}");
    }
    for variable in ["TERM=dumb", "LOOPNESS_AGENT=api"] {
        let (text, colors) = run_wide(&sandbox, "work", 200, &[variable], &["doctor"]);
        assert_eq!(text, colors, "{variable}");
        assert_eq!(text, format!("{plain}exit=0"), "{variable}");
    }
}

#[test]
fn sc379_less_space_or_fewer_colors() {
    let sandbox = Sandbox::complete();
    // loopness reads the size of the terminal with `stty`.
    sandbox.link("stty");
    let small = banner_small("doctor");

    let (text, colors) = run_wide(&sandbox, "work", 76, &[], &["doctor"]);
    assert!(text.starts_with(&small), "{text}");
    // No COLORTERM: the 256 colors.
    for (color, sign) in [
        ("203", "█"),
        ("221", "█"),
        ("77", "█"),
        ("77", "✓"),
        ("221", "•"),
    ] {
        let part = format!("\x1b[38;5;{color}m{sign}\x1b[39m");
        assert!(colors.contains(&part), "{part:?}: {colors}");
    }
    let (text, _) = run_wide(&sandbox, "work", 77, &["COLORTERM=24bit"], &["doctor"]);
    assert!(text.starts_with(&banner("doctor")), "{text}");

    // A terminal that gives no size: the 5 rows, and no line breaks.
    sandbox.fake("stty", "echo 0 0");
    let (text, _) = run_wide(&sandbox, "work", 300, &[], &["doctor"]);
    assert!(text.starts_with(&banner("doctor")), "{text}");
    assert!(
        text.contains(
            "\n    • no project: no .loopness/loopness.toml in this folder or a parent folder\n"
        ),
        "{text}"
    );
    sandbox.link("stty");

    // The banner stays with no color. Bold and grey are not colors.
    let extra = ["NO_COLOR=1", "COLORTERM=truecolor"];
    let (text, colors) = run_wide(&sandbox, "work", 80, &extra, &["doctor"]);
    assert!(text.starts_with(&banner("doctor")), "{text}");
    assert!(!colors.contains("[38;"), "{colors}");
    assert!(colors.contains("\x1b[1mSystem"), "{colors}");
    assert!(text.contains("\n    ✓ git "), "{text}");
}

#[test]
fn sc380_the_output_below_the_banner() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api"]);
    let contains = |colors: &str, parts: &[String]| {
        for part in parts {
            assert!(colors.contains(part), "{part:?}: {colors}");
        }
    };

    // Facts.
    let (text, colors) = run(&sandbox, "work/shop", &["info"]);
    let name = format!("  \x1b[2m{:<17}\x1b[0m shop\n", "project");
    contains(&colors, &[name]);
    assert!(text.contains("\n  AI agent CLI      claude\n"), "{text}");

    // An update with no step tells it, and an update with steps does not.
    sandbox.project("first", &["api"]);
    let same = "  The managed files are up to date.\n";
    let text = piped(&sandbox, "work/first", &["update"]);
    assert!(
        text.contains("\n  add      ") && !text.contains(same),
        "{text}"
    );
    let text = piped(&sandbox, "work/first", &["update"]);
    assert_eq!(text, format!("{same}Update done.\n"));

    // Steps: new, changed and other.
    write(&sandbox.path("work/shop/.loopness/.gitignore"), "mine/\n");
    let (_, colors) = run(&sandbox, "work/shop", &["update", "--on-conflict", "keep"]);
    contains(
        &colors,
        &[
            format!("\n    {GREEN}add      \x1b[39m.loopness/"),
            format!("\n    {YELLOW}changed  \x1b[39m.loopness/.gitignore\n"),
            "\n    \x1b[2mlink     \x1b[0m".to_string(),
            format!("\n\n  {GREEN}✓\x1b[39m \x1b[1mUpdate done.\x1b[0m\n\nexit=0"),
        ],
    );

    // A text with its own lines, and the end with no second empty line.
    let (text, _) = run(&sandbox, "work/shop", &["diff"]);
    assert!(text.contains("\n  -mine/\n"), "{text}");

    // Results and a table.
    std::fs::create_dir_all(sandbox.path("work/shop/web")).unwrap();
    let (_, colors) = run(&sandbox, "work/shop", &["service", "add", "web"]);
    let added =
        format!("\n  {GREEN}✓\x1b[39m service web: web (exec: host)\n  Run `loopness update`");
    contains(&colors, &[added]);
    let (_, colors) = run(&sandbox, "work/shop", &["service", "list"]);
    contains(
        &colors,
        &["\n  web  web  \x1b[2mexec: host\x1b[0m\n".to_string()],
    );

    // An error, and its exit code. In a file, it is plain text.
    let (text, colors) = run(&sandbox, "work/shop", &["where", "nobody"]);
    contains(&colors, &[format!("\n  {RED}✗\x1b[39m no agent `nobody`.")]);
    assert!(!text.contains("loopness: "), "{text}");
    assert!(text.ends_with("\n\nexit=2"), "{text}");
    let (text, _) = run(&sandbox, "work/shop", &["where", "nobody", "2>error.txt"]);
    assert!(!text.contains("no agent"), "{text}");
    let error = read(&sandbox.path("work/shop/error.txt"));
    assert!(error.starts_with("loopness: no agent `nobody`."), "{error}");

    // A long line goes on below its text, or below its last column. A word stays in 1 piece.
    sandbox.link("stty");
    let narrow = |args: &[&str]| run_wide(&sandbox, "work/shop", 60, &[], args).0;
    let text = narrow(&["service", "remove", "web"]);
    let removed =
        "\n  ✓ service web: removed from .loopness/loopness.toml. Its\n    folder stays.\n\nexit=0";
    assert!(text.contains(removed), "{text}");
    let text = narrow(&["--help"]);
    let doctor = "\n    doctor       Check the system, the tools, the AI agent\n                 CLIs and the project. It changes nothing\n";
    assert!(text.contains(doctor), "{text}");
    let text = narrow(&["where", "nobody"]);
    let error = "\n  ✗ no agent `nobody`. The agents: architect, codereview,\n    api\n\nexit=2";
    assert!(text.contains(error), "{text}");

    // The rows of a text: an empty line stays empty, and a row can fill the terminal.
    assert_eq!(output::rows("", 20), [""]);
    assert_eq!(output::rows("a\n\nb\n", 20), ["  a", "", "  b"]);
    assert_eq!(output::rows("aaaa bbbb cc", 11), ["  aaaa bbbb", "  cc"]);
    assert_eq!(output::rows("aaaa bbbb cc", 10), ["  aaaa", "  bbbb cc"]);
    // Below the text after a mark, and below the last column when it starts in the left half.
    assert_eq!(
        output::rows("  ✓ aaaa bbbb", 12),
        ["    ✓ aaaa", "      bbbb"]
    );
    assert_eq!(
        output::rows("aa  bbbb cccc", 12),
        ["  aa  bbbb", "      cccc"]
    );
    assert_eq!(output::rows("aa  bbbb cccc", 11), ["  aa  bbbb", "  cccc"]);
    // A word that is longer than the terminal stays in 1 piece. A color has no width.
    assert_eq!(output::rows("aaaaaaaaaaaa", 8), ["  aaaaaaaaaaaa"]);
    assert_eq!(
        output::rows("aaaa bbbb  cccccccccccc", 11),
        ["  aaaa bbbb", "   cccccccccccc"]
    );
    assert_eq!(
        output::rows("\x1b[1maaaa\x1b[0m bbbb cc", 11),
        ["  \x1b[1maaaa\x1b[0m bbbb", "  cc"]
    );

    // The task list has the width of the terminal, and an empty line before each part.
    for (title, status) in [("One", "planned"), ("Two", "done")] {
        let args = ["board", "add", "api", title, "-s", status];
        agent(&sandbox, &args);
    }
    let plain = agent(&sandbox, &["board", "list"]);
    assert!(plain.contains("\n\n"), "{plain}");
    assert_eq!(plain.lines().next().unwrap().chars().count(), 99, "{plain}");
    let text = run_program(&sandbox, 60, &["board", "list"]).0;
    let list = text.strip_prefix(&banner_small("board list")).expect(&text);
    assert_eq!(list.lines().next().unwrap().chars().count(), 59, "{text}");
    assert_eq!(
        list.matches("\n\n").count(),
        plain.matches("\n\n").count() + 1,
        "{text}"
    );
    let (text, _) = run_program(&sandbox, 100, &["board", "show"]);
    assert!(
        text.ends_with(&format!("v{}\n\nexit=0", loopness::VERSION)),
        "{text}"
    );
}

#[test]
fn sc381_the_output_that_is_data() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api"]);

    let commands: [&[&str]; 2] = [
        &["board", "list", "--json"],
        &["exec", "--agent", "api", "--print", "true"],
    ];
    for args in commands {
        let plain = agent(&sandbox, args);
        assert!(!plain.is_empty(), "{args:?}");
        let (text, colors) = run_program(&sandbox, 400, args);
        assert_eq!(text, format!("{plain}exit=0"), "{args:?}");
        assert_eq!(colors, text, "{args:?}");
    }
    // The same command with no `--json` has the banner.
    let (text, _) = run_program(&sandbox, 100, &["board", "list"]);
    assert!(text.starts_with(&banner("board list")), "{text}");
    // `capture` and the events of a sync: here, only their error.
    let data: [&[&str]; 2] = [&["capture", "api"], &["work", "sync", "x", "--events"]];
    for args in data {
        let (text, _) = run_program(&sandbox, 100, args);
        assert!(!text.contains("█"), "{args:?}: {text}");
    }
}

#[test]
fn sc382_the_help_and_the_version() {
    let sandbox = Sandbox::complete();

    let (text, _) = run(&sandbox, "work", &["--version"]);
    assert_eq!(
        text,
        format!(
            "{}  loopness {}\n\nexit=0",
            banner("version"),
            loopness::VERSION
        )
    );
    for (args, usage) in [
        (vec!["--help"], "\n  Usage: loopness"),
        (vec!["service", "--help"], "\n  Usage: loopness service"),
    ] {
        let (text, colors) = run(&sandbox, "work", &args);
        assert!(text.starts_with(&banner("help")), "{text}");
        assert!(text.contains(usage), "{text}");
        assert!(text.ends_with("\n\nexit=0"), "{text}");
        assert!(colors.contains("\x1b[1;4mUsage:"), "{colors}");
    }
    // The terminal of an agent: plain text with no color, as each other output there.
    let extra = ["COLORTERM=truecolor", "LOOPNESS_AGENT=api"];
    let (text, colors) = run_wide(&sandbox, "work", 100, &extra, &["--help"]);
    assert!(text.contains("\nUsage: loopness"), "{text}");
    assert!(!colors.contains('\x1b'), "{colors}");
    // An error of the arguments: the banner, the text of clap, and its exit code.
    let (text, colors) = run(&sandbox, "work", &["nothing"]);
    let error = "  error: unrecognized subcommand 'nothing'\n\n  Usage: loopness";
    let start = format!("{}{error}", banner("help"));
    assert!(text.starts_with(&start), "{text}");
    assert!(text.ends_with("\n\nexit=2"), "{text}");
    assert!(colors.contains("error:\x1b["), "{colors}");
    let (text, _) = run(&sandbox, "work", &["service"]);
    assert!(text.starts_with(&banner("help")), "{text}");
    assert!(text.ends_with("\n\nexit=2"), "{text}");
    // With no color, and with the error output in a file.
    let (_, colors) = run_wide(&sandbox, "work", 100, &["NO_COLOR=1"], &["nothing"]);
    assert!(colors.contains(error), "{colors}");
    run(&sandbox, "work", &["nothing", "2>error.txt"]);
    let text = read(&sandbox.path("work/error.txt"));
    assert!(text.starts_with("error: unrecognized"), "{text}");
    assert!(!text.contains('\x1b'), "{text}");
}

#[test]
fn sc383_the_start_of_a_session() {
    let sandbox = Sandbox::complete();

    // No project: the error has the banner.
    let (text, _) = run(&sandbox, "work", &[]);
    let error = format!("{}  ✗ no project: ", banner("session"));
    assert!(text.starts_with(&error), "{text}");

    sandbox.project("shop", &["api"]);
    write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
    let server = TmuxServer::new();
    let env = [
        format!("LOOPNESS_TMUX_SOCKET={}", server.name),
        "LOOPNESS_TMUX_CONFIG=/dev/null".to_string(),
        "LOOPNESS_VERSION_CHECK=0".to_string(),
        "COLORTERM=truecolor".to_string(),
    ];
    let start = |folder: &str, args: &[&str]| {
        let terminal = TmuxServer::new();
        let pane = sandbox.terminal_with(&terminal, folder, &env, args);
        (terminal, pane)
    };

    // More projects than rows: each move draws the question again in the same place.
    sandbox.link("stty");
    let list = sandbox.path("home/.config/loopness/projects.toml");
    let projects = read(&list);
    let mut many = projects.clone();
    for number in 10..50 {
        many.push_str(&format!(
            "\n[[projects]]\nname = \"p{number}\"\nroot = \"/p{number}\"\n"
        ));
    }
    write(&list, &many);
    let (terminal, pane) = start("work", &["--no-attach"]);
    wait_for(&terminal.tmux, &pane, "❯  1. shop  ");
    for number in 10..13 {
        terminal.raw(&["send-keys", "-t", &pane.0, "Down"]);
        let row = format!("❯ {:>2}. p{number}   /p{number}", number - 8);
        wait_for(&terminal.tmux, &pane, &row);
    }
    let text = rows(&terminal, &pane, false);
    assert_eq!(text.matches("  Which project?\n").count(), 1, "{text}");
    // The line above the question and the line above the keys: no row went up at a move.
    assert_eq!(text.matches(&"─".repeat(80)).count(), 2, "{text}");
    terminal.raw(&["send-keys", "-t", &pane.0, "C-c"]);
    wait_for(&terminal.tmux, &pane, "exit=2");
    write(&list, &projects);

    // The question for the project has the banner, 1 time.
    let (terminal, pane) = start("work", &["--no-attach"]);
    wait_for(&terminal.tmux, &pane, "❯ 1. shop  ");
    terminal.tmux.send_enter(&pane).unwrap();
    wait_for(&terminal.tmux, &pane, "exit=0");
    let text = rows(&terminal, &pane, false);
    assert!(text.starts_with(&banner("session")), "{text}");
    assert_eq!(text.matches(BANNER).count(), 1, "{text}");
    assert!(text.contains("\n  ✓ The session shop runs."), "{text}");

    // An attach has no banner, also after its end.
    let (terminal, pane) = start("work/shop", &[]);
    wait_for(&terminal.tmux, &pane, "agent=architect");
    server.raw(&["detach-client", "-s", "=shop"]);
    wait_for(&terminal.tmux, &pane, "exit=0");
    let text = rows(&terminal, &pane, false);
    assert!(!text.contains("███"), "{text}");

    // The text of a pane is data: the same text as with a pipe (SC381).
    let session = |args: &[&str]| {
        let output = sandbox.session_as(&server, "work/shop", "architect", args);
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    let plain = session(&["capture", "architect"]);
    assert!(plain.contains("agent=architect"), "{plain}");
    let mut program = env.to_vec();
    program.push(format!("{}={}", PROGRAM.0, PROGRAM.1));
    let terminal = TmuxServer::new();
    let capture = ["capture", "architect"];
    let pane = sandbox.terminal_with(&terminal, "work/shop", &program, &capture);
    wait_for(&terminal.tmux, &pane, "exit=0");
    let text = rows(&terminal, &pane, false);
    assert!(text.contains("agent=architect"), "{text}");
    assert!(!text.contains("█"), "{text}");

    let (terminal, pane) = start("work/shop", &["--stop"]);
    wait_for(&terminal.tmux, &pane, "exit=0");
    let text = rows(&terminal, &pane, false);
    let stopped = format!(
        "{}  ✓ The session shop stopped. `loopness` restores it, and `loopness --new`\n    starts a new session.\n",
        banner("session")
    );
    assert!(text.starts_with(&stopped), "{text}");
}

#[test]
fn sc394_the_bar_of_a_question_with_yes_or_no() {
    // The text at the left, and an empty row above and below it. A long text takes more rows.
    let wide = |text: &str| format!("{text:<30}");
    assert_eq!(
        output::bar("Go on?", "yes", 30),
        [wide(""), wide("  Go on?   yes"), wide("")]
    );
    let long = output::bar("Bring the 2 worktrees forward now?", "no", 30);
    assert_eq!(long.len(), 4, "{long:?}");
    assert!(long.iter().all(|row| row.chars().count() == 30), "{long:?}");

    // In a terminal: an empty line, then 3 rows of the color over the full width.
    let sandbox = Sandbox::complete();
    sandbox.link("stty");
    sandbox.project("shop", &["api"]);
    let bar = |variables: &[&str], key: &str| {
        let server = TmuxServer::new();
        let extra: Vec<String> = variables.iter().map(|text| text.to_string()).collect();
        let pane = sandbox.terminal_with(&server, "work/shop", &extra, &["init"]);
        // Enter takes each default: 1 time for each question, so no Enter answers the bar.
        for text in [
            "The name of the project in your list",
            "How does a change go to a release?",
            "The branch that has the released code.",
            "Who commits and merges after SHIP?",
            "Which folders are services of this project?",
            "Give the path of each other folder",
            "init makes a folder with a git repository",
            "The model of each agent.",
            "More effort: the agents think longer",
            "How do the agents write?",
            "❯ 1. Submit the answers",
        ] {
            wait_for(&server.tmux, &pane, text);
            server.raw(&["send-keys", "-t", &pane.0, "Enter"]);
        }
        wait_for(&server.tmux, &pane, "Apply this plan?");
        let question = server.raw(&["capture-pane", "-p", "-e", "-N", "-t", &pane.0]);
        server.raw(&["send-keys", "-t", &pane.0, key]);
        wait_for(&server.tmux, &pane, "exit=0");
        let answered = server.raw(&["capture-pane", "-p", "-e", "-N", "-S", "-", "-t", &pane.0]);
        (question, answered, rows(&server, &pane, false))
    };
    let empty = " ".repeat(80);
    for (variables, color) in [
        (
            &["COLORTERM=truecolor"][..],
            "\x1b[38;2;255;255;255m\x1b[48;2;38;56;84m",
        ),
        (&[][..], "\x1b[38;5;231m\x1b[48;5;24m"),
        (&["NO_COLOR=1"][..], ""),
    ] {
        let (question, answered, text) = bar(variables, "n");
        // `raw` gives no empty cells at the end of the screen: the last row of the question.
        let start = format!("\x1b[1m{color}{empty}\n  Apply this plan?   ");
        assert!(
            question.ends_with(&format!("{start}Enter yes   n no")),
            "{question:?}"
        );
        let row = format!("{:<80}", "  Apply this plan?   no");
        let expected = format!("\x1b[1m{color}{empty}\n{row}\n{empty}");
        assert!(answered.contains(&expected), "{answered:?}");
        assert!(text.contains("\n\n\n  Apply this plan?   no\n"), "{text}");
        assert!(text.contains("\n  • No change.\n"), "{text}");
    }
    let (_, _, text) = bar(&[], "C-c");
    assert!(text.contains("\n  Apply this plan?   no\n"), "{text}");
    let (_, _, text) = bar(&[], "Y");
    assert!(text.contains("\n  Apply this plan?   yes\n"), "{text}");
}

/// Run `loopness ARGS` as the agent `agent` with an output that is closed. The result is the exit
/// code and the standard error.
fn closed(sandbox: &Sandbox, server: &TmuxServer, agent: &str, args: &[&str]) -> (i32, String) {
    let output = output_with_streams(
        in_shop(sandbox, server, agent, args)
            .stdout(closed_pipe())
            .stderr(Stdio::piped()),
    );
    let error = String::from_utf8_lossy(&output.stderr).into_owned();
    (output.status.code().unwrap_or(-1), error)
}

/// The command `loopness ARGS` of the agent `agent` in the project `shop`.
fn in_shop(sandbox: &Sandbox, server: &TmuxServer, agent: &str, args: &[&str]) -> Command {
    let mut command = sandbox.command(env!("CARGO_BIN_EXE_loopness"));
    command
        .current_dir(sandbox.path("work/shop"))
        .env("LOOPNESS_AGENT", agent)
        .env("LOOPNESS_TMUX_SOCKET", &server.name)
        .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
        .args(args)
        .stdin(Stdio::null());
    command
}

#[test]
fn sc578_a_closed_output() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api"]);
    write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
    let server = TmuxServer::new();
    let closed = |args: &[&str]| closed(&sandbox, &server, "architect", args);
    let good = (0, String::new());
    for number in 1..20 {
        agent(
            &sandbox,
            &["board", "add", "api", &format!("Task {number}")],
        );
    }

    assert_eq!(closed(&["board", "add", "api", "A task"]), good);

    let list = agent(&sandbox, &["board", "list"]);
    assert!(list.contains("A task"), "{list}");
    // The output closes after the first line.
    let mut child = process::start(
        in_shop(&sandbox, &server, "architect", &["board", "list"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )
    .unwrap();
    let mut first = String::new();
    let mut reader = BufReader::with_capacity(16, child.stdout.take().unwrap());
    reader.read_line(&mut first).unwrap();
    assert_eq!(Some(first.trim_end()), list.lines().next());
    drop(reader);
    let output = child.wait_with_output().unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    assert_eq!(output.status.code(), Some(0));
    for args in [
        &["board", "list"][..],
        &["board", "list", "--json"],
        &["review", "numbers", "--json"],
        &["exec", "--agent", "api", "--print", "true"],
        &["--help"],
        &["board", "--help"],
        &["--version"],
        &["info"],
    ] {
        assert_eq!(closed(args), good, "{args:?}");
    }
    // Its exit code tells the problems of the sandbox.
    let code = process::output(&mut in_shop(&sandbox, &server, "", &["doctor"])).unwrap();
    let code = code.status.code().unwrap();
    assert_eq!(closed(&["doctor"]), (code, String::new()));
    // A command that fails.
    let (code, error) = closed(&["board", "rm", "B99"]);
    assert_eq!(code, 2);
    assert!(
        error.starts_with("loopness: ") && error.contains("B99"),
        "{error}"
    );
    let (code, error) = closed(&["nothing"]);
    assert_eq!(code, 2);
    assert!(error.contains("unrecognized subcommand"), "{error}");

    // A command that prints between 2 steps does each step.
    let start = process::output(&mut in_shop(&sandbox, &server, "", &["--no-attach"]));
    assert!(start.unwrap().status.success());
    assert_eq!(closed(&["pane", "open", "api"]), good);
    assert_eq!(closed(&["reviewer", "open", "api"]), good);
    let panes = server
        .tmux
        .panes("shop", &["@loopness-agent", "@loopness-box"]);
    let mut boxes: Vec<String> = panes
        .unwrap()
        .into_iter()
        .filter(|pane| pane.options[0] == "codereview-api")
        .map(|pane| pane.options[1].clone())
        .collect();
    boxes.sort();
    assert_eq!(boxes, ["", "1"]);
    assert_eq!(closed(&["capture", "architect"]), good);

    // The error output is closed too.
    for (args, code) in [
        (&["board", "list"][..], 0),
        (&["board", "rm", "B99"], 2),
        (&["nothing"], 2),
    ] {
        let writer = closed_pipe();
        let mut command = in_shop(&sandbox, &server, "architect", args);
        let status =
            process::status(command.stdout(writer.try_clone().unwrap()).stderr(writer)).unwrap();
        assert_eq!(status.code(), Some(code), "{args:?}");
    }

    // A terminal that went away. The shell looks for the end of the terminal itself.
    let (error, code) = (sandbox.path("error"), sandbox.path("code"));
    let script = format!(
        "trap '' HUP; while (echo x) 2>/dev/null; do /bin/sleep 0.05; done; \
         {} board list 2> '{}'; echo $? > '{}'; exit 0",
        env!("CARGO_BIN_EXE_loopness"),
        error.display(),
        code.display()
    );
    let terminals = TmuxServer::new();
    terminals.raw(&["new-session", "-d", "-s", "keep", "sleep 600"]);
    let variables = ["LOOPNESS_AGENT=architect".to_string()];
    let pane = sandbox.terminal_script(&terminals, "work/shop", &variables, &script);
    wait_for(&terminals.tmux, &pane, "x");
    terminals.raw(&["kill-pane", "-t", &pane.0]);
    let begin = Instant::now();
    while std::fs::read_to_string(&code)
        .unwrap_or_default()
        .is_empty()
    {
        assert!(begin.elapsed() < WAIT, "no end of the command");
        sleep(Duration::from_millis(20));
    }
    assert_eq!(read(&error), "");
    assert_eq!(read(&code), "0\n");
}

#[test]
fn sc578_a_write_error_that_is_not_a_closed_output() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api"]);
    let server = TmuxServer::new();
    // A socket with no peer gives an error for each write, as a full disk does.
    let broken = |args: &[&str]| {
        let socket = OwnedFd::from(UnixDatagram::unbound().unwrap());
        let output = output_with_streams(
            in_shop(&sandbox, &server, "architect", args)
                .stdout(socket)
                .stderr(Stdio::piped()),
        );
        let error = String::from_utf8_lossy(&output.stderr).into_owned();
        (output.status.code().unwrap(), error)
    };

    let (code, error) = broken(&["board", "add", "api", "A task"]);

    assert_eq!(code, 2, "{error}");
    assert!(
        error.starts_with("loopness: cannot write the output: "),
        "{error}"
    );
    assert_eq!(error.lines().count(), 1, "{error}");
    // The command did its work.
    let list = agent(&sandbox, &["board", "list"]);
    assert!(list.contains("A task"), "{list}");
    // 1 text for an output with many lines, and for the help.
    for args in [&["info"][..], &["--help"]] {
        let (code, error) = broken(args);
        assert_eq!(code, 2, "{error}");
        assert_eq!(error.lines().count(), 1, "{error}");
    }
    // The exit code of the work stays: `doctor` gives 1 when tmux is not there.
    sandbox.remove("tmux");
    let work = process::output(&mut in_shop(&sandbox, &server, "", &["doctor"])).unwrap();
    assert_eq!(work.status.code(), Some(1));
    let output = output_with_streams(
        in_shop(&sandbox, &server, "", &["doctor"])
            .stdout(OwnedFd::from(UnixDatagram::unbound().unwrap()))
            .stderr(Stdio::piped()),
    );
    assert_eq!(output.status.code(), Some(1));
}
