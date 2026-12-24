//! The tests of `scripts/leftovers.sh` and of the end of the fake Claude Code (`docs/quality.md`,
//! "A process that stays after its test").
#![cfg(unix)]

mod common;

use common::{Sandbox, TmuxServer, WAIT, closed_pipe, read, set_mode, write};
use loopness::detect::program;
use loopness::process;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};
use tempfile::TempDir;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// A process of a test in its own process group. At the end of the test, the full group stops.
struct Group(Child);

impl Group {
    fn start(command: &mut Command) -> Group {
        Group(process::start(command.process_group(0)).expect("start the program"))
    }

    fn pid(&self) -> u32 {
        self.0.id()
    }

    /// True when a process of the group lives.
    fn lives(&mut self) -> bool {
        // A process that ended stays in the group until its parent asks for its exit code.
        self.0.try_wait().expect("ask for the exit code");
        self.signal("-0")
    }

    fn signal(&self, signal: &str) -> bool {
        let group = format!("-{}", self.pid());
        let output = process::output(Command::new("kill").args([signal, "--", &group]));
        output.expect("run kill").status.success()
    }

    /// Wait until no process of the group lives. The test fails after `limit`.
    fn wait_gone(&mut self, limit: Duration, what: &str) {
        let start = Instant::now();
        while self.lives() {
            assert!(start.elapsed() < limit, "the fake still runs: {what}");
            sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        self.signal("-KILL");
        let _ = self.0.wait();
    }
}

/// The fake Claude Code in the folder `folder`, with an ignored SIGPIPE: a write to an output with
/// no reader gives an error, and it does not stop the program.
fn fake_claude(folder: &Path) -> Command {
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", "trap '' PIPE; exec /bin/sh \"$0\""])
        .arg(format!("{ROOT}/tests/fixtures/fake-claude.sh"))
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stderr(Stdio::null());
    command
}

/// The time in which the fake ends after a failed write. It needs less than 0.1 seconds.
const END: Duration = Duration::from_secs(10);

#[test]
fn the_fake_claude_ends_when_its_output_has_no_reader() {
    let folder = TempDir::new().unwrap();
    let mut fake = Group::start(fake_claude(folder.path()).stdout(closed_pipe()));
    let mut input = fake.0.stdin.take().unwrap();
    // The fake can end before this write.
    let _ = input.write_all(b"\x1b[200~hello part\x1b[201~");
    drop(input);

    fake.wait_gone(END, "closed from its start");

    let size = fs::metadata(folder.path().join(".fake-input")).map_or(0, |file| file.len());
    assert!(
        size <= 22,
        "the fake read {size} bytes, and the test sent 22"
    );
}

#[test]
fn the_fake_claude_ends_when_the_reader_of_its_output_goes() {
    // The first write after each input: the input box, the reply, and a row of `/lines`.
    for text in ["\x1b[200~hello part\x1b[201~", "hello\r", "/lines 3\r"] {
        let folder = TempDir::new().unwrap();
        let mut fake = Group::start(fake_claude(folder.path()).stdout(Stdio::piped()));
        let mut lines = BufReader::new(fake.0.stdout.take().unwrap()).lines();
        // The second rule is the end of the first input box.
        let mut rules = 0;
        while rules < 2 {
            let line = lines.next().expect("the first input box").unwrap();
            rules += usize::from(line.starts_with('─'));
        }
        drop(lines);

        // The input stays open: only the failed write can end the fake.
        let mut input = fake.0.stdin.take().unwrap();
        input.write_all(text.as_bytes()).unwrap();

        fake.wait_gone(END, &format!("{text:?}"));
        assert_eq!(read(&folder.path().join(".fake-input")), text);
    }
}

