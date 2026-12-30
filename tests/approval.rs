//! The scenarios SC653 to SC664 of `docs/scenarios/agentcli.md`: the answer of the hook when an AI
//! agent CLI asks for an approval. The tests use only the built program. The tests of the reader of a
//! command are in `tests/shell.rs`.
#![cfg(unix)]

mod common;

use common::{Sandbox, TmuxServer, read, write};
use loopness::mux::{Mux, PaneId};
use serde_json::{Value, json};
use std::fs;
use std::io::Write as _;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

const ARCHITECT: &str = "work/.loopness/the-architect";
/// The rules file of loopness in an agent folder.
const RULES: &str = ".codex/rules/loopness.rules";
/// SC653: 3 lines, with an apostrophe in the quoted script.
const SCRIPT: &str =
    "loopness exec sh -c 'echo one\nprintf \"%s\\n\" '\\''two'\\''\necho '\\''three'\\'''";
const SCRIPT_RULE: &str = "prefix_rule(pattern = [\"loopness\", \"exec\"], decision = \"allow\")\n";

/// The 7 `ask` forms.
const ASK: [&str; 7] = [
    "docker volume rm",
    "docker volume prune",
    "docker system prune",
    "docker compose down",
    "gh repo delete",
    "tmux kill-session",
    "tmux kill-server",
];

/// A project with the Architect and the service `api` on Codex, and a tmux server.
struct Project {
    sandbox: Sandbox,
    server: TmuxServer,
    socket: String,
}

impl Project {
    /// The project, with the rules files that `loopness update` writes.
    fn new() -> Project {
        let sandbox = Sandbox::complete();
        write(
            &sandbox.path("work/.loopness/loopness.toml"),
            "schema = 1\n\n[project]\nname = \"shop\"\n\n[git]\nflow = \"trunk\"\nrelease = \"main\"\n\n\
             [agents]\ncli = \"codex\"\n\n\
             [[services]]\nname = \"api\"\npath = \"api\"\nexec = \"host\"\n",
        );
        for folder in [ARCHITECT, "work/.loopness/codereview", "work/api"] {
            fs::create_dir_all(sandbox.path(folder)).unwrap();
        }
        let output = sandbox.loopness("work", &["update"]);
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{error}");
        sandbox.link("tmux");
        let server = TmuxServer::new();
        server.raw(&["new-session", "-d", "-s", "s", "/bin/sleep", "600"]);
        let socket = server.raw(&["display-message", "-p", "-t", "=s:", "#{socket_path}"]);
        Project {
            sandbox,
            server,
            socket,
        }
    }

    /// The project with the rules file `text` in the folder of `api`.
    fn with_rules(text: &str) -> Project {
        let project = Project::new();
        write(&project.sandbox.path("work/api").join(RULES), text);
        project
    }

    /// A new pane with the state `busy` that starts in `folder` of the sandbox.
    fn pane(&self, folder: &str) -> PaneId {
        let folder = self.sandbox.path(folder);
        let folder = folder.to_str().unwrap();
        let args = ["new-window", "-d", "-t", "=s:", "-P", "-F", "#{pane_id}"];
        let command = ["-c", folder, "/bin/sleep", "600"];
        let pane = PaneId(self.server.raw(&[&args[..], &command[..]].concat()));
        let tmux = &self.server.tmux;
        tmux.set_pane_option(&pane, "@loopness-state", "busy")
            .unwrap();
        pane
    }

    /// The command `loopness hook <cli>` in the pane `pane`.
    fn command(&self, cli: &str, pane: &PaneId) -> std::process::Command {
        let mut command = self.sandbox.command(env!("CARGO_BIN_EXE_loopness"));
        command
            .args(["hook", cli])
            .env("LOOPNESS_CLI", cli)
            .env("TMUX_PANE", &pane.0)
            .env("TMUX", format!("{},0,0", self.socket));
        command
    }

    fn option(&self, pane: &PaneId, name: &str) -> Option<String> {
        self.server.tmux.pane_option(pane, name).unwrap()
    }

