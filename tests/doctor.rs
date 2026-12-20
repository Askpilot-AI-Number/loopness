//! The scenarios of `docs/scenarios/doctor.md`. The fake programs are shell scripts, so these tests
//! run on Linux and macOS.
#![cfg(unix)]

mod common;

use common::{
    DOCKER_RUNS, DOCKER_STOPPED, GH_NO_NETWORK, GH_SIGNED_IN, GH_SIGNED_OUT, Sandbox, write,
};
use loopness::catalog;
use loopness::detect::{git, program};

/// A valid config with no service.
const SHOP: &str = "schema = 1\n\n[project]\nname = \"shop\"\n\n[git]\nflow = \"trunk\"\nrelease = \"main\"\n\n\
                    [agents]\ncli = \"claude\"\n";

/// `line` is a line of `output`.
fn assert_line(output: &str, line: &str) {
    assert!(
        output.lines().any(|l| l == line),
        "no line `{line}` in:\n{output}"
    );
}

/// A line of `output` starts with `start`.
fn assert_line_start(output: &str, start: &str) {
    assert!(
        output.lines().any(|l| l.starts_with(start)),
        "no line that starts with `{start}` in:\n{output}"
    );
}

#[test]
fn sc22_the_system_line() {
    let sandbox = Sandbox::complete();

    let (output, _) = sandbox.doctor("work");

    assert_line(
        &output,
        &format!(
            "  ok    {} {}",
            std::env::consts::OS,
            std::env::consts::ARCH
        ),
    );
    assert_line_start(&output, "  note  no package manager found");

    sandbox.fake("brew", "exit 0");
    let (output, _) = sandbox.doctor("work");
    assert_line(&output, "  ok    package manager: brew");
}

#[test]
fn sc23_each_tool_with_its_version() {
    let sandbox = Sandbox::complete();
    sandbox.fake("gh", GH_SIGNED_IN);
    sandbox.fake("docker", DOCKER_RUNS);

    let (output, code) = sandbox.doctor("work");

    assert_line_start(&output, "  ok    git 2.");
    assert_line(&output, "  ok    tmux 3.7c");
    assert_line(&output, "  ok    GitHub CLI 2.100.0");
    assert_line(&output, "  ok    Docker 29.8.0: the Docker server runs");
    assert_eq!(code, 0, "{output}");
}

#[test]
fn sc24_a_required_tool_is_missing() {
    let sandbox = Sandbox::complete();
    sandbox.remove("tmux");
    sandbox.fake("brew", "exit 0");

    let (output, code) = sandbox.doctor("work");

    assert_line(
        &output,
        "  fail  tmux: not found. Install command: brew install tmux",
    );
    assert_eq!(code, 1);
}

#[test]
fn sc25_no_package_manager_has_the_tool() {
    let sandbox = Sandbox::complete();
    sandbox.remove("tmux");

    let (output, _) = sandbox.doctor("work");

    assert_line(
        &output,
        "  fail  tmux: not found. Install page: https://github.com/tmux/tmux/wiki/Installing",
    );
}

#[test]
fn sc26_an_optional_tool_is_missing() {
    let sandbox = Sandbox::complete();

    let (output, code) = sandbox.doctor("work");

    assert_line_start(&output, "  note  Docker: not found.");
    assert_eq!(code, 0, "{output}");
}

#[test]
fn sc27_the_docker_server_does_not_run() {
    let sandbox = Sandbox::complete();
    sandbox.fake("docker", DOCKER_STOPPED);

    let (output, _) = sandbox.doctor("work");

    assert_line(
        &output,
        "  note  Docker 29.8.0: the Docker server does not run. Start Docker.",
    );
}

#[test]
fn sc28_the_git_user() {
    let sandbox = Sandbox::complete();

    let (output, _) = sandbox.doctor("work");
    assert_line(
        &output,
        "  ok    git user: Test Person <test-person@localhost>",
    );

    sandbox.git_config("[user]\n\tname = Test Person\n");
    let (output, code) = sandbox.doctor("work");
    assert_line_start(
        &output,
        "  fail  git user: the git config has no user.email.",
    );
    assert_eq!(code, 1);
}

