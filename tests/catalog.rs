//! The scenarios of `docs/scenarios/catalog.md`.

mod common;

use clap::CommandFactory;
use common::{MODEL_CACHE, MODEL_CACHE_FILE, write};
use loopness::agentcli::files::rules_text;
use loopness::agentcli::start::{StartCommand, start_command};
use loopness::catalog::{self, Clis, Commands, ModelCache, ModelFilter};
use loopness::config::{self, Config, Runtime};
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
fn sc422_the_catalog_names_the_model_cache_of_3_clis() {
    let clis = catalog::clis_with(None).unwrap();
    let text = |text: &str| Some(text.to_string());
    let codex = ModelCache {
        file: "~/.codex/models_cache.json".to_string(),
        newest: None,
        models: "models".to_string(),
        id: text("slug"),
        efforts: "supported_reasoning_levels".to_string(),
        effort: text("effort"),
        listed: Some(["visibility".to_string(), "list".to_string()]),
        hidden: None,
        order: text("priority"),
        filter: None,
    };
    let grok = ModelCache {
        file: "~/.grok/models_cache.json".to_string(),
        newest: None,
        models: "models".to_string(),
        id: None,
        efforts: "info.reasoning_efforts".to_string(),
        effort: text("value"),
        listed: None,
        hidden: text("info.hidden"),
        order: None,
        filter: None,
    };
    let feature = "payload.features.vibe_cli_model_catalog_filter";
    let vibe = ModelCache {
        file: "~/.vibe/model_catalog_cache.json".to_string(),
        newest: text("stored_at_timestamp"),
        models: "payload.models".to_string(),
        id: text("id"),
        efforts: "parameters.reasoning".to_string(),
        effort: None,
        listed: None,
        hidden: text("requires"),
        order: None,
        filter: Some(ModelFilter {
            file: "~/.vibe/experiment_eval_cache.json".to_string(),
            newest: text("stored_at_timestamp"),
            rules: format!("{feature}.rules"),
            force: "force".to_string(),
            default: format!("{feature}.defaultValue"),
            hide: "hide".to_string(),
        }),
    };

    for cli in &clis.clis {
        let want = match cli.key.as_str() {
            "codex" => Some(&codex),
            "grok" => Some(&grok),
            "vibe" => Some(&vibe),
            _ => None,
        };
        assert_eq!(cli.model_cache.as_ref(), want, "{}", cli.key);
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

/// The IDs that the popup of `api` offers for the CLI `key`, with the files `files` in the home
/// folder.
fn offered_with(key: &str, files: &[(&str, &str)]) -> Vec<String> {
    offered(&clis_with_files(files), key)
}

/// The CLI catalog of the binary with the files `files` in the home folder.
fn clis_with_files(files: &[(&str, &str)]) -> Clis {
    let home = tempfile::TempDir::new().unwrap();
    for (path, text) in files {
        write(&home.path().join(path), text);
    }
    clis_of(None, home.path())
}

/// A config with `model` of the CLI `cli` for `api` is valid.
fn valid(clis: &Clis, cli: &str, model: &str, effort: &str) {
    let mut config = shop();
    config.services[0].cli = Some(cli.to_string());
    config.services[0].model = Some(model.to_string());
    config.services[0].effort = Some(effort.to_string());
    assert_eq!(config.runtime("api", clis).unwrap().model, model);
}

const DAY: u64 = 24 * 60 * 60;

/// The time of an entry of today in the files of Mistral Vibe, in seconds.
fn today() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.unwrap().as_secs()
}

/// The fixed list of Mistral Vibe.
const VIBE_MODELS: [&str; 7] = [
    "mistral-large-4-0",
    "mistral-5-0-flash",
    "mistral-5-0-nano",
    "mistral-medium-latest",
    "zai-glm-5-3",
    "zai-glm-5-3-flash",
    "deepseek-v4-1-flash-1017",
];

#[test]
fn sc556_the_grok_build_file() {
    let clis = clis_with_files(&[(common::GROK_CACHE_FILE, common::GROK_CACHE)]);

    assert_eq!(offered(&clis, "grok"), ["grok-5", "grok-4.7"]);
    let grok = clis.get("grok").unwrap();
    assert_eq!(grok.efforts_of("grok-5"), ["low", "high", "xhigh"]);
    assert_eq!(grok.efforts_of("grok-4.7"), ["low", "high"]);
    valid(&clis, "grok", "grok-old", "high");
    // A local catalog can name the key of the ID, also for an object.
    let mut by_id = catalog::clis_with(None).unwrap();
    let cache = by_id.clis[2].model_cache.as_mut().unwrap();
    cache.id = Some("info.id".to_string());
    let home = tempfile::TempDir::new().unwrap();
    let file = common::GROK_CACHE.replace("\"id\": \"grok-5\"", "\"id\": \"grok-five\"");
    write(&home.path().join(common::GROK_CACHE_FILE), &file);
    let by_id = by_id.with_model_caches(Some(home.path()));
    assert_eq!(offered(&by_id, "grok"), ["grok-five", "grok-4.7"]);
    // An effort that the list of the CLI does not have comes last, in the order of the file.
    let more = common::GROK_CACHE.replace(
        "{ \"value\": \"xhigh\" }",
        "{ \"value\": \"ultra\" }, { \"value\": \"extra\" }, { \"value\": \"xhigh\" }",
    );
    let clis = clis_with_files(&[(common::GROK_CACHE_FILE, &more)]);
    assert_eq!(
        clis.get("grok").unwrap().efforts_of("grok-5"),
        ["low", "high", "xhigh", "ultra", "extra"]
    );
}

#[test]
fn sc557_the_mistral_vibe_file() {
    let entry = common::vibe_entry(
        "a",
        today(),
        &[
            ("mistral-large-4-0", &["low", "medium", "high"]),
            ("mistral-5-0-flash", &["low", "high", "max"]),
        ],
    );
    let file = format!("{{ {entry} }}");

    let clis = clis_with_files(&[(common::VIBE_CACHE_FILE, &file)]);

    assert_eq!(
        offered(&clis, "vibe"),
        ["mistral-large-4-0", "mistral-5-0-flash"]
    );
    let vibe = clis.get("vibe").unwrap();
    assert_eq!(
        vibe.efforts_of("mistral-large-4-0"),
        ["low", "medium", "high"]
    );
    assert_eq!(vibe.efforts_of("mistral-5-0-flash"), ["low", "high", "max"]);
    // A model that needs a higher plan is a hidden model.
    let locked = file.replacen(
        "\"requires\":null",
        "\"requires\":{\"kind\":\"higher_plan\"}",
        1,
    );
    assert_ne!(locked, file);
    let clis = clis_with_files(&[(common::VIBE_CACHE_FILE, &locked)]);
    assert_eq!(offered(&clis, "vibe"), ["mistral-5-0-flash"]);
    valid(&clis, "vibe", "mistral-large-4-0", "medium");
}

#[test]
fn sc558_2_accounts_in_the_vibe_file() {
    let new = common::vibe_entry("a", today(), &[("model-new", &["low"])]);
    let old = common::vibe_entry("b", today() - 5 * DAY, &[("model-old", &["low"])]);
    let very_old = common::vibe_entry("c", today() - 40 * DAY, &[("model-old", &["low"])]);
    // An entry with no time does not count.
    let no_time = r#""d": { "payload": { "models": [] } }"#;

    for file in [
        format!("{{ {new}, {old} }}"),
        format!("{{ {old}, {new} }}"),
        format!("{{ {new}, {no_time} }}"),
    ] {
        assert_eq!(
            offered_with("vibe", &[(common::VIBE_CACHE_FILE, &file)]),
            ["model-new"],
            "{file}"
        );
    }
    let file = format!("{{ {very_old} }}");
    assert_eq!(
        offered_with("vibe", &[(common::VIBE_CACHE_FILE, &file)]),
        ["model-old"]
    );
}

#[test]
fn sc559_a_file_that_loopness_cannot_use() {
    let grok = |models: &str| format!("{{ \"models\": {models} }}");
    let model = |info: &str| grok(&format!("{{ \"grok-5\": {info} }}"));
    for file in [
        "not JSON".to_string(),
        "[]".to_string(),
        "{}".to_string(),
        grok("1"),
        grok("{}"),
        // With no key of an object, a model of this file has no ID.
        grok(r#"[{ "info": { "reasoning_efforts": [{ "value": "low" }] } }]"#),
        model("1"),
        model(r#"{ "info": 1 }"#),
        model(r#"{ "info": { "hidden": false } }"#),
        model(r#"{ "info": { "reasoning_efforts": "low" } }"#),
        model(r#"{ "info": { "reasoning_efforts": [] } }"#),
        model(r#"{ "info": { "reasoning_efforts": [1, { "value": 1 }] } }"#),
        model(r#"{ "info": { "hidden": "no", "reasoning_efforts": [{ "value": "low" }] } }"#),
    ] {
        assert_eq!(
            offered_with("grok", &[(common::GROK_CACHE_FILE, &file)]),
            ["grok-4.7"],
            "{file}"
        );
    }
    let entry = |time: &str, payload: &str| {
        format!("{{ \"a\": {{ \"stored_at_timestamp\": {time}, \"payload\": {payload} }} }}")
    };
    let model = |text: &str| entry("1", &format!("{{ \"models\": [{text}] }}"));
    for file in [
        "{}".to_string(),
        "[]".to_string(),
        "{ \"a\": 1 }".to_string(),
        entry(
            "\"1\"",
            r#"{ "models": [{ "id": "m", "parameters": { "reasoning": ["low"] } }] }"#,
        ),
        entry("1", "1"),
        entry("1", r#"{ "models": 1 }"#),
        model("1"),
        model(r#"{ "parameters": { "reasoning": ["low"] } }"#),
        model(r#"{ "id": 1, "parameters": { "reasoning": ["low"] } }"#),
        model(r#"{ "id": "m", "parameters": 1 }"#),
        model(r#"{ "id": "m", "parameters": { "reasoning": null } }"#),
        model(r#"{ "id": "m", "parameters": { "reasoning": [1] } }"#),
    ] {
        assert_eq!(
            offered_with("vibe", &[(common::VIBE_CACHE_FILE, &file)]),
            VIBE_MODELS,
            "{file}"
        );
    }
    // The model with no ID and the model with no effort do not count, but the other model does.
    let file = model(
        r#"{ "parameters": { "reasoning": ["low"] } }, { "id": "m" },
           { "id": "good", "parameters": { "reasoning": ["low"] } }"#,
    );
    let clis = clis_with_files(&[(common::VIBE_CACHE_FILE, &file)]);
    assert_eq!(offered(&clis, "vibe"), ["good"]);
    assert!(clis.get("vibe").unwrap().model("m").is_none());
}

#[cfg(unix)]
#[test]
fn sc559_each_command_works_with_a_file_that_loopness_cannot_use() {
    let sandbox = common::Sandbox::complete();
    sandbox.project("shop", &["api"]);
    write(
        &sandbox.path("home").join(common::GROK_CACHE_FILE),
        "not JSON",
    );
    write(&sandbox.path("home").join(common::VIBE_CACHE_FILE), "{}");
    write(
        &sandbox.path("home").join(common::VIBE_FILTER_FILE),
        "not JSON",
    );

    for (args, want) in [
        (&["info"][..], "service api"),
        (&["model", "api", "--cli", "grok"], "grok-4.7"),
        (&["model", "api", "--cli", "vibe"], "mistral-large-4-0"),
    ] {
        let output = sandbox.loopness("work/shop", args);
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success() && error.is_empty(), "{error}");
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(text.contains(want), "{text}");
    }
}

#[test]
fn sc560_the_new_claude_models() {
    let clis = clis_with_files(&[]);

    assert_eq!(
        offered(&clis, "claude"),
        [
            "claude-fable-5-2",
            "claude-opus-5-6",
            "claude-opus-5-5",
            "claude-sonnet-5-6",
            "claude-sonnet-5-5",
            "claude-haiku-5-5"
        ]
    );
    let runtime = shop().runtime("api", &clis).unwrap();
    assert_eq!(runtime.model, "claude-opus-5-6");
    assert_eq!(runtime.effort, "high");
    valid(&clis, "claude", "claude-opus-5-5", "high");
    // The other fixed lists.
    assert_eq!(offered(&clis, "vibe"), VIBE_MODELS);
    let vibe = clis.get("vibe").unwrap();
    for model in ["mistral-5-0-flash", "mistral-5-0-nano"] {
        assert_eq!(vibe.efforts_of(model), ["low", "high", "max"]);
    }
    assert_eq!(
        offered(&clis, "antigravity"),
        ["gemini-4-hydrogen", "gemini-helium"]
    );
    let antigravity = clis.get("antigravity").unwrap();
    assert_eq!(
        antigravity.efforts_of("gemini-helium"),
        ["low", "medium", "high", "xhigh"]
    );
    assert_eq!(antigravity.default_model, "gemini-4-hydrogen");
}

#[test]
fn sc561_a_local_catalog_of_a_person() {
    let home = tempfile::TempDir::new().unwrap();
    let entry = common::vibe_entry("a", today(), &[("model-new", &["low"])]);
    write(
        &home.path().join(common::VIBE_CACHE_FILE),
        &format!("{{ {entry} }}"),
    );
    let local = home.path().join("clis.toml");
    write(
        &local,
        "[[clis]]\nkey = \"vibe\"\nmodels = [{ id = \"my-model\" }]\n",
    );

    let clis = clis_of(Some(&local), home.path());

    assert_eq!(offered(&clis, "vibe"), ["my-model"]);
    assert!(clis.get("vibe").unwrap().model("model-new").is_none());
    // The form of 0.5.0: each key is 1 key of the file, also a key with a `.` in it.
    let cache = home.path().join("mine.json");
    write(
        &cache,
        r#"{ "my.models": [
            { "name": "m-2", "show": "yes", "rank": 2, "levels": [{ "my.name": "low" }] },
            { "name": "m-3", "show": "no", "rank": 3, "levels": [{ "my.name": "low" }] },
            { "name": "m-1", "show": "yes", "rank": 1, "levels": [{ "my.name": "low" }] }
        ] }"#,
    );
    write(
        &local,
        &format!(
            "[[clis]]\nkey = \"vibe\"\n[clis.model_cache]\nfile = '{}'\nmodels = \"my.models\"\n\
             id = \"name\"\nefforts = \"levels\"\neffort = \"my.name\"\nlisted = [\"show\", \"yes\"]\n\
             order = \"rank\"\n",
            cache.display()
        ),
    );
    let clis = clis_of(Some(&local), home.path());
    assert_eq!(offered(&clis, "vibe"), ["m-1", "m-2"]);
    valid(&clis, "vibe", "m-3", "low");
}

/// The model file of Mistral Vibe of SC562.
fn vibe_of_sc562() -> String {
    let entry = common::vibe_entry(
        "a",
        today(),
        &[
            ("mistral-large-4-0", &["low", "medium", "high"]),
            ("mistral-medium-latest", &["none", "high"]),
            ("zai-glm-5-3", &["low", "high", "max"]),
        ],
    );
    format!("{{ {entry} }}")
}

/// 1 entry of the filter file of Mistral Vibe 3.2.7: its name, its time and the feature.
fn filter_entry(name: &str, time: u64, feature: &str) -> String {
    format!(
        "\"{name}\": {{ \"stored_at_timestamp\": {time}, \"payload\": {{ \"features\": \
         {{ \"vibe_cli_model_catalog_filter\": {feature} }} }} }}"
    )
}

#[test]
fn sc562_the_models_that_mistral_vibe_hides() {
    let models = vibe_of_sc562();
    let clis = |filter: &str| {
        clis_with_files(&[
            (common::VIBE_CACHE_FILE, &models),
            (common::VIBE_FILTER_FILE, filter),
        ])
    };
    let hide =
        r#"{ "default": "zai-glm-5-3", "hide": ["mistral-medium-latest", "no-such-model"] }"#;
    let other = r#"{ "hide": ["zai-glm-5-3"] }"#;
    let by_default = format!("{{ \"defaultValue\": {hide}, \"rules\": [] }}");
    let by_rule = format!(
        "{{ \"defaultValue\": {other}, \"rules\": [{{ \"force\": null }}, {{ \"force\": {hide} }}, \
         {{ \"force\": {other} }}] }}"
    );
    let of_other = format!("{{ \"defaultValue\": {other} }}");
    // A value can be a text that holds the JSON.
    let text = serde_json::Value::from(hide);
    let text_by_default = format!("{{ \"defaultValue\": {text} }}");
    let text_by_rule =
        format!("{{ \"defaultValue\": {other}, \"rules\": [{{ \"force\": {text} }}] }}");
    let new = filter_entry("a", today(), &by_default);
    let old = filter_entry("b", today() - DAY, &of_other);

    for filter in [
        format!("{{ {new} }}"),
        format!("{{ {} }}", filter_entry("a", today(), &by_rule)),
        format!("{{ {} }}", filter_entry("a", today(), &text_by_default)),
        format!("{{ {} }}", filter_entry("a", today(), &text_by_rule)),
        format!("{{ {new}, {old} }}"),
        format!("{{ {old}, {new} }}"),
    ] {
        let clis = clis(&filter);
        assert_eq!(
            offered(&clis, "vibe"),
            ["mistral-large-4-0", "zai-glm-5-3"],
            "{filter}"
        );
        valid(&clis, "vibe", "mistral-medium-latest", "high");
    }
}

#[test]
fn sc562_a_filter_that_loopness_cannot_read_changes_nothing() {
    let models = vibe_of_sc562();
    let all = ["mistral-large-4-0", "mistral-medium-latest", "zai-glm-5-3"];
    assert_eq!(
        offered_with("vibe", &[(common::VIBE_CACHE_FILE, &models)]),
        all
    );
    let entry = |feature: &str| format!("{{ {} }}", filter_entry("a", today(), feature));
    for filter in [
        "not JSON".to_string(),
        "{}".to_string(),
        "[]".to_string(),
        "{ \"a\": { \"stored_at_timestamp\": 1, \"payload\": 1 } }".to_string(),
        entry("1"),
        entry(r#"{ "defaultValue": null, "rules": 1 }"#),
        entry(r#"{ "defaultValue": { "default": "zai-glm-5-3", "order": ["zai-glm-5-3"] } }"#),
        entry(r#"{ "defaultValue": { "hide": "zai-glm-5-3" } }"#),
        entry(r#"{ "defaultValue": { "hide": [1] } }"#),
        entry(r#"{ "defaultValue": "not JSON" }"#),
        // The value of the rule counts, and it is not JSON.
        entry(
            r#"{ "defaultValue": { "hide": ["zai-glm-5-3"] }, "rules": [{ "force": "not JSON" }] }"#,
        ),
        // The value of the rule counts, and it has no `hide` list.
        entry(
            r#"{ "defaultValue": { "hide": ["zai-glm-5-3"] }, "rules": [{ "force": { "settings": {} } }] }"#,
        ),
    ] {
        assert_eq!(
            offered_with(
                "vibe",
                &[
                    (common::VIBE_CACHE_FILE, &models),
                    (common::VIBE_FILTER_FILE, &filter)
                ]
            ),
            all,
            "{filter}"
        );
    }
    // With no model file, the filter does not change the fixed list.
    let filter = entry(r#"{ "defaultValue": { "hide": ["zai-glm-5-3"] } }"#);
    assert_eq!(
        offered_with("vibe", &[(common::VIBE_FILTER_FILE, &filter)]),
        VIBE_MODELS
    );
}

#[test]
fn sc563_a_local_list_with_no_default_model() {
    let folder = tempfile::TempDir::new().unwrap();
    let local = folder.path().join("clis.toml");
    let default = |key: &str, values: &str| {
        write(&local, &format!("[[clis]]\nkey = \"{key}\"\n{values}\n"));
        let clis = catalog::clis_with(Some(&local)).unwrap();
        clis.get(key).unwrap().default_model.clone()
    };
    let binary = catalog::clis_with(None).unwrap();

    for cli in &binary.clis {
        let own = "models = [{ id = \"my-2\" }, { id = \"my-1\" }]";
        assert_eq!(default(&cli.key, own), "my-2", "{}", cli.key);
        let with_default = format!(
            "models = [{{ id = \"my-2\" }}, {{ id = \"{}\" }}]",
            cli.default_model
        );
        assert_eq!(default(&cli.key, &with_default), cli.default_model);
        let named = format!("{own}\ndefault_model = \"my-1\"");
        assert_eq!(default(&cli.key, &named), "my-1", "{}", cli.key);
        assert_eq!(default(&cli.key, "label = \"Mine\""), cli.default_model);
        assert_eq!(default(&cli.key, "models = []"), cli.default_model);
    }
}

#[cfg(unix)]
#[test]
fn sc563_each_command_works_with_a_local_list_with_no_default_model() {
    let sandbox = common::Sandbox::complete();
    sandbox.project("shop", &["api"]);
    let run = |models: &str, args: &[&str]| {
        write(
            &sandbox.path("home/.config/loopness/clis.toml"),
            &format!("[[clis]]\nkey = \"claude\"\n{models}\n"),
        );
        let output = sandbox.loopness("work/shop", args);
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success() && error.is_empty(), "{error}");
        String::from_utf8_lossy(&output.stdout).to_string()
    };
    let old = "models = [{ id = \"claude-opus-5-5\" }, { id = \"claude-haiku-5-5\" }]";
    let new = "models = [{ id = \"claude-haiku-5-5\" }, { id = \"claude-opus-5-6\" }]";
    let named = format!("{old}\ndefault_model = \"claude-haiku-5-5\"");

    for (models, want) in [
        (old, "claude-opus-5-5"),
        (new, "claude-opus-5-6"),
        (&named, "claude-haiku-5-5"),
    ] {
        run(models, &["info"]);
        let shown = run(models, &["model", "api"]);
        let line = format!("model: {want} (the catalog)\n");
        assert!(shown.contains(&line), "{shown}");
    }
}

#[test]
fn sc668_a_local_catalog_of_version_0_8_1() {
    let folder = tempfile::TempDir::new().unwrap();
    let local = folder.path().join("clis.toml");
    let load = |text: &str| {
        write(&local, text);
        catalog::clis_with(Some(&local)).unwrap()
    };
    let codex = |clis: &Clis| -> Vec<String> {
        let cli = clis.get("codex").unwrap();
        let text = rules_text(cli, cli.rules.as_ref().unwrap(), false);
        let lines = text.lines().filter(|line| !line.starts_with('#'));
        lines.map(str::to_string).collect()
    };
    let settings = |clis: &Clis| -> serde_json::Value {
        let command = start(clis, "claude", "api");
        let at = command.args.iter().position(|arg| arg == "--settings");
        serde_json::from_str(&command.args[at.unwrap() + 1]).unwrap()
    };
    // The keys of version 0.8.1.
    let rules =
        "[[clis]]\nkey = \"codex\"\n[clis.rules]\nfile = \"my.rules\"\nline = \"<words>\"\n";

    // Own lists: exactly these rules, with no tool and no `ask` form.
    let clis = load(&format!(
        "[[clis]]\nkey = \"claude\"\n[clis.settings]\npermissions = true\n\
         allow = [\"Bash(my-tool *)\"]\n\n{rules}ask_line = \"ask <words>\"\nallow = [\"my-tool run\"]\n"
    ));
    assert_eq!(
        settings(&clis)["permissions"],
        serde_json::json!({ "allow": ["Bash(my-tool *)"] })
    );
    assert_eq!(codex(&clis), ["\"my-tool\", \"run\""]);

    // No own list. With no `ask_line`, the file cannot ask before an `ask` form: it has no tool.
    let clis = load(rules);
    assert_eq!(codex(&clis).len(), clis.commands.allow.len());
    assert!(!codex(&clis).contains(&"\"git\"".to_string()));
    let clis = load(&format!("{rules}ask_line = \"ask <words>\"\n"));
    assert!(codex(&clis).contains(&"\"git\"".to_string()));
    assert!(codex(&clis).contains(&"ask \"tmux\", \"kill-server\"".to_string()));

    // A new CLI with no key for the tools gets no tool.
    let text = common::read(Path::new("assets/catalog/clis.toml"));
    let claude = text.split("\n[[clis]]\n").nth(1).unwrap();
    assert!(claude.contains("key = \"claude\"") && claude.contains("tools = \"wide\"\n"));
    let mine = claude.replace("key = \"claude\"", "key = \"mine\"");
    let clis = load(&format!(
        "[[clis]]\n{}",
        mine.replace("tools = \"wide\"\n", "")
    ));
    let mine = clis.get("mine").unwrap();
    assert_eq!(mine.rules_of(false).len(), clis.commands.allow.len());
    assert!(mine.asked_tools().is_empty());
}

/// The start command of the CLI `key` of `clis` for the agent `agent`, with no home folder.
fn start(clis: &Clis, key: &str, agent: &str) -> StartCommand {
    let cli = clis.get(key).unwrap();
    let runtime = Runtime {
        cli: key.to_string(),
        model: cli.default_model.clone(),
        effort: cli.default_effort.clone(),
        sources: Default::default(),
    };
    let (folder, tasks) = (Path::new("/work/shop/api"), Path::new("/work/tasks"));
    start_command(cli, &runtime, folder, tasks, agent, None, None)
}

#[test]
fn sc627_a_local_catalog_of_version_0_7_1() {
    let folder = tempfile::TempDir::new().unwrap();
    let local = folder.path().join("clis.toml");
    let load = |text: &str| {
        write(&local, text);
        catalog::clis_with(Some(&local)).unwrap()
    };
    // The `permissions` of `--settings` of Claude Code.
    let permissions = |clis: &Clis, agent: &str| -> serde_json::Value {
        let command = start(clis, "claude", agent);
        let at = command.args.iter().position(|arg| arg == "--settings");
        let settings = &command.args[at.unwrap() + 1];
        let settings: serde_json::Value = serde_json::from_str(settings).unwrap();
        settings["permissions"].clone()
    };
    // The lines of the rules file of Codex, with no comment.
    let codex = |clis: &Clis, architect: bool| -> Vec<String> {
        let cli = clis.get("codex").unwrap();
        let text = rules_text(cli, cli.rules.as_ref().unwrap(), architect);
        let lines = text.lines().filter(|line| !line.starts_with('#'));
        lines.map(str::to_string).collect()
    };

    let clis = load(
        "[[clis]]\nkey = \"claude\"\n[clis.settings]\nhooks = true\n\
         allow = [\"Bash(my-tool *)\"]\nallow_architect = [\"Bash(my-plan *)\"]\n\n\
         [[clis]]\nkey = \"codex\"\n[clis.rules]\nfile = \"my.rules\"\nline = \"<words>\"\n\
         allow = [\"my-tool run\"]\nallow_architect = [\"my-plan\"]\n",
    );
    assert_eq!(
        permissions(&clis, "api"),
        serde_json::json!({ "allow": ["Bash(my-tool *)"] })
    );
    assert_eq!(
        permissions(&clis, "architect"),
        serde_json::json!({ "allow": ["Bash(my-tool *)", "Bash(my-plan *)"] })
    );
    assert_eq!(codex(&clis, false), ["\"my-tool\", \"run\""]);
    assert_eq!(codex(&clis, true), ["\"my-tool\", \"run\"", "\"my-plan\""]);

    // 1 of the 2 lists is sufficient, also next to `permissions = true`.
    let clis = load(
        "[[clis]]\nkey = \"claude\"\n[clis.settings]\npermissions = true\n\
         allow_architect = [\"Bash(my-plan *)\"]\n\n\
         [[clis]]\nkey = \"codex\"\n[clis.rules]\nfile = \"my.rules\"\nline = \"<words>\"\n\
         allow_architect = [\"my-plan\"]\n",
    );
    assert!(permissions(&clis, "api").is_null());
    assert_eq!(
        permissions(&clis, "architect"),
        serde_json::json!({ "allow": ["Bash(my-plan *)"] })
    );
    assert!(codex(&clis, false).is_empty());
    assert_eq!(codex(&clis, true), ["\"my-plan\""]);

    // A local table with no key for the rules.
    let clis = load(
        "[[clis]]\nkey = \"claude\"\n[clis.settings]\nhooks = true\n\n\
         [[clis]]\nkey = \"codex\"\n[clis.rules]\nfile = \"my.rules\"\nline = \"<words>\"\n\n\
         [[clis]]\nkey = \"grok\"\n[clis.start]\nargs = [\"--no-alt-screen\"]\n\n\
         [[clis]]\nkey = \"vibe\"\n[clis.start]\ntrust = [\"--trust\"]\n",
    );
    assert!(permissions(&clis, "architect").is_null());
    // With no `ask_line`, the file has no rule for a tool (SC668).
    assert_eq!(codex(&clis, false).len(), clis.commands.allow.len());
    assert_eq!(start(&clis, "grok", "api").args, ["--no-alt-screen"]);
    let vibe = start(&clis, "vibe", "api");
    let names: Vec<&str> = vibe.env.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["LOOPNESS_CLI", "LOOPNESS_AGENT"]);

    write(&local, "[commands]\nallow = [\"loopness init\"]\n");
    let error = format!("{:#}", catalog::clis_with(Some(&local)).unwrap_err());
    assert!(
        error.ends_with("the key `commands` is not a key of a CLI catalog"),
        "{error}"
    );
}

/// The visible commands of `command` with no visible subcommand, each with its full name.
fn leaves(command: &clap::Command, name: &str) -> Vec<String> {
    let visible = command.get_subcommands().filter(|sub| !sub.is_hide_set());
    let leaves: Vec<String> = visible
        .flat_map(|sub| leaves(sub, &format!("{name} {}", sub.get_name())))
        .collect();
    if leaves.is_empty() {
        vec![name.to_string()]
    } else {
        leaves
    }
}

/// What is wrong in the 3 lists of `commands` for the command definition `cli`: 1 line for each
/// problem.
fn list_problems(cli: &clap::Command, commands: &Commands) -> Vec<String> {
    let lists = [&commands.allow, &commands.allow_architect, &commands.ask];
    let entries: Vec<&String> = lists.into_iter().flatten().collect();
    let leaves = leaves(cli, "loopness");
    // The entry is the command, or a group of the command.
    let covers = |entry: &str, leaf: &str| format!("{leaf} ").starts_with(&format!("{entry} "));
    let mut problems = Vec::new();
    for leaf in &leaves {
        let count = entries.iter().filter(|entry| covers(entry, leaf)).count();
        if count != 1 {
            problems.push(format!("`{leaf}` is in {count} lists of [commands]"));
        }
    }
    for entry in entries {
        if !leaves.iter().any(|leaf| covers(entry, leaf)) {
            problems.push(format!("`{entry}` is not a command of loopness"));
        }
    }
    problems
}

#[test]
fn sc628_a_new_command_in_no_list() {
    let commands = catalog::clis_with(None).unwrap().commands;
    let cli = loopness::cli::Cli::command();
    let none: [&str; 0] = [];
    assert_eq!(list_problems(&cli, &commands), none);

    let sub = clap::Command::new;
    let new = cli
        .clone()
        .subcommand(sub("deploy"))
        .subcommand(sub("secret").hide(true))
        .mut_subcommand("pack", |pack| pack.subcommand(sub("buy")));
    assert_eq!(
        list_problems(&new, &commands),
        [
            "`loopness deploy` is in 0 lists of [commands]",
            "`loopness pack buy` is in 0 lists of [commands]"
        ]
    );

    let mut wrong = commands.clone();
    wrong.ask.push("loopness board add".to_string());
    wrong.ask.push("loopness inf".to_string());
    assert_eq!(
        list_problems(&cli, &wrong),
        [
            "`loopness board add` is in 2 lists of [commands]",
            "`loopness inf` is not a command of loopness"
        ]
    );
}