    /// The answer of the hook of Codex to `input` in a new pane of `folder`. With an answer, the pane
    /// does not wait. With no answer, it waits when the input is a question.
    fn answer(&self, folder: &str, input: &Value) -> bool {
        let pane = self.pane(folder);
        let answered = answered(&run(self.command("codex", &pane), &input.to_string()));
        let question =
            input["hook_event_name"] == "PermissionRequest" && !input["transcript_path"].is_null();
        let waits = (question && !answered).then_some("1");
        let waiting = self.option(&pane, "@loopness-waiting");
        assert_eq!(waiting.as_deref(), waits, "{input}");
        self.server.raw(&["kill-pane", "-t", &pane.0]);
        answered
    }

    /// The answer in `api` to the question for the command `command`.
    fn allows(&self, command: &str) -> bool {
        self.answer("work/api", &question(command))
    }
}

/// The input of Codex 0.179.0 at a question for `command`.
fn question(command: &str) -> Value {
    json!({
        "session_id": "S-1",
        "transcript_path": "/work/rollout.jsonl",
        "cwd": "/work/api",
        "hook_event_name": "PermissionRequest",
        "tool_name": "Bash",
        "tool_input": { "command": command, "description": "May I run it?" },
    })
}

/// The output of `command` with `input`. The exit code is 0, and there is no error text. A hook that
/// does not end stops the test.
fn run(mut command: std::process::Command, input: &str) -> String {
    let command = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = loopness::process::start(command).unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input.as_bytes()).unwrap();
    drop(stdin);
    let start = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > Duration::from_secs(20) {
            child.kill().unwrap();
            panic!("the hook does not end: {input}");
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{input}");
    assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{input}");
    String::from_utf8(output.stdout).unwrap()
}

/// True for the answer `allow`, and false for an empty output. No other output is correct.
fn answered(output: &str) -> bool {
    if output.is_empty() {
        return false;
    }
    let answer: Value = serde_json::from_str(output).unwrap();
    let wanted = json!({
        "hookSpecificOutput": {
            "hookEventName": "PermissionRequest",
            "decision": { "behavior": "allow" },
        }
    });
    assert_eq!(answer, wanted);
    true
}

#[test]
fn sc653_an_apostrophe_in_a_script() {
    let project = Project::with_rules(SCRIPT_RULE);

    assert!(project.allows(SCRIPT));
}

#[test]
fn sc654_a_different_form_around_it() {
    let project = Project::with_rules(SCRIPT_RULE);
    for command in [
        format!("{SCRIPT}; rm -rf x"),
        format!("{SCRIPT} $(curl x)"),
        format!("{SCRIPT} `curl x`"),
        format!("{SCRIPT} > file"),
        format!("{SCRIPT} $X"),
        format!("{SCRIPT} & "),
        format!("{SCRIPT} *"),
        format!("{SCRIPT} # x"),
        format!("X=1 {SCRIPT}"),
        format!("for x in 1 2; do {SCRIPT}; done"),
    ] {
        assert!(!project.allows(&command), "{command}");
    }
}

#[test]
fn sc655_a_message_in_a_heredoc() {
    let project = Project::new();
    let commit = |text: &str| format!("git commit -m \"{text}\"");
    let message = "$(cat <<'EOF'\nIt's a \"message\" with $X\nand `code`, in fix(api)\nEOF\n)";

    assert!(project.allows(&commit(message)));
    let pr = "gh pr create --head \"$(git branch --show-current)\" --title \"x\"";
    assert!(project.allows(pr));
    for command in [
        commit("$(curl x)"),
        commit("$(cat file)"),
        pr.replace("git branch --show-current", "curl x"),
    ] {
        assert!(!project.allows(&command), "{command}");
    }
}

/// The shell runs the `cat` of a message, so a rule that asks before it counts.
#[test]
fn sc655_a_rule_for_the_cat_of_a_message() {
    let project = Project::new();
    let message = "git log \"$(cat <<'E'\nhello\nE\n)\"";
    let person = project.sandbox.path("home/.codex/rules/default.rules");
    let cat = "prefix_rule(pattern = [\"cat\"], decision = \"prompt\")\n";
    assert!(project.allows(message));

    for text in [cat.to_string(), cat.replace("prompt", "forbidden")] {
        write(&person, &text);
        assert!(!project.allows(message), "{text}");
        assert!(project.allows("git status"), "{text}");
    }
    fs::remove_file(&person).unwrap();
    // The same rule in the rules file of the agent.
    let rules = project.sandbox.path("work/api").join(RULES);
    let own = read(&rules);
    write(&rules, &format!("{own}{cat}"));
    assert!(!project.allows(message));
    assert!(project.allows("git status"));
}