#[test]
fn sc29_the_github_account() {
    let sandbox = Sandbox::complete();
    sandbox.fake("gh", GH_SIGNED_IN);

    let (output, _) = sandbox.doctor("work");
    assert_line(
        &output,
        "  ok    GitHub account: octo (organizations: org-a, org-b)",
    );

    sandbox.fake("gh", GH_SIGNED_OUT);
    let (output, _) = sandbox.doctor("work");
    assert_line(
        &output,
        "  note  GitHub: gh is not signed in. Run: gh auth login",
    );

    sandbox.fake("gh", GH_NO_NETWORK);
    let (output, _) = sandbox.doctor("work");
    assert_line(
        &output,
        "  note  GitHub: gh failed: error connecting to api.github.com",
    );
}

#[test]
fn sc30_the_ai_agent_clis() {
    let sandbox = Sandbox::complete();

    let (output, code) = sandbox.doctor("work");
    assert_line(&output, "  ok    Claude Code 2.1.345");
    for cli in catalog::clis_with(None)
        .unwrap()
        .clis
        .iter()
        .filter(|cli| cli.key != "claude")
    {
        assert_line(
            &output,
            &format!(
                "  note  {} ({}): not found. Install command: {}",
                cli.label, cli.program, cli.install["script"]
            ),
        );
    }
    assert_eq!(code, 0, "{output}");

    sandbox.remove("claude");
    let (output, code) = sandbox.doctor("work");
    assert_line_start(&output, "  fail  no AI agent CLI found.");
    assert_eq!(code, 1);
}

#[test]
fn sc31_the_services_of_the_project() {
    let sandbox = Sandbox::complete();
    write(
        &sandbox.path("work/.loopness/loopness.toml"),
        &format!(
            "{SHOP}\n[[services]]\nname = \"api\"\npath = \"api\"\nexec = \"host\"\n\n\
             [[services]]\nname = \"web\"\npath = \"web\"\nexec = \"host\"\n"
        ),
    );
    write(&sandbox.path("work/api/src/main.rs"), "fn main() {}\n");
    write(&sandbox.path("work/api/src/lib.rs"), "\n");
    sandbox.git("work", &["init", "--quiet"]);
    sandbox.git("work", &["add", "."]);

    let (output, code) = sandbox.doctor("work/api");

    assert_line_start(&output, "  ok    project shop: ");
    assert_line(&output, "  ok    service api (api): Rust");
    assert_line(
        &output,
        "  fail  service web (web): the folder does not exist",
    );
    assert_eq!(code, 1);
}

#[test]
fn sc32_the_main_language_of_a_service() {
    let sandbox = Sandbox::complete();
    for name in [
        "a.py",
        "b.py",
        "pkg/c.py",
        "d.ts",
        "README.md",
        "docs/guide.md",
        "Makefile",
        ".bashrc",
    ] {
        write(&sandbox.path(&format!("work/mixed/{name}")), "\n");
    }
    write(&sandbox.path("work/text/README.md"), "\n");
    write(&sandbox.path("work/text/Makefile"), "\n");
    sandbox.git("work", &["init", "--quiet"]);
    sandbox.git("work", &["add", "."]);
    let catalog = catalog::languages().unwrap();
    let git_path = program::find("git").unwrap();

    let found = git::languages(&git_path, &sandbox.path("work/mixed"), &catalog).unwrap();
    let found: Vec<_> = found
        .iter()
        .map(|(language, count)| (language.label.as_str(), *count))
        .collect();
    assert_eq!(found, [("Python", 3), ("TypeScript", 1)]);

    let found = git::languages(&git_path, &sandbox.path("work/text"), &catalog).unwrap();
    assert!(
        found.is_empty(),
        "found {:?}",
        found.iter().map(|(l, _)| &l.label).collect::<Vec<_>>()
    );
}

