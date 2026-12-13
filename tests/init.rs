//! The scenarios of `docs/scenarios/init.md`.
#![cfg(unix)]

mod common;

use common::{GH_SIGNED_IN, Sandbox, TmuxServer, read, wait_for, write};
use loopness::config::{self, Exec, Flow, Host, Vcs};
use loopness::mux::Mux;
use std::process::Output;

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

    success(&init(&sandbox, ""));

    let config = config::load(&sandbox.path("work")).unwrap();
    let paths: Vec<_> = config.services.iter().map(|s| s.path_text()).collect();
    assert_eq!(paths, [".", "api", "web"]);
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

    let head = std::process::Command::new(sandbox.path("bin/git"))
        .args([
            "-C",
            sandbox.path("work/billing").to_str().unwrap(),
            "symbolic-ref",
            "HEAD",
        ])
        .output()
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

#[test]
fn sc59_init_in_a_terminal() {
    let sandbox = Sandbox::complete();
    sandbox.repository("work/api");
    sandbox.repository("work/web");
    std::fs::create_dir_all(sandbox.path("work/docs")).unwrap();
    sandbox.recorder("gh", &gh_with_repo_create(0));
    let server = TmuxServer::new();
    let pane = sandbox.terminal(&server, "work", &["init"]);
    let answer = |prompt: &str, text: &str| {
        wait_for(&server.tmux, &pane, prompt);
        server.tmux.send_text(&pane, text).unwrap();
        server.tmux.send_enter(&pane).unwrap();
    };

    answer("Project name? [work]:", "market");
    answer("Git flow? [1]:", "2");
    answer("Release branch? [main]:", "");
    answer("Integration branch? [develop]:", "");
    answer("GitHub owner of a new repository? [1]:", "");
    answer(
        "Which folders are services? Numbers, all or none [all]:",
        "2",
    );
    answer(
        "Add a folder as a service? Its path, or empty for no:",
        "docs",
    );
    answer("Add a folder as a service? Its path, or empty for no:", "");
    answer("Make a new service? Its name, or empty for no:", "billing");
    answer("Make the GitHub repository octo/billing? [y/N]", "y");
    answer("Who can see it? [1]:", "2");
    answer("Make a new service? Its name, or empty for no:", "");
    answer("Model? [", "");
    answer("Effort? [", "");
    answer(
        "Do the agents write in Simplified Technical English (ASD-STE100)? [Y/n]",
        "",
    );
    answer("Apply this plan? [Y/n]", "");
    wait_for(&server.tmux, &pane, "exit=0");

    let config = config::load(&sandbox.path("work")).expect("a valid config");
    assert_eq!(config.project.name, "market");
    let names: Vec<_> = config.services.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["web", "docs", "billing"]);
    assert_eq!(config.git.flow, Flow::Integration);
    assert!(sandbox.path("work/billing/.git").is_dir());
    assert_eq!(config.vcs.map(|vcs| vcs.owner).as_deref(), Some("octo"));
    let create = format!(
        "repo create octo/billing --public --source {} --remote origin",
        sandbox.real("work").join("billing").display()
    );
    let calls = sandbox.calls("gh");
    assert!(calls.contains(&create), "no `{create}` in {calls:?}");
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
        (Some("claude-opus-5-5"), Some("high"))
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
