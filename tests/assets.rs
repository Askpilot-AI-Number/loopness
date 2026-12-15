//! The scenarios of `docs/scenarios/assets.md`.

mod common;

use common::{read, write};
use loopness::assets;
use loopness::assets::block;
use loopness::assets::render::render;
use loopness::assets::sync::{self, Action, Decision, Kind, Managed, Step};
use loopness::config::lock::{Lock, hash};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

fn file(path: &str, text: &str) -> Managed {
    Managed {
        kind: Kind::File,
        path: path.to_string(),
        content: text.as_bytes().to_vec(),
    }
}

fn agents_block(path: &str, text: &str) -> Managed {
    Managed {
        kind: Kind::Block,
        path: path.to_string(),
        content: text.as_bytes().to_vec(),
    }
}

/// 1 full sync: read the lock, plan, apply with `decision` for each changed target, save the lock.
fn sync(root: &Path, managed: &[Managed], decision: Decision) -> Vec<Step> {
    let mut lock = Lock::load(root).expect("the lock file is valid");
    let steps = sync::plan(root, managed, &lock).expect("the plan works");
    sync::apply(root, &steps, &mut lock, |_| decision).expect("the sync works");
    lock.save(root).expect("the lock file is written");
    steps
}

fn action_of(steps: &[Step], path: &str) -> Action {
    steps
        .iter()
        .find(|step| step.path == path)
        .expect("a step for the path")
        .action
}

#[test]
fn sc11_the_binary_holds_each_asset() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let mut on_disk = Vec::new();
    let mut pending = vec![folder.clone()];
    while let Some(current) = pending.pop() {
        for entry in fs::read_dir(current).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else if path.file_name().unwrap() != ".DS_Store" {
                on_disk.push(path);
            }
        }
    }

    assert!(!on_disk.is_empty());
    assert_eq!(assets::files().count(), on_disk.len());
    for path in on_disk {
        let relative: Vec<_> = path
            .strip_prefix(&folder)
            .unwrap()
            .iter()
            .map(|p| p.to_str().unwrap())
            .collect();
        let relative = relative.join("/");
        assert_eq!(
            assets::get(&relative),
            Some(fs::read(&path).unwrap().as_slice()),
            "{relative}"
        );
    }
    let paths: Vec<_> = assets::files().map(|(path, _)| path).collect();
    assert!(
        paths.windows(2).all(|pair| pair[0] < pair[1]),
        "the assets are not in the order of their paths as text: {paths:?}"
    );
}

#[test]
fn sc12_the_render_puts_in_the_values() {
    let values = BTreeMap::from([("project".to_string(), "shop".to_string())]);

    let text = render(
        "Project {{loopness:project}}, example {{name}}",
        &values,
        "x.md",
    )
    .unwrap();

    assert_eq!(text, "Project shop, example {{name}}");
}

#[test]
fn sc13_an_unknown_token_names_the_source_and_the_token() {
    let error = render(
        "Service {{loopness:colour}}",
        &BTreeMap::new(),
        "skills/x/SKILL.md",
    )
    .unwrap_err();

    let error = error.to_string();
    assert!(error.contains("skills/x/SKILL.md"), "no source in: {error}");
    assert!(
        error.contains("{{loopness:colour}}"),
        "no token in: {error}"
    );
}

#[test]
fn sc14_the_first_sync_adds_the_files() {
    let root = TempDir::new().unwrap();

    let steps = sync(
        root.path(),
        &[file("b/two.md", "two\n"), file("a/one.md", "one\n")],
        Decision::Keep,
    );

    assert!(steps.iter().all(|step| step.action == Action::Add));
    assert_eq!(read(&root.path().join("a/one.md")), "one\n");
    assert_eq!(read(&root.path().join("b/two.md")), "two\n");
    let lock = read(&root.path().join(".loopness/loopness.lock"));
    let one = lock
        .find("\"a/one.md\"")
        .expect("a/one.md is in the lock file");
    let two = lock
        .find("\"b/two.md\"")
        .expect("b/two.md is in the lock file");
    assert!(one < two, "the entries are not in path order:\n{lock}");
    assert!(
        lock.contains(&hash(b"one\n")),
        "no hash of a/one.md in:\n{lock}"
    );
    assert!(
        lock.contains(&hash(b"two\n")),
        "no hash of b/two.md in:\n{lock}"
    );
    assert!(
        !lock.contains(&root.path().display().to_string()),
        "an absolute path in:\n{lock}"
    );
}

