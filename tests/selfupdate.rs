//! The scenarios SC282 to SC284, SC368 and SC517 to SC524 of `docs/scenarios/release.md`:
//! `loopness self-update`, and the update offer at the start of a session.
#![cfg(unix)]

mod common;

use common::{Sandbox, TmuxServer, read, write};
use loopness::detect::program;
use loopness::mux::{Mux, PaneId};
use std::fs;
use std::path::Path;
use std::process::Output;
use std::time::{Duration, Instant};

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
    common::copy_program(&target);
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

/// The question of a program from the installer of a release.
const QUESTION: &str = "Update now? [y/N]";
/// The program of the offer tests in the sandbox.
const PROGRAM: &str = "apps/bin/loopness";

/// The line of a newer version.
fn available() -> String {
    format!("loopness v99.0.0 is available. The installed version is v{INSTALLED}.")
}

/// The sandbox of `releases` with the project `shop`, and a private tmux server for its sessions.
fn shop(tags: &[&str]) -> (Sandbox, TmuxServer) {
    let sandbox = releases(tags);
    sandbox.project("shop", &[]);
    write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
    (sandbox, TmuxServer::new())
}

/// A terminal of a person that runs a shell script in the project `shop`.
struct Person {
    outer: TmuxServer,
    pane: PaneId,
}

impl Person {
    /// Run `script`, with the version check on and the repository of the releases. `extra` has more
    /// variables, and the last value of a variable wins.
    fn runs(sandbox: &Sandbox, server: &TmuxServer, extra: &[&str], script: &str) -> Person {
        let mut env = vec![
            format!("LOOPNESS_TMUX_SOCKET={}", server.name),
            "LOOPNESS_TMUX_CONFIG=/dev/null".to_string(),
            format!("LOOPNESS_RELEASES={}", sandbox.path("releases").display()),
        ];
        env.extend(extra.iter().map(|value| value.to_string()));
        let outer = TmuxServer::new();
        let pane = sandbox.terminal_script(&outer, "work/shop", &env, script);
        Person { outer, pane }
    }

