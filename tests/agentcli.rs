//! The scenarios of `docs/scenarios/agentcli.md`.

mod common;

use loopness::agentcli::hook::action;
use loopness::agentcli::label::{model_label, pane_label};
use loopness::agentcli::screen::{
    InputState, asks_for_trust, busy, input_state, input_state_escaped, plain,
};
use loopness::agentcli::start::{StartCommand, resume_command, start_command};
use loopness::catalog::{self, Action, Clis};
use loopness::config::{self, Runtime};
use serde_json::Value;
use std::fs;
use std::path::Path;

fn clis() -> Clis {
    catalog::clis_with(None).unwrap()
}

/// The folder of the task bundles of the project `/work/shop`.
const TASKS: &str = "/work/shop/.loopness/the-architect/tasks";

/// The start command of the agent `api` in `/work/shop/api` with the CLI `key` and its defaults.
fn start(key: &str) -> StartCommand {
    start_of(key, "api", None)
}

/// The start command of `start` for the agent `agent` and the home folder `home`.
fn start_of(key: &str, agent: &str, home: Option<&Path>) -> StartCommand {
    let clis = clis();
    let cli = clis.get(key).unwrap();
    let runtime = Runtime {
        cli: key.to_string(),
        model: cli.default_model.clone(),
        effort: cli.default_effort.clone(),
        sources: Default::default(),
    };
    start_command(
        cli,
        &runtime,
        Path::new("/work/shop/api"),
        Path::new(TASKS),
        agent,
        None,
        home,
    )
}

/// The start command of `start` that resumes the CLI session `S1`, or None.
fn resume(key: &str, home: Option<&Path>, folder: &Path) -> Option<StartCommand> {
    resume_of(key, "api", home, folder)
}

/// The start command of `resume` for the agent `agent`.
fn resume_of(key: &str, agent: &str, home: Option<&Path>, folder: &Path) -> Option<StartCommand> {
    let clis = clis();
    let cli = clis.get(key).unwrap();
    let runtime = Runtime {
        cli: key.to_string(),
        model: cli.default_model.clone(),
        effort: cli.default_effort.clone(),
        sources: Default::default(),
    };
    resume_command(cli, &runtime, folder, Path::new(TASKS), agent, "S1", home)
}

/// The resume arguments of each CLI of the catalog (`docs/scenarios/workspace.md`, SC467).
#[test]
fn sc467_the_resume_arguments_of_each_cli() {
    let resume = |key: &str| resume(key, None, Path::new("/work/shop/api"));
    // The resume arguments come last, after the arguments of a new start.
    for (key, flag) in [
        ("claude", "--resume"),
        ("grok", "--resume"),
        ("antigravity", "--conversation"),
    ] {
        let command = resume(key).unwrap();
        let mut wanted = start(key).args;
        wanted.extend([flag.to_string(), "S1".to_string()]);
        assert_eq!(command.args, wanted, "{key}");
        assert_eq!(command.env, start(key).env);
    }
    // Codex: `resume S1` first, and a writable root in place of `--add-dir`.
    let codex = resume("codex").unwrap();
    assert_eq!(codex.args[..4], ["resume", "S1", "-m", "gpt-6-luna"]);
    assert!(!codex.args.contains(&"--add-dir".to_string()));
    assert!(codex.args.contains(&format!(
        "sandbox_workspace_write.writable_roots=[\"{TASKS}\"]"
    )));
    assert_eq!(
        codex.args.last().map(String::as_str),
        Some("--no-alt-screen")
    );
    // Mistral Vibe: no model and no effort on a resume.
    assert_eq!(resume("vibe").unwrap().args, ["--trust", "--resume", "S1"]);
    // A CLI with a session key and no resume arguments cannot resume.
    let mut clis = clis();
    let cli = clis
        .clis
        .iter_mut()
        .find(|cli| cli.key == "claude")
        .unwrap();
    cli.resume.as_mut().unwrap().args.clear();
    let runtime = Runtime {
        cli: "claude".to_string(),
        model: cli.default_model.clone(),
        effort: cli.default_effort.clone(),
        sources: Default::default(),
    };
    assert!(
        resume_command(
            cli,
            &runtime,
            Path::new("/w"),
            Path::new(TASKS),
            "api",
            "S1",
            None
        )
        .is_none()
    );
}

/// The writable roots in the resume command of Codex.
#[cfg(unix)]
fn roots(home: Option<&Path>, folder: &Path) -> toml::Value {
    let args = resume("codex", home, folder).unwrap().args;
    let list = args
        .iter()
        .find_map(|arg| arg.strip_prefix("sandbox_workspace_write.writable_roots="))
        .expect("the list of the writable roots");
    let table: toml::Table = format!("roots = {list}").parse().unwrap();
    table["roots"].clone()
}

/// Only for Unix: the roots go to a CLI session in tmux, and `/data/a` is no absolute path on Windows.
#[cfg(unix)]
#[test]
fn sc492_the_writable_roots_of_the_person() {
    let dir = tempfile::TempDir::new().unwrap();
    let (home, folder) = (dir.path().join("home"), dir.path().join("api"));
    let user = home.join(".codex/config.toml");
    let own = folder.join(".codex/config.toml");
    let wanted = |roots: &[&str]| {
        let all = roots.iter().chain([&TASKS]);
        toml::Value::Array(all.map(|root| toml::Value::from(*root)).collect())
    };
    let roots = || roots(Some(&home), &folder);

    // No config file, and no home folder.
    assert_eq!(roots(), wanted(&[]));
    assert_eq!(self::roots(None, &folder), wanted(&[]));
    // An absolute path, a path in the home folder, and a relative path.
    write(
        &user,
        "[sandbox_workspace_write]\nwritable_roots = [\"/data/a \\\"b\\\"\", \"~/cache\", \"logs\"]\n",
    );
    let logs = home.join(".codex/logs").display().to_string();
    assert_eq!(roots(), wanted(&["/data/a \"b\"", "~/cache", &logs]));
    // The agent folder wins. A file with no list, or a file that is not valid, does not.
    write(&own, "model = \"m\"\n");
    assert_eq!(roots(), wanted(&["/data/a \"b\"", "~/cache", &logs]));
    write(
        &own,
        "[sandbox_workspace_write]\nwritable_roots = [\"/own\"]\n",
    );
    assert_eq!(roots(), wanted(&["/own"]));
    write(&own, "not toml");
    write(&user, "not toml");
    assert_eq!(roots(), wanted(&[]));
}

/// The JSON of the argument after `--settings`.
fn settings(command: &StartCommand) -> Value {
    let at = command
        .args
        .iter()
        .position(|arg| arg == "--settings")
        .expect("a --settings argument");
    serde_json::from_str(&command.args[at + 1]).expect("the settings are JSON")
}