#[test]
fn sc15_an_unchanged_file_gets_the_new_version() {
    let root = TempDir::new().unwrap();
    sync(root.path(), &[file("a.md", "old\n")], Decision::Keep);

    let steps = sync(root.path(), &[file("a.md", "new\n")], Decision::Keep);

    assert_eq!(action_of(&steps, "a.md"), Action::Update);
    assert_eq!(read(&root.path().join("a.md")), "new\n");
    assert_eq!(
        Lock::load(root.path()).unwrap().files["a.md"],
        hash(b"new\n")
    );
}

#[test]
fn sc16_a_changed_file_stays_until_a_replace() {
    let root = TempDir::new().unwrap();
    sync(root.path(), &[file("a.md", "old\n")], Decision::Keep);
    write(&root.path().join("a.md"), "mine\n");

    let steps = sync(root.path(), &[file("a.md", "new\n")], Decision::Keep);
    assert_eq!(action_of(&steps, "a.md"), Action::Changed);
    assert_eq!(read(&root.path().join("a.md")), "mine\n");

    let steps = sync(root.path(), &[file("a.md", "new\n")], Decision::Replace);
    assert_eq!(action_of(&steps, "a.md"), Action::Changed);
    assert_eq!(read(&root.path().join("a.md")), "new\n");
}

#[test]
fn sc17_the_first_sync_adopts_an_equal_file() {
    let root = TempDir::new().unwrap();
    write(&root.path().join("a.md"), "same\n");
    let before = fs::metadata(root.path().join("a.md"))
        .unwrap()
        .modified()
        .unwrap();

    let steps = sync(root.path(), &[file("a.md", "same\n")], Decision::Keep);

    assert_eq!(action_of(&steps, "a.md"), Action::Adopt);
    assert_eq!(
        fs::metadata(root.path().join("a.md"))
            .unwrap()
            .modified()
            .unwrap(),
        before
    );
    assert_eq!(
        Lock::load(root.path()).unwrap().files["a.md"],
        hash(b"same\n")
    );
}

#[test]
fn sc18_the_first_sync_finds_a_different_file() {
    let root = TempDir::new().unwrap();
    write(&root.path().join("a.md"), "mine\n");

    let steps = sync(root.path(), &[file("a.md", "new\n")], Decision::Keep);

    assert_eq!(action_of(&steps, "a.md"), Action::Changed);
    assert_eq!(read(&root.path().join("a.md")), "mine\n");
}

#[test]
fn sc19_a_removed_file_goes_only_if_nobody_changed_it() {
    let root = TempDir::new().unwrap();
    sync(
        root.path(),
        &[
            file("skills/old/SKILL.md", "old\n"),
            file("kept.md", "old\n"),
        ],
        Decision::Keep,
    );
    write(&root.path().join("kept.md"), "mine\n");

    let steps = sync(root.path(), &[], Decision::Keep);

    assert_eq!(action_of(&steps, "skills/old/SKILL.md"), Action::Delete);
    assert_eq!(action_of(&steps, "kept.md"), Action::Forget);
    assert!(
        !root.path().join("skills").exists(),
        "the empty folders stay"
    );
    assert_eq!(read(&root.path().join("kept.md")), "mine\n");
    let lock = Lock::load(root.path()).unwrap();
    assert!(lock.files.is_empty(), "the lock file has {:?}", lock.files);
}

#[test]
fn sc20_a_new_block_goes_at_the_end_of_a_file() {
    let root = TempDir::new().unwrap();
    write(
        &root.path().join("api/AGENTS.md"),
        "# My rules\n\nUse tabs.\n",
    );

    let steps = sync(
        root.path(),
        &[agents_block("api/AGENTS.md", "Run the tests.\n")],
        Decision::Keep,
    );

    assert_eq!(action_of(&steps, "api/AGENTS.md"), Action::Add);
    assert_eq!(
        read(&root.path().join("api/AGENTS.md")),
        format!(
            "# My rules\n\nUse tabs.\n\n{}\nRun the tests.\n{}\n",
            block::BEGIN,
            block::END
        )
    );
    assert_eq!(
        Lock::load(root.path()).unwrap().blocks["api/AGENTS.md"],
        hash(b"Run the tests.\n")
    );
}

