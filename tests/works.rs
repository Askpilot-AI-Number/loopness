//! The scenarios of `docs/scenarios/works.md`. Each test uses a private tmux server: a command that
//! looks for the session of a work never reads the tmux server of the person.
#![cfg(unix)]

mod common;

use common::{Mode, PROGRAM, Sandbox, TmuxServer, read, set_mode, wait_for, write};
use loopness::mux::PaneId;
use loopness::process;
use std::path::PathBuf;
use std::process::{Output, Stdio};

fn success(output: &Output) -> String {
    assert!(
        output.status.success(),
        "exit {:?}\n{}\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// The exit code and the full output of a run that fails.
fn failure(output: &Output) -> (i32, String) {
    assert!(!output.status.success(), "the run did not fail: {output:?}");
    (
        output.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    )
}

/// A service of the fixture: its name, its path and the extra lines of its config table.
struct Service<'a> {
    name: &'a str,
    path: &'a str,
    extra: &'a str,
}

fn service<'a>(name: &'a str, path: &'a str) -> Service<'a> {
    Service {
        name,
        path,
        extra: "",
    }
}

/// The project `shop` with `services`. Each folder of `repositories` is a git repository on the
/// branch `main` with 1 commit of its files, and with a bare `origin` (a full path: git 2.54.0
/// resolves a relative URL from the current folder). `files` holds the files of the first commit.
fn fixture(services: &[Service], repositories: &[&str], files: &[(&str, &str)]) -> Sandbox {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &[]);
    let path = sandbox.path("work/shop/.loopness/loopness.toml");
    let mut config = read(&path);
    for service in services {
        config.push_str(&format!(
            "\n[[services]]\nname = \"{}\"\npath = \"{}\"\nexec = \"host\"\n{}",
            service.name, service.path, service.extra
        ));
    }
    write(&path, &config);
    write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
    for (file, text) in files {
        write(&sandbox.path(&format!("work/shop/{file}")), text);
    }
    for repository in repositories {
        let folder = format!("work/shop/{repository}");
        std::fs::create_dir_all(sandbox.path(&folder)).unwrap();
        sandbox.git(&folder, &["init", "--quiet", "-b", "main"]);
        if std::fs::read_dir(sandbox.path(&folder)).unwrap().count() == 1 {
            write(&sandbox.path(&format!("{folder}/README.md")), "start\n");
        }
        sandbox.git(&folder, &["add", "--all"]);
        sandbox.git(&folder, &["commit", "--quiet", "-m", "start"]);
        let origin = sandbox.path(&format!("origins/{}.git", name_of(repository)));
        std::fs::create_dir_all(&origin).unwrap();
        sandbox.git(
            "origins",
            &[
                "init",
                "--quiet",
                "--bare",
                "-b",
                "main",
                &origin.to_string_lossy(),
            ],
        );
        sandbox.git(
            &folder,
            &["remote", "add", "origin", &origin.to_string_lossy()],
        );
        sandbox.git(&folder, &["push", "--quiet", "origin", "main"]);
        sandbox.git(&folder, &["fetch", "--quiet", "origin"]);
    }
    sandbox
}

fn name_of(repository: &str) -> String {
    if repository == "." {
        "root".to_string()
    } else {
        repository.replace('/', "-")
    }
}

/// Run loopness as a person in `folder`, with the work `work` (`LOOPNESS_WORK`, as in a pane of the
/// work) when it is not empty.
fn run_in(
    sandbox: &Sandbox,
    server: &TmuxServer,
    folder: &str,
    work: &str,
    agent: &str,
    args: &[&str],
) -> Output {
    let mut command = sandbox.command(env!("CARGO_BIN_EXE_loopness"));
    command
        .current_dir(sandbox.path(folder))
        .env("LOOPNESS_TMUX_SOCKET", &server.name)
        .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
        .args(args)
        .stdin(Stdio::null());
    if !work.is_empty() {
        command.env("LOOPNESS_WORK", work);
    }
    if !agent.is_empty() {
        command.env("LOOPNESS_AGENT", agent);
    }
    process::output(&mut command).expect("run loopness")
}

/// Run loopness as a person in the project folder, in the main session.
fn run(sandbox: &Sandbox, server: &TmuxServer, args: &[&str]) -> Output {
    run_in(sandbox, server, "work/shop", "", "", args)
}

/// `loopness work sync WORK --events`, as the sync popup runs it.
fn events(sandbox: &Sandbox, server: &TmuxServer, work: &str) -> Output {
    sandbox.session_program(server, "work/shop", &["work", "sync", work, "--events"])
}

/// Run loopness as the Architect of the work `fix`.
fn in_work(sandbox: &Sandbox, server: &TmuxServer, args: &[&str]) -> Output {
    run_in(
        sandbox,
        server,
        "work/shop/.loopness/the-architect",
        "fix",
        "architect",
        args,
    )
}

/// The output of git in `folder` of the sandbox.
fn git(sandbox: &Sandbox, folder: &str, args: &[&str]) -> String {
    let output = process::output(
        sandbox
            .command(sandbox.path("bin/git"))
            .current_dir(sandbox.path(folder))
            .args(args),
    )
    .expect("run git");
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

const TREE: &str = "work/shop/.loopness/works/fix/tree";

fn tree(relative: &str) -> String {
    if relative.is_empty() {
        TREE.to_string()
    } else {
        format!("{TREE}/{relative}")
    }
}

/// Push 1 new commit to the origin of `repository`, from a clone of its own.
fn push_upstream(sandbox: &Sandbox, repository: &str, file: &str) {
    let clone = format!("clones/{}", name_of(repository));
    if !sandbox.path(&clone).is_dir() {
        let origin = sandbox.path(&format!("origins/{}.git", name_of(repository)));
        std::fs::create_dir_all(sandbox.path("clones")).unwrap();
        sandbox.git(
            "clones",
            &[
                "clone",
                "--quiet",
                &origin.to_string_lossy(),
                &name_of(repository),
            ],
        );
    }
    write(&sandbox.path(&format!("{clone}/{file}")), "new\n");
    sandbox.git(&clone, &["add", "--all"]);
    sandbox.git(&clone, &["commit", "--quiet", "-m", file]);
    sandbox.git(&clone, &["push", "--quiet", "origin", "main"]);
}

/// Commit a new file in `folder`.
fn commit(sandbox: &Sandbox, folder: &str, file: &str) {
    write(&sandbox.path(&format!("{folder}/{file}")), "own\n");
    sandbox.git(folder, &["add", "--all"]);
    sandbox.git(folder, &["commit", "--quiet", "-m", file]);
}

/// The sessions of the server.
fn sessions(server: &TmuxServer) -> Vec<String> {
    server
        .raw(&["list-sessions", "-F", "#{session_name}"])
        .lines()
        .map(str::to_string)
        .collect()
}

/// The pane of the CLI of `agent` in the session `session`, with its folder.
fn pane_in(server: &TmuxServer, session: &str, agent: &str) -> Option<(PaneId, PathBuf)> {
    server
        .raw(&[
            "list-panes",
            "-s",
            "-t",
            &format!("={session}"),
            "-F",
            "#{pane_id}\t#{@loopness-agent}\t#{pane_current_path}\t#{@loopness-box}",
        ])
        .lines()
        .filter_map(|line| {
            let parts: Vec<&str> = line.split('\t').collect();
            // A review box has the name of its reviewer too: it is not the pane of the CLI.
            (parts.get(1) == Some(&agent) && parts.get(3) != Some(&"1"))
                .then(|| (PaneId(parts[0].to_string()), PathBuf::from(parts[2])))
        })
        .next()
}

/// The board pane of the session `session`.
fn board_in(server: &TmuxServer, session: &str) -> PaneId {
    let text = server.raw(&[
        "list-panes",
        "-s",
        "-t",
        &format!("={session}"),
        "-F",
        "#{pane_id}\t#{@loopness-board}",
    ]);
    let line = text
        .lines()
        .find(|line| line.ends_with("\t1"))
        .expect("the board pane");
    PaneId(line.split('\t').next().unwrap().to_string())
}

/// The main session and the session of the work `fix`, with no attach.
fn sessions_of_fix(sandbox: &Sandbox, server: &TmuxServer) {
    success(&run(sandbox, server, &["--no-attach"]));
    success(&run(sandbox, server, &["--work", "fix", "--no-attach"]));
}

#[test]
fn sc226_open_a_work() {
    let sandbox = fixture(
        &[service("api", "api"), service("docs", "docs")],
        &["api"],
        &[("docs/guide.md", "not in git\n")],
    );
    let server = TmuxServer::new();

    let output = success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));

    assert!(
        output.contains("worktree made: api (new branch work/fix from main)"),
        "{output}"
    );
    // The main folder of `api` has no uncommitted file: the output has no note of them.
    assert!(!output.contains("uncommitted"), "{output}");
    assert_eq!(
        git(&sandbox, &tree("api"), &["branch", "--show-current"]),
        "work/fix"
    );
    assert_eq!(
        git(&sandbox, &tree("api"), &["rev-parse", "HEAD"]),
        git(&sandbox, "work/shop/api", &["rev-parse", "main"])
    );
    assert_eq!(
        git(&sandbox, "work/shop/api", &["branch", "--show-current"]),
        "main"
    );
    assert_eq!(
        git(&sandbox, "work/shop/api", &["status", "--porcelain"]),
        ""
    );
    let again = success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));
    assert!(again.contains("worktree exists: api"), "{again}");
    let (code, text) = failure(&run(&sandbox, &server, &["work", "open", "Fix", "api"]));
    assert_eq!(code, 2);
    assert!(text.contains("`Fix` is not a work name"), "{text}");
    // The limits of a name: each permitted character, and 32 characters.
    for name in ["0-a_b", &"a".repeat(32)] {
        success(&run(&sandbox, &server, &["work", "open", name]));
    }
    for name in ["a.b", &"a".repeat(33)] {
        let (code, text) = failure(&run(&sandbox, &server, &["work", "open", name]));
        assert_eq!(code, 2);
        assert!(
            text.contains(&format!("`{name}` is not a work name")),
            "{text}"
        );
    }
    let (code, text) = failure(&run(
        &sandbox,
        &server,
        &["work", "open", "fix2", "api", "docs"],
    ));
    assert_eq!(code, 2);
    assert!(
        text.contains("docs:") && text.contains("not in a git repository"),
        "{text}"
    );
    assert!(!sandbox.path("work/shop/.loopness/works/fix2").exists());
    assert_eq!(
        git(
            &sandbox,
            "work/shop/api",
            &["branch", "--list", "work/fix2"]
        ),
        ""
    );
}

#[test]
fn sc227_a_repository_with_2_services() {
    let sandbox = fixture(
        &[
            service("api", "backend/api"),
            service("worker", "backend/worker"),
        ],
        &["backend"],
        &[
            ("backend/api/app.py", "a\n"),
            ("backend/worker/job.py", "j\n"),
        ],
    );
    let server = TmuxServer::new();

    let output = success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));

    assert!(output.contains("worktree made: api, worker"), "{output}");
    assert_eq!(
        git(
            &sandbox,
            &tree("backend/worker"),
            &["rev-parse", "--show-toplevel"]
        ),
        sandbox.real(&tree("backend")).to_string_lossy()
    );
    let list = success(&run(&sandbox, &server, &["work", "list"]));
    let rows: Vec<&str> = list.lines().filter(|line| line.contains("tree/")).collect();
    assert_eq!(rows.len(), 1, "{list}");
    assert!(rows[0].contains("api, worker"), "{list}");
    let worktrees = git(
        &sandbox,
        "work/shop/backend",
        &["worktree", "list", "--porcelain"],
    );
    assert_eq!(
        worktrees
            .lines()
            .filter(|line| line.starts_with("worktree "))
            .count(),
        2,
        "{worktrees}"
    );
}

