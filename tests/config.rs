//! The scenarios of `docs/scenarios/config.md`.

mod common;

use common::write;
use loopness::config::{self, Exec, Flow, Git, Host, Ship, Vcs};
use std::path::PathBuf;
use tempfile::TempDir;

const SHOP: &str = r#"schema = 1

[project]
name = "shop"

[git]
flow = "trunk"
release = "main"

[agents]
cli = "claude"

[[services]]
name = "api"
path = "api"
exec = "host"

[[services]]
name = "web"
path = "apps/web"
exec = "host"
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

/// A valid config with the keys of S2. `extra` goes at the end.
fn config_with(extra: &str) -> String {
    format!(
        "schema = 1\n\n[project]\nname = \"shop\"\n\n[git]\nflow = \"trunk\"\nrelease = \"main\"\n\n\
         [agents]\ncli = \"claude\"\n\n{extra}"
    )
}

/// The error of the config `text`, with its causes.
fn error_of(text: &str) -> String {
    let root = TempDir::new().unwrap();
    write(&root.path().join(".loopness/loopness.toml"), text);
    format!("{:#}", config::load(root.path()).unwrap_err())
}

#[test]
fn sc40_read_the_s2_keys() {
    let root = TempDir::new().unwrap();
    write(
        &root.path().join(".loopness/loopness.toml"),
        "schema = 1\n\n[project]\nname = \"shop\"\n\n[git]\nflow = \"integration\"\nrelease = \"main\"\n\
         integration = \"develop\"\n\n[vcs]\nhost = \"github\"\nowner = \"octo\"\n\n[agents]\ncli = \"claude\"\n\n\
         [[services]]\nname = \"api\"\npath = \"api\"\nexec = \"host\"\n\n\
         [[services]]\nname = \"web\"\npath = \"web\"\nexec = \"compose-run\"\ncontainer = \"web\"\n",
    );

    let config = config::load(root.path()).unwrap();

    assert_eq!(
        config.git,
        Git {
            flow: Flow::Integration,
            release: "main".into(),
            integration: Some("develop".into()),
            ship: Ship::Person,
        }
    );
    assert_eq!(
        config.vcs,
        Some(Vcs {
            host: Host::Github,
            owner: "octo".into()
        })
    );
    assert_eq!(config.agents.cli, "claude");
    assert_eq!(config.services[0].exec, Exec::Host);
    assert_eq!(config.services[0].container, None);
    assert_eq!(config.services[1].exec, Exec::ComposeRun);
    assert_eq!(config.services[1].container.as_deref(), Some("web"));
}

#[test]
fn sc41_a_name_that_is_not_valid() {
    let named =
        |name: &str| config_with("").replace("name = \"shop\"", &format!("name = \"{name}\""));
    let error = error_of(&named("my.shop"));
    assert!(error.contains("project.name"), "{error}");
    let error = error_of(&named("Shop"));
    assert!(error.contains("project.name"), "{error}");

    let service = |name: &str| {
        format!("[[services]]\nname = \"{name}\"\npath = \"api\"\nexec = \"host\"\n\n")
    };
    let error = error_of(&config_with(&service("architect")));
    assert!(error.contains("services[0].name"), "{error}");
    let error = error_of(&config_with(&service("codereview-bot")));
    assert!(error.contains("services[0].name"), "{error}");
    let error = error_of(&config_with(&(service("api") + &service("api"))));
    assert!(error.contains("services[1].name"), "{error}");
}

#[test]
fn sc42_a_service_path_outside_the_project() {
    let service = |path: &str| {
        config_with(&format!(
            "[[services]]\nname = \"api\"\npath = \"{path}\"\nexec = \"host\"\n"
        ))
    };

    let error = error_of(&service("../api"));
    assert!(
        error.contains("services[0].path") && error.contains("../api"),
        "{error}"
    );
    let error = error_of(&service("/srv/api"));
    assert!(error.contains("services[0].path"), "{error}");

    let root = TempDir::new().unwrap();
    write(&root.path().join(".loopness/loopness.toml"), &service("."));
    assert_eq!(
        config::load(root.path()).unwrap().services[0].path,
        PathBuf::from(".")
    );
}

