//! The scenarios of `docs/scenarios/board.md`. SC150 and SC151 use no tmux and no sandbox, so they
//! run on each system. The other scenarios need the sandbox and tmux 3.2 or newer.

mod common;

use loopness::board::frame::{self, Cell, ServiceRow, Services, Tasks};
use loopness::board::git::State;
use loopness::board::{Board, Item, Status};

fn item(id: &str, service: &str, title: &str, status: Status) -> Item {
    Item {
        id: id.to_string(),
        service: service.to_string(),
        title: title.to_string(),
        desc: String::new(),
        status,
        bundle: String::new(),
        note: String::new(),
        created: "2026-12-12T10:00:00Z".to_string(),
        updated: "2026-12-12T10:00:00Z".to_string(),
        ship_sha: None,
        ship_at: None,
        commit_problem: None,
    }
}

/// The text with no SGR sequence and no ESC [ K.
fn strip(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// A board with 1 task in each status.
fn full_board() -> Board {
    let mut done = item("B1", "api", "Old work", Status::Done);
    done.note = "committed abc1234 Old work".to_string();
    let mut ship = item("B2", "api", "Add login", Status::Ship);
    ship.desc = "The login form and its API.".to_string();
    ship.note = "round 2".to_string();
    Board {
        next: 9,
        items: vec![
            done,
            ship,
            item("B3", "web", "Show the cart", Status::Integrated),
            item("B4", "web", "Fix the menu", Status::Fix),
            item("B5", "worker", "Send the mails", Status::Build),
            item("B6", "api", "Rate limits", Status::Planned),
            item("B7", "web", "Wait for the design", Status::Blocked),
            item("B8", "api", "Choose a database", Status::You),
        ],
    }
}

#[test]
fn sc150_the_frame_of_the_task_list() {
    let board = full_board();
    let options = Tasks {
        width: 60,
        color: true,
        done: false,
        head: None,
        closes: true,
    };

    let (lines, closes) = frame::tasks(&board, &[], &options);

    let plain: Vec<String> = lines.iter().map(|line| strip(line)).collect();
    assert_eq!(plain[0], " READY (2)", "no head row, no empty first row");
    assert!(
        !plain.iter().any(|line| line.contains("DONE")),
        "{plain:#?}"
    );
    let sections: Vec<&String> = plain
        .iter()
        .filter(|line| line.starts_with(' ') && line.ends_with(')'))
        .collect();
    assert_eq!(
        sections,
        [
            " READY (2)",
            " IN WORK (2)",
            " PLANNED (1)",
            " BLOCKED (1)",
            " WAITS FOR YOU (1)"
        ]
    );
    // The ship task: its ID and title in yellow, its service white, its status label grey.
    let at = plain
        .iter()
        .position(|line| line.starts_with(" B2 "))
        .unwrap();
    assert!(
        lines[at].contains("\x1b[33m B2  \x1b[0m"),
        "{:?}",
        lines[at]
    );
    assert!(lines[at].contains("\x1b[97;1mapi"), "{:?}", lines[at]);
    assert!(
        lines[at].contains("\x1b[90mSHIP, commit\x1b[0m"),
        "{:?}",
        lines[at]
    );
    assert!(lines[at + 1].contains("\x1b[33;1m     Add login"));
    assert_eq!(
        plain[at + 2],
        "     The login form and its API. [round 2]",
        "the description, then the note"
    );
    // A red task, and the close cell at the right end of the first line of each task.
    let you = plain
        .iter()
        .position(|line| line.starts_with(" B8 "))
        .unwrap();
    assert!(lines[you].contains("\x1b[31m B8  "));
    for (index, id) in &closes {
        assert!(plain[*index].starts_with(&format!(" {id} ")));
        assert!(
            lines[*index].ends_with("\x1b[48;2;255;95;87m \x1b[0m"),
            "{:?}",
            lines[*index]
        );
        assert_eq!(plain[*index].chars().count(), frame::close_column(60));
    }
    assert_eq!(closes.len(), 7, "each task but the done task");

    // A longer list in fewer rows: the rows from the scroll position, and the `lines:` row.
    let numbers: Vec<String> = (0..30).map(|n| format!("line {n}")).collect();
    let (shown, scroll) = frame::scroll_view(&numbers, 10, 5, 60, false);
    assert_eq!(scroll, 5);
    assert_eq!(shown.len(), 10);
    assert_eq!(shown[0], "line 5");
    assert_eq!(shown[9], " lines: 5 above, 16 below");
    let (shown, scroll) = frame::scroll_view(&numbers, 10, 99, 60, false);
    assert_eq!(scroll, 21, "the scroll position stays in its limits");
    assert_eq!(shown[9], " lines: 21 above, 0 below");
}

#[test]
fn sc151_the_frame_of_the_service_list() {
    let api = State {
        branches: vec![Some((1, 0)), Some((2, 0))],
        files: Some(3),
        fetched: true,
    };
    let web = State {
        branches: vec![Some((0, 0)), Some((0, 0))],
        files: Some(0),
        fetched: true,
    };
    let worker = State {
        branches: vec![Some((0, 2)), None],
        files: None,
        fetched: false,
    };
    let titles: Vec<String> = ["develop", "main", "files"]
        .iter()
        .map(|title| title.to_string())
        .collect();
    let agents = ["architect", "codereview"];
    let list = |width: usize, message: &'static str| Services {
        rows: vec![
            ServiceRow {
                name: "api",
                cell: Cell::Waiting,
                state: Some(&api),
            },
            ServiceRow {
                name: "web",
                cell: Cell::Open,
                state: Some(&web),
            },
            ServiceRow {
                name: "worker",
                cell: Cell::Closed,
                state: Some(&worker),
            },
        ],
        agents: &agents,
        titles: &titles,
        width,
        color: true,
        version: "loopness v0.0.1",
        message,
    };

    let lines = frame::services(&list(60, ""));

    let plain: Vec<String> = lines.iter().map(|line| strip(line)).collect();
    assert_eq!(plain[0], "", "an empty row first");
    assert!(plain[1].starts_with(" SERVICES"));
    assert!(
        plain[1].ends_with("develop     main  files"),
        "{:?}",
        plain[1]
    );
    assert!(lines[1].contains("\x1b[0;90;48;5;16m"), "grey titles");
    assert_eq!(plain[2], "─".repeat(60));
    // The cells: red, green and dark grey.
    assert!(lines[3].contains("\x1b[38;5;196m▇") && plain[3].starts_with(" ▇ api"));
    assert!(lines[4].contains("\x1b[38;5;46m▇") && plain[4].starts_with(" ▇ web"));
    assert!(lines[5].contains("\x1b[38;5;234m▇") && plain[5].starts_with(" ▇ worker"));
    // The values: yellow numbers, a green check, a red file count, grey when not fetched.
    assert!(plain[3].ends_with("↑1       ↑2      3"), "{:?}", plain[3]);
    assert!(lines[3].contains("\x1b[33m↑1") && lines[3].contains("\x1b[31m3"));
    assert!(plain[4].ends_with("✓        ✓      0"), "{:?}", plain[4]);
    assert!(lines[4].contains("\x1b[32m✓") && lines[4].contains("\x1b[90m0"));
    assert!(plain[5].ends_with("↓2        -      -"), "{:?}", plain[5]);
    assert!(
        lines[5].contains("\x1b[90m↓2"),
        "a value of a failed fetch is grey"
    );
    assert_eq!(
        plain[3].chars().count(),
        59,
        "the columns end before the edge"
    );
    // The Architect and codereview below a dark grey line, with no cell and no columns.
    assert!(lines[6].starts_with("\x1b[38;5;237;48;5;16m─"));
    assert_eq!(plain[7], " architect");
    assert_eq!(plain[8], " codereview");
    // The last row: the version in grey.
    assert_eq!(plain[9], "─".repeat(60));
    assert_eq!(plain[10], " loopness v0.0.1");
    assert!(lines[10].starts_with("\x1b[90;48;5;16m"));
    assert_eq!(lines.len(), 11);

    // A narrower pane: the short titles. A very narrow pane: no columns.
    let narrow: Vec<String> = frame::services(&list(30, ""))
        .iter()
        .map(|line| strip(line))
        .collect();
    assert!(narrow[1].ends_with("d     m    f"), "{:?}", narrow[1]);
    assert!(narrow[3].ends_with("↑1    ↑2    3"), "{:?}", narrow[3]);
    let many = State {
        files: Some(1234),
        ..api.clone()
    };
    let rows = frame::services(&Services {
        rows: vec![ServiceRow {
            name: "api",
            cell: Cell::Open,
            state: Some(&many),
        }],
        ..list(30, "")
    });
    assert!(strip(&rows[3]).ends_with(" 99+"), "{:?}", strip(&rows[3]));
    let tiny: Vec<String> = frame::services(&list(18, ""))
        .iter()
        .map(|line| strip(line))
        .collect();
    assert_eq!(tiny[1], " SERVICES");
    assert_eq!(tiny[3], " ▇ api");

    // A message of the pane takes the place of the version: black on green.
    let lines = frame::services(&list(60, "api: the pane did not open"));
    let last = lines.last().unwrap();
    assert!(last.starts_with("\x1b[38;5;16;48;2;0;200;83m"));
    assert_eq!(strip(last), " api: the pane did not open");
    let long = frame::services(&list(20, "api: a message that is too long for the row"));
    assert_eq!(strip(long.last().unwrap()), " api: a message th…");
}

