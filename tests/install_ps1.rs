//! The scenarios SC285 (Windows only, CI) and SC287 (Linux and macOS) of
//! `docs/scenarios/release.md`: `install.ps1`.

#[cfg(unix)]
mod common;

use std::fs;
use std::path::Path;
#[cfg(windows)]
use std::process::Output;

#[cfg(windows)]
/// Run `install.ps1` with a fake `wsl.cmd` first on the `PATH`. The fake writes its arguments to
/// `wsl.log`. With `distribution` false, it fails as `wsl` with no distribution.
fn install(folder: &Path, distribution: bool) -> (Output, String) {
    let fake = folder.join("wsl.cmd");
    let log = folder.join("wsl.log");
    let exit = if distribution { 0 } else { 1 };
    fs::write(
        &fake,
        format!(
            "@echo off\r\necho %*>> \"{}\"\r\nexit /b {exit}\r\n",
            log.display()
        ),
    )
    .unwrap();
    let path = format!(
        "{};{}",
        folder.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let output = loopness::process::output(
        std::process::Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("install.ps1"))
            .env("PATH", path)
            // `.CMD` first: the fake `wsl.cmd` wins over `wsl.exe` also with a search by extension.
            .env("PATHEXT", ".CMD;.EXE;.BAT;.COM")
            .env(
                "LOOPNESS_INSTALLER_URL",
                "https://example.invalid/loopness-installer.sh",
            ),
    )
    .expect("run powershell");
    (output, fs::read_to_string(&log).unwrap_or_default())
}

#[cfg(windows)]
fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[cfg(windows)]
#[test]
fn sc285_install_ps1() {
    let folder = tempfile::tempdir().unwrap();
    let (output, log) = install(folder.path(), true);
    assert_eq!(output.status.code(), Some(0), "{}\n{log}", text(&output));
    let calls: Vec<&str> = log.lines().collect();
    assert_eq!(calls.len(), 2, "{log}");
    assert!(calls[0].contains("exit 0"), "{log}");
    assert!(
        calls[1].contains("https://example.invalid/loopness-installer.sh")
            && calls[1].contains("curl")
            && calls[1].contains("wget"),
        "{log}"
    );
    assert!(text(&output).contains("Open WSL"), "{}", text(&output));

    let folder = tempfile::tempdir().unwrap();
    let (output, log) = install(folder.path(), false);
    assert_eq!(output.status.code(), Some(1), "{}\n{log}", text(&output));
    assert!(text(&output).contains("wsl --install"), "{}", text(&output));
    assert_eq!(log.lines().count(), 1, "only the check: {log}");
}

/// The shell command of `install.ps1` for the installer at `url`: the text of `$template`, with
/// `''` as `'` and `{0}` as the URL.
#[cfg(unix)]
fn shell_command(url: &str) -> String {
    let script =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("install.ps1")).unwrap();
    let line = script
        .lines()
        .find(|line| line.trim_start().starts_with("$template = '"))
        .expect("a line `$template = '...'` in install.ps1");
    let text = line.trim_start().trim_start_matches("$template = '");
    let text = text.strip_suffix('\'').expect("the template ends with '");
    text.replace("''", "'").replace("{0}", url)
}

#[cfg(unix)]
#[test]
fn sc287_the_shell_command_of_install_ps1() {
    let sandbox = common::Sandbox::complete();
    for program in ["mktemp", "rm"] {
        sandbox.link(program);
    }
    let mark = sandbox.path("mark");
    // A fake download program: it writes an installer that writes the mark, into the file of `-o`
    // or `-qO`, or to its output. With `FAIL`, it fails as curl does for a missing file.
    let fake = format!(
        "[ -n \"$FAIL\" ] && exit 22\n\
         out=/dev/stdout\n\
         while [ $# -gt 0 ]; do case \"$1\" in -o|-qO) out=$2; shift ;; esac; shift; done\n\
         printf 'printf %s > {}\\n' \"$(basename $0)\" > \"$out\"",
        mark.display()
    );
    sandbox.link("basename");
    sandbox.fake("curl", &fake);
    let run = |fail: bool| {
        let mut command = sandbox.command(sandbox.path("bin/sh"));
        command.arg("-c").arg(shell_command(
            "https://example.invalid/loopness-installer.sh",
        ));
        if fail {
            command.env("FAIL", "1");
        }
        loopness::process::output(&mut command).unwrap()
    };

    let output = run(false);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(common::read(&mark), "curl");

    fs::remove_file(&mark).unwrap();
    let output = run(true);
    assert_ne!(output.status.code(), Some(0), "{output:?}");
    assert!(!mark.exists(), "no installer runs after a failed download");

    fs::remove_file(sandbox.path("bin/curl")).unwrap();
    sandbox.fake("wget", &fake);
    let output = run(false);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(common::read(&mark), "wget");
}