#[test]
fn sc33_no_project_or_a_config_or_a_lock_file_that_is_not_valid() {
    let sandbox = Sandbox::complete();

    let (output, code) = sandbox.doctor("work");
    assert_line(
        &output,
        "  note  no project: no .loopness/loopness.toml in this folder or a parent folder",
    );
    assert_eq!(code, 0, "{output}");

    write(
        &sandbox.path("work/.loopness/loopness.toml"),
        "schema = 1\n\n[project]\nname = \"shop\"\ncolour = \"red\"\n",
    );
    let (output, code) = sandbox.doctor("work");
    let fail = output
        .lines()
        .find(|l| l.starts_with("  fail  "))
        .unwrap_or_else(|| panic!("no fail line in:\n{output}"));
    assert!(fail.contains("loopness.toml"), "no file in: {fail}");
    assert!(
        output.contains("unknown field `colour`"),
        "no error in:\n{output}"
    );
    assert_eq!(code, 1);

    write(&sandbox.path("work/.loopness/loopness.toml"), SHOP);
    write(
        &sandbox.path("work/.loopness/loopness.lock"),
        "colour = 1\n",
    );
    let (output, code) = sandbox.doctor("work");
    assert_line_start(&output, "  ok    project shop: ");
    let fail = output
        .lines()
        .find(|l| l.starts_with("  fail  "))
        .unwrap_or_else(|| panic!("no fail line in:\n{output}"));
    assert!(fail.contains("loopness.lock"), "no file in: {fail}");
    assert_eq!(code, 1);
}

#[test]
fn sc359_the_edges_of_doctor() {
    let sandbox = Sandbox::complete();
    sandbox.fake(
        "gh",
        &GH_SIGNED_IN.replace("printf 'org-a\\norg-b\\n'", ":"),
    );
    write(
        &sandbox.path("work/.loopness/loopness.toml"),
        &format!(
            "{SHOP}\n[[services]]\nname = \"api\"\npath = \"api\"\nexec = \"host\"\n\n\
             [[services]]\nname = \"web\"\npath = \"web\"\nexec = \"host\"\n\n\
             [[services]]\nname = \"jobs\"\npath = \"jobs\"\nexec = \"host\"\n\n\
             [[services]]\nname = \"lite\"\npath = \"lite\"\nexec = \"host\"\n"
        ),
    );
    write(
        &sandbox.path("work/.loopness/loopness.lock"),
        "loopness = \"0.0.1\"\n\n[files]\n\"a.md\" = \"0\"\n",
    );
    // `api` has no file of a language, `web` is not in a git repository, and `jobs` and `lite` have
    // no folder.
    write(&sandbox.path("work/api/README.md"), "\n");
    sandbox.git("work/api", &["init", "--quiet"]);
    sandbox.git("work/api", &["add", "."]);
    std::fs::create_dir_all(sandbox.path("work/web")).unwrap();

    let (output, code) = sandbox.doctor("work");
    assert_line(&output, "  ok    GitHub account: octo (no organization)");
    assert_line(&output, "  ok    lock file: 1 files and 0 blocks");
    assert_line(&output, "  note  service api (api): no language found");
    assert_line_start(&output, "  note  service web (web): no language: ");
    assert_line(&output, "2 problems.");
    assert_eq!(code, 1);

    // With no git: the services with a folder have no language check.
    std::fs::remove_file(sandbox.path("bin/git")).unwrap();
    let (output, _) = sandbox.doctor("work");
    assert_line(&output, "  ok    service api (api)");

    // A git that cannot start, and a version with no number.
    let catalog = catalog::languages().unwrap();
    let error = git::languages(
        &sandbox.path("bin/git"),
        &sandbox.path("work/api"),
        &catalog,
    )
    .unwrap_err();
    assert_eq!(format!("{error:#}"), "cannot start git");
    assert!(program::version_at_least("next", "3.2"));
}