#[cfg(unix)]
mod sandbox {
    use super::common;
    use common::{Sandbox, Terminal, TmuxServer, read, wait_for, write};
    use loopness::board::frame::{self, Cell, ServiceRow, Services, Tasks};
    use loopness::board::git::{self, State};
    use loopness::board::{Board, Status};
    use loopness::config::{self, Config, Flow};
    use loopness::detect::program::version_at_least;
    use loopness::mux::{Mux, PaneInfo};
    use std::path::Path;
    use std::process::Output;
    use std::thread::sleep;
    use std::time::{Duration, Instant};

    /// The output of a run that must work.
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

    /// The error text of a run that must fail with the exit code 2.
    fn failure(output: &Output) -> String {
        assert_eq!(
            output.status.code(),
            Some(2),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        String::from_utf8_lossy(&output.stderr).into_owned()
    }

    /// A project `shop` with the services `api` and `web`, with no session.
    fn project() -> Sandbox {
        let sandbox = Sandbox::complete();
        sandbox.project("shop", &["api", "web"]);
        sandbox
    }

    fn board(sandbox: &Sandbox, args: &[&str]) -> Output {
        let mut all = vec!["board"];
        all.extend(args);
        sandbox.loopness("work/shop", &all)
    }

    fn file(sandbox: &Sandbox) -> Board {
        serde_json::from_str(&read(&sandbox.path("work/shop/.loopness/state/board.json")))
            .expect("a valid board file")
    }

    fn log(sandbox: &Sandbox) -> String {
        std::fs::read_to_string(sandbox.path("work/shop/.loopness/state/loop.log"))
            .unwrap_or_default()
    }

    /// Make the folder a git repository with 1 commit.
    fn commit_all(sandbox: &Sandbox, folder: &str, message: &str) {
        sandbox.git(folder, &["add", "-A"]);
        sandbox.git(folder, &["commit", "--quiet", "-m", message]);
    }

    fn head(sandbox: &Sandbox, folder: &str) -> String {
        let output = sandbox
            .command(sandbox.path("bin/git"))
            .current_dir(sandbox.path(folder))
            .args(["rev-parse", "HEAD"])
            .output()
            .expect("run git");
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    }

    #[test]
    fn sc145_add_a_task() {
        let sandbox = project();

        let output = success(&board(&sandbox, &["add", "api", "Add login"]));

        assert_eq!(output, "B1\n");
        let saved = file(&sandbox);
        assert_eq!(saved.items[0].status, Status::Planned);
        assert_eq!(saved.items[0].title, "Add login");
        assert_eq!(success(&board(&sandbox, &["add", "web", "Cart"])), "B2\n");
        assert!(
            log(&sandbox).contains("\tboard: B1 api added (planned): Add login\n"),
            "{}",
            log(&sandbox)
        );
        let error = failure(&board(&sandbox, &["add", "shop", "No service"]));
        assert!(
            error.contains("no service `shop`. The services: api, web"),
            "{error}"
        );
        let error = failure(&board(&sandbox, &["add", "api", "X", "-s", "later"]));
        assert!(
            error.contains("planned") && error.contains("integrated"),
            "{error}"
        );
        assert_eq!(file(&sandbox).items.len(), 2, "a failure adds no task");

        // 20 adds at the same time: the board pane and the Architect can write at the same time.
        let children: Vec<_> = (0..20)
            .map(|number| {
                sandbox
                    .command(env!("CARGO_BIN_EXE_loopness"))
                    .current_dir(sandbox.path("work/shop"))
                    .args(["board", "add", "api", &format!("Parallel {number}")])
                    .stdout(std::process::Stdio::null())
                    .spawn()
                    .expect("start loopness")
            })
            .collect();
        for mut child in children {
            assert!(child.wait().unwrap().success());
        }
        let mut ids: Vec<String> = file(&sandbox).items.iter().map(|i| i.id.clone()).collect();
        assert_eq!(ids.len(), 22, "no add is lost");
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 22, "each task has its own ID");
    }

