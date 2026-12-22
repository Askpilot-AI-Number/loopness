//! The scenarios of `docs/scenarios/catalog.md`.

mod common;

use common::{MODEL_CACHE, MODEL_CACHE_FILE, write};
use loopness::catalog::{self, Clis, ModelCache};
use loopness::config::{self, Config};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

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
    let clis = catalog::clis_with(None).expect("clis.toml loads");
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
    let clis = catalog::clis_with(None).unwrap();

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

/// The CLI catalog with the model caches of the home folder `home`.
fn clis_of(local: Option<&Path>, home: &Path) -> Clis {
    let clis = catalog::clis_with(local).unwrap();
    clis.with_model_caches(Some(home))
}

/// A config with the agent `api` on Claude Code.
fn shop() -> Config {
    let text = "schema = 1\n[project]\nname = \"shop\"\n[git]\nflow = \"trunk\"\nrelease = \"main\"\n\
                [agents]\ncli = \"claude\"\n[[services]]\nname = \"api\"\npath = \"api\"\nexec = \"host\"\n";
    config::parse(text, Path::new("loopness.toml")).unwrap()
}

/// The model IDs of the CLI `key` in the popup of `api`.
fn offered(clis: &Clis, key: &str) -> Vec<String> {
    let choice =
        loopness::ui::model::choice(&shop(), clis, "api", false, PathBuf::from("result.json"))
            .unwrap();
    let cli = choice.clis.into_iter().find(|cli| cli.key == key).unwrap();
    cli.models.into_iter().map(|model| model.id).collect()
}

const CATALOG_MODELS: [&str; 2] = ["gpt-6-luna", "gpt-5.6-luna"];

/// `loopness model api --cli codex` in a sandbox with the model cache `cache` works, and it prints
/// no error.
#[cfg(unix)]
fn no_error(cache: Option<&str>) {
    let sandbox = common::Sandbox::complete();
    sandbox.project("shop", &["api"]);
    if let Some(cache) = cache {
        write(&sandbox.path("home").join(MODEL_CACHE_FILE), cache);
    }
    let output = sandbox.loopness("work/shop", &["model", "api", "--cli", "codex"]);
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success() && error.is_empty(), "{error}");
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    assert!(text.contains("gpt-6-luna"), "{text}");
}

#[test]
fn sc422_the_catalog_names_the_model_cache_of_codex() {
    let clis = catalog::clis_with(None).unwrap();

    for cli in &clis.clis {
        let want = (cli.key == "codex").then(|| ModelCache {
            file: "~/.codex/models_cache.json".to_string(),
            models: "models".to_string(),
            id: "slug".to_string(),
            efforts: "supported_reasoning_levels".to_string(),
            effort: Some("effort".to_string()),
            listed: Some(["visibility".to_string(), "list".to_string()]),
            order: Some("priority".to_string()),
        });
        assert_eq!(cli.model_cache, want, "{}", cli.key);
    }
    // The table refuses a key that it does not know.
    let folder = tempfile::TempDir::new().unwrap();
    let local = folder.path().join("clis.toml");
    let table = "[clis.model_cache]\nfile = \"f\"\nmodels = \"m\"\nid = \"i\"\nefforts = \"e\"\n";
    let codex = format!("[[clis]]\nkey = \"codex\"\n{table}");
    write(&local, &codex);
    assert!(catalog::clis_with(Some(&local)).is_ok());
    write(&local, &format!("{codex}colour = \"red\"\n"));
    let error = format!("{:#}", catalog::clis_with(Some(&local)).unwrap_err());
    assert!(error.contains("unknown field `colour`"), "{error}");
}

/// Requirement 5 of the model cache, with no scenario: `tests/common/mod.rs` moves the home folder of
/// each test program before its first test.
#[test]
fn no_test_reads_the_files_of_the_person() {
    use loopness::config::registry;
    let home = PathBuf::from(common::NO_HOME);

    assert_eq!(registry::home(), Some(home.clone()));
    let local = registry::path().unwrap();
    assert_eq!(local, home.join(".config/loopness/projects.toml"));
    assert!(!home.exists());
}

#[test]
fn sc428_no_cache_file() {
    let home = tempfile::TempDir::new().unwrap();

    let clis = clis_of(None, home.path());

    assert_eq!(offered(&clis, "codex"), CATALOG_MODELS);
    assert_eq!(clis.get("codex").unwrap().default_model, "gpt-6-luna");
    #[cfg(unix)]
    no_error(None);
}

