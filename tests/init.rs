//! The scenarios of `docs/scenarios/init.md`.
#![cfg(unix)]

mod common;

use common::{GH_SIGNED_IN, GH_SIGNED_OUT, Mode, Sandbox, TmuxServer, read, wait_for, write};
use loopness::config::{self, Exec, Flow, Host, Ship, Vcs};
use loopness::mux::{Mux, PaneId};
use loopness::process;
use std::process::{Command, Output};

/// Run `loopness init` in `work`, with the answers file `answers` if it is not empty.
fn init(sandbox: &Sandbox, answers: &str) -> Output {
    if answers.is_empty() {
        return sandbox.loopness("work", &["init"]);
    }
    write(&sandbox.path("answers.toml"), answers);
    let path = sandbox.path("answers.toml");
    sandbox.loopness("work", &["init", "--answers", path.to_str().unwrap()])
}

/// The standard output of a run that must work.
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

#[test]
fn sc350_the_errors_and_notes_of_init() {
    let sandbox = Sandbox::complete();
    sandbox.repository("work/api");
    let fails = |answers: &str, text: &str| {
        let output = init(&sandbox, answers);
        assert!(!output.status.success(), "{answers}");
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(error.contains(text), "{answers}: {error}");
    };
    // An answers file that does not exist, and one that is not valid.
    let missing = sandbox.path("missing.toml");
    let output = sandbox.loopness("work", &["init", "--answers", missing.to_str().unwrap()]);
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("cannot read"), "{error}");
    fails("not = [valid", "is not a valid answers file");
    // A new service that is not valid: the error tells the 2 formats.
    for item in [
        "{ name = \"new\", github = \"secret\" }",
        "{ name = \"new\", visibility = \"public\" }",
        "{ github = \"no\" }",
        "7",
    ] {
        fails(
            &format!("[init]\nnew_services = [{item}]\n"),
            "give a name, or a table with `name` and `github` (\"no\", \"private\" or \"public\")",
        );
    }
    // A CLI that the catalog does not have.
    fails(
        "[agents]\ncli = \"nothing\"\n",
        "[agents] cli: `nothing` is not in the CLI catalog. The CLIs: ",
    );
    // A new service in a folder that exists, and a new service with no git.
    fails(
        "[init]\nnew_services = [\"api\"]\n",
        "the folder api exists: give it as a service, not as a new service",
    );
    std::fs::remove_file(sandbox.path("bin/git")).unwrap();
    fails(
        "[init]\nnew_services = [\"billing\"]\n",
        "a new service needs git, and git is not on the PATH",
    );
    sandbox.link("git");
    // A new service with no GitHub repository, with gh signed in to `octo`.
    sandbox.fake("gh", GH_SIGNED_IN);
    let text = success(&init(&sandbox, "[init]\nnew_services = [\"billing\"]\n"));
    assert!(
        text.contains("billing: a new folder with git init"),
        "{text}"
    );
    assert!(!text.contains("octo/billing"), "{text}");

    // A release branch that is empty in the config: with no terminal, the answer is `(none)`.
    let path = sandbox.path("work/.loopness/loopness.toml");
    let config = read(&path);
    write(
        &path,
        &config.replace("release = \"main\"", "release = \"\""),
    );
    let text = success(&init(&sandbox, ""));
    assert!(text.contains("  ? Release branch? (none)\n"), "{text}");
    write(&path, &config);

    // The notes of gh: not signed in, and an error.
    sandbox.fake("gh", GH_SIGNED_OUT);
    let text = success(&init(&sandbox, ""));
    assert!(text.contains("GitHub: gh is not signed in"), "{text}");
    sandbox.fake(
        "gh",
        "case \"$*\" in --version) printf 'gh version 2.100.0\\n' ;; *) printf 'network down\\n' >&2; exit 1 ;; esac",
    );
    let text = success(&init(&sandbox, ""));
    assert!(text.contains("GitHub: gh failed: "), "{text}");
    sandbox.remove("gh");

    // The installs: 1 that works and puts its program on the PATH, 1 that fails, and 1 with no sh.
    sandbox.remove("tmux");
    let real = loopness::detect::program::find("tmux").expect("tmux");
    sandbox.fake(
        "brew",
        &format!(
            "/bin/ln -sf '{}' '{}'",
            real.display(),
            sandbox.path("bin/tmux").display()
        ),
    );
    let text = success(&init(&sandbox, "[init]\ninstall = [\"tmux\"]\n"));
    assert!(text.contains("  ok    tmux: brew install tmux\n"), "{text}");
    sandbox.remove("tmux");
    sandbox.fake("brew", "exit 3");
    let text = success(&init(&sandbox, "[init]\ninstall = [\"tmux\"]\n"));
    assert!(text.contains("`brew install tmux` failed"), "{text}");
    std::fs::remove_file(sandbox.path("bin/sh")).unwrap();
    let text = success(&init(&sandbox, "[init]\ninstall = [\"tmux\"]\n"));
    sandbox.link("sh");
    assert!(
        text.contains("cannot start sh for `brew install tmux`"),
        "{text}"
    );
    sandbox.link("tmux");

    // A root that init cannot read, and `init --done` with no folder for its mark.
    let root = sandbox.path("work");
    let mode = Mode::set(&root, 0o300, 0o755);
    let output = init(&sandbox, "");
    drop(mode);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("cannot read"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    write(&sandbox.path("work/.loopness/state"), "a file\n");
    let output = sandbox.loopness_as("work", "architect", &["init", "--done"]);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("cannot make the folder"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn sc49_init_with_an_answers_file() {
    let sandbox = Sandbox::complete();
    sandbox.repository("work/api");

    success(&init(&sandbox, "[project]\nname = \"shop\"\n"));

    let config = config::load(&sandbox.path("work")).expect("a valid config");
    assert_eq!(config.project.name, "shop");
    let names: Vec<_> = config.services.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["api"]);
    let ignore = read(&sandbox.path("work/.loopness/.gitignore"));
    assert!(
        ignore.lines().any(|l| l == "state/") && ignore.lines().any(|l| l == "works/"),
        "{ignore}"
    );
    let lock = loopness::config::lock::Lock::load(&sandbox.path("work")).unwrap();
    assert_eq!(
        lock.files[".loopness/.gitignore"],
        loopness::config::lock::hash(ignore.as_bytes())
    );
    assert!(sandbox.path("work/.loopness/the-architect").is_dir());
    assert!(sandbox.path("work/.loopness/codereview").is_dir());
    let registry = read(&sandbox.path("home/.config/loopness/projects.toml"));
    assert!(registry.contains("name = \"shop\""), "{registry}");

    let sandbox = Sandbox::complete();
    success(&init(&sandbox, "[agents]\ncli = \"vibe\"\n"));
    for folder in ["the-architect", "codereview"] {
        let hooks = read(&sandbox.path(&format!("work/.loopness/{folder}/.vibe/hooks.toml")));
        assert!(hooks.contains("loopness hook vibe"), "{folder}: {hooks}");
    }
}

#[test]
fn sc50_a_dry_run() {
    let sandbox = Sandbox::complete();
    sandbox.repository("work/api");
    sandbox.remove("tmux");
    sandbox.recorder("brew", "exit 0");
    sandbox.recorder("gh", &gh_with_repo_create(0));
    write(
        &sandbox.path("answers.toml"),
        "[init]\ninstall = [\"tmux\"]\nnew_services = [\"billing\"]\ngithub = true\n",
    );
    let answers = sandbox.path("answers.toml");

    let text = success(&sandbox.loopness(
        "work",
        &["init", "--answers", answers.to_str().unwrap(), "--dry-run"],
    ));

    let plan = text
        .split("\nPlan\n")
        .nth(1)
        .unwrap_or_else(|| panic!("no plan in:\n{text}"));
    for words in [
        ["install", "tmux:"],
        ["config", ".loopness/loopness.toml"],
        ["add", ".loopness/.gitignore"],
        ["folder", ".loopness/the-architect"],
        ["folder", ".loopness/codereview"],
        ["service", "billing:"],
        ["GitHub", "octo/billing"],
        ["registry", "work:"],
    ] {
        assert!(
            plan.lines().any(|l| l.split_whitespace().take(2).eq(words)),
            "no {words:?} in:\n{plan}"
        );
    }
    assert!(!sandbox.path("work/.loopness").exists());
    assert!(!sandbox.path("work/billing").exists());
    assert!(!sandbox.path("home/.config/loopness/projects.toml").exists());
    assert!(
        sandbox.calls("brew").is_empty(),
        "{:?}",
        sandbox.calls("brew")
    );
    assert!(
        !sandbox
            .calls("gh")
            .iter()
            .any(|call| call.starts_with("repo create")),
        "{:?}",
        sandbox.calls("gh")
    );
}

#[test]
fn sc51_the_services_that_init_finds() {
    let sandbox = Sandbox::complete();
    sandbox.repository("work");
    for folder in ["work/api", "work/web", "work/.cache"] {
        sandbox.repository(folder);
    }
    std::fs::create_dir_all(sandbox.path("work/docs")).unwrap();

    let text = success(&init(&sandbox, ""));

    let config = config::load(&sandbox.path("work")).unwrap();
    let paths: Vec<_> = config.services.iter().map(|s| s.path_text()).collect();
    assert_eq!(paths, [".", "api", "web"]);
    assert!(
        !text.contains("Add a folder as a service?") && !text.contains("Make a new service?"),
        "{text}"
    );
}

#[test]
fn sc52_a_new_service() {
    let sandbox = Sandbox::complete();
    sandbox.recorder(
        "gh",
        &GH_SIGNED_IN.replace(
            "  *) exit 1 ;;",
            "  \"repo create\"*) exit 0 ;;\n  *) exit 1 ;;",
        ),
    );

    success(&init(
        &sandbox,
        "[git]\nrelease = \"main\"\n\n[init]\nnew_services = [\"billing\"]\ngithub = true\nvisibility = \"private\"\n",
    ));

    let head = process::output(std::process::Command::new(sandbox.path("bin/git")).args([
        "-C",
        sandbox.path("work/billing").to_str().unwrap(),
        "symbolic-ref",
        "HEAD",
    ]))
    .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&head.stdout).trim(),
        "refs/heads/main"
    );
    let create = format!(
        "repo create octo/billing --private --source {} --remote origin",
        sandbox.real("work").join("billing").display()
    );
    let calls = sandbox.calls("gh");
    assert!(calls.contains(&create), "no `{create}` in {calls:?}");
    let config = config::load(&sandbox.path("work")).unwrap();
    assert!(config.service("billing").is_some());
}

