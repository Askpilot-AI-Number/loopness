//! The scenarios of `docs/scenarios/catalog.md`.

use loopness::catalog;
use std::collections::{BTreeMap, HashSet};

/// Each key of `keys` is unique.
fn assert_unique<'a>(what: &str, keys: impl IntoIterator<Item = &'a str>) {
    let mut seen = HashSet::new();
    for key in keys {
        assert!(seen.insert(key), "the key `{key}` is 2 times in {what}");
    }
}

#[test]
fn sc8_the_catalogs_load_with_unique_keys() {
    let tools = catalog::tools().expect("tools.toml loads");
    let clis = catalog::clis().expect("clis.toml loads");
    let languages = catalog::languages().expect("languages.toml loads");

    assert_unique(
        "the managers",
        tools.managers.iter().map(|m| m.key.as_str()),
    );
    assert_unique("the tools", tools.tools.iter().map(|t| t.key.as_str()));
    assert_unique("the CLIs", clis.clis.iter().map(|c| c.key.as_str()));
    assert_unique(
        "the languages",
        languages.languages.iter().map(|l| l.key.as_str()),
    );
}

#[test]
fn sc9_the_cli_catalog_has_the_5_clis_of_d5() {
    let clis = catalog::clis().unwrap();

    let programs: Vec<_> = clis
        .clis
        .iter()
        .map(|c| (c.key.as_str(), c.program.as_str()))
        .collect();
    assert_eq!(
        programs,
        [
            ("claude", "claude"),
            ("codex", "codex"),
            ("grok", "grok"),
            ("vibe", "vibe"),
            ("antigravity", "agy")
        ]
    );
    for cli in &clis.clis {
        assert!(
            !cli.install.is_empty() || !cli.url.is_empty(),
            "{} has no install command and no URL",
            cli.key
        );
    }
}

#[test]
fn sc10_each_extension_belongs_to_1_language() {
    let languages = catalog::languages().unwrap();

    let mut owner = BTreeMap::new();
    for language in &languages.languages {
        for extension in &language.extensions {
            if let Some(other) = owner.insert(extension.as_str(), language.key.as_str()) {
                panic!(
                    "the extension `{extension}` is in {other} and in {}",
                    language.key
                );
            }
        }
    }
    let keys: HashSet<_> = languages.languages.iter().map(|l| l.key.as_str()).collect();
    for curated in ["python", "typescript", "javascript", "rust", "go", "java"] {
        assert!(keys.contains(curated), "no language `{curated}`");
    }
}