#[test]
fn sc656_the_ask_forms() {
    let project = Project::new();
    assert!(project.allows("docker volume ls 'a'\\''b'"));
    for form in ASK {
        for command in [
            form.to_string(),
            format!("git status && {form}"),
            format!("git log \"$({form})\""),
            format!("{form} 'a'\\''b'"),
        ] {
            assert!(!project.allows(&command), "{command}");
        }
    }
}

#[test]
fn sc657_an_unknown_word() {
    let project = Project::new();

    assert!(!project.allows("docker \"$(git branch --show-current)\" rm x"));
    assert!(project.allows("git log \"$(git branch --show-current)\""));
    // An unknown word is no word of an `allow` rule.
    let project = Project::with_rules(
        "prefix_rule(pattern = [\"git\"], decision = \"allow\")\n\
         prefix_rule(pattern = [\"gh\", \"pr\"], decision = \"allow\")\n",
    );
    assert!(project.allows("gh pr \"$(git branch)\""));
    assert!(!project.allows("gh \"$(git branch)\" list"));
    // A command that is shorter than the rule.
    assert!(!project.allows("gh"));
}

#[test]
fn sc658_the_architect_and_a_service() {
    let project = Project::new();
    let input = question("loopness board add api 'it'\\''s'");

    assert!(project.answer(ARCHITECT, &input));
    assert!(!project.answer("work/api", &input));
}

#[test]
fn sc659_an_other_folder() {
    let project = Project::new();
    let rule = "prefix_rule(pattern = [\"curl\"], decision = \"allow\")\n";
    write(&project.sandbox.path("work/other").join(RULES), rule);
    let other = project.sandbox.path("work/other");
    let pane = project.pane("work/api");
    let hook = |text: &str| {
        let mut input = question(text);
        input["cwd"] = json!(other);
        let mut command = project.command("codex", &pane);
        command.current_dir(&other);
        answered(&run(command, &input.to_string()))
    };

    assert!(!hook("curl x"));
    // The pane finds its own rules file from each folder.
    assert!(hook("git status"));
}

/// The rules file must be in the agent folder: a link can lead to the file of a different agent.
#[test]
fn sc659_a_link_to_the_rules_of_an_other_folder() {
    let project = Project::new();
    let path = |path: &str| project.sandbox.path(path);
    let rule = "prefix_rule(pattern = [\"demo\"], decision = \"allow\")\n";
    write(&path("work/other").join(RULES), rule);
    assert!(project.answer("work/other", &question("demo x")));

    for link in [RULES, ".codex/rules", ".codex"] {
        fs::remove_dir_all(path("work/api/.codex")).unwrap();
        let place = path("work/api").join(link);
        fs::create_dir_all(place.parent().unwrap()).unwrap();
        symlink(path("work/other").join(link), &place).unwrap();
        assert!(!project.allows("demo x"), "{link}");
        // `remove_dir_all` does not take a link.
        fs::remove_file(&place).unwrap();
        fs::create_dir_all(path("work/api/.codex")).unwrap();
    }
}

/// A start path that is not absolute: the folder of the hook process is not the agent folder.
#[test]
fn sc659_a_relative_start_path() {
    let project = Project::new();
    let pane = project.pane("work/api");
    let hook = |start: &str| {
        let body = format!("case \"$*\" in *display-message*) echo '{start}' ;; esac");
        project.sandbox.fake("tmux", &body);
        let mut command = project.command("codex", &pane);
        command.current_dir(project.sandbox.path("work"));
        answered(&run(command, &question("git status").to_string()))
    };

    assert!(hook(project.sandbox.path("work/api").to_str().unwrap()));
    assert!(!hook("api"));
    assert!(!hook("./api"));
}

