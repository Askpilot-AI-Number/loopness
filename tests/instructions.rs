//! The scenarios of `docs/scenarios/instructions.md`.

mod common;

use loopness::agentcli::start::start_command;
use loopness::assets;
use loopness::catalog;
use loopness::config::Runtime;
use std::path::Path;
use std::process::Command;

/// The name of each skill of the role `role` in the binary: its own skills and the shared skills.
fn skills_of(role: &str) -> Vec<String> {
    let mut names: Vec<String> = assets::files()
        .filter_map(|(path, _)| {
            path.strip_prefix(&format!("skills/{role}/"))
                .or_else(|| path.strip_prefix("skills/shared/"))
        })
        .filter_map(|rest| rest.strip_suffix("/SKILL.md"))
        .map(str::to_string)
        .collect();
    names.sort();
    names
}

/// The name of each skill of the Architect in the binary.
fn architect_skills() -> Vec<String> {
    skills_of("architect")
}

/// The text of the asset `path`.
fn asset(path: &str) -> &'static str {
    std::str::from_utf8(assets::get(path).expect("the asset exists")).expect("UTF-8")
}

/// The text assets that loopness installs as instructions: the skills, the packs and the blocks.
fn instruction_assets() -> Vec<(&'static str, &'static str)> {
    assets::files()
        .filter(|(path, _)| {
            path.starts_with("skills/")
                || path.starts_with("packs/")
                || path.starts_with("templates/agents/")
        })
        .map(|(path, bytes)| (path, std::str::from_utf8(bytes).expect("UTF-8")))
        .collect()
}

/// Each `loopness ...` command of `text`: in a code span, or in a line of a code block.
fn commands(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut block = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            block = !block;
            continue;
        }
        if block {
            let code = line.split(" #").next().unwrap_or_default().trim();
            if code.starts_with("loopness ") {
                found.push(code.to_string());
            }
            continue;
        }
        for (index, part) in line.split('`').enumerate() {
            if index % 2 == 1 && part.starts_with("loopness ") {
                found.push(part.to_string());
            }
        }
    }
    found
}

/// The command words of `loopness <words> ...`: the words before the first argument that is not
/// a lower-case word. The words after `exec` are the command of the person, not of loopness.
fn words(command: &str) -> Vec<&str> {
    let mut words: Vec<&str> = command
        .split_whitespace()
        .skip(1)
        .take_while(|word| {
            word.chars().next().is_some_and(|c| c.is_ascii_lowercase())
                && word.chars().all(|c| c.is_ascii_lowercase() || c == '-')
        })
        .collect();
    if let Some(at) = words.iter().position(|word| *word == "exec") {
        words.truncate(at + 1);
    }
    words
}

/// The names of the skills in the list of the block of the Architect: each line `- `name`: ...`
/// of its section `### The skills`.
fn named_skills(block: &str) -> Vec<String> {
    block
        .split("### The skills")
        .nth(1)
        .expect("the block has the section The skills")
        .lines()
        .skip(1)
        .take_while(|line| !line.starts_with('#'))
        .filter_map(|line| line.strip_prefix("- `"))
        .filter_map(|rest| rest.split('`').next())
        .map(str::to_string)
        .collect()
}