#[test]
fn the_fake_claude_ends_at_its_time_limit() {
    // It waits for input, and it writes with no end.
    for text in ["", "/lines 1000000000\r"] {
        let folder = TempDir::new().unwrap();
        let mut command = fake_claude(folder.path());
        command.stdout(Stdio::null()).env("FAKE_CLAUDE_LIMIT", "2");
        let start = Instant::now();
        let mut fake = Group::start(&mut command);
        let mut input = fake.0.stdin.take().unwrap();
        input.write_all(text.as_bytes()).unwrap();

        // The reader of the input is a different process, and it ends too.
        fake.wait_gone(WAIT, &format!("after its limit, {text:?}"));

        assert!(start.elapsed() >= Duration::from_secs(1), "{text:?}");
        let input = fs::read_to_string(folder.path().join(".fake-input")).unwrap_or_default();
        assert_eq!(input, text);
    }
}

/// A copy of the scripts and of a fake in a temporary folder: the clone of `leftovers.sh` in these
/// tests. So the script never finds a fake of a different test run.
///
/// Its `ps` shows only the PID 1, the processes of [`Clone::sees`] and the programs below them. So `--stop`
/// cannot stop a process that the test did not make, and the script takes this test program for a
/// dead one when the test does not name it.
struct Clone {
    _dir: TempDir,
    root: PathBuf,
}

impl Clone {
    fn new() -> Clone {
        let dir = TempDir::new().unwrap();
        let root = dir.path().canonicalize().unwrap();
        for file in [
            "scripts/leftovers.sh",
            "scripts/quality.sh",
            "tests/fixtures/fake-agent.sh",
        ] {
            write(&root.join(file), &read(&Path::new(ROOT).join(file)));
        }
        let clone = Clone { _dir: dir, root };
        let ps = program::find("ps").expect("the tests need ps on the PATH");
        // With the file `other-after`, each command is a different one after that number of tables.
        clone.program(
            "ps",
            &format!(
                "echo >> '{root}/tables'\n\
                 other=''\n\
                 [ ! -f '{root}/other-after' ] ||\n  \
                 [ $(wc -l < '{root}/tables') -le $(cat '{root}/other-after') ] || other=' other'\n\
                 '{ps}' \"$@\" | awk -v seen=\"$(cat '{root}/seen')\" -v other=\"$other\" '\n\
                 BEGIN {{ n = split(seen, list, \" \"); for (i = 1; i <= n; i++) see[list[i]] = 1 }}\n\
                 {{ pid[NR] = $1; parent[NR] = $2; row[NR] = $0 }}\n\
                 END {{\n  \
                 do {{ more = 0; for (i = 1; i <= NR; i++)\n    \
                 if ((parent[i] in see) && !(pid[i] in see)) {{ see[pid[i]] = 1; more = 1 }}\n  \
                 }} while (more)\n  \
                 for (i = 1; i <= NR; i++) if (pid[i] == 1 || pid[i] in see) print row[i] other\n\
                 }}'",
                root = clone.root.display(),
                ps = ps.display(),
            ),
        );
        clone
    }

    /// Put the program `name` before the programs of the system on the `PATH` of the scripts.
    fn program(&self, name: &str, body: &str) {
        let path = self.root.join("bin").join(name);
        write(&path, &format!("#!/bin/sh\n{body}\n"));
        set_mode(&path, 0o755);
    }

    /// The processes that the script can see, with each program below them.
    fn sees(&self, pids: &[u32]) {
        let pids: Vec<String> = pids.iter().map(u32::to_string).collect();
        write(&self.root.join("seen"), &pids.join(" "));
    }

    /// Run `scripts/<name>` with `args`. Give its exit code, its output and its error output.
    fn run(&self, name: &str, args: &[&str]) -> (i32, String, String) {
        self.run_in(&self.root, name, args)
    }

    /// `run` with the script of the clone `root`, and with the `ps` of this clone.
    fn run_in(&self, root: &Path, name: &str, args: &[&str]) -> (i32, String, String) {
        let path = std::env::var("PATH").unwrap();
        let output = process::output(
            Command::new("/bin/sh")
                .arg(root.join("scripts").join(name))
                .args(args)
                .env("PATH", format!("{}/bin:{path}", self.root.display())),
        )
        .expect("run the script");
        (
            output.status.code().expect("an exit code"),
            String::from_utf8(output.stdout).unwrap(),
            String::from_utf8(output.stderr).unwrap(),
        )
    }

