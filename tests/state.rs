//! The scenarios of `docs/scenarios/state.md`. SC607 and SC609 also have tests in
//! `tests/workspace.rs`, `tests/reviewers.rs`, `tests/gate.rs` and `tests/panes.rs`. They run on Linux and
//! macOS.
#![cfg(unix)]

mod common;

use common::{Mode, Sandbox, read, write};
use loopness::board::waits::Store;
use loopness::messaging::log;
use loopness::process;
use loopness::review::numbers::{self, Event};
use loopness::session::{self, workspace};
use serde_json::Value;
use std::collections::BTreeSet;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::thread::{scope, sleep};
use std::time::{Duration, Instant};

const STATE: &str = "work/shop/.loopness/state";
/// The text of a person in the target of a link.
const NOTES: &str = "1\n2\n3\n4\n5\n";

fn success(output: &Output) {
    assert!(output.status.success(), "{output:?}");
}

/// The project `shop` with the service `api`, and an empty state folder.
fn shop() -> Sandbox {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api"]);
    std::fs::create_dir_all(sandbox.path(STATE)).unwrap();
    sandbox
}

/// Run loopness as the Architect in the project folder.
fn architect(sandbox: &Sandbox, args: &[&str]) {
    success(&sandbox.loopness_as("work/shop", "architect", args));
}

/// Put a link at `name` of the state folder. The result is its target, a file of a person.
fn link(sandbox: &Sandbox, name: &str) -> PathBuf {
    let target = sandbox.path(&format!("outside/{name}"));
    write(&target, NOTES);
    let place = sandbox.path(&format!("{STATE}/{name}"));
    let _ = std::fs::remove_file(&place);
    symlink(&target, place).unwrap();
    target
}

/// The text of the state file `name`. It is a normal file.
fn own(sandbox: &Sandbox, name: &str) -> String {
    let path = sandbox.path(&format!("{STATE}/{name}"));
    let meta = std::fs::symlink_metadata(&path).unwrap();
    assert!(meta.is_file(), "{name} is not a normal file");
    read(&path)
}

/// The number of the lines of the loop log that tell the removal of the link `name`.
fn told(sandbox: &Sandbox, name: &str) -> usize {
    let line = format!("removed a symbolic link: `.loopness/state/{name}` is a file of loopness");
    own(sandbox, "loop.log").matches(&line).count()
}