#[test]
fn sc228_the_files_of_a_new_worktree() {
    let sandbox = fixture(
        &[Service {
            name: "api",
            path: "api",
            extra: "work_copy = [\".env\"]\n",
        }],
        &["api"],
        &[
            ("api/.gitignore", ".env\n"),
            ("api/.claude/skills/teamwork/SKILL.md", "skill\n"),
        ],
    );
    write(&sandbox.path("work/shop/api/.env"), "SECRET=1\n");
    write(
        &sandbox.path("work/shop/.loopness/loopness.lock"),
        "loopness = \"0.0.1\"\n\n[files]\n\"api/.claude/skills/teamwork/SKILL.md\" = \"x\"\n\n[blocks]\n\"api/AGENTS.md\" = \"y\"\n",
    );
    let server = TmuxServer::new();

    let output = success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));

    assert_eq!(read(&sandbox.path(&tree("api/.env"))), "SECRET=1\n");
    assert!(
        output.contains("api: copied .env from the main folder"),
        "{output}"
    );
    let link = std::fs::read_link(sandbox.path(&tree("api/.agents/skills"))).unwrap();
    assert_eq!(link, PathBuf::from("../.claude/skills"));
    assert!(
        output.contains(
            "does not have 1 managed file of loopness: api/AGENTS.md. The agents of the work do not get them: commit them in the main folder."
        ),
        "{output}"
    );
    assert_eq!(
        git(&sandbox, &tree("api"), &["status", "--porcelain"]),
        "",
        "the copy and the link are files that git does not see"
    );
    std::fs::remove_file(sandbox.path(&tree("api/.agents/skills"))).unwrap();
    success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));
    assert!(
        sandbox.path(&tree("api/.agents/skills")).exists(),
        "the second open makes the link again"
    );
    let path = sandbox.path("work/shop/.loopness/loopness.toml");
    write(&path, &read(&path).replace("[\".env\"]", "[\"../x\"]"));
    let (code, text) = failure(&run(&sandbox, &server, &["info"]));
    assert_eq!(code, 2);
    assert!(
        text.contains("work_copy: `../x` is not a valid path"),
        "{text}"
    );
}

#[test]
fn sc229_the_session_of_a_work() {
    let sandbox = fixture(&[service("api", "api")], &["api"], &[]);
    let server = TmuxServer::new();
    success(&run(&sandbox, &server, &["--no-attach"]));
    let main_panes = server.raw(&["list-panes", "-s", "-t", "=shop", "-F", "#{pane_id}"]);

    success(&run(&sandbox, &server, &["--work", "fix", "--no-attach"]));

    let (architect, folder) = pane_in(&server, "shop-fix", "architect").expect("the Architect");
    assert_eq!(folder, sandbox.real("work/shop/.loopness/the-architect"));
    wait_for(&server.tmux, &architect, "fake claude: work=fix");
    board_in(&server, "shop-fix");
    assert_eq!(
        server
            // `-t` reads a pane target: `=shop-fix:` finds the session (tmux 3.7c).
            .raw(&["show-options", "-v", "-t", "=shop-fix:", "@loopness-work"])
            .trim(),
        "fix"
    );
    assert_eq!(
        server.raw(&["list-panes", "-s", "-t", "=shop", "-F", "#{pane_id}"]),
        main_panes
    );
    let stop = success(&run(&sandbox, &server, &["--work", "fix", "--stop"]));
    assert!(stop.contains("The session shop-fix stopped."), "{stop}");
    assert_eq!(sessions(&server), ["shop"]);
}

#[test]
fn sc230_a_service_pane_in_a_work() {
    let sandbox = fixture(
        &[service("api", "api"), service("web", "web")],
        &["api", "web"],
        &[],
    );
    let server = TmuxServer::new();
    sessions_of_fix(&sandbox, &server);

    let output = success(&in_work(&sandbox, &server, &["pane", "open", "api"]));

    assert!(output.contains("worktree made: api"), "{output}");
    let (pane, folder) = pane_in(&server, "shop-fix", "api").expect("the pane of api");
    assert_eq!(folder, sandbox.real(&tree("api")));
    wait_for(&server.tmux, &pane, "fake claude: work=fix");
    let place = success(&in_work(&sandbox, &server, &["where", "api"]));
    assert_eq!(place.trim(), sandbox.real(&tree("api")).to_string_lossy());
    let (code, text) = failure(&in_work(&sandbox, &server, &["where", "web"]));
    assert_eq!(code, 2);
    assert!(
        text.contains("the work fix has no worktree of web. Click web in the board of the work, or tell the Architect"),
        "{text}"
    );
    let info = success(&in_work(&sandbox, &server, &["info"]));
    assert!(info.contains("work: fix"), "{info}");
    assert!(
        info.contains(&format!(
            "service api: {}",
            sandbox.real(&tree("api")).display()
        )),
        "{info}"
    );
    assert!(
        pane_in(&server, "shop", "api").is_none(),
        "the main session has no pane of api"
    );
}

#[test]
fn sc231_the_state_of_a_work() {
    let sandbox = fixture(&[service("api", "api")], &["api"], &[]);
    let server = TmuxServer::new();
    sessions_of_fix(&sandbox, &server);
    success(&in_work(&sandbox, &server, &["pane", "open", "api"]));

    success(&in_work(
        &sandbox,
        &server,
        &["board", "add", "api", "Fix the filter"],
    ));
    success(&in_work(&sandbox, &server, &["log", "a line of the work"]));

    let state = "work/shop/.loopness/works/fix/state";
    assert!(read(&sandbox.path(&format!("{state}/board.json"))).contains("Fix the filter"));
    assert!(read(&sandbox.path(&format!("{state}/loop.log"))).contains("a line of the work"));
    assert!(
        !sandbox
            .path("work/shop/.loopness/state/board.json")
            .exists()
    );
    assert!(
        !read(&sandbox.path("work/shop/.loopness/state/loop.log")).contains("a line of the work")
    );
    // The board pane of the work reads the board of the work: the main board has no task. The window
    // of a session with no client is small: the size of a terminal gives the task list its rows.
    server.raw(&[
        "resize-window",
        "-t",
        "=shop-fix:agents",
        "-x",
        "200",
        "-y",
        "50",
    ]);
    wait_for(&server.tmux, &board_in(&server, "shop-fix"), "PLANNED (1)");
    success(&in_work(&sandbox, &server, &["reviewer", "open", "api"]));
    let events = read(&sandbox.path("work/shop/.loopness/state/reviews.jsonl"));
    let opened: serde_json::Value = serde_json::from_str(events.lines().next().unwrap()).unwrap();
    assert_eq!(opened["event"], "opened");
    assert_eq!(opened["work"], "fix");
    // The commit check from the worktree folder, with no LOOPNESS_WORK: the folder gives the work.
    let from_tree = |args: &[&str]| run_in(&sandbox, &server, &tree("api"), "", "architect", args);
    success(&from_tree(&["board", "set", "B1", "ship"]));
    commit(&sandbox, &tree("api"), "fix.txt");
    success(&from_tree(&["board", "check"]));
    let (architect, _) = pane_in(&server, "shop-fix", "architect").unwrap();
    wait_for(&server.tmux, &architect, "got: COMMITTED api:");
}

#[test]
fn sc232_exec_and_the_gate_in_a_work() {
    let sandbox = fixture(
        &[
            Service {
                name: "api",
                path: "api",
                extra: "\n[services.checks]\nlint = \"pwd > .lint-folder\"\n",
            },
            Service {
                name: "web",
                path: "web",
                extra: "",
            },
            Service {
                name: "jobs",
                path: "jobs",
                extra: "",
            },
            Service {
                name: "old",
                path: "old",
                extra: "",
            },
        ],
        &["api", "web", "jobs", "old"],
        &[("jobs/compose.yaml", "services: {}\n")],
    );
    let path = sandbox.path("work/shop/.loopness/loopness.toml");
    let config = read(&path)
        .replacen(
            "name = \"web\"\npath = \"web\"\nexec = \"host\"",
            "name = \"web\"\npath = \"web\"\nexec = \"compose-run\"\ncontainer = \"app\"",
            1,
        )
        .replacen(
            "name = \"jobs\"\npath = \"jobs\"\nexec = \"host\"",
            "name = \"jobs\"\npath = \"jobs\"\nexec = \"docker-exec\"\ncontainer = \"jobs-1\"",
            1,
        )
        .replacen(
            "name = \"old\"\npath = \"old\"\nexec = \"host\"",
            "name = \"old\"\npath = \"old\"\nexec = \"docker-exec\"\ncontainer = \"plain\"",
            1,
        );
    write(&path, &config);
    // compose writes the labels from the folder of the person, which can have a link in it: on
    // macOS, the temporary folder `/var` is a link to `/private/var`.
    let main_jobs = sandbox.path("work/shop/jobs");
    sandbox.recorder(
        "docker",
        &format!(
            "case \"$*\" in\n  *jobs-1*) printf 'shop\\tjobs\\t{0}\\t{0}/compose.yaml\\n' ;;\n  *) printf '\\t\\t\\t\\n' ;;\nesac",
            main_jobs.display()
        ),
    );
    let server = TmuxServer::new();
    success(&run(
        &sandbox,
        &server,
        &["work", "open", "fix", "api", "web", "jobs", "old"],
    ));
    let architect =
        |args: &[&str]| run_in(&sandbox, &server, "work/shop", "fix", "architect", args);

    let folder = success(&run_in(
        &sandbox,
        &server,
        "work/shop",
        "fix",
        "api",
        &["exec", "sh", "-c", "pwd"],
    ));
    let web = success(&architect(&[
        "exec", "--agent", "web", "--print", "npm", "test",
    ]));
    let jobs = success(&architect(&[
        "exec", "--agent", "jobs", "--print", "pytest",
    ]));

    assert_eq!(folder.trim(), sandbox.real(&tree("api")).to_string_lossy());
    assert!(
        web.starts_with(&format!(
            "cd {} && docker compose run",
            sandbox.real(&tree("web")).display()
        )),
        "{web}"
    );
    let work_jobs = sandbox.real(&tree("jobs"));
    assert_eq!(
        jobs.trim(),
        format!(
            "cd {0} && docker compose -p shop --project-directory {0} -f {0}/compose.yaml run --rm --no-deps -T --entrypoint '' jobs pytest",
            work_jobs.display()
        )
    );
    assert!(
        sandbox
            .calls("docker")
            .iter()
            .any(|call| call.starts_with("inspect --format")),
        "{:?}",
        sandbox.calls("docker")
    );
    // The gate runs a check only for a changed file.
    write(&sandbox.path(&tree("api/README.md")), "changed\n");
    let report = success(&architect(&["gate", "api", "--json"]));
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert_eq!(
        report["folder"],
        sandbox.real(&tree("api")).to_string_lossy().as_ref()
    );
    assert_eq!(
        read(&sandbox.path(&tree("api/.lint-folder"))).trim(),
        sandbox.real(&tree("api")).to_string_lossy()
    );
    assert!(!sandbox.path("work/shop/api/.lint-folder").exists());
    let (code, text) = failure(&architect(&["exec", "--agent", "old", "--print", "pytest"]));
    assert_eq!(code, 2);
    assert!(text.contains("compose-run"), "{text}");
}