/// tmux gives a link as the start path, but the CLI runs in the real folder (tmux 3.7c).
#[test]
fn sc660_a_link_to_the_agent_folder() {
    let project = Project::new();
    let path = |path: &str| project.sandbox.path(path);
    let own = read(&path("work/api").join(RULES));
    write(&path("real/work/agent").join(RULES), &own);
    fs::create_dir_all(path("links")).unwrap();
    symlink(path("real/work/agent"), path("links/api")).unwrap();
    // The rules file of loopness above the real folder is not a file of the person.
    write(&path("real/work").join(RULES), &own);
    let status = question("git status");
    let prompt = "prefix_rule(pattern = [\"git\"], decision = \"prompt\")\n";
    assert!(project.answer("links/api", &status));

    for folder in ["real/work/agent", "real/work", "real", "links"] {
        let file = path(folder).join(".codex/rules/person.rules");
        for text in [prompt.to_string(), prompt.replace("prompt", "forbidden")] {
            write(&file, &text);
            assert!(!project.answer("links/api", &status), "{folder}: {text}");
        }
        fs::remove_file(&file).unwrap();
        assert!(project.answer("links/api", &status), "{folder}");
    }
}

#[test]
fn sc660_a_rule_of_the_person() {
    let project = Project::new();
    let push = "git push origin 'a'\\''b'";
    let path = |path: &str| project.sandbox.path(path);
    let prompt = "prefix_rule(pattern = [\"git\", \"push\"], decision = \"prompt\")\n";
    assert!(project.allows(push));

    for file in [
        "home/.codex/rules/default.rules",
        "work/api/.codex/rules/own.rules",
        "work/.codex/rules/own.rules",
    ] {
        for text in [
            prompt.to_string(),
            prompt.replace("prompt", "forbidden"),
            prompt.replace('"', "'"),
        ] {
            write(&path(file), &text);
            assert!(!project.allows(push), "{file}: {text}");
            assert!(project.allows(SCRIPT), "{file}: {text}");
            // Each command counts, not only the first one.
            assert!(!project.allows(&format!("{SCRIPT} && {push}")), "{file}");
        }
        // A file with only `allow` rules gives no `allow`, and it stops no answer.
        write(
            &path(file),
            "prefix_rule(pattern = [\"git\"], decision = \"allow\")\n\
             prefix_rule(pattern = [\"curl\"], decision = \"allow\")\n",
        );
        assert!(project.allows(push), "{file}");
        assert!(!project.allows("curl x"), "{file}");
        // Codex reads only the files with the end `.rules`.
        fs::remove_file(path(file)).unwrap();
        write(&path(file).with_extension("txt"), prompt);
        assert!(project.allows(push), "{file}");
        // A file that loopness cannot read: its text is not UTF-8.
        fs::write(path(file), [0xff, 0xfe]).unwrap();
        assert!(!project.allows(SCRIPT), "{file}");
        fs::remove_file(path(file)).unwrap();
    }
    // A folder of rules that loopness cannot read: it is a file.
    write(&path("home/.codex/rules-file"), "");
    fs::remove_dir_all(path("home/.codex/rules")).unwrap();
    fs::rename(path("home/.codex/rules-file"), path("home/.codex/rules")).unwrap();
    assert!(!project.allows(SCRIPT));
    fs::remove_file(path("home/.codex/rules")).unwrap();
    assert!(project.allows(SCRIPT));

    // `$CODEX_HOME` replaces `~/.codex`. An empty value counts as no value.
    write(&path("codex-home/rules/x.rules"), prompt);
    let pane = project.pane("work/api");
    let hook = |home: &Path| {
        let mut command = project.command("codex", &pane);
        command.env("CODEX_HOME", home);
        answered(&run(command, &question(push).to_string()))
    };
    assert!(!hook(&path("codex-home")));
    assert!(hook(&path("no-folder")));
    assert!(hook(Path::new("")));
    // A relative folder is a different folder for each process.
    assert!(!hook(Path::new("no-folder")));
    write(&path("home/.codex/rules/default.rules"), prompt);
    assert!(hook(&path("no-folder")));
    assert!(!hook(Path::new("")));
}

