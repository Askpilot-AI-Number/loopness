//! The scenarios of `docs/scenarios/cli.md`.

use std::process::Command;

fn loopness() -> Command {
    Command::new(env!("CARGO_BIN_EXE_loopness"))
}

#[test]
fn sc1_version_prints_the_name_and_the_version() {
    let output = loopness()
        .arg("--version")
        .output()
        .expect("loopness must start");

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("loopness {}\n", loopness::VERSION)
    );
}

#[test]
fn sc2_help_prints_the_usage() {
    let output = loopness()
        .arg("--help")
        .output()
        .expect("loopness must start");

    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Usage: loopness"), "no usage line in: {text}");
    assert!(text.contains("--version"), "no --version option in: {text}");
}

#[test]
fn sc3_no_argument_prints_the_help_as_an_error() {
    let output = loopness().output().expect("loopness must start");

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(text.contains("Usage: loopness"), "no usage line in: {text}");
}