#[test]
fn sc233_the_dirty_check_of_send_in_a_work() {
    let sandbox = fixture(&[service("api", "api")], &["api"], &[]);
    let server = TmuxServer::new();
    sessions_of_fix(&sandbox, &server);
    success(&in_work(&sandbox, &server, &["pane", "open", "api"]));
    let (pane, _) = pane_in(&server, "shop-fix", "api").unwrap();
    wait_for(&server.tmux, &pane, "❯");
    write(&sandbox.path("work/shop/api/main-change.txt"), "x\n");

    success(&in_work(
        &sandbox,
        &server,
        &["send", "api", "/teamwork tasks/x/"],
    ));

    wait_for(&server.tmux, &pane, "got: /teamwork tasks/x/");
    write(&sandbox.path(&tree("api/work-change.txt")), "x\n");
    let output = in_work(&sandbox, &server, &["send", "api", "/teamwork tasks/y/"]);
    assert_eq!(output.status.code(), Some(5), "{output:?}");
}

#[test]
fn sc234_sync_a_work() {
    let sandbox = fixture(&[service("api", "api")], &["api"], &[]);
    let server = TmuxServer::new();
    success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));
    push_upstream(&sandbox, "api", "one.txt");

    let output = success(&run(&sandbox, &server, &["work", "sync", "fix"]));

    assert!(
        output.contains("api: HEAD = origin/main · 1 new commit"),
        "{output}"
    );
    assert!(sandbox.path(&tree("api/one.txt")).is_file());
    commit(&sandbox, &tree("api"), "own.txt");
    push_upstream(&sandbox, "api", "two.txt");
    let head = git(&sandbox, &tree("api"), &["rev-parse", "HEAD"]);
    let (code, text) = failure(&run(&sandbox, &server, &["work", "sync", "fix"]));
    assert_eq!(code, 1);
    assert!(
        text.contains(
            "api: git merge --ff-only origin/main failed: fatal: Not possible to fast-forward, aborting. Nothing changed."
        ),
        "{text}"
    );
    assert_eq!(git(&sandbox, &tree("api"), &["rev-parse", "HEAD"]), head);
    let merged = success(&run(&sandbox, &server, &["work", "sync", "fix", "--merge"]));
    assert!(
        merged.contains("api: HEAD has origin/main and 2 commits of its own"),
        "{merged}"
    );
    let parents = git(
        &sandbox,
        &tree("api"),
        &["rev-list", "--parents", "-n", "1", "HEAD"],
    );
    assert_eq!(
        parents.split_whitespace().count(),
        3,
        "a merge commit: {parents}"
    );
    let log = read(&sandbox.path("work/shop/.loopness/works/fix/state/loop.log"));
    for line in [
        "work sync api: HEAD = origin/main · 1 new commit",
        "work sync api: git merge --ff-only origin/main failed",
        "work sync api: HEAD has origin/main and 2 commits of its own",
    ] {
        assert!(log.contains(line), "{line}: {log}");
    }
    // The 2 sides change the same line: the merge stops with a conflict.
    write(&sandbox.path(&tree("api/README.md")), "work side\n");
    sandbox.git(
        &tree("api"),
        &["commit", "--quiet", "--all", "-m", "work side"],
    );
    push_upstream(&sandbox, "api", "README.md");
    let (code, text) = failure(&run(&sandbox, &server, &["work", "sync", "fix", "--merge"]));
    assert_eq!(code, 1);
    assert!(
        text.contains("api: git merge origin/main stopped with conflicts in README.md"),
        "{text}"
    );
}

#[test]
fn sc235_close_a_work() {
    let sandbox = fixture(
        &[service("api", "api"), service("web", "web")],
        &["api", "web"],
        &[],
    );
    let server = TmuxServer::new();
    success(&run(
        &sandbox,
        &server,
        &["work", "open", "fix", "api", "web"],
    ));
    success(&run(&sandbox, &server, &["--work", "fix", "--no-attach"]));
    // The sync moves the branch of api past the local `main`: its commits are on origin only.
    push_upstream(&sandbox, "api", "one.txt");
    success(&run(&sandbox, &server, &["work", "sync", "fix", "api"]));
    write(&sandbox.path(&tree("web/draft.txt")), "draft\n");

    let (code, text) = failure(&run(&sandbox, &server, &["work", "close", "fix"]));

    assert_eq!(code, 1);
    assert!(text.contains("The session shop-fix stopped."), "{text}");
    assert!(!sessions(&server).contains(&"shop-fix".to_string()));
    assert!(text.contains("worktree removed: api"), "{text}");
    assert!(!sandbox.path(&tree("api")).exists());
    assert_eq!(
        git(&sandbox, "work/shop/api", &["branch", "--list", "work/fix"]),
        ""
    );
    assert!(
        text.contains("worktree kept: web: 1 file not committed (draft.txt)"),
        "{text}"
    );
    assert!(sandbox.path(&tree("web")).is_dir());
    assert!(sandbox.path("work/shop/.loopness/works/fix/state").is_dir());
    sandbox.git(&tree("web"), &["add", "--all"]);
    sandbox.git(&tree("web"), &["commit", "--quiet", "-m", "draft"]);
    let (code, text) = failure(&run(&sandbox, &server, &["work", "close", "fix"]));
    assert_eq!(code, 1);
    assert!(
        text.contains("1 commit only on the branch work/fix"),
        "{text}"
    );
    sandbox.git(&tree("web"), &["reset", "--quiet", "--hard", "main"]);
    let closed = success(&run(&sandbox, &server, &["work", "close", "fix"]));
    assert!(closed.contains("The work fix is closed."), "{closed}");
    assert!(!sandbox.path("work/shop/.loopness/works/fix").exists());
}

#[test]
fn sc236_remove_1_worktree() {
    let sandbox = fixture(
        &[service("api", "api"), service("web", "web")],
        &["api", "web"],
        &[],
    );
    let server = TmuxServer::new();
    sessions_of_fix(&sandbox, &server);
    success(&in_work(&sandbox, &server, &["pane", "open", "api", "web"]));
    write(&sandbox.path(&tree("api/draft.txt")), "draft\n");

    let (code, text) = failure(&run(&sandbox, &server, &["work", "remove", "fix", "api"]));

    assert_eq!(code, 1);
    assert!(text.contains("1 file not committed (draft.txt)"), "{text}");
    assert!(sandbox.path(&tree("api")).is_dir());
    std::fs::remove_file(sandbox.path(&tree("api/draft.txt"))).unwrap();
    success(&in_work(&sandbox, &server, &["reviewer", "open", "api"]));
    let (code, text) = failure(&run(&sandbox, &server, &["work", "remove", "fix", "api"]));
    assert_eq!(code, 1);
    assert!(
        text.contains("a review runs now (codereview-api)"),
        "{text}"
    );
    success(&in_work(
        &sandbox,
        &server,
        &["reviewer", "close", "codereview-api", "--force"],
    ));
    commit(&sandbox, &tree("api"), "own.txt");
    let output = success(&run(&sandbox, &server, &["work", "remove", "fix", "api"]));
    assert!(
        output.contains("1 commit only on the branch work/fix"),
        "{output}"
    );
    assert!(!sandbox.path(&tree("api")).exists());
    assert!(pane_in(&server, "shop-fix", "api").is_none());
    assert!(pane_in(&server, "shop-fix", "web").is_some());
    assert_eq!(
        git(&sandbox, "work/shop/api", &["branch", "--list", "work/fix"]),
        "work/fix"
    );
}

#[test]
fn sc237_list_the_works() {
    let sandbox = fixture(&[service("api", "api")], &["api"], &[]);
    let server = TmuxServer::new();
    success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));
    success(&run(&sandbox, &server, &["work", "open", "docs"]));
    commit(&sandbox, &tree("api"), "own.txt");
    write(&sandbox.path(&tree("api/draft.txt")), "draft\n");

    let list = success(&run(&sandbox, &server, &["work", "list"]));
    success(&run(&sandbox, &server, &["--work", "fix", "--no-attach"]));
    let running = success(&run(&sandbox, &server, &["work", "list"]));

    assert!(
        running.contains("fix  (session shop-fix: runs)"),
        "{running}"
    );
    assert!(
        list.contains("docs  (session shop-docs: does not run)"),
        "{list}"
    );
    assert!(
        list.contains("fix  (session shop-fix: does not run)"),
        "{list}"
    );
    assert!(list.contains("  no worktree"), "{list}");
    assert!(
        list.contains(&format!(
            "  api  {}: 1 file not committed, 1 commit only on work/fix",
            sandbox.real(&tree("api")).display()
        )),
        "{list}"
    );
}

#[test]
fn sc238_a_worktree_of_the_root_repository() {
    let sandbox = fixture(
        &[service("site", ".")],
        &["."],
        &[(".loopness/.gitignore", "state/\nworks/\n")],
    );
    let server = TmuxServer::new();
    success(&run(&sandbox, &server, &["work", "open", "fix", "site"]));
    assert!(sandbox.path(&tree(".loopness/loopness.toml")).is_file());

    let info = success(&run_in(&sandbox, &server, TREE, "", "", &["info"]));

    assert!(
        info.contains(&format!("root: {}", sandbox.real("work/shop").display())),
        "{info}"
    );
    assert!(info.contains("work: fix"), "{info}");
}

#[test]
fn sc239_close_a_work_from_the_launcher() {
    let sandbox = fixture(&[service("api", "api")], &["api"], &[]);
    let server = TmuxServer::new();
    success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));
    success(&run(&sandbox, &server, &["--work", "fix", "--no-attach"]));

    let output = success(&in_work(&sandbox, &server, &["--work", "fix", "--close"]));

    assert!(output.contains("The work fix is closed."), "{output}");
    assert!(!sessions(&server).contains(&"shop-fix".to_string()));
    assert!(!sandbox.path("work/shop/.loopness/works/fix").exists());
    assert!(read(&sandbox.path("work/shop/.loopness/state/loop.log")).contains("work closed: fix"));
}

#[test]
fn sc240_close_keeps_the_work_of_a_person() {
    let sandbox = fixture(
        &[service("api", "api"), service("web", "web")],
        &["api", "web"],
        &[],
    );
    let server = TmuxServer::new();
    success(&run(
        &sandbox,
        &server,
        &["work", "open", "fix", "api", "web"],
    ));
    write(&sandbox.path(&tree("web/draft.txt")), "draft\n");
    let path = sandbox.path("work/shop/.loopness/loopness.toml");
    let config = read(&path);
    write(
        &path,
        &config.replace(
            "\n[[services]]\nname = \"web\"\npath = \"web\"\nexec = \"host\"\n",
            "",
        ),
    );
    sandbox.git(&tree("api"), &["checkout", "--quiet", "--detach"]);
    commit(&sandbox, &tree("api"), "detached.txt");

    let (code, text) = failure(&run(&sandbox, &server, &["work", "close", "fix"]));

    assert_eq!(code, 1);
    assert_eq!(read(&sandbox.path(&tree("web/draft.txt"))), "draft\n");
    assert!(
        text.contains(&format!(
            "worktree kept: {}",
            sandbox.real(&tree("web")).display()
        )),
        "{text}"
    );
    assert!(sandbox.path(&tree("api/detached.txt")).is_file());
    assert!(text.contains("worktree kept: api: 1 commit"), "{text}");
}