#[test]
fn sc178_the_installed_text_is_complete() {
    let skills = architect_skills();
    assert!(!skills.is_empty());
    for (path, text) in instruction_assets() {
        if let Some(rest) = path
            .strip_prefix("skills/")
            .filter(|rest| rest.ends_with("/SKILL.md"))
        {
            // The name is the folder of `SKILL.md`: `skills/<role>/<skill>/` or
            // `skills/packs/<pack>/<role>/<skill>/`.
            let folder = rest.rsplit('/').nth(1).expect("skills/<role>/<skill>/");
            let front = text
                .strip_prefix("---\n")
                .and_then(|rest| rest.split("\n---\n").next())
                .unwrap_or_else(|| panic!("{path}: no front matter"));
            assert!(
                front.lines().any(|line| line == format!("name: {folder}")),
                "{path}: the name is not {folder}"
            );
            assert!(
                front
                    .lines()
                    .any(|line| line.starts_with("description: ") && line.len() > 40),
                "{path}: no description"
            );
            assert!(
                !text.contains("{{loopness:"),
                "{path}: a skill has no token"
            );
        }
        for word in ["/Users/", "/home/", "/tmp/", "C:\\"] {
            assert!(!text.contains(word), "{path}: an absolute path ({word})");
        }
        for command in commands(text) {
            let words = words(&command);
            if words.is_empty() {
                continue;
            }
            let output = loopness::process::output(
                Command::new(env!("CARGO_BIN_EXE_loopness"))
                    .args(&words)
                    .arg("--help")
                    // The agents read the skills.
                    .env("LOOPNESS_AGENT", "architect"),
            )
            .unwrap();
            assert!(
                output.status.success(),
                "{path}: `{command}` is not a command of loopness: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }
    for role in ["architect", "service"] {
        let mut named = named_skills(asset(&format!("templates/agents/{role}.md")));
        named.sort();
        assert_eq!(
            named,
            skills_of(role),
            "the skills that the {role} block names"
        );
    }
}

/// The parts that a language pack and the pack template must have: the title of each part.
const PACK_PARTS: [&str; 3] = [
    "## The checks",
    "## The test name of a scenario",
    "## The tests of the change",
];

#[test]
fn sc188_the_packs_are_complete() {
    let languages = catalog::languages().unwrap();
    let mut packs: Vec<String> = languages
        .languages
        .iter()
        .filter_map(|language| language.pack.clone())
        .collect();
    packs.sort();
    packs.dedup();
    let mut assets: Vec<String> = assets::files()
        .filter_map(|(path, _)| path.strip_prefix("packs/"))
        .filter_map(|rest| rest.strip_suffix("/SKILL.md"))
        .map(str::to_string)
        .collect();
    assets.sort();
    assert_eq!(
        packs, assets,
        "each pack has a language, and each language pack exists"
    );
    let mut texts: Vec<(String, &str)> = assets
        .iter()
        .map(|pack| {
            (
                format!("packs/{pack}/SKILL.md"),
                asset(&format!("packs/{pack}/SKILL.md")),
            )
        })
        .collect();
    texts.push((
        "skills/architect/loopness-init/pack-template.md".to_string(),
        asset("skills/architect/loopness-init/pack-template.md"),
    ));
    for (path, text) in texts {
        let front = text
            .strip_prefix("---\n")
            .and_then(|rest| rest.split("\n---\n").next())
            .unwrap_or_else(|| panic!("{path}: no front matter"));
        assert!(
            front.lines().any(|line| line == "name: language-pack"),
            "{path}: the name is not language-pack"
        );
        assert!(
            front
                .lines()
                .any(|line| line.starts_with("description: ") && line.len() > 40),
            "{path}: no description"
        );
        for part in PACK_PARTS {
            assert!(
                text.lines().any(|line| line == part),
                "{path}: no part `{part}`"
            );
        }
        let checks = text
            .split("## The checks")
            .nth(1)
            .and_then(|rest| rest.split("\n## ").next())
            .unwrap_or_default();
        for check in ["lint", "format", "types", "tests", "coverage"] {
            assert!(
                checks.contains(&format!("`{check}`")),
                "{path}: the checks have no `{check}`"
            );
        }
    }
}

#[test]
fn sc179_claude_code_runs_the_commands_of_the_loop() {
    let clis = catalog::clis_with(None).unwrap();
    let cli = clis.get("claude").unwrap();
    let runtime = Runtime {
        cli: "claude".to_string(),
        model: cli.default_model.clone(),
        effort: cli.default_effort.clone(),
        sources: Default::default(),
    };

    let allow = |agent: &str| -> Vec<String> {
        let command = start_command(
            cli,
            &runtime,
            Path::new("/work/shop/x"),
            Path::new("/work/shop/.loopness/the-architect/tasks"),
            agent,
            None,
            None,
        );
        let at = command.args.iter().position(|a| a == "--settings").unwrap();
        let settings: serde_json::Value = serde_json::from_str(&command.args[at + 1]).unwrap();
        settings["permissions"]["allow"]
            .as_array()
            .expect("a list of rules")
            .iter()
            .map(|rule| rule.as_str().unwrap().to_string())
            .collect()
    };

    let architect = allow("architect");

    for rule in [
        "Bash(loopness send *)",
        "Bash(loopness board *)",
        "Bash(loopness capture *)",
        "Bash(loopness reviewer *)",
        "Bash(loopness pack show *)",
        "Bash(loopness exec *)",
        "Bash(loopness release status *)",
        "Bash(loopness pr *)",
    ] {
        assert!(architect.iter().any(|r| r == rule), "{rule}: {architect:?}");
    }
    for command in [
        "loopness init",
        "loopness update",
        "loopness pack set",
        "loopness pack on",
    ] {
        assert!(
            !architect.iter().any(|rule| rule.contains(command)),
            "{command}: {architect:?}"
        );
    }
    let api = allow("api");
    for rule in [
        "Bash(loopness send *)",
        "Bash(loopness capture *)",
        "Bash(loopness gate *)",
        "Bash(loopness review *)",
        "Bash(loopness pack show *)",
        "Bash(loopness exec *)",
    ] {
        assert!(api.iter().any(|r| r == rule), "{rule}: {api:?}");
    }
    for command in [
        "loopness board",
        "loopness broadcast",
        "loopness pane open",
        "loopness reviewer",
        "loopness release",
        "loopness pr ",
    ] {
        assert!(
            !api.iter().any(|rule| rule.contains(command)),
            "{command}: {api:?}"
        );
    }
}

#[test]
fn sc261_the_crap_rules_in_the_skills() {
    let has = |path: &str, texts: &[&str]| {
        let text = asset(path);
        for part in texts {
            assert!(text.contains(part), "{path} has `{part}`");
        }
    };
    has(
        "skills/service/development-workflow/SKILL.md",
        &[
            "CC² × (1 − coverage)³ + CC",
            "`loopness info` gives the limit of the project (`CRAP limit`)",
            "do not add such a function, and do not raise the CC of such a function",
            "The gate of the review runs the full suite with the coverage",
        ],
    );
    has(
        "skills/codereview/codereview/lead.md",
        &["- **`crap`:** the CRAP table of the changed functions. It never makes the gate red."],
    );
    has(
        "skills/codereview/codereview/part-tests.md",
        &[
            "**The no-growth rule:** a changed function with CC above the limit must not be `new`, and its ΔCC must be 0 or less.",
            "Each `n/a` row needs a written cause",
            "the function with the highest CRAP in the table of the gate",
        ],
    );
    has(
        "skills/architect/loopness-init/SKILL.md",
        &[
            "--coverage '<command>' --coverage-report '<file>'",
            "if git does not ignore it, propose its line for `.gitignore`",
        ],
    );
    // The `coverage` row of each pack and of the template names the report file.
    let mut packs: Vec<String> = catalog::languages()
        .unwrap()
        .languages
        .into_iter()
        .filter_map(|language| language.pack)
        .map(|pack| format!("packs/{pack}/SKILL.md"))
        .collect();
    packs.dedup();
    packs.push("skills/architect/loopness-init/pack-template.md".to_string());
    for path in &packs {
        let row = asset(path)
            .lines()
            .find(|line| line.starts_with("| `coverage` |"))
            .unwrap_or_else(|| panic!("{path} has a coverage row"));
        assert!(row.contains("coverage_report"), "{path}: {row}");
    }
}

#[test]
fn sc466_the_ship_loop_in_the_skills() {
    let has = |path: &str, texts: &[&str]| {
        let text = asset(path);
        for part in texts {
            assert!(text.contains(part), "{path} has `{part}`");
        }
    };
    assert!(architect_skills().iter().any(|skill| skill == "shiploop"));
    assert!(skills_of("service").iter().any(|skill| skill == "shiploop"));
    let board = [
        "CHECKS PASSED <service>: pull request <n>, <k> checks. Board item <id>.",
        "CHECKS FAILED <service>: pull request <n>: <check>, <check>. Board item <id>.",
        "CHECKS NONE <service>: pull request <n> has no check. Board item <id>.",
        "MERGED <service>: pull request <n>, not by the loop. Board item <id>.",
    ];
    let pushed = "PUSHED <service> — <URL of the pull request>";
    has(
        "skills/architect/shiploop/SKILL.md",
        &[
            "loopness send <service> \"/shiploop tasks/<bundle>/\"",
            "| 7 |",
            "loopness pr status <service>",
            "loopness pr merge <service>",
            "loopness board set <id> pr",
            pushed,
        ],
    );
    has("skills/architect/shiploop/SKILL.md", &board);
    has(
        "skills/architect/delegate/SKILL.md",
        &["| 7 |", "`pr`", "`shiploop`"],
    );
    has("skills/architect/delegate/SKILL.md", &board);
    has(
        "skills/service/shiploop/SKILL.md",
        &[
            "gh auth status",
            pushed,
            "`git switch -c`",
            "`git add`",
            "`git commit`",
            "`git push -u origin <branch>`",
            "`git push`",
            "`git fetch`",
            "Never merge.",
            "git status --short --untracked-files=all",
            "looks like a secret",
            "make no commit, and report `BLOCKED` with the file names",
        ],
    );
    let service = asset("skills/service/shiploop/SKILL.md");
    assert!(
        !service
            .lines()
            .any(|line| line.trim_start().starts_with("gh pr merge")),
        "the service skill runs no merge"
    );
    for (path, text) in instruction_assets() {
        assert!(!text.contains("$shiploop"), "{path} has `$shiploop`");
    }
}

#[cfg(unix)]
mod sandbox {
    use super::{architect_skills, named_skills, skills_of};
    use crate::common::{Sandbox, read, write};
    use loopness::assets::block::BEGIN;
    use loopness::catalog;
    use loopness::config::lock::Lock;
    use loopness::process;
    use std::fs;
    use std::path::Path;

    /// The bytes of the skill `skill` of the role `role`: its own skill, or a shared skill.
    fn skill_asset(role: &str, skill: &str) -> &'static [u8] {
        loopness::assets::get(&format!("skills/{role}/{skill}/SKILL.md"))
            .or_else(|| loopness::assets::get(&format!("skills/shared/{skill}/SKILL.md")))
            .unwrap_or_else(|| panic!("no skill {skill} of {role}"))
    }

    /// The 3 agent folders of a project with the service `api`, and the first line of their block.
    const FOLDERS: [(&str, &str); 3] = [
        (".loopness/the-architect", "## loopness: the Architect"),
        (".loopness/codereview", "## loopness: the reviewer"),
        ("api", "## loopness: a service"),
    ];

    /// Run `loopness init` in `work` with the answers `answers` and the arguments `extra`. The
    /// result is the standard output. The run must work.
    fn init(sandbox: &Sandbox, answers: &str, extra: &[&str]) -> String {
        write(&sandbox.path("answers.toml"), answers);
        let path = sandbox.path("answers.toml");
        let mut args = vec!["init", "--answers", path.to_str().unwrap()];
        args.extend(extra);
        let output = sandbox.loopness("work", &args);
        assert!(
            output.status.success(),
            "exit {:?}\n{}\n{}",
            output.status.code(),
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    const ANSWERS: &str = "[project]\nname = \"shop\"\n";

    fn link(path: &Path) -> String {
        fs::read_link(path)
            .unwrap_or_else(|_| panic!("{} is a link", path.display()))
            .to_string_lossy()
            .into_owned()
    }

    #[test]
    fn sc170_the_instruction_files_of_a_new_project() {
        let sandbox = Sandbox::complete();
        sandbox.repository("work/api");

        init(&sandbox, ANSWERS, &[]);

        let lock = Lock::load(&sandbox.path("work")).unwrap();
        for (folder, first) in FOLDERS {
            let agents = read(&sandbox.path(&format!("work/{folder}/AGENTS.md")));
            assert!(agents.starts_with(BEGIN), "{folder}: {agents}");
            assert!(agents.contains(first), "{folder}: {agents}");
            assert_eq!(
                read(&sandbox.path(&format!("work/{folder}/CLAUDE.md"))),
                "@AGENTS.md\n"
            );
            assert!(lock.blocks.contains_key(&format!("{folder}/AGENTS.md")));
            assert!(lock.files.contains_key(&format!("{folder}/CLAUDE.md")));
        }
        for skill in architect_skills() {
            let path = format!(".loopness/the-architect/.claude/skills/{skill}/SKILL.md");
            assert_eq!(
                fs::read(sandbox.path(&format!("work/{path}"))).unwrap(),
                skill_asset("architect", &skill)
            );
            assert!(lock.files.contains_key(&path), "{path}");
        }
        assert_eq!(
            link(&sandbox.path("work/.loopness/the-architect/.agents/skills")),
            "../.claude/skills"
        );
        assert_eq!(
            link(&sandbox.path("work/api/.agents/skills")),
            "../.claude/skills"
        );

        // A second update: each CLAUDE.md stays a managed file, with no note.
        let output = sandbox.loopness("work", &["update"]);
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{text}");
        assert!(!text.contains("has text"), "{text}");
        let lock = Lock::load(&sandbox.path("work")).unwrap();
        for (folder, _) in FOLDERS {
            assert!(lock.files.contains_key(&format!("{folder}/CLAUDE.md")));
        }
    }

    #[test]
    fn sc171_the_text_of_the_person_stays() {
        let sandbox = Sandbox::complete();
        sandbox.repository("work/api");
        write(
            &sandbox.path("work/api/AGENTS.md"),
            "# API rules\n\nUse tabs.\n",
        );
        let skill = "---\nname: deploy\ndescription: Deploy the API.\n---\n";
        write(
            &sandbox.path("work/api/.claude/skills/deploy/SKILL.md"),
            skill,
        );

        init(&sandbox, ANSWERS, &[]);

        let agents = read(&sandbox.path("work/api/AGENTS.md"));
        assert!(
            agents.starts_with(&format!("# API rules\n\nUse tabs.\n\n{BEGIN}")),
            "{agents}"
        );
        assert_eq!(
            read(&sandbox.path("work/api/.claude/skills/deploy/SKILL.md")),
            skill
        );
        assert_eq!(
            link(&sandbox.path("work/api/.agents/skills")),
            "../.claude/skills"
        );
        assert_eq!(
            read(&sandbox.path("work/api/.agents/skills/deploy/SKILL.md")),
            skill
        );
    }

    #[test]
    fn sc172_a_claude_md_with_text_becomes_agents_md() {
        let sandbox = Sandbox::complete();
        sandbox.repository("work/api");
        write(&sandbox.path("work/api/CLAUDE.md"), "# API rules\n");

        let plan = init(&sandbox, ANSWERS, &["--dry-run"]);

        assert!(
            plan.contains("rename   api/CLAUDE.md → api/AGENTS.md")
                && plan.contains("add      api/CLAUDE.md"),
            "{plan}"
        );
        assert_eq!(read(&sandbox.path("work/api/CLAUDE.md")), "# API rules\n");
        assert!(!sandbox.path("work/api/AGENTS.md").exists());

        init(&sandbox, ANSWERS, &[]);

        let agents = read(&sandbox.path("work/api/AGENTS.md"));
        assert!(
            agents.starts_with(&format!("# API rules\n\n{BEGIN}")),
            "{agents}"
        );
        assert_eq!(read(&sandbox.path("work/api/CLAUDE.md")), "@AGENTS.md\n");
    }

    #[test]
    fn sc173_a_claude_md_and_an_agents_md_with_text() {
        let sandbox = Sandbox::complete();
        sandbox.repository("work/api");
        sandbox.repository("work/web");
        write(&sandbox.path("work/api/CLAUDE.md"), "# Claude rules\n");
        write(&sandbox.path("work/api/AGENTS.md"), "# Agent rules\n");
        let import = "@AGENTS.md";
        let web = format!("# Web rules\n\n{import}\n");
        write(&sandbox.path("work/web/CLAUDE.md"), &web);
        sandbox.repository("work/db");
        write(&sandbox.path("work/db/AGENTS.md"), "# DB rules\n");
        std::os::unix::fs::symlink("AGENTS.md", sandbox.path("work/db/CLAUDE.md")).unwrap();
        sandbox.repository("work/api2");
        sandbox.repository("work/api3");
        write(&sandbox.path("work/api3/AGENTS.md"), "# API3 rules\n");
        write(&sandbox.path("work/api3/CLAUDE.md"), "@AGENTS.md\n");

        let output = init(&sandbox, ANSWERS, &[]);

        assert_eq!(
            read(&sandbox.path("work/api/CLAUDE.md")),
            "# Claude rules\n"
        );
        assert!(
            output.contains("api/CLAUDE.md has text")
                && output.contains("Move its text into api/AGENTS.md"),
            "{output}"
        );
        assert_eq!(read(&sandbox.path("work/web/CLAUDE.md")), web);
        assert!(!output.contains("web/CLAUDE.md"), "{output}");
        assert!(read(&sandbox.path("work/web/AGENTS.md")).contains(BEGIN));
        assert_eq!(link(&sandbox.path("work/db/CLAUDE.md")), "AGENTS.md");
        assert!(!output.contains("db/CLAUDE.md"), "{output}");
        assert_eq!(read(&sandbox.path("work/api3/CLAUDE.md")), "@AGENTS.md\n");
        assert!(!output.contains("api3/CLAUDE.md has text"), "{output}");
        let lock = Lock::load(&sandbox.path("work")).unwrap();
        assert!(lock.files.contains_key("api3/CLAUDE.md"));

        let api2 = sandbox.path("work/api2/CLAUDE.md");
        let own = format!("{import}\n\n# More rules of the person\n");
        write(&api2, &own);
        let output = sandbox.loopness("work", &["update"]);
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{text}");
        assert!(
            !text.contains("changed  api2/CLAUDE.md") && !text.contains("keep     api2/CLAUDE.md"),
            "{text}"
        );
        assert_eq!(read(&api2), own);
    }

    #[test]
    fn sc174_a_real_agents_skills_folder() {
        let sandbox = Sandbox::complete();
        sandbox.repository("work/api");
        write(
            &sandbox.path("work/api/.claude/skills/deploy/SKILL.md"),
            "---\nname: deploy\ndescription: Deploy the API.\n---\n",
        );
        let other = "---\nname: other\ndescription: An other skill.\n---\n";
        write(
            &sandbox.path("work/api/.agents/skills/other/SKILL.md"),
            other,
        );

        let output = init(&sandbox, ANSWERS, &[]);

        let meta = fs::symlink_metadata(sandbox.path("work/api/.agents/skills")).unwrap();
        assert!(meta.is_dir() && !meta.file_type().is_symlink());
        assert_eq!(
            read(&sandbox.path("work/api/.agents/skills/other/SKILL.md")),
            other
        );
        assert!(
            output.contains("api/.agents/skills is not a link to ../.claude/skills"),
            "{output}"
        );
    }

    #[test]
    fn sc175_git_does_not_see_the_link() {
        let sandbox = Sandbox::complete();
        sandbox.repository("work/api");
        write(
            &sandbox.path("work/api/.claude/skills/deploy/SKILL.md"),
            "---\nname: deploy\ndescription: Deploy the API.\n---\n",
        );

        init(&sandbox, ANSWERS, &[]);

        let output = process::output(
            sandbox
                .command(sandbox.path("bin/git"))
                .current_dir(sandbox.path("work/api"))
                .args(["status", "--porcelain", "--untracked-files=all"]),
        )
        .unwrap();
        let status = String::from_utf8_lossy(&output.stdout);
        assert!(
            status.contains("AGENTS.md") && status.contains("CLAUDE.md"),
            "{status}"
        );
        assert!(!status.contains(".agents"), "{status}");
        let exclude = read(&sandbox.path("work/api/.git/info/exclude"));
        assert!(
            exclude.lines().any(|line| line == "/.agents/skills"),
            "{exclude}"
        );
    }

    #[test]
    fn sc177_the_writing_rule() {
        const SECTION: &str = "Simplified Technical English";
        let blocks = |sandbox: &Sandbox| -> Vec<String> {
            FOLDERS
                .iter()
                .map(|(folder, _)| read(&sandbox.path(&format!("work/{folder}/AGENTS.md"))))
                .collect()
        };
        let sandbox = Sandbox::complete();
        sandbox.repository("work/api");

        init(&sandbox, ANSWERS, &[]);

        let config = read(&sandbox.path("work/.loopness/loopness.toml"));
        assert!(config.contains("ste = true"), "{config}");
        for block in blocks(&sandbox) {
            assert!(block.contains(SECTION), "{block}");
        }

        let sandbox = Sandbox::complete();
        sandbox.repository("work/api");
        init(&sandbox, "[agents]\nste = false\n", &[]);
        for block in blocks(&sandbox) {
            assert!(!block.contains(SECTION), "{block}");
        }

        let path = sandbox.path("work/.loopness/loopness.toml");
        write(&path, &read(&path).replace("ste = false", "ste = true"));
        let output = sandbox.loopness("work", &["update"]);
        assert!(output.status.success());
        for block in blocks(&sandbox) {
            assert!(block.contains(SECTION), "{block}");
        }
    }

    /// The rows of the CLI table in the block of `text`: the cells of each line that starts with
    /// `| `. The line `|---|...` is not a row.
    fn table(text: &str) -> Vec<Vec<String>> {
        text.lines()
            .filter(|line| line.starts_with("| "))
            .map(|line| {
                line.trim_matches('|')
                    .split(" | ")
                    .map(|cell| cell.trim().to_string())
                    .collect()
            })
            .collect()
    }

    #[test]
    fn sc176_the_cli_table() {
        let sandbox = Sandbox::complete();
        sandbox.repository("work/api");
        write(
            &sandbox.path("home/.config/loopness/clis.toml"),
            "[[clis]]\nkey = \"mine\"\nlabel = \"Mine\"\nprogram = \"mine\"\nversion_args = [\"--version\"]\n\
             url = \"https://example.org\"\nmodels = [{ id = \"m1\" }]\nefforts = [\"low\"]\ndefault_model = \"m1\"\n\
             default_effort = \"low\"\nskills_dir = \".mine/skills\"\nskill_call = \":<skill>\"\npaste_wait_ms = [500, 500, 5000]\n\
             [clis.start]\nmodel = [\"--model\", \"<model>\"]\n[clis.capabilities]\nclear = \"the key Ctrl+L\"\n\
             [clis.instructions]\nfile = \"MINE.md\"\ntext = \"@AGENTS.md\"\n\
             [clis.hooks]\ndelivery = \"vibe-toml\"\nfile = \".mine/hooks.toml\"\nevent_key = \"event\"\n\
             [clis.screen]\ninput = \"line\"\nprompt_mark = \">\"\n",
        );

        init(&sandbox, ANSWERS, &[]);

        let rows = table(&read(&sandbox.path("work/api/AGENTS.md")));
        assert_eq!(
            rows[0],
            [
                "Feature",
                "Claude Code (`claude`)",
                "Codex (`codex`)",
                "Grok Build (`grok`)",
                "Mistral Vibe (`vibe`)",
                "Antigravity CLI (`antigravity`)"
            ]
        );
        assert_eq!(
            rows[1],
            [
                "Start a skill",
                "`/<skill>`",
                "`$<skill>`",
                "`/<skill>`",
                "`/<skill>`",
                "`/<skill>`"
            ]
        );
        let clis = catalog::clis_with(None).unwrap();
        let titles: Vec<&str> = rows[2..].iter().map(|row| row[0].as_str()).collect();
        let features: Vec<&str> = clis.features.iter().map(|f| f.title.as_str()).collect();
        assert_eq!(titles, features);
        for row in &rows[2..] {
            assert_eq!(row.len(), 6, "{row:?}");
        }
        let plan = rows
            .iter()
            .find(|row| row[0].starts_with("The plan step"))
            .unwrap();
        assert_eq!(plan[2], "not available", "Codex has no plan tool");
        assert!(!sandbox.path("work/api/MINE.md").exists());
        assert!(!sandbox.path("work/.loopness/the-architect/.mine").exists());
    }

    #[test]
    fn sc629_the_form_of_a_loopness_command() {
        let sandbox = Sandbox::complete();
        sandbox.repository("work/api");
        init(&sandbox, ANSWERS, &[]);
        let blocks = [
            "work/.loopness/the-architect/AGENTS.md",
            "work/.loopness/codereview/AGENTS.md",
            "work/api/AGENTS.md",
        ];
        let check = || {
            for path in blocks {
                let text = read(&sandbox.path(path));
                let rule = text
                    .lines()
                    .find(|line| line.starts_with("Run a `loopness` command alone in its call"))
                    .unwrap_or_else(|| panic!("{path}: no rule"));
                for part in [
                    "no pipe",
                    "no redirect",
                    "no `cd` before it",
                    "no variable before it or in it",
                    "no loop",
                    "covers only this form",
                    "asks the person",
                    "fails in the sandbox",
                    "A pipe, a redirect or a variable inside the single quotes of `loopness exec sh -c '...'` is correct",
                ] {
                    assert!(rule.contains(part), "{path}: no `{part}`: {rule}");
                }
                let rows = table(&text);
                let row = rows
                    .iter()
                    .find(|row| row[0] == "A command outside the sandbox")
                    .unwrap();
                let none = "not necessary: the CLI has no sandbox by default";
                assert_eq!(row[3], none, "{path}: Grok Build");
                assert_eq!(row[4], none, "{path}: Mistral Vibe");
                assert_eq!(
                    row[5],
                    "`run_command` with `BypassSandbox: true`. Set it for each `loopness` command.",
                    "{path}: Antigravity CLI"
                );
            }
        };
        check();

        // `update` brings the text into a block of an earlier version.
        for path in blocks {
            let path = sandbox.path(path);
            let text = read(&path);
            let kept = text
                .lines()
                .filter(|line| !line.starts_with("Run a `loopness` command alone"));
            write(&path, &(kept.collect::<Vec<_>>().join("\n") + "\n"));
        }
        let output = sandbox.loopness("work", &["update", "--on-conflict", "replace"]);
        assert!(output.status.success());
        check();
    }

    #[test]
    fn sc180_a_service_folder_that_is_missing_for_a_time() {
        let sandbox = Sandbox::complete();
        sandbox.repository("work/api");
        init(&sandbox, ANSWERS, &[]);
        fs::rename(sandbox.path("work/api"), sandbox.path("away")).unwrap();

        let output = sandbox.loopness("work", &["update"]);

        assert!(output.status.success());
        let lock = Lock::load(&sandbox.path("work")).unwrap();
        assert!(lock.blocks.contains_key("api/AGENTS.md"), "{lock:?}");
        assert!(lock.files.contains_key("api/CLAUDE.md"), "{lock:?}");
        fs::rename(sandbox.path("away"), sandbox.path("work/api")).unwrap();
        let path = sandbox.path("work/.loopness/loopness.toml");
        write(&path, &read(&path).replace("ste = true", "ste = false"));
        let output = sandbox.loopness("work", &["update"]);
        assert!(output.status.success());
        let block = read(&sandbox.path("work/api/AGENTS.md"));
        assert!(!block.contains("Simplified Technical English"), "{block}");
    }

    #[test]
    fn sc181_a_removed_service_keeps_its_claude_md() {
        let sandbox = Sandbox::complete();
        sandbox.repository("work/api");
        sandbox.repository("work/web");
        init(&sandbox, ANSWERS, &[]);

        let output = sandbox.loopness("work", &["service", "remove", "web"]);
        assert!(output.status.success());
        let output = sandbox.loopness("work", &["update"]);

        assert!(output.status.success());
        assert_eq!(read(&sandbox.path("work/web/CLAUDE.md")), "@AGENTS.md\n");
        let lock = Lock::load(&sandbox.path("work")).unwrap();
        assert!(
            !lock
                .files
                .keys()
                .chain(lock.blocks.keys())
                .any(|path| path.starts_with("web/")),
            "{lock:?}"
        );
    }

    #[test]
    fn sc182_the_services_with_files_to_commit() {
        let sandbox = Sandbox::complete();
        sandbox.repository("work/api");
        fs::create_dir_all(sandbox.path("work/docs")).unwrap();

        let output = init(
            &sandbox,
            "[project]\nname = \"shop\"\n\n[[services]]\nname = \"api\"\npath = \"api\"\nexec = \"host\"\n\n\
             [[services]]\nname = \"docs\"\npath = \"docs\"\nexec = \"host\"\n",
            &[],
        );

        let note = output
            .lines()
            .find(|line| line.contains("commit the new loopness files"))
            .unwrap_or_else(|| panic!("no note: {output}"));
        assert!(note.contains("api"), "{note}");
        assert!(!note.contains("docs"), "{note}");
    }

    #[test]
    fn sc183_the_skills_of_a_service() {
        let sandbox = Sandbox::complete();
        sandbox.repository("work/api");

        init(&sandbox, ANSWERS, &[]);

        let skills = skills_of("service");
        assert_eq!(
            skills,
            [
                "communicate",
                "development-workflow",
                "discussion",
                "gitbranchpr",
                "gitbranchpush",
                "gitpr",
                "gitpush",
                "shiploop",
                "teamwork"
            ]
        );
        for skill in &skills {
            assert_eq!(
                fs::read(sandbox.path(&format!("work/api/.claude/skills/{skill}/SKILL.md")))
                    .unwrap(),
                skill_asset("service", skill),
                "{skill}"
            );
        }
        assert!(
            sandbox
                .path("work/api/.agents/skills/teamwork/SKILL.md")
                .is_file()
        );
        assert!(
            sandbox
                .path("work/.loopness/the-architect/.claude/skills/discussion/SKILL.md")
                .is_file()
        );
        assert!(
            !sandbox
                .path("work/.loopness/codereview/.claude/skills/discussion")
                .exists()
        );
    }

    #[test]
    fn sc196_the_skills_of_codereview() {
        let sandbox = Sandbox::complete();
        sandbox.repository("work/api");

        init(&sandbox, ANSWERS, &[]);

        let mut named = named_skills(&read(&sandbox.path("work/.loopness/codereview/AGENTS.md")));
        named.sort();
        assert_eq!(named, ["codereview", "communicate"]);
        let files: Vec<(&str, &[u8])> = loopness::assets::files()
            .filter_map(|(path, bytes)| {
                path.strip_prefix("skills/codereview/")
                    .map(|rest| (rest, bytes))
            })
            .collect();
        for skill in &named {
            assert!(
                files
                    .iter()
                    .any(|(rest, _)| *rest == format!("{skill}/SKILL.md"))
            );
        }
        assert!(files.iter().any(|(rest, _)| *rest == "codereview/lead.md"));
        assert!(
            files
                .iter()
                .any(|(rest, _)| rest.starts_with("codereview/part-"))
        );
        for (rest, bytes) in &files {
            assert_eq!(
                fs::read(sandbox.path(&format!("work/.loopness/codereview/.claude/skills/{rest}")))
                    .unwrap(),
                *bytes,
                "{rest}"
            );
        }
        assert!(
            sandbox
                .path("work/.loopness/codereview/.agents/skills/codereview/SKILL.md")
                .is_file()
        );
    }

    #[test]
    fn sc185_local_md_stays() {
        let sandbox = Sandbox::complete();
        sandbox.repository("work/api");
        init(&sandbox, ANSWERS, &[]);
        let local = sandbox.path("work/api/.claude/skills/gitpr/local.md");
        write(
            &local,
            "# Release rules\n\nThe title is `vX.Y.Z [deploy]`.\n",
        );
        // A skill of an earlier version that the package does not have now, with a local.md.
        let old = "api/.claude/skills/old-skill/SKILL.md";
        let text = "---\nname: old-skill\ndescription: An old skill.\n---\n";
        write(&sandbox.path(&format!("work/{old}")), text);
        let old_local = sandbox.path("work/api/.claude/skills/old-skill/local.md");
        write(&old_local, "# Old rules\n");
        let mut lock = Lock::load(&sandbox.path("work")).unwrap();
        lock.files.insert(
            old.to_string(),
            loopness::config::lock::hash(text.as_bytes()),
        );
        lock.save(&sandbox.path("work")).unwrap();

        let update = sandbox.loopness("work", &["update"]);
        let diff = sandbox.loopness("work", &["diff"]);

        assert!(update.status.success());
        assert_eq!(
            read(&local),
            "# Release rules\n\nThe title is `vX.Y.Z [deploy]`.\n"
        );
        assert!(diff.status.success());
        let diff = String::from_utf8_lossy(&diff.stdout);
        assert!(diff.contains("No local change."), "{diff}");
        assert!(!sandbox.path(&format!("work/{old}")).exists());
        assert_eq!(read(&old_local), "# Old rules\n");
    }

    #[test]
    fn sc187_the_language_pack() {
        let sandbox = Sandbox::complete();
        for folder in ["api", "web", "tool"] {
            sandbox.repository(&format!("work/{folder}"));
        }
        init(&sandbox, ANSWERS, &[]);
        let path = sandbox.path("work/.loopness/loopness.toml");
        let mut text = read(&path);
        for (name, language) in [("api", "rust"), ("web", "javascript"), ("tool", "kotlin")] {
            text = text.replace(
                &format!("name = \"{name}\"\n"),
                &format!("name = \"{name}\"\nlanguage = \"{language}\"\n"),
            );
        }
        write(&path, &text);

        let output = sandbox.loopness("work", &["update"]);

        assert!(output.status.success());
        let pack = |service: &str| {
            fs::read(sandbox.path(&format!(
                "work/{service}/.claude/skills/language-pack/SKILL.md"
            )))
            .ok()
        };
        let asset = |pack: &str| {
            loopness::assets::get(&format!("packs/{pack}/SKILL.md")).map(<[u8]>::to_vec)
        };
        assert_eq!(pack("api"), asset("rust"));
        assert_eq!(pack("web"), asset("typescript"));
        assert_eq!(pack("tool"), None);
        let output = sandbox.loopness("work", &["service", "set", "api", "--language", "go"]);
        assert!(output.status.success());
        let output = sandbox.loopness("work", &["update"]);
        assert!(output.status.success());
        assert_eq!(pack("api"), asset("go"));
        let output = sandbox.loopness("work", &["service", "set", "api", "--language", "kotlin"]);
        assert!(output.status.success());
        let output = sandbox.loopness("work", &["update"]);
        assert!(output.status.success());
        assert_eq!(pack("api"), None);
    }

    #[test]
    fn sc189_the_end_of_loopness_init() {
        let sandbox = Sandbox::complete();
        sandbox.repository("work/api");
        init(&sandbox, ANSWERS, &[]);
        let mark = sandbox.path("work/.loopness/state/initialized");
        assert!(!mark.exists());

        let output = sandbox.loopness_as("work", "architect", &["init", "--done"]);

        assert!(output.status.success());
        assert!(mark.is_file());
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(text.contains("does not type /loopness-init"), "{text}");
        fs::create_dir_all(sandbox.path("elsewhere")).unwrap();
        let output = sandbox.loopness_as("elsewhere", "architect", &["init", "--done"]);
        assert_eq!(output.status.code(), Some(2));
    }

    #[test]
    fn sc595_the_architect_knows_what_to_do_after_reviewer_idle() {
        let sandbox = Sandbox::complete();
        sandbox.project("shop", &["api"]);
        let output = sandbox.loopness("work/shop", &["update"]);
        assert!(output.status.success(), "{output:?}");

        let skill = "work/shop/.loopness/the-architect/.claude/skills/delegate/SKILL.md";
        let text = read(&sandbox.path(skill));
        let title = "### After `REVIEWER IDLE`";
        let start = text.find(title).expect("the section");
        let rest = &text[start + title.len()..];
        let section = &rest[..rest.find("\n### ").or(rest.find("\n## ")).unwrap()];
        for part in [
            "REVIEWER IDLE codereview-<service>: idle for <n> minutes, and its review is not complete. Services: <service> (idle).",
            "loopness capture codereview-<service> 60",
            "find the run that hangs",
            "stop its own run, and to continue the review",
            "Never close a reviewer with no report",
        ] {
            assert!(section.contains(part), "no `{part}` in:\n{section}");
        }
    }
}