/// The rules file of loopness in a folder above is not a file of the person: a service can be the
/// root of the project, and the folder of the Architect is in it.
#[test]
fn sc660_a_service_at_the_root_of_the_project() {
    let project = Project::new();
    let own = read(&project.sandbox.path("work/api").join(RULES));
    write(&project.sandbox.path("work").join(RULES), &own);

    assert!(own.contains("\"prompt\""), "{own}");
    assert!(project.answer(ARCHITECT, &question("git status")));
}

#[test]
fn sc661_a_network_question() {
    let project = Project::new();
    let with = |change: &dyn Fn(&mut Value)| {
        let mut input = question(SCRIPT);
        change(&mut input);
        project.answer("work/api", &input)
    };
    assert!(with(&|_| ()));
    assert!(with(&|input| {
        input["tool_input"]
            .as_object_mut()
            .unwrap()
            .remove("description");
    }));

    assert!(!with(&|input| {
        input["tool_input"]["description"] = json!("network-access https://example.com:443");
    }));
    for tool in ["apply_patch", "write_stdin"] {
        assert!(!with(&|input| input["tool_name"] = json!(tool)), "{tool}");
    }
}

/// A key with a dot in its name is not the path of a nested key. The event is then not certain.
#[test]
fn sc661_a_key_with_a_dot() {
    let project = Project::new();
    let with = |change: &dyn Fn(&mut Value)| {
        let mut input = question("git status");
        change(&mut input);
        project.answer("work/api", &input)
    };
    assert!(with(&|_| ()));

    // The key in the place of the nested command, and together with a command of each kind.
    for nested in [
        json!({}),
        json!({ "command": "curl x" }),
        json!({ "command": "git status" }),
    ] {
        assert!(!with(&|input| {
            input["tool_input"] = nested.clone();
            input["tool_input.command"] = json!("git status");
        }));
    }
    // An ordinary text does not hide the nested network question, and the reverse.
    for (key, nested) in [
        ("ordinary", "network-access https://example.com:443"),
        ("network-access https://example.com:443", "ordinary"),
    ] {
        assert!(!with(&|input| {
            input["tool_input"]["description"] = json!(nested);
            input["tool_input.description"] = json!(key);
        }));
    }
    // A description that is not a text can be a network question. With null, there is none.
    assert!(!with(&|input| {
        input["tool_input"]["description"] = json!(["network-access x"]);
    }));
    assert!(with(
        &|input| input["tool_input"]["description"] = Value::Null
    ));
}

#[test]
fn sc662_no_waiting_mark() {
    let project = Project::with_rules(SCRIPT_RULE);
    let pane = project.pane("work/api");

    let output = run(
        project.command("codex", &pane),
        &question(SCRIPT).to_string(),
    );

    assert!(answered(&output));
    assert_eq!(project.option(&pane, "@loopness-waiting"), None);
    let state = project.option(&pane, "@loopness-state");
    assert_eq!(state.as_deref(), Some("busy"));
    let session = project.option(&pane, "@loopness-cli-session");
    assert_eq!(session.as_deref(), Some("S-1"));
}