#[test]
fn sc79_the_start_command() {
    let claude = start("claude");
    assert_eq!(claude.program, "claude");
    assert_eq!(
        claude.args[..5],
        [
            "--model",
            "claude-opus-5-6",
            "--effort",
            "high",
            "--settings"
        ]
    );
    let json = settings(&claude);
    assert_eq!(json["statusLine"]["command"], "loopness statusline claude");
    assert_eq!(
        json["hooks"]["UserPromptSubmit"][0]["hooks"][0]["command"],
        "loopness hook claude"
    );
    assert_eq!(
        json["hooks"]["Notification"][0]["hooks"][0]["command"],
        "loopness hook claude"
    );

    let codex = start("codex");
    assert_eq!(codex.program, "codex");
    assert_eq!(
        codex.args[..8],
        [
            "-m",
            "gpt-6-luna",
            "-c",
            "model_reasoning_effort=\"medium\"",
            "-c",
            "projects={\"/work/shop/api\"={trust_level=\"trusted\"}}",
            "-c",
            "features.hooks=true",
        ]
    );
    assert_eq!(codex.args[8], "-c");
    let hooks: toml::Table = codex.args[9].parse().expect("the hooks are TOML");
    assert_eq!(
        hooks["hooks"]["PermissionRequest"][0]["hooks"][0]["command"].as_str(),
        Some("loopness hook codex")
    );
    assert_eq!(
        codex.args[10..],
        [
            "-c",
            "check_for_update_on_startup=false",
            "--add-dir",
            TASKS,
            "--no-alt-screen"
        ]
    );

    let grok = start("grok");
    assert_eq!(grok.program, "grok");
    let trust = ["-m", "grok-4.7", "--effort", "high", "--trust"];
    assert_eq!(grok.args[..5], trust);
    assert_eq!(grok.args[5..7], ["--allow", "Bash(loopness info *)"]);
    // 2 arguments for each rule (SC623), then the arguments of each start.
    assert_eq!(grok.args.len(), 5 + 2 * rules("grok", &grok).len() + 1);
    assert_eq!(grok.args.last().unwrap(), "--no-alt-screen");
    let vibe = start("vibe");
    assert_eq!(
        (vibe.program.as_str(), &vibe.args[..]),
        (
            "vibe",
            &[
                "--model",
                "mistral-large-4-0",
                "--thinking",
                "high",
                "--trust"
            ]
            .map(String::from)[..]
        )
    );
    let agy = start("antigravity");
    assert_eq!(agy.program, "agy");
    assert_eq!(
        agy.args[..5],
        [
            "--model",
            "gemini-4-hydrogen",
            "--effort",
            "high",
            "--settings"
        ]
    );
    assert_eq!(
        settings(&agy)["statusLine"]["command"],
        "loopness statusline antigravity"
    );

    for key in ["claude", "codex", "grok", "vibe", "antigravity"] {
        let env = start(key).env;
        assert_eq!(
            env[..2],
            [
                ("LOOPNESS_CLI".to_string(), key.to_string()),
                ("LOOPNESS_AGENT".to_string(), "api".to_string())
            ]
        );
        // Mistral Vibe also gets the variable of its rules (SC623).
        assert_eq!(env.len(), if key == "vibe" { 3 } else { 2 }, "{key}");
    }

    let clis = clis();
    let claude = clis.get("claude").unwrap();
    let runtime = config_of("").unwrap().runtime("architect", &clis).unwrap();
    let named = start_command(
        claude,
        &runtime,
        Path::new("/work/shop"),
        Path::new(TASKS),
        "codereview",
        Some("reviewer"),
        None,
    );
    let at = named
        .args
        .iter()
        .position(|arg| arg == "-n")
        .expect("a -n argument");
    assert_eq!(named.args[at + 1], "reviewer");
}

/// A config with the defaults of SC80 and the services and tables `extra`.
fn config_of(extra: &str) -> anyhow::Result<config::Config> {
    let text = format!(
        "schema = 1\n\n[project]\nname = \"shop\"\n\n[git]\nflow = \"trunk\"\nrelease = \"main\"\n\n\
         [agents]\ncli = \"claude\"\nmodel = \"claude-opus-5-5\"\neffort = \"high\"\n\n{extra}"
    );
    config::parse(&text, Path::new("loopness.toml"))
}

#[test]
fn sc80_the_runtime_of_an_agent() {
    let config = config_of(
        "[agents.architect]\nmodel = \"claude-fable-5-2\"\n\n\
         [[services]]\nname = \"api\"\npath = \"api\"\nexec = \"host\"\ncli = \"codex\"\n\n\
         [[services]]\nname = \"web\"\npath = \"web\"\nexec = \"host\"\neffort = \"low\"\n",
    )
    .unwrap();
    let clis = clis();
    let runtime = |agent: &str| {
        let runtime = config.runtime(agent, &clis).unwrap();
        (runtime.cli, runtime.model, runtime.effort)
    };
    let owned = |cli: &str, model: &str, effort: &str| {
        (cli.to_string(), model.to_string(), effort.to_string())
    };

    assert_eq!(runtime("api"), owned("codex", "gpt-6-luna", "medium"));
    assert_eq!(runtime("web"), owned("claude", "claude-opus-5-5", "low"));
    assert_eq!(
        runtime("architect"),
        owned("claude", "claude-fable-5-2", "high")
    );
    assert_eq!(
        runtime("codereview"),
        owned("claude", "claude-opus-5-5", "high")
    );
    assert_eq!(
        config.runtime("api", &clis).unwrap().sources[1],
        "the catalog"
    );
}

#[test]
fn sc81_a_model_or_an_effort_that_is_not_valid() {
    let error = config_of(
        "[[services]]\nname = \"web\"\npath = \"web\"\nexec = \"host\"\ncli = \"vibe\"\n\
         model = \"mistral-medium-latest\"\neffort = \"low\"\n",
    )
    .unwrap_err();
    let error = format!("{error:#}");
    assert!(
        error.contains("services[0].effort") && error.contains("none, high"),
        "{error}"
    );

    let error = format!(
        "{:#}",
        config_of("[[services]]\nname = \"web\"\npath = \"web\"\nexec = \"host\"\nmodel = \"claude-next\"\n").unwrap_err()
    );
    assert!(error.contains("services[0].model"), "{error}");
}

#[test]
fn sc82_the_action_of_each_hook_event() {
    let clis = clis();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/hooks");
    for cli in &clis.clis {
        let text = fs::read_to_string(folder.join(format!("{}.jsonl", cli.key))).unwrap();
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            let case: Value = serde_json::from_str(line).unwrap();
            let want: Action = serde_json::from_value(case["action"].clone()).unwrap();
            assert_eq!(
                action(&cli.hooks, &case["input"]),
                want,
                "{}: {line}",
                cli.key
            );
        }
    }
}

#[test]
fn sc87_the_model_label() {
    assert_eq!(model_label("claude-opus-5-5"), "Opus 5.5");
    assert_eq!(model_label("claude-sonnet-5-5[1m]"), "Sonnet 5.5 [1m]");
    assert_eq!(model_label("gpt-6-luna"), "Gpt Luna 6");
    assert_eq!(model_label("claude-haiku-5-5-20271001"), "Haiku 5.5");
    assert_eq!(
        model_label("Gemini 4 Hydrogen (Low)"),
        "Gemini 4 Hydrogen (Low)"
    );
    assert_eq!(pane_label("claude-opus-5-5", "high"), "Opus 5.5 / high");
    assert_eq!(model_label("claude-opus-5-6"), "Opus 5.6");
    assert_eq!(model_label("claude-sonnet-5-6"), "Sonnet 5.6");
    assert_eq!(model_label("mistral-5-0-flash"), "Mistral Flash 5.0");
    assert_eq!(model_label("mistral-5-0-nano"), "Mistral Nano 5.0");
    assert_eq!(model_label("gemini-helium"), "Gemini Helium");
}