    /// Run `leftovers.sh`, and give its exit code and the PIDs of its lines.
    fn leftovers(&self, args: &[&str]) -> (i32, Vec<u32>) {
        let (code, output, error) = self.run("leftovers.sh", args);
        assert!(code < 2, "{output}{error}");
        let mut pids: Vec<u32> = output
            .lines()
            .map(|line| line.split_whitespace().next().unwrap().parse().unwrap())
            .collect();
        pids.sort_unstable();
        (code, pids)
    }

    /// The command line of the fake of this clone.
    fn fake(&self) -> String {
        format!(
            "/bin/sh {}/tests/fixtures/fake-agent.sh",
            self.root.display()
        )
    }

    /// Start the fake of this clone as a child of this test program. It waits for input. `before` is
    /// a shell command that runs first.
    fn start_fake(&self, before: &str) -> Group {
        let mut fake = Group::start(
            Command::new("/bin/sh")
                .args(["-c", &format!("{before}exec {}", self.fake())])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped()),
        );
        // The fake is ready: the first shell is gone.
        let mut line = String::new();
        let mut output = BufReader::new(fake.0.stdout.take().unwrap());
        output.read_line(&mut line).unwrap();
        assert_eq!(line, "fake agent ready\n");
        fake.0.stdout = Some(output.into_inner());
        fake
    }
}

/// The body of a program of a test that waits for input.
const WAITS: &str = "echo ready; read line";

/// Start `command`, a program with the body [`WAITS`], and wait until it is ready.
fn start_waiting(command: &mut Command) -> Group {
    let mut group = Group::start(command.stdin(Stdio::piped()).stdout(Stdio::piped()));
    let mut line = String::new();
    let mut output = BufReader::new(group.0.stdout.take().unwrap());
    output.read_line(&mut line).unwrap();
    assert_eq!(line, "ready\n");
    group
}

/// A program that waits, with the command line `<program> -c <body> <args>`.
fn program_at(program: &str, args: &[&str]) -> Group {
    let mut command = Command::new("/bin/sh");
    start_waiting(command.arg0(program).args(["-c", WAITS]).args(args))
}

/// A shell script at `path` that waits.
fn script_at(path: &Path) -> Group {
    write(path, &format!("{WAITS}\n"));
    start_waiting(Command::new("/bin/sh").arg(path))
}

fn sorted(groups: &[Group]) -> Vec<u32> {
    let mut pids: Vec<u32> = groups.iter().map(Group::pid).collect();
    pids.sort_unstable();
    pids
}

