//! The scenarios SC373 to SC376 of `docs/scenarios/release.md`: `uninstall.sh`.
#![cfg(unix)]

mod common;

use common::{Mode, Sandbox, read, write};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};

/// A profile of the person: an empty line inside, and 2 at its end.
const PROFILE: &str = "# mine\n\nexport EDITOR=vi\n\n\n";

/// A sandbox with the programs that `uninstall.sh` uses, and with no tmux server of loopness.
fn sandbox() -> Sandbox {
    let sandbox = Sandbox::complete();
    for program in ["awk", "cat", "grep", "mktemp", "rm", "rmdir", "sed"] {
        sandbox.link(program);
    }
    sandbox.fake("tmux", "echo 'no server running' >&2; exit 1");
    fs::create_dir(sandbox.path("tmp")).unwrap();
    sandbox
}

/// Write the files of the installer of `dist` 0.34.0: the program in `home/.local/bin`, its files in
/// `config`, and the line `line` in each of `profiles`.
fn install(sandbox: &Sandbox, config: &Path, line: &str, profiles: &[&str]) {
    let bin = sandbox.path("home/.local/bin");
    write(&bin.join("loopness"), "the program");
    write(
        &config.join("loopness-receipt.json"),
        &format!(
            "{{\"install_prefix\":\"{}\",\"install_layout\":\"flat\",\"binaries\":[\"loopness\"],\"version\":\"0.1.0\",\"modify_path\":true}}\n",
            bin.display()
        ),
    );
    write(&config.join("env.sh"), "export PATH\n");
    write(&config.join("env.fish"), "set -x PATH\n");
    write(
        &sandbox.path("home/.config/fish/conf.d/loopness.env.fish"),
        "\nsource env.fish\n",
    );
    for profile in profiles {
        let path = sandbox.path(profile);
        let before = fs::read_to_string(&path).unwrap_or_default();
        write(&path, &format!("{before}\n{line}\n"));
    }
}

/// Each file of the home folder with its text.
fn files(folder: &Path) -> Vec<(PathBuf, String)> {
    let mut all = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            all.extend(files(&path));
        } else {
            all.push((path.clone(), read(&path)));
        }
    }
    all.sort();
    all
}

/// Run `uninstall.sh` as in `curl … | sh`: the script is the input of `sh`.
fn uninstall(sandbox: &Sandbox, extra: &[(&str, &Path)]) -> (String, Option<i32>) {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/uninstall.sh");
    let mut command = sandbox.command(sandbox.path("bin/sh"));
    command.stdin(Stdio::from(fs::File::open(script).unwrap()));
    command.env("TMPDIR", sandbox.path("tmp"));
    for (key, value) in extra {
        command.env(key, value);
    }
    let Output {
        status,
        stdout,
        stderr,
    } = common::output_with_streams(command.stdout(Stdio::piped()).stderr(Stdio::piped()));
    let text = [stdout, stderr].concat();
    (String::from_utf8_lossy(&text).into_owned(), status.code())
}

#[test]
fn sc373_uninstall_removes_what_the_installer_made() {
    let sandbox = sandbox();
    let config = sandbox.path("home/.config/loopness");
    let projects = config.join("projects.toml");
    let profiles = [
        "home/.profile",
        "home/.bashrc",
        "home/.bash_profile",
        "home/.bash_login",
        "home/.zshrc",
        "home/.zshenv",
    ];
    for profile in profiles {
        write(&sandbox.path(profile), PROFILE);
    }
    // The .bashrc of a person who keeps the profiles in a different folder.
    write(&sandbox.path("dotfiles/bashrc"), PROFILE);
    fs::remove_file(sandbox.path("home/.bashrc")).unwrap();
    symlink(
        sandbox.path("dotfiles/bashrc"),
        sandbox.path("home/.bashrc"),
    )
    .unwrap();
    write(&projects, "projects = []\n");
    let line = ". \"$HOME/.config/loopness/env.sh\"";
    install(&sandbox, &config, line, &profiles);
    // A person added a line after the install.
    let zshrc = sandbox.path("home/.zshrc");
    write(&zshrc, &format!("{}alias ll='ls -l'\n", read(&zshrc)));

    let (text, code) = uninstall(&sandbox, &[]);

    assert_eq!(code, Some(0), "{text}");
    for gone in [
        ".local/bin/loopness",
        ".config/loopness/loopness-receipt.json",
        ".config/loopness/env.sh",
        ".config/loopness/env.fish",
        ".config/fish/conf.d/loopness.env.fish",
    ] {
        assert!(!sandbox.path("home").join(gone).exists(), "{gone}: {text}");
    }
    for profile in profiles {
        let expected = match profile {
            "home/.zshrc" => format!("{PROFILE}alias ll='ls -l'\n"),
            _ => PROFILE.to_string(),
        };
        assert_eq!(read(&sandbox.path(profile)), expected, "{profile}");
    }
    assert!(sandbox.path("home/.bashrc").is_symlink());
    assert_eq!(read(&projects), "projects = []\n");
    assert!(
        text.contains(&format!("Your own files stay in {}", config.display())),
        "{text}"
    );

    // No file of the person, a config folder outside the home folder, and a folder for zsh.
    let outside = sandbox.path("xdg");
    let zsh = sandbox.path("zsh");
    let config = outside.join("loopness");
    write(&zsh.join(".zshrc"), PROFILE);
    let line = format!(". \"{}/env.sh\"", config.display());
    install(&sandbox, &config, &line, &["home/.profile", "zsh/.zshrc"]);

    let (text, code) = uninstall(
        &sandbox,
        &[("XDG_CONFIG_HOME", &outside), ("ZDOTDIR", &zsh)],
    );

    assert_eq!(code, Some(0), "{text}");
    assert!(!sandbox.path("home/.local/bin/loopness").exists(), "{text}");
    assert!(!config.exists(), "{text}");
    let fish = sandbox.path("home/.config/fish/conf.d/loopness.env.fish");
    assert!(!fish.exists(), "{text}");
    assert_eq!(read(&sandbox.path("home/.profile")), PROFILE);
    assert_eq!(read(&zsh.join(".zshrc")), PROFILE);
    assert!(!text.contains("Your own files"), "{text}");

    // The person wrote the line in a different form.
    let config = sandbox.path("home/.config/loopness");
    install(&sandbox, &config, "", &[]);
    let mine = "  source ~/.config/loopness/env.sh\n";
    write(&sandbox.path("home/.bash_login"), mine);

    let (text, code) = uninstall(&sandbox, &[]);

    assert_eq!(code, Some(0), "{text}");
    let path = sandbox.path("home/.bash_login");
    assert_eq!(read(&path), mine);
    assert!(
        text.contains(&format!(
            "Remove the line with loopness/env.sh from {}",
            path.display()
        )),
        "{text}"
    );
    // No temporary file stays.
    assert_eq!(files(&sandbox.path("tmp")), []);
}