    #[test]
    fn sc146_change_the_status() {
        let sandbox = project();
        sandbox.git("work/shop/api", &["init", "--quiet", "-b", "main"]);
        write(&sandbox.path("work/shop/api/main.rs"), "fn main() {}\n");
        commit_all(&sandbox, "work/shop/api", "first");
        success(&board(&sandbox, &["add", "api", "Add login"]));

        let output = success(&board(&sandbox, &["set", "b1", "build", "-n", "round 1"]));

        assert_eq!(output, "B1 build\n");
        let saved = file(&sandbox);
        assert_eq!(saved.items[0].status, Status::Build);
        assert_eq!(saved.items[0].note, "round 1");
        assert!(log(&sandbox).contains("\tboard: B1 api planned → build\n"));
        success(&board(&sandbox, &["set", "B1", "ship"]));
        let saved = file(&sandbox);
        assert_eq!(saved.items[0].note, "round 1", "no -n keeps the note");
        let shipped = head(&sandbox, "work/shop/api");
        assert_eq!(saved.items[0].ship_sha.as_deref(), Some(shipped.as_str()));
        // A second `ship` keeps the HEAD of the first: the commit after it stays a new commit.
        write(&sandbox.path("work/shop/api/login.rs"), "fn login() {}\n");
        commit_all(&sandbox, "work/shop/api", "login");
        success(&board(&sandbox, &["set", "B1", "ship", "-n", "round 2"]));
        let saved = file(&sandbox);
        assert_eq!(saved.items[0].note, "round 2");
        assert_eq!(saved.items[0].ship_sha.as_deref(), Some(shipped.as_str()));
    }

    #[test]
    fn sc147_edit_and_remove_a_task() {
        let sandbox = project();
        success(&board(
            &sandbox,
            &["add", "api", "Add login", "-d", "The form"],
        ));

        success(&board(&sandbox, &["edit", "B1", "-t", "New title"]));

        let saved = file(&sandbox);
        assert_eq!(saved.items[0].title, "New title");
        assert_eq!(saved.items[0].desc, "The form");
        assert_eq!(success(&board(&sandbox, &["rm", "B1"])), "B1 removed\n");
        assert!(file(&sandbox).items.is_empty());
        assert!(log(&sandbox).contains("\tboard: B1 removed\n"));
        let error = failure(&board(&sandbox, &["set", "B7", "build"]));
        assert!(error.contains("no task `B7` on the board"), "{error}");
        failure(&board(&sandbox, &["rm", "B1"]));

        // A SHIP task that changes its service records the HEAD of the new service folder.
        for folder in ["work/shop/api", "work/shop/web"] {
            sandbox.git(folder, &["init", "--quiet", "-b", "main"]);
            write(&sandbox.path(&format!("{folder}/README.md")), folder);
            commit_all(&sandbox, folder, "start");
        }
        success(&board(&sandbox, &["add", "api", "Ship it", "-s", "ship"]));
        success(&board(&sandbox, &["edit", "B2", "--service", "web"]));
        let saved = file(&sandbox);
        assert_eq!(
            saved.items[0].ship_sha.as_deref(),
            Some(head(&sandbox, "work/shop/web").as_str())
        );
        assert_eq!(
            success(&board(&sandbox, &["check"])),
            "No SHIP task has a new commit.\n"
        );
    }