#[test]
fn sc241_a_root_repository_with_a_nested_repository() {
    let sandbox = fixture(
        &[service("site", "."), service("api", "api")],
        &["api"],
        &[
            (".loopness/.gitignore", "state/\nworks/\n"),
            (".gitignore", "api/\n"),
        ],
    );
    // The root repository, after the nested repository of api.
    sandbox.git("work/shop", &["init", "--quiet", "-b", "main"]);
    sandbox.git("work/shop", &["add", "--all"]);
    sandbox.git("work/shop", &["commit", "--quiet", "-m", "root"]);
    let server = TmuxServer::new();
    success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));

    let (code, text) = failure(&run_in(
        &sandbox,
        &server,
        "work/shop",
        "fix",
        "",
        &["where", "site"],
    ));

    assert_eq!(code, 2);
    assert!(
        text.contains("the work fix has no worktree of site"),
        "{text}"
    );
    // A link to the worktree of api is not a second worktree.
    std::os::unix::fs::symlink("api", sandbox.path(&tree("link"))).unwrap();
    let list = success(&run(&sandbox, &server, &["work", "list"]));
    let rows: Vec<&str> = list.lines().filter(|line| line.starts_with("  ")).collect();
    assert_eq!(rows.len(), 1, "{list}");
    assert!(rows[0].starts_with("  api  "), "{list}");
    let closed = success(&run(&sandbox, &server, &["work", "close", "fix"]));
    assert!(closed.contains("The work fix is closed."), "{closed}");
    // The lock file has a managed file of each service and 1 of no service. No branch has them.
    write(
        &sandbox.path("work/shop/.loopness/loopness.lock"),
        "loopness = \"0.0.1\"\n\n[blocks]\n\"AGENTS.md\" = \"x\"\n\"api/AGENTS.md\" = \"x\"\n\".loopness/the-architect/AGENTS.md\" = \"x\"\n",
    );
    let output = success(&run(&sandbox, &server, &["work", "open", "root", "site"]));
    assert!(
        output.contains("does not have 1 managed file of loopness: AGENTS.md. The agents"),
        "{output}"
    );
}

#[test]
fn sc242_a_job_of_the_main_session_while_a_work_runs() {
    let sandbox = fixture(&[service("api", "api")], &["api"], &[]);
    let server = TmuxServer::new();
    success(&run(&sandbox, &server, &["--no-attach"]));
    success(&run_in(
        &sandbox,
        &server,
        "work/shop",
        "",
        "architect",
        &["reviewer", "open", "api"],
    ));
    let (reviewer, _) = pane_in(&server, "shop", "codereview-api").expect("the reviewer");
    wait_for(&server.tmux, &reviewer, "agent=codereview-api");
    // The session of the work is newer: tmux can give a job the environment of that session.
    success(&run(&sandbox, &server, &["--work", "fix", "--no-attach"]));
    // The reviewer sent its report, and it is busy: the close waits until it is idle.
    let set = |option: &str, value: &str| {
        server.raw(&["set-option", "-p", "-t", &reviewer.0, option, value]);
    };
    set("@loopness-review-complete", "1");
    set("@loopness-state", "busy");

    let output = run_with_step(&sandbox, &server);
    assert!(output.contains("closes when it is idle"), "{output}");
    set("@loopness-state", "idle");

    let start = std::time::Instant::now();
    while pane_in(&server, "shop", "codereview-api").is_some() {
        assert!(
            start.elapsed() < std::time::Duration::from_secs(15),
            "the job did not close the reviewer of the main session"
        );
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

/// `loopness reviewer close codereview-api` as the Architect of the main session, with a short step of
/// the scheduled close.
fn run_with_step(sandbox: &Sandbox, server: &TmuxServer) -> String {
    let output = process::output(
        sandbox
            .command(env!("CARGO_BIN_EXE_loopness"))
            .current_dir(sandbox.path("work/shop"))
            .env("LOOPNESS_TMUX_SOCKET", &server.name)
            .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
            .env("LOOPNESS_REVIEW_CLOSE_STEP", "0.2")
            .env("LOOPNESS_AGENT", "architect")
            .args(["reviewer", "close", "codereview-api"])
            .stdin(Stdio::null()),
    )
    .expect("run loopness");
    success(&output)
}

#[test]
fn sc243_a_session_of_a_different_project() {
    let sandbox = fixture(&[service("api", "api")], &["api"], &[]);
    sandbox.project("shop-api", &[]);
    write(
        &sandbox.path("work/shop-api/.loopness/state/initialized"),
        "",
    );
    let server = TmuxServer::new();
    success(&run_in(
        &sandbox,
        &server,
        "work/shop-api",
        "",
        "",
        &["--no-attach"],
    ));
    success(&run(&sandbox, &server, &["work", "open", "api"]));

    success(&run(&sandbox, &server, &["work", "close", "api"]));
    let list = success(&run(&sandbox, &server, &["work", "open", "api"]))
        + &success(&run(&sandbox, &server, &["work", "list"]));

    assert!(sessions(&server).contains(&"shop-api".to_string()));
    assert!(
        list.contains("api  (session shop-api: does not run)"),
        "{list}"
    );
    let (code, text) = failure(&run(&sandbox, &server, &["--work", "api", "--no-attach"]));
    assert_eq!(code, 2);
    assert!(
        text.contains("the session shop-api is the session of a different project"),
        "{text}"
    );
}

#[test]
fn sc244_the_close_button_of_the_architect_of_a_work() {
    let version = server_version();
    if !loopness::detect::program::version_at_least(&version, "3.7") {
        eprintln!("note: tmux {version} is older than 3.7, so this test checks nothing");
        return;
    }
    let sandbox = fixture(&[service("api", "api")], &["api"], &[]);
    let server = TmuxServer::new();
    sessions_of_fix(&sandbox, &server);
    success(&in_work(&sandbox, &server, &["board", "pane", "close"]));
    let terminal = common::Terminal::attach(&server, "shop-fix", 200, 50);
    let text = server.raw(&[
        "list-panes",
        "-t",
        "=shop-fix:agents",
        "-F",
        "#{pane_left}\t#{pane_top}\t#{@loopness-agent}",
    ]);
    let line = text
        .lines()
        .find(|line| line.ends_with("\tarchitect"))
        .expect("the Architect");
    let parts: Vec<usize> = line
        .split('\t')
        .take(2)
        .map(|part| part.parse().unwrap())
        .collect();

    // The close button is 5 cells after the left edge, in the title line above the pane.
    terminal.click(parts[0] + 5, parts[1]);

    terminal.wait_for("Close the full session shop-fix?");
    terminal.click_text(" Yes ", "Yes");
    let start = std::time::Instant::now();
    loop {
        let log =
            std::fs::read_to_string(sandbox.path("work/shop/.loopness/works/fix/state/loop.log"))
                .unwrap_or_default();
        if log.contains("the session shop-fix stopped with the close button of the Architect") {
            break;
        }
        assert!(
            start.elapsed() < std::time::Duration::from_secs(10),
            "no log line: {log}"
        );
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    assert!(!sessions(&server).contains(&"shop-fix".to_string()));
}

/// The version of the installed tmux.
fn server_version() -> String {
    let output =
        process::output(std::process::Command::new("tmux").arg("-V")).expect("run tmux -V");
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .trim_start_matches("tmux ")
        .to_string()
}

#[test]
fn sc245_the_git_state_of_a_worktree() {
    let sandbox = fixture(&[service("api", "api")], &["api"], &[]);
    let server = TmuxServer::new();
    success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));
    commit(&sandbox, &tree("api"), "own.txt");
    push_upstream(&sandbox, "api", "one.txt");
    sandbox.git("work/shop/api", &["fetch", "--quiet", "origin"]);
    write(&sandbox.path(&tree("api/draft.txt")), "draft\n");
    let root = sandbox.real("work/shop");
    let config = loopness::config::load(&root).unwrap();
    let project = loopness::session::Project::new(root, config, Some("fix".to_string()));

    let states = loopness::board::git::worktree_states(&project, &Default::default());

    let api = &states["api"];
    assert_eq!(api.branches, vec![Some((1, 1))]);
    assert_eq!(api.files, Some(1));
    let main = loopness::session::Project::new(project.root.clone(), project.config.clone(), None);
    assert!(loopness::board::git::worktree_states(&main, &Default::default()).is_empty());
}

#[test]
fn sc248_the_events_of_a_sync() {
    let sandbox = fixture(&[service("api", "api")], &["api"], &[]);
    let server = TmuxServer::new();
    success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));
    push_upstream(&sandbox, "api", "one.txt");

    let output = success(&events(&sandbox, &server, "fix"));

    let events: Vec<serde_json::Value> = output
        .lines()
        .map(|line| serde_json::from_str(line).unwrap_or_else(|_| panic!("not JSON: {line}")))
        .collect();
    assert_eq!(events[0]["event"], "start");
    assert_eq!(events[0]["worktrees"], serde_json::json!(["api"]));
    assert!(
        events.iter().any(|event| event["event"] == "progress"
            && event["worktree"] == "api"
            && event["step"]
                .as_str()
                .is_some_and(|step| step.starts_with("fetch"))),
        "{output}"
    );
    // The reader of the error output of git turns its progress lines into steps.
    assert!(
        events.iter().any(|event| event["step"]
            .as_str()
            .is_some_and(|step| step.starts_with("fetch: ") && step.ends_with('%'))),
        "{output}"
    );
    // The fetch is the part 0.02 to 0.6 of the bar, and `Counting objects` ends at 0.2 of it.
    let counted = events
        .iter()
        .find(|event| event["step"] == "fetch: counting objects 100%")
        .expect("the end of the phase `Counting objects`");
    let part = counted["part"].as_f64().unwrap();
    assert!((part - 0.136).abs() < 1e-9, "{part}");
    let done = events
        .iter()
        .find(|event| event["event"] == "done")
        .expect("done");
    assert_eq!(done["ok"], true);
    assert_eq!(done["text"], "HEAD = origin/main · 1 new commit");
    assert_eq!(done["moved"], 1);
    assert_eq!(events.last().unwrap()["event"], "end");
    assert_eq!(events.last().unwrap()["ok"], true);
    use loopness::ui::sync::{fetch_part, fetch_phase};
    assert_eq!(
        fetch_phase("remote: Counting objects:  50% (5/10)"),
        Some(("Counting objects".to_string(), 50))
    );
    // The part of the fetch: `Counting objects` goes from 0.1 to 0.2, so 50% of it is 0.15.
    let part = fetch_part("Counting objects", 50).expect("a phase of git");
    assert!((part - 0.15).abs() < 1e-9, "{part}");
    assert_eq!(fetch_part("Writing objects", 50), None);
    assert_eq!(fetch_phase("remote: Enumerating objects: 10, done."), None);
    assert_eq!(
        fetch_phase(" * branch            main       -> FETCH_HEAD"),
        None
    );
}

/// The left edge and the width of the board pane of the session `session`.
fn board_geometry(server: &TmuxServer, session: &str) -> (usize, usize) {
    let text = server.raw(&[
        "list-panes",
        "-s",
        "-t",
        &format!("={session}"),
        "-F",
        "#{@loopness-board}\t#{pane_left}\t#{pane_width}",
    ]);
    let line = text
        .lines()
        .find(|line| line.starts_with("1\t"))
        .expect("the board pane");
    let parts: Vec<usize> = line
        .split('\t')
        .skip(1)
        .map(|part| part.parse().unwrap())
        .collect();
    (parts[0], parts[1])
}

