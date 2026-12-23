//! The scenarios SC384 to SC387 of `docs/scenarios/release.md`: `install.sh`, and the look of
//! `uninstall.sh`. And SC400 of `docs/scenarios/output.md` for the 2 scripts.
#![cfg(unix)]

mod common;

use common::{BANNER, Sandbox, TmuxServer, read, wait_for, write};
use loopness::process;
use std::fs;
use std::process::Stdio;

const INSTALL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh");
const UNINSTALL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/uninstall.sh");
const URL: &str =
    "https://github.com/Askpilot-AI-Number/loopness/releases/latest/download/loopness-installer.sh";
const GREEN: &str = "\x1b[38;2;97;197;84m";
const YELLOW: &str = "\x1b[38;2;244;191;79m";
const RED: &str = "\x1b[38;2;237;106;94m";

/// The lines of the installer of `dist` 0.34.0 that `install.sh` reads, the program, the receipt and
/// the line of a shell profile. `program` is the text of the program.
fn installer(program: &str) -> String {
    format!(
        r#"echo "downloading loopness 9.9.9 aarch64-apple-darwin" 1>&2
bin="$HOME/.local/bin"
echo "installing to $bin"
mkdir -p "$bin" "$HOME/.config/loopness"
cat > "$bin/loopness" <<'PROGRAM'
{program}
PROGRAM
chmod +x "$bin/loopness"
printf '{{"install_prefix":"%s","install_layout":"flat"}}\n' "$bin" > "$HOME/.config/loopness/loopness-receipt.json"
echo "everything's installed!"
"#
    )
}

const PROGRAM: &str = "#!/bin/sh\necho 'loopness 9.9.9'";
const PROFILE: &str = r#"printf '\n. "$HOME/.config/loopness/env.sh"\n' >> "$HOME/.zshrc""#;

/// A sandbox with the programs that the 2 scripts use, and with a `curl` that downloads the
/// installer `text`.
fn sandbox(text: &str) -> Sandbox {
    let sandbox = Sandbox::complete();
    for program in [
        "awk", "cat", "chmod", "cp", "cut", "grep", "mkdir", "mktemp", "rm", "rmdir", "sed", "stty",
    ] {
        sandbox.link(program);
    }
    fs::create_dir(sandbox.path("tmp")).unwrap();
    write(&sandbox.path("installer.sh"), text);
    download(&sandbox, "curl");
    sandbox
}

/// A fake `curl` or `wget`: it copies the installer to the file after `-o` or `-qO`.
fn download(sandbox: &Sandbox, name: &str) {
    sandbox.recorder(
        name,
        &format!(
            "while [ $# -gt 0 ]; do case \"$1\" in -o|-qO) cp '{}' \"$2\" ;; esac; shift; done",
            sandbox.path("installer.sh").display()
        ),
    );
}

/// Run the script `script` as in `curl … | sh`, with a pipe for the output. The result is the
/// output, then the error output, and the exit code.
fn piped(sandbox: &Sandbox, script: &str) -> (String, Option<i32>) {
    let output = common::output_with_streams(
        sandbox
            .command(sandbox.path("bin/sh"))
            .stdin(Stdio::from(fs::File::open(script).unwrap()))
            .env("TMPDIR", sandbox.path("tmp"))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    );
    let text = [output.stdout, output.stderr].concat();
    (
        String::from_utf8_lossy(&text).into_owned(),
        output.status.code(),
    )
}

/// Run the shell command `script` in a terminal with 80 columns and true color. The result is the
/// text, then the text with its SGR codes.
fn terminal(sandbox: &Sandbox, script: &str) -> (String, String) {
    let server = TmuxServer::new();
    let extra = [
        "COLORTERM=truecolor".to_string(),
        format!("TMPDIR={}", sandbox.path("tmp").display()),
    ];
    let pane = sandbox.terminal_script(&server, "work", &extra, script);
    wait_for(&server.tmux, &pane, "exit=");
    let rows = |more: &[&str]| {
        let mut args = vec!["capture-pane", "-p", "-S", "-", "-t", &pane.0];
        args.extend(more);
        server.raw(&args)
    };
    (rows(&[]), rows(&["-e"]))
}

/// The rows of the banner, with their colors.
fn banner(colors: &str) -> Vec<&str> {
    colors.lines().skip(1).take(5).collect()
}