#[test]
fn sc53_the_exec_mode_of_a_service_with_docker() {
    let sandbox = Sandbox::complete();
    sandbox.repository("work/api");
    sandbox.repository("work/worker");
    write(&sandbox.path("work/api/compose.yaml"), "services: {}\n");
    write(&sandbox.path("work/worker/Dockerfile"), "FROM alpine\n");

    success(&init(&sandbox, ""));

    let config = config::load(&sandbox.path("work")).unwrap();
    let api = config.service("api").unwrap();
    assert_eq!(
        (api.exec, api.container.as_deref()),
        (Exec::ComposeRun, Some("api"))
    );
    let worker = config.service("worker").unwrap();
    assert_eq!(
        (worker.exec, worker.container.as_deref()),
        (Exec::DockerExec, Some("worker"))
    );
}

#[test]
fn sc54_the_integration_flow() {
    let sandbox = Sandbox::complete();

    success(&init(
        &sandbox,
        "[git]\nflow = \"integration\"\nintegration = \"develop\"\nrelease = \"main\"\n",
    ));

    let git = config::load(&sandbox.path("work")).unwrap().git;
    assert_eq!(git.flow, Flow::Integration);
    assert_eq!(git.integration.as_deref(), Some("develop"));
    assert_eq!(git.release, "main");
}

#[test]
fn sc55_the_github_owner() {
    let sandbox = Sandbox::complete();
    sandbox.fake("gh", GH_SIGNED_IN);

    success(&init(&sandbox, ""));
    let config = config::load(&sandbox.path("work")).unwrap();
    assert_eq!(
        config.vcs,
        Some(Vcs {
            host: Host::Github,
            owner: "octo".into()
        })
    );

    let sandbox = Sandbox::complete();
    success(&init(&sandbox, ""));
    assert_eq!(config::load(&sandbox.path("work")).unwrap().vcs, None);

    // With no terminal, the output shows each part with its questions, their options and the answers.
    let sandbox = Sandbox::complete();
    sandbox.fake("gh", GH_SIGNED_IN);
    let text = success(&init(&sandbox, ""));
    assert!(
        text.contains("\nProject\n  ? Project name? work\n"),
        "{text}"
    );
    let options = "      1. octo\n      2. org-a\n      3. org-b\n";
    let owner = format!("{options}  ? GitHub owner of a new repository? octo\n");
    assert!(text.contains(&owner), "{text}");
}

#[test]
fn sc56_the_ai_agent_cli() {
    let sandbox = Sandbox::complete();
    sandbox.remove("claude");
    sandbox.fake("vibe", "printf 'vibe 3.1.5\\n'");
    sandbox.fake("codex", "printf 'codex-cli 0.172.0\\n'");

    success(&init(&sandbox, ""));
    assert_eq!(
        config::load(&sandbox.path("work")).unwrap().agents.cli,
        "codex"
    );

    let sandbox = Sandbox::complete();
    sandbox.remove("claude");
    let text = success(&init(&sandbox, ""));
    assert_eq!(
        config::load(&sandbox.path("work")).unwrap().agents.cli,
        "claude"
    );
    assert!(text.contains("No AI agent CLI is on the PATH."), "{text}");

    // Codex on the PATH, and the install of Claude Code in the answers file.
    let sandbox = Sandbox::complete();
    sandbox.remove("claude");
    sandbox.fake("codex", "printf 'codex-cli 0.172.0\\n'");
    sandbox.recorder("curl", "exit 0");
    sandbox.fake("bash", "exit 0");
    let text = success(&init(&sandbox, "[init]\ninstall = [\"claude\"]\n"));
    assert_eq!(
        sandbox.calls("curl"),
        ["-fsSL https://claude.ai/install.sh"]
    );
    assert!(
        text.contains("  ok    Claude Code: curl -fsSL https://claude.ai/install.sh | bash\n"),
        "{text}"
    );
    assert_eq!(
        config::load(&sandbox.path("work")).unwrap().agents.cli,
        "claude"
    );
}

#[test]
fn sc57_an_install() {
    let sandbox = Sandbox::complete();
    sandbox.remove("tmux");
    sandbox.recorder("brew", "exit 0");

    success(&init(&sandbox, "[init]\ninstall = [\"tmux\"]\n"));
    assert_eq!(sandbox.calls("brew"), ["install tmux"]);

    let sandbox = Sandbox::complete();
    sandbox.remove("tmux");
    sandbox.recorder("brew", "exit 0");
    let text = success(&init(&sandbox, "[project]\nname = \"shop\"\n"));
    assert!(
        sandbox.calls("brew").is_empty(),
        "{:?}",
        sandbox.calls("brew")
    );
    assert!(text.contains("`brew install tmux`"), "{text}");
}

#[test]
fn sc58_init_again() {
    let sandbox = Sandbox::complete();
    sandbox.remove("claude");
    sandbox.fake("codex", "printf 'codex-cli 0.172.0\\n'");
    sandbox.fake("gh", GH_SIGNED_IN);
    let path = sandbox.path("work/.loopness/loopness.toml");
    write(
        &path,
        "schema = 1\n\n[project]\nname = \"shop\"\n\n[git]\nflow = \"integration\"\nrelease = \"main\"\n\
         integration = \"develop\"\n\n[vcs]\nhost = \"github\"\nowner = \"acme\"\n\n\
         # Ask the team before a change.\n[agents]\ncli = \"claude\"\n\n\
         [[services]]\nname = \"api\" # the public API\npath = \"api\"\nexec = \"host\"\n\n\
         [services.checks]\ntests = \"cargo test\"\n",
    );

    success(&sandbox.loopness("work", &["init"]));

    let after = read(&path);
    assert!(
        after.contains("# Ask the team before a change.\n[agents]"),
        "{after}"
    );
    assert!(after.contains("name = \"api\" # the public API"), "{after}");
    assert!(
        after.contains("[services.checks]\ntests = \"cargo test\""),
        "{after}"
    );
    let config = config::load(&sandbox.path("work")).unwrap();
    assert_eq!(config.git.flow, Flow::Integration);
    assert_eq!(config.agents.cli, "claude");
    assert_eq!(config.vcs.map(|vcs| vcs.owner).as_deref(), Some("acme"));
    let names: Vec<_> = config.services.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["api"]);
}

/// Type `keys` into the pane: names of keys and texts, with a space between them. `BSpace*4` is 4
/// times the same key.
fn type_keys(server: &TmuxServer, pane: &PaneId, keys: &str) {
    const NAMES: [&str; 10] = [
        "Enter", "Up", "Down", "Left", "Right", "Space", "BSpace", "Tab", "BTab", "C-c",
    ];
    for key in keys.split_whitespace() {
        let (name, count) = key.split_once('*').unwrap_or((key, "1"));
        if NAMES.contains(&name) {
            server.raw(&["send-keys", "-t", &pane.0, "-N", count, name]);
        } else {
            server.raw(&["send-keys", "-t", &pane.0, "-l", key]);
        }
    }
}

