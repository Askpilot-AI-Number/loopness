//! The scenarios of `docs/scenarios/project.md`.
#![cfg(unix)]

mod common;

use common::{Sandbox, read, write};
use loopness::config::{self, Exec};

/// A project in `folder` with the integration flow, the GitHub owner `octo`, and `services`.
fn project(sandbox: &Sandbox, folder: &str, services: &str) {
    write(
        &sandbox.path(&format!("{folder}/.loopness/loopness.toml")),
        &format!(
            "schema = 1\n\n[project]\nname = \"shop\"\n\n[git]\nflow = \"integration\"\nrelease = \"main\"\n\
             integration = \"develop\"\n\n[vcs]\nhost = \"github\"\nowner = \"octo\"\n\n[agents]\ncli = \"claude\"\n\n{services}"
        ),
    );
}

const API_AND_WEB: &str = "[[services]]\nname = \"api\"\npath = \"api\"\nexec = \"host\"\n\n\
                           [[services]]\nname = \"web\"\npath = \"web\"\nexec = \"compose-run\"\ncontainer = \"web\"\n";

/// The output of `loopness ARGS` in `folder`, and its exit code.
fn run(sandbox: &Sandbox, folder: &str, args: &[&str]) -> (String, String, i32) {
    let output = sandbox.loopness(folder, args);
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
        output.status.code().unwrap(),
    )
}

#[test]
fn sc65_info() {
    let sandbox = Sandbox::complete();
    project(&sandbox, "work", API_AND_WEB);
    let root = sandbox.real("work");

    let (output, _, code) = run(&sandbox, "work", &["info"]);

    assert_eq!(code, 0);
    let expected = format!(
        "project: shop\nroot: {root}\ngit flow: integration (integration branch: develop, release branch: main)\nship: person\n\
         GitHub owner: octo\nAI agent CLI: claude\nCRAP limit: 10\nservice api: {root}/api (exec: host)\n\
         service web: {root}/web (exec: compose-run, container: web)\n",
        root = root.display()
    );
    assert_eq!(output, expected);
}

#[test]
fn sc66_where() {
    let sandbox = Sandbox::complete();
    project(
        &sandbox,
        "work",
        "[[services]]\nname = \"api\"\npath = \"services/api\"\nexec = \"host\"\n",
    );
    std::fs::create_dir_all(sandbox.path("work/services/api/src")).unwrap();
    let root = sandbox.real("work");

    for (agent, folder) in [
        ("architect", root.join(".loopness/the-architect")),
        ("codereview", root.join(".loopness/codereview")),
        ("api", root.join("services/api")),
    ] {
        let (output, _, code) = run(&sandbox, "work/services/api/src", &["where", agent]);
        assert_eq!((output, code), (format!("{}\n", folder.display()), 0));
    }
    let (_, error, code) = run(&sandbox, "work", &["where", "nobody"]);
    assert!(error.contains("architect, codereview, api"), "{error}");
    assert_eq!(code, 2);
}

#[test]
fn sc67_service_add() {
    let sandbox = Sandbox::complete();
    project(&sandbox, "work", "");
    write(&sandbox.path("work/worker/Dockerfile"), "FROM alpine\n");

    let (output, error, code) = run(&sandbox, "work", &["service", "add", "worker"]);
    assert_eq!(code, 0, "{error}");
    assert!(output.contains("loopness update"), "{output}");

    let config = config::load(&sandbox.path("work")).unwrap();
    let worker = config.service("worker").expect("the service worker");
    assert_eq!(worker.path_text(), "worker");
    assert_eq!(
        (worker.exec, worker.container.as_deref()),
        (Exec::DockerExec, Some("worker"))
    );
    let (_, error, code) = run(&sandbox, "work", &["service", "add", "worker"]);
    assert_eq!(code, 2);
    assert!(
        error.contains("2 services have the name `worker`"),
        "{error}"
    );

    std::fs::create_dir_all(sandbox.path("work/tasks")).unwrap();
    let args = [
        "service",
        "add",
        "tasks",
        "--name",
        "jobs",
        "--exec",
        "compose-run",
        "--container",
        "queue",
    ];
    let (_, error, code) = run(&sandbox, "work", &args);
    assert_eq!(code, 0, "{error}");
    let (_, error, code) = run(&sandbox, "work", &["service", "add", "."]);
    assert_eq!(code, 0, "{error}");
    let config = config::load(&sandbox.path("work")).unwrap();
    let jobs = config.service("jobs").expect("the service jobs");
    assert_eq!(jobs.path_text(), "tasks");
    assert_eq!(
        (jobs.exec, jobs.container.as_deref()),
        (Exec::ComposeRun, Some("queue"))
    );
    assert_eq!(
        config
            .service("shop")
            .expect("the service shop")
            .path_text(),
        "."
    );
}

