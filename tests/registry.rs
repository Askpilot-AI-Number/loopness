//! The scenarios of `docs/scenarios/registry.md`.
#![cfg(unix)]

mod common;

use common::{Sandbox, write};
use loopness::config::registry::Registry;
use loopness::process;
use std::fs;

/// Run `loopness init` with the project name `name` in `folder`, with a git repository `api`.
fn init(sandbox: &Sandbox, folder: &str, name: &str) -> std::process::Output {
    sandbox.repository(&format!("{folder}/api"));
    write(
        &sandbox.path("answers.toml"),
        &format!("[project]\nname = \"{name}\"\n"),
    );
    let answers = sandbox.path("answers.toml");
    sandbox.loopness(folder, &["init", "--answers", answers.to_str().unwrap()])
}

fn registry(sandbox: &Sandbox) -> Registry {
    Registry::load(&sandbox.path("home/.config/loopness/projects.toml")).unwrap()
}

#[test]
fn sc46_init_adds_the_project_and_projects_shows_it() {
    let sandbox = Sandbox::complete();

    let output = init(&sandbox, "work/shop", "shop");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let projects = sandbox.loopness("work", &["projects"]);

    let entries = registry(&sandbox).projects;
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "shop");
    assert_eq!(entries[0].root, sandbox.real("work/shop"));
    let text = String::from_utf8_lossy(&projects.stdout);
    let line = format!("shop  {}", sandbox.real("work/shop").display());
    assert!(
        text.lines().any(|l| l == line),
        "no line `{line}` in:\n{text}"
    );
}

#[test]
fn sc47_2_projects_with_the_same_name() {
    let sandbox = Sandbox::complete();
    assert!(init(&sandbox, "work/a", "shop").status.success());

    let output = init(&sandbox, "work/b", "shop");

    assert_eq!(output.status.code(), Some(2));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains(&sandbox.real("work/a").display().to_string()),
        "{error}"
    );
    assert!(
        !sandbox.path("work/b/.loopness").exists(),
        "init changed the folder b"
    );

    fs::remove_file(sandbox.path("work/a/.loopness/loopness.toml")).unwrap();
    let output = init(&sandbox, "work/b", "shop");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let entries = registry(&sandbox).projects;
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].root, sandbox.real("work/b"));
}

#[test]
fn sc48_a_project_that_is_not_there() {
    let sandbox = Sandbox::complete();
    write(
        &sandbox.path("home/.config/loopness/projects.toml"),
        &format!(
            "[[projects]]\nname = \"shop\"\nroot = \"{}\"\n",
            sandbox.path("gone").display()
        ),
    );

    let output = sandbox.loopness("work", &["projects"]);

    let text = String::from_utf8_lossy(&output.stdout);
    let line = text
        .lines()
        .find(|l| l.starts_with("shop "))
        .unwrap_or_else(|| panic!("no line of shop in:\n{text}"));
    assert!(line.ends_with("missing"), "{line}");
}

#[test]
fn sc354_the_registry_with_no_home() {
    let sandbox = Sandbox::complete();
    assert!(init(&sandbox, "work/shop", "shop").status.success());
    let projects = |profile: &str| {
        let output = process::output(
            sandbox
                .command(env!("CARGO_BIN_EXE_loopness"))
                .env_remove("HOME")
                .env("USERPROFILE", sandbox.path(profile))
                .arg("projects"),
        )
        .unwrap();
        assert!(output.status.success());
        String::from_utf8_lossy(&output.stdout).into_owned()
    };

    // With no HOME, the registry is in the folder of USERPROFILE.
    let text = projects("home");
    assert!(text.starts_with("shop  "), "{text}");
    fs::create_dir_all(sandbox.path("other")).unwrap();
    let text = projects("other");
    assert_eq!(
        text,
        "No project. Run `loopness init` in the folder that holds your repositories.\n"
    );
}