/// Run `script` in a terminal of 80 x 24, in `work`. Each step waits for its text, then types its
/// keys. The result is each row of the terminal at the end, also the rows that went up.
fn in_terminal(sandbox: &Sandbox, extra: &[&str], script: &str, steps: &[(&str, &str)]) -> String {
    sandbox.link("stty");
    let server = TmuxServer::new();
    let extra: Vec<String> = extra.iter().map(|text| text.to_string()).collect();
    let pane = sandbox.terminal_script(&server, "work", &extra, script);
    for (text, keys) in steps {
        wait_for(&server.tmux, &pane, text);
        type_keys(&server, &pane, keys);
    }
    wait_for(&server.tmux, &pane, "exit=");
    server.raw(&["capture-pane", "-p", "-S", "-", "-t", &pane.0])
}

/// `loopness init` in a terminal, with the steps `steps`.
fn init_in_terminal(sandbox: &Sandbox, steps: &[(&str, &str)]) -> String {
    let script = format!("{} init", env!("CARGO_BIN_EXE_loopness"));
    in_terminal(sandbox, &[], &script, steps)
}

// The help texts of the questions: each one is on the screen only for its question.
const NAME: &str = "The name of the project in your list";
const FLOW: &str = "How does a change go to a release?";
const RELEASE: &str = "The branch that has the released code.";
const INTEGRATION: &str = "The branch that gets each change first.";
const SHIP: &str = "Who commits and merges after SHIP?";
const OWNER: &str = "The account or the organization of a new repository.";
const SERVICES: &str = "Which folders are services of this project?";
const FOLDERS: &str = "Give the path of each other folder";
const NEW: &str = "init makes a folder with a git repository";
const GITHUB: &str = "Does init make a repository on GitHub";
const MODEL: &str = "The model of each agent.";
const EFFORT: &str = "More effort: the agents think longer";
const RULE: &str = "How do the agents write?";
const CHECK: &str = "❯ 1. Submit the answers";
const APPLY: &str = "Apply this plan?";
/// The steps from the first question of the agents to the end, with each default.
const END: [(&str, &str); 5] = [
    (MODEL, "Enter"),
    (EFFORT, "Enter"),
    (RULE, "Enter"),
    (CHECK, "Enter"),
    (APPLY, "Enter"),
];

#[test]
fn sc59_init_in_a_terminal() {
    let sandbox = Sandbox::complete();
    sandbox.repository("work/api");
    sandbox.repository("work/web");
    std::fs::create_dir_all(sandbox.path("work/docs")).unwrap();
    sandbox.recorder("gh", &gh_with_repo_create(0));
    let steps = [
        (NAME, "BSpace*4 market Enter"),
        (FLOW, "2 Enter"),
        (RELEASE, "Enter"),
        (INTEGRATION, "BSpace*7 next Enter"),
        (SHIP, "Enter"),
        (OWNER, "Enter"),
        (SERVICES, "Space Enter"),
        (FOLDERS, "docs Enter"),
        ("✓ docs", "Enter"),
        (NEW, "billing Enter"),
        ("✓ billing", "Enter"),
        (GITHUB, "3 Enter"),
    ];

    let text = init_in_terminal(&sandbox, &[&steps[..], &END].concat());

    assert!(text.contains("\nexit=0"), "{text}");
    let config = config::load(&sandbox.path("work")).expect("a valid config");
    assert_eq!(config.project.name, "market");
    let names: Vec<_> = config.services.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["web", "docs", "billing"]);
    assert_eq!(config.git.flow, Flow::Integration);
    assert_eq!(config.git.integration.as_deref(), Some("next"));
    assert!(sandbox.path("work/billing/.git").is_dir());
    assert_eq!(config.vcs.map(|vcs| vcs.owner).as_deref(), Some("octo"));
    let create = format!(
        "repo create octo/billing --public --source {} --remote origin",
        sandbox.real("work").join("billing").display()
    );
    let calls = sandbox.calls("gh");
    assert!(calls.contains(&create), "no `{create}` in {calls:?}");
    // The terminal keeps the answers, then the plan and the bar with the answer.
    for part in [
        "\n  Your answers\n  Project name       market\n  Git flow           Integration\n",
        "\n  Services           web\n  More folders       docs\n  New services       billing\n",
        "\n  GitHub of billing  Yes, public\n",
        "\n  Plan\n",
        "\n  Apply this plan?   yes\n",
    ] {
        assert!(text.contains(part), "{part:?}: {text}");
    }
    assert!(!text.contains("  ? "), "{text}");
}

#[test]
fn sc351_answers_that_are_not_valid() {
    let sandbox = Sandbox::complete();
    sandbox.repository("work/api");
    sandbox.repository("work/web");
    write(&sandbox.path("work/api/compose.yaml"), "services: {}\n");
    write(&sandbox.path("work/notes.txt"), "a file\n");
    std::fs::create_dir_all(sandbox.path("work/docs")).unwrap();
    sandbox.recorder("gh", &gh_with_repo_create(0));
    const EXEC: &str = "init found a Docker file in api.";
    sandbox.project("shop", &["api"]);
    std::fs::rename(sandbox.path("work/shop"), sandbox.path("work/.shop")).unwrap();
    let list = sandbox.path("home/.config/loopness/projects.toml");
    write(&list, &read(&list).replace("work/shop", "work/.shop"));

    // Each question stays until its answer is valid.
    let steps = [
        (NAME, "BSpace*4 Market Enter"),
        ("A name has only lower case letters", "BSpace*6 Enter"),
        ("A name has only lower case letters", "shop Enter"),
        ("❯ shop▏\n    ✗ ", "BSpace*4 market Enter"),
        (FLOW, "9 Enter"),
        (RELEASE, "BSpace*4 Enter"),
        ("Give the name of a branch.", "main Enter"),
        (SHIP, "Enter"),
        (OWNER, "Enter"),
        (SERVICES, "Enter"),
        (FOLDERS, "notes.txt Enter"),
        (
            "notes.txt is not a folder of the project.",
            "BSpace*9 Enter",
        ),
        (EXEC, "1 Enter"),
        (NEW, "api Enter"),
        (
            "The project has the folder or the service `api` already.",
            "BSpace*3 Big Enter",
        ),
        (
            "A name has only lower case letters",
            "BSpace*3 billing Enter",
        ),
        ("✓ billing", "Enter"),
        (GITHUB, "2 Enter"),
    ];
    let text = init_in_terminal(&sandbox, &[&steps[..], &END].concat());
    assert!(text.contains("\nexit=0"), "{text}");
    let config = config::load(&sandbox.path("work")).unwrap();
    assert_eq!(config.project.name, "market");
    assert_eq!(config.git.flow, Flow::Trunk);
    let services: Vec<_> = config
        .services
        .iter()
        .map(|s| (s.name.as_str(), s.exec))
        .collect();
    assert_eq!(
        services,
        [
            ("api", Exec::Host),
            ("web", Exec::Host),
            ("billing", Exec::Host)
        ]
    );
    let create = format!(
        "repo create octo/billing --private --source {} --remote origin",
        sandbox.real("work").join("billing").display()
    );
    assert!(sandbox.calls("gh").contains(&create));

    // The default of the services is the services of the config, not a new folder.
    sandbox.repository("work/jobs");
    let text = success(&init(&sandbox, ""));
    assert!(
        text.contains("  ? Which folders are services? 1 2 3\n"),
        "{text}"
    );

    // No service, and then this is the default. `n` to the plan changes nothing.
    let start = [
        (NAME, "Enter"),
        (FLOW, "Enter"),
        (RELEASE, "Enter"),
        (SHIP, "Enter"),
        (OWNER, "Enter"),
    ];
    let none = [
        (SERVICES, "Space Down Space Down Space Enter"),
        (FOLDERS, "Enter"),
        (NEW, "Enter"),
    ];
    init_in_terminal(&sandbox, &[&start[..], &none, &END].concat());
    let services = |sandbox: &Sandbox| config::load(&sandbox.path("work")).unwrap().services;
    assert!(services(&sandbox).is_empty());
    let text = success(&init(&sandbox, ""));
    assert!(
        text.contains("  ? Which folders are services? none\n"),
        "{text}"
    );
    let more = [
        (SERVICES, "Enter"),
        (FOLDERS, "Enter"),
        (NEW, "extra Enter"),
        ("✓ extra", "Enter"),
        (GITHUB, "Enter"),
    ];
    // The keys that come after Submit and before the bar do not answer it.
    let mut end = END;
    end[3] = (CHECK, "Enter*4");
    end[4] = (APPLY, "x n");
    let text = init_in_terminal(&sandbox, &[&start[..], &more, &end].concat());
    assert!(text.contains("\n  Apply this plan?   no\n"), "{text}");
    assert!(text.contains("No change."), "{text}");
    assert!(services(&sandbox).is_empty());
    assert!(!sandbox.path("work/extra").exists());
}