#[test]
fn sc344_the_edges_of_the_labels_the_screen_and_the_hooks() {
    use loopness::agentcli::files::text;
    use loopness::agentcli::hook::changes;
    use loopness::agentcli::screen::plain;
    use serde_json::json;

    // A model with no short number, a model with no word of a label, and no effort.
    assert_eq!(model_label("gpt-luna"), "Gpt Luna");
    assert_eq!(model_label("claude"), "claude");
    assert_eq!(model_label("claude-5-5"), "5.5");
    assert_eq!(pane_label("claude-opus-5-5", ""), "Opus 5.5");

    // The screen: a link (OSC) up to BEL or up to ESC \, a sequence that ends with the text, an
    // escape of an other kind, and a color with no 5 or 2 after 38.
    assert_eq!(
        plain("a\x1b]8;;http://x\x07link\x1b]8;;\x07b", false),
        "alinkb"
    );
    assert_eq!(plain("a\x1b]0;title\x1b\\b", false), "ab");
    assert_eq!(plain("a\x1b[1", false), "a");
    assert_eq!(plain("a\x1b[2Jb", false), "ab");
    assert_eq!(plain("a\x1bxb", false), "ab");
    // A dim text keeps its columns as spaces.
    assert_eq!(plain("\x1b[38;1;2mdim\x1b[0m ok", true), "    ok");

    // The hook events of Claude Code: no object, no event, and a field that is not text or a
    // number.
    let clis = clis();
    let claude = clis.get("claude").unwrap();
    assert_eq!(action(&claude.hooks, &json!(null)), Action::None);
    assert_eq!(action(&claude.hooks, &json!({})), Action::None);
    for value in [json!(true), json!([1])] {
        let input = json!({ "hook_event_name": "PreToolUse", "tool_name": value });
        assert_eq!(action(&claude.hooks, &input), Action::Busy, "{input}");
    }
    // The changes of the pane options of each action.
    let options = |action: Action| format!("{:?}", changes(action));
    assert_eq!(
        options(Action::Busy),
        r#"[Set("@loopness-state", "busy"), Unset("@loopness-waiting")]"#
    );
    assert_eq!(options(Action::Clear), r#"[Unset("@loopness-waiting")]"#);
    assert_eq!(options(Action::None), "[]");

    // The text of a hook file: a CLI with its hooks in its start command has no file, `hooks` of
    // Mistral Vibe that is not a list of tables, and a file of Antigravity CLI that is not a JSON
    // object.
    let error = |key: &str, old: Option<&str>| {
        format!("{:#}", text(clis.get(key).unwrap(), old).unwrap_err())
    };
    assert_eq!(
        error("claude", None),
        "Claude Code gets its hooks in its start command"
    );
    assert_eq!(
        error("vibe", Some("hooks = 1\n")),
        "`hooks` is not a list of `[[hooks]]` tables"
    );
    assert_eq!(
        error("antigravity", Some("[1]")),
        "the file is not a JSON object"
    );

    // A CLI with settings and no status line, for example from a local catalog: its settings have
    // no status line.
    let mut local = claude.clone();
    local.settings.as_mut().unwrap().status_line = false;
    let runtime = Runtime {
        cli: "claude".to_string(),
        model: local.default_model.clone(),
        effort: local.default_effort.clone(),
        sources: Default::default(),
    };
    let command = start_command(
        &local,
        &runtime,
        Path::new("/work/shop/api"),
        Path::new(TASKS),
        "api",
        None,
        None,
    );
    let json = settings(&command);
    assert!(json.get("statusLine").is_none(), "{json}");
    assert!(json.get("hooks").is_some(), "{json}");
}

#[test]
fn sc88_the_screen_of_a_pane() {
    let clis = clis();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/screens");
    let mut count = 0;
    for cli in &clis.clis {
        let screen = &cli.screen;
        for entry in fs::read_dir(folder.join(&cli.key)).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_stem().unwrap().to_str().unwrap().to_string();
            let text = fs::read_to_string(&path).unwrap();
            let state = input_state(screen, &text);
            let what = format!("{}/{name}", cli.key);
            assert_eq!(
                asks_for_trust(screen, &text),
                name == "trust",
                "{what}: the trust question"
            );
            if matches!(name.as_str(), "idle" | "pending" | "busy") {
                assert_ne!(state, InputState::Dialog, "{what} is a dialog");
            }
            match name.as_str() {
                "idle" => {
                    assert_eq!(state, InputState::Submitted, "{what}");
                    assert!(!busy(screen, &text), "{what} is busy");
                }
                "pending" => assert_eq!(state, InputState::Pending, "{what}"),
                "busy" => assert!(busy(screen, &text), "{what} is not busy"),
                "approval" | "hooks-review" | "update-dialog" => {
                    assert_eq!(state, InputState::Dialog, "{what}")
                }
                "trust" => {
                    assert_eq!(state, InputState::Dialog, "{what}");
                    assert!(asks_for_trust(screen, &text), "{what} asks for no trust");
                }
                other => panic!("no rule for the screen {other}"),
            }
            count += 1;
        }
    }
    assert_eq!(count, 27);
}

#[test]
fn sc92_the_trust_of_the_folder() {
    assert!(
        start("codex")
            .args
            .contains(&"projects={\"/work/shop/api\"={trust_level=\"trusted\"}}".to_string())
    );
    assert!(start("grok").args.contains(&"--trust".to_string()));
    assert!(start("vibe").args.contains(&"--trust".to_string()));
    assert_eq!(
        settings(&start("antigravity"))["trustedWorkspaces"],
        serde_json::json!(["/work/shop/api"])
    );
    let claude = start("claude");
    assert!(
        !claude.args.iter().any(|arg| arg.contains("/work/shop/api")),
        "{:?}",
        claude.args
    );

    let clis = clis();
    let codex = clis.get("codex").unwrap();
    let runtime = config_of("").unwrap().runtime("architect", &clis).unwrap();
    let runtime = Runtime {
        cli: "codex".into(),
        model: "gpt-6-luna".into(),
        effort: "low".into(),
        ..runtime
    };
    let folder = "/work/it's \"a\" b\\c";
    let command = start_command(
        codex,
        &runtime,
        Path::new(folder),
        Path::new(TASKS),
        "api",
        None,
        None,
    );
    let trust = command
        .args
        .iter()
        .find(|arg| arg.starts_with("projects="))
        .expect("a trust argument");
    let table: toml::Table = trust.parse().expect("the trust is valid TOML");
    assert_eq!(
        table["projects"][folder]["trust_level"].as_str(),
        Some("trusted")
    );
}

#[cfg(unix)]
use common::{Mode, Sandbox, TmuxServer, wait_for, write};
#[cfg(unix)]
use loopness::mux::{Mux, PaneId};

/// A pane with `LOOPNESS_CLI=cli`. For each line that it reads, it runs `loopness <command>`
/// with the line as the input, and shows `out=[<output>] <n>`.
#[cfg(unix)]
fn hook_pane(server: &TmuxServer, cli: &str, command: &str) -> PaneId {
    let script = format!(
        "n=0; while IFS= read -r line; do n=$((n+1)); out=$(printf '%s' \"$line\" | {} {command} 2>&1); \
         printf 'out=[%s] %s\\n' \"$out\" \"$n\"; done",
        env!("CARGO_BIN_EXE_loopness")
    );
    let env = format!("LOOPNESS_CLI={cli}");
    server
        .tmux
        .new_session(
            "hooks",
            &std::env::temp_dir(),
            &["/usr/bin/env", &env, "/bin/sh", "-c", &script],
        )
        .unwrap()
}

/// Send 1 line to the pane, and wait until the command for it ran with no output.
#[cfg(unix)]
fn send(server: &TmuxServer, pane: &PaneId, line: &str, n: usize) {
    server.tmux.send_text(pane, line).unwrap();
    server.tmux.send_enter(pane).unwrap();
    wait_for(&server.tmux, pane, &format!("out=[] {n}"));
}

#[cfg(unix)]
fn option(server: &TmuxServer, pane: &PaneId, name: &str) -> Option<String> {
    server.tmux.pane_option(pane, name).unwrap()
}