/// The titles of the tasks in the board file.
fn titles(sandbox: &Sandbox) -> Vec<String> {
    let board: Value = serde_json::from_str(&own(sandbox, "board.json")).unwrap();
    let items = board["items"].as_array().unwrap().iter();
    items
        .map(|item| item["title"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn sc607_the_lock_of_the_board() {
    let sandbox = shop();
    let target = link(&sandbox, "board.lock");
    let start = Instant::now();

    architect(&sandbox, &["board", "add", "api", "One"]);

    assert_eq!(read(&target), NOTES);
    // A link with no target.
    std::fs::remove_file(&target).unwrap();
    symlink(&target, sandbox.path(&format!("{STATE}/board.lock"))).unwrap();
    architect(&sandbox, &["board", "add", "api", "Two"]);
    assert!(!target.exists());

    // A lock of a different command takes 10 seconds.
    assert!(start.elapsed() < Duration::from_secs(8));
    assert_eq!(titles(&sandbox), ["One", "Two"]);
    assert_eq!(told(&sandbox, "board.lock"), 2);
    let lock = sandbox.path(&format!("{STATE}/board.lock"));
    assert!(std::fs::symlink_metadata(lock).is_err(), "the lock stays");
}

/// The mark of `/loopness-init`, and the index of the reviews.
#[test]
fn sc607_the_other_files() {
    let sandbox = shop();
    let mark = link(&sandbox, "initialized");
    let index = sandbox.path("work/shop/.loopness/codereview/tasks/INDEX.md");
    write(&index, "");
    std::fs::remove_file(&index).unwrap();
    symlink(&mark, &index).unwrap();

    architect(&sandbox, &["init", "--done"]);
    architect(&sandbox, &["review", "index"]);

    assert_eq!(read(&mark), NOTES);
    assert_eq!(own(&sandbox, "initialized"), "ok\n");
    assert_eq!(told(&sandbox, "initialized"), 1);
    assert!(std::fs::symlink_metadata(&index).unwrap().is_file());
    assert!(read(&index).starts_with("# Past reviews"));
    let line =
        "removed a symbolic link: `.loopness/codereview/tasks/INDEX.md` is a file of loopness";
    assert_eq!(own(&sandbox, "loop.log").matches(line).count(), 1);
}

/// Loopness cannot remove the link: it writes nothing through it.
#[test]
fn sc607_a_folder_that_takes_no_write() {
    let sandbox = shop();
    let target = link(&sandbox, "initialized");
    let state = sandbox.path(STATE);

    let mode = Mode::set(&state, 0o555, 0o755);
    let output = sandbox.loopness_as("work/shop", "architect", &["init", "--done"]);
    let lock = format!("{:#}", workspace::lock(&state).unwrap_err());
    drop(mode);

    assert_eq!(output.status.code(), Some(2));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("cannot remove the symbolic link"), "{error}");
    assert!(lock.starts_with("cannot make "), "{lock}");
    assert!(lock.contains("workspace.lock"), "{lock}");
    assert_eq!(read(&target), NOTES);
}

#[test]
fn sc608_the_files_that_grow() {
    let sandbox = shop();
    // The board keeps 3 done tasks: the fourth one moves the first one to the archive.
    for number in 1..=4 {
        architect(&sandbox, &["board", "add", "api", &format!("T{number}")]);
    }
    for id in ["B1", "B2", "B3"] {
        architect(&sandbox, &["board", "set", id, "done"]);
    }
    let names = ["loop.log", "board-archive.jsonl", "reviews.jsonl"];
    let targets = names.map(|name| link(&sandbox, name));
    let project = session::project(&sandbox.real("work/shop"), None).unwrap();
    let event = Event::new("opened", "codereview-api");

    let write_all = || {
        architect(&sandbox, &["log", "a line"]);
        architect(&sandbox, &["board", "set", "B4", "done"]);
        numbers::record(&project, &event);
    };
    write_all();

    for target in &targets {
        assert_eq!(read(target), NOTES);
    }
    for name in names {
        assert_eq!(told(&sandbox, name), 1, "{name}");
    }
    assert!(own(&sandbox, "loop.log").contains("\tarchitect: a line\n"));
    let archived = own(&sandbox, "board-archive.jsonl");
    let task: Value = serde_json::from_str(&archived).unwrap();
    assert_eq!(task["id"], "B1");
    let saved: Event = serde_json::from_str(&own(&sandbox, "reviews.jsonl")).unwrap();
    assert_eq!(saved, event);

    // A link with no target makes no file outside the project. The next line stays in the file.
    let target = link(&sandbox, "loop.log");
    std::fs::remove_file(&target).unwrap();
    architect(&sandbox, &["log", "one"]);
    architect(&sandbox, &["log", "two"]);
    assert!(!target.exists());
    let lines = own(&sandbox, "loop.log");
    assert_eq!(lines.lines().count(), 3, "{lines}");
    assert!(lines.ends_with("architect: two\n"), "{lines}");
}

/// The state folder of a work has its own loop log.
#[test]
fn sc608_a_file_of_a_work() {
    let sandbox = shop();
    let target = sandbox.path("outside/notes.txt");
    write(&target, NOTES);
    let state = sandbox.path("work/shop/.loopness/works/fix/state");
    std::fs::create_dir_all(&state).unwrap();
    symlink(&target, state.join("loop.log")).unwrap();

    log::write(&state, "a line");

    assert_eq!(read(&target), NOTES);
    let text = read(&state.join("loop.log"));
    let line =
        "\tremoved a symbolic link: `.loopness/works/fix/state/loop.log` is a file of loopness\n";
    assert!(text.contains(line), "{text}");
    assert!(text.ends_with("\ta line\n"), "{text}");
    assert_eq!(names(&sandbox.path(STATE)), BTreeSet::new());
}

/// A second command found the link too, and it waits. The first command replaced the link then.
#[test]
fn sc608_two_commands_find_the_same_link() {
    let sandbox = shop();
    let target = link(&sandbox, "loop.log");
    let state = sandbox.path(STATE);
    let folder = std::fs::File::open(&state).unwrap();
    folder.lock().unwrap();
    scope(|threads| {
        threads.spawn(|| log::write(&state, "second"));
        sleep(Duration::from_millis(500));
        std::fs::remove_file(state.join("loop.log")).unwrap();
        write(&state.join("loop.log"), "first\n");
        folder.unlock().unwrap();
    });

    assert_eq!(read(&target), NOTES);
    let text = own(&sandbox, "loop.log");
    assert!(text.starts_with("first\n"), "{text}");
    assert!(text.ends_with("\tsecond\n"), "{text}");
    assert_eq!(told(&sandbox, "loop.log"), 0);
}

#[test]
fn sc609_the_temporary_file_of_the_board() {
    let sandbox = shop();
    let target = sandbox.path("outside/notes.txt");
    write(&target, NOTES);
    // `exec` keeps the process ID of the shell.
    let script = "ln -s \"$TARGET\" \".loopness/state/.board-$$.tmp\" && exec \"$LOOPNESS\" board add api One";
    sandbox.link("ln");
    let output = process::output(
        sandbox
            .command("sh")
            .current_dir(sandbox.path("work/shop"))
            .env("TARGET", &target)
            .env("LOOPNESS", env!("CARGO_BIN_EXE_loopness"))
            .env("LOOPNESS_AGENT", "architect")
            .args(["-c", script])
            .stdin(Stdio::null()),
    );

    success(&output.unwrap());
    assert_eq!(read(&target), NOTES);
    assert_eq!(titles(&sandbox), ["One"]);
    let rest = names(&sandbox.path(STATE));
    assert!(!rest.iter().any(|name| name.ends_with(".tmp")), "{rest:?}");
}

/// The names in the folder `folder`.
fn names(folder: &Path) -> BTreeSet<String> {
    let entries = std::fs::read_dir(folder).unwrap();
    entries
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn sc609_the_temporary_file_of_the_waits() {
    let sandbox = shop();
    let target = sandbox.path("outside/notes.txt");
    write(&target, NOTES);
    let state = sandbox.path(STATE);
    // This process writes the waits.
    let temporary = state.join(format!(".waits-{}.tmp", std::process::id()));
    symlink(&target, temporary).unwrap();

    Store::new(state.clone());

    assert_eq!(read(&target), NOTES);
    serde_json::from_str::<Value>(&own(&sandbox, "waits.json")).unwrap();
    assert_eq!(names(&state), BTreeSet::from(["waits.json".to_string()]));
}

#[test]
fn sc609_a_state_file_that_is_a_link() {
    let sandbox = shop();
    let task = |title: &str| {
        format!(
            r#"{{"next":8,"items":[{{"id":"B7","service":"api","title":"{title}","status":"build","created":"2026-12-24T10:00:00Z","updated":"2026-12-24T10:00:00Z"}}]}}"#
        )
    };
    let board = link(&sandbox, "board.json");
    write(&board, &task("Of the target"));
    let service = r#"{"services":[{"service":"of-the-target","look":"idle","worked":5}]}"#;
    let waits = link(&sandbox, "waits.json");
    write(&waits, service);

    architect(&sandbox, &["board", "add", "api", "One"]);
    Store::new(sandbox.path(STATE));

    assert_eq!(read(&board), task("Of the target"));
    assert_eq!(read(&waits), service);
    assert_eq!(titles(&sandbox), ["One"]);
    let text = own(&sandbox, "waits.json");
    assert!(!text.contains("of-the-target"), "{text}");
    for name in ["board.json", "waits.json"] {
        assert_eq!(told(&sandbox, name), 1, "{name}");
    }
}

#[test]
fn sc609_a_linked_state_folder() {
    let sandbox = shop();
    let state = sandbox.path(STATE);
    let real = sandbox.path("elsewhere/state");
    std::fs::create_dir_all(&real).unwrap();
    std::fs::remove_dir(&state).unwrap();
    symlink(&real, &state).unwrap();
    let target = link(&sandbox, "board.json");

    architect(&sandbox, &["board", "add", "api", "One"]);
    architect(&sandbox, &["log", "a line"]);

    assert_eq!(std::fs::read_link(&state).unwrap(), real);
    assert_eq!(
        names(&real),
        BTreeSet::from(["board.json", "loop.log"].map(str::to_string))
    );
    assert_eq!(titles(&sandbox), ["One"]);
    assert!(own(&sandbox, "loop.log").ends_with("\tarchitect: a line\n"));
    // A state file in that folder that is a link itself.
    assert_eq!(read(&target), NOTES);
    assert_eq!(told(&sandbox, "board.json"), 1);
}

#[test]
fn sc610_two_commands_at_the_same_time() {
    let sandbox = shop();
    let writer = |name: &str| {
        for number in 1..=100 {
            let text = format!("{name}{number}");
            architect(&sandbox, &["log", &text]);
            architect(&sandbox, &["board", "add", "api", &text]);
        }
    };
    scope(|threads| {
        threads.spawn(|| writer("a"));
        threads.spawn(|| writer("b"));
    });

    let all: BTreeSet<String> = (1..=100)
        .flat_map(|number| [format!("a{number}"), format!("b{number}")])
        .collect();
    let tasks = titles(&sandbox);
    assert_eq!(tasks.len(), 200);
    assert_eq!(BTreeSet::from_iter(tasks), all);
    let file = sandbox.path(&format!("{STATE}/loop.log"));
    let text = read(&file);
    // `read` gives only the lines with a correct time.
    let lines = log::read(&file, 1000);
    assert_eq!(lines.len(), text.lines().count());
    let said: Vec<String> = lines
        .iter()
        .filter_map(|(_, line)| line.strip_prefix("architect: ").map(str::to_string))
        .collect();
    assert_eq!(said.len(), 200, "{text}");
    assert_eq!(BTreeSet::from_iter(said), all);
}

/// The calls that open a file for a write, or that write or copy a file.
const CALLS: [&str; 5] = [
    "File::create",
    "File::options",
    "OpenOptions::new",
    "fs::write",
    "fs::copy",
];

/// The places outside the module that can write a file: the source file, the text of its line, and the
/// cause.
const ALLOWED: [(&str, &str, &str); 9] = [
    (
        "agentcli/files.rs",
        "fs::write(&path, new)",
        "the hook file or the rules file of a CLI, in the folder of an agent in the project. It is not a \
         state file. This write still follows a link",
    ),
    (
        "agentcli/files.rs",
        "fs::write(&path, text)",
        "`.git/info/exclude`: a file of git. git does not keep it, so a repository cannot have a link there",
    ),
    (
        "assets/sync.rs",
        "fs::write(&target, bytes)",
        "D12: a skill or an instruction file. A person can link it",
    ),
    (
        "board/models.rs",
        "fs::write(&temporary, serde_json::to_string_pretty(self)?",
        "D12: a file of ~/.config/loopness",
    ),
    (
        "config/edit.rs",
        "fs::write(&path, document.to_string())",
        "D12: loopness.toml. A person can link it",
    ),
    (
        "config/lock.rs",
        "fs::write(&path, format!(\"{HEADER}{text}\"))",
        "D12: loopness.lock",
    ),
    (
        "config/registry.rs",
        "fs::write(path, format!(\"{HEADER}{text}\"))",
        "D12: a file of ~/.config/loopness",
    ),
    (
        "session/work.rs",
        "fs::copy(source, target)",
        "a `work_copy` file of the person in a new worktree",
    ),
    (
        "ui/mod.rs",
        "let mut options = std::fs::OpenOptions::new();",
        "the data of a popup in the temporary folder: `create_new` follows no link",
    ),
];

/// The `.rs` files in `folder` and its folders.
fn sources(folder: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(sources(&path));
        } else if path.extension().is_some_and(|end| end == "rs") {
            files.push(path);
        }
    }
    files
}

#[test]
fn sc611_a_write_around_the_module() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    for file in sources(&src) {
        let name = file.strip_prefix(&src).unwrap().display().to_string();
        if name == "statefile.rs" {
            continue;
        }
        for line in read(&file).lines().map(str::trim) {
            if !line.starts_with("//") && CALLS.iter().any(|call| line.contains(call)) {
                found.push((name.clone(), line.to_string()));
            }
        }
    }

    let is = |(file, text, _): &(&str, &str, &str), (name, line): &(String, String)| {
        file == name && line.contains(text)
    };
    let new: Vec<_> = found
        .iter()
        .filter(|line| !ALLOWED.iter().any(|allowed| is(allowed, line)))
        .collect();
    assert!(
        new.is_empty(),
        "write a state file with `src/statefile.rs`, or add the line with its cause: {new:#?}"
    );
    for allowed in &ALLOWED {
        let count = found.iter().filter(|line| is(allowed, line)).count();
        assert_eq!(count, 1, "{allowed:?}");
    }
}