#[test]
fn sc390_the_form_of_a_project_that_exists() {
    // Each value is not the default of init, and the CLI of the config is not on the PATH.
    let sandbox = Sandbox::complete();
    sandbox.remove("claude");
    sandbox.fake("codex", "printf 'codex-cli 0.172.0\\n'");
    sandbox.fake("gh", GH_SIGNED_IN);
    sandbox.repository("work");
    std::fs::create_dir_all(sandbox.path("work/api")).unwrap();
    write(&sandbox.path("work/api/Dockerfile"), "FROM scratch\n");
    let path = sandbox.path("work/.loopness/loopness.toml");
    write(
        &path,
        "schema = 1\n\n[project]\nname = \"shop\"\n\n[git]\nflow = \"integration\"\nrelease = \"stable\"\n\
         integration = \"next\"\n\n[vcs]\nhost = \"github\"\nowner = \"acme\"\n\n\
         # Ask the team before a change.\n[agents]\ncli = \"claude\"\nmodel = \"claude-sonnet-5-5\"\n\
         effort = \"low\"\nste = false\n\n\
         [[services]]\nname = \"api\" # the public API\npath = \"api\"\nexec = \"host\"\n\
         cli = \"codex\"\nlanguage = \"rust\"\nwork_copy = [\".env\"]\n\n\
         [services.checks]\ntests = \"cargo test\"\n\n\
         [[services]]\nname = \"shop\"\npath = \".\"\nexec = \"host\"\n",
    );
    success(&sandbox.loopness("work", &["init"]));
    let before = read(&path);

    // A person who pushes only Enter changes nothing.
    let steps = [
        (NAME, "Enter"),
        ("❯ 2. Integration", "Enter"),
        ("❯ stable▏", "Enter"),
        ("❯ next▏", "Enter"),
        ("❯ 1. person: you commit and merge", "Enter"),
        ("❯ 1. acme", "Enter"),
        ("■ shop  this folder", "Enter"),
        (FOLDERS, "Enter"),
        (NEW, "shop Enter"),
        (
            "The project has the folder or the service `shop` already.",
            "BSpace*4 Enter",
        ),
        ("❯ 1. Claude Code", "Enter"),
        ("❯ 5. Sonnet 5.5", "Enter"),
        ("❯ 1. low", "Enter"),
        ("❯ 2. No rule", "Enter"),
        (CHECK, "Enter"),
        // The Enter after `y` does not answer the next question.
        (APPLY, "y Enter"),
        ("3. Show the difference", "2 Enter"),
    ];
    let ignore = sandbox.path("work/.loopness/.gitignore");
    let managed = read(&ignore);
    write(&ignore, "mine/\n");
    let text = init_in_terminal(&sandbox, &steps);

    assert!(text.contains("\nexit=0"), "{text}");
    assert_eq!(read(&path), before);
    assert_eq!(read(&ignore), managed);
    let config = config::load(&sandbox.path("work")).unwrap();
    assert_eq!(config.git.integration.as_deref(), Some("next"));
    assert_eq!(config.agents.model.as_deref(), Some("claude-sonnet-5-5"));
    assert!(!config.agents.ste);
    let api = config.service("api").unwrap();
    assert_eq!(api.checks.tests.as_deref(), Some("cargo test"));
    assert_eq!((api.exec, api.cli.as_deref()), (Exec::Host, Some("codex")));

    // A new project in an empty folder below the home folder, with no AI agent CLI, and with 1
    // GitHub account: there is no question for the services, the owner and the CLI.
    let sandbox = Sandbox::complete();
    sandbox.remove("claude");
    let alone = GH_SIGNED_IN.replace("printf 'org-a\\norg-b\\n'", "true");
    assert_ne!(alone, GH_SIGNED_IN);
    sandbox.fake("gh", &alone);
    let home = sandbox.real("work").parent().unwrap().to_path_buf();
    let home = format!("HOME={}", home.display());
    let init = format!("{} init", env!("CARGO_BIN_EXE_loopness"));
    let steps = [
        ("  Set up a project  ~/work\n", "Enter"),
        (NAME, "Enter"),
        (FLOW, "Enter"),
        (RELEASE, "Enter"),
        (SHIP, "Enter"),
        (NEW, "api Enter"),
        ("✓ api", "Enter"),
        (GITHUB, "Enter"),
    ];
    let text = in_terminal(&sandbox, &[&home], &init, &[&steps[..], &END].concat());
    assert!(text.contains("\nexit=0"), "{text}");
    let config = config::load(&sandbox.path("work")).unwrap();
    assert_eq!(config.project.name, "work");
    assert_eq!(config.agents.cli, "claude");
    assert_eq!(config.vcs.map(|vcs| vcs.owner).as_deref(), Some("octo"));
    assert_eq!(config.services.len(), 1);
    assert!(sandbox.path("work/api/.git").is_dir());
    assert!(text.contains("• No AI agent CLI is on the PATH."), "{text}");

    // The repository in the project folder has the name of the project, also after a change of it.
    let sandbox = Sandbox::complete();
    sandbox.repository("work");
    let steps = [
        (NAME, "BSpace*4 market Enter"),
        (FLOW, "Enter"),
        (RELEASE, "Enter"),
        (SHIP, "Enter"),
        ("■ market  this folder", "Left"),
        (SHIP, "Left"),
        (RELEASE, "Left"),
        (FLOW, "Left"),
        (NAME, "BSpace*6 store Enter"),
        (FLOW, "Enter"),
        (RELEASE, "Enter"),
        (SHIP, "Enter"),
        ("■ store  this folder", "Enter"),
        (FOLDERS, "Enter"),
        (NEW, "Enter"),
    ];
    let text = init_in_terminal(&sandbox, &[&steps[..], &END].concat());
    assert!(text.contains("\nexit=0"), "{text}");
    let config = config::load(&sandbox.path("work")).unwrap();
    let service = &config.services[0];
    assert_eq!(
        (service.name.as_str(), service.path_text()),
        ("store", ".".to_string())
    );
    assert_eq!(config.services.len(), 1);

    // No AI agent CLI: the person installs 2, selects the second one, and then takes it away.
    let sandbox = Sandbox::complete();
    sandbox.remove("claude");
    sandbox.fake("curl", "exit 1");
    const INSTALL: &str = "Which ones does init install?";
    const CLI: &str = "The CLI of each agent.";
    let steps = [
        (INSTALL, "Space Down Space Enter"),
        (NAME, "Enter"),
        (FLOW, "Enter"),
        (RELEASE, "Enter"),
        (SHIP, "Enter"),
        (NEW, "Enter"),
        (CLI, "2 Enter"),
        (MODEL, "Left"),
        (CLI, "Left"),
        (NEW, "Left"),
        (SHIP, "Left"),
        (RELEASE, "Left"),
        (FLOW, "Left"),
        (NAME, "Left"),
        (INSTALL, "2 Space Enter"),
        (NAME, "Enter"),
        (FLOW, "Enter"),
        (RELEASE, "Enter"),
        (SHIP, "Enter"),
        (NEW, "Enter"),
    ];
    let text = init_in_terminal(&sandbox, &[&steps[..], &END].concat());
    assert!(text.contains("\nexit=0"), "{text}");
    assert!(!text.contains("AI agent CLI  "), "{text}");
    assert_eq!(
        config::load(&sandbox.path("work")).unwrap().agents.cli,
        "claude"
    );
}

#[test]
fn sc391_the_form_gives_the_same_config_as_an_answers_file() {
    // Codex and Claude Code, brew for a missing tool, and a service with a compose file.
    let sandbox = || {
        let sandbox = Sandbox::complete();
        sandbox.repository("work/api");
        write(&sandbox.path("work/api/compose.yaml"), "services: {}\n");
        sandbox.fake("codex", "echo 'codex-cli 0.172.0'");
        sandbox.recorder("brew", "exit 0");
        sandbox
    };
    let person = sandbox();
    let steps = [
        ("Which ones does init install?", "Space Enter"),
        (NAME, "Enter"),
        (FLOW, "2 Enter"),
        (RELEASE, "Enter"),
        (INTEGRATION, "Left"),
        (RELEASE, "Left"),
        // Back to the trunk flow: the question of the integration branch goes.
        (FLOW, "Up Enter"),
        (RELEASE, "Enter"),
        (SHIP, "Enter"),
        (SERVICES, "Enter"),
        (FOLDERS, "Enter"),
        ("init found a Docker file in api.", "Enter"),
        (
            "Its name in Docker: the container",
            "BSpace*3 backend Enter",
        ),
        (NEW, "Enter"),
        // The models of Claude Code, then a different CLI with its own models.
        ("The CLI of each agent.", "Enter"),
        (MODEL, "Down Enter"),
        (EFFORT, "Left"),
        (MODEL, "Left"),
        ("The CLI of each agent.", "2 Enter"),
        (MODEL, "1 Enter"),
        (EFFORT, "1 Enter"),
        (RULE, "2 Enter"),
        (CHECK, "Enter"),
        (APPLY, "y"),
    ];
    let text = init_in_terminal(&person, &steps);
    assert!(text.contains("\nexit=0"), "{text}");
    assert!(text.contains("\n  Writing rule      No rule\n"), "{text}");
    assert!(text.contains("\n  Container of api  backend\n"), "{text}");
    assert!(!text.contains("Integration branch"), "{text}");

    let file = sandbox();
    let codex = loopness::catalog::clis_with(None)
        .unwrap()
        .get("codex")
        .unwrap()
        .clone();
    let (model, effort) = (
        &codex.models[0].id,
        &codex.efforts_of(&codex.models[0].id)[0],
    );
    let install = person.calls("brew");
    assert_eq!(install.len(), 1, "{install:?}");
    let key = text
        .split("Missing tools")
        .nth(1)
        .expect(&text)
        .trim_start();
    let key = key.lines().next().unwrap();
    let tools = loopness::catalog::tools().unwrap();
    let tool = tools
        .tools
        .iter()
        .find(|tool| tool.label == key)
        .expect(key);
    success(&init(
        &file,
        &format!(
            "[project]\nname = \"work\"\n[git]\nflow = \"trunk\"\nrelease = \"main\"\n[agents]\n\
             cli = \"codex\"\nmodel = \"{model}\"\neffort = \"{effort}\"\nste = false\n[[services]]\n\
             name = \"api\"\npath = \"api\"\nexec = \"compose-run\"\ncontainer = \"backend\"\n[init]\n\
             install = [\"{}\"]\n",
            tool.key
        ),
    ));
    let config = |sandbox: &Sandbox| read(&sandbox.path("work/.loopness/loopness.toml"));
    assert_eq!(config(&person), config(&file));
    assert_eq!(install, file.calls("brew"));
}

