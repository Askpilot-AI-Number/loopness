//! The scenarios of `docs/scenarios/exec.md`.
#![cfg(unix)]

mod common;

use common::{PROGRAM, Sandbox, write};
use loopness::process;
use std::process::Output;

/// The project `shop` with the services `api` (host), `worker` (docker-exec, container `jobs`)
/// and `web` (compose-run, compose service `app`).
fn project() -> Sandbox {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api", "worker", "web"]);
    write(
        &sandbox.path("work/shop/.loopness/loopness.toml"),
        "schema = 1\n\n[project]\nname = \"shop\"\n\n[git]\nflow = \"trunk\"\nrelease = \"main\"\n\n\
         [agents]\ncli = \"claude\"\n\n\
         [[services]]\nname = \"api\"\npath = \"api\"\nexec = \"host\"\n\n\
         [[services]]\nname = \"worker\"\npath = \"worker\"\nexec = \"docker-exec\"\ncontainer = \"jobs\"\n\n\
         [[services]]\nname = \"web\"\npath = \"web\"\nexec = \"compose-run\"\ncontainer = \"app\"\n",
    );
    // The fake docker writes its folder too, and ends with the exit code 5.
    sandbox.recorder("docker", "pwd >> \"$0.pwd\"\nexit 5");
    sandbox
}

/// Run loopness as the agent `agent` in the folder.
fn exec(sandbox: &Sandbox, folder: &str, agent: &str, args: &[&str]) -> Output {
    sandbox.loopness_as(folder, agent, args)
}

fn text(output: &Output) -> (i32, String, String) {
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[test]
fn sc141_a_command_on_the_computer() {
    let sandbox = project();

    let (code, out, error) = text(&exec(
        &sandbox,
        "work/shop/api",
        "api",
        &["exec", "sh", "-c", "pwd; exit 7"],
    ));

    assert_eq!(code, 7, "{error}");
    assert_eq!(
        out.trim(),
        sandbox.real("work/shop/api").display().to_string()
    );
    // --agent from a different folder of the project.
    let (code, out, _) = text(&exec(
        &sandbox,
        "work/shop",
        "architect",
        &["exec", "--agent", "api", "sh", "-c", "pwd"],
    ));
    assert_eq!(
        (code, out.trim()),
        (0, sandbox.real("work/shop/api").to_str().unwrap())
    );
}

#[test]
fn sc142_a_command_in_docker() {
    let sandbox = project();

    let (code, _, error) = text(&exec(
        &sandbox,
        "work/shop",
        "architect",
        &["exec", "--agent", "worker", "pytest", "-q"],
    ));
    assert_eq!(code, 5, "{error}");
    let (code, _, error) = text(&exec(
        &sandbox,
        "work/shop",
        "architect",
        &["exec", "--agent", "web", "npm", "test"],
    ));
    assert_eq!(code, 5, "{error}");

    assert_eq!(
        sandbox.calls("docker"),
        [
            "exec jobs pytest -q",
            "compose run --rm --no-deps -T --entrypoint  app npm test",
        ]
    );
    let folders = std::fs::read_to_string(sandbox.path("bin/docker.pwd")).unwrap();
    let folders: Vec<&str> = folders.lines().collect();
    assert_eq!(folders[1], sandbox.real("work/shop/web").to_str().unwrap());

    let (code, out, _) = text(&exec(
        &sandbox,
        "work/shop",
        "architect",
        &["exec", "--print", "--agent", "web", "npm", "test"],
    ));
    assert_eq!(code, 0);
    assert!(
        out.trim()
            .ends_with("&& docker compose run --rm --no-deps -T --entrypoint '' app npm test"),
        "{out}"
    );
    assert_eq!(sandbox.calls("docker").len(), 2, "--print runs nothing");
}

#[test]
fn sc143_no_service() {
    let sandbox = project();

    let (code, _, error) = text(&exec(
        &sandbox,
        "work/shop",
        "architect",
        &["exec", "make", "test"],
    ));
    assert_eq!(code, 2);
    assert!(error.contains("--agent"), "{error}");

    let (code, _, error) = text(&exec(
        &sandbox,
        "work/shop",
        "architect",
        &["exec", "--agent", "nothing", "make", "test"],
    ));
    assert_eq!(code, 2);
    assert!(error.contains("api, worker, web"), "{error}");

    // A program of Loopness with no agent name.
    let output = process::output(
        sandbox
            .command(env!("CARGO_BIN_EXE_loopness"))
            .env(PROGRAM.0, PROGRAM.1)
            .current_dir(sandbox.path("work/shop"))
            .args(["exec", "make", "test"]),
    )
    .expect("run loopness");
    let (code, _, error) = text(&output);
    assert_eq!(code, 2);
    assert!(error.contains("no service"), "{error}");
}

#[test]
fn sc360_a_program_that_cannot_start() {
    let sandbox = project();

    let (code, _, error) = text(&exec(
        &sandbox,
        "work/shop/api",
        "api",
        &["exec", "no-such-program"],
    ));

    assert_ne!(code, 0);
    assert!(
        error.contains(&format!(
            "cannot start `no-such-program` in {}",
            sandbox.real("work/shop/api").display()
        )),
        "{error}"
    );
}