#[test]
fn sc43_a_key_that_the_other_keys_do_not_permit() {
    let error = error_of(&config_with("").replace(
        "release = \"main\"",
        "release = \"main\"\nintegration = \"develop\"",
    ));
    assert!(error.contains("git.integration"), "{error}");
    let error = error_of(&config_with("").replace("flow = \"trunk\"", "flow = \"integration\""));
    assert!(error.contains("git.integration"), "{error}");

    let service = |lines: &str| {
        config_with(&format!(
            "[[services]]\nname = \"api\"\npath = \"api\"\n{lines}"
        ))
    };
    let error = error_of(&service("exec = \"host\"\ncontainer = \"api\"\n"));
    assert!(error.contains("services[0].container"), "{error}");
    let error = error_of(&service("exec = \"docker-exec\"\n"));
    assert!(error.contains("services[0].container"), "{error}");
}

#[test]
fn sc44_an_ai_agent_cli_that_the_catalog_does_not_have() {
    let error = error_of(&config_with("").replace("cli = \"claude\"", "cli = \"cursor\""));

    assert!(error.contains("agents.cli"), "{error}");
    assert!(
        error.contains("claude, codex, grok, vibe, antigravity"),
        "{error}"
    );
}

#[test]
fn sc45_an_edit_keeps_the_text_of_the_person() {
    let root = TempDir::new().unwrap();
    let path = root.path().join(".loopness/loopness.toml");
    let before = config_with(
        "# My services: keep api first.\n[[services]]\nname = \"api\" # the public API\npath = \"api\"\nexec = \"host\"\n",
    );
    write(&path, &before);
    std::fs::create_dir_all(root.path().join("worker")).unwrap();

    let output = loopness::process::output(
        std::process::Command::new(env!("CARGO_BIN_EXE_loopness"))
            .current_dir(root.path())
            .args(["service", "add", "worker"]),
    )
    .expect("run loopness");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let after = common::read(&path);
    assert!(
        after.starts_with(&before),
        "the text of the person changed:\n{after}"
    );
    assert!(
        after.contains("name = \"worker\""),
        "no new service in:\n{after}"
    );
}

#[test]
fn sc218_the_runtime_of_a_review_part() {
    use loopness::config::edit::AgentChange;
    let root = TempDir::new().unwrap();
    let path = root.path().join(".loopness/loopness.toml");
    write(
        &path,
        &config_with("[agents.codereview]\nmodel = \"claude-sonnet-5-5\"\n"),
    );
    let change = AgentChange {
        cli: None,
        model: Some("claude-haiku-5-5"),
        effort: Some("low"),
    };

    loopness::agentcli::model::run(root.path(), "codereview.tests", &change).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("[reviewers.parts.tests]"), "{text}");
    let clis = loopness::catalog::clis_with(None).unwrap();
    let config = config::load(root.path()).unwrap();
    let tests = config.runtime("codereview.tests", &clis).unwrap();
    assert_eq!(
        (
            tests.cli.as_str(),
            tests.model.as_str(),
            tests.effort.as_str()
        ),
        ("claude", "claude-haiku-5-5", "low")
    );
    assert_eq!(
        tests.sources,
        [
            "agents.cli",
            "reviewers.parts.tests.model",
            "reviewers.parts.tests.effort"
        ]
    );
    let security = config.runtime("codereview.security", &clis).unwrap();
    assert_eq!(security.model, "claude-sonnet-5-5");
    assert_eq!(security.sources[1], "agents.codereview.model");
    // A part whose own CLI is the CLI that the lead runs keeps the model of the lead.
    let pinned = config::parse(
        &config_with(
            "[agents.codereview]\nmodel = \"claude-sonnet-5-5\"\n\n[reviewers.parts.security]\ncli = \"claude\"\n",
        ),
        &path,
    )
    .unwrap();
    let security = pinned.runtime("codereview.security", &clis).unwrap();
    assert_eq!(security.model, "claude-sonnet-5-5");
    assert_eq!(security.sources[1], "agents.codereview.model");
    let error = error_of(&config_with(
        "[reviewers.parts.style]\nmodel = \"claude-haiku-5-5\"\n",
    ));
    assert!(
        error.contains("reviewers.parts.style")
            && error.contains("correctness, scenarios, tests, security"),
        "{error}"
    );
}