#[test]
fn sc392_the_end_of_the_form_with_no_answers() {
    let sandbox = Sandbox::complete();
    sandbox.repository("work/api");
    let init = format!("{} init", env!("CARGO_BIN_EXE_loopness"));

    // Ctrl-C changes nothing, and the terminal has its settings and its screen back.
    let script = format!("stty -g > before; {init}; code=$?; stty -g > after; (exit $code)");
    let text = in_terminal(&sandbox, &[], &script, &[(NAME, "Enter"), (FLOW, "C-c")]);
    assert!(
        text.contains("\n  ✗ you stopped init. Nothing changed.\n"),
        "{text}"
    );
    assert!(text.contains("\nexit=2"), "{text}");
    assert!(!text.contains("Set up a project"), "{text}");
    assert_eq!(
        read(&sandbox.path("work/before")),
        read(&sandbox.path("work/after"))
    );
    assert!(!sandbox.path("work/.loopness").exists());

    // A terminal that cannot show the form: init stops before its first question.
    for variable in ["TERM=dumb", "LOOPNESS_AGENT=architect"] {
        let text = in_terminal(&sandbox, &[variable], &init, &[]);
        assert!(
            text.contains("loopness: this terminal cannot show the questions of init."),
            "{variable}: {text}"
        );
        assert!(text.contains("exit=2"), "{variable}: {text}");
        assert!(!sandbox.path("work/.loopness").exists());
    }

    // A terminal that gives no size has 80 x 24.
    sandbox.fake(
        "stty",
        "case \"$1\" in size) echo 0 0 ;; *) exec /bin/stty \"$@\" ;; esac",
    );
    let server = TmuxServer::new();
    server.raw(&["new-session", "-d", "-s", "keep", "sleep 600"]);
    server.raw(&["set-option", "-g", "default-size", "100x30"]);
    let pane = sandbox.terminal(&server, "work", &["init"]);
    wait_for(&server.tmux, &pane, &format!("{}\n", "─".repeat(80)));
    let screen = server.tmux.capture(&pane).unwrap();
    assert!(!screen.contains(&"─".repeat(81)), "{screen}");

    // The form follows the size of the window.
    sandbox.link("stty");
    let server = TmuxServer::new();
    let pane = sandbox.terminal(&server, "work", &["init"]);
    wait_for(&server.tmux, &pane, &format!("{}\n", "─".repeat(80)));
    server.raw(&["resize-window", "-t", "=loopness:", "-x", "60", "-y", "40"]);
    let screen = wait_for(&server.tmux, &pane, "Set up a project");
    assert!(!screen.contains("exit="), "{screen}");
    let narrow = format!("\n{}\n", "─".repeat(60));
    let start = std::time::Instant::now();
    while !server.tmux.capture(&pane).unwrap().contains(&narrow) {
        assert!(start.elapsed().as_secs() < 10, "no new size");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// A fake gh, signed in to `octo`, that makes a repository with the exit code `code`.
fn gh_with_repo_create(code: u8) -> String {
    let create = if code == 0 {
        "exit 0".to_string()
    } else {
        format!(
            "printf 'GraphQL: Name already exists on this account (createRepository)\\n' >&2; exit {code}"
        )
    };
    GH_SIGNED_IN.replace(
        "  *) exit 1 ;;",
        &format!("  \"repo create\"*) {create} ;;\n  *) exit 1 ;;"),
    )
}

#[test]
fn sc72_a_github_repository_needs_gh() {
    let sandbox = Sandbox::complete();

    let output = init(
        &sandbox,
        "[vcs]\nowner = \"octo\"\n\n[init]\nnew_services = [\"billing\"]\ngithub = true\n",
    );

    assert_eq!(output.status.code(), Some(2));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("gh on the PATH, signed in"), "{error}");
    assert!(!sandbox.path("work/billing").exists());
    assert!(!sandbox.path("work/.loopness").exists());
}

/// The `repo create` commands that the fake gh got.
fn created(sandbox: &Sandbox) -> Vec<String> {
    let mut calls = sandbox.calls("gh");
    calls.retain(|call| call.starts_with("repo create"));
    calls
}

/// The command that makes the GitHub repository of the new service `name` in `work`.
fn create_command(sandbox: &Sandbox, name: &str, visibility: &str) -> String {
    format!(
        "repo create octo/{name} --{visibility} --source {} --remote origin",
        sandbox.real("work").join(name).display()
    )
}

const GITHUB_API: &str = "Does init make a repository on GitHub for api?";
const GITHUB_WEB: &str = "Does init make a repository on GitHub for web?";
const GITHUB_JOBS: &str = "Does init make a repository on GitHub for jobs?";

#[test]
fn sc395_a_github_answer_for_each_new_service_in_the_form() {
    let sandbox = Sandbox::complete();
    sandbox.recorder("gh", &gh_with_repo_create(0));
    let steps = [
        (NAME, "Enter"),
        (FLOW, "Enter"),
        (RELEASE, "Enter"),
        (SHIP, "Enter"),
        (OWNER, "Enter"),
        (NEW, "api Enter"),
        ("✓ api", "web Enter"),
        ("✓ web", "jobs Enter"),
        ("✓ jobs", "Enter"),
        (GITHUB_API, "2 Enter"),
        (GITHUB_WEB, "3 Enter"),
        (GITHUB_JOBS, "Enter"),
    ];

    let text = init_in_terminal(&sandbox, &[&steps[..], &END].concat());

    assert!(text.contains("\nexit=0"), "{text}");
    assert_eq!(
        created(&sandbox),
        [
            create_command(&sandbox, "api", "private"),
            create_command(&sandbox, "web", "public")
        ]
    );
    let config = config::load(&sandbox.path("work")).unwrap();
    let names: Vec<_> = config.services.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["api", "web", "jobs"]);
    for name in names {
        assert!(sandbox.path(&format!("work/{name}/.git")).is_dir());
    }
    let answers = "\n  GitHub of api     Yes, private\n  GitHub of web     Yes, public\n  GitHub of jobs    No\n";
    assert!(text.contains(answers), "{text}");
    let plan = text.split("\n  Plan\n").nth(1).expect(&text);
    assert!(plan.contains("octo/api (private)"), "{plan}");
    assert!(plan.contains("octo/web (public)"), "{plan}");
    assert!(!plan.contains("octo/jobs"), "{plan}");
}

#[test]
fn sc396_a_github_answer_for_each_new_service_in_an_answers_file() {
    let sandbox = Sandbox::complete();
    sandbox.recorder("gh", &gh_with_repo_create(0));

    success(&init(
        &sandbox,
        "[init]\nnew_services = [{ name = \"api\", github = \"private\" }, \
         { name = \"web\", github = \"public\" }, { name = \"jobs\", github = \"no\" }]\n",
    ));

    assert_eq!(
        created(&sandbox),
        [
            create_command(&sandbox, "api", "private"),
            create_command(&sandbox, "web", "public")
        ]
    );
    assert!(sandbox.path("work/jobs/.git").is_dir());
}

#[test]
fn sc397_the_general_keys_of_an_answers_file() {
    let sandbox = Sandbox::complete();
    sandbox.recorder("gh", &gh_with_repo_create(0));

    // `shop` is a table with no `github`: it uses the general keys, as the name `api` does.
    success(&init(
        &sandbox,
        "[init]\ngithub = true\nvisibility = \"public\"\nnew_services = [\"api\", \
         { name = \"web\", github = \"private\" }, { name = \"jobs\", github = \"no\" }, \
         { name = \"shop\" }]\n",
    ));

    assert_eq!(
        created(&sandbox),
        [
            create_command(&sandbox, "api", "public"),
            create_command(&sandbox, "web", "private"),
            create_command(&sandbox, "shop", "public")
        ]
    );
    assert!(sandbox.path("work/jobs/.git").is_dir());
}