/// The time of now in the form of `--since`.
fn now() -> String {
    let output = process::output(Command::new("date").arg("+%Y-%m-%d %H:%M:%S")).unwrap();
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

/// The PID of the server, and the PID of the program of its first pane.
fn pids(raw: impl Fn(&[&str]) -> String) -> (u32, u32) {
    let text = raw(&["display-message", "-p", "-t", "=s:", "#{pid} #{pane_pid}"]);
    let (server, pane) = text.split_once(' ').expect("2 PIDs");
    (server.parse().unwrap(), pane.parse().unwrap())
}

#[test]
fn a_test_server_with_a_dead_test_program_is_a_leftover() {
    let clone = Clone::new();
    let server = TmuxServer::new();
    server.raw(&["new-session", "-d", "-s", "s", "exec /bin/sleep 600"]);
    let (tmux, pane) = pids(|args| server.raw(args));
    let mut both = vec![tmux, pane];
    both.sort_unstable();

    // The test program with the PID of the name of the server lives.
    clone.sees(&[tmux, std::process::id()]);
    assert_eq!(clone.leftovers(&[]), (0, vec![]));

    clone.sees(&[tmux]);
    let (code, output, _) = clone.run("leftovers.sh", &[]);
    assert_eq!(code, 1);
    let line = output
        .lines()
        .find(|line| line.starts_with(&format!("{tmux} ")))
        .expect("the line of the server");
    // 1 line: the PID, the date, the time, the memory and the command.
    let words: Vec<&str> = line.split_whitespace().collect();
    assert_eq!(words[1], &now()[..10], "{line}");
    assert_eq!((words[2].len(), words[4]), (8, "MB"), "{line}");
    assert!(words[3].parse::<u32>().is_ok(), "{line}");
    assert!(line.contains(&server.name), "{line}");
    // The program in the pane is a leftover too. The list stopped nothing.
    assert_eq!(clone.leftovers(&[]), (1, both.clone()));

    assert_eq!(clone.leftovers(&["--stop"]), (0, both));
    assert_eq!(clone.leftovers(&[]), (0, vec![]));
    assert_eq!(server.raw(&["list-sessions"]), "");
}

#[test]
fn a_fake_with_no_test_program_is_a_leftover() {
    let clone = Clone::new();
    let mut fake = clone.start_fake("");
    let server = TmuxServer::new();
    server.raw(&[
        "new-session",
        "-d",
        "-s",
        "s",
        &format!("exec {}", clone.fake()),
    ]);
    let (tmux, _) = pids(|args| server.raw(args));

    // This test program is above the first fake, and its test server is above the second fake.
    clone.sees(&[fake.pid(), tmux, std::process::id()]);
    assert_eq!(clone.leftovers(&[]), (0, vec![]));

    clone.sees(&[fake.pid()]);
    assert_eq!(clone.leftovers(&[]), (1, vec![fake.pid()]));

    // A process that has the file of a fake in its arguments is not a fake.
    let file = format!("{}/tests/fixtures/fake-agent.sh", clone.root.display());
    let editor = Group::start(
        Command::new("tail")
            .args(["-f", &file])
            .stdout(Stdio::null()),
    );
    clone.sees(&[editor.pid()]);
    assert_eq!(clone.leftovers(&[]), (0, vec![]));

    // The fake ends in the 5 seconds.
    clone.sees(&[fake.pid()]);
    let input = fake.0.stdin.take();
    let end = std::thread::spawn(move || {
        sleep(Duration::from_secs(1));
        drop(input);
        fake.0.wait().unwrap();
        fake
    });
    assert_eq!(clone.leftovers(&[]), (0, vec![]));
    end.join().unwrap();
}

#[test]
fn a_program_of_a_dead_test_is_a_leftover() {
    let clone = Clone::new();
    let root = clone.root.display();
    // The PID in the names of the folders is the PID of this program: a different test program.
    let test = program_at("/srv/x/target/debug/deps/cli-0123456789abcdef", &[]);
    let inode = clone.root.metadata().unwrap().ino();
    let sandbox = format!("{root}/T/.tmp{inode}-{}-aB3dE6", test.pid());
    let loopness = format!("{root}/target/debug/loopness");
    let programs = [
        script_at(&Path::new(&sandbox).join("bin/agy")),
        program_at(
            &loopness,
            &["workspace-watch", "--root", &format!("{sandbox}/work/shop")],
        ),
        // The folder of a test that does not use `Sandbox`.
        program_at(
            &format!("{root}/target/llvm-cov-target/debug/loopness"),
            &[
                "gate",
                "api",
                "--out",
                &format!("{root}/T/.tmpaB3dE6/gate-api"),
            ],
        ),
    ];
    let all = sorted(&programs);

    let mut with_test = all.clone();
    with_test.push(test.pid());
    clone.sees(&with_test);
    assert_eq!(clone.leftovers(&["--stop"]), (0, vec![]));

    clone.sees(&all);
    assert_eq!(clone.leftovers(&[]), (1, all.clone()));
    assert_eq!(clone.leftovers(&["--stop"]), (0, all));
    for mut program in programs {
        assert!(!program.lives());
    }
}

#[test]
fn a_program_with_no_sure_proof_is_not_a_leftover() {
    let clone = Clone::new();
    let root = clone.root.display();
    let inode = clone.root.metadata().unwrap().ino();
    let id = std::process::id();
    let sandbox = format!("{root}/T/.tmp{inode}-{id}-aB3dE6");
    let loopness = format!("{root}/target/debug/loopness");
    let log = format!("{sandbox}/log");
    write(Path::new(&log), "");
    let mut programs = [
        // No path of a test: a person can start these programs.
        program_at(&loopness, &["board", "watch"]),
        program_at(&loopness, &["workspace-watch", "--root", "/srv/shop"]),
        // A program of a different clone.
        program_at(
            &format!("{root}-2/target/debug/loopness"),
            &["workspace-watch", "--root", &sandbox],
        ),
        // The script of a different project, and the script of a test of a different clone.
        script_at(&clone.root.join("T/.tmpaB3dE6/bin/agy")),
        script_at(
            &clone
                .root
                .join(format!("T/.tmp{}-{id}-aB3dE6/bin/agy", inode + 1)),
        ),
        // A program that only reads a file of a test, and a shell command with its path.
        Group::start(
            Command::new("tail")
                .args(["-f", &log])
                .stdout(Stdio::null()),
        ),
        program_at("sh", &[&log]),
    ];
    clone.sees(&sorted(&programs));

    assert_eq!(clone.leftovers(&["--stop"]), (0, vec![]));

    for program in &mut programs {
        assert!(program.lives());
    }
}

#[test]
fn the_folder_of_a_sandbox_proves_its_test() {
    let clone = Clone::new();
    let sandbox = Sandbox::complete();
    let agy = script_at(&sandbox.path("bin/agy"));
    clone.sees(&[agy.pid()]);

    // The script of the real clone. The `ps` of the test does not show this test program.
    let (code, output, error) = clone.run_in(Path::new(ROOT), "leftovers.sh", &[]);

    assert_eq!(code, 1, "{output}{error}");
    assert!(output.starts_with(&format!("{} ", agy.pid())), "{output}");
    assert_eq!(output.lines().count(), 1, "{output}");
}

/// A tmux server with a name that is not the name of a test server.
struct OtherServer(String);

impl OtherServer {
    fn raw(&self, args: &[&str]) -> String {
        let mut command = Command::new("tmux");
        command.args(["-L", &self.0, "-f", "/dev/null"]).args(args);
        let output = process::output(&mut command).expect("run tmux");
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    }
}

impl Drop for OtherServer {
    fn drop(&mut self) {
        let socket = self.raw(&["display-message", "-p", "#{socket_path}"]);
        self.raw(&["kill-server"]);
        let _ = fs::remove_file(socket);
    }
}

#[test]
fn a_tmux_server_with_a_different_name_is_not_a_leftover() {
    let clone = Clone::new();
    let id = std::process::id();
    for name in [
        format!("loopness-other-{id}-0"),
        format!("my-loopness-test-{id}-0"),
        format!("loopness-test-{id}-0-mine"),
    ] {
        let server = OtherServer(name);
        // The command of the pane has the name of a test server, and it runs a fake of the clone.
        let script = format!(": tmux -L loopness-test-{id}-0 attach; {}", clone.fake());
        server.raw(&["new-session", "-d", "-s", "s", "sh", "-c", &script]);
        let (tmux, pane) = pids(|args| server.raw(args));

        clone.sees(&[tmux]);

        assert_eq!(clone.leftovers(&["--stop"]), (0, vec![]), "{}", server.0);
        assert_eq!(pids(|args| server.raw(args)), (tmux, pane));
    }
}

#[test]
fn since_keeps_the_older_processes() {
    let clone = Clone::new();
    let mut old = clone.start_fake("");
    sleep(Duration::from_millis(1100));
    let since = now();
    // On Linux, the start time of `ps` can be up to 2 seconds too early: it comes from the time of
    // the start of the system in full seconds.
    sleep(Duration::from_millis(2100));
    // The new fake ignores TERM, so only KILL stops it.
    let mut new = clone.start_fake("trap '' TERM; ");
    clone.sees(&[old.pid(), new.pid()]);

    assert_eq!(clone.leftovers(&["--since", &since]), (1, vec![new.pid()]));
    assert!(new.lives());

    let stopped = clone.leftovers(&["--stop", "--since", &since]);

    assert_eq!(stopped, (0, vec![new.pid()]));
    assert!(!new.lives());
    assert!(old.lives());
    assert_eq!(clone.leftovers(&[]), (1, vec![old.pid()]));
}

#[test]
fn since_keeps_the_new_programs_of_an_older_leftover() {
    let clone = Clone::new();
    let path = clone.root.join("tests/fixtures/old.sh");
    write(
        &path,
        "echo ready; read line; text=$(/bin/sleep 600; echo x)\n",
    );
    let mut old = start_waiting(Command::new("/bin/sh").arg(&path));
    sleep(Duration::from_millis(1100));
    let since = now();
    // See `since_keeps_the_older_processes`.
    sleep(Duration::from_millis(2100));
    old.0.stdin.as_mut().unwrap().write_all(b"\n").unwrap();
    clone.sees(&[old.pid()]);
    let (_, all) = clone.leftovers(&[]);
    assert_eq!(all.len(), 3, "the fake, the shell of `$(...)` and sleep");

    let stopped = clone.leftovers(&["--stop", "--since", &since]);

    assert_eq!(stopped, (0, vec![]));
    assert_eq!(clone.leftovers(&[]), (1, all));
}

#[test]
fn a_process_of_a_different_pid_namespace_is_not_a_leftover() {
    let clone = Clone::new();
    let mut other = clone.start_fake("");
    let own = clone.start_fake("");
    clone.sees(&[other.pid(), own.pid()]);
    // A container on a Linux host: the PID in a name is a PID of the container.
    clone.program(
        "readlink",
        &format!(
            "case \"$1\" in /proc/{}/ns/pid) echo 'pid:[2]' ;; *) echo 'pid:[1]' ;; esac",
            other.pid()
        ),
    );

    assert_eq!(clone.leftovers(&["--stop"]), (0, vec![own.pid()]));

    assert!(other.lives());
}

#[test]
fn stop_does_not_stop_a_pid_with_a_new_command() {
    // The PID gets its new command in the 5 seconds, and directly before the stop.
    for tables in ["1", "2"] {
        let clone = Clone::new();
        let mut fake = clone.start_fake("");
        clone.sees(&[fake.pid()]);
        write(&clone.root.join("other-after"), tables);

        clone.leftovers(&["--stop"]);

        assert!(fake.lives(), "after {tables} tables");
    }
}

#[test]
fn a_wrong_option_gives_exit_2() {
    let clone = Clone::new();
    clone.sees(&[]);
    for args in [
        &["--kill"][..],
        &["--since"],
        &["--since", "yesterday"],
        &["--since", "2026-12-24"],
    ] {
        let (code, output, error) = clone.run("leftovers.sh", args);
        assert_eq!((code, output.as_str()), (2, ""), "{args:?}");
        assert!(error.contains("leftovers: "), "{args:?}: {error}");
    }
}

#[test]
fn quality_checks_the_leftovers_at_its_end() {
    let clone = Clone::new();
    let calls = clone.root.join("calls");
    // A leftover that stays does not change the exit code of `quality.sh`.
    write(
        &clone.root.join("scripts/leftovers.sh"),
        &format!("echo \"call $*\" >> '{}'\nexit 1\n", calls.display()),
    );
    for code in [0, 7] {
        let _ = fs::remove_file(&calls);
        clone.program("cargo", &format!("exit {code}"));
        let before = now();

        let (result, output, error) = clone.run("quality.sh", &[]);

        assert_eq!(result, code, "{output}{error}");
        let text = read(&calls);
        let lines: Vec<&str> = text.lines().collect();
        // It stops the leftovers of its own run only. Then it lists the others.
        let since = lines[0]
            .strip_prefix("call --stop --since ")
            .expect("the stop of its own leftovers");
        assert!(
            since >= before.as_str() && since <= now().as_str(),
            "{since}"
        );
        assert_eq!(lines[1..], ["call "]);
    }
}