#[cfg(unix)]
#[test]
fn sc83_the_hook_in_a_pane() {
    let server = TmuxServer::new();
    let pane = hook_pane(&server, "claude", "hook claude");

    send(
        &server,
        &pane,
        r#"{"hook_event_name":"UserPromptSubmit"}"#,
        1,
    );
    assert_eq!(
        option(&server, &pane, "@loopness-state").as_deref(),
        Some("busy")
    );
    assert_eq!(
        option(&server, &pane, "@loopness-prompts").as_deref(),
        Some("1")
    );

    send(
        &server,
        &pane,
        r#"{"hook_event_name":"PermissionRequest","tool_name":"Bash"}"#,
        2,
    );
    assert_eq!(
        option(&server, &pane, "@loopness-waiting").as_deref(),
        Some("1")
    );

    assert_eq!(option(&server, &pane, "@loopness-idle-since"), None);
    send(&server, &pane, r#"{"hook_event_name":"Stop"}"#, 3);
    assert_eq!(
        option(&server, &pane, "@loopness-state").as_deref(),
        Some("idle")
    );
    assert_eq!(option(&server, &pane, "@loopness-waiting"), None);
    // The end of the turn has its time: the board can miss a short turn (SC593).
    let since = option(&server, &pane, "@loopness-idle-since").expect("the time");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let passed = now.unwrap().as_secs() - since.parse::<u64>().unwrap();
    assert!(passed < 60, "{since}");
}

#[cfg(unix)]
#[test]
fn sc84_a_hook_for_a_different_cli_or_outside_a_pane() {
    let server = TmuxServer::new();
    let pane = hook_pane(&server, "grok", "hook claude");
    send(
        &server,
        &pane,
        r#"{"hook_event_name":"UserPromptSubmit"}"#,
        1,
    );
    assert_eq!(option(&server, &pane, "@loopness-state"), None);
    assert_eq!(option(&server, &pane, "@loopness-prompts"), None);

    let sandbox = Sandbox::complete();
    let mut child = loopness::process::start(
        sandbox
            .command(env!("CARGO_BIN_EXE_loopness"))
            .args(["hook", "claude"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped()),
    )
    .unwrap();
    use std::io::Write;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(br#"{"hook_event_name":"Stop"}"#)
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty() && output.stderr.is_empty());
}

#[cfg(unix)]
#[test]
fn sc85_hook_input_that_is_not_json() {
    let server = TmuxServer::new();
    let pane = hook_pane(&server, "claude", "hook claude");

    send(&server, &pane, "not json", 1);

    assert_eq!(option(&server, &pane, "@loopness-state"), None);
    assert_eq!(option(&server, &pane, "@loopness-waiting"), None);
}

#[cfg(unix)]
#[test]
fn sc86_the_status_line() {
    let server = TmuxServer::new();
    let pane = hook_pane(&server, "claude", "statusline claude");

    send(
        &server,
        &pane,
        r#"{"model":{"id":"claude-opus-5-5"},"effort":{"level":"high"}}"#,
        1,
    );

    assert_eq!(
        option(&server, &pane, "@loopness-model").as_deref(),
        Some("Opus 5.5 / high")
    );
}

/// A project in `work` (a git repository) with the services `g`, `v` and `a` with Grok Build,
/// Mistral Vibe and Antigravity CLI.
#[cfg(unix)]
fn hook_project(sandbox: &Sandbox) {
    write(
        &sandbox.path("work/.loopness/loopness.toml"),
        "schema = 1\n\n[project]\nname = \"shop\"\n\n[git]\nflow = \"trunk\"\nrelease = \"main\"\n\n\
         [agents]\ncli = \"claude\"\n\n\
         [[services]]\nname = \"g\"\npath = \"g\"\nexec = \"host\"\ncli = \"grok\"\n\n\
         [[services]]\nname = \"v\"\npath = \"v\"\nexec = \"host\"\ncli = \"vibe\"\n\n\
         [[services]]\nname = \"a\"\npath = \"a\"\nexec = \"host\"\ncli = \"antigravity\"\n\n\
         [[services]]\nname = \"w\"\npath = \"w\"\nexec = \"host\"\ncli = \"vibe\"\n",
    );
    fs::create_dir_all(sandbox.path("work/w")).unwrap();
    sandbox.repository("work");
    fs::create_dir_all(sandbox.path("work/g")).unwrap();
    write(
        &sandbox.path("work/v/.vibe/hooks.toml"),
        "[[hooks]]\nname = \"mine\"\ntype = \"pre_tool\"\ncommand = \"my-check\"\n",
    );
    write(
        &sandbox.path("work/a/.agents/hooks.json"),
        "{\n  \"mine\": { \"enabled\": true }\n}\n",
    );
}

#[cfg(unix)]
#[test]
fn sc346_the_edges_of_the_status_line() {
    let server = TmuxServer::new();
    let pane = hook_pane(&server, "claude", "statusline claude");
    server
        .tmux
        .set_pane_option(&pane, "@loopness-model", "before")
        .unwrap();
    // An input that is not JSON, and an input with no model: the label stays.
    send(&server, &pane, "not json", 1);
    send(&server, &pane, r#"{"effort":{"level":"high"}}"#, 2);
    assert_eq!(
        option(&server, &pane, "@loopness-model").as_deref(),
        Some("before")
    );
    // The pane of an other CLI: a model does not change the label.
    let server = TmuxServer::new();
    let pane = hook_pane(&server, "codex", "statusline claude");
    server
        .tmux
        .set_pane_option(&pane, "@loopness-model", "before")
        .unwrap();
    send(&server, &pane, r#"{"model":{"id":"claude-opus-5-5"}}"#, 1);
    assert_eq!(
        option(&server, &pane, "@loopness-model").as_deref(),
        Some("before")
    );
}

#[cfg(unix)]
#[test]
fn sc347_the_model_of_an_agent_that_does_not_exist() {
    let sandbox = Sandbox::complete();
    hook_project(&sandbox);
    let output = sandbox.loopness("work", &["model", "nothing"]);
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains("no agent `nothing`. The agents: architect, codereview, g, v, a, w, "),
        "{error}"
    );
    assert!(error.contains("codereview.security"), "{error}");
}

#[cfg(unix)]
#[test]
fn sc345_the_edges_of_the_hook_files() {
    let sandbox = Sandbox::complete();
    hook_project(&sandbox);
    let update = || sandbox.loopness("work", &["update"]);
    let ok = |output: std::process::Output| {
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    let fails = |text: &str| {
        let output = update();
        assert!(!output.status.success());
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(error.contains(text), "{error}");
    };
    // A work with no worktree folder, and an exclude file with no newline at its end.
    fs::create_dir_all(sandbox.path("work/.loopness/works/fix/state")).unwrap();
    let exclude = sandbox.path("work/.git/info/exclude");
    write(&exclude, "# a line of the person");
    ok(update());
    assert!(!sandbox.path("work/.loopness/works/fix/tree").exists());
    let text = common::read(&exclude);
    assert!(
        text.starts_with("# a line of the person\n# loopness: "),
        "{text}"
    );
    // No git on the PATH: the files come, and the exclude file gets no line.
    fs::remove_file(sandbox.path("work/g/.grok/hooks/loopness.json")).unwrap();
    write(&exclude, "# a line of the person\n");
    fs::remove_file(sandbox.path("bin/git")).unwrap();
    ok(update());
    sandbox.link("git");
    assert!(sandbox.path("work/g/.grok/hooks/loopness.json").is_file());
    assert_eq!(common::read(&exclude), "# a line of the person\n");
    // With git, the lines of the hook files come again.
    ok(update());
    let again = common::read(&exclude);
    assert!(
        again.contains("\n/g/.grok/hooks/loopness.json\n"),
        "{again}"
    );

    // A hook file that is not valid, and a folder that Loopness cannot make for a hook file, for
    // the rules file of Codex, or for the exclude file.
    let hooks = sandbox.path("work/v/.vibe/hooks.toml");
    let before = common::read(&hooks);
    write(&hooks, "hooks = 1\n");
    fails("cannot add the loopness hooks to");
    write(&hooks, &before);
    // The folder of the service cannot take a new folder: the read finds no file, then the folder
    // of the file cannot come.
    fs::remove_dir_all(sandbox.path("work/g/.grok")).unwrap();
    let service = sandbox.path("work/g");
    let mode = Mode::set(&service, 0o555, 0o755);
    fails("cannot make the folder");
    drop(mode);
    let config = sandbox.path("work/.loopness/loopness.toml");
    write(
        &config,
        &common::read(&config).replace("cli = \"grok\"", "cli = \"codex\""),
    );
    let mode = Mode::set(&service, 0o555, 0o755);
    fails("cannot make the folder");
    drop(mode);
    ok(update());
    fs::remove_dir_all(sandbox.path("work/.git/info")).unwrap();
    write(&sandbox.path("work/.git/info"), "a file\n");
    fs::remove_file(sandbox.path("work/g/.codex/rules/loopness.rules")).unwrap();
    fails("cannot make the folder");
}

#[cfg(unix)]
#[test]
fn sc89_the_hook_file_of_a_cli() {
    let sandbox = Sandbox::complete();
    hook_project(&sandbox);

    let output = sandbox.loopness("work", &["update"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let grok: Value = serde_json::from_str(&common::read(
        &sandbox.path("work/g/.grok/hooks/loopness.json"),
    ))
    .unwrap();
    assert_eq!(
        grok["hooks"]["UserPromptSubmit"][0]["hooks"][0]["command"],
        "loopness hook grok"
    );
    let vibe: toml::Table = common::read(&sandbox.path("work/v/.vibe/hooks.toml"))
        .parse()
        .unwrap();
    let names: Vec<_> = vibe["hooks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["name"].as_str().unwrap())
        .collect();
    assert_eq!(names[0], "mine");
    assert!(names.contains(&"loopness-pre_agent"), "{names:?}");
    let agy: Value =
        serde_json::from_str(&common::read(&sandbox.path("work/a/.agents/hooks.json"))).unwrap();
    let keys: Vec<_> = agy.as_object().unwrap().keys().cloned().collect();
    assert_eq!(keys, ["mine", "loopness"]);
    assert_eq!(
        agy["loopness"]["PreToolUse"][0]["hooks"][0]["command"],
        "loopness hook antigravity"
    );
    let exclude = common::read(&sandbox.path("work/.git/info/exclude"));
    for pattern in [
        "/g/.grok/hooks/loopness.json",
        "/v/.vibe/hooks.toml",
        "/a/.agents/hooks.json",
    ] {
        assert!(
            exclude.lines().any(|line| line == pattern),
            "no {pattern} in:\n{exclude}"
        );
    }

    let before = common::read(&sandbox.path("work/v/.vibe/hooks.toml"));
    let before_new = common::read(&sandbox.path("work/w/.vibe/hooks.toml"));
    let output = sandbox.loopness("work", &["update"]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        !text
            .lines()
            .any(|line| line.trim_start().starts_with("cli file ")),
        "{text}"
    );
    assert_eq!(
        common::read(&sandbox.path("work/v/.vibe/hooks.toml")),
        before
    );
    assert_eq!(
        common::read(&sandbox.path("work/w/.vibe/hooks.toml")),
        before_new
    );
}

#[cfg(unix)]
#[test]
fn sc81_a_retired_codex_model_with_no_cache() {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api"]);
    let path = sandbox.path("work/shop/.loopness/loopness.toml");
    let text = common::read(&path).replace(
        "name = \"api\"\n",
        "name = \"api\"\ncli = \"codex\"\nmodel = \"gpt-5.6-terra\"\n",
    );
    write(&path, &text);

    let output = sandbox.loopness("work/shop", &["info"]);

    assert!(!output.status.success(), "{output:?}");
    let error = String::from_utf8_lossy(&output.stderr);
    for want in [
        "`gpt-5.6-terra` is not a model of codex",
        "The models: gpt-6-luna, gpt-5.6-luna.",
        "A local CLI catalog can add a model.",
    ] {
        assert!(error.contains(want), "{error}");
    }
}

#[cfg(unix)]
#[test]
fn sc90_loopness_model() {
    let sandbox = Sandbox::complete();
    write(
        &sandbox.path("work/.loopness/loopness.toml"),
        "schema = 1\n\n[project]\nname = \"shop\"\n\n[git]\nflow = \"trunk\"\nrelease = \"main\"\n\n\
         [agents]\ncli = \"claude\"\n\n[[services]]\nname = \"api\"\npath = \"api\"\nexec = \"host\"\n",
    );
    let run = |args: &[&str]| {
        let output = sandbox.loopness("work", args);
        (
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
            output.status.code().unwrap(),
        )
    };

    let (output, _, code) = run(&["model", "api"]);
    assert_eq!(code, 0);
    assert_eq!(
        output,
        "agent: api\ncli: claude (agents.cli)\nmodel: claude-opus-5-6 (the catalog)\neffort: high (the catalog)\n"
    );

    let (_, error, code) = run(&[
        "model",
        "api",
        "--cli",
        "codex",
        "--model",
        "gpt-6-luna",
        "--effort",
        "medium",
    ]);
    assert_eq!(code, 0, "{error}");
    let api = config::load(&sandbox.path("work")).unwrap().services[0].clone();
    assert_eq!(
        (
            api.cli.as_deref(),
            api.model.as_deref(),
            api.effort.as_deref()
        ),
        (Some("codex"), Some("gpt-6-luna"), Some("medium"))
    );

    let before = common::read(&sandbox.path("work/.loopness/loopness.toml"));
    let (_, error, code) = run(&["model", "api", "--effort", "ultra"]);
    assert_eq!(code, 2);
    assert!(error.contains("low, medium, high, xhigh, max"), "{error}");
    assert_eq!(
        common::read(&sandbox.path("work/.loopness/loopness.toml")),
        before
    );

    let (_, error, code) = run(&["model", "api", "--cli", "codex", "--effort", "low"]);
    assert_eq!(code, 0, "{error}");
    let api = config::load(&sandbox.path("work")).unwrap().services[0].clone();
    assert_eq!(
        (api.model.as_deref(), api.effort.as_deref()),
        (Some("gpt-6-luna"), Some("low"))
    );

    let path = sandbox.path("work/.loopness/loopness.toml");
    let text = common::read(&path).replace(
        "[agents]\n",
        "[agents]\narchitect = { model = \"claude-fable-5-2\" }\n",
    );
    write(&path, &text);
    let (_, error, code) = run(&["model", "architect", "--effort", "low"]);
    assert_eq!(code, 2);
    assert!(error.contains("`agents.architect` in 1 line"), "{error}");
    assert_eq!(common::read(&path), text);
}

/// The tools of the loop on a CLI with a rule that asks.
const TOOLS: [&str; 5] = ["git", "gh", "docker", "tmux", "ps"];
/// The commands before which such a CLI asks.
const ASK: [&str; 7] = [
    "docker volume rm",
    "docker volume prune",
    "docker system prune",
    "docker compose down",
    "gh repo delete",
    "tmux kill-session",
    "tmux kill-server",
];

/// The lines of a Codex rules file for the loopness commands `commands`, with the tools.
fn codex_rules(commands: &[String]) -> Vec<String> {
    let mut lines = codex_lines(&with_tools("codex", commands), "allow");
    lines.extend(codex_lines(&ASK.map(str::to_string), "prompt"));
    lines
}

fn codex_lines(commands: &[String], decision: &str) -> Vec<String> {
    commands
        .iter()
        .map(|command| {
            let words: Vec<String> = command
                .split(' ')
                .map(|word| format!("\"{word}\""))
                .collect();
            format!(
                "prefix_rule(pattern = [{}], decision = \"{decision}\")",
                words.join(", ")
            )
        })
        .collect()
}

#[cfg(unix)]
#[test]
fn sc276_the_rules_file_of_codex() {
    let sandbox = Sandbox::complete();
    write(
        &sandbox.path("work/.loopness/loopness.toml"),
        "schema = 1\n\n[project]\nname = \"shop\"\n\n[git]\nflow = \"trunk\"\nrelease = \"main\"\n\n\
         [agents]\ncli = \"claude\"\n\n[agents.architect]\ncli = \"codex\"\n\n\
         [[services]]\nname = \"api\"\npath = \"api\"\nexec = \"host\"\ncli = \"codex\"\n\n\
         [[services]]\nname = \"web\"\npath = \"web\"\nexec = \"host\"\n",
    );
    for folder in ["work/.loopness/the-architect", "work/api", "work/web"] {
        fs::create_dir_all(sandbox.path(folder)).unwrap();
    }
    sandbox.repository("work");

    let output = sandbox.loopness("work", &["update"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .contains("cli file api/.codex/rules/loopness.rules"),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );

    let commands = clis().commands;
    let service = commands.allow.clone();
    let architect = [commands.allow, commands.allow_architect].concat();
    let rules = |folder: &str| -> Vec<String> {
        common::read(&sandbox.path(&format!("{folder}/.codex/rules/loopness.rules")))
            .lines()
            .filter(|line| line.starts_with("prefix_rule("))
            .map(str::to_string)
            .collect()
    };
    assert_eq!(rules("work/api"), codex_rules(&service));
    assert_eq!(
        rules("work/.loopness/the-architect"),
        codex_rules(&architect)
    );
    assert!(
        rules("work/api").contains(
            &"prefix_rule(pattern = [\"loopness\", \"pane\", \"list\"], decision = \"allow\")"
                .to_string()
        )
    );
    assert!(
        !sandbox.path("work/web/.codex").exists(),
        "web is on Claude Code"
    );
    let exclude = common::read(&sandbox.path("work/.git/info/exclude"));
    assert!(
        exclude
            .lines()
            .any(|line| line == "/api/.codex/rules/loopness.rules"),
        "{exclude}"
    );

    let before = common::read(&sandbox.path("work/api/.codex/rules/loopness.rules"));
    let output = sandbox.loopness("work", &["update"]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(!text.contains("loopness.rules"), "{text}");
    assert_eq!(
        common::read(&sandbox.path("work/api/.codex/rules/loopness.rules")),
        before
    );
}

#[test]
fn sc277_the_task_folder_and_the_update_check_of_codex() {
    let codex = start("codex");
    let at = codex
        .args
        .iter()
        .position(|arg| arg == "--add-dir")
        .expect("an --add-dir argument");
    assert_eq!(
        codex.args[at + 1],
        "/work/shop/.loopness/the-architect/tasks"
    );
    let at = codex
        .args
        .iter()
        .position(|arg| arg == "check_for_update_on_startup=false")
        .expect("the update check");
    assert_eq!(codex.args[at - 1], "-c");
}

#[test]
fn sc288_a_suggestion_in_the_empty_input_line_of_claude_code() {
    let clis = clis();
    let screen = &clis.get("claude").unwrap().screen;
    let escaped = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/screens-extra/claude-suggestion.txt"),
    )
    .unwrap();
    let dim = "\x1b[2mcheck billing progress\x1b[0m";
    assert!(escaped.contains(dim));
    assert_eq!(input_state_escaped(screen, &escaped), InputState::Submitted);
    let start = escaped.replace(dim, "\x1b[2mTry \"fix typecheck errors\"\x1b[0m");
    assert_eq!(input_state_escaped(screen, &start), InputState::Submitted);
    let typed = escaped.replace(dim, "check billing progress");
    assert_eq!(input_state_escaped(screen, &typed), InputState::Pending);
    let partly = escaped.replace(dim, "che\x1b[2mck billing progress\x1b[0m");
    assert_eq!(input_state_escaped(screen, &partly), InputState::Pending);
    // A CLI with no `dim_suggestions`: its dim text is text.
    let mut other = screen.clone();
    other.dim_suggestions = false;
    assert_eq!(input_state_escaped(&other, &escaped), InputState::Pending);
    assert_eq!(
        plain(
            "\x1b[38;5;244mab\x1b[38;2;1;2;3mcd\x1b[2mef\x1b[22mgh",
            true
        ),
        "abcd  gh"
    );
    assert_eq!(
        plain(
            "\x1b[38;5;244mab\x1b[38;2;1;2;3mcd\x1b[2mef\x1b[22mgh",
            false
        ),
        "abcdefgh"
    );
    // A sub-parameter after `:` is not an attribute: tmux 3.7c sends double underline as `4:2`.
    assert_eq!(
        plain("\x1b[4:2mab\x1b[38:2::1:2:2mcd\x1b[0;2mef", true),
        "abcd  "
    );
    // After a color with `:`, the next parameter is an attribute again.
    assert_eq!(plain("\x1b[38:2::1:2:2;2mab", true), "  ");
}

/// The state of the input line in the recorded screen `name`, after the change `change` of its text.
fn recorded(cli: &str, name: &str, change: impl Fn(String) -> String) -> InputState {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/screens-extra");
    let escaped = change(fs::read_to_string(folder.join(name)).unwrap());
    input_state_escaped(&clis().get(cli).unwrap().screen, &escaped)
}

/// The recorded screens of Codex 0.179.0 with `gpt-6.3-astra` (`docs/cli-checks.md`).
#[test]
fn sc612_dots_in_the_empty_input_line_of_codex() {
    for name in ["codex-dots.txt", "codex-dots-2.txt", "codex-no-dots.txt"] {
        assert_eq!(
            recorded("codex", name, |text| text),
            InputState::Submitted,
            "{name}"
        );
    }
}

#[test]
fn sc613_dots_and_a_text() {
    let line = |line: &'static str| {
        recorded("codex", "codex-dots.txt", |text| {
            let rows = text.lines().map(|row| match row.contains('›') {
                true => line,
                false => row,
            });
            rows.collect::<Vec<_>>().join("\n")
        })
    };
    assert_eq!(line("› hello   ⠈  ⠂"), InputState::Pending);
    assert_eq!(line("›   ⠈  ⠂"), InputState::Pending);
    // Each of the 8 characters.
    let all = "›⠁⠂⠄⠈Ask Codex to do anything⠐⠠⡀⢀";
    assert_eq!(line(all), InputState::Submitted);
    // An other Braille character is text.
    let other = "› Ask Codex to do anything ⠿";
    assert_eq!(line(other), InputState::Pending);
    // Claude Code has no `decoration`.
    let dots = |text: String| text.replace("\x1b[2mcheck billing progress\x1b[0m", "⠈  ⠂");
    assert_eq!(
        recorded("claude", "claude-suggestion.txt", dots),
        InputState::Pending
    );
}

/// The recorded screens of Claude Code 2.1.358 that works, with 2 queued messages (`docs/cli-checks.md`).
#[test]
fn sc606_the_input_line_with_queued_messages() {
    let clis = clis();
    let screen = &clis.get("claude").unwrap().screen;
    let state = |name: &str| {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/screens-extra");
        let escaped = fs::read_to_string(folder.join(name)).unwrap();
        // The prompt mark is dim too.
        assert!(escaped.contains("\x1b[2m❯"), "{name}");
        input_state_escaped(screen, &escaped)
    };
    assert_eq!(state("claude-queued.txt"), InputState::Submitted);
    // A pane of 24 columns cuts the text: `Press up to edit queu…`.
    assert_eq!(state("claude-queued-narrow.txt"), InputState::Submitted);
    assert_eq!(state("claude-queued-draft.txt"), InputState::Pending);
}

#[cfg(unix)]
#[test]
fn sc366_a_hook_event_with_no_change() {
    use std::io::Write as _;
    let sandbox = Sandbox::complete();
    sandbox.recorder("tmux", "exit 0");
    // `loopness hook claude` with the variables of a pane of Claude Code.
    let hook = |event: &str| {
        let mut child = loopness::process::start(
            sandbox
                .command(env!("CARGO_BIN_EXE_loopness"))
                .args(["hook", "claude"])
                .env("LOOPNESS_CLI", "claude")
                .env("TMUX_PANE", "%1")
                .stdin(std::process::Stdio::piped()),
        )
        .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(event.as_bytes())
            .unwrap();
        assert!(child.wait().unwrap().success());
    };

    // An event that changes nothing runs no tmux command.
    hook(r#"{"hook_event_name":"Nothing"}"#);
    assert_eq!(sandbox.calls("tmux"), Vec::<String>::new());
    // An event with a change runs tmux: the log of the calls works.
    hook(r#"{"hook_event_name":"UserPromptSubmit"}"#);
    let calls = sandbox.calls("tmux");
    assert!(
        calls.iter().any(|call| call.contains("set-option")),
        "{calls:?}"
    );
}

#[cfg(unix)]
#[test]
fn sc482_the_hook_stays_fast() {
    use loopness::mux::{Mux, PaneId};
    use std::io::Write as _;
    let sandbox = Sandbox::complete();
    let server = common::TmuxServer::new();
    server.raw(&["new-session", "-d", "-s", "s", "/bin/sleep", "600"]);
    let socket = server.raw(&["display-message", "-p", "-t", "=s:", "#{socket_path}"]);
    let real = loopness::detect::program::find("tmux").expect("the tests need tmux");
    sandbox.recorder("tmux", &format!("exec '{}' \"$@\"", real.display()));
    // The hook input of each CLI, with the key of its session ID (`docs/cli-checks.md`).
    let inputs = [
        (
            "claude",
            r#"{"hook_event_name":"SessionStart","session_id":"S-claude"}"#,
        ),
        (
            "codex",
            r#"{"hook_event_name":"SessionStart","session_id":"S-codex","transcript_path":"/x.jsonl"}"#,
        ),
        (
            "grok",
            r#"{"hook_event_name":"SessionStart","session_id":"S-grok"}"#,
        ),
        (
            "vibe",
            r#"{"hook_event_name":"session_start","session_id":"S-vibe","parent_session_id":null}"#,
        ),
        (
            "antigravity",
            r#"{"hookEventName":"PreInvocation","invocationNum":0,"conversationId":"S-antigravity","rootConversationId":"S-antigravity"}"#,
        ),
    ];
    // The title thread of Codex, and a subagent (`docs/cli-checks.md`, 2026-12-21).
    let other_sessions = [
        (
            "codex",
            r#"{"hook_event_name":"Stop","session_id":"TITLE","transcript_path":null}"#,
        ),
        (
            "grok",
            r#"{"hook_event_name":"SessionEnd","session_id":"CHILD","subagentType":"general-purpose"}"#,
        ),
        (
            "vibe",
            r#"{"hook_event_name":"post_agent","session_id":"child-1","parent_session_id":"S-vibe"}"#,
        ),
        (
            "antigravity",
            r#"{"hookEventName":"Stop","conversationId":"CHILD","rootConversationId":"S-antigravity"}"#,
        ),
    ];
    let hook = |cli: &str, pane: &str, input: &str| {
        let mut child = loopness::process::start(
            sandbox
                .command(env!("CARGO_BIN_EXE_loopness"))
                .args(["hook", cli])
                .env("LOOPNESS_CLI", cli)
                .env("TMUX_PANE", pane)
                .env("TMUX", format!("{socket},0,0"))
                .stdin(std::process::Stdio::piped()),
        )
        .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(input.as_bytes()).unwrap();
        drop(stdin);
        assert!(child.wait().unwrap().success());
    };
    for (cli, input) in inputs {
        let pane = server.raw(&[
            "split-window",
            "-d",
            "-t",
            "=s:",
            "-P",
            "-F",
            "#{pane_id}",
            "/bin/sleep",
            "600",
        ]);
        server.raw(&["select-layout", "-t", "=s:", "tiled"]);
        let before = sandbox.calls("tmux").len();

        hook(cli, &pane, input);

        assert_eq!(
            server
                .tmux
                .pane_option(&PaneId(pane.clone()), "@loopness-cli-session")
                .unwrap(),
            Some(format!("S-{cli}")),
            "{cli}"
        );
        assert_eq!(sandbox.calls("tmux").len(), before + 1, "{cli}");
        // An event of a different session of the CLI, and an ID that is not a session ID.
        let key = &clis().get(cli).unwrap().resume.clone().unwrap().session_key;
        let long = "x".repeat(129);
        let wrong = [
            "\"--yolo\"",
            "\"a\\u001b[1mb\"",
            "\"a b\"",
            "\"\"",
            "5",
            "null",
            &format!("\"{long}\""),
        ]
        .map(|id| format!(r#"{{"hook_event_name":"Stop","hookEventName":"Stop","{key}":{id}}}"#));
        let others = other_sessions
            .iter()
            .filter(|(other, _)| *other == cli)
            .map(|(_, input)| input.to_string());
        for input in others.chain(wrong) {
            hook(cli, &pane, &input);
            let id = server
                .tmux
                .pane_option(&PaneId(pane.clone()), "@loopness-cli-session");
            assert_eq!(id.unwrap(), Some(format!("S-{cli}")), "{cli}: {input}");
        }
        // The longest ID, with each kind of character.
        let id = format!("a_-9{}", "x".repeat(124));
        let input =
            format!(r#"{{"hook_event_name":"Stop","hookEventName":"Stop","{key}":"{id}"}}"#);
        hook(cli, &pane, &input);
        let now = server
            .tmux
            .pane_option(&PaneId(pane), "@loopness-cli-session");
        assert_eq!(now.unwrap(), Some(id), "{cli}");
    }
}

/// Requirement R8 of the model cache, with no scenario (rule 11 of `AGENTS.md`). The cache is a named
/// pipe with no writer: a program that opens it waits and does not end.
#[cfg(unix)]
#[test]
fn the_hook_and_status_line_programs_do_not_read_the_model_cache() {
    use std::io::Write as _;
    let sandbox = Sandbox::complete();
    sandbox.recorder("tmux", "exit 0");
    for file in [
        common::MODEL_CACHE_FILE,
        common::GROK_CACHE_FILE,
        common::VIBE_CACHE_FILE,
        common::VIBE_FILTER_FILE,
        ".config/loopness/model-lists/antigravity.json",
    ] {
        let cache = sandbox.path("home").join(file);
        fs::create_dir_all(cache.parent().unwrap()).unwrap();
        let made = loopness::process::status(std::process::Command::new("mkfifo").arg(&cache));
        assert!(made.unwrap().success());
    }
    sandbox.recorder("agy", "");
    for (program, cli) in [
        ("hook", "codex"),
        ("statusline", "codex"),
        ("hook", "antigravity"),
        ("statusline", "antigravity"),
    ] {
        let mut child = loopness::process::start(
            sandbox
                .command(env!("CARGO_BIN_EXE_loopness"))
                .args([program, cli])
                .env("LOOPNESS_CLI", cli)
                .env("LOOPNESS_MODEL_CHECK", "1")
                .env("TMUX_PANE", "%1")
                .stdin(std::process::Stdio::piped()),
        )
        .unwrap();
        let event = br#"{"hook_event_name":"UserPromptSubmit"}"#;
        child.stdin.take().unwrap().write_all(event).unwrap();
        let start = std::time::Instant::now();
        while child.try_wait().unwrap().is_none() {
            if start.elapsed() > std::time::Duration::from_secs(10) {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!("`loopness {program}` reads the model cache");
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    // The hook program read the catalog: the event changed the pane.
    assert!(!sandbox.calls("tmux").is_empty());
    assert!(sandbox.calls("agy").is_empty());
}

/// The rules of `command`, a start command of the CLI `key`: the JSON of `--settings`, the `--allow`
/// arguments or the variable of Mistral Vibe.
fn rules(key: &str, command: &StartCommand) -> Vec<String> {
    let texts = |value: &Value| -> Vec<String> {
        let list = value.as_array().expect("a list of rules").iter();
        list.map(|rule| rule.as_str().unwrap().to_string())
            .collect()
    };
    match key {
        "grok" => {
            let pairs = command.args.windows(2);
            pairs
                .filter(|pair| pair[0] == "--allow")
                .map(|pair| pair[1].clone())
                .collect()
        }
        "vibe" => {
            let name = "VIBE_TOOLS__BASH__ALLOWLIST_EXTRA";
            let (_, value) = command.env.iter().find(|(key, _)| key == name).unwrap();
            texts(&serde_json::from_str(value).unwrap())
        }
        _ => texts(&settings(command)["permissions"]["allow"]),
    }
}

/// The loopness commands `commands`, then the tools that the CLI `key` gets.
fn with_tools(key: &str, commands: &[String]) -> Vec<String> {
    let named = |name: &str, subcommands: &str| -> Vec<String> {
        let list = subcommands.split(", ");
        list.map(|it| format!("{name} {it}")).collect()
    };
    let compose = "up, ps, logs, exec, run, build, pull, start, stop, restart, config, ls, images, top, version";
    let docker = "ps, images, logs, inspect, exec, run, build, pull, start, stop, restart, rm, cp, top, stats, \
                  port, version, info, volume ls, volume inspect, volume create, network ls, network inspect, \
                  system df";
    let gh = "pr, issue, run, workflow, release, api, search, status, label, auth status, repo view, \
              repo list, repo clone";
    let tmux = "ls, list-sessions, list-windows, list-panes, has-session, capture-pane, display-message, \
                show-options, set-option, send-keys, new-session, new-window, split-window, select-pane, \
                select-window, kill-pane, kill-window";
    let mut tools = match key {
        "grok" | "vibe" => [
            vec!["git".to_string(), "ps".to_string()],
            named("docker", docker),
            named("docker compose", compose),
            named("gh", gh),
        ]
        .concat(),
        _ => TOOLS.map(str::to_string).to_vec(),
    };
    if key == "grok" {
        tools.extend(named("tmux", tmux));
    }
    [commands.to_vec(), tools].concat()
}

/// The rules of `commands` in the form of the CLI `key`.
fn rules_for(key: &str, commands: &[String]) -> Vec<String> {
    let forms = |command: &String| match key {
        "claude" => vec![format!("Bash({command} *)")],
        "grok" => {
            let (start, end) = command.split_at(command.len() - 1);
            vec![
                format!("Bash({command} *)"),
                format!("Bash({start}[{end}])"),
            ]
        }
        "vibe" => vec![command.clone()],
        _ => vec![format!("command({command})")],
    };
    commands.iter().flat_map(forms).collect()
}

#[test]
fn sc623_the_same_commands_on_each_cli() {
    let lists = clis().commands;
    assert!(lists.allow.contains(&"loopness exec".to_string()));
    let each = lists.allow.clone();
    let architect = [lists.allow, lists.allow_architect].concat();
    for command in &lists.ask {
        assert!(!architect.contains(command), "{command}");
    }
    let folder = Path::new("/work/shop/api");
    // `codereview-api` is a reviewer, and `codereview-api-tests` is a part of its review.
    for (agent, commands) in [
        ("architect", &architect),
        ("codereview", &each),
        ("api", &each),
        ("codereview-api", &each),
        ("codereview-api-tests", &each),
    ] {
        for key in ["claude", "grok", "vibe", "antigravity"] {
            let wanted = rules_for(key, &with_tools(key, commands));
            let start = start_of(key, agent, None);
            assert_eq!(rules(key, &start), wanted, "{key} {agent}");
            let resume = resume_of(key, agent, None, folder).unwrap();
            assert_eq!(rules(key, &resume), wanted, "{key} {agent}: a resume");
        }
    }

    // Codex reads a file of the agent folder: a reviewer and a part work in the folder of codereview.
    let project = tempfile::TempDir::new().unwrap();
    let config = config::parse(
        "schema = 1\n\n[project]\nname = \"shop\"\n\n[git]\nflow = \"trunk\"\nrelease = \"main\"\n\n\
         [agents]\ncli = \"codex\"\n\n[[services]]\nname = \"api\"\npath = \"api\"\nexec = \"host\"\n",
        Path::new("loopness.toml"),
    )
    .unwrap();
    for folder in [".loopness/the-architect", ".loopness/codereview", "api"] {
        fs::create_dir_all(project.path().join(folder)).unwrap();
    }
    loopness::agentcli::files::install(project.path(), &config, &clis()).unwrap();
    for (folder, commands) in [
        (".loopness/the-architect", &architect),
        (".loopness/codereview", &each),
        ("api", &each),
    ] {
        let file = project
            .path()
            .join(folder)
            .join(".codex/rules/loopness.rules");
        let text = common::read(&file);
        let lines: Vec<&str> = text.lines().filter(|line| !line.starts_with('#')).collect();
        assert_eq!(lines, codex_rules(commands), "{folder}");
    }
}

/// True when `text` matches the glob `pattern` in full: `*` is each text, and `[x]` is `x`.
fn glob(pattern: &str, text: &str) -> bool {
    match pattern.chars().next() {
        None => text.is_empty(),
        Some('*') => (0..=text.len())
            .filter(|at| text.is_char_boundary(*at))
            .any(|at| glob(&pattern[1..], &text[at..])),
        Some('[') => {
            let (set, rest) = pattern[1..].split_once(']').expect("the end of a set");
            text.chars()
                .next()
                .is_some_and(|c| set.contains(c) && glob(rest, &text[c.len_utf8()..]))
        }
        Some(c) => text
            .strip_prefix(c)
            .is_some_and(|text| glob(&pattern[c.len_utf8()..], text)),
    }
}

#[test]
fn sc624_the_rules_of_grok_build() {
    let rules = rules("grok", &start("grok"));
    // Grok Build 1.0.122: a rule is a prefix with no word border, or a glob of the full command.
    let covered = |command: &str| {
        rules.iter().any(|rule| {
            let pattern = rule.strip_prefix("Bash(").unwrap();
            let pattern = pattern.strip_suffix(')').unwrap();
            command.starts_with(pattern) || glob(pattern, command)
        })
    };

    for command in [
        "loopness info",
        "loopness pane list",
        "loopness review status r1",
        "loopness exec sh -c 'ls'",
    ] {
        assert!(covered(command), "{command}: {rules:?}");
    }
    for command in [
        "loopness reviewer list",
        "loopness projects",
        "loopness information",
    ] {
        assert!(!covered(command), "{command}: {rules:?}");
    }
}

#[test]
fn sc626_the_rules_of_the_person_in_antigravity_cli() {
    let home = tempfile::TempDir::new().unwrap();
    let file = home.path().join(".gemini/antigravity-cli/settings.json");
    let permissions = || {
        let command = start_of("antigravity", "api", Some(home.path()));
        settings(&command)["permissions"].clone()
    };
    let own = rules_for(
        "antigravity",
        &with_tools("antigravity", &clis().commands.allow),
    );
    let ask = rules_for("antigravity", &ASK.map(str::to_string));
    let only_own = serde_json::json!({ "allow": own, "ask": ask });
    assert_eq!(permissions(), only_own, "no file");

    let with_own = |theirs: &[&str]| {
        let theirs = theirs.iter().map(|rule| rule.to_string());
        theirs.chain(own.clone()).collect::<Vec<String>>()
    };
    let text = r#"{"altScreenMode": "never", "permissions": {"allow": ["command(git fetch)"], "ask": ["command(git push)"], "deny": ["command(rm)"]}}"#;
    common::write(&file, text);
    assert_eq!(
        permissions(),
        serde_json::json!({
            "allow": with_own(&["command(git fetch)"]),
            "ask": ([&["command(git push)".to_string()][..], &ask].concat()),
            "deny": ["command(rm)"],
        })
    );
    assert_eq!(common::read(&file), text);
    let command = start_of("antigravity", "api", Some(home.path()));
    assert!(settings(&command).get("altScreenMode").is_none());

    // A rule that the person has too is in the list 1 time, at the place of the person. A text of
    // the person that is a part of a template does not change.
    common::write(
        &file,
        r#"{"permissions": {"allow": ["command(loopness send)", "command(<tasks>)"], "ask": 1}}"#,
    );
    let mut allow = with_own(&["command(loopness send)", "command(<tasks>)"]);
    let second = allow
        .iter()
        .rposition(|rule| rule == "command(loopness send)");
    allow.remove(second.unwrap());
    assert_eq!(
        permissions(),
        serde_json::json!({ "allow": allow, "ask": ask })
    );

    // The text of a rule does not change, at a start and at a resume.
    let theirs = [
        "command(echo \"a b\" 'c')",
        "command(<roots-toml>)",
        "command(<settings> <session>)",
    ];
    let text = serde_json::json!({ "permissions": { "allow": theirs, "deny": theirs } });
    common::write(&file, &text.to_string());
    let wanted = serde_json::json!({ "allow": with_own(&theirs), "ask": ask, "deny": theirs });
    assert_eq!(permissions(), wanted);
    let folder = Path::new("/work/shop/api");
    let resumed = resume_of("antigravity", "api", Some(home.path()), folder).unwrap();
    assert_eq!(settings(&resumed)["permissions"], wanted);

    for text in [r#"{"altScreenMode": "never"}"#, "{ not JSON", "[]"] {
        common::write(&file, text);
        assert_eq!(permissions(), only_own, "{text}");
        assert_eq!(common::read(&file), text);
    }
}

/// The hook command of Codex in its start command. Codex keeps a hash of each trusted hook: with a
/// different text, it asks each person for a review again. The text is from version 0.8.1.
#[test]
fn sc664_the_hooks_of_codex_do_not_change() {
    let hook = "[{hooks=[{type=\"command\",command=\"loopness hook codex\"}]}]";
    let events = [
        "Interrupt",
        "PermissionRequest",
        "PostToolUse",
        "PreToolUse",
        "SessionEnd",
        "SessionStart",
        "Stop",
        "UserPromptSubmit",
    ];
    let events: Vec<String> = events.map(|event| format!("{event}={hook}")).to_vec();
    let wanted = format!("hooks={{{}}}", events.join(","));

    let resumed = resume("codex", None, Path::new("/work/shop/api")).unwrap();
    for command in [start("codex"), resumed] {
        assert!(command.args.contains(&wanted), "{:?}", command.args);
    }
}

/// The lists of the rules are in SC623 and SC276, with `with_tools` and `codex_rules`.
#[test]
fn sc666_the_tools_on_each_cli() {
    let folder = Path::new("/work/shop/api");
    for agent in [
        "architect",
        "codereview",
        "api",
        "codereview-api",
        "codereview-api-tests",
    ] {
        for key in ["claude", "grok", "vibe", "antigravity"] {
            let commands = [
                start_of(key, agent, None),
                resume_of(key, agent, None, folder).unwrap(),
            ];
            for command in commands {
                let place = format!("{key} {agent}");
                let rules = rules(key, &command);
                for tool in ["git", "ps"] {
                    let tool = rules_for(key, &[tool.to_string()]);
                    assert!(tool.iter().all(|rule| rules.contains(rule)), "{place}");
                }
                let all = rules.join("\n");
                for name in ["npm", "curl", "python3"] {
                    assert!(!all.contains(name), "{place}: {name}");
                }
                assert_eq!(all.contains("tmux"), key != "vibe", "{place}");
                // Only a CLI with a rule that asks gets the `ask` forms, and no loopness command.
                let ask = match key {
                    "claude" | "antigravity" => settings(&command)["permissions"]["ask"].clone(),
                    _ => continue,
                };
                let wanted = rules_for(key, &ASK.map(str::to_string));
                assert_eq!(ask, serde_json::json!(wanted), "{place}");
            }
        }
    }
}

#[test]
fn sc667_no_entry_covers_an_ask_form() {
    let covered = |key: &str, command: &str| {
        rules(key, &start_of(key, "architect", None))
            .iter()
            .any(|rule| match rule.strip_prefix("Bash(") {
                // Grok Build 1.0.122: a rule is a prefix with no word border, or a glob.
                Some(rule) => {
                    let pattern = rule.strip_suffix(')').unwrap();
                    command.starts_with(pattern) || glob(pattern, command)
                }
                // Mistral Vibe 3.2.7: the same command, or its start and a space.
                None => command == rule || command.starts_with(&format!("{rule} ")),
            })
    };
    for key in ["grok", "vibe"] {
        for form in ASK {
            for command in [form.to_string(), format!("{form} x")] {
                assert!(!covered(key, &command), "{key}: {command}");
            }
        }
        for command in [
            "docker ps",
            "docker compose up -d",
            "gh pr view 1",
            "git push",
            "ps -ax",
        ] {
            assert!(covered(key, command), "{key}: {command}");
        }
    }
}

#[test]
fn sc668_the_rules_of_the_person_stay() {
    let home = tempfile::TempDir::new().unwrap();
    common::write(
        &home.path().join(".gemini/antigravity-cli/settings.json"),
        r#"{"permissions": {"ask": ["command(git push)", "command(gh repo delete)"], "deny": ["command(docker)"]}}"#,
    );

    let command = start_of("antigravity", "api", Some(home.path()));

    let permissions = &settings(&command)["permissions"];
    assert_eq!(permissions["deny"], serde_json::json!(["command(docker)"]));
    assert_eq!(
        permissions["ask"],
        serde_json::json!([
            "command(git push)",
            "command(gh repo delete)",
            "command(docker volume rm)",
            "command(docker volume prune)",
            "command(docker system prune)",
            "command(docker compose down)",
            "command(tmux kill-session)",
            "command(tmux kill-server)",
        ])
    );
}
