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

#[test]
fn sc76_each_cli_has_its_models_and_efforts() {
    let clis = catalog::clis_with(None).unwrap();

    for cli in &clis.clis {
        assert!(!cli.models.is_empty(), "{} has no model", cli.key);
        assert!(
            cli.model(&cli.default_model).is_some(),
            "{}: the default model is not a model",
            cli.key
        );
        assert!(
            cli.efforts_of(&cli.default_model)
                .contains(&cli.default_effort),
            "{}: the default model has no effort {}",
            cli.key,
            cli.default_effort
        );
        for model in &cli.models {
            for effort in model.efforts.iter().flatten() {
                assert!(
                    cli.efforts.contains(effort),
                    "{}: {} has the effort {effort}, the CLI not",
                    cli.key,
                    model.id
                );
            }
        }
    }
    for cli in &clis.clis {
        let want = if cli.key == "claude" {
            ".claude/skills"
        } else {
            ".agents/skills"
        };
        assert_eq!(cli.skills_dir, want, "{}", cli.key);
    }
}

#[test]
fn sc77_a_local_catalog() {
    let folder = tempfile::TempDir::new().unwrap();
    let local = folder.path().join("clis.toml");
    let base = catalog::clis_with(None).unwrap();
    let vibe = base.get("vibe").unwrap();
    std::fs::write(
        &local,
        "[[clis]]\nkey = \"claude\"\nmodels = [{ id = \"claude-opus-5-5\" }, { id = \"claude-next-6\" }]\n\n".to_string()
            + &vibe_like("mycli"),
    )
    .unwrap();

    let clis = catalog::clis_with(Some(&local)).unwrap();

    assert_eq!(
        clis.keys(),
        ["claude", "codex", "grok", "vibe", "antigravity", "mycli"]
    );
    let claude = clis.get("claude").unwrap();
    let models: Vec<_> = claude.models.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(models, ["claude-opus-5-5", "claude-next-6"]);
    assert_eq!(claude.label, "Claude Code");
    assert_eq!(clis.get("mycli").unwrap().program, "mycli");
    assert_eq!(clis.get("vibe").unwrap().label, vibe.label);
}

#[test]
fn sc78_a_local_catalog_that_is_not_valid() {
    let folder = tempfile::TempDir::new().unwrap();
    let local = folder.path().join("clis.toml");
    std::fs::write(&local, "[[clis]]\nkey = \"claude\"\ncolour = \"red\"\n").unwrap();

    let error = format!("{:#}", catalog::clis_with(Some(&local)).unwrap_err());

    assert!(error.contains(&local.display().to_string()), "{error}");

    std::fs::write(&local, "[clis]\nkey = \"claude\"\n").unwrap();
    let error = format!("{:#}", catalog::clis_with(Some(&local)).unwrap_err());
    assert!(error.contains(&local.display().to_string()), "{error}");
}

/// A full CLI entry with the key `key`.
fn vibe_like(key: &str) -> String {
    format!(
        "[[clis]]\nkey = \"{key}\"\nlabel = \"My CLI\"\nprogram = \"{key}\"\nversion_args = [\"--version\"]\n\
         url = \"https://example.org\"\nmodels = [{{ id = \"m1\" }}]\nefforts = [\"low\"]\ndefault_model = \"m1\"\n\
         default_effort = \"low\"\nskills_dir = \".agents/skills\"\nskill_call = \"/<skill>\"\npaste_wait_ms = [500, 500, 5000]\n[clis.start]\nmodel = [\"--model\", \"<model>\"]\n\
         [clis.hooks]\ndelivery = \"vibe-toml\"\nfile = \".mycli/hooks.toml\"\nevent_key = \"event\"\n\
         [clis.screen]\ninput = \"line\"\nprompt_mark = \">\"\n"
    )
}

#[test]
fn sc363_the_form_of_a_local_catalog() {
    let folder = tempfile::TempDir::new().unwrap();
    let local = folder.path().join("clis.toml");
    let error = |text: &str| {
        std::fs::write(&local, text).unwrap();
        format!("{:#}", catalog::clis_with(Some(&local)).unwrap_err())
    };
    let context = format!("the local CLI catalog {} is not valid", local.display());

    assert_eq!(
        error("colour = \"red\"\n"),
        format!("{context}: the key `colour` is not a key of a CLI catalog")
    );
    assert_eq!(
        error("clis = [1]\n"),
        format!("{context}: each entry of `clis` must be a table")
    );
}