    #[test]
    fn sc148_the_done_tasks_and_the_archive() {
        let sandbox = project();
        for title in ["One", "Two", "Three", "Four"] {
            success(&board(&sandbox, &["add", "api", title]));
        }
        for id in ["B1", "B2", "B3"] {
            success(&board(&sandbox, &["set", id, "done"]));
        }

        let output = success(&board(&sandbox, &["set", "B4", "done"]));

        assert_eq!(output, "B4 done (1 old done task moved to the archive)\n");
        let ids: Vec<String> = file(&sandbox).items.iter().map(|i| i.id.clone()).collect();
        assert_eq!(ids, ["B2", "B3", "B4"]);
        let archive = sandbox.path("work/shop/.loopness/state/board-archive.jsonl");
        let lines: Vec<String> = read(&archive).lines().map(str::to_string).collect();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("\"id\":\"B1\""));
        success(&board(&sandbox, &["clear"]));
        assert!(file(&sandbox).items.is_empty());
        assert_eq!(read(&archive).lines().count(), 4);
        assert!(log(&sandbox).contains("\tboard: cleared: 3 tasks moved to the archive\n"));
        assert_eq!(success(&board(&sandbox, &["add", "web", "Five"])), "B5\n");
    }

    #[test]
    fn sc149_the_board_as_text() {
        let sandbox = project();
        for (service, title, status) in [
            ("api", "Rate limits", "planned"),
            ("web", "Wait for the design", "blocked"),
            ("api", "Choose a database", "you"),
            ("web", "Fix the menu", "fix"),
            ("api", "Add login", "ship"),
            ("web", "Old work", "done"),
        ] {
            success(&board(&sandbox, &["add", service, title, "-s", status]));
        }

        let output = success(&board(&sandbox, &["list"]));

        let lines: Vec<&str> = output.lines().collect();
        assert!(lines[0].starts_with(" BOARD  5 open"), "{output}");
        let clock = lines[0].rsplit(' ').next().unwrap();
        assert!(clock.len() == 5 && clock.as_bytes()[2] == b':', "{output}");
        let sections: Vec<&str> = lines
            .iter()
            .copied()
            .filter(|line| line.ends_with(')') && !line.starts_with("  "))
            .collect();
        assert_eq!(
            sections,
            [
                " DONE (1)",
                " READY (1)",
                " IN WORK (1)",
                " PLANNED (1)",
                " BLOCKED (1)",
                " WAITS FOR YOU (1)"
            ]
        );
        assert!(!output.contains('\x1b'), "no colors in the text");
        let json: Board =
            serde_json::from_str(&success(&board(&sandbox, &["list", "--json"]))).unwrap();
        assert_eq!(json, file(&sandbox));

        let shown = success(&board(&sandbox, &["show"]));
        assert!(
            !shown.contains("DONE") && shown.contains(" READY (1)"),
            "{shown}"
        );
        assert!(!shown.contains('\x1b'), "no colors with no terminal");
        let head = shown
            .lines()
            .find(|line| line.starts_with(" SERVICES"))
            .unwrap();
        assert!(head.ends_with("main  files"), "the trunk flow: {head}");
        assert!(
            shown.lines().any(|line| line.starts_with(" - api ")),
            "{shown}"
        );
        assert!(shown.lines().any(|line| line == " architect"), "{shown}");
        assert!(shown.contains(" loopness v0.0.1"));
    }

    /// The output of git in `folder` of the sandbox.
    fn git_out(sandbox: &Sandbox, folder: &str, args: &[&str]) -> String {
        let output = sandbox
            .command(sandbox.path("bin/git"))
            .current_dir(sandbox.path(folder))
            .args(args)
            .output()
            .expect("run git");
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    }

    /// The project `shop` in the integration flow. The root is a repository: the service `app`
    /// with the path `.`. `api` is a repository with an origin: `origin/develop` has 2 commits that
    /// `origin/main` does not have, and the local `develop` has 1 more. `backend` and
    /// `backend/worker` are 2 services of 1 repository with no origin.
    fn git_project() -> (Sandbox, std::path::PathBuf) {
        let sandbox = Sandbox::complete();
        sandbox.project("shop", &[]);
        write(
            &sandbox.path("work/shop/.loopness/loopness.toml"),
            "schema = 1\n\n[project]\nname = \"shop\"\n\n\
             [git]\nflow = \"integration\"\nrelease = \"main\"\nintegration = \"develop\"\n\n\
             [agents]\ncli = \"claude\"\n\n\
             [[services]]\nname = \"app\"\npath = \".\"\nexec = \"host\"\n\n\
             [[services]]\nname = \"api\"\npath = \"api\"\nexec = \"host\"\n\n\
             [[services]]\nname = \"backend\"\npath = \"backend\"\nexec = \"host\"\n\n\
             [[services]]\nname = \"worker\"\npath = \"backend/worker\"\nexec = \"host\"\n",
        );
        sandbox.git("work/shop", &["init", "--quiet", "-b", "main"]);
        write(&sandbox.path("work/shop/README.md"), "shop\n");
        sandbox.git("work/shop", &["add", "README.md"]);
        sandbox.git("work/shop", &["commit", "--quiet", "-m", "root"]);
        write(&sandbox.path("work/shop/notes.txt"), "not committed\n");
        sandbox.git(
            "work",
            &["init", "--bare", "--quiet", "-b", "main", "origins/api.git"],
        );
        let api = "work/shop/api";
        std::fs::create_dir_all(sandbox.path(api)).unwrap();
        sandbox.git(api, &["init", "--quiet", "-b", "main"]);
        for (number, name) in ["c1", "c2", "c3", "c4"].iter().enumerate() {
            write(&sandbox.path(&format!("{api}/{name}.txt")), name);
            commit_all(&sandbox, api, name);
            match number {
                0 => {
                    let origin = sandbox.path("work/origins/api.git");
                    sandbox.git(api, &["remote", "add", "origin", &origin.to_string_lossy()]);
                    sandbox.git(api, &["push", "--quiet", "origin", "main"]);
                    sandbox.git(api, &["checkout", "--quiet", "-b", "develop"]);
                }
                2 => sandbox.git(api, &["push", "--quiet", "origin", "develop"]),
                _ => {}
            }
        }
        std::fs::create_dir_all(sandbox.path("work/shop/backend")).unwrap();
        sandbox.git("work/shop/backend", &["init", "--quiet", "-b", "main"]);
        write(&sandbox.path("work/shop/backend/server.txt"), "server\n");
        commit_all(&sandbox, "work/shop/backend", "backend");
        write(&sandbox.path("work/shop/backend/worker/job.txt"), "job\n");
        let root = sandbox.real("work/shop");
        (sandbox, root)
    }

    fn state(root: &Path, config: &Config, name: &str) -> State {
        let service = config.service(name).expect("the service");
        git::state(root, config, service, true)
    }

    #[test]
    fn sc152_the_git_state_of_a_service() {
        let (_sandbox, root) = git_project();
        let mut config = config::load(&root).unwrap();

        let api = state(&root, &config, "api");

        assert_eq!(api.branches, [Some((1, 0)), Some((2, 0))]);
        assert_eq!(api.files, Some(0));
        assert_eq!(git::titles(&config), ["develop", "main", "files"]);
        // `files` counts only the folder of the service.
        assert_eq!(state(&root, &config, "backend").files, Some(0));
        assert_eq!(state(&root, &config, "worker").files, Some(1));
        assert_eq!(
            state(&root, &config, "app").files,
            Some(1),
            "notes.txt, and not .loopness/ or the folders of the other services"
        );
        assert_eq!(state(&root, &config, "backend").branches, [None, None]);
        // The trunk flow: the local release branch against origin.
        config.git.flow = Flow::Trunk;
        config.git.integration = None;
        assert_eq!(state(&root, &config, "api").branches, [Some((0, 0))]);
        assert_eq!(git::titles(&config), ["main", "files"]);
    }

    #[test]
    fn sc153_the_fetch() {
        let (sandbox, root) = git_project();
        let config = config::load(&root).unwrap();
        let origin = sandbox.path("work/origins/api.git");
        sandbox.git(
            "work",
            &["clone", "--quiet", &origin.to_string_lossy(), "other"],
        );
        write(&sandbox.path("work/other/new.txt"), "new\n");
        commit_all(&sandbox, "work/other", "new on main");
        sandbox.git("work/other", &["tag", "v9"]);
        sandbox.git("work/other", &["push", "--quiet", "origin", "main", "v9"]);
        let new = head(&sandbox, "work/other");
        let local = git_out(&sandbox, "work/shop/api", &["rev-parse", "main"]);

        assert!(git::fetch(&root.join("api")));

        let api = "work/shop/api";
        assert_eq!(git_out(&sandbox, api, &["rev-parse", "origin/main"]), new);
        assert_eq!(git_out(&sandbox, api, &["rev-parse", "main"]), local);
        assert_eq!(git_out(&sandbox, api, &["tag", "-l"]), "", "no tag");
        assert!(!sandbox.path("work/shop/api/.git/FETCH_HEAD").exists());

        // An origin that fails: the values of the repository are grey.
        sandbox.git(api, &["remote", "set-url", "origin", "/nowhere/api.git"]);
        let fetched = git::fetch_all(&root, &config);
        assert_eq!(fetched.get("api"), Some(&false));
        let states = git::states(&root, &config, &fetched);
        assert!(!states["api"].fetched);
        // A fetch over ssh asks no question: ssh gets BatchMode, so it never reads the terminal.
        sandbox.recorder("ssh", "exit 1");
        sandbox.git(
            api,
            &["remote", "set-url", "origin", "ssh://git.invalid/api.git"],
        );
        success(&sandbox.loopness("work/shop", &["board", "show"]));
        let calls = sandbox.calls("ssh");
        assert!(!calls.is_empty(), "git ran ssh");
        assert!(
            calls.iter().all(|call| call.contains("-o BatchMode=yes")),
            "{calls:?}"
        );
        let titles = git::titles(&config);
        let lines = frame::services(&Services {
            rows: vec![ServiceRow {
                name: "api",
                cell: Cell::Open,
                state: states.get("api"),
            }],
            agents: &[],
            titles: &titles,
            width: 60,
            color: true,
            version: "loopness v0.0.1",
            message: "",
        });
        assert!(
            lines[3].contains("\x1b[90m↑1") && lines[3].contains("\x1b[90m↑"),
            "{:?}",
            lines[3]
        );
    }

    #[test]
    fn sc154_the_git_section() {
        let (_sandbox, root) = git_project();
        let config = config::load(&root).unwrap();

        let lines = git::lines(&root, &config);

        assert_eq!(
            lines,
            [
                ("app".to_string(), "1 not committed".to_string(), true),
                ("api".to_string(), "develop +2".to_string(), false),
                ("worker".to_string(), "1 not committed".to_string(), true),
            ],
            "no line for the clean service backend"
        );
        let options = Tasks {
            width: 60,
            color: false,
            done: false,
            head: None,
            closes: false,
        };
        let (shown, _) = frame::tasks(&Board::default(), &lines, &options);
        let at = shown
            .iter()
            .position(|line| line == " GIT (not released)")
            .unwrap();
        assert_eq!(shown[at + 1], " app           1 not committed");
        assert_eq!(shown[at + 2], " api           develop +2");
    }

    /// The project `shop` with the services, and its session in a window of 200 x 50.
    fn session(services: &[&str]) -> (Sandbox, TmuxServer) {
        let sandbox = Sandbox::complete();
        sandbox.project("shop", services);
        write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
        let server = TmuxServer::new();
        success(&sandbox.session(&server, "work/shop", &["--no-attach"]));
        server.raw(&[
            "resize-window",
            "-t",
            "=shop:agents",
            "-x",
            "200",
            "-y",
            "50",
        ]);
        // A window that grows gives each pane the same part of the new width (tmux 3.7c), so the
        // board is too wide now. A board pane that opens in the window of 200 gets its own width,
        // as at the start in a terminal of that size (SC156).
        success(&run(&sandbox, &server, &["board", "pane", "close"]));
        success(&run(&sandbox, &server, &["board", "pane", "open"]));
        (sandbox, server)
    }

    /// Wait until the screen shows the frame of the board pane at its size: the version row is its
    /// last row, and the first service is 2 rows below `SERVICES`. After a new size, tmux shows
    /// the old frame in more rows until the board draws again (tmux 3.7c).
    fn settled(terminal: &Terminal, server: &TmuxServer) {
        let board = board_pane(server).expect("the board pane");
        let start = Instant::now();
        loop {
            let version = terminal.find_in("loopness v", "loopness v").1;
            let title = terminal.find_in("SERVICES", "SERVICES").1;
            let first = terminal.find_in("▇ ", "▇").1;
            if version == board.top + board.height && first == title + 2 {
                return;
            }
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "{}",
                terminal.screen()
            );
            sleep(Duration::from_millis(100));
        }
    }

    fn run(sandbox: &Sandbox, server: &TmuxServer, args: &[&str]) -> Output {
        sandbox.session(server, "work/shop", args)
    }

    /// The panes of the session with their agent, their board mark and their title.
    fn panes(server: &TmuxServer) -> Vec<PaneInfo> {
        server
            .tmux
            .panes(
                "shop",
                &["@loopness-agent", "@loopness-board", "@loopness-title"],
            )
            .unwrap()
    }

    fn agent(server: &TmuxServer, name: &str) -> PaneInfo {
        panes(server)
            .into_iter()
            .find(|pane| pane.options[0] == name)
            .unwrap_or_else(|| panic!("no pane of {name}"))
    }

    fn board_pane(server: &TmuxServer) -> Option<PaneInfo> {
        panes(server)
            .into_iter()
            .find(|pane| pane.options[1] == "1")
    }

    /// Wait up to 10 seconds until `done` is true.
    fn until(what: &str, mut done: impl FnMut() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < Duration::from_secs(10), "no {what}");
            sleep(Duration::from_millis(50));
        }
    }

    #[test]
    fn sc155_the_commit_of_a_ship_task() {
        let (sandbox, server) = session(&["api", "web", "worker"]);
        // The pane checks too: this test runs the check only with the command.
        success(&run(&sandbox, &server, &["board", "pane", "close"]));
        for folder in ["work/shop/api", "work/shop/web"] {
            sandbox.git(folder, &["init", "--quiet", "-b", "main"]);
            write(&sandbox.path(&format!("{folder}/README.md")), "start\n");
            commit_all(&sandbox, folder, "start");
        }
        for (service, title) in [("api", "Add login"), ("web", "Docs"), ("worker", "Jobs")] {
            success(&run(
                &sandbox,
                &server,
                &["board", "add", service, title, "-s", "ship"],
            ));
        }
        write(&sandbox.path("work/shop/api/login.rs"), "fn login() {}\n");
        let check =
            || success(&sandbox.session_as(&server, "work/shop", "architect", &["board", "check"]));

        assert_eq!(
            check(),
            "No SHIP task has a new commit.\n",
            "a dirty folder"
        );
        commit_all(&sandbox, "work/shop/api", "Add the login form");
        let output = check();

        let short: String = head(&sandbox, "work/shop/api").chars().take(7).collect();
        assert_eq!(
            output,
            format!("B1: api committed {short} Add the login form\n")
        );
        let saved = file(&sandbox);
        assert_eq!(saved.items[0].status, Status::Done);
        assert_eq!(
            saved.items[0].note,
            format!("committed {short} Add the login form")
        );
        assert_eq!(saved.items[1].status, Status::Ship, "the same HEAD");
        assert_eq!(saved.items[2].status, Status::Ship);
        let text = log(&sandbox);
        assert!(text.contains(&format!("\tcommit seen: api {short}, item B1 done\n")));
        assert_eq!(
            text.matches("\tcommit check: item B3: git failed in ")
                .count(),
            1,
            "1 line for a folder that git cannot read, also after 2 checks:\n{text}"
        );
        wait_for(
            &server.tmux,
            &agent(&server, "architect").id,
            &format!("got: COMMITTED api: {short} Add the login form. Board item B1 is done."),
        );
    }

    #[test]
    fn sc156_the_board_pane() {
        // A person starts the session in a terminal of 200 x 50.
        let sandbox = Sandbox::complete();
        sandbox.project("shop", &["api", "web"]);
        write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
        let server = TmuxServer::new();
        let script = format!(
            "cd '{}' && env -i PATH='{}' HOME='{}' GIT_CONFIG_GLOBAL='{}' GIT_CONFIG_NOSYSTEM=1 \
             TERM=xterm-256color LOOPNESS_TMUX_SOCKET={} LOOPNESS_TMUX_CONFIG=/dev/null '{}'; sleep 600",
            sandbox.path("work/shop").display(),
            sandbox.path("bin").display(),
            sandbox.path("home").display(),
            sandbox.path("gitconfig").display(),
            server.name,
            env!("CARGO_BIN_EXE_loopness"),
        );
        let terminal = Terminal::run(&server, &script, 200, 50);
        until("board pane", || board_pane(&server).is_some());

        let architect = agent(&server, "architect");
        let board = board_pane(&server).expect("the board pane");

        assert_eq!(board.options[0], "", "no agent");
        assert_eq!(board.options[2], "BOARD");
        assert_eq!((board.top, board.height), (architect.top, architect.height));
        assert_eq!(board.left, architect.left + architect.width + 1);
        assert_eq!(board.left + board.width, 200);
        assert_eq!(board.width, 68, "34% of the width of the window");
        terminal.wait_for("BOARD");
        let screen = wait_for(&server.tmux, &board.id, "SERVICES");
        assert!(
            screen.contains("▇ api") && screen.contains("▇ web"),
            "{screen}"
        );
        assert!(screen.contains("loopness v0.0.1"), "{screen}");
        let list = success(&run(&sandbox, &server, &["pane", "list"]));
        assert!(!list.contains(&board.id.0), "{list}");
        let output = run(&sandbox, &server, &["broadcast", "hello"]);
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert!(output.stderr.is_empty(), "{output:?}");

        success(&run(&sandbox, &server, &["board", "pane", "close"]));
        assert!(board_pane(&server).is_none());
        assert_eq!(agent(&server, "architect").width, 200);

        success(&run(&sandbox, &server, &["board", "pane", "open"]));
        let board = board_pane(&server).expect("the board pane again");
        let architect = agent(&server, "architect");
        assert_eq!(board.left, architect.left + architect.width + 1);
        assert_eq!(board.left + board.width, 200);
    }

    #[test]
    fn sc157_the_layout_with_the_board() {
        let (sandbox, server) = session(&["api", "web", "worker"]);

        success(&run(&sandbox, &server, &["pane", "open", "api"]));

        assert_eq!(server.columns("shop"), [["architect"], ["api"]]);
        let board = board_pane(&server).unwrap();
        assert!(board.left + board.width < agent(&server, "api").left);
        success(&run(&sandbox, &server, &["pane", "open", "web", "worker"]));
        assert_eq!(
            server.columns("shop"),
            [vec!["architect"], vec!["api", "web", "worker"]]
        );
        success(&run(&sandbox, &server, &["position", "worker", "1", "2"]));
        let (architect, board, worker) = (
            agent(&server, "architect"),
            board_pane(&server).unwrap(),
            agent(&server, "worker"),
        );
        assert_eq!(worker.left, architect.left);
        assert_eq!(worker.width, architect.width + 1 + board.width);
        assert_eq!(
            board.height, architect.height,
            "the board stays at the side"
        );
        let (_, all) = loopness::session::agent_window(&server.tmux, "shop").unwrap();
        let (map, _) = loopness::session::position::map(&all, &agent(&server, "api").id);
        let labels: Vec<String> = map
            .columns
            .iter()
            .flat_map(|column| column.items.iter().map(|item| item.label.clone()))
            .collect();
        assert_eq!(labels, ["architect", "worker", "api", "web"]);
        // A move in the column of the Architect: the board stays at the right of the Architect.
        success(&run(&sandbox, &server, &["position", "worker", "1", "1"]));
        let (architect, board, worker) = (
            agent(&server, "architect"),
            board_pane(&server).unwrap(),
            agent(&server, "worker"),
        );
        assert_eq!(server.columns("shop")[0], ["worker", "architect"]);
        assert_eq!(worker.width, architect.width + 1 + board.width);
        assert_eq!((board.top, board.height), (architect.top, architect.height));
        success(&run(&sandbox, &server, &["position", "worker", "1", "2"]));
        assert_eq!(server.columns("shop")[0], ["architect", "worker"]);
        let (architect, board) = (agent(&server, "architect"), board_pane(&server).unwrap());
        assert_eq!((board.top, board.height), (architect.top, architect.height));
        // A third column gives the board fewer than 24 cells: no.
        let output = run(&sandbox, &server, &["position", "web", "3", "1"]);
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("the board needs 24"),
            "{output:?}"
        );
        let output = run(&sandbox, &server, &["position", "architect", "api"]);
        assert_eq!(output.status.code(), Some(2));
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("the board stays at its right"),
            "{output:?}"
        );

        let geometry = |server: &TmuxServer| -> Vec<(String, usize, usize, usize, usize)> {
            panes(server)
                .into_iter()
                .map(|pane| {
                    let name = if pane.options[1] == "1" {
                        "board".to_string()
                    } else {
                        pane.options[0].clone()
                    };
                    (name, pane.left, pane.top, pane.width, pane.height)
                })
                .collect()
        };
        success(&run(&sandbox, &server, &["grid", "save"]));
        let saved = geometry(&server);
        let grid = read(&sandbox.path("work/shop/.loopness/state/grid.json"));
        assert!(grid.contains("\"agent\": \"@board\""), "{grid}");
        success(&run(&sandbox, &server, &["position", "api", "web"]));
        assert_ne!(geometry(&server), saved);
        success(&run(&sandbox, &server, &["grid", "apply"]));
        let mut now = geometry(&server);
        let mut before = saved.clone();
        now.sort();
        before.sort();
        assert_eq!(now, before);
    }

    /// The project `shop` with the services and the tasks, its session, and a terminal of 200 x 50
    /// that shows it.
    fn attached(services: &[&str], tasks: usize) -> (Sandbox, TmuxServer, Terminal) {
        let (sandbox, server) = session(services);
        for number in 0..tasks {
            success(&run(
                &sandbox,
                &server,
                &[
                    "board",
                    "add",
                    services[0],
                    &format!("Task number {number}"),
                ],
            ));
        }
        let terminal = Terminal::attach(&server, "shop", 200, 50);
        (sandbox, server, terminal)
    }

    #[test]
    fn sc158_a_click_on_a_service() {
        let (sandbox, server, terminal) = attached(&["api", "web"], 0);
        settled(&terminal, &server);

        terminal.click_text("▇ api", "api");

        let id = {
            let mut found = None;
            until("pane of api", || {
                found = panes(&server)
                    .into_iter()
                    .find(|pane| pane.options[0] == "api");
                found.is_some()
            });
            found.unwrap().id
        };
        wait_for(&server.tmux, &id, "agent=api");
        let active = || server.raw(&["display-message", "-p", "-t", &id.0, "#{pane_active}"]);
        success(&run(&sandbox, &server, &["focus", "architect"]));
        assert_eq!(active(), "0");
        // The new pane made the board narrower: the board draws its new frame.
        settled(&terminal, &server);
        terminal.click_text("▇ api", "api");
        until("active pane of api", || active() == "1");
        let count = panes(&server).len();
        terminal.click_text(" architect", "architect");
        sleep(Duration::from_millis(1500));
        assert_eq!(panes(&server).len(), count, "no new pane");
    }

    #[test]
    fn sc159_the_close_cell_of_a_task() {
        let (sandbox, server, terminal) = attached(&["api"], 1);
        settled(&terminal, &server);
        let board = board_pane(&server).unwrap();
        let (_, row) = terminal.find_in(" B1 ", "B1");
        let column = board.left + frame::close_column(board.width);

        terminal.click(column, row);

        terminal.wait_for("Remove B1 from the board?");
        terminal.wait_for("api: Task number 0");
        terminal.click_text(" No ", "No");
        terminal.wait_gone("Remove B1 from the board?");
        sleep(Duration::from_millis(1000));
        assert_eq!(file(&sandbox).items.len(), 1, "No keeps the task");
        terminal.click(column, row);
        terminal.wait_for("Remove B1 from the board?");
        terminal.click_text(" Yes ", "Yes");
        until("removed task", || file(&sandbox).items.is_empty());
        terminal.wait_gone(" B1 ");
        assert!(log(&sandbox).contains("\tboard: B1 removed\n"));
    }

    #[test]
    fn sc160_the_wheel() {
        let (_sandbox, server, terminal) = attached(&["api"], 30);
        settled(&terminal, &server);
        let (_, services) = terminal.find_in("SERVICES", "SERVICES");
        let (_, row) = terminal.find_in("lines: 0 above", "lines:");
        let board = board_pane(&server).unwrap();

        terminal.wheel(board.left + 5, 5, true);

        terminal.wait_for("lines: 3 above");
        assert_eq!(terminal.find_in("lines: 3 above", "lines:").1, row);
        assert_eq!(terminal.find_in("SERVICES", "SERVICES").1, services);
        terminal.wheel(board.left + 5, 5, false);
        terminal.wait_for("lines: 0 above");
    }

    /// True when the tmux on the PATH has the buttons of the title line.
    fn buttons_tmux() -> bool {
        let output = std::process::Command::new("tmux")
            .arg("-V")
            .output()
            .expect("run tmux -V");
        let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
        version_at_least(version.trim_start_matches("tmux "), "3.7")
    }

    #[test]
    fn sc161_the_buttons_of_the_board() {
        // An older tmux: no buttons, and the title line shows BOARD.
        let sandbox = Sandbox::complete();
        sandbox.project("shop", &["api"]);
        write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
        let real = loopness::detect::program::find("tmux").expect("tmux on the PATH");
        sandbox.fake(
            "tmux",
            &format!(
                "for arg in \"$@\"; do [ \"$arg\" = -V ] && {{ printf 'tmux 3.6\\n'; exit 0; }}; done\nexec {} \"$@\"",
                real.display()
            ),
        );
        let server = TmuxServer::new();
        success(&run(&sandbox, &server, &["--no-attach"]));
        let format = server.raw(&[
            "show-options",
            "-w",
            "-v",
            "-t",
            "=shop:agents",
            "pane-border-format",
        ]);
        assert!(!format.contains("range=control"), "{format}");
        let terminal = Terminal::attach(&server, "shop", 120, 40);
        terminal.wait_for(" BOARD ");
        drop(terminal);

        if !buttons_tmux() {
            eprintln!(
                "note: the tmux on the PATH is older than 3.7: no click test of the buttons."
            );
            return;
        }
        let (sandbox, server, terminal) = attached(&["api"], 2);
        settled(&terminal, &server);
        let board = board_pane(&server).unwrap();

        terminal.click(board.left + 8, board.top);

        terminal.wait_for("LOOP LOG");
        terminal.wait_for("board: B2 api added (planned): Task number 1");
        terminal.keys(&["Enter"]);
        terminal.wait_gone("LOOP LOG");
        terminal.click(board.left + 5, board.top);
        terminal.wait_for("Remove each task of the board?");
        terminal.click_text(" Yes ", "Yes");
        until("empty board", || file(&sandbox).items.is_empty());
        let archive = read(&sandbox.path("work/shop/.loopness/state/board-archive.jsonl"));
        assert_eq!(archive.lines().count(), 2);
        terminal.wait_gone(" B2 ");
    }
}
