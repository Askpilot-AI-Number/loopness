//! The scenarios of `docs/scenarios/config.md`.

mod common;

use common::write;
use loopness::config;
use std::path::PathBuf;
use tempfile::TempDir;

const SHOP: &str = r#"schema = 1

[project]
name = "shop"

[[services]]
name = "api"
path = "api"

[[services]]
name = "web"
path = "apps/web"
"#;

#[test]
fn sc4_read_the_project_config() {
    let root = TempDir::new().unwrap();
    write(&root.path().join(".loopness/loopness.toml"), SHOP);

    let config = config::load(root.path()).expect("the config is valid");

    assert_eq!(config.project.name, "shop");
    let services: Vec<_> = config
        .services
        .iter()
        .map(|s| (s.name.as_str(), s.path.clone()))
        .collect();
    assert_eq!(
        services,
        [
            ("api", PathBuf::from("api")),
            ("web", PathBuf::from("apps/web"))
        ]
    );
}

#[test]
fn sc5_find_the_project_root_from_a_subfolder() {
    let root = TempDir::new().unwrap();
    write(&root.path().join(".loopness/loopness.toml"), SHOP);
    let subfolder = root.path().join("api/src");
    std::fs::create_dir_all(&subfolder).unwrap();

    assert_eq!(config::find_root(&subfolder).as_deref(), Some(root.path()));

    let other = TempDir::new().unwrap();
    assert_eq!(config::find_root(other.path()), None);
}

#[test]
fn sc6_an_unknown_key_names_the_file_the_line_and_the_key() {
    let root = TempDir::new().unwrap();
    let path = root.path().join(".loopness/loopness.toml");
    write(
        &path,
        "schema = 1\n\n[project]\ncolour = \"red\"\nname = \"shop\"\n",
    );

    let error = format!("{:#}", config::load(root.path()).unwrap_err());

    assert!(
        error.contains(&path.display().to_string()),
        "no file in: {error}"
    );
    assert!(error.contains("line 4"), "no line in: {error}");
    assert!(error.contains("colour"), "no key in: {error}");
}

#[test]
fn sc7_a_config_of_a_newer_loopness_asks_for_an_update() {
    let root = TempDir::new().unwrap();
    write(
        &root.path().join(".loopness/loopness.toml"),
        "schema = 2\n\n[project]\nname = \"shop\"\n\n[future]\nkey = 1\n",
    );

    let error = format!("{:#}", config::load(root.path()).unwrap_err());

    assert!(
        error.contains("Update loopness"),
        "no update text in: {error}"
    );
}