#[test]
fn sc353_the_edges_of_the_config() {
    use loopness::config::edit;
    let doc = |text: &str| text.parse::<toml_edit::DocumentMut>().unwrap();
    let error = |result: anyhow::Result<()>| format!("{:#}", result.unwrap_err());

    // A name of a folder, an exec mode that is not valid, and an agent or a part that the config
    // does not have.
    assert_eq!(config::name_from("My Shop"), "my-shop");
    assert_eq!(config::name_from("__"), "project");
    assert_eq!(
        format!("{:#}", "nothing".parse::<Exec>().unwrap_err()),
        "the exec mode `nothing` is not 1 of host, docker-exec, compose-run"
    );
    let clis = loopness::catalog::clis_with(None).unwrap();
    let shop = config::parse(SHOP, &PathBuf::from("loopness.toml")).unwrap();
    assert_eq!(
        format!("{:#}", shop.runtime("nothing", &clis).unwrap_err()),
        "no agent `nothing`"
    );
    assert!(
        format!(
            "{:#}",
            shop.runtime("codereview.nothing", &clis).unwrap_err()
        )
        .starts_with("no part `nothing`. The parts: "),
    );

    // A change of `ste` keeps the comment of the person.
    let mut document = doc("[agents]\nste = true # mine\n");
    edit::set_agents(&mut document, "claude", "claude-opus-5-5", "high", false);
    assert!(
        document.to_string().contains("ste = false # mine"),
        "{document}"
    );
    // A language or a removal of a service that the config does not have, and the removal of the
    // last service.
    let mut document = doc(SHOP);
    assert!(!edit::set_language(&mut document, "nothing", Some("rust")));
    let mut empty = doc("[project]\nname = \"shop\"\n");
    assert!(!edit::remove_service(&mut empty, "api"));
    assert!(edit::remove_service(&mut document, "api"));
    assert!(edit::remove_service(&mut document, "web"));
    assert!(document.get("services").is_none(), "{document}");

    // A pack table in 1 line, a value in a table in 1 line, and the removal of a value of a pack
    // with no table.
    assert_eq!(
        error(edit::set_pack_on(
            &mut doc("packs = { linear = { on = false } }\n"),
            "linear",
            true
        )),
        "`packs` is not a table. Write it as `[packs.<pack>]` tables, then run the command again"
    );
    assert_eq!(
        error(edit::set_pack_on(
            &mut doc("[packs]\nlinear = { on = false }\n"),
            "linear",
            true
        )),
        "`packs.linear` is an inline table. Write it as a `[packs.linear]` table, then run the command again"
    );
    let mut sentry = doc("[packs.sentry]\nprojects = { api = { prod = \"a\" } }\n");
    assert_eq!(
        error(edit::set_pack_value(
            &mut sentry,
            "sentry",
            &["projects", "api", "prod"],
            Some("b".into())
        )),
        "`packs.sentry.projects` is not a table. Write it as a table, then run the command again"
    );
    let mut none = doc("[project]\nname = \"shop\"\n");
    edit::set_pack_value(&mut none, "linear", &["team"], None).unwrap();
    assert_eq!(none.to_string(), "[project]\nname = \"shop\"\n");
    // The removal of a value whose table on the path is not there.
    let mut sentry = doc("[packs.sentry]\norganization = \"shop\"\n");
    edit::set_pack_value(&mut sentry, "sentry", &["projects", "api", "prod"], None).unwrap();
    assert_eq!(
        sentry.to_string(),
        "[packs.sentry]\norganization = \"shop\"\n"
    );

    // A model of a service that the config does not have now: a person changed the file while the
    // board runs.
    let change = edit::AgentChange {
        cli: None,
        model: Some("claude-haiku-5-5"),
        effort: None,
    };
    let mut empty = doc("[project]\nname = \"shop\"\n");
    assert!(!edit::set_agent(&mut empty, "api", &change, "claude"));
    let mut shop = doc(SHOP);
    assert!(!edit::set_agent(&mut shop, "nothing", &change, "claude"));
    assert_eq!(shop.to_string(), SHOP);

    // A second change of a part: the tables of the parts are there.
    let root = TempDir::new().unwrap();
    let path = root.path().join(".loopness/loopness.toml");
    write(&path, &config_with(""));
    for effort in ["low", "high"] {
        let change = edit::AgentChange {
            cli: None,
            model: None,
            effort: Some(effort),
        };
        loopness::agentcli::model::run(root.path(), "codereview.tests", &change).unwrap();
    }
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(text.matches("[reviewers.parts.tests]").count(), 1, "{text}");
    assert!(text.contains("effort = \"high\""), "{text}");

    // A config that is not valid TOML: a person changed it while the board runs.
    write(&path, "not = [valid");
    let text = error(edit::open(root.path()).map(drop));
    assert!(text.contains("loopness.toml is not valid TOML"), "{text}");

    // The files that loopness cannot read, make or write.
    #[cfg(unix)]
    {
        use common::Mode;
        use loopness::config::{lock::Lock, registry::Registry};
        let root = TempDir::new().unwrap();
        let folder = root.path().join(".loopness");
        // A lock file that is a folder.
        std::fs::create_dir_all(folder.join("loopness.lock")).unwrap();
        let text = error(Lock::load(root.path()).map(drop));
        assert!(text.starts_with("cannot read "), "{text}");
        std::fs::remove_dir(folder.join("loopness.lock")).unwrap();
        // A lock file in a folder that loopness cannot write.
        let mode = Mode::set(&folder, 0o555, 0o755);
        let text = error(Lock::default().save(root.path()));
        assert!(text.starts_with("cannot write "), "{text}");
        drop(mode);
        // A file in the place of the folder `.loopness`.
        std::fs::remove_dir(&folder).unwrap();
        write(&folder, "a file\n");
        let text = error(edit::save(root.path(), &doc("")));
        assert!(text.starts_with("cannot make the folder "), "{text}");
        let text = error(Lock::default().save(root.path()));
        assert!(text.starts_with("cannot make the folder "), "{text}");
        // A registry that is a folder, a registry in a file, and a registry that is read-only.
        let registry = root.path().join("projects.toml");
        std::fs::create_dir_all(&registry).unwrap();
        let text = error(Registry::load(&registry).map(drop));
        assert!(text.starts_with("cannot read "), "{text}");
        let text = error(Registry::default().save(&folder.join("projects.toml")));
        assert!(text.starts_with("cannot make the folder "), "{text}");
        std::fs::remove_dir(&registry).unwrap();
        write(&registry, "");
        let mode = Mode::set(&registry, 0o444, 0o644);
        let text = error(Registry::default().save(&registry));
        assert!(text.starts_with("cannot write "), "{text}");
        drop(mode);
    }
}