#[test]
fn sc384_install_sh() {
    let text = installer(PROGRAM) + PROFILE;
    let sandbox = sandbox(&text);

    let (text, colors) = terminal(&sandbox, &format!("sh < '{INSTALL}'"));

    assert_eq!(
        sandbox.calls("curl").len(),
        1,
        "{:?}",
        sandbox.calls("curl")
    );
    assert!(sandbox.calls("curl")[0].ends_with(URL), "{text}");
    assert!(
        sandbox.calls("curl")[0].starts_with("--proto =https --tlsv1.2 -fsSL"),
        "{text}"
    );
    assert!(sandbox.path("home/.local/bin/loopness").is_file(), "{text}");
    for part in [
        "\n  \x1b[2minstaller\x1b[0m\n\n",
        &format!(
            "\n    {GREEN}✓\x1b[39m Downloaded  \x1b[2mloopness 9.9.9 aarch64-apple-darwin\x1b[0m\n"
        ),
        &format!("\n    {GREEN}✓\x1b[39m Installed   \x1b[2m~/.local/bin/loopness\x1b[0m\n"),
        &format!("\n    {GREEN}✓\x1b[39m PATH        \x1b[2m~/.zshrc\x1b[0m\n"),
        "\n\n  \x1b[1mNext\x1b[0m\n    1  \x1b[1mOpen a new terminal window.\x1b[0m\n",
        "\n    2  \x1b[1mloopness doctor\x1b[0m  \x1b[2mchecks your computer\x1b[0m\n",
    ] {
        assert!(colors.contains(part), "{part:?}: {colors}");
    }
    assert!(!text.contains("Downloading"), "{text}");
    assert!(text.ends_with("\n\nexit=0"), "{text}");

    // With a pipe: plain text. With no curl: wget.
    fs::remove_file(sandbox.path("home/.zshrc")).unwrap();
    sandbox.remove("curl");
    download(&sandbox, "wget");
    let (text, code) = piped(&sandbox, INSTALL);
    assert_eq!(code, Some(0), "{text}");
    assert!(sandbox.calls("wget")[0].ends_with(URL), "{text}");
    assert_eq!(
        text,
        "Downloaded: loopness 9.9.9 aarch64-apple-darwin\n\
         Installed: ~/.local/bin/loopness\n\
         PATH: ~/.zshrc\n\
         \n\
         Next\n  1  Open a new terminal window.\n  2  loopness doctor  checks your computer\n  \
         3  loopness init    in the folder that holds your repositories\n"
    );
    // No temporary file stays.
    assert_eq!(fs::read_dir(sandbox.path("tmp")).unwrap().count(), 0);

    // A curl of snap cannot write into the temporary folder: wget.
    let snap = sandbox.path("snap/bin");
    fs::create_dir_all(&snap).unwrap();
    sandbox.fake("curl", "exit 23");
    fs::rename(sandbox.path("bin/curl"), snap.join("curl")).unwrap();
    let script = format!("PATH=\"{}:$PATH\" sh < '{INSTALL}'", snap.display());
    let (text, _) = terminal(&sandbox, &script);
    assert!(text.ends_with("\n\nexit=0"), "{text}");
    assert_eq!(sandbox.calls("wget").len(), 2, "{text}");
}

#[test]
fn sc385_an_install_that_fails() {
    let sandbox = sandbox("echo 'downloading loopness'; echo 'ERROR: no space' >&2; exit 3");

    let (text, code) = piped(&sandbox, INSTALL);

    assert_eq!(code, Some(3), "{text}");
    for part in [
        "downloading loopness\nERROR: no space\n",
        "install: the installer of the release failed (exit code 3)\n",
    ] {
        assert!(text.contains(part), "{part:?}: {text}");
    }
    let (_, colors) = terminal(&sandbox, &format!("sh < '{INSTALL}'"));
    let fail = format!("\n  {RED}✗\x1b[39m install: the installer of the release failed");
    assert!(colors.contains(&fail), "{colors}");

    // The error output in a file has no escape code.
    let error = sandbox.path("error.txt");
    let script = format!("sh < '{INSTALL}' 2>'{}'", error.display());
    let (text, _) = terminal(&sandbox, &script);
    assert!(text.ends_with("exit=3"), "{text}");
    let text = read(&error);
    assert!(text.contains("install: the installer"), "{text}");
    assert!(!text.contains('\x1b'), "{text}");

    // A download that fails.
    sandbox.fake("curl", "echo 'curl: (6) no host' >&2; exit 6");
    let (text, code) = piped(&sandbox, INSTALL);
    assert_eq!(code, Some(6), "{text}");
    assert_eq!(
        text,
        format!("curl: (6) no host\ninstall: cannot download {URL}\n")
    );

    // A program that does not run on the computer.
    write(
        &sandbox.path("installer.sh"),
        &installer("#!/bin/sh\necho 'no glibc' >&2; exit 1"),
    );
    download(&sandbox, "curl");
    let (text, code) = piped(&sandbox, INSTALL);
    assert_eq!(code, Some(1), "{text}");
    assert!(
        text.contains("no glibc\n")
            && text.contains("/.local/bin/loopness does not run on this computer"),
        "{text}"
    );

    // A signal in the download, for example Ctrl-C: no temporary file stays.
    for (signal, expected) in [("INT", 130), ("TERM", 143)] {
        sandbox.fake("curl", &format!("kill -{signal} $PPID"));
        let (text, code) = piped(&sandbox, INSTALL);
        assert_eq!(code, Some(expected), "{signal}: {text}");
    }
    assert_eq!(fs::read_dir(sandbox.path("tmp")).unwrap().count(), 0);

    // No home folder: the script stops before the download.
    let output = process::output(
        sandbox
            .command(sandbox.path("bin/sh"))
            .arg(INSTALL)
            .env("HOME", ""),
    )
    .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let text = String::from_utf8_lossy(&output.stderr);
    assert_eq!(text, "install: HOME is not set\n");
}