#[test]
fn sc184_the_service_profile() {
    let sandbox = Sandbox::complete();
    project(&sandbox, "work", "");
    std::fs::create_dir_all(sandbox.path("work/api")).unwrap();
    std::fs::create_dir_all(sandbox.path("work/web")).unwrap();
    let path = sandbox.path("work/.loopness/loopness.toml");
    write(
        &path,
        &(read(&path)
            + "\n[[services]]\nname = \"api\" # the API of the shop\npath = \"api\"\nexec = \"host\"\n\n\
               [[services]]\nname = \"web\"\npath = \"web\"\nexec = \"host\"\n"),
    );

    let (_, error, code) = run(
        &sandbox,
        "work",
        &[
            "service",
            "set",
            "api",
            "--tests",
            "cargo test",
            "--lint",
            "cargo clippy",
        ],
    );

    assert_eq!(code, 0, "{error}");
    let text = read(&path);
    assert!(text.contains("# the API of the shop"), "{text}");
    let api = config::load(&sandbox.path("work")).unwrap();
    let checks = &api.service("api").unwrap().checks;
    assert_eq!(checks.tests.as_deref(), Some("cargo test"));
    assert_eq!(checks.lint.as_deref(), Some("cargo clippy"));
    let (_, error, code) = run(&sandbox, "work", &["service", "set", "api", "--lint", ""]);
    assert_eq!(code, 0, "{error}");
    let api = config::load(&sandbox.path("work")).unwrap();
    assert_eq!(api.service("api").unwrap().checks.lint, None);
    let (info, _, _) = run(&sandbox, "work", &["info"]);
    let at = info.find("service api:").expect("the line of api");
    assert!(
        info[at..].lines().nth(1) == Some("  tests: cargo test"),
        "{info}"
    );
    // A comment of the person in the table stays, also when the last command goes.
    let text = read(&path);
    assert!(!text.contains("D11"), "{text}");
    write(
        &path,
        &text.replace(
            "[services.checks]\n",
            "# Same as the CI.\n[services.checks]\n",
        ),
    );
    let (_, error, code) = run(&sandbox, "work", &["service", "set", "api", "--tests", ""]);
    assert_eq!(code, 0, "{error}");
    let text = read(&path);
    assert!(text.contains("# Same as the CI."), "{text}");
    let api = config::load(&sandbox.path("work")).unwrap();
    assert_eq!(api.service("api").unwrap().checks.set(), []);
    // An inline table is refused: loopness cannot keep its form.
    write(
        &path,
        &read(&path).replace(
            "name = \"web\"\n",
            "name = \"web\"\nchecks = { lint = \"old\" }\n",
        ),
    );
    let before = read(&path);
    let (_, error, code) = run(&sandbox, "work", &["service", "set", "web", "--tests", "x"]);
    assert_eq!(code, 2);
    assert!(error.contains("[services.checks]"), "{error}");
    assert_eq!(read(&path), before);
    let (_, error, code) = run(
        &sandbox,
        "work",
        &["service", "set", "nope", "--tests", "x"],
    );
    assert_eq!(code, 2);
    assert!(error.contains("api, web"), "{error}");
}