/// A sandbox with the project `shop`, the services `api` and `web`, and the model cache of Codex.
#[cfg(unix)]
fn with_cache() -> common::Sandbox {
    let sandbox = common::Sandbox::complete();
    sandbox.project("shop", &["api", "web"]);
    write(
        &sandbox.path("home").join(common::MODEL_CACHE_FILE),
        common::MODEL_CACHE,
    );
    sandbox
}

#[cfg(unix)]
#[test]
fn sc425_a_model_of_the_account_is_valid() {
    let sandbox = with_cache();
    let path = sandbox.path("work/shop/.loopness/loopness.toml");
    let args = ["model", "api", "--cli", "codex", "--model", "gpt-a"];

    let output = sandbox.loopness("work/shop", &[&args[..], &["--effort", "high"]].concat());

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let saved = common::read(&path);
    let document: toml_edit::DocumentMut = saved.parse().unwrap();
    let api = &document["services"][0];
    for (key, want) in [("cli", "codex"), ("model", "gpt-a"), ("effort", "high")] {
        assert_eq!(api[key].as_str(), Some(want), "{saved}");
    }
    let output = sandbox.loopness("work/shop", &["model", "api", "--effort", "medium"]);
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("The efforts: low, high"), "{error}");
    assert_eq!(common::read(&path), saved);
    // A model of the cache and of the catalog is in the list 1 time, with the efforts of the cache.
    let home = TempDir::new().unwrap();
    let cache = common::MODEL_CACHE.replace("gpt-a", "gpt-6-luna");
    write(&home.path().join(common::MODEL_CACHE_FILE), &cache);
    let clis = loopness::catalog::clis_with(None).unwrap();
    let clis = clis.with_model_caches(Some(home.path()));
    let codex = clis.get("codex").unwrap();
    let models: Vec<&str> = codex.models.iter().map(|m| m.id.as_str()).collect();
    let binary = loopness::catalog::clis_with(None).unwrap();
    let only_catalog = binary.get("codex").unwrap().models.iter();
    let only_catalog = only_catalog
        .map(|m| m.id.as_str())
        .filter(|id| *id != "gpt-6-luna");
    let want: Vec<&str> = ["gpt-b", "gpt-6-luna", "gpt-c"]
        .into_iter()
        .chain(only_catalog)
        .collect();
    assert_eq!(models, want);
    assert_eq!(codex.efforts_of("gpt-6-luna"), ["low", "high"]);
}