#[test]
fn sc398_one_service_needs_gh() {
    let sandbox = Sandbox::complete();

    let output = init(
        &sandbox,
        "[vcs]\nowner = \"octo\"\n\n[init]\n\
         new_services = [\"jobs\", { name = \"web\", github = \"public\" }]\n",
    );

    assert_eq!(output.status.code(), Some(2));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("`web`"), "{error}");
    assert!(error.contains("gh on the PATH, signed in"), "{error}");
    for path in ["work/jobs", "work/web", "work/.loopness"] {
        assert!(!sandbox.path(path).exists(), "{path}");
    }

    // No service needs a repository: init needs no gh.
    success(&init(
        &sandbox,
        "[init]\ngithub = true\nnew_services = [{ name = \"jobs\", github = \"no\" }]\n",
    ));
    assert!(sandbox.path("work/jobs/.git").is_dir());
}

#[test]
fn sc399_a_service_that_the_person_removes_from_the_list() {
    let sandbox = Sandbox::complete();
    sandbox.recorder("gh", &gh_with_repo_create(0));
    let steps = [
        (NAME, "Enter"),
        (FLOW, "Enter"),
        (RELEASE, "Enter"),
        (SHIP, "Enter"),
        (OWNER, "Enter"),
        (NEW, "api Enter"),
        ("✓ api", "web Enter"),
        ("✓ web", "Enter"),
        (GITHUB_API, "2 Enter"),
        (GITHUB_WEB, "3 Enter"),
        (MODEL, "Left"),
        (GITHUB_WEB, "Left"),
        (GITHUB_API, "Left"),
        // Backspace removes the last name of the list.
        (NEW, "BSpace Enter"),
        (GITHUB_API, "Enter"),
    ];

    let text = init_in_terminal(&sandbox, &[&steps[..], &END].concat());

    assert!(text.contains("\nexit=0"), "{text}");
    assert!(
        text.contains("\n  GitHub of api     Yes, private\n"),
        "{text}"
    );
    assert!(!text.contains("GitHub of web"), "{text}");
    assert_eq!(
        created(&sandbox),
        [create_command(&sandbox, "api", "private")]
    );
    assert!(!sandbox.path("work/web").exists());
}

#[test]
fn sc73_gh_cannot_make_the_repository() {
    let sandbox = Sandbox::complete();
    sandbox.recorder("gh", &gh_with_repo_create(1));

    let output = init(
        &sandbox,
        "[init]\nnew_services = [\"billing\"]\ngithub = true\n",
    );

    assert_eq!(output.status.code(), Some(2));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("removed the new folder billing"), "{error}");
    assert!(!sandbox.path("work/billing").exists());
    assert!(!sandbox.path("work/.loopness/loopness.toml").exists());
}

#[test]
fn sc74_an_install_runs_only_after_the_check_of_the_plan() {
    let sandbox = Sandbox::complete();
    sandbox.remove("tmux");
    sandbox.recorder("brew", "exit 0");

    let output = init(
        &sandbox,
        "[project]\nname = \"My.Shop\"\n\n[init]\ninstall = [\"tmux\"]\n",
    );

    assert_eq!(output.status.code(), Some(2));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("project.name"), "{error}");
    assert!(
        sandbox.calls("brew").is_empty(),
        "{:?}",
        sandbox.calls("brew")
    );
}

#[test]
fn sc91_the_model_and_the_effort() {
    let sandbox = Sandbox::complete();
    success(&init(
        &sandbox,
        "[agents]\ncli = \"claude\"\nmodel = \"claude-sonnet-5-5\"\neffort = \"medium\"\n",
    ));
    let agents = config::load(&sandbox.path("work")).unwrap().agents;
    assert_eq!(
        (
            agents.cli.as_str(),
            agents.model.as_deref(),
            agents.effort.as_deref()
        ),
        ("claude", Some("claude-sonnet-5-5"), Some("medium"))
    );

    let sandbox = Sandbox::complete();
    success(&init(&sandbox, "[agents]\ncli = \"claude\"\n"));
    let agents = config::load(&sandbox.path("work")).unwrap().agents;
    assert_eq!(
        (agents.model.as_deref(), agents.effort.as_deref()),
        (Some("claude-opus-5-6"), Some("high"))
    );
}

#[test]
fn sc274_the_checks_of_the_services_of_an_answers_file() {
    let sandbox = Sandbox::complete();
    sandbox.repository("work/api");
    let service = "[[services]]\nname = \"api\"\npath = \"api\"\nexec = \"host\"\n";

    success(&init(
        &sandbox,
        &format!(
            "[project]\nname = \"shop\"\n\n{service}work_copy = [\".env\"]\n\n[services.checks]\ntests = \"cargo test\"\ncoverage_report = \"lcov.info\"\n"
        ),
    ));

    let config = config::load(&sandbox.path("work")).expect("a valid config");
    let api = config.service("api").expect("the service api");
    assert_eq!(api.checks.tests.as_deref(), Some("cargo test"));
    assert_eq!(api.checks.coverage_report.as_deref(), Some("lcov.info"));
    assert_eq!(api.work_copy, [std::path::PathBuf::from(".env")]);
    success(&init(
        &sandbox,
        &format!(
            "[project]\nname = \"shop\"\n\n{service}\n[services.checks]\nlint = \"cargo clippy\"\n"
        ),
    ));
    let config = config::load(&sandbox.path("work")).expect("a valid config");
    let api = config.service("api").expect("the service api");
    assert_eq!(api.checks.lint.as_deref(), Some("cargo clippy"));
    assert_eq!(api.checks.tests.as_deref(), Some("cargo test"));
    assert_eq!(api.work_copy, [std::path::PathBuf::from(".env")]);
    // A `work_copy` with a comment of the person stays as it is when its values do not change.
    let path = sandbox.path("work/.loopness/loopness.toml");
    let text = read(&path).replace(
        "work_copy = [\".env\"]",
        "work_copy = [\n  \".env\", # the secrets of api\n]",
    );
    write(&path, &text);
    success(&init(&sandbox, "[project]\nname = \"shop\"\n"));
    assert!(
        read(&path).contains("work_copy = [\n  \".env\", # the secrets of api\n]"),
        "{}",
        read(&path)
    );
}

#[test]
fn sc367_the_errors_of_git_and_gh() {
    use loopness::vcs::{Account, VcsHost, Visibility, git, github::GitHub};
    let sandbox = Sandbox::complete();
    let folder = sandbox.path("work/billing");

    // git cannot make the repository.
    sandbox.fake("git", "echo 'fatal: no space' >&2; exit 128");
    let error = git::init(&sandbox.path("bin/git"), &folder, "main").unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        format!("git init {} failed: fatal: no space", folder.display())
    );
    // gh cannot start.
    let gone = GitHub {
        gh: sandbox.path("bin/gone"),
    };
    assert!(matches!(gone.account(), Account::Error(text) if text == "cannot start gh"));
    let error = gone
        .create_repository("octo", "billing", Visibility::Private, &folder)
        .unwrap_err();
    assert_eq!(format!("{error:#}"), "cannot start gh");
    // gh knows the account, and the call of the organizations fails.
    sandbox.fake(
        "gh",
        "case \"$*\" in\n  \"api user --jq .login\") echo octo ;;\n  *) echo 'HTTP 502' >&2; exit 1 ;;\nesac",
    );
    let gh = GitHub {
        gh: sandbox.path("bin/gh"),
    };
    assert!(matches!(gh.account(), Account::Error(text) if text.contains("HTTP 502")));
}

#[test]
fn sc371_the_checks_of_an_answers_file_and_a_checks_table_in_1_line() {
    let sandbox = Sandbox::complete();
    sandbox.repository("work/api");
    let path = sandbox.path("work/.loopness/loopness.toml");
    let config = "schema = 1\n\n[project]\nname = \"shop\"\n\n[git]\nflow = \"trunk\"\nrelease = \"main\"\n\n\
                  [agents]\ncli = \"claude\"\n\n\
                  [[services]]\nname = \"api\"\npath = \"api\"\nexec = \"host\"\nchecks = { lint = \"old-lint\" }\n";
    write(&path, config);

    let output = init(
        &sandbox,
        "[[services]]\nname = \"api\"\npath = \"api\"\nexec = \"host\"\n\n[services.checks]\ntests = \"cargo test\"\n",
    );

    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains(
            "the checks of `api` are an inline table. Write them as a `[services.checks]` table, then run the command again"
        ),
        "{error}"
    );
    assert_eq!(read(&path), config);
    // An init that changes no check keeps the table in 1 line: with no answers, and with the same
    // value.
    success(&init(&sandbox, ""));
    success(&init(
        &sandbox,
        "[[services]]\nname = \"api\"\npath = \"api\"\nexec = \"host\"\n\n[services.checks]\nlint = \"old-lint\"\n",
    ));
    let text = read(&path);
    assert!(text.contains("checks = { lint = \"old-lint\" }"), "{text}");
}