#[test]
fn sc186_the_language_of_a_service() {
    let sandbox = Sandbox::complete();
    sandbox.repository("work/api");
    write(&sandbox.path("work/api/src/main.rs"), "fn main() {}\n");
    sandbox.git("work/api", &["add", "-A"]);
    let short = "[project]\nname = \"shop\"\n";
    write(&sandbox.path("answers.toml"), short);
    let answers = sandbox.path("answers.toml");
    let answers = answers.to_str().unwrap();
    let init = || {
        let output = sandbox.loopness("work", &["init", "--answers", answers]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
    };
    let language = |name: &str| {
        config::load(&sandbox.path("work"))
            .unwrap()
            .service(name)
            .unwrap()
            .language
            .clone()
    };

    init();

    assert_eq!(language("api").as_deref(), Some("rust"));
    let (info, _, _) = run(&sandbox, "work", &["info"]);
    assert!(info.contains("  language: rust (Rust)"), "{info}");
    // A value of the person stays: init again, also with the services in the answers file.
    let path = sandbox.path("work/.loopness/loopness.toml");
    write(
        &path,
        &read(&path).replace("language = \"rust\"", "language = \"go\""),
    );
    init();
    assert_eq!(language("api").as_deref(), Some("go"));
    write(
        &sandbox.path("answers.toml"),
        &format!("{short}\n[[services]]\nname = \"api\"\npath = \"api\"\nexec = \"host\"\n"),
    );
    init();
    assert_eq!(language("api").as_deref(), Some("go"));
    write(&sandbox.path("answers.toml"), short);
    // service add finds the language of a new service.
    sandbox.repository("work/tools");
    write(&sandbox.path("work/tools/run.py"), "print(1)\n");
    sandbox.git("work/tools", &["add", "-A"]);
    let (_, error, code) = run(&sandbox, "work", &["service", "add", "tools"]);
    assert_eq!(code, 0, "{error}");
    assert_eq!(language("tools").as_deref(), Some("python"));
    // service set changes the language, and writes no checks table.
    let (_, error, code) = run(
        &sandbox,
        "work",
        &["service", "set", "api", "--language", "python"],
    );
    assert_eq!(code, 0, "{error}");
    assert_eq!(language("api").as_deref(), Some("python"));
    assert!(
        !read(&path).contains("[services.checks]"),
        "{}",
        read(&path)
    );
    // No language stays no language: init again does not find it again.
    let (_, error, code) = run(
        &sandbox,
        "work",
        &["service", "set", "api", "--language", ""],
    );
    assert_eq!(code, 0, "{error}");
    assert_eq!(language("api"), None);
    init();
    assert_eq!(language("api"), None);
    let (_, error, code) = run(
        &sandbox,
        "work",
        &["service", "set", "api", "--language", "nope"],
    );
    assert_eq!(code, 2);
    assert!(
        error.contains("no language `nope`") && error.contains("rust"),
        "{error}"
    );
    // An unknown language in the config is an error of each command.
    write(
        &path,
        &read(&path).replace("language = \"python\"", "language = \"Rust\""),
    );
    let (_, error, code) = run(&sandbox, "work", &["info"]);
    assert_eq!(code, 2);
    assert!(
        error.contains("`Rust`") && error.contains("rust"),
        "{error}"
    );
}

#[test]
fn sc68_service_list() {
    let sandbox = Sandbox::complete();
    project(&sandbox, "work", API_AND_WEB);

    let (output, _, code) = run(&sandbox, "work", &["service", "list"]);

    assert_eq!(code, 0);
    assert_eq!(
        output,
        "api  api  exec: host\nweb  web  exec: compose-run, container: web\n"
    );
}

#[test]
fn sc69_service_remove() {
    let sandbox = Sandbox::complete();
    project(&sandbox, "work", API_AND_WEB);
    std::fs::create_dir_all(sandbox.path("work/web")).unwrap();

    let (_, error, code) = run(&sandbox, "work", &["service", "remove", "web"]);
    assert_eq!(code, 0, "{error}");

    let config = config::load(&sandbox.path("work")).unwrap();
    let names: Vec<_> = config.services.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["api"]);
    assert!(sandbox.path("work/web").is_dir());
    let (_, error, code) = run(&sandbox, "work", &["service", "remove", "nobody"]);
    assert_eq!(code, 2);
    assert!(error.contains("The services: api"), "{error}");
    assert!(read(&sandbox.path("work/.loopness/loopness.toml")).contains("name = \"api\""));
}

#[test]
fn sc70_the_root_comes_from_the_current_folder() {
    let sandbox = Sandbox::complete();
    project(&sandbox, "work/a", API_AND_WEB);

    std::fs::rename(sandbox.path("work/a"), sandbox.path("work/b")).unwrap();
    let (output, _, code) = run(&sandbox, "work/b", &["where", "api"]);

    assert_eq!(
        (output, code),
        (
            format!("{}\n", sandbox.real("work/b").join("api").display()),
            0
        )
    );
}