#[cfg(unix)]
#[test]
fn sc426_a_hidden_model_and_a_catalog_model_stay_valid() {
    let sandbox = with_cache();
    let home = sandbox.path("home");
    // The hidden model of the cache of Codex 0.179.0 of 2026-12-21, and a model with `ultra`.
    let cache = common::MODEL_CACHE
        .replace("gpt-c", "gpt-5.6-terra")
        .replace(
            "{ \"effort\": \"max\" }",
            "{ \"effort\": \"max\" }, { \"effort\": \"ultra\" }",
        );
    write(&home.join(common::MODEL_CACHE_FILE), &cache);
    // A model that only the catalog has: a model of the test, with the model cache of the binary.
    let local = home.join(".config/loopness/clis.toml");
    write(
        &local,
        "[[clis]]\nkey = \"codex\"\nmodels = [{ id = \"gpt-mine\", efforts = [\"low\", \"medium\"] }]\n\
         [clis.model_cache]\nfile = \"~/.codex/models_cache.json\"\nmodels = \"models\"\nid = \"slug\"\n\
         efforts = \"supported_reasoning_levels\"\neffort = \"effort\"\nlisted = [\"visibility\", \"list\"]\n\
         order = \"priority\"\n",
    );
    // Each agent of this config is on Claude Code: the config of the popup below.
    let config = config::load(&sandbox.path("work/shop")).unwrap();
    let path = sandbox.path("work/shop/.loopness/loopness.toml");
    let mut text = common::read(&path);
    let agents = [("api", "gpt-5.6-terra"), ("web", "gpt-mine")];
    for (name, model) in agents {
        let line = format!("name = \"{name}\"\n");
        text = text.replace(
            &line,
            &format!("{line}cli = \"codex\"\nmodel = \"{model}\"\n"),
        );
    }
    write(&path, &text);

    let output = sandbox.loopness("work/shop", &["info"]);

    assert!(output.status.success(), "{output:?}");
    for (name, model) in agents {
        let output = sandbox.loopness("work/shop", &["model", name]);
        assert!(output.status.success(), "{output:?}");
        let shown = String::from_utf8_lossy(&output.stdout);
        assert!(shown.contains(&format!("{model} (")), "{shown}");
    }
    // The popup of an agent on Claude Code offers the listed models of the cache for Codex.
    let clis = loopness::catalog::clis_with(Some(&local)).unwrap();
    let clis = clis.with_model_caches(Some(&home));
    let result = PathBuf::from("result.json");
    let choice = loopness::ui::model::choice(&config, &clis, "architect", false, result).unwrap();
    let codex = choice
        .clis
        .into_iter()
        .find(|cli| cli.key == "codex")
        .unwrap();
    let models: Vec<&str> = codex.models.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(models, ["gpt-b", "gpt-a"]);
    assert_eq!(codex.models[0].efforts, ["low", "medium", "max", "ultra"]);
}

#[test]
fn sc633_the_keys_of_the_reviewers() {
    let path = PathBuf::from("loopness.toml");
    let reviewers = |keys: &str| {
        let text = config_with(&format!("[reviewers]\n{keys}"));
        config::parse(&text, &path).unwrap().reviewers
    };
    let error = error_of(&config_with("[reviewers]\nlimits = 3\n"));
    assert!(error.contains("unknown field `limits`"), "{error}");
    for value in ["3", "0", "-1", "\"many\"", "[1]", "{ a = 1 }"] {
        let keys = format!("limit = {value}\npart_limit = {value}\n");
        assert_eq!(reviewers(&keys).gate_limit, 2, "{keys}");
    }
    assert_eq!(reviewers("").gate_limit, 2);
    assert_eq!(reviewers("gate_limit = 0\n").gate_limit, 0);
    assert_eq!(reviewers("gate_limit = 5\n").gate_limit, 5);
    let error = error_of(&config_with("[reviewers]\ngate_limit = -1\n"));
    assert!(error.contains("gate_limit"), "{error}");
}

#[test]
fn sc594_the_minutes_of_an_idle_reviewer() {
    let path = PathBuf::from("loopness.toml");
    let minutes = |keys: &str| {
        let config = config::parse(&config_with(keys), &path).unwrap();
        config.reviewers.idle_minutes
    };
    assert_eq!(minutes(""), 30);
    assert_eq!(minutes("[reviewers]\nlimit = 2\n"), 30);
    assert_eq!(minutes("[reviewers]\nidle_minutes = 5\n"), 5);
    assert_eq!(minutes("[reviewers]\nidle_minutes = 0\n"), 0);
    let error = error_of(&config_with("[reviewers]\nidle_minutes = -1\n"));
    assert!(error.contains("idle_minutes"), "{error}");
}