#[test]
fn sc429_a_cache_that_loopness_cannot_use() {
    let hidden = MODEL_CACHE.replace("\"list\"", "\"hide\"");
    let no_effort = r#"{ "models": [
        { "slug": "gpt-a", "visibility": "list", "supported_reasoning_levels": [] },
        { "slug": "gpt-b", "visibility": "list", "supported_reasoning_levels": "low" },
        { "slug": "gpt-c", "visibility": "list" },
        { "visibility": "list", "supported_reasoning_levels": [{ "effort": "low" }] }
    ] }"#;
    for cache in [
        "not JSON",
        "{ \"client_version\": \"0.179.0\" }",
        "{ \"models\": 1 }",
        "{ \"models\": [] }",
        &hidden,
        no_effort,
    ] {
        let home = tempfile::TempDir::new().unwrap();
        // A usable cache before it changes nothing.
        write(&home.path().join(MODEL_CACHE_FILE), MODEL_CACHE);
        let base = catalog::clis_with(None).unwrap();
        let before = base.with_model_caches(Some(home.path()));
        assert_eq!(offered(&before, "codex"), ["gpt-b", "gpt-a"]);
        write(&home.path().join(MODEL_CACHE_FILE), cache);

        let clis = base.with_model_caches(Some(home.path()));

        let codex = clis.get("codex").unwrap();
        let models: Vec<&str> = codex.models.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(models, CATALOG_MODELS, "{cache}");
        assert_eq!(offered(&clis, "codex"), CATALOG_MODELS, "{cache}");
        #[cfg(unix)]
        no_error(Some(cache));
    }
}

#[test]
fn sc430_a_local_models_list_turns_off_the_cache() {
    let home = tempfile::TempDir::new().unwrap();
    write(&home.path().join(MODEL_CACHE_FILE), MODEL_CACHE);
    let local = home.path().join("clis.toml");
    let codex = "[[clis]]\nkey = \"codex\"\nmodels = [{ id = \"gpt-mine\" }]\n";
    // A cache with the form of a different CLI: an absolute path, each model is listed, the order of
    // the file, and an effort is a text.
    let cache = home.path().join("mycli.json");
    write(
        &cache,
        r#"{ "list": [{ "name": "my-2", "levels": ["low"] }, { "name": "my-1", "levels": ["low", "top"] }] }"#,
    );
    let table = format!(
        "[clis.model_cache]\nfile = '{}'\nmodels = \"list\"\nid = \"name\"\nefforts = \"levels\"\n",
        cache.display()
    );
    write(&local, &format!("{codex}\n{}{table}", vibe_like("mycli")));

    let clis = clis_of(Some(&local), home.path());

    assert_eq!(offered(&clis, "codex"), ["gpt-mine"]);
    let mut config = shop();
    config.services[0].cli = Some("codex".to_string());
    config.services[0].model = Some("gpt-a".to_string());
    let error = format!("{:#}", config.runtime("api", &clis).unwrap_err());
    assert!(error.contains("`gpt-a` is not a model of codex"), "{error}");
    assert_eq!(offered(&clis, "mycli"), ["my-2", "my-1"]);
    let mycli = clis.get("mycli").unwrap();
    assert_eq!(mycli.efforts_of("my-1"), ["low", "top"]);
    // With no home folder, only a cache with `~` in its path is not usable.
    let base = catalog::clis_with(Some(&local)).unwrap();
    assert_eq!(
        offered(&base.with_model_caches(None), "mycli"),
        ["my-2", "my-1"]
    );
    let binary = catalog::clis_with(None).unwrap().with_model_caches(None);
    assert_eq!(offered(&binary, "codex"), CATALOG_MODELS);
    // A local entry of Codex with its own `model_cache` uses that cache.
    write(&local, &format!("{codex}{table}"));
    let clis = clis_of(Some(&local), home.path());
    assert_eq!(offered(&clis, "codex"), ["my-2", "my-1"]);
    assert!(clis.get("codex").unwrap().model("gpt-mine").is_some());
    // A local entry with no `models` keeps the cache.
    write(&local, "[[clis]]\nkey = \"codex\"\nlabel = \"Mine\"\n");
    let clis = clis_of(Some(&local), home.path());
    assert_eq!(offered(&clis, "codex"), ["gpt-b", "gpt-a"]);
}