#[test]
fn sc374_uninstall_does_not_stop_a_session() {
    let sandbox = sandbox();
    let config = sandbox.path("home/.config/loopness");
    let line = ". \"$HOME/.config/loopness/env.sh\"";
    install(&sandbox, &config, line, &["home/.profile"]);
    sandbox.recorder("tmux", "echo shop");
    let before = files(&sandbox.path("home"));

    let (text, code) = uninstall(&sandbox, &[]);

    assert_eq!(code, Some(1), "{text}");
    assert!(
        text.contains("\nshop\n") && text.contains("loopness --stop"),
        "{text}"
    );
    assert_eq!(
        sandbox.calls("tmux"),
        ["-L loopness list-sessions -F #{session_name}"]
    );
    assert_eq!(files(&sandbox.path("home")), before);

    // A server with no session.
    sandbox.fake("tmux", "exit 0");
    let (text, code) = uninstall(&sandbox, &[]);
    assert_eq!(code, Some(0), "{text}");
    assert!(!sandbox.path("home/.local/bin/loopness").exists(), "{text}");
}

#[test]
fn sc375_uninstall_with_no_installer() {
    let sandbox = sandbox();
    write(&sandbox.path("home/.cargo/bin/loopness"), "the program");
    write(&sandbox.path("home/.profile"), PROFILE);
    write(
        &sandbox.path("home/.config/loopness/projects.toml"),
        "projects = []\n",
    );
    let before = files(&sandbox.path("home"));

    let (text, code) = uninstall(&sandbox, &[]);

    assert_eq!(code, Some(1), "{text}");
    assert!(
        text.contains("cargo uninstall loopness") && text.contains("brew uninstall loopness"),
        "{text}"
    );
    assert_eq!(files(&sandbox.path("home")), before);
}

#[test]
fn sc376_an_uninstall_that_cannot_finish() {
    let sandbox = sandbox();
    let config = sandbox.path("home/.config/loopness");
    let line = ". \"$HOME/.config/loopness/env.sh\"";
    let program = sandbox.path("home/.local/bin/loopness");
    let receipt = config.join("loopness-receipt.json");
    install(&sandbox, &config, line, &["home/.profile"]);

    {
        let _mode = Mode::set(program.parent().unwrap(), 0o555, 0o755);
        let (text, code) = uninstall(&sandbox, &[]);
        assert_ne!(code, Some(0), "{text}");
        assert!(program.exists() && receipt.exists(), "{text}");
    }
    let (text, code) = uninstall(&sandbox, &[]);
    assert_eq!(code, Some(0), "{text}");
    assert!(!program.exists() && !receipt.exists(), "{text}");

    // A profile that the person cannot write.
    let profile = sandbox.path("home/.profile");
    write(&profile, PROFILE);
    install(&sandbox, &config, line, &["home/.profile"]);
    {
        let _mode = Mode::set(&profile, 0o444, 0o644);
        let (text, code) = uninstall(&sandbox, &[]);
        assert_eq!(code, Some(1), "{text}");
        let message = format!("cannot write {}. Its new text is in ", profile.display());
        let copy = text.split_once(&message).expect(&text).1;
        let copy = copy.split(".\n").next().unwrap();
        assert_eq!(read(Path::new(copy)), PROFILE);
        assert!(program.exists() && receipt.exists(), "{text}");
    }

    // A receipt of a different layout, and a receipt that is empty.
    let other = read(&receipt).replace("\"flat\"", "\"cargo-home\"");
    for bad in [other.as_str(), ""] {
        write(&receipt, bad);
        let before = files(&sandbox.path("home"));
        let (text, code) = uninstall(&sandbox, &[]);
        assert_eq!(code, Some(1), "{text}");
        assert!(text.contains(&receipt.display().to_string()), "{text}");
        assert_eq!(files(&sandbox.path("home")), before);
    }
}