#[test]
fn sc75_a_list_of_services_in_1_line() {
    let sandbox = Sandbox::complete();
    write(
        &sandbox.path("work/.loopness/loopness.toml"),
        "schema = 1\n# Our services.\nservices = [{ name = \"api\", path = \"api\", exec = \"host\" }]\n\n\
         [project]\nname = \"shop\"\n\n[git]\nflow = \"trunk\"\nrelease = \"main\"\n\n[agents]\ncli = \"claude\"\n",
    );
    std::fs::create_dir_all(sandbox.path("work/worker")).unwrap();
    let before = read(&sandbox.path("work/.loopness/loopness.toml"));

    let (_, error, code) = run(&sandbox, "work", &["service", "add", "worker"]);

    assert_eq!(code, 2);
    assert!(error.contains("`[[services]]` table"), "{error}");
    assert_eq!(read(&sandbox.path("work/.loopness/loopness.toml")), before);
}

#[test]
fn sc355_the_edges_of_the_service_commands() {
    let sandbox = Sandbox::complete();
    project(&sandbox, "work", "");
    std::fs::create_dir_all(sandbox.path("work/api")).unwrap();
    std::fs::create_dir_all(sandbox.path("outside")).unwrap();

    // A project with no service.
    let (output, _, code) = run(&sandbox, "work", &["service", "list"]);
    assert_eq!(
        (output.as_str(), code),
        ("No service. `loopness service add PATH` adds one.\n", 0)
    );
    // An absolute path in the project, and a path out of the project.
    let api = sandbox.real("work/api");
    let (_, error, code) = run(&sandbox, "work", &["service", "add", api.to_str().unwrap()]);
    assert_eq!(code, 0, "{error}");
    let config = config::load(&sandbox.path("work")).unwrap();
    assert_eq!(
        config.service("api").map(|s| s.path.as_path()),
        Some(std::path::Path::new("api"))
    );
    let (_, error, code) = run(&sandbox, "work", &["service", "add", "../outside"]);
    assert_ne!(code, 0);
    assert!(
        error.contains(&format!(
            "../outside is not a folder in the project {}",
            sandbox.real("work").display()
        )),
        "{error}"
    );
}

#[test]
fn sc438_the_key_ship_and_its_default() {
    let sandbox = Sandbox::complete();
    project(&sandbox, "work", API_AND_WEB);
    let path = sandbox.path("work/.loopness/loopness.toml");
    let config = read(&path);
    let with = |line: &str| {
        let text = config.replace("[git]\n", &format!("[git]\n{line}"));
        write(&path, &text);
        run(&sandbox, "work", &["info"])
    };

    for (line, way) in [
        ("", "person"),
        ("ship = \"person\"\n", "person"),
        ("ship = \"ask\"\n", "ask"),
        ("ship = \"auto\"\n", "auto"),
    ] {
        let (output, error, code) = with(line);
        assert_eq!(code, 0, "{error}");
        let lines: Vec<&str> = output.lines().collect();
        assert!(lines[2].starts_with("git flow: "), "{output}");
        assert_eq!(lines[3], format!("ship: {way}"));
    }

    let (_, error, code) = with("ship = \"yes\"\n");
    assert_eq!(code, 2);
    for value in ["person", "ask", "auto"] {
        assert!(error.contains(&format!("`{value}`")), "{error}");
    }
}

#[test]
fn sc455_init_and_update_keep_the_key_ship() {
    let sandbox = Sandbox::complete();
    project(&sandbox, "work", "");
    let path = sandbox.path("work/.loopness/loopness.toml");
    let line = "ship = \"ask\" # my way\n";
    write(
        &path,
        &read(&path).replace("[git]\n", &format!("[git]\n{line}")),
    );
    write(
        &sandbox.path("answers.toml"),
        "[git]\nflow = \"trunk\"\nrelease = \"main\"\n",
    );
    let answers = sandbox.path("answers.toml").display().to_string();

    let (output, error, code) = run(&sandbox, "work", &["init", "--answers", &answers]);

    assert_eq!(code, 0, "{error}");
    // The only lines that name `ship` are the files of the skill `shiploop`: no question.
    assert!(
        output
            .lines()
            .filter(|line| line.contains("ship"))
            .all(|line| line.contains("skills/shiploop/")),
        "{output}"
    );
    assert!(read(&path).contains(line), "{}", read(&path));
    assert!(read(&path).contains("flow = \"trunk\""));
    let (_, error, code) = run(&sandbox, "work", &["update"]);
    assert_eq!(code, 0, "{error}");
    assert!(read(&path).contains(line));
}
