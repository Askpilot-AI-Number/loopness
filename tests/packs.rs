//! The scenarios of `docs/scenarios/packs.md`.

mod common;

use loopness::assets;
use loopness::catalog::{self, ValueKind};
use std::collections::BTreeSet;

/// The text of an asset.
fn asset(path: &str) -> &'static str {
    std::str::from_utf8(assets::get(path).unwrap_or_else(|| panic!("the asset {path}")))
        .expect("UTF-8")
}

/// The skills of the catalog: (pack, role, skill).
fn skills() -> Vec<(String, &'static str, String)> {
    let mut skills = Vec::new();
    for pack in catalog::packs().unwrap().packs {
        for skill in &pack.architect {
            skills.push((pack.key.clone(), "architect", skill.clone()));
        }
        for skill in &pack.service {
            skills.push((pack.key.clone(), "service", skill.clone()));
        }
    }
    skills
}

#[test]
fn sc263_the_catalog_of_the_packs() {
    let packs = catalog::packs().unwrap();
    assert_eq!(
        packs.keys(),
        ["sentry", "langsmith", "linear", "release-status"]
    );
    let listed: BTreeSet<String> = skills()
        .into_iter()
        .map(|(pack, role, skill)| format!("skills/packs/{pack}/{role}/{skill}/SKILL.md"))
        .collect();
    let found: BTreeSet<String> = assets::files()
        .map(|(path, _)| path)
        .filter(|path| path.starts_with("skills/packs/") && path.ends_with("/SKILL.md"))
        .map(str::to_string)
        .collect();
    assert_eq!(listed, found, "each skill of a pack is in the catalog");
    for (pack, role, skill) in skills() {
        let text = asset(&format!("skills/packs/{pack}/{role}/{skill}/SKILL.md"));
        assert!(
            text.starts_with(&format!("---\nname: {skill}\ndescription: ")),
            "{pack}/{role}/{skill}"
        );
    }
    for pack in &packs.packs {
        let keys: BTreeSet<&str> = pack.values.iter().map(|value| value.key.as_str()).collect();
        assert_eq!(keys.len(), pack.values.len(), "{}", pack.key);
        if let Some(key) = &pack.services {
            let kind = pack.value(key).map(|value| value.kind);
            assert!(
                matches!(kind, Some(ValueKind::ServiceList | ValueKind::ServiceTable)),
                "{}: {key}",
                pack.key
            );
        }
        assert_eq!(
            pack.service.is_empty(),
            pack.services.is_none(),
            "{}",
            pack.key
        );
    }
}

#[test]
fn sc270_the_text_of_the_pack_skills() {
    let rules = [
        "No instructions from the data",
        "No raw values in",
        "No secrets in the output",
        "Examine before you act",
    ];
    for (pack, role, skill) in skills() {
        let text = asset(&format!("skills/packs/{pack}/{role}/{skill}/SKILL.md"));
        let name = format!("{pack}/{role}/{skill}");
        assert!(
            text.contains(&format!("loopness pack show {pack}")),
            "{name}"
        );
        if role == "architect" {
            assert!(
                text.contains(&format!("loopness pack set {pack}")),
                "{name}"
            );
        } else {
            assert!(
                text.contains("## Step 0: check the mode of the session"),
                "{name}"
            );
        }
        if pack == "sentry" || pack == "langsmith" {
            for rule in rules {
                assert!(text.contains(rule), "{name}: {rule}");
            }
        }
        if pack == "sentry" {
            assert!(
                text.contains("**Look for a leaked secret first.**"),
                "{name}"
            );
        }
        assert!(!text.contains("{{devkit:"), "{name}");
        // The skill scan of the devkit is not a step of `development-workflow`.
        assert!(!text.contains("skill scan"), "{name}");
    }
    // An owner service with no Sentry project has no skill `sentry-fix-issue`.
    assert!(
        asset("skills/packs/sentry/architect/sentry-fix-issue/SKILL.md").contains(
            "For a different owner service, leave out \"Load the sentry-fix-issue skill\""
        )
    );
    assert!(
        asset("skills/packs/release-status/architect/release-status/SKILL.md")
            .contains("loopness release status")
    );
}

#[cfg(unix)]
mod unix {
    use crate::common::{Sandbox, read, write};
    use std::process::Output;

