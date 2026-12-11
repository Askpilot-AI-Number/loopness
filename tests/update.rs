//! The scenarios of `docs/scenarios/update.md`.
#![cfg(unix)]

mod common;

use common::{Sandbox, TmuxServer, read, wait_for, write};
use loopness::mux::Mux;
use std::fs;

const MANAGED: &str = "work/.loopness/.gitignore";

/// A sandbox with a project in `work`.
fn project() -> Sandbox {
    let sandbox = Sandbox::complete();
    write(
        &sandbox.path("answers.toml"),
        "[project]\nname = \"shop\"\n",
    );
    let answers = sandbox.path("answers.toml");
    let output = sandbox.loopness("work", &["init", "--answers", answers.to_str().unwrap()]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    sandbox
}

/// The standard output of `loopness ARGS` in `work`, after a check of the exit code 0.
fn run(sandbox: &Sandbox, args: &[&str]) -> String {
    let output = sandbox.loopness("work", args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn has_step(output: &str, action: &str, path: &str) -> bool {
    output
        .lines()
        .any(|line| line.split_whitespace().eq([action, path]))
}

#[test]
fn sc60_update_adds_a_missing_file() {
    let sandbox = project();
    let managed = read(&sandbox.path(MANAGED));
    fs::remove_file(sandbox.path(MANAGED)).unwrap();

    let output = run(&sandbox, &["update"]);

    assert_eq!(read(&sandbox.path(MANAGED)), managed);
    assert!(has_step(&output, "add", ".loopness/.gitignore"), "{output}");
}

#[test]
fn sc61_update_and_a_changed_file() {
    let sandbox = project();
    let managed = read(&sandbox.path(MANAGED));
    write(&sandbox.path(MANAGED), "mine/\n");

    run(&sandbox, &["update"]);
    assert_eq!(read(&sandbox.path(MANAGED)), "mine/\n");

    run(&sandbox, &["update", "--on-conflict", "replace"]);
    assert_eq!(read(&sandbox.path(MANAGED)), managed);
}

#[test]
fn sc62_a_dry_run_of_update() {
    let sandbox = project();
    fs::remove_file(sandbox.path(MANAGED)).unwrap();

    let output = run(&sandbox, &["update", "--dry-run"]);

    assert!(has_step(&output, "add", ".loopness/.gitignore"), "{output}");
    assert!(!sandbox.path(MANAGED).exists());
}

#[test]
fn sc63_diff() {
    let sandbox = project();
    assert_eq!(run(&sandbox, &["diff"]), "No local change.\n");

    let text = read(&sandbox.path(MANAGED)) + "build/\n";
    write(&sandbox.path(MANAGED), &text);
    let output = run(&sandbox, &["diff"]);

    assert!(
        output
            .starts_with("--- .loopness/.gitignore (yours)\n+++ .loopness/.gitignore (managed)\n"),
        "{output}"
    );
    assert!(output.lines().any(|line| line == "-build/"), "{output}");
}

#[test]
fn sc64_a_command_outside_a_project() {
    let sandbox = Sandbox::complete();

    let output = sandbox.loopness("work", &["update"]);

    assert!(String::from_utf8_lossy(&output.stderr).starts_with("loopness: no project"));
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn sc71_update_in_a_terminal() {
    let sandbox = project();
    let text = read(&sandbox.path(MANAGED)) + "build/\n";
    write(&sandbox.path(MANAGED), &text);
    let server = TmuxServer::new();
    let pane = sandbox.terminal(&server, "work", &["update"]);
    let question = "show the difference? [1]:";

    wait_for(&server.tmux, &pane, question);
    server.tmux.send_text(&pane, "3").unwrap();
    server.tmux.send_enter(&pane).unwrap();
    wait_for(&server.tmux, &pane, "-build/");
    server.tmux.send_text(&pane, "1").unwrap();
    server.tmux.send_enter(&pane).unwrap();
    wait_for(&server.tmux, &pane, "exit=0");

    assert_eq!(read(&sandbox.path(MANAGED)), text);
}