/// The work `fix` with the worktree of `api`, its session, and a terminal that shows it. The board
/// shows the worktree row.
fn work_terminal(behind: bool) -> (Sandbox, TmuxServer, common::Terminal) {
    let sandbox = fixture(&[service("api", "api")], &["api"], &[]);
    if !behind {
        // A commit of the local `main` that origin does not have: the branch of the work starts
        // from it.
        commit(&sandbox, "work/shop/api", "local.txt");
    }
    let server = TmuxServer::new();
    success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));
    if behind {
        push_upstream(&sandbox, "api", "one.txt");
    }
    success(&run(&sandbox, &server, &["--work", "fix", "--no-attach"]));
    // 70 rows: with 2 more panes (SC320), the board pane keeps room for each line of `api` in its
    // service box (the half of the pane).
    let terminal = common::Terminal::attach(&server, "shop-fix", 200, 70);
    terminal.wait_for("tree/api");
    (sandbox, server, terminal)
}

#[test]
fn sc251_the_magenta_cell_in_the_board() {
    let (sandbox, server, terminal) = work_terminal(true);
    let (left, width) = board_geometry(&server, "shop-fix");
    let (_, row) = terminal.find_in("▇ api", "api");

    terminal.click(left + loopness::board::frame::sync_column(width), row);

    terminal.wait_for("WORK SYNC  api");
    terminal.keys(&["y"]);
    terminal.wait_for("1 of 1 worktrees are at origin/main");
    terminal.keys(&["Enter"]);
    terminal.wait_gone("WORK SYNC  api");
    terminal.wait_for("api: the worktree is at origin/main.");
    assert_eq!(
        git(&sandbox, &tree("api"), &["rev-parse", "HEAD"]),
        git(&sandbox, &tree("api"), &["rev-parse", "origin/main"])
    );
}

#[test]
fn sc252_the_red_cell_in_the_board() {
    let (sandbox, server, terminal) = work_terminal(false);
    let (left, width) = board_geometry(&server, "shop-fix");
    let (_, row) = terminal.find_in("tree/api", "tree/api");

    terminal.click(left + loopness::board::frame::sync_column(width), row);

    terminal.wait_for("CLOSE WORKTREE  api");
    terminal.wait_for("No change: nothing of the worktree is lost.");
    terminal.keys(&["y"]);
    terminal.wait_for("worktree removed: api");
    terminal.keys(&["Enter"]);
    terminal.wait_gone("CLOSE WORKTREE  api");
    terminal.wait_for("api: the worktree is removed.");
    assert!(!sandbox.path(&tree("api")).exists());
    terminal.wait_gone("tree/api");
}

/// `docs/scenarios/board.md`. The board of the work `fix` gets the color of line 1 from the main
/// session of the project only, and the color of line 3 from the session of the work.
#[test]
fn sc502_each_branch_line_follows_the_pane_of_its_session() {
    use std::time::{Duration, Instant};
    let sandbox = fixture(&[service("api", "api")], &["api"], &[]);
    let server = TmuxServer::new();
    success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));
    success(&run(&sandbox, &server, &["--work", "fix", "--no-attach"]));
    // A window of 200 x 50: the service box has room for each line of `api`.
    server.raw(&[
        "resize-window",
        "-t",
        "=shop-fix:agents",
        "-x",
        "200",
        "-y",
        "50",
    ]);
    let board = board_in(&server, "shop-fix");
    // The row of the board `offset` rows below the row of `api`, with its colors.
    let row = |offset: usize| -> String {
        let plain = server.raw(&["capture-pane", "-p", "-t", &board.0]);
        let at = plain
            .lines()
            .position(|line| line.contains("▇ api"))
            .unwrap_or_else(|| panic!("no row of api:\n{plain}"));
        let colored = server.raw(&["capture-pane", "-p", "-e", "-t", &board.0]);
        colored
            .lines()
            .nth(at + offset)
            .unwrap_or_default()
            .to_string()
    };
    let until = |what: &str, done: &dyn Fn() -> bool| {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < Duration::from_secs(10), "no {what}");
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    // The board reads the panes each 2 seconds.
    let reads = || std::thread::sleep(Duration::from_secs(3));
    wait_for(&server.tmux, &board, "work/fix");

    // A session of no project with the name of the main session, and a pane of `api` in it.
    server.raw(&["new-session", "-d", "-s", "shop", "sleep", "600"]);
    server.raw(&["set-option", "-p", "-t", "=shop:", "@loopness-agent", "api"]);
    reads();
    let line = row(1);
    assert!(
        line.contains("main") && !line.contains("38;5;136"),
        "{line:?}"
    );
    server.raw(&["kill-session", "-t", "=shop"]);

    // The main session with a live pane of `api`, and no pane of `api` in the work.
    success(&run(&sandbox, &server, &["--no-attach"]));
    success(&run_in(
        &sandbox,
        &server,
        "work/shop",
        "",
        "architect",
        &["pane", "open", "api"],
    ));
    until("a dark yellow line 1", &|| row(1).contains("38;5;136"));
    let tree = row(3);
    assert!(
        tree.contains("work/fix") && !tree.contains("38;5;28"),
        "{tree:?}"
    );
    // A pane that waits for a person is a live pane.
    let (api, _) = pane_in(&server, "shop", "api").expect("the pane of api");
    server.raw(&["set-option", "-p", "-t", &api.0, "@loopness-waiting", "1"]);
    reads();
    assert!(row(1).contains("38;5;136"), "{:?}", row(1));
}

/// SC585 of `docs/scenarios/board.md`: the ship loop does not run in a work.
#[test]
fn sc585_a_ship_task_in_the_board_of_a_work() {
    let sandbox = fixture(&[service("api", "api")], &["api"], &[]);
    let config = sandbox.path("work/shop/.loopness/loopness.toml");
    let text: String = common::read(&config)
        .lines()
        .filter(|line| !line.starts_with("ship = "))
        .map(|line| format!("{line}\n").replace("[git]\n", "[git]\nship = \"auto\"\n"))
        .collect();
    assert!(text.contains("ship = \"auto\""), "{text}");
    common::write(&config, &text);
    let server = TmuxServer::new();
    success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));
    success(&run(&sandbox, &server, &["--work", "fix", "--no-attach"]));

    let args = ["board", "add", "api", "One", "-s", "ship"];
    success(&in_work(&sandbox, &server, &args));

    let screen = wait_for(&server.tmux, &board_in(&server, "shop-fix"), "WAITS (1)");
    assert!(screen.contains(" your commit"), "{screen}");
    assert!(!screen.contains("the ship dispatch"), "{screen}");
}

/// `docs/scenarios/board.md`. `loopness board show` in a pane of the work `fix` gets the color of
/// line 1 from the main session, not from the session of the work.
#[test]
fn sc502_board_show_in_a_work() {
    let sandbox = fixture(&[service("api", "api")], &["api"], &[]);
    let server = TmuxServer::new();
    success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));
    success(&run(&sandbox, &server, &["--work", "fix", "--no-attach"]));
    // A live pane of `api` in the session of the work only: the main session does not run.
    success(&in_work(&sandbox, &server, &["pane", "open", "api"]));
    let extra = [
        format!("LOOPNESS_TMUX_SOCKET={}", server.name),
        "LOOPNESS_TMUX_CONFIG=/dev/null".to_string(),
        "LOOPNESS_VERSION_CHECK=0".to_string(),
        "LOOPNESS_WORK=fix".to_string(),
        "LOOPNESS_AGENT=architect".to_string(),
    ];

    // A terminal: `board show` paints its colors.
    let pane = sandbox.terminal_with(&server, "work/shop", &extra, &["board", "show"]);

    wait_for(&server.tmux, &pane, "exit=0");
    let colored = server.raw(&["capture-pane", "-p", "-e", "-S", "-", "-t", &pane.0]);
    let plain = server.raw(&["capture-pane", "-p", "-S", "-", "-t", &pane.0]);
    let at = plain
        .lines()
        .position(|line| line.contains(" api "))
        .unwrap_or_else(|| panic!("no row of api:\n{plain}"));
    assert!(
        plain
            .lines()
            .nth(at + 1)
            .is_some_and(|line| line.contains("main")),
        "{plain}"
    );
    let line = colored.lines().nth(at + 1).unwrap_or_default();
    assert!(!line.contains("38;5;136"), "line 1 is grey: {line:?}");
}

#[test]
fn sc253_the_sync_at_the_start_of_a_work() {
    let sandbox = fixture(&[service("api", "api")], &["api"], &[]);
    sandbox.link("stty");
    let server = TmuxServer::new();
    success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));
    push_upstream(&sandbox, "api", "one.txt");
    // The private tmux server of the test, also for loopness in the terminal.
    let mut env = vec![
        format!("LOOPNESS_TMUX_SOCKET={}", server.name),
        "LOOPNESS_TMUX_CONFIG=/dev/null".to_string(),
        "LOOPNESS_VERSION_CHECK=0".to_string(),
    ];
    let start = ["--work", "fix", "--no-attach"];

    let pane = sandbox.terminal_with(&server, "work/shop", &env, &start);

    wait_for(
        &server.tmux,
        &pane,
        "Bring the worktree forward to origin/main now?   Enter yes   n no",
    );
    server.raw(&["send-keys", "-t", &pane.0, "y", "Enter"]);
    wait_for(&server.tmux, &pane, "1 of 1 worktrees are at origin/main");
    let screen = wait_for(&server.tmux, &pane, "exit=0");
    // The live view starts below the question: the question stays on the screen.
    assert!(screen.contains("origin/main now?   yes"), "{screen}");
    assert!(sessions(&server).contains(&"shop-fix".to_string()));
    assert_eq!(
        git(&sandbox, &tree("api"), &["rev-parse", "HEAD"]),
        git(&sandbox, &tree("api"), &["rev-parse", "origin/main"])
    );
    // With the switch off: no question.
    success(&run(&sandbox, &server, &["--work", "fix", "--stop"]));
    server.raw(&["kill-session", "-t", "=loopness"]);
    push_upstream(&sandbox, "api", "two.txt");
    env.push("LOOPNESS_WORK_SYNC_AT_START=0".to_string());
    let pane = sandbox.terminal_with(&server, "work/shop", &env, &start);
    let screen = wait_for(&server.tmux, &pane, "exit=0");
    assert!(!screen.contains("Bring the worktree"), "{screen}");
    env.pop();
    // A terminal that cannot show the question: the start goes on with no sync.
    success(&run(&sandbox, &server, &["--work", "fix", "--stop"]));
    server.raw(&["kill-session", "-t", "=loopness"]);
    env.push("TERM=dumb".to_string());
    let pane = sandbox.terminal_with(&server, "work/shop", &env, &start);
    let screen = wait_for(&server.tmux, &pane, "exit=0");
    assert!(!screen.contains("Bring the worktree"), "{screen}");
    env.pop();
    // With an output that is not the terminal: no question, so the start waits for no answer.
    success(&run(&sandbox, &server, &["--work", "fix", "--stop"]));
    server.raw(&["kill-session", "-t", "=loopness"]);
    let to_file = [&start[..], &["> start.txt"]].concat();
    let pane = sandbox.terminal_with(&server, "work/shop", &env, &to_file);
    wait_for(&server.tmux, &pane, "exit=0");
    let output = read(&sandbox.path("work/shop/start.txt"));
    assert!(!output.contains("Bring the worktree"), "{output}");
    // In a terminal of 80 columns, a sync that fails: its end line is wider than the terminal.
    success(&run(&sandbox, &server, &["--work", "fix", "--stop"]));
    server.raw(&["kill-session", "-t", "=loopness"]);
    commit(&sandbox, &tree("api"), "own.txt");
    let pane = sandbox.terminal_with(&server, "work/shop", &env, &start);
    wait_for(&server.tmux, &pane, "Enter yes   n no");
    server.raw(&["send-keys", "-t", &pane.0, "y", "Enter"]);
    let screen = wait_for(&server.tmux, &pane, "exit=0");
    let rows = screen.lines().filter(|line| line.contains("100%")).count();
    assert_eq!(rows, 1, "each row of the view 1 time: {screen}");
    // An attach has no banner, but the question before it has one (SC383).
    success(&run(&sandbox, &server, &["--work", "fix", "--stop"]));
    server.raw(&["kill-session", "-t", "=loopness"]);
    let pane = sandbox.terminal_with(&server, "work/shop", &env, &["--work", "fix"]);
    let screen = wait_for(&server.tmux, &pane, "Enter yes   n no");
    assert!(screen.contains(" · work sync\n"), "{screen}");
}

