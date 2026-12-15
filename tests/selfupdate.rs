//! The scenarios SC282 to SC284 of `docs/scenarios/release.md`: `loopness self-update`.
#![cfg(unix)]

mod common;

use common::{Sandbox, read, write};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Output;

/// The installed version.
const INSTALLED: &str = env!("CARGO_PKG_VERSION");

/// A sandbox with `curl`, and a repository of the releases in `releases/` with the tags `tags`. The
/// installer of the newest tag writes its arguments and its environment into `mark`.
fn releases(tags: &[&str]) -> Sandbox {
    let sandbox = Sandbox::complete();
    sandbox.link("curl");
    let folder = "releases";
    fs::create_dir_all(sandbox.path(folder)).unwrap();
    sandbox.git(folder, &["init", "--quiet", "-b", "main"]);
    write(&sandbox.path("releases/README.md"), "releases\n");
    sandbox.git(folder, &["add", "--all"]);
    sandbox.git(folder, &["commit", "--quiet", "-m", "start"]);
    for tag in tags {
        sandbox.git(folder, &["tag", tag]);
        let installer = sandbox.path(&format!(
            "releases/releases/download/{tag}/loopness-installer.sh"
        ));
        write(
            &installer,
            &format!(
                "printf 'tag={tag} dir=%s path=%s\\n' \"$LOOPNESS_INSTALL_DIR\" \"$LOOPNESS_NO_MODIFY_PATH\" > '{}'\n\
                 echo 'the installer ran'\n",
                sandbox.path("mark").display()
            ),
        );
    }
    sandbox
}

/// Run `program self-update` in the sandbox, with the repository of the releases.
fn self_update(sandbox: &Sandbox, program: &Path, extra: &[(&str, &Path)]) -> Output {
    let mut command = sandbox.command(program);
    command
        .current_dir(sandbox.path("home"))
        .arg("self-update")
        .env("LOOPNESS_RELEASES", sandbox.path("releases"));
    for (key, value) in extra {
        command.env(key, value);
    }
    command.output().expect("run loopness self-update")
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// A copy of the loopness program at `path` of the sandbox.
fn copy_program(sandbox: &Sandbox, path: &str) -> std::path::PathBuf {
    let target = sandbox.path(path);
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::copy(env!("CARGO_BIN_EXE_loopness"), &target).unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o755)).unwrap();
    target
}

#[test]
fn sc282_self_update_installs_a_newer_version() {
    let sandbox = releases(&[&format!("v{INSTALLED}"), "v99.0.0"]);
    let program = copy_program(&sandbox, "apps/bin/loopness");

    let output = self_update(&sandbox, &program, &[]);

    assert_eq!(output.status.code(), Some(0), "{}", text(&output));
    let all = text(&output);
    assert!(all.contains(INSTALLED) && all.contains("99.0.0"), "{all}");
    assert!(all.contains("the installer ran"), "{all}");
    let folder = fs::canonicalize(sandbox.path("apps/bin")).unwrap();
    assert_eq!(
        read(&sandbox.path("mark")),
        format!("tag=v99.0.0 dir={} path=1\n", folder.display())
    );
}

#[test]
fn sc283_no_newer_version_or_no_answer() {
    let sandbox = releases(&[&format!("v{INSTALLED}")]);
    let program = Path::new(env!("CARGO_BIN_EXE_loopness"));

    let output = self_update(&sandbox, program, &[]);

    assert_eq!(output.status.code(), Some(0), "{}", text(&output));
    assert!(
        text(&output).contains(&format!("loopness {INSTALLED} is the newest version")),
        "{}",
        text(&output)
    );
    assert!(!sandbox.path("mark").exists());

    let missing = sandbox.path("no-such-releases");
    let output = self_update(&sandbox, program, &[("LOOPNESS_RELEASES", &missing)]);
    assert_eq!(output.status.code(), Some(2), "{}", text(&output));
    assert!(
        text(&output).contains(&missing.display().to_string()),
        "{}",
        text(&output)
    );
}

#[test]
fn sc284_a_program_of_homebrew_or_of_cargo() {
    let sandbox = releases(&["v99.0.0"]);

    let brew = copy_program(
        &sandbox,
        &format!("brew/Cellar/loopness/{INSTALLED}/bin/loopness"),
    );
    let output = self_update(&sandbox, &brew, &[]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output));
    assert!(
        text(&output).contains("brew upgrade loopness"),
        "{}",
        text(&output)
    );
    assert!(!sandbox.path("mark").exists());

    let cargo = copy_program(&sandbox, "cargo/bin/loopness");
    write(
        &sandbox.path("cargo/.crates.toml"),
        &format!(
            "[v1]\n\"loopness {INSTALLED} (registry+https://github.com/rust-lang/crates.io-index)\" = [\"loopness\"]\n"
        ),
    );
    let home = sandbox.path("cargo");
    let output = self_update(&sandbox, &cargo, &[("CARGO_HOME", &home)]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output));
    assert!(
        text(&output).contains("cargo install --locked loopness"),
        "{}",
        text(&output)
    );
    assert!(!sandbox.path("mark").exists());

    write(
        &sandbox.path("cargo/.crates.toml"),
        &format!(
            "[v1]\n\"loopness {INSTALLED} (path+file:///srv/src/loopness)\" = [\"loopness\"]\n"
        ),
    );
    let output = self_update(&sandbox, &cargo, &[("CARGO_HOME", &home)]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output));
    assert!(
        text(&output).contains("/srv/src/loopness")
            && text(&output).contains("git pull")
            && text(&output).contains("cargo install --locked --path ."),
        "{}",
        text(&output)
    );
    assert!(!sandbox.path("mark").exists());
}

#[test]
fn sc368_the_errors_of_self_update() {
    let sandbox = releases(&["v99.0.0"]);
    let program = copy_program(&sandbox, "apps/bin/loopness");
    let installer = sandbox.path("releases/releases/download/v99.0.0/loopness-installer.sh");

    // An installer that fails.
    write(&installer, "exit 3\n");
    let output = self_update(&sandbox, &program, &[]);
    assert_ne!(output.status.code(), Some(0));
    assert!(
        text(&output).contains("the installer of v99.0.0 failed (exit status: 3)"),
        "{}",
        text(&output)
    );
    // No installer to download.
    fs::remove_file(&installer).unwrap();
    let output = self_update(&sandbox, &program, &[]);
    assert_ne!(output.status.code(), Some(0));
    assert!(
        text(&output).contains("curl cannot download "),
        "{}",
        text(&output)
    );
    // A repository with a URL.
    write(&installer, "echo 'the installer ran'\n");
    let url = format!("file://{}", sandbox.path("releases").display());
    let output = self_update(
        &sandbox,
        &program,
        &[("LOOPNESS_RELEASES", Path::new(&url))],
    );
    assert_eq!(output.status.code(), Some(0), "{}", text(&output));
    assert!(
        text(&output).contains("the installer ran"),
        "{}",
        text(&output)
    );
}
