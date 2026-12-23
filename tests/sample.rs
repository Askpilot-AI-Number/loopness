//! The scenarios of `docs/scenarios/sample.md`.
#![cfg(unix)]

mod common;

use common::Sandbox;
use loopness::config::{self, Exec};
use loopness::process;
use std::process::Output;

/// Run `sample.sh` in the sandbox with the folder `work/s`, and with a relative `LOOPNESS`: a link
/// `tools/loopness` from the folder of the sandbox.
fn sample(sandbox: &Sandbox) -> Output {
    let link = sandbox.path("tools/loopness");
    if !link.exists() {
        std::fs::create_dir_all(sandbox.path("tools")).unwrap();
        std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_loopness"), &link).unwrap();
    }
    process::output(
        sandbox
            .command(sandbox.path("bin/sh"))
            .current_dir(sandbox.path(""))
            .arg(format!("{}/scripts/sample.sh", env!("CARGO_MANIFEST_DIR")))
            .arg("work/s")
            .env("LOOPNESS", "tools/loopness"),
    )
    .expect("run sample.sh")
}

fn git(sandbox: &Sandbox, folder: &str, args: &[&str]) -> String {
    let output = process::output(
        sandbox
            .command(sandbox.path("bin/git"))
            .current_dir(sandbox.path(folder))
            .args(args),
    )
    .expect("run git");
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn sc273_the_sample_project() {
    let sandbox = Sandbox::complete();
    for program in ["cp", "mkdir", "dirname", "basename"] {
        sandbox.link(program);
    }
    // With no git user, the script stops before it makes a folder.
    let gitconfig = std::fs::read_to_string(sandbox.path("gitconfig")).unwrap();
    sandbox.git_config("[user]\n\tuseConfigOnly = true\n");
    let output = sample(&sandbox);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("git has no user"),
        "{output:?}"
    );
    assert!(!sandbox.path("work/s").exists());
    sandbox.git_config(&gitconfig);

    let output = sample(&sandbox);

    assert!(output.status.success(), "{output:?}");
    let config = config::load(&sandbox.path("work/s/sample")).expect("a valid config");
    let service = |name: &str| config.service(name).expect("the service");
    let billing = service("billing");
    assert_eq!(
        (
            billing.exec,
            billing.language.as_deref(),
            billing.cli.as_deref()
        ),
        (Exec::Host, Some("rust"), Some("grok"))
    );
    assert_eq!(billing.checks.tests.as_deref(), Some("cargo test"));
    let web = service("web");
    assert_eq!(
        (
            web.exec,
            web.container.as_deref(),
            web.language.as_deref(),
            web.cli.as_deref()
        ),
        (
            Exec::ComposeRun,
            Some("web"),
            Some("typescript"),
            Some("vibe")
        )
    );
    assert_eq!(
        web.checks.coverage_report.as_deref(),
        Some("coverage/lcov.info")
    );
    let api = service("api");
    assert_eq!(
        (
            api.exec,
            api.container.as_deref(),
            api.language.as_deref(),
            api.cli.as_deref()
        ),
        (
            Exec::DockerExec,
            Some("sample-api"),
            Some("python"),
            Some("antigravity")
        )
    );
    assert_eq!(api.checks.coverage_report.as_deref(), Some("coverage.xml"));
    let clis = loopness::catalog::clis_with(None).unwrap();
    assert_eq!(config.runtime("codereview", &clis).unwrap().cli, "codex");
    assert_eq!(config.runtime("architect", &clis).unwrap().cli, "claude");
    for name in ["billing", "web", "api"] {
        let heads = git(
            &sandbox,
            &format!("work/s/origins/{name}.git"),
            &["for-each-ref", "--format=%(refname:short)", "refs/heads"],
        );
        assert_eq!(heads, "develop\nmain\n", "{name}");
        let head = git(
            &sandbox,
            &format!("work/s/origins/{name}.git"),
            &["symbolic-ref", "HEAD"],
        );
        assert_eq!(head, "refs/heads/main\n", "{name}");
        let status = git(
            &sandbox,
            &format!("work/s/sample/{name}"),
            &["status", "--porcelain"],
        );
        assert_eq!(status, "", "{name}");
    }
    let info = sandbox.loopness("work/s/sample", &["info"]);
    let info = String::from_utf8_lossy(&info.stdout);
    for line in [
        "(exec: host)",
        "(exec: compose-run, container: web)",
        "(exec: docker-exec, container: sample-api)",
    ] {
        assert!(info.contains(line), "{info}");
    }
    assert_eq!(sample(&sandbox).status.code(), Some(2));
}