#[test]
fn sc262_a_sync_during_an_other_fetch() {
    let sandbox = fixture(&[service("api", "api")], &["api"], &[]);
    let server = TmuxServer::new();
    success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));
    push_upstream(&sandbox, "api", "one.txt");
    // An other fetch holds the lock of the ref `origin/main` for 1 second.
    let lock = sandbox.path("work/shop/api/.git/refs/remotes/origin/main.lock");
    std::fs::create_dir_all(lock.parent().unwrap()).unwrap();
    std::fs::write(&lock, "").unwrap();
    let held = lock.clone();
    let release = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(1));
        std::fs::remove_file(held).unwrap();
    });

    let output = run(&sandbox, &server, &["work", "sync", "fix", "api"]);
    release.join().unwrap();

    let output = success(&output);
    assert!(
        output.contains("api: HEAD = origin/main · 1 new commit"),
        "{output}"
    );
    assert!(sandbox.path(&tree("api/one.txt")).is_file());
}

#[test]
fn sc254_a_fetch_that_waits() {
    let sandbox = fixture(&[service("api", "api")], &["api"], &[]);
    let server = TmuxServer::new();
    success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));
    // An ssh remote, and an ssh program that waits.
    sandbox.git(
        "work/shop/api",
        &["remote", "set-url", "origin", "ssh://git.invalid/api.git"],
    );
    // loopness stops the process group of git with the program `kill`.
    sandbox.link("kill");
    let pid = sandbox.path("ssh.pid");
    sandbox.recorder(
        "ssh",
        &format!("echo $$ > '{}'\nexec /bin/sleep 600", pid.display()),
    );
    let start = std::time::Instant::now();

    let output = process::output(
        sandbox
            .command(env!("CARGO_BIN_EXE_loopness"))
            .current_dir(sandbox.path("work/shop"))
            .env("LOOPNESS_TMUX_SOCKET", &server.name)
            .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
            .env("LOOPNESS_FETCH_TIMEOUT", "2")
            .env(PROGRAM.0, PROGRAM.1)
            .args(["work", "sync", "fix", "--events"])
            .stdin(Stdio::null()),
    )
    .expect("run loopness");

    assert!(start.elapsed() < std::time::Duration::from_secs(20));
    let text = String::from_utf8_lossy(&output.stdout);
    let done: serde_json::Value = text
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .find(|event: &serde_json::Value| event["event"] == "done")
        .unwrap_or_else(|| panic!("no done event: {text}"));
    assert_eq!(done["ok"], false);
    let result = done["text"].as_str().unwrap();
    assert!(
        result.contains("no answer in 2 seconds") && result.contains("Nothing changed."),
        "{result}"
    );
    let calls = sandbox.calls("ssh");
    assert!(
        calls.iter().any(|call| call.contains("BatchMode=yes")),
        "{calls:?}"
    );
    // A fetch with no lock gets no second try.
    assert_eq!(calls.len(), 1, "{calls:?}");
    let pid = read(&pid);
    // The process goes after the signal: its new parent collects it a moment later.
    let alive = || {
        process::status(
            std::process::Command::new("kill")
                .args(["-0", pid.trim()])
                .stderr(Stdio::null()),
        )
        .unwrap()
        .success()
    };
    let start = std::time::Instant::now();
    while alive() && start.elapsed() < std::time::Duration::from_secs(5) {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(!alive(), "the ssh process {} is stopped", pid.trim());
}

#[test]
fn sc281_a_cli_change_in_a_work() {
    let sandbox = fixture(&[service("api", "api")], &["api"], &[]);
    let server = TmuxServer::new();
    success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));
    let rules = ".codex/rules/loopness.rules";
    let in_tree = sandbox.path(&tree(&format!("api/{rules}")));
    assert!(!in_tree.exists());

    let output = success(&run(&sandbox, &server, &["model", "api", "--cli", "codex"]));

    assert!(sandbox.path(&format!("work/shop/api/{rules}")).is_file());
    assert!(in_tree.is_file(), "{output}");
    assert!(
        output.contains(&format!("cli file: api/{rules}"))
            && output.contains(&format!("cli file: .loopness/works/fix/tree/api/{rules}")),
        "{output}"
    );
    std::fs::remove_file(&in_tree).unwrap();
    success(&run(&sandbox, &server, &["update"]));
    assert!(in_tree.is_file(), "update writes it again");
}

#[test]
fn sc306_the_edges_of_work_open() {
    let sandbox = fixture(
        &[
            Service {
                name: "api",
                path: "api",
                extra: "work_copy = [\"conf\", \"web/page.txt\", \"missing\"]\n",
            },
            service("web", "api/web"),
            service("ext", "ext"),
        ],
        &["api"],
        &[("api/web/page.txt", "page\n")],
    );
    // `ext` is a link to a repository outside the project.
    std::fs::create_dir_all(sandbox.path("outside")).unwrap();
    sandbox.git("outside", &["init", "--quiet", "-b", "main"]);
    std::os::unix::fs::symlink(sandbox.path("outside"), sandbox.path("work/shop/ext")).unwrap();
    let server = TmuxServer::new();
    let refuses = |args: &[&str], text: &str| {
        let (code, output) = failure(&run(&sandbox, &server, args));
        assert_eq!(code, 2, "{args:?}: {output}");
        assert!(output.contains(text), "{args:?}: {output}");
    };

    refuses(&["work", "close", "fix"], "no work `fix`. The works: none");
    let output = success(&run(&sandbox, &server, &["work", "list"]));
    assert!(
        output.contains("No work. `loopness work open NAME` makes one."),
        "{output}"
    );
    refuses(
        &["work", "open", "fix", "nope"],
        "no service `nope`. The services: api, web, ext",
    );
    refuses(&["work", "open", "fix", "ext"], "is not in the project");
    write(&sandbox.path(&tree("api/old.txt")), "old\n");
    refuses(&["work", "open", "fix", "api"], "is not a worktree of");
    std::fs::remove_dir_all(sandbox.path(TREE)).unwrap();

    // 2 services of 1 repository, 2 files that are not committed, and the copies: a folder, a file
    // that the worktree has from git, and a file that does not exist.
    write(&sandbox.path("work/shop/api/notes.txt"), "notes\n");
    write(&sandbox.path("work/shop/api/web/page.txt"), "changed\n");
    write(&sandbox.path("work/shop/api/conf/a.txt"), "a\n");
    write(&sandbox.path("work/shop/api/conf/sub/b.txt"), "b\n");
    let output = success(&run(
        &sandbox,
        &server,
        &["work", "open", "fix", "api", "web"],
    ));
    assert!(output.contains("worktree made: api, web"), "{output}");
    assert!(
        output.contains(
            "api, web: the main folder has 3 uncommitted files that the worktree does not have"
        ),
        "{output}"
    );
    assert!(
        output.contains("api: copied conf from the main folder"),
        "{output}"
    );
    assert!(!output.contains("copied web/page.txt"), "{output}");
    assert_eq!(read(&sandbox.path(&tree("api/web/page.txt"))), "page\n");
    assert_eq!(read(&sandbox.path(&tree("api/conf/sub/b.txt"))), "b\n");
    refuses(&["work", "close", "nope"], "no work `nope`. The works: fix");
}

#[test]
fn sc334_a_file_to_copy_that_loopness_cannot_read() {
    let sandbox = fixture(
        &[Service {
            name: "api",
            path: "api",
            extra: "cli = \"codex\"\nwork_copy = [\"secret.txt\"]\n",
        }],
        &["api"],
        &[],
    );
    let server = TmuxServer::new();
    let secret = sandbox.path("work/shop/api/secret.txt");
    write(&secret, "secret\n");
    let mode = Mode::set(&secret, 0o000, 0o644);
    let output = success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));
    drop(mode);
    assert!(
        output.contains("api: cannot copy secret.txt from the main folder: "),
        "{output}"
    );
    // The work is complete: the files of the agents and the line of the loop log.
    assert!(!sandbox.path(&tree("api/secret.txt")).exists());
    assert!(
        sandbox
            .path(&tree("api/.codex/rules/loopness.rules"))
            .is_file()
    );
    let log = read(&sandbox.path("work/shop/.loopness/works/fix/state/loop.log"));
    assert!(log.contains("work fix: worktree of api"), "{log}");
}

#[test]
fn sc307_the_git_edges_of_work_open() {
    let sandbox = fixture(
        &[Service {
            name: "api",
            path: "api",
            extra: "cli = \"codex\"\n",
        }],
        &["api"],
        &[],
    );
    let server = TmuxServer::new();
    let open = || run(&sandbox, &server, &["work", "open", "fix", "api"]);
    let close = || success(&run(&sandbox, &server, &["work", "close", "fix"]));
    let refused = |text: &str| {
        let (code, output) = failure(&open());
        assert_eq!(code, 2, "{output}");
        assert!(output.contains(text), "{output}");
    };

    // The branch of the work exists: the worktree continues it.
    sandbox.git("work/shop/api", &["branch", "work/fix"]);
    let output = success(&open());
    assert!(
        output.contains("the branch work/fix exists: the worktree continues it"),
        "{output}"
    );
    close();
    // The main folder has the branch of the work: git cannot make a worktree of it.
    sandbox.git("work/shop/api", &["checkout", "--quiet", "-b", "work/fix"]);
    refused("api: git worktree add");
    sandbox.git("work/shop/api", &["checkout", "--quiet", "main"]);
    sandbox.git("work/shop/api", &["branch", "--quiet", "-D", "work/fix"]);
    std::fs::remove_dir_all(sandbox.path("work/shop/.loopness/works/fix")).unwrap();
    // A main folder with no branch: the new branch starts from its HEAD.
    sandbox.git("work/shop/api", &["checkout", "--quiet", "--detach"]);
    let output = success(&open());
    assert!(output.contains("new branch work/fix from HEAD"), "{output}");
    close();
    sandbox.git("work/shop/api", &["checkout", "--quiet", "main"]);
    // A file in the place of the worktree: git cannot make it. git makes the branch first, and it
    // stays: the next steps start with no branch of the work.
    write(&sandbox.path(&tree("api")), "a file\n");
    refused("api: git worktree add");
    std::fs::remove_dir_all(sandbox.path("work/shop/.loopness/works/fix")).unwrap();
    sandbox.git("work/shop/api", &["branch", "--quiet", "-D", "work/fix"]);
    // No folder for the worktree.
    let work = sandbox.path("work/shop/.loopness/works/fix");
    std::fs::create_dir_all(work.join("state")).unwrap();
    set_mode(&work, 0o555);
    let output = open();
    set_mode(&work, 0o755);
    let (code, text) = failure(&output);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("cannot make"), "{text}");
    std::fs::remove_dir_all(&work).unwrap();
    // The files of the agents: the branch has files in the places of the rules file and of the
    // skills link, and the lock file has 4 managed files that the branch does not have.
    write(&sandbox.path("work/shop/api/.codex/rules"), "a file\n");
    write(&sandbox.path("work/shop/api/.agents"), "a file\n");
    sandbox.git("work/shop/api", &["add", "--all"]);
    sandbox.git("work/shop/api", &["commit", "--quiet", "-m", "files"]);
    write(
        &sandbox.path("work/shop/.loopness/loopness.lock"),
        "loopness = \"0.0.1\"\n\n[files]\n\"api/a.md\" = \"x\"\n\"api/b.md\" = \"x\"\n\
         \"api/c.md\" = \"x\"\n\"api/d.md\" = \"x\"\n\".loopness/the-architect/AGENTS.md\" = \"x\"\n",
    );
    let output = success(&open());
    assert!(
        output.contains("the hook files were not written"),
        "{output}"
    );
    assert!(
        output.contains("the skills links were not made"),
        "{output}"
    );
    assert!(
        output.contains(
            "does not have 4 managed files of loopness: api/a.md, api/b.md, api/c.md and 1 more"
        ),
        "{output}"
    );
}