/// A sandbox with Codex as the only AI agent CLI, and the model cache of Codex.
fn codex_with_cache() -> Sandbox {
    let sandbox = Sandbox::complete();
    sandbox.remove("claude");
    sandbox.fake("codex", "echo 'codex-cli 0.179.0'");
    write(
        &sandbox.path("home").join(common::MODEL_CACHE_FILE),
        common::MODEL_CACHE,
    );
    sandbox
}

#[test]
fn sc424_init_offers_the_listed_models() {
    let sandbox = codex_with_cache();
    sandbox.repository("work");
    // `Down` on the last choice stays on it: the question has 2 choices.
    let steps = [
        (NAME, "Enter"),
        (FLOW, "Enter"),
        (RELEASE, "Enter"),
        (SHIP, "Enter"),
        (SERVICES, "Enter"),
        (FOLDERS, "Enter"),
        (NEW, "Enter"),
        ("❯ 1. Gpt B", "Down Down Down"),
        ("❯ 2. Gpt A", "Enter"),
    ];
    let text = init_in_terminal(&sandbox, &[&steps[..], &END[1..]].concat());
    assert!(text.contains("\nexit=0"), "{text}");
    // The test process does not have this model cache: read the text of the config.
    let saved = common::read(&sandbox.path("work/.loopness/loopness.toml"));
    assert!(saved.contains("model = \"gpt-a\""), "{saved}");

    // With no terminal, the output shows the choices.
    let sandbox = codex_with_cache();
    let text = success(&init(&sandbox, ""));
    assert!(
        text.contains("      1. gpt-b\n      2. gpt-a\n  ? Model?"),
        "{text}"
    );
}

/// The output of `loopness init` with `cli` as the only AI agent CLI, and with the files `files` in
/// the home folder.
fn init_with_files(cli: &str, files: &[(&str, &str)]) -> String {
    let sandbox = Sandbox::complete();
    sandbox.remove("claude");
    sandbox.fake(cli, "echo '1.0.0'");
    for (path, text) in files {
        write(&sandbox.path("home").join(path), text);
    }
    success(&init(&sandbox, ""))
}

#[test]
fn sc556_init_offers_the_models_of_the_grok_build_file() {
    let text = init_with_files("grok", &[(common::GROK_CACHE_FILE, common::GROK_CACHE)]);

    assert!(
        text.contains("      1. grok-5\n      2. grok-4.7\n  ? Model?"),
        "{text}"
    );
}

#[test]
fn sc557_init_offers_the_models_of_the_vibe_file() {
    let entry = common::vibe_entry(
        "a",
        1,
        &[
            ("mistral-large-4-0", &["low", "medium", "high"]),
            ("mistral-5-0-flash", &["low", "high", "max"]),
        ],
    );
    let file = format!("{{ {entry} }}");

    let text = init_with_files("vibe", &[(common::VIBE_CACHE_FILE, &file)]);

    assert!(
        text.contains("      1. mistral-large-4-0\n      2. mistral-5-0-flash\n  ? Model?"),
        "{text}"
    );
}

#[test]
fn sc562_init_does_not_offer_a_model_that_mistral_vibe_hides() {
    let entry = common::vibe_entry(
        "a",
        1,
        &[
            ("mistral-large-4-0", &["low", "medium", "high"]),
            ("mistral-medium-latest", &["none", "high"]),
            ("zai-glm-5-3", &["low", "high", "max"]),
        ],
    );
    let file = format!("{{ {entry} }}");
    let filter = r#"{ "a": { "stored_at_timestamp": 1, "payload": { "features": {
        "vibe_cli_model_catalog_filter": { "defaultValue": { "hide": ["mistral-medium-latest"] } }
    } } } }"#;

    let text = init_with_files(
        "vibe",
        &[
            (common::VIBE_CACHE_FILE, &file),
            (common::VIBE_FILTER_FILE, filter),
        ],
    );

    assert!(
        text.contains("      1. mistral-large-4-0\n      2. zai-glm-5-3\n  ? Model?"),
        "{text}"
    );
}

/// An `agy` that is the only AI agent CLI on the PATH, with the model command `body`.
fn only_agy(body: &str) -> Sandbox {
    let sandbox = Sandbox::complete();
    sandbox.remove("claude");
    sandbox.recorder("agy", body);
    sandbox.link("kill");
    sandbox.repository("work");
    sandbox
}

const AGY_MODELS: &str = "printf 'gemini-helium-high\\tA\\ngemini-helium-low\\tB\\n\
                          gemini-4-hydrogen-xhigh\\tC\\n'";
/// The steps before the questions of the agents, in a folder that is a repository.
const BEFORE_AGENTS: [(&str, &str); 7] = [
    (NAME, "Enter"),
    (FLOW, "Enter"),
    (RELEASE, "Enter"),
    (SHIP, "Enter"),
    (SERVICES, "Enter"),
    (FOLDERS, "Enter"),
    (NEW, "Enter"),
];
const CLI: &str = "The CLI of each agent.";

#[test]
fn sc567_init_with_no_kept_list() {
    let sandbox = only_agy(AGY_MODELS);
    let steps = [
        // The default model of the CLI.
        ("❯ 2. Gemini Hydrogen 4", "Up"),
        ("❯ 1. Gemini Helium", "Enter"),
        ("❯ 2. high", "Up"),
        ("❯ 1. low", "Enter"),
    ];
    let steps = [&BEFORE_AGENTS[..], &steps, &END[2..]].concat();
    let text = init_in_terminal(&sandbox, &steps);
    assert!(text.contains("\nexit=0"), "{text}");
    let saved = read(&sandbox.path("work/.loopness/loopness.toml"));
    assert!(saved.contains("model = \"gemini-helium\""), "{saved}");
    assert!(saved.contains("effort = \"low\""), "{saved}");
    assert_eq!(sandbox.calls("agy"), ["models"]);
    // The kept list of before: no run.
    std::fs::remove_dir_all(sandbox.path("work/.loopness")).unwrap();
    let text = init_in_terminal(&sandbox, &steps);
    assert!(text.contains("\nexit=0"), "{text}");
    assert_eq!(sandbox.calls("agy"), ["models"]);

    // 2 CLIs: the command runs only when the person selects its CLI.
    let sandbox = only_agy(AGY_MODELS);
    sandbox.fake("claude", "echo '2.1.355 (Claude Code)'");
    let steps = [
        (CLI, "Enter"),
        ("❯ 2. Opus 5.6", "Left"),
        (CLI, "2 Enter"),
        ("❯ 2. Gemini Hydrogen 4", "Enter"),
        ("❯ 1. xhigh", "Enter"),
    ];
    let steps = [&BEFORE_AGENTS[..], &steps, &END[2..]].concat();
    let text = init_in_terminal(&sandbox, &steps);
    assert!(text.contains("\nexit=0"), "{text}");
    assert_eq!(sandbox.calls("agy"), ["models"]);
    let sandbox = only_agy(AGY_MODELS);
    sandbox.fake("claude", "echo '2.1.355 (Claude Code)'");
    let steps = [&BEFORE_AGENTS[..], &[(CLI, "Enter")], &END].concat();
    init_in_terminal(&sandbox, &steps);
    assert_eq!(sandbox.calls("agy"), [""; 0]);
}

#[test]
fn sc567_the_command_gives_no_answer() {
    let sandbox = only_agy("exec /bin/sleep 600");
    sandbox.fake("claude", "echo '2.1.355 (Claude Code)'");
    let steps = [
        (CLI, "2 Enter"),
        // The same answer again: the form does not wait again.
        ("❯ 1. Gemini Hydrogen 4", "Left"),
        (CLI, "Enter"),
        ("2. Gemini Helium", "Enter"),
        ("❯ 3. high", "Enter"),
    ];
    let steps = [&BEFORE_AGENTS[..], &steps, &END[2..]].concat();
    let script = format!("{} init", env!("CARGO_BIN_EXE_loopness"));

    let text = in_terminal(&sandbox, &["LOOPNESS_MODEL_TIMEOUT=1"], &script, &steps);

    assert!(text.contains("\nexit=0"), "{text}");
    let saved = read(&sandbox.path("work/.loopness/loopness.toml"));
    assert!(saved.contains("model = \"gemini-4-hydrogen\""), "{saved}");
    assert_eq!(sandbox.calls("agy"), ["models"]);
}

