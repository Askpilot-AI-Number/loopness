//! The scenarios of `docs/scenarios/cli.md`.

use std::process::Command;

fn loopness() -> Command {
    Command::new(env!("CARGO_BIN_EXE_loopness"))
}

#[test]
fn sc1_version_prints_the_name_and_the_version() {
    let output =
        loopness::process::output(loopness().arg("--version")).expect("loopness must start");

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("loopness {}\n", loopness::VERSION)
    );
}

#[test]
fn sc2_help_prints_the_usage() {
    let output = loopness::process::output(loopness().arg("--help")).expect("loopness must start");

    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Usage: loopness"), "no usage line in: {text}");
    assert!(text.contains("--version"), "no --version option in: {text}");
}

#[test]
fn sc3_no_argument_outside_a_project() {
    let home = tempfile::TempDir::new().unwrap();
    let output = loopness::process::output(
        loopness()
            .current_dir(home.path())
            .env("HOME", home.path())
            .env_remove("XDG_CONFIG_HOME"),
    )
    .expect("loopness must start");

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(text.starts_with("loopness: no project"), "{text}");
}
