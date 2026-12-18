//! The scenarios of `docs/scenarios/output.md`.
#![cfg(unix)]

mod common;

use common::{Sandbox, TmuxServer, read, wait_for, write};
use loopness::mux::{Mux, PaneId};
use loopness::output;

/// The word of the banner (`src/output.rs`).
const WORD: [&str; 5] = [
    "▄▖",
    "█▌   ▗▄▄▄▖ ▗▄▄▄▖ ▄▄▄▄▖ ▄▄▄▄▖ ▗▄▄▄▖ ▗▄▄▄▄ ▗▄▄▄▄",
    "█▌   █▌ ▐█ █▌ ▐█ █▌ ▐█ █▌ ▐█ █▙▄▟█ ▜▙▄▄▖ ▜▙▄▄▖",
    "█▙▄▄ ▜▙▄▟▛ ▜▙▄▟▛ █▙▄▟▛ █▌ ▐█ ▜▙▄▄▄ ▄▄▄▟▛ ▄▄▄▟▛",
    "                 █▌",
];
const RED: &str = "\x1b[38;2;237;106;94m";
const YELLOW: &str = "\x1b[38;2;244;191;79m";
const GREEN: &str = "\x1b[38;2;97;197;84m";

/// The banner with 5 rows and the name `name` of the command, as tmux gives its text.
fn banner(name: &str) -> String {
    let rows: Vec<String> = WORD
        .iter()
        .map(|row| format!("  █████  █████  █████  {row}\n"))
        .collect();
    format!("\n{}\n  {} · {name}\n\n", rows.concat(), loopness::VERSION)
}

/// The banner of a terminal with less than 71 columns.
fn banner_small(name: &str) -> String {
    format!("\n  █ █ █ Loopness\n\n  {} · {name}\n\n", loopness::VERSION)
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

/// The output of `loopness ARGS` with a pipe.
fn piped(sandbox: &Sandbox, folder: &str, args: &[&str]) -> String {
    String::from_utf8_lossy(&sandbox.loopness(folder, args).stdout).into_owned()
}

#[test]
fn sc377_the_banner() {
    let sandbox = Sandbox::complete();

    let (text, colors) = run_wide(&sandbox, "work", 80, &["COLORTERM=truecolor"], &["doctor"]);

    assert!(text.starts_with(&banner("doctor")), "{text}");
    let bars =
        format!("  {RED}█████\x1b[39m  {YELLOW}█████\x1b[39m  {GREEN}█████\x1b[39m  \x1b[1m");
    assert_eq!(colors.matches(&bars).count(), 5, "{colors}");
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

    let (text, colors) = run_wide(&sandbox, "work", 70, &[], &["doctor"]);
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
    let (text, _) = run_wide(&sandbox, "work", 71, &["COLORTERM=24bit"], &["doctor"]);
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
        assert!(sandbox.loopness("work/shop", &args).status.success());
    }
    let plain = piped(&sandbox, "work/shop", &["board", "list"]);
    assert!(plain.contains("\n\n"), "{plain}");
    assert_eq!(plain.lines().next().unwrap().chars().count(), 99, "{plain}");
    let text = narrow(&["board", "list"]);
    let list = text.strip_prefix(&banner_small("board list")).expect(&text);
    assert_eq!(list.lines().next().unwrap().chars().count(), 59, "{text}");
    assert_eq!(
        list.matches("\n\n").count(),
        plain.matches("\n\n").count() + 1,
        "{text}"
    );
    let (text, _) = run(&sandbox, "work/shop", &["board", "show"]);
    assert!(
        text.ends_with(&format!("v{}\n\nexit=0", loopness::VERSION)),
        "{text}"
    );

    // A question.
    let server = TmuxServer::new();
    let pane = sandbox.terminal(&server, "work", &["init"]);
    wait_for(&server.tmux, &pane, "Project name? [");
    let colors = rows(&server, &pane, true);
    contains(
        &colors,
        &["\n    \x1b[1m?\x1b[0m Project name? [".to_string()],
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
        let plain = piped(&sandbox, "work/shop", args);
        assert!(!plain.is_empty(), "{args:?}");
        let (text, colors) = run_wide(&sandbox, "work/shop", 400, &[], args);
        assert_eq!(text, format!("{plain}exit=0"), "{args:?}");
        assert_eq!(colors, text, "{args:?}");
    }
    // The same command with no `--json` is for a person.
    let (text, _) = run(&sandbox, "work/shop", &["board", "list"]);
    assert!(text.starts_with(&banner("board list")), "{text}");
    // `capture` and the events of a sync: here, only their error.
    let data: [&[&str]; 2] = [&["capture", "api"], &["work", "sync", "x", "--events"]];
    for args in data {
        let (text, _) = run(&sandbox, "work/shop", args);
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
        (vec!["board", "--help"], "\n  Usage: loopness board"),
    ] {
        let (text, colors) = run(&sandbox, "work", &args);
        assert!(text.starts_with(&banner("help")), "{text}");
        assert!(text.contains(usage), "{text}");
        assert!(text.ends_with("\n\nexit=0"), "{text}");
        assert!(colors.contains("\x1b[1;4mUsage:"), "{colors}");
    }
    // An error of the arguments: the banner, the text of clap, and its exit code.
    let (text, colors) = run(&sandbox, "work", &["nothing"]);
    let error = "  error: unrecognized subcommand 'nothing'\n\n  Usage: loopness";
    let start = format!("{}{error}", banner("help"));
    assert!(text.starts_with(&start), "{text}");
    assert!(text.ends_with("\n\nexit=2"), "{text}");
    assert!(colors.contains("error:\x1b["), "{colors}");
    let (text, _) = run(&sandbox, "work", &["board"]);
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

    // The question for the project has the banner, 1 time.
    let (terminal, pane) = start("work", &["--no-attach"]);
    wait_for(&terminal.tmux, &pane, "Which project? [1]:");
    terminal.tmux.send_enter(&pane).unwrap();
    wait_for(&terminal.tmux, &pane, "exit=0");
    let text = rows(&terminal, &pane, false);
    assert!(text.starts_with(&banner("session")), "{text}");
    assert_eq!(text.matches(WORD[2]).count(), 1, "{text}");
    assert!(text.contains("\n  ✓ The session shop runs."), "{text}");

    // An attach has no banner, also after its end.
    let (terminal, pane) = start("work/shop", &[]);
    wait_for(&terminal.tmux, &pane, "agent=architect");
    server.raw(&["detach-client", "-s", "=shop"]);
    wait_for(&terminal.tmux, &pane, "exit=0");
    let text = rows(&terminal, &pane, false);
    assert!(!text.contains("█████"), "{text}");

    // The text of a pane is data: the same text as with a pipe (SC381).
    let session = |args: &[&str]| {
        let output = sandbox.session(&server, "work/shop", args);
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    let plain = session(&["capture", "architect"]);
    assert!(plain.contains("agent=architect"), "{plain}");
    let (terminal, pane) = start("work/shop", &["capture", "architect"]);
    wait_for(&terminal.tmux, &pane, "exit=0");
    let text = rows(&terminal, &pane, false);
    assert!(text.contains("agent=architect"), "{text}");
    assert!(!text.contains("█"), "{text}");

    let (terminal, pane) = start("work/shop", &["--stop"]);
    wait_for(&terminal.tmux, &pane, "exit=0");
    let text = rows(&terminal, &pane, false);
    let stopped = format!("{}  ✓ The session shop stopped.\n", banner("session"));
    assert!(text.starts_with(&stopped), "{text}");
}