#[test]
fn sc308_the_edges_of_close_remove_and_sync() {
    let sandbox = fixture(
        &[service("api", "api"), service("web", "web")],
        &["api", "web"],
        &[],
    );
    let server = TmuxServer::new();
    let real = loopness::detect::program::find("git").expect("git on the PATH");
    let git_with = |script: &str| {
        sandbox.fake(
            "git",
            &format!("{script}\nexec '{}' \"$@\"", real.display()),
        );
    };
    let refuses = |args: &[&str], text: &str| {
        let (code, output) = failure(&run(&sandbox, &server, args));
        assert_eq!(code, 2, "{args:?}: {output}");
        assert!(output.contains(text), "{args:?}: {output}");
    };
    success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));

    refuses(
        &["work", "remove", "fix", "web"],
        "the work fix has no worktree of web",
    );
    refuses(
        &["work", "sync", "fix", "web"],
        "the work fix has no worktree of web",
    );
    refuses(&["work", "sync", "nope"], "no work `nope`");
    let (code, output) = failure(&events(&sandbox, &server, "nope"));
    assert_eq!(code, 1, "{output}");
    assert!(output.contains("no work `nope`"), "{output}");

    // The worktree has the base already.
    let output = success(&events(&sandbox, &server, "fix"));
    assert!(output.contains("no new commits on origin/main"), "{output}");
    assert!(
        output.contains("HEAD = origin/main · no new commits"),
        "{output}"
    );
    // A worktree on a different branch.
    sandbox.git(&tree("api"), &["checkout", "--quiet", "-b", "other"]);
    let (code, output) = failure(&run(&sandbox, &server, &["work", "sync", "fix"]));
    assert_eq!(code, 1, "{output}");
    assert!(
        output.contains("the worktree is on the branch other, not work/fix. Nothing changed."),
        "{output}"
    );
    sandbox.git(&tree("api"), &["checkout", "--quiet", "work/fix"]);
    // git cannot start for the fetch.
    git_with(&format!(
        "case \"$*\" in *show-current*) '{}' \"$@\"; s=$?; /bin/rm -f \"$0\"; exit $s;; esac",
        real.display()
    ));
    let output = String::from_utf8_lossy(&events(&sandbox, &server, "fix").stdout).into_owned();
    assert!(output.contains("cannot start git"), "{output}");
    sandbox.link("git");
    // The integration flow: the base is the integration branch.
    let path = sandbox.path("work/shop/.loopness/loopness.toml");
    let config = read(&path);
    write(
        &path,
        &config.replace(
            "flow = \"trunk\"",
            "flow = \"integration\"\nintegration = \"develop\"",
        ),
    );
    let output = String::from_utf8_lossy(&events(&sandbox, &server, "fix").stdout).into_owned();
    assert!(output.contains("origin/develop"), "{output}");
    write(&path, &config);

    // The facts of the close popup: the commits of the worktree, and a service with no worktree.
    commit(&sandbox, &tree("api"), "own.txt");
    let root = sandbox.path("work/shop");
    let project =
        loopness::session::Project::new(root.clone(), loopness::config::load(&root).unwrap(), None);
    let facts = loopness::session::work::close_facts(&project, "fix", "api").unwrap();
    assert_eq!(facts.commits.len(), 1, "{:?}", facts.commits);
    let Err(error) = loopness::session::work::close_facts(&project, "fix", "web") else {
        panic!("a service with no worktree");
    };
    assert_eq!(format!("{error:#}"), "the work fix has no worktree of web");
    sandbox.git(&tree("api"), &["reset", "--quiet", "--hard", "HEAD~1"]);

    // The branch of the work is gone: the close removes the worktree, and tells it.
    sandbox.git(&tree("api"), &["checkout", "--quiet", "--detach"]);
    sandbox.git("work/shop/api", &["branch", "--quiet", "-D", "work/fix"]);
    let output = success(&run(&sandbox, &server, &["work", "close", "fix"]));
    assert!(output.contains("the branch work/fix stays"), "{output}");
    assert!(output.contains("The work fix is closed."), "{output}");

    // git cannot count the commits: the worktree stays. git cannot remove a worktree.
    success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));
    git_with("case \"$*\" in *rev-list*) exit 1;; esac");
    let (code, output) = failure(&run(&sandbox, &server, &["work", "close", "fix"]));
    assert_eq!(code, 1, "{output}");
    assert!(
        output.contains("git cannot count the commits of its HEAD"),
        "{output}"
    );
    assert!(sandbox.path(&tree("api")).is_dir(), "the worktree stays");
    git_with("case \"$*\" in *'worktree remove'*) exit 1;; esac");
    // This git gives no text, so the error has a text of loopness.
    refuses(
        &["work", "close", "fix"],
        "api: git worktree remove: git failed",
    );
    git_with("case \"$*\" in *rev-list*|*'worktree remove'*) exit 1;; esac");
    refuses(
        &["work", "remove", "fix", "api"],
        "api: git worktree remove: git failed",
    );
    git_with("case \"$*\" in *rev-list*) exit 1;; esac");
    let output = success(&run(&sandbox, &server, &["work", "remove", "fix", "api"]));
    assert!(output.contains("the branch work/fix stays in"), "{output}");
    sandbox.link("git");
    git(
        &sandbox,
        "work/shop/api",
        &["rev-parse", "--verify", "--quiet", "refs/heads/work/fix"],
    );

    // loopness cannot remove the folder of the work.
    let works = sandbox.path("work/shop/.loopness/works");
    set_mode(&works, 0o555);
    let output = run(&sandbox, &server, &["work", "close", "fix"]);
    set_mode(&works, 0o755);
    let (code, text) = failure(&output);
    assert_eq!(code, 2, "{text}");
    assert!(text.contains("cannot remove"), "{text}");

    // The sync at the start, in a terminal: a work with no worktree has no question. For 2
    // worktrees, a no, then a slow fetch.
    let env = [
        format!("LOOPNESS_TMUX_SOCKET={}", server.name),
        "LOOPNESS_TMUX_CONFIG=/dev/null".to_string(),
        "LOOPNESS_VERSION_CHECK=0".to_string(),
    ];
    let pane = sandbox.terminal_with(
        &server,
        "work/shop",
        &env,
        &["--work", "empty", "--no-attach"],
    );
    let screen = wait_for(&server.tmux, &pane, "exit=0");
    assert!(!screen.contains("Bring"), "{screen}");
    // `loopness --work NAME` makes the work, and `--stop` makes no work.
    assert!(sandbox.path("work/shop/.loopness/works/empty").is_dir());
    let output = success(&run(&sandbox, &server, &["--work", "gone", "--stop"]));
    assert!(output.contains("does not run"), "{output}");
    assert!(!sandbox.path("work/shop/.loopness/works/gone").exists());
    server.raw(&["kill-session", "-t", "=loopness"]);
    success(&run(
        &sandbox,
        &server,
        &["work", "open", "two", "api", "web"],
    ));
    sandbox.link("stty");
    let start = ["--work", "two", "--no-attach"];
    let pane = sandbox.terminal_with(&server, "work/shop", &env, &start);
    wait_for(
        &server.tmux,
        &pane,
        "Bring the 2 worktrees forward to origin/main now?   Enter yes   n no",
    );
    server.raw(&["send-keys", "-t", &pane.0, "n", "Enter"]);
    wait_for(&server.tmux, &pane, "No sync.");
    wait_for(&server.tmux, &pane, "exit=0");
    success(&run(&sandbox, &server, &["--work", "two", "--stop"]));
    server.raw(&["kill-session", "-t", "=loopness"]);
    // A slow fetch, with a phase of git that the view does not show.
    git_with(
        "case \"$*\" in *fetch*) /bin/sleep 0.3; printf 'Writing objects:  50%%\\r' >&2;; esac",
    );
    let pane = sandbox.terminal_with(&server, "work/shop", &env, &start);
    wait_for(&server.tmux, &pane, "Enter yes   n no");
    server.raw(&["send-keys", "-t", &pane.0, "y", "Enter"]);
    wait_for(&server.tmux, &pane, "exit=0");
    sandbox.link("git");
}

#[test]
fn sc313_the_ssh_command_and_the_stop_of_a_fetch() {
    let sandbox = fixture(&[service("api", "api")], &["api"], &[]);
    let server = TmuxServer::new();
    success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));
    sandbox.git(
        "work/shop/api",
        &["remote", "set-url", "origin", "ssh://git.invalid/api.git"],
    );
    let sync = |env: &[(&str, String)]| {
        let mut command = sandbox.command(env!("CARGO_BIN_EXE_loopness"));
        command
            .current_dir(sandbox.path("work/shop"))
            .env("LOOPNESS_TMUX_SOCKET", &server.name)
            .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
            .env("LOOPNESS_FETCH_TIMEOUT", "2")
            .env(PROGRAM.0, PROGRAM.1)
            .args(["work", "sync", "fix", "--events"])
            .stdin(Stdio::null());
        for (key, value) in env {
            command.env(key, value);
        }
        let output = process::output(&mut command).expect("run loopness");
        String::from_utf8_lossy(&output.stdout).into_owned()
    };

    // The ssh command of the person stays: loopness adds no BatchMode.
    sandbox.recorder("mine", "exit 1");
    let mine = sandbox.path("bin/mine").display().to_string();
    sync(&[("GIT_SSH_COMMAND", mine)]);
    let calls = sandbox.calls("mine");
    assert!(!calls.is_empty(), "the ssh command of the person ran");
    assert!(
        calls.iter().all(|call| !call.contains("BatchMode")),
        "{calls:?}"
    );

    // No `kill` program: the stop of a fetch that waits tries the signals, then stops git itself.
    let pid = sandbox.path("ssh.pid");
    sandbox.recorder(
        "ssh",
        &format!("echo $$ > '{}'\nexec /bin/sleep 600", pid.display()),
    );
    let start = std::time::Instant::now();
    let text = sync(&[]);
    // The ssh that git started stays: the test stops it before its checks.
    let _ = process::status(std::process::Command::new("kill").args(["-KILL", read(&pid).trim()]));
    assert!(start.elapsed() >= std::time::Duration::from_secs(10));
    assert!(text.contains("no answer in 2 seconds"), "{text}");
}

