//! The scenarios of `docs/scenarios/update.md`.
#![cfg(unix)]

mod common;

use common::{Mode, Sandbox, TmuxServer, read, wait_for, write};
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
    sandbox.link("stty");
    let server = TmuxServer::new();
    let pane = sandbox.terminal(&server, "work", &["update"]);
    let title = format!(
        "  {} has a change of yours",
        MANAGED.trim_start_matches("work/")
    );

    let screen = wait_for(&server.tmux, &pane, "3. Show the difference");
    assert!(screen.contains(&title), "{screen}");
    assert!(
        screen.contains("\n  ❯ 1. Keep your change     the file stays as it is\n"),
        "{screen}"
    );
    // The question draws its rows again in the same place, and only after a change.
    server.raw(&["send-keys", "-t", &pane.0, "Down"]);
    let screen = wait_for(&server.tmux, &pane, "❯ 2. Replace it");
    assert_eq!(screen.matches(&title).count(), 1, "{screen}");
    std::thread::sleep(std::time::Duration::from_millis(700));
    assert_eq!(server.tmux.capture(&pane).unwrap(), screen);
    // A narrower window: the wide rows take more lines, and the form draws over all of them.
    server.raw(&["resize-window", "-t", "=loopness:", "-x", "60", "-y", "24"]);
    let line = format!("\n{}\n", "─".repeat(60));
    let start = std::time::Instant::now();
    let screen = loop {
        let screen = server.tmux.capture(&pane).unwrap();
        if screen.matches(&line).count() == 2 && screen.contains("❯ 2. Replace it") {
            break screen;
        }
        assert!(start.elapsed().as_secs() < 10, "{screen}");
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    assert_eq!(screen.matches(&title).count(), 1, "{screen}");
    server.raw(&["send-keys", "-t", &pane.0, "3", "Enter"]);
    // The difference, then the same question again, below it.
    let start = std::time::Instant::now();
    loop {
        let screen = server.tmux.capture(&pane).unwrap();
        let after = screen.split("-build/").nth(1).unwrap_or_default();
        if after.contains("❯ 1. Keep your change") {
            break;
        }
        assert!(start.elapsed().as_secs() < 10, "{screen}");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    // Ctrl-C keeps the change.
    server.raw(&["send-keys", "-t", &pane.0, "C-c"]);
    let screen = wait_for(&server.tmux, &pane, "exit=0");
    assert!(screen.contains("✓ Update done."), "{screen}");

    assert_eq!(read(&sandbox.path(MANAGED)), text);
}

#[test]
fn sc352_the_edges_of_the_managed_files() {
    let sandbox = project();
    let architect = sandbox.path("work/.loopness/the-architect");

    // No lock: each managed file that is equal is adopted. A CLAUDE.md of the person, with no
    // AGENTS.md, gets the place of AGENTS.md, but the folder is read-only.
    fs::remove_file(sandbox.path("work/.loopness/loopness.lock")).unwrap();
    fs::remove_file(architect.join("AGENTS.md")).unwrap();
    write(&architect.join("CLAUDE.md"), "# My notes\n");
    let mode = Mode::set(&architect, 0o555, 0o755);
    let output = sandbox.loopness("work", &["update"]);
    drop(mode);
    let text = String::from_utf8_lossy(&output.stdout);
    for path in [".loopness/.gitignore", ".loopness/codereview/AGENTS.md"] {
        assert!(has_step(&text, "adopt", path), "{text}");
    }
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains(
            "cannot rename .loopness/the-architect/CLAUDE.md to .loopness/the-architect/AGENTS.md"
        ),
        "{error}"
    );
    run(&sandbox, &["update"]);
    assert_eq!(
        read(&architect.join("AGENTS.md")).lines().next(),
        Some("# My notes")
    );

    // A link of the skills that Loopness cannot make: its folder is read-only.
    let link = architect.join(".agents/skills");
    fs::remove_file(&link).unwrap();
    let mode = Mode::set(&architect.join(".agents"), 0o555, 0o755);
    let output = sandbox.loopness("work", &["update"]);
    drop(mode);
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains(&format!(
            "cannot make the link {}",
            sandbox
                .real("work")
                .join(".loopness/the-architect/.agents/skills")
                .display()
        )),
        "{error}"
    );

    // A person replaces a changed file with the managed version.
    run(&sandbox, &["update"]);
    let managed = read(&sandbox.path(MANAGED));
    write(&sandbox.path(MANAGED), &(managed.clone() + "build/\n"));
    let server = TmuxServer::new();
    sandbox.link("stty");
    let pane = sandbox.terminal(&server, "work", &["update"]);
    wait_for(&server.tmux, &pane, "2. Replace it");
    server.raw(&["send-keys", "-t", &pane.0, "Down", "Enter"]);
    wait_for(&server.tmux, &pane, "exit=0");
    assert_eq!(read(&sandbox.path(MANAGED)), managed);
}

#[test]
fn sc369_update_with_the_decision_keep() {
    let sandbox = project();
    write(&sandbox.path(MANAGED), "mine/\n");
    let server = TmuxServer::new();

    let pane = sandbox.terminal(&server, "work", &["update", "--on-conflict", "keep"]);

    let screen = wait_for(&server.tmux, &pane, "exit=0");
    assert!(!screen.contains("Show the difference"), "{screen}");
    assert_eq!(read(&sandbox.path(MANAGED)), "mine/\n");
}