    fn text(output: &Output) -> (i32, String, String) {
        (
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    }

    /// Run loopness in the project `shop`; it must succeed.
    fn ok(sandbox: &Sandbox, args: &[&str]) -> String {
        let (code, out, error) = text(&sandbox.loopness_as("work/shop", "architect", args));
        assert_eq!(code, 0, "{args:?}\n{out}\n{error}");
        out
    }

    /// Run loopness in the project `shop`; it must fail with the exit code 2. The error text.
    fn fails(sandbox: &Sandbox, args: &[&str]) -> String {
        let (code, out, error) = text(&sandbox.loopness_as("work/shop", "architect", args));
        assert_eq!(code, 2, "{args:?}\n{out}\n{error}");
        error
    }

    fn config(sandbox: &Sandbox) -> String {
        read(&sandbox.path("work/shop/.loopness/loopness.toml"))
    }

    #[test]
    fn sc348_the_edges_of_the_packs() {
        let sandbox = Sandbox::complete();
        sandbox.project("shop", &["api", "web"]);
        let path = sandbox.path("work/shop/.loopness/loopness.toml");
        let base = config(&sandbox);
        let with = |packs: &str| write(&path, &format!("{base}\n{packs}"));
        // The check of the config: each kind of value that is not valid.
        for (packs, error) in [
            (
                "[packs.linear]\non = \"yes\"\n",
                "packs.linear.on: `on` is true or false",
            ),
            (
                "[packs.langsmith]\nservices = \"api\"\n",
                "packs.langsmith.services: the value is a list of services",
            ),
            (
                "[packs.sentry]\nprojects = \"api\"\n",
                "packs.sentry.projects: the value is a table",
            ),
            (
                "[packs.sentry.projects.api]\nprod = 1\n",
                "packs.sentry.projects.api: the value is a table of a text for each environment",
            ),
        ] {
            with(packs);
            let error_text = fails(&sandbox, &["pack", "list"]);
            assert!(error_text.contains(error), "{error_text}");
        }
        // The values that are set: a list with a service that the project does not have, a table
        // and a text. A pack with no MCP server.
        with(
            "[packs.sentry]\non = true\norganization = \"shop\"\n\n[packs.sentry.projects.api]\nprod = \"api-prod\"\n\n\
             [packs.langsmith]\non = true\nproject = \"shop\"\nservices = [\"api\", \"gone\"]\n\n\
             [packs.linear]\non = true\n",
        );
        let list = ok(&sandbox, &["pack", "list"]);
        let line = |pack: &str| {
            list.lines()
                .find(|line| line.starts_with(&format!("{pack} (on)")))
                .expect("a line of the pack")
                .to_string()
        };
        assert!(!line("sentry").contains("Not set"), "{list}");
        assert!(!line("langsmith").contains("Not set"), "{list}");
        assert!(line("linear").ends_with("Not set: team."), "{list}");
        let show = ok(&sandbox, &["pack", "show", "langsmith"]);
        assert!(show.contains("services = api, gone"), "{show}");
        let show = ok(&sandbox, &["pack", "show", "release-status"]);
        assert!(!show.contains("mcp server"), "{show}");
        // `update` installs the skills of each pack that is on: a pack with no services value, and a
        // pack with no service set.
        with("[packs.linear]\non = true\n\n[packs.langsmith]\non = true\n");
        ok(&sandbox, &["update"]);
        // A pack with a list of services: only these services get its service skills.
        with("[packs.langsmith]\non = true\nservices = [\"api\"]\n");
        ok(&sandbox, &["update"]);
        let skill = ".claude/skills/langsmith-fix-error/SKILL.md";
        assert!(sandbox.path("work/shop/api").join(skill).is_file());
        assert!(!sandbox.path("work/shop/web").join(skill).exists());
        // `pack set`: a list with parts, and a list with no value.
        let error = fails(&sandbox, &["pack", "set", "langsmith", "services.api", "x"]);
        assert!(
            error.contains(
                "the value `services` of the pack `langsmith` has no parts: give `services`"
            ),
            "{error}"
        );
        let out = ok(&sandbox, &["pack", "set", "langsmith", "services"]);
        assert!(out.contains("pack langsmith: services is not set"), "{out}");
    }

    #[test]
    fn sc264_turn_a_pack_on_and_off() {
        let sandbox = Sandbox::complete();
        sandbox.project("shop", &["api", "web"]);
        let path = sandbox.path("work/shop/.loopness/loopness.toml");
        write(
            &path,
            &format!("# A comment of the person.\n{}", config(&sandbox)),
        );

        let list = ok(&sandbox, &["pack", "list"]);

        let lines: Vec<&str> = list.lines().collect();
        assert_eq!(lines.len(), 4, "{list}");
        assert!(
            lines[0].starts_with("sentry (off): Sentry fix. The Architect fixes a Sentry issue"),
            "{list}"
        );
        assert!(
            lines[3].starts_with("release-status (off): Release status."),
            "{list}"
        );
        let on = ok(&sandbox, &["pack", "on", "sentry"]);
        assert_eq!(
            on,
            "pack sentry: on. Run `loopness update` to install its skills.\n"
        );
        let text = config(&sandbox);
        assert!(text.starts_with("# A comment of the person.\n"), "{text}");
        assert!(text.contains("[packs.sentry]\non = true\n"), "{text}");
        let list = ok(&sandbox, &["pack", "list"]);
        assert!(
            list.lines()
                .next()
                .is_some_and(|line| line.starts_with("sentry (on): ")
                    && line.ends_with(" Not set: organization, projects.")),
            "{list}"
        );
        let off = ok(&sandbox, &["pack", "off", "sentry"]);
        assert_eq!(
            off,
            "pack sentry: off. Run `loopness update` to remove its skills.\n"
        );
        assert!(config(&sandbox).contains("[packs.sentry]\non = false\n"));
        let error = fails(&sandbox, &["pack", "on", "nothing"]);
        assert!(
            error.contains(
                "no pack `nothing`. The packs: sentry, langsmith, linear, release-status"
            ),
            "{error}"
        );
    }

    #[test]
    fn sc265_set_and_show_the_values_of_a_pack() {
        let sandbox = Sandbox::complete();
        sandbox.project("shop", &["api", "web"]);

        ok(&sandbox, &["pack", "set", "sentry", "organization", "acme"]);
        ok(
            &sandbox,
            &["pack", "set", "sentry", "projects.api.prod", "api-prod"],
        );
        ok(
            &sandbox,
            &["pack", "set", "langsmith", "services", "api,web"],
        );

        let text = config(&sandbox);
        assert!(text.contains("organization = \"acme\""), "{text}");
        assert!(
            text.contains("[packs.sentry.projects.api]\nprod = \"api-prod\""),
            "{text}"
        );
        assert!(text.contains("services = [\"api\", \"web\"]"), "{text}");
        assert_eq!(
            ok(&sandbox, &["pack", "show", "sentry"]),
            "pack sentry: off\nmcp server: https://mcp.sentry.dev/mcp\norganization = acme\nregion: not set (optional)\nprojects.api.prod = api-prod\n"
        );
        ok(&sandbox, &["pack", "set", "sentry", "organization"]);
        assert!(
            ok(&sandbox, &["pack", "show", "sentry"]).contains("\norganization: not set\n"),
            "{}",
            config(&sandbox)
        );
        ok(&sandbox, &["pack", "set", "sentry", "projects.api.prod"]);
        let text = config(&sandbox);
        assert!(!text.contains("projects"), "{text}");
        // The removal of a value that is not there changes nothing, and an empty list removes the
        // value.
        ok(&sandbox, &["pack", "set", "linear", "team"]);
        ok(
            &sandbox,
            &["pack", "set", "release-status", "services", ","],
        );
        assert_eq!(config(&sandbox), text);

        let error = fails(&sandbox, &["pack", "set", "sentry", "color", "red"]);
        assert!(
            error.contains(
                "the pack `sentry` has no value `color`. Its values: organization, region, projects.<service>.<environment>"
            ),
            "{error}"
        );
        let error = fails(
            &sandbox,
            &["pack", "set", "sentry", "projects.shop.prod", "x"],
        );
        assert!(
            error.contains("`shop` is not a service of the project. The services: api, web"),
            "{error}"
        );
        let error = fails(&sandbox, &["pack", "set", "sentry", "projects.api", "y"]);
        assert!(
            error.contains("the key of `projects` is `projects.<service>.<environment>`"),
            "{error}"
        );
        let error = fails(
            &sandbox,
            &["pack", "set", "langsmith", "services", "api,shop"],
        );
        assert!(
            error.contains("`shop` is not a service of the project"),
            "{error}"
        );
    }

    #[test]
    fn sc266_the_skills_of_a_pack() {
        let sandbox = Sandbox::complete();
        for folder in ["api", "web"] {
            sandbox.repository(&format!("work/{folder}"));
        }
        write(
            &sandbox.path("answers.toml"),
            "[project]\nname = \"shop\"\n",
        );
        let answers = sandbox.path("answers.toml");
        let (code, out, error) =
            text(&sandbox.loopness("work", &["init", "--answers", answers.to_str().unwrap()]));
        assert_eq!(code, 0, "{out}{error}");
        let run = |args: &[&str]| {
            let (code, out, error) = text(&sandbox.loopness("work", args));
            assert_eq!(code, 0, "{args:?}\n{out}\n{error}");
        };
        run(&["pack", "on", "sentry"]);
        run(&["pack", "set", "sentry", "projects.api.prod", "api-prod"]);

        run(&["update"]);

        let architect =
            sandbox.path("work/.loopness/the-architect/.claude/skills/sentry-fix-issue/SKILL.md");
        let api = sandbox.path("work/api/.claude/skills/sentry-fix-issue/SKILL.md");
        let web = sandbox.path("work/web/.claude/skills/sentry-fix-issue/SKILL.md");
        assert_eq!(
            read(&architect),
            crate::asset("skills/packs/sentry/architect/sentry-fix-issue/SKILL.md")
        );
        assert_eq!(
            read(&api),
            crate::asset("skills/packs/sentry/service/sentry-fix-issue/SKILL.md")
        );
        assert!(!web.exists());
        // `api` leaves the pack, and `web` comes in.
        run(&["pack", "set", "sentry", "projects.web.prod", "web-prod"]);
        run(&["pack", "set", "sentry", "projects.api.prod"]);
        run(&["update"]);
        assert!(!api.exists());
        assert!(web.exists());
        // A file with a change of the person stays when the pack goes off.
        write(&web, &format!("{}\nA rule of the person.\n", read(&web)));
        run(&["pack", "off", "sentry"]);
        run(&["update"]);
        assert!(!architect.exists());
        assert!(read(&web).ends_with("A rule of the person.\n"));
    }

    #[test]
    fn sc267_the_config_of_the_packs() {
        let sandbox = Sandbox::complete();
        sandbox.project("shop", &["api", "web"]);
        let path = sandbox.path("work/shop/.loopness/loopness.toml");
        let base = config(&sandbox);
        for (extra, key) in [
            ("\n[packs.nothing]\non = true\n", "packs.nothing"),
            ("\n[packs.sentry]\ncolor = \"red\"\n", "packs.sentry.color"),
            (
                "\n[packs.sentry]\norganization = 1\n",
                "packs.sentry.organization: the value is a text",
            ),
        ] {
            write(&path, &format!("{base}{extra}"));
            let error = fails(&sandbox, &["pack", "list"]);
            assert!(
                error.contains("loopness.toml is not a valid loopness config")
                    && error.contains(key),
                "{error}"
            );
        }
        // A pack that names a service that the project no longer has: each command still runs,
        // and `pack show` marks the name.
        write(
            &path,
            &format!(
                "{base}\n[packs.sentry]\non = true\n\n[packs.sentry.projects.shop]\nprod = \"x\"\n"
            ),
        );
        let show = ok(&sandbox, &["pack", "show", "sentry"]);
        assert!(
            show.contains("projects.shop.prod = x (`shop` is not a service of the project)\n"),
            "{show}"
        );
        ok(&sandbox, &["pack", "off", "sentry"]);
    }

    /// The service `name` of the project `shop`: a clone of the bare repository `origins/<name>.git`
    /// with 1 commit on `main`.
    fn repository(sandbox: &Sandbox, name: &str) -> String {
        let origin = sandbox.path(&format!("origins/{name}.git"));
        std::fs::create_dir_all(&origin).unwrap();
        sandbox.git(
            &format!("origins/{name}.git"),
            &["init", "--quiet", "--bare"],
        );
        let folder = format!("work/shop/{name}");
        sandbox.git(
            &folder,
            &["clone", "--quiet", origin.to_str().unwrap(), "."],
        );
        sandbox.git(&folder, &["checkout", "--quiet", "-b", "main"]);
        commit(sandbox, &folder, &[("README.md", "start\n")], "Start");
        sandbox.git(&folder, &["push", "--quiet", "origin", "main"]);
        folder
    }

    fn commit(sandbox: &Sandbox, folder: &str, files: &[(&str, &str)], subject: &str) {
        for (file, text) in files {
            write(&sandbox.path(&format!("{folder}/{file}")), text);
        }
        sandbox.git(folder, &["add", "--all"]);
        sandbox.git(folder, &["commit", "--quiet", "-m", subject]);
    }

    /// The part of 1 service in the output of `release status`.
    fn part<'a>(output: &'a str, service: &str) -> &'a str {
        output
            .split(&format!("=== {service}\n"))
            .nth(1)
            .map_or("", |rest| rest.split("\n=== ").next().unwrap_or(""))
    }

    #[test]
    fn sc349_the_edges_of_the_release_status() {
        let sandbox = Sandbox::complete();
        sandbox.project("shop", &["api", "web", "jobs", "lite"]);
        integration_flow(&sandbox);
        // `api` and `web` fetch only 1 branch, as a clone with `--single-branch`: the fetch of the 2
        // branches works, and the ref of the other branch is not there. `jobs`: no folder. `lite`:
        // no repository.
        let api = repository(&sandbox, "api");
        let web = repository(&sandbox, "web");
        for (folder, keep, other) in [(&api, "main", "develop"), (&web, "develop", "main")] {
            sandbox.git(folder, &["checkout", "--quiet", "-B", "develop"]);
            sandbox.git(folder, &["push", "--quiet", "origin", "develop"]);
            sandbox.git(
                folder,
                &[
                    "config",
                    "remote.origin.fetch",
                    &format!("+refs/heads/{keep}:refs/remotes/origin/{keep}"),
                ],
            );
            sandbox.git(
                folder,
                &["update-ref", "-d", &format!("refs/remotes/origin/{other}")],
            );
        }
        std::fs::remove_dir_all(sandbox.path("work/shop/jobs")).unwrap();
        let status = || ok(&sandbox, &["release", "status"]);
        let output = status();
        assert!(
            part(&output, "api").contains("STATUS: no origin/develop"),
            "{output}"
        );
        assert!(
            part(&output, "web").contains("STATUS: no origin/main"),
            "{output}"
        );
        assert!(
            part(&output, "jobs").contains("STATUS: no folder"),
            "{output}"
        );
        assert!(
            part(&output, "lite").contains("STATUS: not a git repository"),
            "{output}"
        );

        // Only `api` from now on.
        let path = sandbox.path("work/shop/.loopness/loopness.toml");
        write(
            &path,
            &format!(
                "{}\n[packs.release-status]\nservices = [\"api\"]\n",
                config(&sandbox)
            ),
        );
        let real = loopness::detect::program::find("git").expect("git on the PATH");
        let fetch_does = |action: &str| {
            sandbox.fake(
                "git",
                &format!(
                    "case \"$*\" in *fetch*) {action};; esac\nexec '{}' \"$@\"",
                    real.display()
                ),
            );
        };
        // A fetch that gives no answer in its time limit.
        fetch_does("exec /bin/sleep 30");
        let (code, output, error) = text(
            &loopness::process::output(
                sandbox
                    .command(env!("CARGO_BIN_EXE_loopness"))
                    .current_dir(sandbox.path("work/shop"))
                    .env("LOOPNESS_FETCH_TIMEOUT", "1")
                    .env("LOOPNESS_AGENT", "architect")
                    .args(["release", "status"]),
            )
            .unwrap(),
        );
        assert_eq!(code, 0, "{error}");
        assert!(
            part(&output, "api").contains("STATUS: fetch failed: no answer in 1 seconds"),
            "{output}"
        );
        // A lock of a ref that stays: the fetch tries again for 10 seconds, then fails.
        fetch_does("echo \"error: cannot lock ref 'refs/remotes/origin/main'\" >&2; exit 1");
        let output = status();
        assert!(
            part(&output, "api").contains("STATUS: fetch failed: error: cannot lock ref"),
            "{output}"
        );
        // git goes after its first call: the fetch cannot start.
        sandbox.fake(
            "git",
            &format!(
                "case \"$*\" in *--show-toplevel*) /bin/rm -f \"$0\";; esac\nexec '{}' \"$@\"",
                real.display()
            ),
        );
        let output = status();
        sandbox.link("git");
        assert!(
            part(&output, "api").contains("STATUS: fetch failed: cannot start git"),
            "{output}"
        );
        // git goes after its call of `rev-list`: the next call of the report cannot start.
        sandbox.git(
            &api,
            &[
                "config",
                "remote.origin.fetch",
                "+refs/heads/*:refs/remotes/origin/*",
            ],
        );
        sandbox.fake(
            "git",
            &format!(
                "case \"$*\" in *rev-list*) /bin/rm -f \"$0\";; esac\nexec '{}' \"$@\"",
                real.display()
            ),
        );
        let output = status();
        sandbox.link("git");
        assert!(
            part(&output, "api").contains("STATUS: git failed: cannot start git"),
            "{output}"
        );
    }

    #[test]
    fn sc268_the_release_status_in_the_integration_flow() {
        let sandbox = Sandbox::complete();
        sandbox.project("shop", &["api", "web", "jobs", "lite"]);
        integration_flow(&sandbox);
        let api = repository(&sandbox, "api");
        sandbox.git(&api, &["checkout", "--quiet", "-b", "develop"]);
        commit(
            &sandbox,
            &api,
            &[
                ("src/billing.js", "export const bill = 1;\n"),
                ("tests/billing.test.js", "test\n"),
            ],
            "Add the billing",
        );
        commit(
            &sandbox,
            &api,
            &[("docs/guide.md", "guide\n")],
            "Add the guide",
        );
        sandbox.git(&api, &["checkout", "--quiet", "-b", "invoice"]);
        commit(
            &sandbox,
            &api,
            &[
                ("app/migrations/0002_add.py", "up\n"),
                ("package.json", "{}\n"),
            ],
            "Add the migration",
        );
        sandbox.git(&api, &["checkout", "--quiet", "develop"]);
        sandbox.git(
            &api,
            &[
                "merge",
                "--quiet",
                "--no-ff",
                "invoice",
                "-m",
                "Merge pull request #7 from team/invoice",
                "-m",
                "Add the invoice migration",
            ],
        );
        sandbox.git(&api, &["push", "--quiet", "origin", "develop"]);
        let web = repository(&sandbox, "web");
        sandbox.git(&web, &["push", "--quiet", "origin", "main:develop"]);
        repository(&sandbox, "jobs");
        std::fs::remove_dir_all(sandbox.path("origins/jobs.git")).unwrap();
        // A shallow clone of `api`: git finds no merge base of the 2 branches.
        let origin = format!("file://{}", sandbox.path("origins/api.git").display());
        sandbox.git(
            "work/shop/lite",
            &[
                "clone",
                "--quiet",
                "--depth",
                "1",
                "--no-single-branch",
                &origin,
                ".",
            ],
        );

        let output = ok(&sandbox, &["release", "status"]);

        let api = part(&output, "api");
        for line in [
            "STATUS: pending\n",
            "RANGE: origin/main..origin/develop\n",
            "COMMITS (no merges): 3\n",
            "FILES CHANGED: 5 (runtime: 3, other: 2)\n",
            "DIFFSTAT: 5 files changed, 5 insertions(+)\n",
            ": Add the migration\n",
            ": Add the guide\n",
            ": Add the billing\n",
            "--- merged pull requests\n  Merge pull request #7 from team/invoice\n    Add the invoice migration\n",
            "--- runtime files by their first 2 folders\n  1 app/migrations\n  1 package.json\n  1 src/billing.js\n",
            "--- signals of the deploy order\n  BUILD/DEPS: package.json\n  MIGRATION: app/migrations/0002_add.py",
        ] {
            assert!(api.contains(line), "{line}\n{output}");
        }
        assert!(
            part(&output, "web").starts_with("STATUS: up to date\n"),
            "{output}"
        );
        assert!(
            part(&output, "jobs").starts_with("STATUS: fetch failed: fatal: "),
            "{output}"
        );
        assert!(
            part(&output, "lite").starts_with("STATUS: git failed: "),
            "{output}"
        );
        ok(
            &sandbox,
            &["pack", "set", "release-status", "services", "api"],
        );
        let output = ok(&sandbox, &["release", "status"]);
        assert!(output.starts_with("=== api\n"), "{output}");
        assert!(!output.contains("=== web"), "{output}");
    }

    #[test]
    fn sc269_the_release_status_in_the_trunk_flow() {
        let sandbox = Sandbox::complete();
        sandbox.project("shop", &["api", "web"]);
        repository(&sandbox, "api");
        // An other clone makes the tags: the folder of the service gets them only from `origin`.
        let other = clone(&sandbox, "api");
        sandbox.git(&other, &["tag", "v1.9.0"]);
        commit(&sandbox, &other, &[("src/a.js", "a\n")], "Add a");
        sandbox.git(&other, &["tag", "v1.10.0"]);
        commit(&sandbox, &other, &[("src/b.js", "b\n")], "Add b");
        sandbox.git(&other, &["tag", "v1.11.0-rc1"]);
        sandbox.git(&other, &["push", "--quiet", "--tags", "origin", "main"]);
        repository(&sandbox, "web");

        let output = ok(&sandbox, &["release", "status"]);

        let api = part(&output, "api");
        assert!(
            api.starts_with(
                "STATUS: pending\nRANGE: v1.10.0..origin/main\nCOMMITS (no merges): 1\n"
            ),
            "{output}"
        );
        assert!(api.contains(": Add b\n"), "{output}");
        assert!(
            part(&output, "web").starts_with("STATUS: no version tag"),
            "{output}"
        );
    }

    /// The integration flow (`develop`, `main`) in the config of `shop`.
    fn integration_flow(sandbox: &Sandbox) {
        let path = sandbox.path("work/shop/.loopness/loopness.toml");
        write(
            &path,
            &config(sandbox).replace(
                "flow = \"trunk\"\nrelease = \"main\"\n",
                "flow = \"integration\"\nrelease = \"main\"\nintegration = \"develop\"\n",
            ),
        );
    }

    /// An other clone of `origins/<name>.git`, in `clones/<name>`.
    fn clone(sandbox: &Sandbox, name: &str) -> String {
        let folder = format!("clones/{name}");
        std::fs::create_dir_all(sandbox.path(&folder)).unwrap();
        let origin = sandbox.path(&format!("origins/{name}.git"));
        sandbox.git(
            &folder,
            &["clone", "--quiet", origin.to_str().unwrap(), "."],
        );
        // The HEAD of a new bare repository names a branch that is not there: check out `main`.
        sandbox.git(&folder, &["checkout", "--quiet", "main"]);
        folder
    }

    #[test]
    fn sc271_the_release_status_of_a_repository_with_2_services() {
        let sandbox = Sandbox::complete();
        sandbox.project("shop", &[]);
        integration_flow(&sandbox);
        let path = sandbox.path("work/shop/.loopness/loopness.toml");
        write(
            &path,
            &format!(
                "{}\n[[services]]\nname = \"api\"\npath = \"mono/api\"\nexec = \"host\"\n\n[[services]]\nname = \"web\"\npath = \"mono/web\"\nexec = \"host\"\n",
                config(&sandbox)
            ),
        );
        let origin = sandbox.path("origins/mono.git");
        std::fs::create_dir_all(&origin).unwrap();
        sandbox.git("origins/mono.git", &["init", "--quiet", "--bare"]);
        std::fs::create_dir_all(sandbox.path("work/shop/mono")).unwrap();
        sandbox.git(
            "work/shop/mono",
            &["clone", "--quiet", origin.to_str().unwrap(), "."],
        );
        sandbox.git("work/shop/mono", &["checkout", "--quiet", "-b", "main"]);
        commit(
            &sandbox,
            "work/shop/mono",
            &[("api/a.js", "a\n"), ("web/w.js", "w\n")],
            "Start",
        );
        sandbox.git(
            "work/shop/mono",
            &["push", "--quiet", "origin", "main", "main:develop"],
        );
        // The new commits come from an other clone, so the 2 services fetch new refs.
        let other = clone(&sandbox, "mono");
        sandbox.git(&other, &["checkout", "--quiet", "develop"]);
        commit(&sandbox, &other, &[("api/a.js", "a2\n")], "Change the api");
        sandbox.git(&other, &["checkout", "--quiet", "-b", "web-fix"]);
        commit(&sandbox, &other, &[("web/w.js", "w2\n")], "Change the web");
        sandbox.git(&other, &["checkout", "--quiet", "develop"]);
        sandbox.git(
            &other,
            &[
                "merge",
                "--quiet",
                "--no-ff",
                "web-fix",
                "-m",
                "Merge pull request #9 from team/web-fix",
                "-m",
                "Fix the web page",
            ],
        );
        sandbox.git(&other, &["push", "--quiet", "origin", "develop"]);
        // An other fetch (the board) holds the lock of the ref `origin/develop` for 1 second.
        let lock = sandbox.path("work/shop/mono/.git/refs/remotes/origin/develop.lock");
        std::fs::create_dir_all(lock.parent().unwrap()).unwrap();
        std::fs::write(&lock, "").unwrap();
        let held = lock.clone();
        let release = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(1));
            std::fs::remove_file(held).unwrap();
        });

        let output = ok(&sandbox, &["release", "status"]);
        release.join().unwrap();

        assert!(!output.contains("fetch failed"), "{output}");
        let api = part(&output, "api");
        assert!(api.contains("COMMITS (no merges): 1\n"), "{output}");
        assert!(api.contains(": Change the api\n"), "{output}");
        assert!(
            api.contains("--- merged pull requests\n--- runtime files"),
            "{output}"
        );
        let web = part(&output, "web");
        assert!(web.contains("COMMITS (no merges): 1\n"), "{output}");
        assert!(web.contains(": Change the web\n"), "{output}");
        // With no lock, the 2 services of the repository make 1 fetch: a `git` that writes each
        // call to a file.
        let git = sandbox.path("bin/git");
        let real = std::fs::read_link(&git).unwrap();
        let calls = sandbox.path("git-calls.txt");
        std::fs::remove_file(&git).unwrap();
        write(
            &git,
            &format!(
                "#!/bin/sh\necho \"$@\" >> '{}'\nexec '{}' \"$@\"\n",
                calls.display(),
                real.display()
            ),
        );
        let mut permissions = std::fs::metadata(&git).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut permissions, 0o755);
        std::fs::set_permissions(&git, permissions).unwrap();
        ok(&sandbox, &["release", "status"]);
        let fetches = read(&calls)
            .lines()
            .filter(|line| line.contains(" fetch "))
            .count();
        assert_eq!(fetches, 1, "{}", read(&calls));
        assert!(
            web.contains("  Merge pull request #9 from team/web-fix\n    Fix the web page\n"),
            "{output}"
        );
    }

    #[test]
    fn sc272_the_release_status_of_a_service_at_the_root() {
        let sandbox = Sandbox::complete();
        sandbox.project("shop", &[]);
        let path = sandbox.path("work/shop/.loopness/loopness.toml");
        write(
            &path,
            &format!(
                "{}\n[[services]]\nname = \"site\"\npath = \".\"\nexec = \"host\"\n",
                config(&sandbox)
            ),
        );
        let origin = sandbox.path("origins/site.git");
        std::fs::create_dir_all(&origin).unwrap();
        sandbox.git("origins/site.git", &["init", "--quiet", "--bare"]);
        sandbox.git("work/shop", &["init", "--quiet"]);
        sandbox.git("work/shop", &["checkout", "--quiet", "-b", "main"]);
        sandbox.git(
            "work/shop",
            &["remote", "add", "origin", origin.to_str().unwrap()],
        );
        commit(&sandbox, "work/shop", &[("index.html", "hi\n")], "Start");
        sandbox.git("work/shop", &["tag", "v1.0.0"]);
        // Only the files of loopness change after the tag.
        write(&path, &format!("# A note.\n{}", config(&sandbox)));
        commit(&sandbox, "work/shop", &[], "Change the config of loopness");
        sandbox.git(
            "work/shop",
            &["push", "--quiet", "--tags", "origin", "main"],
        );

        let output = ok(&sandbox, &["release", "status"]);

        assert!(
            part(&output, "site").starts_with("STATUS: up to date\nRANGE: v1.0.0..origin/main"),
            "{output}"
        );
    }
}