#[test]
fn sc320_the_popups_of_a_work_in_the_board() {
    let (sandbox, server, terminal) = work_terminal(true);
    let (left, width) = board_geometry(&server, "shop-fix");
    let sync = left + loopness::board::frame::sync_column(width);
    let (_, api) = terminal.find_in("▇ api", "api");
    let (_, row) = terminal.find_in("tree/api", "tree/api");
    let board = server
        .raw(&[
            "list-panes",
            "-s",
            "-t",
            "=shop-fix",
            "-F",
            "#{@loopness-board}\t#{pane_id}",
        ])
        .lines()
        .find_map(|line| line.strip_prefix("1\t").map(str::to_string))
        .expect("the board pane");
    // A click in the board pane with no terminal: the mouse event in the SGR form, in the cells of
    // the pane. A row of the terminal is 1 more: the title line of the pane is above it.
    let press = |x: usize, y: usize| {
        server.raw(&[
            "send-keys",
            "-t",
            &board,
            "-l",
            &format!("\x1b[<0;{};{}M", x - left, y - 1),
        ]);
    };
    let board_screen = || server.raw(&["capture-pane", "-p", "-t", &board]);

    // A click on the folder of the worktree, not on its red cell: nothing.
    terminal.click(left + 5, row);
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert!(!terminal.screen().contains("CLOSE WORKTREE"));
    // The sync popup: a second click while it shows opens no second popup, and No changes
    // nothing.
    terminal.click(sync, api);
    terminal.wait_for("WORK SYNC  api");
    // The popup shows the folder of the worktree from the project root, not its path for a person.
    terminal.wait_for(" .loopness/works/fix/tree/api · branch work/fix");
    press(sync, row);
    press(sync, api);
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert!(!terminal.screen().contains("CLOSE WORKTREE"));
    terminal.keys(&["n"]);
    terminal.wait_gone("WORK SYNC  api");
    // A sync that fails: the worktree is on a different branch.
    sandbox.git(&tree("api"), &["checkout", "--quiet", "-b", "other"]);
    terminal.click(sync, api);
    terminal.wait_for("WORK SYNC  api");
    terminal.keys(&["y"]);
    terminal.wait_for("not work/fix");
    terminal.keys(&["Enter"]);
    terminal.wait_gone("WORK SYNC  api");
    terminal.wait_for("api: the sync did not complete.");
    sandbox.git(&tree("api"), &["checkout", "--quiet", "work/fix"]);
    // The close popup: No changes nothing, and a remove that git refuses keeps the worktree.
    terminal.click(sync, row);
    terminal.wait_for("CLOSE WORKTREE  api");
    terminal.keys(&["n"]);
    terminal.wait_gone("CLOSE WORKTREE  api");
    let real = loopness::detect::program::find("git").expect("git on the PATH");
    sandbox.fake(
        "git",
        &format!(
            "case \"$*\" in *'worktree remove'*) exit 1;; esac\nexec '{}' \"$@\"",
            real.display()
        ),
    );
    terminal.click(sync, row);
    terminal.wait_for("CLOSE WORKTREE  api");
    terminal.keys(&["y"]);
    std::thread::sleep(std::time::Duration::from_millis(1000));
    terminal.keys(&["Enter"]);
    terminal.wait_gone("CLOSE WORKTREE  api");
    terminal.wait_for("api: the worktree stays.");
    sandbox.link("git");
    assert!(sandbox.path(&tree("api")).is_dir());
    // The agent of api works now, and a review of api runs: the sync popup warns.
    success(&in_work(&sandbox, &server, &["pane", "open", "api"]));
    let pane = server
        .raw(&[
            "list-panes",
            "-s",
            "-t",
            "=shop-fix",
            "-F",
            "#{@loopness-agent}\t#{pane_id}",
        ])
        .lines()
        .find_map(|line| line.strip_prefix("api\t").map(str::to_string))
        .expect("the pane of api");
    server.raw(&["set-option", "-p", "-t", &pane, "@loopness-state", "busy"]);
    success(&in_work(&sandbox, &server, &["reviewer", "open", "api"]));
    // The new panes changed the size of the board. tmux fits the old frame to the new size at
    // once, so the screen does not tell when the board knows its new size. The board reads its size
    // in each pass, and with no input it makes a pass each 2 seconds (`STATE_PERIOD`).
    std::thread::sleep(std::time::Duration::from_millis(3000));
    let (left, width) = board_geometry(&server, "shop-fix");
    let sync = left + loopness::board::frame::sync_column(width);
    let press = |x: usize, y: usize| {
        server.raw(&[
            "send-keys",
            "-t",
            &board,
            "-l",
            &format!("\x1b[<0;{};{}M", x - left, y - 1),
        ]);
    };
    // The rows from the capture of the board. A row of the terminal is 1 more, for the title line
    // of the pane, and `press` takes the row of the terminal. After a new size, the board clears
    // its screen and draws its frame again for some seconds: a capture can come between the 2.
    // Under a high load, a read of the worktrees can fail: the git thread of the board reads them
    // again in 30 seconds. Until then, the worktree row is not there, and the row of `api` is 1 row
    // lower: so the 2 rows come from the same capture.
    let start = std::time::Instant::now();
    let (api, row) = loop {
        let screen = board_screen();
        let row_of = |text: &str| screen.lines().position(|line| line.contains(text));
        if let (Some(api), Some(row)) = (row_of("▇ api"), row_of("tree/api")) {
            break (api + 2, row + 2);
        }
        assert!(start.elapsed().as_secs() < 35, "no worktree row: {screen}");
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    press(sync, api);
    terminal.wait_for("WORK SYNC  api");
    terminal.wait_for("The agent of api works now.");
    terminal.wait_for("A review of api runs now (codereview-api).");
    terminal.keys(&["n"]);
    terminal.wait_gone("WORK SYNC  api");
    // The red cell of the worktree row is at its place too: the steps below click it.
    press(sync, row);
    terminal.wait_for("CLOSE WORKTREE  api");
    terminal.keys(&["n"]);
    terminal.wait_gone("CLOSE WORKTREE  api");

    // The client goes before a popup shows: the board tells the error of tmux. With no client,
    // the board tells it.
    sandbox.tmux_before("*display-popup*", "detach-client -s =shop-fix");
    press(sync, api);
    let start = std::time::Instant::now();
    while !board_screen().contains("api: tmux display-popup failed") {
        assert!(start.elapsed().as_secs() < 10, "{}", board_screen());
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    sandbox.link("tmux");
    press(sync, row);
    let start = std::time::Instant::now();
    while !board_screen().contains("api: no tmux client for the popup") {
        assert!(start.elapsed().as_secs() < 10, "{}", board_screen());
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    // An attach or a detach can give the board a new size: the board drops a press until it draws
    // the new frame (SC335), so press again until the message shows.
    let press_until = |x: usize, y: usize, text: &str| {
        let start = std::time::Instant::now();
        loop {
            press(x, y);
            std::thread::sleep(std::time::Duration::from_millis(1000));
            if board_screen().contains(text) {
                return;
            }
            assert!(start.elapsed().as_secs() < 10, "{}", board_screen());
        }
    };
    let second = common::Terminal::attach(&server, "shop-fix", 200, 70);
    second.wait_for("tree/api");
    sandbox.tmux_before("*display-popup*", "detach-client -s =shop-fix");
    press_until(sync, row, "api: tmux display-popup failed");
    sandbox.link("tmux");
    press_until(sync, api, "api: no tmux client for the popup");
}

#[test]
fn sc361_the_errors_of_a_docker_command_on_a_worktree() {
    let sandbox = fixture(
        &[service("jobs", "jobs")],
        &["jobs"],
        &[("jobs/compose.yaml", "services: {}\n")],
    );
    let path = sandbox.path("work/shop/.loopness/loopness.toml");
    let base = read(&path);
    let with = |container: &str| {
        write(
            &path,
            &base.replacen(
                "name = \"jobs\"\npath = \"jobs\"\nexec = \"host\"",
                &format!(
                    "name = \"jobs\"\npath = \"jobs\"\nexec = \"docker-exec\"\ncontainer = \"{container}\""
                ),
                1,
            ),
        )
    };
    sandbox.fake(
        "docker",
        "case \"$*\" in\n  *gone*) printf 'Error: No such object: gone\\n' >&2; exit 1 ;;\n  \
         *short*) printf 'shop\\tjobs\\n' ;;\n  *) printf 'shop\\tjobs\\t/elsewhere\\t/elsewhere/compose.yaml\\n' ;;\nesac",
    );
    with("far");
    let server = TmuxServer::new();
    success(&run(&sandbox, &server, &["work", "open", "fix", "jobs"]));
    let exec = |container: &str| {
        with(container);
        let output = run_in(
            &sandbox,
            &server,
            "work/shop",
            "fix",
            "architect",
            &["exec", "--agent", "jobs", "--print", "pytest"],
        );
        assert!(!output.status.success());
        String::from_utf8_lossy(&output.stderr).into_owned()
    };

    // docker cannot read the container, and it gives too few labels.
    let error = exec("gone");
    assert!(
        error.contains("cannot read the container `gone`: Error: No such object: gone"),
        "{error}"
    );
    let error = exec("short");
    assert!(
        error.contains("docker inspect gave no labels for the container `short`: shop\tjobs"),
        "{error}"
    );
    // The compose folder is not in the repository of the service.
    let error = exec("far");
    assert!(
        error.contains(&format!(
            "the compose path /elsewhere of the container `far` is not in the repository {}",
            sandbox.real("work/shop/jobs").display()
        )),
        "{error}"
    );
    // The folder of the service is not in a git repository now.
    let git = sandbox.path("work/shop/jobs/.git");
    std::fs::rename(&git, sandbox.path("work/shop/jobs/.git-away")).unwrap();
    let error = exec("far");
    std::fs::rename(sandbox.path("work/shop/jobs/.git-away"), &git).unwrap();
    assert!(
        error.contains(&format!(
            "{} is not in a git repository",
            sandbox.path("work/shop/jobs").display()
        )),
        "{error}"
    );
}

/// `docs/scenarios/board.md`. With no pane of an agent in the work `fix`, the popup of the message names
/// the stop and the start of the work, not of the main session.
#[test]
fn sc604_no_pane_of_an_agent_in_a_work() {
    let sandbox = fixture(&[service("api", "api")], &["api"], &[]);
    let server = TmuxServer::new();
    success(&run(&sandbox, &server, &["work", "open", "fix", "api"]));
    sessions_of_fix(&sandbox, &server);
    let args = ["board", "add", "api", "One", "-s", "ship"];
    success(&in_work(&sandbox, &server, &args));
    let architect = || {
        let format = "#{pane_id} #{@loopness-agent}";
        let panes = server.raw(&["list-panes", "-s", "-t", "=shop-fix", "-F", format]);
        let own = panes.lines().find(|line| line.ends_with(" architect"));
        own.map(|line| line.split(' ').next().unwrap().to_string())
    };
    let pane = architect().expect("the pane of the Architect");
    server.raw(&["kill-pane", "-t", &pane]);
    commit(&sandbox, &format!("{TREE}/api"), "login.txt");
    success(&in_work(&sandbox, &server, &["board", "check"]));
    let row = "architect  1 message waits";
    wait_for(&server.tmux, &board_in(&server, "shop-fix"), row);

    let terminal = common::Terminal::attach(&server, "shop-fix", 200, 50);
    terminal.settled(&server, "shop-fix");
    terminal.click_text(row, "message");
    terminal.wait_for("Next: run `loopness --work fix --stop`, then `loopness --work fix`: the");

    success(&run(&sandbox, &server, &["--work", "fix", "--stop"]));
    success(&run(&sandbox, &server, &["--work", "fix", "--no-attach"]));
    let pane = architect().expect("the Architect is back");
    wait_for(&server.tmux, &PaneId(pane), "got: COMMITTED api: ");
}