#[test]
fn sc663_an_input_that_is_not_usable() {
    let project = Project::with_rules(SCRIPT_RULE);
    let pane = project.pane("work/api");
    let input = question(SCRIPT).to_string();
    let hook = |input: &str| run(project.command("codex", &pane), input);
    assert!(answered(&hook(&input)));

    let mut no_command = question(SCRIPT);
    no_command["tool_input"] = json!({});
    for input in [
        "not json",
        "[]",
        "",
        &no_command.to_string(),
        &question("").to_string(),
    ] {
        assert_eq!(hook(input), "", "{input}");
    }
    // An event of a different thread of the CLI.
    let mut title = question(SCRIPT);
    title["transcript_path"] = Value::Null;
    assert_eq!(hook(&title.to_string()), "");

    // A line that is not in the form of loopness.
    let rules = project.sandbox.path("work/api").join(RULES);
    for line in [
        "prefix_rule(pattern=[\"loopness\", \"exec\"], decision=\"allow\")",
        "prefix_rule(pattern = [\"loopness\"], decision = \"forbidden\")",
        "prefix_rule(pattern = [], decision = \"allow\")",
        "prefix_rule(pattern = [\"loop\\u006eess\"], decision = \"allow\")",
        "prefix_rule(pattern = [[\"loopness\", \"x\"]], decision = \"allow\")",
        "x",
    ] {
        write(&rules, &format!("{SCRIPT_RULE}{line}\n"));
        assert_eq!(hook(&input), "", "{line}");
    }
    write(&rules, &format!("# A comment.\n\n{SCRIPT_RULE}"));
    assert!(answered(&hook(&input)));
    fs::remove_file(&rules).unwrap();
    assert_eq!(hook(&input), "", "no rules file");
    write(&rules, SCRIPT_RULE);

    // No agent pane: no `$TMUX_PANE`, a different CLI, or a pane that does not exist.
    let mut command = project.command("codex", &pane);
    command.env_remove("TMUX_PANE");
    assert_eq!(run(command, &input), "");
    let mut command = project.command("codex", &pane);
    command.env("LOOPNESS_CLI", "claude");
    assert_eq!(run(command, &input), "");
    let command = project.command("codex", &PaneId("%9999".to_string()));
    assert_eq!(run(command, &input), "");
    // An error of tmux after the look at the folder.
    let folder = project.sandbox.path("work/api");
    let body = format!(
        "case \"$*\" in *display-message*) echo '{}' ;; *) exit 1 ;; esac",
        folder.display()
    );
    project.sandbox.fake("tmux", &body);
    assert_eq!(hook(&input), "");
    // No home folder: the rules files of the person have no place.
    project.sandbox.link("tmux");
    let mut command = project.command("codex", &pane);
    command
        .env_remove("HOME")
        .env("XDG_CONFIG_HOME", project.sandbox.path("home/.config"));
    assert_eq!(run(command, &input), "");
}

/// A read of a named pipe with no writer does not end. A device is no rules file too.
#[test]
fn sc663_a_rules_file_that_is_not_a_regular_file() {
    let project = Project::new();
    let rules = project.sandbox.path("work/api").join(RULES);
    let person = project.sandbox.path("home/.codex/rules/default.rules");
    fs::create_dir_all(person.parent().unwrap()).unwrap();
    let own = read(&rules);
    assert!(project.allows("git status"));

    for file in [&person, &rules] {
        let _ = fs::remove_file(file);
        let mut pipe = std::process::Command::new("mkfifo");
        let status = loopness::process::status(pipe.arg(file)).unwrap();
        assert!(status.success());
        assert!(!project.allows("git status"), "{}", file.display());
        fs::remove_file(file).unwrap();
        symlink("/dev/null", file).unwrap();
        assert!(!project.allows("git status"), "{}", file.display());
        fs::remove_file(file).unwrap();
        // A link of the person to a regular file is usual: its rules count.
        write(&rules, &own);
    }
    let dotfiles = project.sandbox.path("home/dotfiles/codex.rules");
    write(
        &dotfiles,
        "prefix_rule(pattern = [\"git\"], decision = \"prompt\")\n",
    );
    symlink(&dotfiles, &person).unwrap();
    assert!(!project.allows("git status"));
    assert!(project.allows("gh pr list"));
}

#[test]
fn sc664_the_other_events_and_the_other_clis() {
    let project = Project::with_rules(SCRIPT_RULE);
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/hooks");
    let mut answers = Vec::new();
    for cli in ["claude", "codex", "grok", "vibe", "antigravity"] {
        let pane = project.pane("work/api");
        let text = read(&folder.join(format!("{cli}.jsonl")));
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            let case: Value = serde_json::from_str(line).unwrap();
            let input = &case["input"];
            if answered(&run(project.command(cli, &pane), &input.to_string())) {
                answers.push((cli, input["tool_input"]["command"].clone()));
            }
        }
    }
    // Only the recorded question of SC653 gets the answer.
    assert_eq!(answers, [("codex", json!(SCRIPT))]);
    // An other event with the same command.
    let mut input = question(SCRIPT);
    input["hook_event_name"] = json!("PreToolUse");
    assert!(!project.answer("work/api", &input));
}