#[test]
fn sc386_the_path_after_the_install() {
    let warning = "echo \"WARN: The following commands are shadowed by other commands in your PATH: loopness\" >&2";
    let sandbox = sandbox(&(installer(PROGRAM) + warning));

    // No line in a profile.
    let (text, code) = piped(&sandbox, INSTALL);
    assert_eq!(code, Some(0), "{text}");
    assert!(
        text.contains("\nPATH: add ~/.local/bin to the PATH of your shell\n"),
        "{text}"
    );
    assert!(
        text.contains(
            "\n  The following commands are shadowed by other commands in your PATH: loopness\n"
        ),
        "{text}"
    );
    assert!(text.contains("\nNext\n  1  loopness doctor"), "{text}");

    // The folder is on the PATH.
    let bin = sandbox.path("home/.local/bin");
    let script = format!("PATH=\"$PATH:{}\" sh < '{INSTALL}'", bin.display());
    let (text, colors) = terminal(&sandbox, &script);
    assert!(!text.contains("PATH  "), "{text}");
    assert!(!text.contains("Open a new terminal"), "{text}");
    let note = format!("\n    {YELLOW}•\x1b[39m The following commands");
    assert!(colors.contains(&note), "{colors}");
}

#[test]
fn sc387_uninstall_sh_and_1_banner_for_all() {
    let text = installer(PROGRAM) + PROFILE;
    let sandbox = sandbox(&text);
    let (_, install) = terminal(&sandbox, &format!("sh < '{INSTALL}'"));

    // A session runs.
    sandbox.fake("tmux", "echo shop");
    let (_, colors) = terminal(&sandbox, &format!("sh < '{UNINSTALL}'"));
    let fail = format!("\n  {RED}✗\x1b[39m uninstall: loopness runs these sessions:\n  shop\n");
    assert!(colors.contains(&fail), "{colors}");

    sandbox.fake("tmux", "exit 1");
    let (text, uninstall) = terminal(&sandbox, &format!("sh < '{UNINSTALL}'"));
    for part in [
        "\n  \x1b[2muninstaller\x1b[0m\n\n",
        &format!("\n    {GREEN}✓\x1b[39m Changed     \x1b[2m~/.zshrc\x1b[0m\n"),
        &format!("\n    {GREEN}✓\x1b[39m Removed     \x1b[2m~/.local/bin/loopness\x1b[0m\n\n"),
    ] {
        assert!(uninstall.contains(part), "{part:?}: {uninstall}");
    }
    assert!(text.ends_with("\n\nexit=0"), "{text}");
    assert!(!sandbox.path("home/.local/bin/loopness").exists(), "{text}");

    // The 3 programs show the same banner, also in a small terminal and with no color.
    sandbox.link("tmux");
    let loopness = env!("CARGO_BIN_EXE_loopness");
    let (_, doctor) = terminal(&sandbox, &format!("{loopness} doctor"));
    assert_eq!(banner(&doctor).len(), 5);
    assert!(banner(&doctor)[0].contains("▄▄▄"), "{doctor}");
    assert_eq!(banner(&install), banner(&doctor));
    assert_eq!(banner(&uninstall), banner(&doctor));
    let first = |script: &str, variables: &str| {
        let (_, colors) = terminal(&sandbox, &format!("{variables} {script}"));
        colors.lines().nth(1).unwrap_or_default().to_string()
    };
    for variables in [
        "NO_COLOR=1",
        "COLORTERM=",
        "stty cols 76 && COLORTERM=",
        "stty cols 77 && COLORTERM=",
    ] {
        let expected = first(&format!("{loopness} doctor"), variables);
        assert!(expected.contains(['▄', '█']), "{expected}");
        let script = format!("sh < '{INSTALL}'");
        assert_eq!(first(&script, variables), expected, "{variables}");
    }
    // A terminal that gives no size: the banner of 5 rows.
    sandbox.fake("stty", "echo 0 0");
    let script = format!("sh < '{INSTALL}'");
    let expected = first(&format!("{loopness} doctor"), "COLORTERM=truecolor");
    assert_eq!(expected, banner(&doctor)[0]);
    assert_eq!(first(&script, "COLORTERM=truecolor"), expected);
    // The 2 scripts have the same functions for their look.
    let look = |script: &str| {
        let text = read(std::path::Path::new(script));
        let start = text.find("look() {").expect("the function look");
        let end = text.find("\nshort() {").expect("the function short");
        text[start..end].to_string()
    };
    assert_eq!(look(INSTALL), look(UNINSTALL));
}

#[test]
fn sc400_the_bars_of_the_2_scripts() {
    let sandbox = sandbox(&(installer(PROGRAM) + PROFILE));
    sandbox.fake("tmux", "exit 1");
    for script in [INSTALL, UNINSTALL] {
        let (text, _) = terminal(&sandbox, &format!("sh < '{script}'"));
        assert!(text.starts_with(&format!("{BANNER}\n")), "{script}: {text}");
    }
}