#[test]
fn sc21_an_update_changes_only_the_block() {
    let root = TempDir::new().unwrap();
    let path = root.path().join("AGENTS.md");
    write(&path, "Before.\n");
    sync(
        root.path(),
        &[agents_block("AGENTS.md", "Old rule.\n")],
        Decision::Keep,
    );
    let text = read(&path) + "\nAfter.\n";
    write(&path, &text);

    let steps = sync(
        root.path(),
        &[agents_block("AGENTS.md", "New rule.\n")],
        Decision::Keep,
    );

    assert_eq!(action_of(&steps, "AGENTS.md"), Action::Update);
    assert_eq!(read(&path), text.replace("Old rule.", "New rule."));
}

#[test]
fn sc38_a_block_that_is_not_complete_stops_the_plan() {
    let root = TempDir::new().unwrap();
    let path = root.path().join("AGENTS.md");
    let text = format!("{}\nOld rule.\n\nMy own rule.\n", block::BEGIN);
    write(&path, &text);
    let mut lock = Lock::default();
    lock.blocks
        .insert("AGENTS.md".to_string(), hash(b"Old rule.\n"));

    let error = sync::plan(
        root.path(),
        &[agents_block("AGENTS.md", "New rule.\n")],
        &lock,
    )
    .unwrap_err();

    let error = format!("{error:#}");
    assert!(
        error.contains(&path.display().to_string()),
        "no file in: {error}"
    );
    assert_eq!(read(&path), text);
}

#[test]
fn sc39_a_lock_path_outside_the_project() {
    let root = TempDir::new().unwrap();
    write(
        &root.path().join(".loopness/loopness.lock"),
        &format!(
            "loopness = \"0.0.1\"\n\n[files]\n\"../outside.txt\" = \"{}\"\n",
            hash(b"x")
        ),
    );

    let error = format!("{:#}", Lock::load(root.path()).unwrap_err());

    assert!(error.contains("../outside.txt"), "no path in: {error}");
}

#[test]
fn sc362_the_files_that_the_sync_cannot_read() {
    // A token with no end.
    let error = render("a {{loopness:name\nmore", &BTreeMap::new(), "x.md").unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "x.md: the token at `{{loopness:name` has no `}}`"
    );

    // A target that is a folder: the plan cannot read it.
    let root = TempDir::new().unwrap();
    fs::create_dir_all(root.path().join("notes.md")).unwrap();
    let error = sync::plan(root.path(), &[file("notes.md", "x\n")], &Lock::default()).unwrap_err();
    assert!(
        format!("{error:#}").starts_with("cannot read "),
        "{error:#}"
    );

    // A file that the plan read, and that loopness cannot read when it writes the block.
    #[cfg(unix)]
    {
        let target = root.path().join("AGENTS.md");
        write(&target, "# Mine\n");
        let mut lock = Lock::default();
        let steps = sync::plan(root.path(), &[agents_block("AGENTS.md", "x\n")], &lock).unwrap();
        let mode = common::Mode::set(&target, 0o000, 0o644);
        let error = sync::apply(root.path(), &steps, &mut lock, |_| Decision::Keep).unwrap_err();
        drop(mode);
        assert!(
            format!("{error:#}").starts_with("cannot read "),
            "{error:#}"
        );
        assert_eq!(read(&target), "# Mine\n");
        // A new file in a folder that loopness cannot make.
        let folder = root.path().join("docs");
        fs::create_dir_all(&folder).unwrap();
        let steps = sync::plan(root.path(), &[file("docs/new/a.md", "x\n")], &lock).unwrap();
        let mode = common::Mode::set(&folder, 0o555, 0o755);
        let error = sync::apply(root.path(), &steps, &mut lock, |_| Decision::Keep).unwrap_err();
        drop(mode);
        assert!(
            format!("{error:#}").starts_with("cannot make the folder "),
            "{error:#}"
        );
    }
}