#[test]
fn sc567_the_program_ignores_the_stop_signal() {
    let sandbox = only_agy("");
    let pids = sandbox.path("pids");
    // The child ignores the signal too.
    let body = format!(
        "trap '' TERM\n/bin/sleep 600 &\necho \"$$ $!\" > '{}'\n\
         while :; do /bin/sleep 1; done",
        pids.display()
    );
    sandbox.recorder("agy", &body);
    sandbox.link("stty");
    let server = TmuxServer::new();
    let script = format!("{} init", env!("CARGO_BIN_EXE_loopness"));
    let limit = ["LOOPNESS_MODEL_TIMEOUT=1".to_string()];
    let pane = sandbox.terminal_script(&server, "work", &limit, &script);
    for (text, keys) in BEFORE_AGENTS {
        wait_for(&server.tmux, &pane, text);
        type_keys(&server, &pane, keys);
    }
    let start = std::time::Instant::now();

    wait_for(&server.tmux, &pane, "❯ 1. Gemini Hydrogen 4");

    // The limit is 1 second.
    let time = start.elapsed();
    assert!(time < std::time::Duration::from_secs(4), "{time:?}");
    let pids = read(&pids);
    assert_eq!(pids.split_whitespace().count(), 2, "{pids}");
    for pid in pids.split_whitespace() {
        let lives = || {
            let output = process::output(Command::new("kill").args(["-0", pid]));
            output.unwrap().status.success()
        };
        // The system removes an ended process some moments later.
        while lives() {
            assert!(start.elapsed() < std::time::Duration::from_secs(8), "{pid}");
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}

#[test]
fn sc567_a_config_with_the_cli_of_the_command() {
    let sandbox = only_agy(AGY_MODELS);
    success(&init(&sandbox, "[agents]\ncli = \"antigravity\"\n"));
    sandbox.fake("claude", "echo '2.1.355 (Claude Code)'");
    // Antigravity CLI is the first CLI and the default. The person selects Claude Code.
    let steps = [
        ("❯ 1. Antigravity CLI", "2 Enter"),
        ("❯ 2. Opus 5.6", "Enter"),
    ];
    let steps = [&BEFORE_AGENTS[..], &steps, &END[1..]].concat();

    let text = init_in_terminal(&sandbox, &steps);

    assert!(text.contains("\nexit=0"), "{text}");
    let saved = read(&sandbox.path("work/.loopness/loopness.toml"));
    assert!(saved.contains("cli = \"claude\""), "{saved}");
    assert_eq!(sandbox.calls("agy"), [""; 0]);
}

#[test]
fn sc567_init_with_no_person_runs_no_command() {
    let sandbox = only_agy(AGY_MODELS);
    write(&sandbox.path("answers.toml"), "");
    let answers = sandbox.path("answers.toml");
    let answers = answers.to_str().unwrap();
    for args in [&["init"][..], &["init", "--answers", answers]] {
        let output = process::output(
            sandbox
                .command(env!("CARGO_BIN_EXE_loopness"))
                .current_dir(sandbox.path("work"))
                .env("LOOPNESS_MODEL_CHECK", "1")
                .args(args)
                .stdin(std::process::Stdio::null()),
        )
        .unwrap();
        let text = success(&output);
        assert!(text.contains("1. gemini-4-hydrogen\n"), "{text}");
    }
    assert_eq!(sandbox.calls("agy"), [""; 0]);
}

#[test]
fn sc568_init_with_no_model_check() {
    let sandbox = only_agy(AGY_MODELS);
    let steps = [("❯ 1. Gemini Hydrogen 4", "Enter")];
    let steps = [&BEFORE_AGENTS[..], &steps, &END[1..]].concat();
    let script = format!("{} init", env!("CARGO_BIN_EXE_loopness"));

    let text = in_terminal(&sandbox, &["LOOPNESS_MODEL_CHECK=0"], &script, &steps);

    assert!(text.contains("\nexit=0"), "{text}");
    assert_eq!(sandbox.calls("agy"), [""; 0]);
}

#[test]
fn sc428_init_offers_the_models_of_the_catalog() {
    let sandbox = Sandbox::complete();
    sandbox.remove("claude");
    sandbox.fake("codex", "echo 'codex-cli 0.179.0'");

    let text = success(&init(&sandbox, ""));

    assert!(
        text.contains("      1. gpt-6-luna\n      2. gpt-5.6-luna\n  ? Model?"),
        "{text}"
    );
    assert!(!text.contains("gpt-5.6-terra"), "{text}");
    let saved = read(&sandbox.path("work/.loopness/loopness.toml"));
    assert!(saved.contains("model = \"gpt-6-luna\""), "{saved}");
}

#[test]
fn sc432_init_with_no_terminal_keeps_a_hidden_model() {
    let sandbox = codex_with_cache();
    let agents = "[agents]\ncli = \"codex\"\n";
    success(&init(
        &sandbox,
        &format!("{agents}model = \"gpt-c\"\neffort = \"low\"\n"),
    ));

    let text = success(&init(&sandbox, agents));

    let saved = common::read(&sandbox.path("work/.loopness/loopness.toml"));
    assert!(saved.contains("model = \"gpt-c\""), "{text}\n{saved}");
    assert!(saved.contains("effort = \"low\""), "{saved}");
}

/// The table `[git]` of the config of `work`.
fn git_table(sandbox: &Sandbox) -> String {
    let text = read(&sandbox.path("work/.loopness/loopness.toml"));
    let git = text.split("[git]\n").nth(1).expect(&text);
    git.split("\n\n").next().unwrap_or_default().to_string()
}

/// The steps of a new project in the empty folder `work`, with `ship` at the question of the ship
/// way. Each other question gets its default.
fn ship_steps(ship: (&'static str, &'static str)) -> Vec<(&'static str, &'static str)> {
    let steps = [
        (NAME, "Enter"),
        (FLOW, "Enter"),
        (RELEASE, "Enter"),
        ship,
        (NEW, "Enter"),
    ];
    [&steps[..], &END].concat()
}

#[test]
fn sc546_the_question_of_the_ship_way() {
    let sandbox = Sandbox::complete();

    // The cursor is on `person` when the question shows: it is the default.
    let text = init_in_terminal(
        &sandbox,
        &ship_steps(("❯ 1. person: you commit and merge", "2 Enter")),
    );

    assert!(text.contains("\nexit=0"), "{text}");
    assert!(git_table(&sandbox).contains("ship = \"ask\""), "{text}");
    let info = success(&sandbox.loopness("work", &["info"]));
    assert!(info.lines().any(|line| line == "ship: ask"), "{info}");
    let summary = text.split("Your answers").nth(1).expect(&text);
    assert!(
        summary
            .lines()
            .any(|line| line.trim_start().starts_with("Ship way ")
                && line.ends_with(" ask: the Architect asks you after each SHIP")),
        "{text}"
    );
}

#[test]
fn sc547_the_ship_way_in_an_answers_file() {
    let sandbox = Sandbox::complete();

    let text = success(&init(&sandbox, "[git]\nship = \"auto\"\n"));

    assert!(git_table(&sandbox).contains("ship = \"auto\""), "{text}");
    assert_eq!(
        config::load(&sandbox.path("work")).unwrap().git.ship,
        Ship::Auto
    );
    // The answer of the file, with no option list: no question.
    assert!(
        text.contains("  ? Who commits and merges after SHIP? auto\n"),
        "{text}"
    );
    assert!(!text.contains("person: you commit and merge"), "{text}");

    let sandbox = Sandbox::complete();
    success(&init(&sandbox, "[project]\nname = \"shop\"\n"));
    assert!(git_table(&sandbox).contains("ship = \"person\""));

    let sandbox = Sandbox::complete();
    let output = init(&sandbox, "[git]\nship = \"yes\"\n");
    assert_eq!(output.status.code(), Some(2));
    let error = String::from_utf8_lossy(&output.stderr);
    for value in ["person", "ask", "auto"] {
        assert!(error.contains(&format!("`{value}`")), "{error}");
    }
    assert!(!sandbox.path("work/.loopness/loopness.toml").exists());
}

#[test]
fn sc548_init_in_a_project_that_has_the_key_ship() {
    let sandbox = Sandbox::complete();
    success(&init(&sandbox, "[project]\nname = \"shop\"\n"));
    let path = sandbox.path("work/.loopness/loopness.toml");
    let text = read(&path).replace("ship = \"person\"\n", "ship = \"ask\" # my way\n");
    write(&path, &text);
    let before = git_table(&sandbox);
    assert!(before.contains("ship = \"ask\" # my way"), "{before}");

    let text = init_in_terminal(
        &sandbox,
        &ship_steps(("❯ 2. ask: the Architect asks you after each SHIP", "Enter")),
    );

    assert!(text.contains("\nexit=0"), "{text}");
    assert_eq!(git_table(&sandbox), before);

    let text = init_in_terminal(&sandbox, &ship_steps((SHIP, "3 Enter")));
    assert!(text.contains("\nexit=0"), "{text}");
    let after = git_table(&sandbox);
    assert_eq!(
        after,
        before.replace("ship = \"ask\" # my way", "ship = \"auto\" # my way")
    );

    // With no terminal, the question gets its default.
    let text = success(&init(&sandbox, ""));
    let default = "  ? Who commits and merges after SHIP? auto: the agents commit and merge through a pull request\n";
    assert!(text.contains(default), "{text}");
    assert_eq!(git_table(&sandbox), after);
}