    fn sees(&self, text: &str) -> String {
        let start = Instant::now();
        loop {
            let screen = self.screen();
            if screen.contains(text) {
                return screen;
            }
            assert!(
                start.elapsed() < common::WAIT,
                "no `{text}` on the screen:\n{screen}"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The screen, with each long line in 1 piece.
    fn screen(&self) -> String {
        self.outer
            .raw(&["capture-pane", "-p", "-J", "-t", &self.pane.0])
    }

    fn types(&self, keys: &[&str]) {
        let mut args = vec!["send-keys", "-t", &self.pane.0];
        args.extend(keys);
        self.outer.raw(&args);
    }
}

/// Wait until the terminal of a person shows the session `session`.
fn attached(server: &TmuxServer, session: &str) {
    let start = Instant::now();
    let target = format!("={session}");
    while server
        .raw(&["list-clients", "-t", &target, "-F", "#{client_name}"])
        .is_empty()
    {
        assert!(
            start.elapsed() < common::WAIT,
            "no client of the session {session}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Stop the session of the project, and give the text that the terminal of `person` showed before
/// the attach.
fn stop(sandbox: &Sandbox, server: &TmuxServer, person: &Person) -> String {
    let output = sandbox.session(server, "work/shop", &["--stop"]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output));
    person.sees("exit=0")
}

/// Put a `git` into the sandbox that runs `body` for each read of the tags by a command of the
/// person. The board pane reads the tags too, but it has the variable `TMUX`: its read fails.
fn git_with_tags(sandbox: &Sandbox, body: &str) {
    let real = program::find("git").expect("the tests need git on the PATH");
    sandbox.fake(
        "git",
        &format!(
            "case \"$*\" in\n*ls-remote*)\n  [ -z \"$TMUX\" ] || exit 1\n  {body} ;;\nesac\nexec '{}' \"$@\"",
            real.display()
        ),
    );
}

#[test]
fn sc517_a_newer_version_and_the_answer_yes() {
    let (sandbox, server) = shop(&[&format!("v{INSTALLED}"), "v99.0.0"]);
    let program = copy_program(&sandbox, PROGRAM);
    // The new program of the installer: a script that writes its arguments, then runs the old
    // program. So the program of the new start still has the old version.
    let folder = fs::canonicalize(sandbox.path("apps/bin")).unwrap();
    let new = sandbox.path("new-loopness");
    write(
        &new,
        &format!(
            "#!/bin/sh\nprintf 'args=%s\\n' \"$*\" >> '{}'\nexec '{}/old' \"$@\"\n",
            sandbox.path("restarts").display(),
            folder.display()
        ),
    );
    let installer = sandbox.path("releases/releases/download/v99.0.0/loopness-installer.sh");
    let mut script = read(&installer);
    script.push_str(&format!(
        "/bin/mv \"$LOOPNESS_INSTALL_DIR/loopness\" \"$LOOPNESS_INSTALL_DIR/old\"\n\
         /bin/cp '{}' \"$LOOPNESS_INSTALL_DIR/loopness\"\n\
         /bin/chmod 755 \"$LOOPNESS_INSTALL_DIR/loopness\"\n",
        new.display()
    ));
    write(&installer, &script);

    let command = format!("{} --project shop --new", program.display());
    let person = Person::runs(&sandbox, &server, &[], &command);

    let screen = person.sees(QUESTION);
    assert!(
        screen.contains(&format!("{}\n{QUESTION}", available())),
        "{screen}"
    );
    assert!(!server.tmux.has_session("shop").unwrap());
    assert!(!sandbox.path("mark").exists());
    person.types(&["y", "Enter"]);
    attached(&server, "shop");
    assert_eq!(
        read(&sandbox.path("mark")),
        format!("tag=v99.0.0 dir={} path=1\n", folder.display())
    );
    assert_eq!(
        read(&sandbox.path("restarts")),
        "args=--project shop --new\n"
    );
    let screen = stop(&sandbox, &server, &person);
    assert_eq!(screen.matches(QUESTION).count(), 1, "{screen}");
    assert!(
        screen.contains(&format!(
            "loopness {INSTALLED} → 99.0.0: the installer of v99.0.0 runs."
        )),
        "{screen}"
    );
    assert!(screen.contains("the installer ran"), "{screen}");

    // `YES` is an answer Yes too. The next start of a session asks again, also with
    // the mark of a different process: a pane of the session gets it from the tmux server.
    let mark = ["LOOPNESS_RESTARTED=1"];
    let person = Person::runs(&sandbox, &server, &mark, &command);
    person.sees(QUESTION);
    fs::remove_file(sandbox.path("mark")).unwrap();
    write(&installer, &script.replace("/bin/mv", ": /bin/mv"));
    person.types(&["YES", "Enter"]);
    attached(&server, "shop");
    assert!(sandbox.path("mark").exists());
}

#[test]
fn sc518_the_answer_no() {
    let (sandbox, server) = shop(&["v99.0.0"]);
    let program = copy_program(&sandbox, PROGRAM);
    let command = program.display().to_string();

    for answer in [&["n", "Enter"][..], &["Enter"], &["yy", "Enter"]] {
        let person = Person::runs(&sandbox, &server, &[], &command);
        let screen = person.sees(QUESTION);
        assert!(screen.contains(&available()), "{screen}");
        assert!(!server.tmux.has_session("shop").unwrap());
        person.types(answer);
        attached(&server, "shop");
        let screen = stop(&sandbox, &server, &person);
        assert_eq!(screen.matches(QUESTION).count(), 1, "{screen}");
        assert!(!sandbox.path("mark").exists(), "{answer:?}: {screen}");
    }
}

#[test]
fn sc519_no_newer_version_at_the_start() {
    let (sandbox, server) = shop(&["v0.0.1", &format!("v{INSTALLED}")]);
    let program = copy_program(&sandbox, PROGRAM);

    let person = Person::runs(&sandbox, &server, &[], &program.display().to_string());

    attached(&server, "shop");
    let screen = stop(&sandbox, &server, &person);
    assert!(!screen.contains("available"), "{screen}");
    assert!(!screen.contains(QUESTION), "{screen}");
}

#[test]
fn sc520_only_the_start_of_a_session_runs_the_check() {
    let (sandbox, server) = shop(&["v99.0.0"]);
    let program = copy_program(&sandbox, PROGRAM);
    let program = program.display();
    let log = sandbox.path("tags.log");
    git_with_tags(&sandbox, &format!("echo read >> '{}'", log.display()));
    let quiet = |person: &Person, name: &str| {
        let screen = person.sees("exit=");
        assert!(!screen.contains("available"), "{name}: {screen}");
        assert!(!screen.contains("[y/N]"), "{name}: {screen}");
        assert!(!log.exists(), "{name} reads the tags");
    };

    // `--no-attach` and `--stop` in a terminal.
    let person = Person::runs(&sandbox, &server, &[], &format!("{program} --no-attach"));
    quiet(&person, "--no-attach");
    assert!(server.tmux.has_session("shop").unwrap());

    // The session runs: an attach.
    let person = Person::runs(&sandbox, &server, &[], &program.to_string());
    attached(&server, "shop");
    let stopper = Person::runs(&sandbox, &server, &[], &format!("{program} --stop"));
    quiet(&stopper, "--stop");
    quiet(&person, "an attach");
    assert!(!server.tmux.has_session("shop").unwrap());

    // No terminal on the input, then no terminal on the output. tmux cannot attach there, but the
    // session starts.
    for (name, script) in [
        ("the input", format!("{program} < /dev/null")),
        (
            "the output",
            format!("{program} > '{}'", sandbox.path("out").display()),
        ),
    ] {
        let person = Person::runs(&sandbox, &server, &[], &script);
        let start = Instant::now();
        // The start is complete: a `--stop` before that refuses (a defect of the program).
        let ready = ["display", "-p", "-t", "=shop:", "#{@loopness-ready}"];
        while !server.tmux.has_session("shop").unwrap() || server.raw(&ready) != "1" {
            assert!(
                start.elapsed() < common::WAIT,
                "{name}: {}",
                person.screen()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        let output = sandbox.session(&server, "work/shop", &["--stop"]);
        assert_eq!(output.status.code(), Some(0), "{name}: {}", text(&output));
        quiet(&person, name);
    }

    // The variable stops the check.
    let off = ["LOOPNESS_VERSION_CHECK=0"];
    let person = Person::runs(&sandbox, &server, &off, &program.to_string());
    attached(&server, "shop");
    stop(&sandbox, &server, &person);
    quiet(&person, "LOOPNESS_VERSION_CHECK=0");

    // The session of a work.
    let person = Person::runs(&sandbox, &server, &[], &format!("{program} --work fix"));
    person.sees(QUESTION);
    assert_eq!(read(&log), "read\n");
    assert!(!server.tmux.has_session("shop-fix").unwrap());
    person.types(&["Enter"]);
    attached(&server, "shop-fix");
}

#[test]
fn sc521_a_check_with_no_answer() {
    let (sandbox, server) = shop(&["v99.0.0"]);
    let program = copy_program(&sandbox, PROGRAM).display().to_string();
    let waits = sandbox.path("waits");
    // loopness stops a slow git with `kill`.
    sandbox.link("kill");
    git_with_tags(
        &sandbox,
        &format!(": > '{}'; exec /bin/sleep 60", waits.display()),
    );

    let person = Person::runs(&sandbox, &server, &[], &program);
    let limit = Instant::now() + Duration::from_secs(10);
    while !waits.exists() {
        assert!(Instant::now() < limit, "{}", person.screen());
        std::thread::sleep(Duration::from_millis(10));
    }
    let start = Instant::now();
    while !server.tmux.has_session("shop").unwrap() {
        // 3 seconds for the check, and 3 seconds for the start of the session under load.
        assert!(
            start.elapsed() < Duration::from_secs(6),
            "{}",
            person.screen()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    // A slow network gets its time.
    assert!(start.elapsed() > Duration::from_secs(2));
    attached(&server, "shop");
    let screen = stop(&sandbox, &server, &person);
    assert!(!screen.contains("available"), "{screen}");
    assert!(!screen.contains("loopness:"), "{screen}");

    // A repository that does not exist.
    sandbox.link("git");
    let missing = format!("LOOPNESS_RELEASES={}", sandbox.path("missing").display());
    let person = Person::runs(&sandbox, &server, &[&missing], &program);
    attached(&server, "shop");
    let screen = stop(&sandbox, &server, &person);
    assert!(!screen.contains("available"), "{screen}");
    assert!(!screen.contains("loopness:"), "{screen}");
    assert!(!screen.contains("fatal"), "{screen}");
}

#[test]
fn sc522_the_update_fails() {
    let (sandbox, server) = shop(&["v99.0.0"]);
    let program = copy_program(&sandbox, PROGRAM);
    let installer = sandbox.path("releases/releases/download/v99.0.0/loopness-installer.sh");
    write(&installer, "exit 3\n");
    let enter = format!("Press Enter to start the session with v{INSTALLED}.");

    let person = Person::runs(&sandbox, &server, &[], &program.display().to_string());
    person.sees(QUESTION);
    person.types(&["y", "Enter"]);
    let screen = person.sees(&enter);
    assert!(
        screen.contains("the installer of v99.0.0 failed (exit status: 3)"),
        "{screen}"
    );
    assert!(!server.tmux.has_session("shop").unwrap());
    person.types(&["Enter"]);
    attached(&server, "shop");
    stop(&sandbox, &server, &person);

    // The installer works, but its folder has no program `loopness` after it.
    write(&installer, "echo 'the installer ran'\n");
    let other = copy_program(&sandbox, "apps/other/loopness-old");
    let person = Person::runs(&sandbox, &server, &[], &other.display().to_string());
    person.sees(QUESTION);
    person.types(&["y", "Enter"]);
    let screen = person.sees(&enter);
    assert!(screen.contains("the installer ran"), "{screen}");
    assert!(screen.contains("cannot start "), "{screen}");
    assert!(!server.tmux.has_session("shop").unwrap());
    person.types(&["Enter"]);
    attached(&server, "shop");
}

#[test]
fn sc523_the_offer_for_a_program_of_homebrew_or_of_cargo() {
    let (sandbox, server) = shop(&["v99.0.0"]);
    sandbox.recorder("curl", "exit 1");
    let question = format!("Start the session with v{INSTALLED}? [Y/n]");
    let brew = copy_program(
        &sandbox,
        &format!("brew/Cellar/loopness/{INSTALLED}/bin/loopness"),
    );
    let brew = brew.display().to_string();

    for answer in ["n", "NO"] {
        let person = Person::runs(&sandbox, &server, &[], &brew);
        let screen = person.sees(&question);
        assert!(screen.contains(&available()), "{screen}");
        assert!(
            screen.contains("Run `brew upgrade loopness` to update it."),
            "{screen}"
        );
        assert!(!screen.contains(QUESTION), "{screen}");
        person.types(&[answer, "Enter"]);
        person.sees("exit=0");
        assert!(!server.tmux.has_session("shop").unwrap());
    }
    for answer in [&["Enter"][..], &["y", "Enter"]] {
        let person = Person::runs(&sandbox, &server, &[], &brew);
        person.sees(&question);
        assert!(!server.tmux.has_session("shop").unwrap());
        person.types(answer);
        attached(&server, "shop");
        stop(&sandbox, &server, &person);
    }

    let cargo = copy_program(&sandbox, "cargo/bin/loopness");
    write(
        &sandbox.path("cargo/.crates.toml"),
        &format!(
            "[v1]\n\"loopness {INSTALLED} (path+file:///srv/src/loopness)\" = [\"loopness\"]\n"
        ),
    );
    let home = format!("CARGO_HOME={}", sandbox.path("cargo").display());
    let person = Person::runs(&sandbox, &server, &[&home], &cargo.display().to_string());
    let screen = person.sees(&question);
    assert!(screen.contains("/srv/src/loopness"), "{screen}");
    assert!(
        screen.contains("Run `git pull` and `cargo install --locked --path .`"),
        "{screen}"
    );
    person.types(&["n", "Enter"]);
    person.sees("exit=0");

    assert_eq!(sandbox.calls("curl"), [""; 0]);
    assert!(!sandbox.path("mark").exists());
}

#[test]
fn sc524_a_session_that_starts_while_the_question_waits() {
    let (sandbox, server) = shop(&["v99.0.0"]);
    let program = copy_program(&sandbox, PROGRAM).display().to_string();
    let starts = || {
        let output = sandbox.session(&server, "work/shop", &["--no-attach"]);
        assert_eq!(output.status.code(), Some(0), "{}", text(&output));
    };

    let person = Person::runs(&sandbox, &server, &[], &program);
    person.sees(QUESTION);
    starts();
    let id = server.raw(&["display-message", "-p", "-t", "=shop:", "#{session_id}"]);
    person.types(&["n", "Enter"]);
    attached(&server, "shop");
    assert_eq!(
        server.raw(&["list-sessions", "-F", "#{session_id}"]),
        id,
        "the same session, and no second one"
    );
    let screen = stop(&sandbox, &server, &person);
    assert!(!screen.contains("duplicate session"), "{screen}");

    let person = Person::runs(&sandbox, &server, &[], &format!("{program} --new"));
    person.sees(QUESTION);
    starts();
    let workspace = sandbox.path("work/shop/.loopness/state/workspace.json");
    let start = Instant::now();
    while !workspace.exists() {
        assert!(start.elapsed() < Duration::from_secs(10), "no workspace");
        std::thread::sleep(Duration::from_millis(50));
    }
    person.types(&["n", "Enter"]);
    let screen = person.sees("exit=2");
    assert!(workspace.exists(), "{screen}");
    assert!(
        screen.contains("the session shop runs. `loopness --new` starts a new session only"),
        "{screen}"
    );
    assert!(server.tmux.has_session("shop").unwrap());
}
