//! The scenarios of `docs/scenarios/board.md`. SC150, SC151, SC165, SC166, SC246, SC247 and SC372
//! use no tmux and no sandbox, so they run on each system. The other scenarios need the sandbox and
//! tmux 3.2 or newer.

mod common;

use loopness::board::frame::{self, Cell, ServiceRow, Services, Tasks, WaitList};
use loopness::board::git::State;
use loopness::board::{Board, Item, Status, pane};
use std::time::{Duration, Instant};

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
        ship_open: false,
        commit_problem: None,
        pull: None,
        pull_problem: None,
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
        ..Board::default()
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
    // In a section, the tasks come in the order of their status: an integrated task before a
    // ship task.
    let first = |id: &str| plain.iter().position(|line| line.starts_with(id)).unwrap();
    assert!(first(" B3 ") < first(" B2 "), "{plain:#?}");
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
fn sc458_the_frame_of_a_pr_task() {
    let mut board = full_board();
    board.items.push(item("B9", "api", "Pay", Status::Pr));
    let options = Tasks {
        width: 60,
        color: true,
        done: false,
        head: None,
        closes: false,
    };

    let (lines, _) = frame::tasks(&board, &[], &options);

    let plain: Vec<String> = lines.iter().map(|line| strip(line)).collect();
    assert_eq!(plain[0], " READY (3)");
    let at = |id: &str| plain.iter().position(|line| line.starts_with(id)).unwrap();
    // B3 is integrated, and B2 is a ship task.
    assert!(
        at(" B3 ") < at(" B9 ") && at(" B9 ") < at(" B2 "),
        "{plain:#?}"
    );
    assert!(plain[at(" B9 ")].contains("pull request"), "{plain:#?}");
    let color = |id: &str| lines[at(id)].split(id.trim()).next().unwrap().to_string();
    assert_eq!(color(" B9 "), color(" B2 "), "the yellow of a ship task");
}

#[test]
fn sc151_the_frame_of_the_service_list() {
    let api = State {
        branches: vec![Some((1, 0)), Some((2, 0))],
        files: Some(3),
        fetched: true,
        branch: Some("main".to_string()),
    };
    let web = State {
        branches: vec![Some((0, 0)), Some((0, 0))],
        files: Some(0),
        fetched: true,
        branch: None,
    };
    let worker = State {
        branches: vec![Some((0, 2)), None],
        files: None,
        fetched: false,
        branch: None,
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
                main_open: false,
                folder: "~/shop/api".to_string(),
            },
            ServiceRow {
                name: "web",
                cell: Cell::Open,
                state: Some(&web),
                main_open: false,
                folder: String::new(),
            },
            ServiceRow {
                name: "worker",
                cell: Cell::Closed,
                state: Some(&worker),
                main_open: false,
                folder: String::new(),
            },
        ],
        agents: &agents,
        titles: &titles,
        width,
        color: true,
        version: "loopness v0.0.1",
        newer: None,
        message,
        buttons: false,
        hover: None,
        tooltip: "",
        work: None,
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
    assert_eq!(
        plain[1].chars().count(),
        59,
        "the titles end above the values"
    );
    assert_eq!(plain[2], "─".repeat(60));
    // The cells: red, green and dark grey.
    assert!(lines[3].contains("\x1b[38;5;196m▇") && plain[3].starts_with(" ▇ api"));
    assert!(lines[6].contains("\x1b[38;5;46m▇") && plain[6].starts_with(" ▇ web"));
    assert!(lines[9].contains("\x1b[38;5;234m▇") && plain[9].starts_with(" ▇ worker"));
    // Below each service: the branch and the path of its main folder (SC500).
    assert_eq!(plain[4], "   main");
    assert_eq!(plain[5], "   ~/shop/api");
    assert_eq!(plain[7], "   -", "no branch read yet");
    // The values: yellow numbers, a green check, a red file count, grey when not fetched.
    assert!(plain[3].ends_with("↑1       ↑2      3"), "{:?}", plain[3]);
    assert!(lines[3].contains("\x1b[33m↑1") && lines[3].contains("\x1b[31m3"));
    assert!(plain[6].ends_with("✓        ✓      0"), "{:?}", plain[6]);
    assert!(lines[6].contains("\x1b[32m✓") && lines[6].contains("\x1b[90m0"));
    assert!(plain[9].ends_with("↓2        -      -"), "{:?}", plain[9]);
    assert!(
        lines[9].contains("\x1b[90m↓2"),
        "a value of a failed fetch is grey"
    );
    assert_eq!(
        plain[3].chars().count(),
        59,
        "the columns end before the edge"
    );
    // The Architect and codereview below a dark grey line, with no cell and no columns.
    assert!(lines[12].starts_with("\x1b[38;5;237;48;5;16m─"));
    assert_eq!(plain[13], " architect");
    assert_eq!(plain[14], " codereview");
    // The last row: the version in grey.
    assert_eq!(plain[15], "─".repeat(60));
    assert_eq!(plain[16], " loopness v0.0.1");
    assert!(lines[16].starts_with("\x1b[90;48;5;16m"));
    assert_eq!(lines.len(), 17);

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
            main_open: false,
            folder: String::new(),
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

/// The service list of the pane, with the blue cells, the hover row and a tooltip.
fn pane_list<'a>(
    rows: Vec<ServiceRow<'a>>,
    titles: &'a [String],
    width: usize,
    hover: Option<&'a str>,
    tooltip: &'a str,
) -> Services<'a> {
    Services {
        rows,
        agents: &["architect", "codereview"],
        titles,
        width,
        color: true,
        version: "loopness v0.0.1",
        newer: None,
        message: "",
        buttons: true,
        hover,
        tooltip,
        work: None,
    }
}

/// The service list of SC246: `api` with its worktree in the work `fix`, and `web`.
fn work_list<'a>(
    rows: Vec<ServiceRow<'a>>,
    titles: &'a [String],
    worktrees: &'a std::collections::BTreeMap<String, (String, Option<State>)>,
    work: bool,
) -> Services<'a> {
    Services {
        color: false,
        work: work.then_some(frame::WorkRows {
            name: "fix",
            folder: "~/work/shop/.loopness/works/fix",
            worktrees,
        }),
        ..pane_list(rows, titles, 70, None, "")
    }
}

/// The states of SC246: `api` and `web` at origin, and the worktree of `api` 1 commit ahead and 1
/// commit behind `origin/main`, with 1 uncommitted file.
fn work_states() -> (
    State,
    std::collections::BTreeMap<String, (String, Option<State>)>,
) {
    let clean = State {
        branches: vec![Some((0, 0))],
        files: Some(0),
        fetched: true,
        branch: None,
    };
    let worktree = State {
        branches: vec![Some((1, 1))],
        files: Some(1),
        fetched: true,
        branch: None,
    };
    let worktrees = [(
        "api".to_string(),
        (
            "~/work/shop/.loopness/works/fix/tree/api".to_string(),
            Some(worktree),
        ),
    )]
    .into_iter()
    .collect();
    (clean, worktrees)
}

#[test]
fn sc246_the_service_list_of_a_work() {
    let (clean, worktrees) = work_states();
    let titles = vec!["main".to_string(), "files".to_string()];
    let rows = || {
        vec![
            ServiceRow {
                name: "api",
                cell: Cell::Open,
                state: Some(&clean),
                main_open: false,
                folder: String::new(),
            },
            ServiceRow {
                name: "web",
                cell: Cell::Closed,
                state: Some(&clean),
                main_open: false,
                folder: String::new(),
            },
        ]
    };

    let lines = frame::services(&work_list(rows(), &titles, &worktrees, true));

    let row = |start: &str| -> String {
        lines
            .iter()
            .find(|line| line.starts_with(start))
            .unwrap_or_else(|| panic!("no row {start}: {lines:#?}"))
            .clone()
    };
    let api = row(" + api");
    let tree = row("   ~/work/shop/.loopness/works/fix/tree/api");
    // The 3 lines of the main folder and of the branch of the worktree come between them.
    let index = |text: &String| lines.iter().position(|line| line == text).unwrap();
    assert_eq!(index(&tree), index(&api) + 4, "{lines:#?}");
    let web = row(" - web");
    let at = |text: &str, column: usize| text.chars().nth(column - 1);
    let magenta = frame::sync_column(70);
    assert!(api.ends_with("~ #"), "{api:?}");
    assert_eq!(at(&api, magenta), Some('~'));
    assert_eq!(at(&tree, magenta), Some('x'), "{tree:?}");
    assert!(
        tree.contains("↑1↓1") && tree.trim_end_matches('x').trim_end().ends_with('1'),
        "{tree:?}"
    );
    assert_eq!(at(&web, magenta), Some(' '));
    assert!(web.ends_with('#'), "{web:?}");
    // The git columns end in the same column in each row.
    let end = magenta - 3;
    for line in [&api, &tree, &web] {
        assert!(
            at(line, end).is_some_and(|c| c.is_ascii_digit()),
            "{line:?}"
        );
        assert_eq!(at(line, end + 1), Some(' '), "{line:?}");
    }
    assert!(lines.iter().any(|line| line == " work: fix"), "{lines:#?}");
    assert!(
        lines
            .iter()
            .any(|line| line == " ~/work/shop/.loopness/works/fix"),
        "{lines:#?}"
    );
    let main = frame::services(&work_list(rows(), &titles, &worktrees, false));
    assert!(
        !main
            .iter()
            .any(|line| line.contains(".loopness/works") || line.contains("work:"))
    );
    assert!(main.iter().all(|line| !line.contains('~')), "{main:#?}");
}

#[test]
fn sc247_the_cells_of_a_worktree() {
    let (clean, worktrees) = work_states();
    let titles = vec!["main".to_string(), "files".to_string()];
    let rows = vec![ServiceRow {
        name: "api",
        cell: Cell::Open,
        state: Some(&clean),
        main_open: false,
        folder: String::new(),
    }];
    let list = work_list(rows, &titles, &worktrees, true);
    let shown = frame::pane(
        &loopness::board::Board::default(),
        &[],
        &list,
        &WaitList::default(),
        40,
        0,
        0,
    );
    let row_of = |key: &str| {
        *shown
            .rows
            .iter()
            .find(|(_, name)| name.as_str() == key)
            .unwrap_or_else(|| panic!("no row {key}: {:?}", shown.rows))
            .0
    };
    let runtimes = std::collections::BTreeMap::new();
    let board = loopness::board::Board::default();
    let tips = frame::Tips {
        board: &board,
        opened: &["api"],
        runtimes: &runtimes,
        agents: &["architect", "codereview"],
        worktrees: Some(&worktrees),
        base: "main",
    };
    let magenta = frame::sync_column(70);

    let tip = |x: usize, key: &str| frame::tooltip(x, row_of(key), 70, &shown, &tips);

    assert_eq!(row_of("worktree:api"), row_of("api") + 4);
    assert_eq!(
        tip(magenta, "api"),
        "Sync the worktree of api with origin/main: 1 new commit. Fast-forward only."
    );
    assert_eq!(
        tip(magenta, "worktree:api"),
        "Close the worktree of api: a check of its changes, then a question."
    );
    assert_eq!(tip(10, "worktree:api"), "");
    assert!(tip(frame::blue_column(70), "api").starts_with("CLI, model and effort of api"));
}

#[test]
fn sc311_the_edges_of_the_frame() {
    // A note with no description: the note alone, with no space before it.
    let mut task = item("B1", "api", "Add login", Status::Build);
    task.note = "round 1".to_string();
    let board = Board {
        next: 2,
        items: vec![task],
        ..Board::default()
    };
    let options = Tasks {
        width: 60,
        color: false,
        done: false,
        head: None,
        closes: false,
    };
    let (lines, _) = frame::tasks(&board, &[], &options);
    assert!(
        lines.iter().any(|line| line == "     [round 1]"),
        "{lines:#?}"
    );

    // A worktree 12 commits behind: the tooltip of its sync cell counts them.
    let (clean, _) = work_states();
    let behind = State {
        branches: vec![Some((13, 12))],
        files: Some(0),
        fetched: true,
        branch: None,
    };
    let worktrees = [(
        "api".to_string(),
        (".loopness/works/fix/tree/api".to_string(), Some(behind)),
    )]
    .into_iter()
    .collect();
    let titles = vec!["main".to_string(), "files".to_string()];
    let rows = || {
        vec![ServiceRow {
            name: "api",
            cell: Cell::Open,
            state: Some(&clean),
            main_open: false,
            folder: String::new(),
        }]
    };
    let list = work_list(rows(), &titles, &worktrees, true);
    let shown = frame::pane(
        &Board::default(),
        &[],
        &list,
        &WaitList::default(),
        30,
        0,
        0,
    );
    let api = *shown
        .rows
        .iter()
        .find(|(_, name)| name.as_str() == "api")
        .unwrap()
        .0;
    let runtimes = std::collections::BTreeMap::new();
    let tips = frame::Tips {
        board: &Board::default(),
        opened: &["api"],
        runtimes: &runtimes,
        agents: &["architect", "codereview"],
        worktrees: Some(&worktrees),
        base: "main",
    };
    assert_eq!(
        frame::tooltip(frame::sync_column(70), api, 70, &shown, &tips),
        "Sync the worktree of api with origin/main: 12 new commits. Fast-forward only."
    );

    // A cell with no room for the numbers shows the arrows only, and a narrow pane keeps the end of
    // the folder of the worktree: 1 cell in a pane of 10.
    let row_at = |width: usize| -> Vec<String> {
        frame::services(&Services {
            width,
            ..work_list(rows(), &titles, &worktrees, true)
        })
    };
    let lines = row_at(26);
    assert!(
        lines.iter().any(|line| line.contains("/api   ↑↓ ")),
        "{lines:#?}"
    );
    let lines = row_at(10);
    assert!(lines.iter().any(|line| line == "   .  x"), "{lines:#?}");
    // A cell of 4 with just room for its numbers keeps them.
    let even = State {
        branches: vec![Some((1, 1))],
        files: Some(0),
        fetched: true,
        branch: None,
    };
    let even_trees = [(
        "api".to_string(),
        (".loopness/works/fix/tree/api".to_string(), Some(even)),
    )]
    .into_iter()
    .collect();
    let lines = frame::services(&Services {
        width: 26,
        ..work_list(rows(), &titles, &even_trees, true)
    });
    assert!(
        lines.iter().any(|line| line.contains("/api ↑1↓1 ")),
        "{lines:#?}"
    );

    // No git columns and no buttons: the worktree row has the folder only. No agents: no row
    // below the line. An empty tooltip has 1 empty row in the place of the version.
    let bare = Services {
        titles: &[],
        buttons: false,
        agents: &[],
        tooltip: "",
        ..work_list(rows(), &titles, &worktrees, true)
    };
    let lines = frame::services(&bare);
    let tree = lines
        .iter()
        .find(|line| line.contains(".loopness/works/fix/tree/api"))
        .unwrap_or_else(|| panic!("no worktree row: {lines:#?}"));
    assert_eq!(tree.trim_end(), "   .loopness/works/fix/tree/api");
    let shown = frame::pane(
        &Board::default(),
        &[],
        &bare,
        &WaitList::default(),
        30,
        0,
        0,
    );
    assert!(
        !shown.rows.values().any(|name| name == "architect"),
        "{:?}",
        shown.rows
    );
    let agent_row = |lines: &[String]| lines.iter().any(|line| line.starts_with(" architect"));
    assert!(!agent_row(&lines), "{lines:#?}");
    assert!(agent_row(&frame::services(&list)));
    let tip = Services {
        tooltip: " ",
        ..work_list(rows(), &titles, &worktrees, true)
    };
    let with_tip = frame::services(&tip);
    let plain = frame::services(&list);
    assert_eq!(with_tip.len(), plain.len());
    assert_eq!(
        with_tip.last().map(String::as_str),
        Some(" "),
        "{with_tip:#?}"
    );
    assert_eq!(plain.last().map(String::as_str), Some(" loopness v0.0.1"));
}

#[test]
fn sc165_the_frame_of_the_hover_row_and_of_a_tooltip() {
    let state = State {
        branches: vec![Some((0, 0))],
        files: Some(0),
        fetched: true,
        branch: None,
    };
    let titles = vec!["main".to_string(), "files".to_string()];
    let rows = || {
        vec![
            ServiceRow {
                name: "api",
                cell: Cell::Open,
                state: Some(&state),
                main_open: false,
                folder: String::new(),
            },
            ServiceRow {
                name: "web",
                cell: Cell::Closed,
                state: Some(&state),
                main_open: false,
                folder: String::new(),
            },
        ]
    };

    let lines = frame::services(&pane_list(rows(), &titles, 40, Some("api"), "Short tip."));

    let plain: Vec<String> = lines.iter().map(|line| strip(line)).collect();
    // The hover row is dark grey, and the other rows stay black.
    assert!(
        lines[3].starts_with("\x1b[38;5;231;48;5;237m"),
        "{:?}",
        lines[3]
    );
    assert!(
        lines[6].starts_with("\x1b[38;5;231;48;5;16m"),
        "{:?}",
        lines[6]
    );
    // The blue cell is the last cell of the row, after 2 empty cells, also for an agent.
    for at in [3, 6, 10, 11] {
        assert!(lines[at].contains("\x1b[38;2;0;0;255m▇"), "{:?}", lines[at]);
        assert_eq!(
            plain[at].chars().count(),
            frame::blue_column(40),
            "{:?}",
            plain[at]
        );
        assert!(plain[at].ends_with("  ▇"), "{:?}", plain[at]);
    }
    assert!(
        plain[3].ends_with("✓      0  ▇"),
        "the columns end before the blue cell"
    );
    // The tooltip in the last row, in grey.
    assert_eq!(plain.last().unwrap(), " Short tip.");
    assert!(lines.last().unwrap().starts_with("\x1b[90;48;5;16m"));
    assert_eq!(
        plain[plain.len() - 2],
        "─".repeat(40),
        "the line above stays"
    );

    let long = "Open the pane of api and start Claude Code in it, then wait.";
    let plain: Vec<String> = frame::services(&pane_list(rows(), &titles, 40, None, long))
        .iter()
        .map(|line| strip(line))
        .collect();
    assert_eq!(
        plain[plain.len() - 2],
        " Open the pane of api and start Claude"
    );
    assert_eq!(plain[plain.len() - 1], " Code in it, then wait.");
    let longer = "Open the pane of api and start Claude Code in it. Then wait for the input line of its CLI, and send the task.";
    let plain: Vec<String> = frame::services(&pane_list(rows(), &titles, 40, None, longer))
        .iter()
        .map(|line| strip(line))
        .collect();
    assert!(plain.last().unwrap().ends_with('…'), "{plain:?}");
    let before = strip(&frame::services(&pane_list(rows(), &titles, 40, None, ""))[3]);
    assert_eq!(plain[3], before, "the service rows do not move");
}

#[test]
fn sc166_the_tooltip_of_each_button_of_the_board() {
    let mut board = Board::default();
    board
        .items
        .push(item("B1", "api", "Add login", Status::Planned));
    let state = State::default();
    let titles = vec!["main".to_string(), "files".to_string()];
    let rows = vec![
        ServiceRow {
            name: "api",
            cell: Cell::Open,
            state: Some(&state),
            main_open: false,
            folder: String::new(),
        },
        ServiceRow {
            name: "web",
            cell: Cell::Closed,
            state: Some(&state),
            main_open: false,
            folder: String::new(),
        },
    ];
    let width = 50;
    let shown = frame::pane(
        &board,
        &[],
        &pane_list(rows, &titles, width, None, ""),
        &WaitList::default(),
        30,
        0,
        0,
    );
    let row_of = |key: &str| *shown.rows.iter().find(|(_, k)| *k == key).unwrap().0;
    let close_row = *shown.closes.keys().next().unwrap();
    let mut runtimes = std::collections::BTreeMap::new();
    for agent in ["api", "web", "architect", "codereview"] {
        runtimes.insert(
            agent.to_string(),
            (
                "Claude Code".to_string(),
                "Claude Code · Opus 5.5 / high".to_string(),
            ),
        );
    }
    let tips = frame::Tips {
        board: &board,
        opened: &["api", "architect"],
        runtimes: &runtimes,
        agents: &["architect", "codereview"],
        worktrees: None,
        base: "main",
    };
    let tip = |x: usize, y: usize| frame::tooltip(x, y, width, &shown, &tips);

    assert_eq!(
        tip(frame::close_column(width), close_row),
        "Remove B1 from the board: Add login"
    );
    assert_eq!(tip(10, close_row), "", "the text of a task is no button");
    assert_eq!(
        tip(frame::blue_column(width), row_of("api")),
        "CLI, model and effort of api: Claude Code · Opus 5.5 / high. Click to change them."
    );
    assert_eq!(tip(5, row_of("api")), "Go to the pane of api.");
    assert_eq!(
        tip(5, row_of("web")),
        "Open the pane of web and start Claude Code in it."
    );
    assert_eq!(tip(5, row_of("architect")), "");
    assert_eq!(
        tip(frame::blue_column(width) + 1, row_of("architect")),
        "CLI, model and effort of architect: Claude Code · Opus 5.5 / high. Click to change them."
    );
}

#[test]
fn sc372_the_time_of_the_next_pass() {
    let now = Instant::now();
    let idle = Duration::from_secs(2);
    let ms = Duration::from_millis;
    // The time now is 100 seconds after 1970.
    let next = |resized_until, hover_until, tip_until| {
        pane::next_period(idle, now, resized_until, hover_until, (tip_until, 100.0))
    };

    assert_eq!(next(None, None, None), idle);
    // After a new size: 0.5 seconds, until the time after the new size ends.
    assert_eq!(next(Some(now + ms(1000)), None, None), ms(500));
    assert_eq!(next(Some(now), None, None), idle);
    // The pass comes when the hover row ends, and when the tooltip of a title-line button ends.
    assert_eq!(next(None, Some(now + ms(300)), None), ms(300));
    assert_eq!(next(None, None, Some(100.25)), ms(250));
    // 50 ms or more.
    assert_eq!(next(None, Some(now), None), ms(50));
    assert_eq!(next(None, None, Some(99.0)), ms(50));
}

/// The git state of a folder at origin, on the branch `branch`.
fn on_branch(branch: &str) -> State {
    State {
        branches: vec![Some((0, 0))],
        files: Some(0),
        fetched: true,
        branch: Some(branch.to_string()),
    }
}

/// The row of the service `name` of the project `~/shop`.
fn shop_row<'a>(name: &'a str, cell: Cell, state: &'a State, main_open: bool) -> ServiceRow<'a> {
    ServiceRow {
        name,
        cell,
        state: Some(state),
        main_open,
        folder: format!("~/shop/{name}"),
    }
}

/// The index of the first line of `plain` that starts with `start`.
fn index_of(plain: &[String], start: &str) -> usize {
    plain
        .iter()
        .position(|line| line.starts_with(start))
        .unwrap_or_else(|| panic!("no line {start:?}: {plain:#?}"))
}

#[test]
fn sc500_the_lines_of_a_service_in_the_main_session() {
    let api = on_branch("feat/x");
    let web = on_branch("main");
    let titles = vec!["main".to_string(), "files".to_string()];
    let rows = vec![
        shop_row("api", Cell::Open, &api, true),
        shop_row("web", Cell::Closed, &web, false),
    ];

    let lines = frame::services(&pane_list(rows, &titles, 70, None, ""));

    let plain: Vec<String> = lines.iter().map(|line| strip(line)).collect();
    let api_row = index_of(&plain, " ▇ api");
    let web_row = index_of(&plain, " ▇ web");
    assert_eq!(plain[api_row + 1], "   feat/x");
    assert_eq!(plain[api_row + 2], "   ~/shop/api");
    assert_eq!(plain[web_row + 1], "   main");
    assert_eq!(plain[web_row + 2], "   ~/shop/web");
    // No worktree line: the next service, then the line above the agents.
    assert_eq!(web_row, api_row + 3);
    assert_eq!(plain[web_row + 3], "─".repeat(70));
    assert!(
        lines[api_row + 1].contains("\x1b[38;5;136mfeat/x"),
        "dark yellow: {:?}",
        lines[api_row + 1]
    );
    assert!(lines[web_row + 1].contains("\x1b[90mmain"), "grey");
    for row in [api_row + 2, web_row + 2] {
        assert!(lines[row].contains("\x1b[90m~/shop/"), "{:?}", lines[row]);
        assert!(!lines[row].contains("\x1b[38;2;0;0;255m"), "no blue cell");
    }
    // The row of each service keeps its cell, its git columns and its blue cell.
    assert!(lines[api_row].contains("\x1b[38;5;46m▇"));
    assert!(lines[web_row].contains("\x1b[38;5;234m▇"));
    for row in [api_row, web_row] {
        assert!(plain[row].ends_with("✓      0  ▇"), "{:?}", plain[row]);
        assert!(lines[row].contains("\x1b[38;2;0;0;255m▇"));
    }
}

/// The worktree of `api` in the work `fix`, with its folder for a person.
fn tree_of(
    folder: &str,
    state: State,
) -> std::collections::BTreeMap<String, (String, Option<State>)> {
    [("api".to_string(), (folder.to_string(), Some(state)))]
        .into_iter()
        .collect()
}

#[test]
fn sc501_the_lines_of_a_service_in_a_work() {
    let main = on_branch("main");
    let tree = State {
        branches: vec![Some((1, 1))],
        files: Some(1),
        ..on_branch("work/fix")
    };
    let worktrees = tree_of("~/shop/.loopness/works/fix/tree/api", tree);
    let titles = vec!["main".to_string(), "files".to_string()];
    let rows = vec![
        shop_row("api", Cell::Open, &main, false),
        shop_row("web", Cell::Closed, &main, false),
    ];

    let lines = frame::services(&Services {
        color: true,
        ..work_list(rows, &titles, &worktrees, true)
    });

    let plain: Vec<String> = lines.iter().map(|line| strip(line)).collect();
    let api_row = index_of(&plain, " ▇ api");
    let web_row = index_of(&plain, " ▇ web");
    assert_eq!(plain[api_row + 1], "   main");
    assert_eq!(plain[api_row + 2], "   ~/shop/api");
    assert_eq!(plain[api_row + 3], "   work/fix");
    let tree_row = &plain[api_row + 4];
    assert!(
        tree_row.starts_with("   ~/shop/.loopness/works/fix/tree/api ")
            && tree_row.contains("↑1↓1"),
        "{tree_row:?}"
    );
    assert!(
        lines[api_row + 4].contains("\x1b[38;5;196m▇"),
        "the red cell"
    );
    assert_eq!(web_row, api_row + 5);
    assert_eq!(plain[web_row + 1], "   main");
    assert_eq!(plain[web_row + 2], "   ~/shop/web");
    assert_eq!(plain[web_row + 3], "─".repeat(70), "no worktree line");
    assert!(
        lines[api_row + 3].contains("\x1b[38;5;28mwork/fix"),
        "dark green: {:?}",
        lines[api_row + 3]
    );
    assert!(lines[api_row + 1].contains("\x1b[90mmain"), "grey");
}

#[test]
fn sc505_a_path_with_no_room() {
    let long = "~/a-long-folder-name-of-40-characters-here/shop";
    let main = State {
        branch: Some("feature/a-branch-with-a-very-long-name-and-its-end".to_string()),
        ..on_branch("")
    };
    let worktrees = tree_of(
        &format!("{long}/.loopness/works/fix/tree/api"),
        on_branch("work/fix"),
    );
    let titles = vec!["main".to_string(), "files".to_string()];
    let rows = vec![ServiceRow {
        folder: format!("{long}/api"),
        ..shop_row("api", Cell::Open, &main, true)
    }];

    let lines = frame::services(&Services {
        width: 40,
        ..work_list(rows, &titles, &worktrees, true)
    });

    let api = index_of(&lines, " + api");
    // The last cell of the git columns: 3 cells before the magenta cell.
    let end = frame::sync_column(40) - 3;
    assert!(
        lines[api]
            .chars()
            .nth(end - 1)
            .is_some_and(|c| c.is_ascii_digit())
    );
    let folder = &lines[api + 2];
    assert!(
        folder.starts_with("   …") && folder.ends_with("/shop/api"),
        "{folder:?}"
    );
    assert_eq!(folder.chars().count(), end, "{folder:?}");
    // The worktree row: its path, 1 empty cell, then its git columns (main 7, 2 spaces, files 5).
    let tree = &lines[api + 4];
    let path = end - (7 + 2 + 5) - 1;
    let head: String = tree.chars().take(path).collect();
    assert!(
        head.starts_with("   …") && head.ends_with("/tree/api"),
        "{tree:?}"
    );
    assert_eq!(tree.chars().nth(path), Some(' '), "{tree:?}");
    let branch = &lines[api + 1];
    assert!(
        branch.starts_with("   …") && branch.ends_with("-and-its-end"),
        "{branch:?}"
    );
    assert_eq!(branch.chars().count(), end, "{branch:?}");
}

/// The names of the 8 services of SC506.
const EIGHT: [&str; 8] = ["s1", "s2", "s3", "s4", "s5", "s6", "s7", "s8"];

/// A board with 30 tasks of `s1`: more lines than each pane of the tests.
fn long_board() -> Board {
    Board {
        next: 31,
        items: (1..=30)
            .map(|number| item(&format!("B{number}"), "s1", "A task", Status::Planned))
            .collect(),
        ..Board::default()
    }
}

/// The frame of a board pane of `height` rows with the services `names` of the main session, in
/// the text form, 50 cells wide.
fn main_frame(
    names: &[&'static str],
    height: usize,
    scroll: usize,
    services_scroll: usize,
) -> frame::PaneFrame {
    let state = on_branch("main");
    let titles = vec!["main".to_string(), "files".to_string()];
    let rows = names
        .iter()
        .map(|name| shop_row(name, Cell::Closed, &state, false))
        .collect();
    let list = Services {
        color: false,
        ..pane_list(rows, &titles, 50, None, "")
    };
    frame::pane(
        &long_board(),
        &[],
        &list,
        &WaitList::default(),
        height,
        scroll,
        services_scroll,
    )
}

#[test]
fn sc506_the_limit_of_the_service_box() {
    let shown = main_frame(&EIGHT, 40, 0, 0);

    let lines = &shown.lines;
    assert_eq!(lines.len(), 40);
    // The task list has the first 20 rows: its own `lines:` row is the last of them.
    assert!(lines[19].starts_with(" lines: 0 above,"), "{lines:#?}");
    // The service box is the last 20 rows.
    assert_eq!(lines[20], "", "{lines:#?}");
    assert!(lines[21].starts_with(" SERVICES"), "{lines:#?}");
    assert_eq!(shown.services_top, 21);
    // The area: the first 11 rows of the services, then the `lines:` row.
    assert!(lines[23].starts_with(" - s1"), "{lines:#?}");
    assert!(lines[32].starts_with(" - s4"), "{lines:#?}");
    assert_eq!(lines[33], "   main");
    assert_eq!(lines[34], " lines: 0 above, 13 below");
    assert!(lines[36].starts_with(" architect"), "{lines:#?}");
    assert!(lines[37].starts_with(" codereview"), "{lines:#?}");
    assert_eq!(lines[39], " loopness v0.0.1");
}

#[test]
fn sc507_a_box_that_needs_fewer_rows() {
    let shown = main_frame(&EIGHT[..2], 40, 0, 0);

    let lines = &shown.lines;
    assert_eq!(lines.len(), 40);
    assert!(lines[25].starts_with(" lines: 0 above,"), "{lines:#?}");
    assert_eq!(lines[26], "", "{lines:#?}");
    assert!(lines[27].starts_with(" SERVICES"), "{lines:#?}");
    assert_eq!(shown.services_top, 27);
    assert!(
        !lines[26..].iter().any(|line| line.contains("lines:")),
        "{lines:#?}"
    );
    assert_eq!(lines[39], " loopness v0.0.1");
}

#[test]
fn sc508_the_wheel_on_the_service_box() {
    let start = main_frame(&EIGHT, 40, 0, 0);

    let shown = main_frame(&EIGHT, 40, 0, 3);

    assert_eq!(shown.lines[34], " lines: 3 above, 10 below");
    assert!(shown.lines[23].starts_with(" - s2"), "{:#?}", shown.lines);
    assert_eq!(shown.services_scroll, 3);
    assert_eq!(
        shown.lines[..20],
        start.lines[..20],
        "the task list does not move"
    );
    let end = main_frame(&EIGHT, 40, 0, 13);
    assert_eq!(end.lines[34], " lines: 13 above, 0 below");
    let past = main_frame(&EIGHT, 40, 0, 16);
    assert_eq!(past.lines, end.lines, "1 more step changes nothing");
    assert_eq!(past.services_scroll, 13);
    // The task list moves with its own scroll position, and the rows of the services do not.
    let tasks = main_frame(&EIGHT, 40, 3, 0);
    assert!(
        tasks.lines[19].starts_with(" lines: 3 above,"),
        "{:#?}",
        tasks.lines
    );
    assert_eq!(tasks.lines[20..], start.lines[20..]);
}

#[test]
fn sc509_the_click_areas_after_a_scroll() {
    let shown = main_frame(&EIGHT, 40, 0, 3);

    let key = |row: usize| shown.rows.get(&row).map(String::as_str);
    // A row counts from 1: the line with the index 23 is the row 24.
    assert!(shown.lines[23].starts_with(" - s2"));
    assert_eq!(key(24), Some("s2"));
    assert_eq!(shown.lines[24], "   main");
    assert_eq!(key(25), None, "line 1 has no key");
    assert!(shown.lines[34].starts_with(" lines:"));
    assert_eq!(key(35), None, "the `lines:` row has no key");
    assert_eq!(key(37), Some("architect"));

    // In the board of a work, the worktree row has its key at its row on the screen.
    let (clean, worktrees) = work_states();
    let titles = vec!["main".to_string(), "files".to_string()];
    let rows = vec![
        shop_row("api", Cell::Open, &clean, false),
        shop_row("web", Cell::Closed, &clean, false),
    ];
    let list = work_list(rows, &titles, &worktrees, true);
    let work = frame::pane(
        &Board::default(),
        &[],
        &list,
        &WaitList::default(),
        30,
        0,
        2,
    );
    let at = work
        .lines
        .iter()
        .position(|line| line.contains("tree/api"))
        .unwrap_or_else(|| panic!("no worktree row: {:#?}", work.lines));
    assert_eq!(
        work.rows.get(&(at + 1)).map(String::as_str),
        Some("worktree:api"),
        "{:?}",
        work.rows
    );
    assert!(
        work.lines
            .iter()
            .any(|line| line.starts_with(" lines: 2 above,"))
    );
}

#[test]
fn sc510_a_low_pane() {
    let state = on_branch("main");
    let mut worktrees = tree_of("~/shop/.loopness/works/fix/tree/api", on_branch("work/fix"));
    worktrees.insert(
        "web".to_string(),
        (
            "~/shop/.loopness/works/fix/tree/web".to_string(),
            Some(on_branch("work/fix")),
        ),
    );
    let titles = vec!["main".to_string(), "files".to_string()];
    let rows = vec![
        shop_row("api", Cell::Open, &state, false),
        shop_row("web", Cell::Open, &state, false),
    ];
    let list = work_list(rows, &titles, &worktrees, true);

    let shown = frame::pane(
        &Board::default(),
        &[],
        &list,
        &WaitList::default(),
        20,
        0,
        0,
    );

    let lines = &shown.lines;
    assert_eq!(lines.len(), 20, "{lines:#?}");
    assert!(lines[8].starts_with(" SERVICES"), "{lines:#?}");
    assert!(lines[10].starts_with(" + api"), "{lines:#?}");
    assert_eq!(lines[11], " lines: 0 above, 9 below");
    assert!(lines[13].starts_with(" architect"), "{lines:#?}");
    assert!(lines[14].starts_with(" codereview"), "{lines:#?}");
    assert_eq!(lines[16], " work: fix");
    assert_eq!(lines[17], " ~/work/shop/.loopness/works/fix");
    assert_eq!(lines[19], " loopness v0.0.1");
}

/// The tests of the section `WAITS` (SC583 to SC592).
mod waits_section {
    use super::{item, long_board, on_branch, pane_list, shop_row, strip};
    use loopness::board::frame::{self, Cell, PaneFrame, Services, Tips, WaitList};
    use loopness::board::messages::{End, Fact, Message};
    use loopness::board::pull;
    use loopness::board::waits::{self, CommitWait, Kind, PullWait, ReviewerWait, Store, Waits};
    use loopness::board::{Board, Item, Status};
    use loopness::config::Ship;
    use loopness::messaging::log::parse_stamp;
    use loopness::vcs::{Check, Outcome, PullRequest, PullState};
    use std::time::Duration;

    const HEAD: &str = "2026-12-12T11:39:00Z";
    const NOW: &str = "2026-12-12T12:01:30Z";

    pub fn check(name: &str, outcome: Outcome) -> Check {
        Check {
            name: name.to_string(),
            outcome,
            started: String::new(),
            ended: String::new(),
        }
    }

    /// Pull request 83 with `passed`, `failed`, `skipped` and `running` checks.
    fn pull(passed: usize, failed: usize, skipped: usize, running: usize) -> PullRequest {
        let mut checks = vec![check("tests", Outcome::Success); passed];
        checks.extend(vec![check("quality", Outcome::Failure); failed]);
        checks.extend(vec![check("docs", Outcome::Skipped); skipped]);
        checks.extend(vec![check("mutants", Outcome::Running); running]);
        PullRequest {
            number: 83,
            url: "https://github.com/octo/api/pull/83".to_string(),
            base: "main".to_string(),
            head: "a".repeat(40),
            state: PullState::Open,
            mergeable: None,
            merge_commit: None,
            checks,
        }
    }

    fn read(pull: Option<PullRequest>) -> Waits {
        Waits {
            pulls: vec![PullWait {
                tasks: vec!["B1".to_string()],
                since: HEAD.to_string(),
                pull,
                ..PullWait::none("api", "feat/x")
            }],
            commits: Vec::new(),
            ..Waits::default()
        }
    }

    fn board_of(items: Vec<Item>) -> Board {
        Board {
            next: 9,
            items,
            ..Board::default()
        }
    }

    fn pr_board() -> Board {
        board_of(vec![item("B1", "api", "Login", Status::Pr)])
    }

    /// The text of the only row.
    fn text(board: &Board, waits: &Waits, ship: Ship) -> String {
        let rows = waits::rows(board, waits, ship);
        assert_eq!(rows.len(), 1, "{rows:?}");
        rows[0].text.clone()
    }

    /// The pane of `height` rows and `width` cells with the service `api` and the section of `rows`.
    fn pane(
        board: &Board,
        rows: Vec<waits::Row>,
        (width, height): (usize, usize),
        (scroll, waits_scroll): (usize, usize),
        (color, hover): (bool, Option<&str>),
    ) -> PaneFrame {
        let state = on_branch("main");
        let titles = vec!["main".to_string(), "files".to_string()];
        let services = vec![shop_row("api", Cell::Closed, &state, false)];
        let list = Services {
            color,
            ..pane_list(services, &titles, width, hover, "")
        };
        let waits = WaitList {
            rows,
            now: parse_stamp(NOW).unwrap(),
            scroll: waits_scroll,
        };
        frame::pane(board, &[], &list, &waits, height, scroll, 0)
    }

    #[test]
    fn sc583_the_section_in_the_frame() {
        let mut board = long_board();
        board.items.push(item("B40", "api", "Logout", Status::Pr));
        board.items.push(item("B1", "api", "Login", Status::Pr));
        let rows = waits::rows(&board, &read(Some(pull(14, 0, 1, 6))), Ship::Ask);
        assert_eq!(rows.len(), 1, "2 tasks of 1 service have 1 row: {rows:?}");

        for scroll in [0, 7] {
            let shown = pane(&board, rows.clone(), (50, 40), (scroll, 0), (false, None));

            let lines = &shown.lines;
            assert_eq!(lines.len(), 40);
            let title = lines.iter().position(|line| line == " WAITS (1)").unwrap();
            assert_eq!(shown.waits_top, title + 1);
            assert_eq!(
                lines[title + 1],
                " ▅ api  PR 83: 15 of 21 checks             22 min"
            );
            assert_eq!(lines[title + 1].chars().count(), 49);
            assert_eq!(lines[title + 2], "");
            assert!(lines[title + 3].starts_with(" SERVICES"), "{lines:#?}");
            assert_eq!(shown.services_top, title + 3);
            assert!(lines[title - 1].starts_with(&format!(" lines: {scroll} above,")));
            let key = shown.rows.get(&(title + 2)).map(String::as_str);
            assert_eq!(key, Some("wait:pr:api"));
            assert_eq!(shown.rows.get(&(title + 1)), None, "the title is no row");
        }

        // The time goes away first, then the end of the text.
        let narrow = |width: usize| {
            let shown = pane(&board, rows.clone(), (width, 40), (0, 0), (false, None));
            shown.lines[shown.waits_top].clone()
        };
        assert_eq!(narrow(41), " ▅ api  PR 83: 15 of 21 checks    22 min");
        assert_eq!(narrow(39), " ▅ api  PR 83: 15 of 21 checks  22 min");
        assert_eq!(narrow(38), " ▅ api  PR 83: 15 of 21 checks");
        assert_eq!(narrow(20), " ▅ api  PR 83: 15 o");
    }

    #[test]
    fn sc583_the_hover_row_and_the_tooltip() {
        let board = board_of(vec![
            item("B1", "api", "Login", Status::Pr),
            item("B2", "api", "Logout", Status::Ship),
        ]);
        let rows = waits::rows(&board, &Waits::default(), Ship::Person);
        let hover = Some("wait:pr:api");

        let shown = pane(&board, rows, (60, 40), (0, 0), (true, hover));

        let first = shown.waits_top;
        let title = &shown.lines[first - 1];
        assert!(title.starts_with("\x1b[38;5;231;48;5;16;1m WAITS (2)"));
        assert!(shown.lines[first].starts_with("\x1b[38;5;231;48;5;237m"));
        assert!(shown.lines[first + 1].starts_with("\x1b[38;5;231;48;5;16m"));
        for at in [first, first + 1] {
            assert!(shown.lines[at].contains("\x1b[38;5;214m▅"));
        }
        assert!(strip(&shown.lines[first]).starts_with(" ▅ api  the pull request"));
        let tips = Tips {
            agents: &["architect", "codereview"],
            opened: &[],
            board: &board,
            runtimes: &Default::default(),
            worktrees: None,
            base: "main",
        };
        assert_eq!(
            frame::tooltip(5, first + 1, 60, &shown, &tips),
            "Show the pull request that the board waits for in api."
        );
        assert_eq!(
            frame::tooltip(5, first + 2, 60, &shown, &tips),
            "Show the commit that the board waits for in api."
        );

        // The loader: 1 character each 150 ms, over the cell of the loader of each row.
        let at = |ms: u64| frame::loaders(&shown, hover, Duration::from_millis(ms));
        let marks = loopness::review::boxes::LOADER;
        let expected = |mark: char| {
            format!(
                "\x1b[{};2H\x1b[38;5;231;48;5;237;38;5;214m{mark}\x1b[0m\x1b[{};2H\x1b[38;5;231;48;5;16;38;5;214m{mark}\x1b[0m",
                first + 1,
                first + 2
            )
        };
        assert_eq!(at(0), expected(marks[0]));
        assert_eq!(at(149), expected(marks[0]));
        assert_eq!(at(150), expected(marks[1]));
        assert_eq!(at(1500), expected(marks[0]), "10 frames, then again");
    }

    #[test]
    fn sc584_the_text_of_each_state() {
        let board = pr_board();
        let of = |waits: &Waits| text(&board, waits, Ship::Person);
        assert_eq!(of(&Waits::default()), "the pull request");
        assert_eq!(of(&read(None)), "the pull request");
        for (pull, expected) in [
            (pull(0, 0, 0, 0), "PR 83: no check yet"),
            (pull(14, 0, 1, 6), "PR 83: 15 of 21 checks"),
            (pull(13, 1, 1, 6), "PR 83: 15 of 21 checks, 1 failed"),
            (pull(3, 0, 1, 0), "PR 83: passed, the merge is next"),
            (pull(3, 1, 0, 0), "PR 83: 1 check failed"),
            (pull(3, 2, 0, 0), "PR 83: 2 checks failed"),
        ] {
            assert_eq!(of(&read(Some(pull))), expected);
        }
        for (state, expected) in [
            (PullState::Merged, "PR 83: merged"),
            (PullState::Closed, "PR 83: closed"),
        ] {
            let pull = PullRequest {
                state,
                ..pull(1, 0, 0, 1)
            };
            assert_eq!(of(&read(Some(pull))), expected);
        }

        // A read that failed keeps the pull request of the last good read.
        let failed = || PullWait {
            service: "api".to_string(),
            problem: Some("no network".to_string()),
            ..PullWait::default()
        };
        let mut waits = read(Some(pull(1, 0, 0, 1)));
        let before = waits.pulls[0].clone();
        waits.set_pulls(vec![failed()]);
        assert_eq!(of(&waits), "PR 83: cannot read GitHub");
        assert_eq!(waits.pulls[0].read, before.read);
        assert_eq!(waits.pulls[0].pull, before.pull);
        waits.set_pulls(vec![before.clone()]);
        assert_eq!(of(&waits), "PR 83: 1 of 2 checks");
        let mut waits = Waits::default();
        waits.set_pulls(vec![failed()]);
        assert_eq!(of(&waits), "the pull request: cannot read GitHub");

        // The pull request has the work of a different task.
        let mut other = read(Some(pull(1, 0, 0, 1)));
        other.pulls[0].tasks = vec!["B7".to_string()];
        assert_eq!(of(&other), "the pull request");
        other.pulls[0].service = "web".to_string();
        assert_eq!(of(&other), "the pull request");
    }

    #[test]
    fn sc584_the_time_of_the_wait() {
        let mut board = pr_board();
        let since =
            |board: &Board, waits: &Waits| waits::rows(board, waits, Ship::Person)[0].since.clone();
        let good = read(Some(pull(1, 0, 0, 1)));
        assert_eq!(since(&board, &good), HEAD);
        // No pull request: the last change of the oldest task.
        assert_eq!(since(&board, &read(None)), "2026-12-12T10:00:00Z");
        let mut second = item("B2", "api", "Logout", Status::Pr);
        second.updated = "2026-12-12T09:00:00Z".to_string();
        board.items.push(second);
        assert_eq!(since(&board, &read(None)), "2026-12-12T09:00:00Z");
        // After a start: the first read of the head commit, when the task did not change since.
        board.items.truncate(1);
        board.items[0].pull = Some(pull::Seen {
            branch: "feat/x".to_string(),
            head: "a".repeat(40),
            since: HEAD.to_string(),
            told: Vec::new(),
        });
        assert_eq!(since(&board, &Waits::default()), HEAD);
        board.items[0].updated = NOW.to_string();
        assert_eq!(since(&board, &Waits::default()), NOW);

        let now = parse_stamp(NOW).unwrap();
        assert_eq!(waits::time_text(HEAD, now), "22 min");
        assert_eq!(waits::time_text("no time", now), "");
        for (seconds, expected) in [
            (-5, "0 min"),
            (59, "0 min"),
            (60, "1 min"),
            (3599, "59 min"),
            (3600, "1 h"),
            (7199, "1 h"),
            (7200, "2 h"),
        ] {
            assert_eq!(waits::span(seconds), expected);
        }
        assert!(waits::seconds_now() > now);
    }

    #[test]
    fn sc587_the_tasks_of_the_popup() {
        let board = board_of(vec![
            item("B1", "api", "Login", Status::Pr),
            item("B2", "api", "Logout", Status::Build),
            item("B3", "web", "Page", Status::Pr),
        ]);

        let tasks = waits::tasks(&board, Kind::Pull, "api");

        assert_eq!(tasks, [&board.items[0]]);
    }

    #[test]
    fn sc585_the_text_of_a_ship_task() {
        let mut board = board_of(vec![
            item("B1", "api", "Login", Status::Ship),
            item("B2", "api", "Logout", Status::Ship),
        ]);
        board.items[0].ship_at = Some(NOW.to_string());
        board.items[1].ship_at = Some(HEAD.to_string());
        let of = |ship: Ship| text(&board, &Waits::default(), ship);
        assert_eq!(of(Ship::Person), "your commit");
        assert_eq!(of(Ship::Ask), "the ship dispatch, or your commit");
        assert_eq!(of(Ship::Auto), "the ship dispatch, or your commit");
        let rows = waits::rows(&board, &Waits::default(), Ship::Person);
        assert_eq!(rows[0].since, HEAD, "the oldest task");
        assert_eq!(rows[0].key, "wait:ship:api");

        // The pull requests come first, and each kind has its own row.
        board.items.push(item("B3", "web", "Page", Status::Pr));
        board.items.push(item("B4", "api", "Mail", Status::Pr));
        let rows = waits::rows(&board, &Waits::default(), Ship::Person);
        let keys: Vec<&str> = rows.iter().map(|row| row.key.as_str()).collect();
        assert_eq!(keys, ["wait:pr:web", "wait:pr:api", "wait:ship:api"]);
        assert_eq!(waits::of_key("wait:pr:web"), Some((Kind::Pull, "web")));
        assert_eq!(waits::of_key("wait:ship:api"), Some((Kind::Commit, "api")));
        assert_eq!(
            waits::of_key("wait:reviewer:codereview-api"),
            Some((Kind::Reviewer, "codereview-api"))
        );
        for key in ["api", "wait:api", "wait:build:api", "worktree:api"] {
            assert_eq!(waits::of_key(key), None, "{key}");
        }
    }

    #[test]
    fn sc586_no_wait() {
        let board = board_of(vec![
            item("B1", "api", "Login", Status::Build),
            item("B2", "api", "Logout", Status::Review),
            item("B3", "web", "Page", Status::Planned),
        ]);
        let rows = waits::rows(&board, &read(Some(pull(1, 0, 0, 1))), Ship::Ask);
        assert_eq!(rows, Vec::new());

        let shown = pane(&board, rows, (50, 24), (0, 0), (false, None));

        assert!(!shown.lines.iter().any(|line| line.contains("WAITS")));
        assert_eq!(shown.lines.len(), 24);
        assert_eq!(shown.waits_top, shown.services_top);
        assert!(shown.lines[shown.services_top].starts_with(" SERVICES"));
        assert_eq!(frame::loaders(&shown, None, Duration::ZERO), "");
    }

    #[test]
    fn sc590_the_limit_of_the_section() {
        let board = board_of(
            super::EIGHT
                .iter()
                .enumerate()
                .map(|(at, name)| item(&format!("B{at}"), name, "Work", Status::Ship))
                .collect(),
        );
        let rows = waits::rows(&board, &Waits::default(), Ship::Person);
        let section = |height: usize, scroll: usize| {
            let shown = pane(
                &board,
                rows.clone(),
                (60, height),
                (0, scroll),
                (false, None),
            );
            let lines = shown.lines[shown.waits_top - 1..shown.services_top - 1].to_vec();
            (lines, shown)
        };

        let (lines, shown) = section(24, 0);
        assert_eq!(shown.lines.len(), 24);
        assert_eq!(lines.len(), 6);
        assert_eq!(lines[0], " WAITS (8)");
        assert!(lines[4].starts_with(" ▅ s4  your commit"), "{lines:#?}");
        assert_eq!(lines[5], " lines: 0 above, 4 below");
        // The rows below the title have the keys, and the `lines:` row has none.
        let keys = |shown: &PaneFrame| -> Vec<(usize, String)> {
            let top = shown.waits_top;
            let own = shown
                .rows
                .iter()
                .filter(|(_, key)| key.starts_with("wait:"));
            own.map(|(y, key)| (y - top, key.replace("wait:ship:", "")))
                .collect()
        };
        let named = |names: [&str; 4]| -> Vec<(usize, String)> {
            (1..).zip(names.map(str::to_string)).collect()
        };
        assert_eq!(keys(&shown), named(["s1", "s2", "s3", "s4"]));
        // A scroll in its limits, with the keys of the rows that show.
        let (lines, shown) = section(24, 99);
        assert_eq!(shown.waits_scroll, 4);
        assert_eq!(lines[5], " lines: 4 above, 0 below");
        assert_eq!(keys(&shown), named(["s5", "s6", "s7", "s8"]));

        // 1 row and the `lines:` row at least: each row can show in a low pane.
        for height in [8, 11] {
            let (lines, shown) = section(height, 2);
            assert_eq!(lines.len(), 3, "{lines:#?}");
            assert_eq!(lines[2], " lines: 2 above, 5 below");
            assert!(lines[1].starts_with(" ▅ s3"), "{lines:#?}");
            assert_eq!(keys(&shown), vec![(1, "s3".to_string())]);
        }
        assert_eq!(section(15, 0).0.len(), 3);
        assert_eq!(section(16, 0).0.len(), 4);
        // All rows fit.
        let (lines, shown) = section(36, 0);
        assert_eq!(lines.len(), 9);
        assert!(lines[8].starts_with(" ▅ s8"), "{lines:#?}");
        assert_eq!(keys(&shown).len(), 8, "the last row has its key too");
    }

    /// The reviewer `name` that is idle since `HEAD`: 22 minutes before `NOW`.
    fn stuck(name: &str) -> ReviewerWait {
        ReviewerWait {
            name: name.to_string(),
            services: vec!["api (idle)".to_string()],
            since: HEAD.to_string(),
            told: "2026-12-12T11:44:00Z".to_string(),
        }
    }

    #[test]
    fn sc592_the_red_row_in_the_frame() {
        let board = board_of(vec![
            item("B1", "api", "Login", Status::Pr),
            item("B2", "api", "Logout", Status::Ship),
        ]);
        let mut waits = read(Some(pull(1, 0, 0, 1)));
        waits.reviewers = vec![stuck("codereview-api")];
        let rows = waits::rows(&board, &waits, Ship::Person);
        let keys: Vec<&str> = rows.iter().map(|row| row.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "wait:reviewer:codereview-api",
                "wait:pr:api",
                "wait:ship:api"
            ]
        );

        let plain = pane(&board, rows.clone(), (60, 40), (0, 0), (false, None));
        let first = plain.waits_top;
        assert_eq!(plain.lines[first - 1], " WAITS (3)");
        assert_eq!(plain.lines[first], "   codereview-api  idle for 22 min");
        assert!(plain.lines[first + 1].starts_with(" ▅ api             PR 83"));
        // The loader moves in the 2 other rows only: the row of the screen is 1 more than its index.
        let loaders = frame::loaders(&plain, None, Duration::ZERO);
        assert_eq!(
            loaders.matches("\x1b[38;5;231;48;5;16;38;5;214m").count(),
            2
        );
        assert!(
            !loaders.contains(&format!("\x1b[{};2H", first + 1)),
            "{loaders:?}"
        );
        // A narrow pane cuts the end.
        let narrow = pane(&board, rows.clone(), (31, 40), (0, 0), (false, None));
        assert_eq!(
            narrow.lines[narrow.waits_top],
            "   codereview-api  idle for 22"
        );

        let key = Some("wait:reviewer:codereview-api");
        for (hover, back) in [(None, "16"), (key, "237")] {
            let shown = pane(&board, rows.clone(), (60, 40), (0, 0), (true, hover));
            let expected = format!(
                "\x1b[38;5;231;48;5;{back}m   \x1b[38;5;196mcodereview-api  idle for 22 min\x1b[K\x1b[0m"
            );
            assert_eq!(shown.lines[shown.waits_top], expected);
        }
        let tips = Tips {
            agents: &["architect", "codereview"],
            opened: &[],
            runtimes: &Default::default(),
            board: &board,
            worktrees: None,
            base: "origin/main",
        };
        assert_eq!(
            frame::tooltip(5, first + 1, 60, &plain, &tips),
            "codereview-api is idle with no report: show its popup, and go to its pane."
        );

        // From 60 minutes, full hours. Only a stuck reviewer: the board waits for its input 1 time.
        waits.reviewers[0].since = "2026-12-12T09:01:00Z".to_string();
        let rows = waits::rows(&board_of(Vec::new()), &waits, Ship::Person);
        let shown = pane(&board, rows, (60, 40), (0, 0), (false, None));
        assert_eq!(
            shown.lines[shown.waits_top],
            "   codereview-api  idle for 3 h"
        );
        assert_eq!(frame::loaders(&shown, None, Duration::ZERO), "");
    }

    /// A message of the board since `since`, with the cause of its last refusal.
    fn message(id: u32, since: &str, cause: &str) -> Message {
        Message {
            id,
            text: "COMMITTED".to_string(),
            fact: Fact::Commit,
            since: since.to_string(),
            tried: NOW.to_string(),
            cause: cause.to_string(),
            alone: false,
            end: None,
        }
    }

    #[test]
    fn sc604_the_row_of_the_messages() {
        let mut board = board_of(vec![item("B1", "api", "Login", Status::Pr)]);
        let mut waits = read(Some(pull(14, 0, 1, 6)));
        waits.reviewers = vec![stuck("codereview-api")];
        // A message with no try yet, and a message with an end: no row.
        let mut ended = message(1, HEAD, "no pane");
        ended.end = Some(End::Got);
        board.messages = vec![ended, message(2, HEAD, "")];
        assert_eq!(waits::rows(&board, &waits, Ship::Ask).len(), 2);

        board
            .messages
            .push(message(3, "2026-12-12T11:58:00Z", "no pane"));
        let row = |board: &Board| waits::rows(board, &waits, Ship::Ask)[0].clone();
        assert_eq!(row(&board).text, "1 message waits");
        // The time of the row is the time of the oldest message.
        board
            .messages
            .push(message(4, "2026-12-12T11:57:00Z", "no pane"));
        assert_eq!(row(&board).text, "2 messages wait");
        assert_eq!(row(&board).since, "2026-12-12T11:57:00Z");

        let rows = waits::rows(&board, &waits, Ship::Ask);
        let shown = pane(&board, rows, (60, 40), (0, 0), (false, None));
        let first = shown.waits_top;
        assert_eq!(shown.lines[first - 1], " WAITS (3)");
        let line = &shown.lines[first];
        assert!(
            line.starts_with(" ▅ architect       2 messages wait  "),
            "{line}"
        );
        assert!(line.ends_with(" min"), "{line}");
        assert!(shown.lines[first + 1].starts_with("   codereview-api  idle"));
        assert!(shown.lines[first + 2].starts_with(" ▅ api             PR 83"));
        let key = shown.rows.get(&(first + 1)).map(String::as_str);
        assert_eq!(key, Some("wait:message:architect"));
        let loaders = frame::loaders(&shown, None, Duration::ZERO);
        assert!(loaders.contains(&format!("\x1b[{};2H", first + 1)));
        let tips = Tips {
            agents: &["architect", "codereview"],
            opened: &[],
            runtimes: &Default::default(),
            board: &board,
            worktrees: None,
            base: "origin/main",
        };
        assert_eq!(
            frame::tooltip(5, first + 1, 60, &shown, &tips),
            "The board cannot type a message to the Architect: show the cause."
        );
    }

    #[test]
    fn sc591_the_file_of_the_reads() {
        let folder = tempfile::TempDir::new().unwrap();
        let state = folder.path().join("state");
        assert_eq!(waits::load(&state), Waits::default(), "no file");
        std::fs::create_dir(&state).unwrap();
        let file = state.join(waits::FILE);
        for bad in ["", "[1", "{\"pulls\": 7}"] {
            std::fs::write(&file, bad).unwrap();
            assert_eq!(waits::load(&state), Waits::default(), "{bad}");
        }

        let good = read(Some(pull(1, 1, 1, 1)));
        std::fs::write(&file, serde_json::to_string(&good).unwrap()).unwrap();
        assert_eq!(waits::load(&state), good);
        let store = Store::new(state.clone());

        assert_eq!(waits::load(&state), Waits::default(), "an empty file");
        assert_eq!(store.get(), Waits::default());
        store.change(|waits| {
            *waits = good.clone();
            waits.commits.push(CommitWait {
                service: "web".to_string(),
                files: 4,
                ..CommitWait::default()
            });
        });
        assert_eq!(waits::load(&state), store.get());
        // The stuck reviewers of the file, each found by its name.
        store.change(|waits| {
            waits.reviewers = ["codereview-api", "codereview-web"].map(stuck).to_vec();
        });
        assert_eq!(waits::load(&state), store.get());
        assert_eq!(
            waits::load(&state).reviewer("codereview-web"),
            Some(&stuck("codereview-web"))
        );
        assert_eq!(store.get().reviewer("codereview"), None);
        assert_eq!(store.get().commit("web").map(|wait| wait.files), Some(4));
        assert_eq!(store.get().commit("api"), None);
        let names: Vec<_> = std::fs::read_dir(&state).unwrap().collect();
        assert_eq!(names.len(), 1, "no temporary file: {names:?}");
        // The same reads again: no write.
        std::fs::remove_file(&file).unwrap();
        store.change(|waits| waits.pulls = good.pulls.clone());
        assert!(!file.exists());
        store.change(|waits| waits.pulls.clear());
        assert_eq!(waits::load(&state), store.get());
    }
}

/// The check of the stuck reviewers with a list of panes, and with no tmux (SC592 to SC594).
mod idle_reviewers {
    use loopness::board::idle::{self, OPTIONS, Stuck, TOLD};
    use loopness::board::waits::{self, Look, ServiceLook, Store, Waits};
    use loopness::mux::{PaneId, PaneInfo};
    use loopness::review::parts::State;

    /// The time now, and the start of the idle time of each pane of `review`: 30 minutes before.
    const NOW: u64 = 1_800_000_000;
    const SINCE: u64 = NOW - 30 * 60;

    /// A pane with the values `options`, for example `("agent", "api")`.
    fn pane(options: &[(&str, &str)]) -> PaneInfo {
        let mut pane = PaneInfo {
            id: PaneId("%1".to_string()),
            window: "@1".to_string(),
            left: 0,
            top: 0,
            width: 80,
            height: 24,
            dead: false,
            options: vec![String::new(); OPTIONS.len()],
        };
        for (name, value) in options {
            set(&mut pane, name, value);
        }
        pane
    }

    fn set(pane: &mut PaneInfo, name: &str, value: &str) {
        let name = format!("@loopness-{name}");
        let at = OPTIONS.iter().position(|option| *option == name);
        pane.options[at.unwrap_or_else(|| panic!("no option {name}"))] = value.to_string();
    }

    const LEAD: usize = 0;
    const API: usize = 1;
    const PART: usize = 2;
    const WEB: usize = 3;

    /// The reviewer `codereview-api` of `api`, a part of it, and `web`, which is not in its review.
    /// Each pane is idle for 30 minutes.
    fn review() -> Vec<PaneInfo> {
        let since = SINCE.to_string();
        let idle = |options: &[(&str, &str)]| {
            let mut pane = pane(options);
            set(&mut pane, "state", "idle");
            set(&mut pane, "idle-since", &since);
            pane
        };
        vec![
            idle(&[("agent", "codereview-api"), ("review", "api")]),
            idle(&[("agent", "api")]),
            idle(&[
                ("agent", "codereview-api-tests"),
                ("review-lead", "codereview-api"),
            ]),
            idle(&[("agent", "web")]),
        ]
    }

    /// The stuck reviewers of `panes` for a board that reads the panes for the first time.
    fn stuck(panes: &[PaneInfo], minutes: u64, now: u64) -> Vec<Stuck<'_>> {
        idle::stuck(panes, &idle::look(&[], panes, now), minutes, now)
    }

    /// A change of the panes before 1 read of the board.
    type Change<'a> = dyn Fn(&mut Vec<PaneInfo>) + 'a;

    /// The only stuck reviewer of the last read, with the time of 30 minutes. Each of `changes` changes
    /// the panes of `review` before 1 read of the board.
    fn after(changes: &[&Change<'_>]) -> Option<(u64, Option<u64>)> {
        let mut panes = review();
        let mut looks = Vec::new();
        for change in changes {
            change(&mut panes);
            looks = idle::look(&looks, &panes, NOW);
        }
        let stuck = idle::stuck(&panes, &looks, 30, NOW);
        assert!(stuck.len() < 2, "{stuck:?}");
        stuck.first().map(|stuck| (stuck.since, stuck.told))
    }

    /// `after` with 1 read.
    fn found(change: impl Fn(&mut Vec<PaneInfo>)) -> Option<(u64, Option<u64>)> {
        after(&[&change])
    }

    #[test]
    fn sc592_the_message_of_a_stuck_reviewer() {
        let mut panes = review();
        set(&mut panes[LEAD], "review", "api web old gone");
        let mut ended = pane(&[("agent", "old"), ("state", "idle")]);
        ended.dead = true;
        panes.push(ended);

        let stuck = stuck(&panes, 30, NOW);

        let expected = Stuck {
            pane: &panes[LEAD],
            name: "codereview-api",
            services: ["api (idle)", "web (idle)", "old (ended)", "gone (no pane)"]
                .map(str::to_string)
                .to_vec(),
            since: SINCE,
            told: None,
        };
        assert_eq!(stuck, [expected]);
        assert_eq!(
            idle::message(&stuck[0], NOW + 59),
            "REVIEWER IDLE codereview-api: idle for 30 minutes, and its review is not complete. Services: api (idle), web (idle), old (ended), gone (no pane)."
        );
    }

    #[test]
    fn sc593_each_cause_for_no_message() {
        assert_eq!(found(|_| {}), Some((SINCE, None)));
        // The reviewer itself.
        for (name, value) in [
            ("state", "busy"),
            ("state", ""),
            ("waiting", "1"),
            ("review-complete", "1"),
            ("review", ""),
            ("idle-since", ""),
            ("idle-since", "no time"),
        ] {
            let changed = found(|panes| set(&mut panes[LEAD], name, value));
            assert_eq!(changed, None, "{name} = {value:?}");
        }
        assert_eq!(found(|panes| panes[LEAD].dead = true), None);
        // Its service, and a part of its review. `web` is not in the review.
        for (name, value) in [("state", "busy"), ("waiting", "1")] {
            for (at, works) in [(API, true), (PART, true), (WEB, false)] {
                let changed = found(|panes| set(&mut panes[at], name, value));
                assert_eq!(changed.is_none(), works, "{at}: {name} = {value}");
                // The CLI of the pane ended in its turn. A service worked until then. The runner of
                // the review has the time of a part.
                let dead = found(|panes| {
                    set(&mut panes[at], name, value);
                    panes[at].dead = true;
                });
                assert_eq!(dead.is_none(), at == API, "{at}: {name} = {value}");
            }
        }
    }

    #[test]
    fn sc638_the_time_of_a_gate_that_waits() {
        let waited =
            |time: u64| found(|panes| set(&mut panes[LEAD], "gate-waited", &time.to_string()));
        // The wait ended 29 minutes ago, and 1 minute before the last turn.
        assert_eq!(waited(NOW - 29 * 60), None);
        assert_eq!(waited(SINCE - 60), Some((SINCE, None)));
    }

    #[test]
    fn sc593_the_pane_of_the_service_goes() {
        let same: &Change = &|_| {};
        let ended_turn: &Change = &|panes| {
            set(&mut panes[API], "idle-since", &(NOW - 5 * 60).to_string());
        };
        let works: &Change = &|panes| set(&mut panes[API], "state", "busy");
        let waits: &Change = &|panes| set(&mut panes[API], "waiting", "1");
        let ends: &Change = &|panes| panes[API].dead = true;
        let closes: &Change = &|panes| drop(panes.remove(API));
        // A turn that the board did not see, and then the end of the CLI.
        let ends_in_a_turn: &Change = &|panes| {
            works(panes);
            ends(panes);
        };
        for (what, changes) in [
            ("a close after a turn", &[ended_turn, closes][..]),
            ("an end after a turn", &[ended_turn, ends]),
            (
                "an end after a turn, then a close",
                &[ended_turn, ends, closes],
            ),
            ("a close in a turn", &[works, closes]),
            ("a close in a turn, and 1 more read", &[works, closes, same]),
            ("an end in a turn", &[works, ends]),
            ("a close during a wait for a person", &[waits, closes]),
            (
                "an end in a turn that the board did not see",
                &[same, ends_in_a_turn],
            ),
        ] {
            assert_eq!(after(changes), None, "{what}");
        }
        // An idle pane: the end of its last turn stays.
        for changes in [&[same, closes][..], &[same, ends], &[same, ends, closes]] {
            assert_eq!(after(changes), Some((SINCE, None)));
        }
        // A service with no pane from the start.
        assert_eq!(found(|panes| closes(panes)), Some((SINCE, None)));
    }

    /// What the board keeps of `api`, and how it uses it.
    #[test]
    fn sc593_the_last_work_of_a_service() {
        let api = |look: Look, worked: u64| {
            vec![ServiceLook {
                service: "api".to_string(),
                look,
                worked,
            }]
        };
        let mut panes = review();
        // `web` has no review: the board does not keep it.
        assert_eq!(idle::look(&[], &panes, NOW), api(Look::Idle, SINCE));
        // tmux gave no list of the panes: nothing changes.
        let before = api(Look::Works, 7);
        assert_eq!(idle::look(&before, &[], NOW), before);
        set(&mut panes[API], "state", "busy");
        assert_eq!(idle::look(&[], &panes, NOW), api(Look::Works, SINCE));
        // A turn that ended with a live pane: the time of its hook, not the time of the read.
        set(&mut panes[API], "state", "idle");
        let looks = idle::look(&api(Look::Works, 7), &panes, NOW);
        assert_eq!(looks, api(Look::Idle, SINCE));
        // The time of a turn that ended stays with a new pane of the service.
        set(&mut panes[API], "state", "idle");
        let looks = idle::look(&api(Look::Gone, NOW - 9), &panes, NOW);
        assert_eq!(looks, api(Look::Idle, NOW - 9));
        // The end of a CLI in its turn gives the time 1 time only, not at each read.
        set(&mut panes[API], "state", "busy");
        panes[API].dead = true;
        let ended = idle::look(&api(Look::Works, SINCE), &panes, NOW);
        assert_eq!(ended, api(Look::Gone, NOW));
        assert_eq!(idle::look(&ended, &panes, NOW + 60), ended);
        // 30 minutes after that end, the reviewer is stuck.
        assert_eq!(idle::stuck(&panes, &ended, 30, NOW + 30 * 60 - 1), []);
        let stuck = idle::stuck(&panes, &ended, 30, NOW + 30 * 60);
        assert_eq!(stuck[0].since, NOW);
        assert_eq!(stuck[0].services, ["api (ended)"]);
        // A second service of the same name in 2 reviews has 1 entry.
        set(&mut panes[PART], "review", "web api");
        let looks = idle::look(&[], &panes, NOW);
        let names: Vec<&str> = looks.iter().map(|look| look.service.as_str()).collect();
        assert_eq!(names, ["api", "web"]);
    }

    #[test]
    fn sc593_a_new_board_keeps_the_last_work() {
        let folder = tempfile::TempDir::new().unwrap();
        let state = folder.path().to_path_buf();
        let look = |service: &str, look: Look, worked: u64| ServiceLook {
            service: service.to_string(),
            look,
            worked,
        };
        let store = Store::new(state.clone());
        store.change(|waits| {
            waits.services = vec![
                look("api", Look::Idle, 5),
                look("app", Look::Gone, 6),
                look("web", Look::Works, 7),
            ];
            waits.reviewers = vec![Default::default()];
        });

        let new = Store::new(state.clone());

        // A pane that was open can work before the first read of the new board.
        let services = vec![
            look("api", Look::Works, 5),
            look("app", Look::Gone, 6),
            look("web", Look::Works, 7),
        ];
        let expected = Waits {
            services,
            ..Waits::default()
        };
        assert_eq!(new.get(), expected);
        assert_eq!(waits::load(&state), expected);
    }

    #[test]
    fn sc593_the_start_of_the_idle_time() {
        // The last turn of 1 of them ended 1 second later: the 30 minutes are not over.
        let later = (SINCE + 1).to_string();
        for (at, counts) in [(LEAD, true), (API, true), (PART, true), (WEB, false)] {
            let changed = found(|panes| set(&mut panes[at], "idle-since", &later));
            assert_eq!(changed.is_none(), counts, "{at}");
        }
        // An older end of a turn, and a pane with no time, change nothing.
        for (at, time) in [(API, "5"), (PART, "5"), (API, ""), (PART, "")] {
            let changed = found(|panes| set(&mut panes[at], "idle-since", time));
            assert_eq!(changed, Some((SINCE, None)), "{at}: {time:?}");
        }

        // The runner of the review was alive: the gate or a part worked at that time.
        let folder = tempfile::TempDir::new().unwrap();
        let path = folder.path().display().to_string();
        let with_folder = || found(|panes| set(&mut panes[LEAD], "review-folder", &path));
        assert_eq!(with_folder(), Some((SINCE, None)), "no state.json");
        for (alive, expected) in [
            (SINCE - 60, Some((SINCE, None))),
            (SINCE + 1, None),
            (NOW, None),
            (NOW + 60, None),
        ] {
            let state = State {
                alive,
                ..State::default()
            };
            let text = serde_json::to_string(&state).unwrap();
            std::fs::write(folder.path().join("state.json"), text).unwrap();
            assert_eq!(with_folder(), expected, "{alive}");
        }
    }

    #[test]
    fn sc594_the_minutes_and_the_periods() {
        let panes = review();
        let count = |minutes: u64, now: u64| stuck(&panes, minutes, now).len();
        assert_eq!(count(30, NOW - 1), 0);
        assert_eq!(count(30, NOW), 1);
        assert_eq!(count(31, NOW + 59), 0);
        assert_eq!(count(5, SINCE + 5 * 60 - 1), 0);
        assert_eq!(count(5, SINCE + 5 * 60), 1);
        assert_eq!(count(1, SINCE + 60), 1);
        assert_eq!(count(0, NOW), 0, "0 turns the check off");
        // The clock of the computer went back.
        assert_eq!(count(30, SINCE - 60), 0);

        // A message of this idle time, and a message of an earlier one.
        assert_eq!(TOLD, "@loopness-review-idle-told");
        for (told, expected) in [
            (NOW, Some(NOW)),
            (SINCE + 1, Some(SINCE + 1)),
            (SINCE, None),
            (SINCE - 1, None),
        ] {
            let changed =
                found(|panes| set(&mut panes[LEAD], "review-idle-told", &told.to_string()));
            assert_eq!(changed, Some((SINCE, expected)), "{told}");
        }
        // The pane of the service closes: the idle time does not get a new start, so no new message.
        let mut panes = review();
        set(&mut panes[LEAD], "review-idle-told", &NOW.to_string());
        let looks = idle::look(&[], &panes, NOW);
        panes.remove(API);
        let looks = idle::look(&looks, &panes, NOW + 600);
        let stuck = idle::stuck(&panes, &looks, 30, NOW + 600);
        assert_eq!(stuck[0].told, Some(NOW));
        assert_eq!(stuck[0].services, ["api (no pane)"]);
    }

    #[test]
    fn sc592_each_stuck_reviewer() {
        let mut panes = review();
        let mut web = panes[LEAD].clone();
        set(&mut web, "agent", "codereview-web");
        set(&mut web, "review", "web");
        panes.push(web);
        let names = |panes: &[PaneInfo]| -> Vec<String> {
            let stuck = stuck(panes, 30, NOW);
            stuck.iter().map(|stuck| stuck.name.to_string()).collect()
        };
        assert_eq!(names(&panes), ["codereview-api", "codereview-web"]);
        // A part of the first review works: only the second one is stuck.
        set(&mut panes[PART], "state", "busy");
        assert_eq!(names(&panes), ["codereview-web"]);
    }
}

#[cfg(unix)]
mod sandbox {
    use super::common;
    use common::{
        Mode, PROGRAM, Sandbox, Terminal, TmuxServer, profile_variable, read, wait_for, write,
    };
    use loopness::board::frame::{self, Cell, ServiceRow, Services, Tasks};
    use loopness::board::git::{self, State};
    use loopness::board::messages::{End, Fact};
    use loopness::board::pull::Event;
    use loopness::board::{Board, Status};
    use loopness::config::{self, Config, Flow};
    use loopness::detect::program::version_at_least;
    use loopness::mux::{Mux, PaneInfo};
    use loopness::process;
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
        sandbox.loopness_as("work/shop", "architect", &all)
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
        let output = process::output(
            sandbox
                .command(sandbox.path("bin/git"))
                .current_dir(sandbox.path(folder))
                .args(["rev-parse", "HEAD"]),
        )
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
                process::start(
                    sandbox
                        .command(env!("CARGO_BIN_EXE_loopness"))
                        .current_dir(sandbox.path("work/shop"))
                        .env("LOOPNESS_AGENT", "architect")
                        .args(["board", "add", "api", &format!("Parallel {number}")])
                        .stdout(std::process::Stdio::null()),
                )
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
        assert!(shown.contains(concat!(" loopness v", env!("CARGO_PKG_VERSION"))));
    }

    /// The output of git in `folder` of the sandbox.
    fn git_out(sandbox: &Sandbox, folder: &str, args: &[&str]) -> String {
        let output = process::output(
            sandbox
                .command(sandbox.path("bin/git"))
                .current_dir(sandbox.path(folder))
                .args(args),
        )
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
        success(&board(&sandbox, &["show"]));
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
                main_open: false,
                folder: String::new(),
            }],
            agents: &[],
            titles: &titles,
            width: 60,
            color: true,
            version: "loopness v0.0.1",
            newer: None,
            message: "",
            buttons: false,
            hover: None,
            tooltip: "",
            work: None,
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

    /// Wait until the screen shows the frame of the board pane of `shop` at its size.
    fn settled(terminal: &Terminal, server: &TmuxServer) {
        terminal.settled(server, "shop");
    }

    fn run(sandbox: &Sandbox, server: &TmuxServer, args: &[&str]) -> Output {
        sandbox.session_as(server, "work/shop", "architect", args)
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
    fn sc280_2_commits_in_1_check() {
        let (sandbox, server) = session(&["api", "web"]);
        // The pane checks too: this test runs the check only with the command.
        success(&run(&sandbox, &server, &["board", "pane", "close"]));
        for folder in ["work/shop/api", "work/shop/web"] {
            sandbox.git(folder, &["init", "--quiet", "-b", "main"]);
            write(&sandbox.path(&format!("{folder}/README.md")), "start\n");
            commit_all(&sandbox, folder, "start");
        }
        for (service, title) in [("api", "Add login"), ("web", "Docs")] {
            success(&run(
                &sandbox,
                &server,
                &["board", "add", service, title, "-s", "ship"],
            ));
        }
        write(&sandbox.path("work/shop/api/login.rs"), "fn login() {}\n");
        commit_all(&sandbox, "work/shop/api", "Add the login form");
        write(&sandbox.path("work/shop/web/docs.md"), "docs\n");
        commit_all(&sandbox, "work/shop/web", "Add the docs");

        success(&sandbox.session_as(&server, "work/shop", "architect", &["board", "check"]));

        let saved = file(&sandbox);
        assert_eq!(saved.items[0].status, Status::Done);
        assert_eq!(saved.items[1].status, Status::Done);
        let short = |folder: &str| -> String { head(&sandbox, folder).chars().take(7).collect() };
        let expected = format!(
            "\x1b[200~COMMITTED api: {} Add the login form. Board item B1 is done.\r\
             COMMITTED web: {} Add the docs. Board item B2 is done.\x1b[201~\r",
            short("work/shop/api"),
            short("work/shop/web")
        );
        let input = sandbox.path("work/shop/.loopness/the-architect/.fake-input");
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(10)
            && std::fs::read_to_string(&input).unwrap_or_default() != expected
        {
            sleep(Duration::from_millis(100));
        }
        assert_eq!(
            std::fs::read_to_string(&input).unwrap_or_default(),
            expected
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
             TERM=xterm-256color LOOPNESS_TMUX_SOCKET={} LOOPNESS_TMUX_CONFIG=/dev/null \
             LOOPNESS_VERSION_CHECK=0 {}'{}'; sleep 600",
            sandbox.path("work/shop").display(),
            sandbox.path("bin").display(),
            sandbox.path("home").display(),
            sandbox.path("gitconfig").display(),
            server.name,
            profile_variable()
                .map(|profile| format!("'{profile}' "))
                .unwrap_or_default(),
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
        // The last row of the board: the rows above it are complete.
        let version = concat!("loopness v", env!("CARGO_PKG_VERSION"));
        let screen = wait_for(&server.tmux, &board.id, version);
        assert!(
            screen.contains("SERVICES") && screen.contains("▇ api") && screen.contains("▇ web"),
            "{screen}"
        );
        let list = success(&run(&sandbox, &server, &["pane", "list"]));
        assert!(!list.contains(&board.id.0), "{list}");
        // The broadcast of `web` goes to the Architect, and the board is not an agent.
        let output = sandbox.session_as(&server, "work/shop", "web", &["broadcast", "hello"]);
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
        // The board reads its file each 2 seconds. With only a part of the 30 tasks on the screen,
        // the list can have fewer than 3 rows to move.
        let (_, row) = terminal.find_in("lines: 0 above, 24 below", "lines:");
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
        let output =
            process::output(std::process::Command::new("tmux").arg("-V")).expect("run tmux -V");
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

    /// The column and the row of the blue cell of the row of `name` in the board pane.
    fn blue_cell(terminal: &Terminal, server: &TmuxServer, marker: &str) -> (usize, usize) {
        let board = board_pane(server).unwrap();
        let (_, row) = terminal.find_in(marker, marker.trim());
        (board.left + frame::blue_column(board.width), row)
    }

    #[test]
    fn sc164_the_blue_cell() {
        let (sandbox, server, terminal) = attached(&["api"], 0);
        settled(&terminal, &server);
        // A change of the config after the start of the board: the popup shows it.
        success(&run(
            &sandbox,
            &server,
            &["model", "api", "--model", "claude-fable-5-2"],
        ));
        let (x, y) = blue_cell(&terminal, &server, "▇ api");
        // The pointer on the blue cell gives its tooltip. The click ends it, so the message of
        // the save shows.
        terminal.motion(x, y);
        terminal.wait_for("Click to change them.");

        terminal.click(x, y);

        terminal.wait_for("AI agent CLI, model and effort of api");
        terminal.wait_for("Now: Claude Code · Fable 5.2 / high");
        terminal.click_text("Sonnet 5.5", "Sonnet 5.5");
        terminal.click_text("medium", "low");
        terminal.click_text(" Save ", "Save");
        terminal.wait_gone("AI agent CLI, model and effort of api");
        terminal.wait_for("api: Claude Code · Sonnet 5.5 / low");
        let config = read(&sandbox.path("work/shop/.loopness/loopness.toml"));
        let saved = loopness::config::load(&sandbox.real("work/shop")).unwrap();
        let api = saved.service("api").unwrap();
        assert_eq!(api.model.as_deref(), Some("claude-sonnet-5-5"), "{config}");
        assert_eq!(api.effort.as_deref(), Some("low"), "{config}");
        // Cancel changes nothing.
        terminal.click(x, y);
        terminal.wait_for("Now: Claude Code · Sonnet 5.5 / low");
        terminal.click_text("Opus 5.5", "Opus 5.5");
        let codereview = blue_cell(&terminal, &server, " codereview");
        terminal.keys(&["c"]);
        terminal.wait_gone("AI agent CLI, model and effort of api");
        // A click at once after the end of a popup opens the next popup.
        terminal.click(codereview.0, codereview.1);
        assert_eq!(
            read(&sandbox.path("work/shop/.loopness/loopness.toml")),
            config
        );
        terminal.wait_for("AI agent CLI, model and effort of each reviewer");
        terminal.keys(&["c"]);
        terminal.wait_gone("AI agent CLI, model and effort of each reviewer");
    }

    /// The session `shop` with the service `api` in a terminal of `width` x `height`. Claude Code
    /// has the models `Number 10` to `Number <last>`, and Codex is installed.
    fn many_models(last: usize, width: usize, height: usize) -> (Sandbox, TmuxServer, Terminal) {
        let sandbox = Sandbox::complete();
        sandbox.project("shop", &["api"]);
        write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
        sandbox.fake("codex", "printf 'codex-cli 0.179.0\\n'");
        let models: Vec<String> = (10..=last)
            .map(|number| format!("{{ id = \"claude-number-{number}\" }}"))
            .collect();
        let catalog = sandbox.path("home/.config/loopness/clis.toml");
        let text = format!(
            "{}models = [{}]\ndefault_model = \"claude-number-10\"\n",
            read(&catalog),
            models.join(", ")
        );
        write(&catalog, &text);
        let server = TmuxServer::new();
        success(&sandbox.session(&server, "work/shop", &["--no-attach"]));
        let terminal = Terminal::attach(&server, "shop", width, height);
        (sandbox, server, terminal)
    }

    /// The rows of the popup on the screen, with no border, when `mark` accepts the row above its 2
    /// buttons. A popup clears its screen and draws its rows from the top. So its frame is complete
    /// only when its last row has the lower half blocks of the 2 buttons.
    fn popup_rows(terminal: &Terminal, mark: impl Fn(&str) -> bool) -> Vec<String> {
        let start = Instant::now();
        loop {
            let late = start.elapsed() >= Duration::from_secs(10);
            let screen = terminal.screen();
            let lines = screen.lines().filter_map(|line| {
                let (_, rest) = line.split_once('│')?;
                let (row, _) = rest.rsplit_once('│')?;
                Some(row.trim_end().to_string())
            });
            let rows: Vec<String> = lines.collect();
            let buttons = rows.last().map_or(0, |row| row.matches('▀').count());
            if buttons == 28 && mark(rows[rows.len() - 4].trim()) {
                return rows;
            }
            assert!(!late, "no complete frame of the popup:\n{screen}");
            sleep(Duration::from_millis(50));
        }
    }

    #[test]
    fn sc580_a_popup_that_is_too_high() {
        const TITLE: &str = "AI agent CLI, model and effort of api";
        // 32 models are 8 rows of 4 buttons: the popup needs 30 rows.
        let (sandbox, server, terminal) = many_models(41, 80, 24);
        settled(&terminal, &server);
        let (x, y) = blue_cell(&terminal, &server, "▇ api");
        let buttons = |mark: &str| {
            let rows = popup_rows(&terminal, |row| row == mark);
            assert_eq!(rows.len(), 22, "{rows:#?}");
            assert!(rows[20].contains(" Save ") && rows[20].contains(" Cancel"));
            rows
        };

        terminal.click(x, y);

        let rows = buttons("lines: 6 below");
        assert!(rows[1].contains(TITLE), "{rows:#?}");
        assert!(rows[17].contains("Number 26"), "{rows:#?}");
        assert!(rows[18].ends_with("  lines: 6 below"), "{rows:#?}");
        // The wheel: the last model row shows, and a click selects the button below the mouse.
        terminal.wheel(20, 12, true);
        assert!(buttons("lines: 3 above, 3 below")[17].contains("Number 38"));
        terminal.click_text("Number 39", "Number 39");
        // End: the row of the efforts is the last row above the buttons.
        terminal.keys(&["End"]);
        let rows = buttons("lines: 6 above");
        assert!(!rows[18].contains("below"), "{rows:#?}");
        assert!(rows[17].contains(" low "), "{rows:#?}");
        terminal.click_text(" low ", "low");
        // Home, Page Down and Page Up.
        terminal.keys(&["Home"]);
        terminal.wait_for("lines: 6 below");
        terminal.keys(&["PPage"]);
        terminal.keys(&["NPage"]);
        terminal.wait_for("lines: 6 above");
        terminal.keys(&["s"]);
        terminal.wait_gone("lines: 6 above");
        // The last row of the board cuts the message of the save.
        terminal.wait_for("api: Claude Code · Numb");

        // The key `c` after a scroll changes nothing.
        let file = sandbox.path("work/shop/.loopness/loopness.toml");
        let config = read(&file);
        assert!(config.contains("claude-number-39"), "{config}");
        terminal.click(x, y);
        terminal.wait_for("Now: Claude Code · Number 39 / low");
        terminal.wheel(20, 12, true);
        terminal.wait_for("lines: 3 above, 3 below");
        terminal.keys(&["c"]);
        terminal.wait_gone("lines: 3 above, 3 below");
        assert_eq!(read(&file), config);

        // Codex has fewer models: each row fits, and the first row shows again.
        terminal.click(x, y);
        terminal.wait_for("lines: 6 below");
        terminal.keys(&["End"]);
        terminal.wait_for("lines: 6 above");
        terminal.click_text(" Codex ", "Codex");
        let rows = buttons("");
        assert!(rows[1].contains(TITLE), "{rows:#?}");
        assert!(!rows[18].contains("lines:"), "{rows:#?}");
    }

    #[test]
    fn sc581_a_popup_with_room() {
        // 90 models are 8 rows of 12 buttons: the popup needs 30 rows.
        let (_sandbox, server, terminal) = many_models(99, 200, 50);
        settled(&terminal, &server);
        let (x, y) = blue_cell(&terminal, &server, "▇ api");

        terminal.click(x, y);

        terminal.wait_for("AI agent CLI, model and effort of api");
        let rows = popup_rows(&terminal, |_| true);
        assert_eq!(rows.len(), 30, "{rows:#?}");
        for text in ["Number 10", "Number 99", "Effort", " low ", " Save "] {
            assert!(rows.iter().any(|row| row.contains(text)), "{text}");
        }
        assert!(!rows.iter().any(|row| row.contains("lines:")), "{rows:#?}");
        terminal.wheel(100, 25, true);
        terminal.keys(&["End"]);
        sleep(Duration::from_millis(1000));
        assert_eq!(popup_rows(&terminal, |_| true), rows);
    }

    #[test]
    fn sc582_a_question_that_is_too_high() {
        let (sandbox, server, terminal) = many_models(10, 80, 24);
        let title = format!("first {} final", "a long title ".repeat(110));
        success(&run(&sandbox, &server, &["board", "add", "api", &title]));
        settled(&terminal, &server);
        let board = board_pane(&server).unwrap();
        let (_, row) = terminal.find_in(" B1 ", "B1");
        let column = board.left + frame::close_column(board.width);

        terminal.click(column, row);

        terminal.wait_for("Remove B1 from the board?");
        let rows = popup_rows(&terminal, |mark| mark.ends_with(" below"));
        assert_eq!(rows.len(), 22, "{rows:#?}");
        assert!(rows[3].contains("api: first a long title"), "{rows:#?}");
        assert!(rows[20].contains(" Yes ") && rows[20].contains(" No"));
        assert!(!rows.iter().any(|row| row.contains("final")), "{rows:#?}");
        terminal.wheel(40, 12, true);
        terminal.wait_for("lines: 3 above, ");
        terminal.keys(&["End"]);
        let rows = popup_rows(&terminal, |mark| mark.ends_with(" above"));
        assert!(rows[17].contains("title final"), "{rows:#?}");
        assert!(rows[18].contains(" above") && !rows[18].contains("below"));
        terminal.click_text(" No ", "No");
        terminal.wait_gone("title final");
        assert_eq!(file(&sandbox).items.len(), 1, "No keeps the task");
        terminal.click(column, row);
        terminal.wait_for(" below");
        terminal.keys(&["Down"]);
        terminal.wait_for("lines: 1 above, ");
        terminal.click_text(" Yes ", "Yes");
        until("removed task", || file(&sandbox).items.is_empty());
    }

    #[test]
    fn sc423_the_popup_offers_the_listed_models_of_the_account() {
        let (sandbox, server, terminal) = attached(&["api"], 0);
        settled(&terminal, &server);
        // The CLI writes its cache while the board runs: the popup follows the account.
        write(
            &sandbox.path("home").join(common::MODEL_CACHE_FILE),
            common::MODEL_CACHE,
        );
        sandbox.fake("codex", "printf 'codex-cli 0.179.0\\n'");
        let (x, y) = blue_cell(&terminal, &server, "▇ api");

        terminal.click(x, y);
        terminal.wait_for("AI agent CLI, model and effort of api");
        terminal.click_text("Claude Code  ", "Codex");

        // The buttons of the row with `marker`, between the borders of the popup.
        let buttons = |marker: &str| -> Vec<String> {
            let (_, row) = terminal.find_in(marker, marker);
            let screen = terminal.screen();
            let line = screen.lines().nth(row - 1).unwrap();
            let line = line.split('│').find(|part| part.contains(marker)).unwrap();
            line.split("  ")
                .map(|part| part.trim().to_string())
                .filter(|part| !part.is_empty())
                .collect()
        };
        assert_eq!(buttons("Gpt B"), ["Gpt B", "Gpt A"]);
        terminal.click_text("Gpt B", "Gpt B");
        assert_eq!(buttons(" max "), ["low", "medium", "max"]);
        terminal.click_text(" max ", "max");
        terminal.keys(&["s"]);
        terminal.wait_for("api: Codex · Gpt B / max");
        let config = read(&sandbox.path("work/shop/.loopness/loopness.toml"));
        assert!(config.contains("model = \"gpt-b\""), "{config}");
    }

    #[test]
    fn sc434_the_model_cache_goes_away_while_the_board_runs() {
        let (sandbox, server, terminal) = attached(&["api"], 0);
        settled(&terminal, &server);
        sandbox.fake("codex", "printf 'codex-cli 0.179.0\\n'");
        let cache = sandbox.path("home").join(common::MODEL_CACHE_FILE);
        let (x, y) = blue_cell(&terminal, &server, "▇ api");
        let catalog = loopness::agentcli::label::model_label("gpt-6-luna");
        let title = "AI agent CLI, model and effort of api";

        for (text, offered, gone) in [
            (common::MODEL_CACHE, "Gpt B", catalog.as_str()),
            ("not JSON", catalog.as_str(), "Gpt B"),
            (common::MODEL_CACHE, "Gpt B", catalog.as_str()),
        ] {
            write(&cache, text);
            terminal.click(x, y);
            terminal.wait_for(title);
            terminal.click_text("Claude Code  ", "Codex");

            terminal.wait_for(offered);
            let screen = terminal.screen();
            assert!(!screen.contains(gone), "{screen}");
            terminal.keys(&["c"]);
            terminal.wait_gone(title);
        }
    }

    #[test]
    fn sc222_the_blue_cell_of_codereview() {
        let (sandbox, server, terminal) = attached(&["api"], 0);
        settled(&terminal, &server);
        let (x, y) = blue_cell(&terminal, &server, " codereview");

        terminal.click(x, y);

        terminal.wait_for("AI agent CLI, model and effort of each reviewer");
        terminal.click_text("Sonnet 5.5", "Sonnet 5.5");
        terminal.click_text("Security", "Tests");
        terminal.click_text("Haiku 5.5", "Haiku 5.5");
        // The key of Save: the note of the popup has the word "Save" too.
        terminal.keys(&["s"]);
        terminal.wait_gone("AI agent CLI, model and effort of each reviewer");
        terminal.wait_for("Saved: codereview, codereview.tests.");
        let config = read(&sandbox.path("work/shop/.loopness/loopness.toml"));
        let saved = loopness::config::load(&sandbox.real("work/shop")).unwrap();
        let lead = saved.agents.codereview.clone().unwrap_or_default();
        assert_eq!(lead.model.as_deref(), Some("claude-sonnet-5-5"), "{config}");
        assert_eq!(
            saved.reviewers.parts["tests"].model.as_deref(),
            Some("claude-haiku-5-5"),
            "{config}"
        );
        assert!(!saved.reviewers.parts.contains_key("security"), "{config}");
        // The lead moves to a different CLI: the tests part keeps the values that the popup shows.
        sandbox.fake("codex", "printf 'codex-cli 0.200.0\\n'");
        terminal.click(x, y);
        terminal.wait_for("AI agent CLI, model and effort of each reviewer");
        terminal.click_text("Claude Code", "Codex");
        terminal.keys(&["s"]);
        terminal.wait_gone("AI agent CLI, model and effort of each reviewer");
        terminal.wait_for("Saved: codereview. A reviewer");
        let config = read(&sandbox.path("work/shop/.loopness/loopness.toml"));
        let saved = loopness::config::load(&sandbox.real("work/shop")).unwrap();
        let clis = loopness::catalog::clis_with(None).unwrap();
        let runtime = |key: &str| saved.runtime(key, &clis).unwrap();
        assert_eq!(runtime("codereview").cli, "codex", "{config}");
        assert_eq!(
            (
                runtime("codereview.tests").cli,
                runtime("codereview.tests").model
            ),
            ("claude".to_string(), "claude-haiku-5-5".to_string()),
            "{config}"
        );
        assert_eq!(runtime("codereview.security").cli, "codex", "{config}");
    }

    #[test]
    fn sc167_the_hover_in_the_pane() {
        let (_sandbox, server, terminal) = attached(&["api"], 0);
        settled(&terminal, &server);
        let (x, y) = terminal.find_in("▇ api", "api");

        terminal.motion(x, y);

        terminal.wait_for("Open the pane of api and start Claude Code in it.");
        let colors = terminal.screen_with_colors();
        let row = colors.lines().nth(y - 1).unwrap();
        assert!(row.contains("48;5;237"), "the dark grey row: {row:?}");
        // The board draws its rows from the top, and the tooltip is its last row: 1 read can get a
        // frame that is not complete. A tooltip that went away does not come back.
        sleep(Duration::from_millis(1500));
        terminal.wait_for("Open the pane of api");
        let board = board_pane(&server).unwrap();
        terminal.motion(board.left + 1, y);
        let start = Instant::now();
        terminal.wait_gone("Open the pane of api");
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "{:?}",
            start.elapsed()
        );
        terminal.wait_for(concat!("loopness v", env!("CARGO_PKG_VERSION")));
        // A press of the right button is not a movement: it shows no tooltip.
        terminal.right_click(x, y);
        sleep(Duration::from_millis(1500));
        assert!(
            !terminal.screen().contains("Open the pane of api"),
            "a right-click on a cell"
        );
    }

    #[test]
    fn sc168_the_tooltips_of_the_title_line_buttons() {
        if !buttons_tmux() {
            eprintln!("note: the tmux on the PATH is older than 3.7: no title-line buttons.");
            return;
        }
        let (sandbox, server, terminal) = attached(&["api"], 0);
        success(&run(&sandbox, &server, &["pane", "open", "api"]));
        settled(&terminal, &server);
        let api = agent(&server, "api");
        // The pointer was on the board before: its tooltip stays 20 seconds, but a right-click on
        // a title line means that the pointer left the board.
        let (x, y) = terminal.find_in("▇ api", "api");
        terminal.motion(x, y);
        terminal.wait_for("Go to the pane of api.");

        terminal.right_click(api.left + 5, api.top);

        terminal.wait_for("Close the pane of api.");
        // The board pane shows it, not the message line of the client.
        let board = board_pane(&server).unwrap();
        let shown = server.raw(&["capture-pane", "-p", "-t", &board.id.0]);
        assert!(shown.contains("Close the pane of api."), "{shown}");
        let architect = agent(&server, "architect");
        terminal.right_click(architect.left + 5, architect.top);
        terminal.wait_for("Close the full session shop");
        // A board pane in copy mode gets no keys: it stays in copy mode.
        server.raw(&["copy-mode", "-t", &board.id.0]);
        terminal.right_click(api.left + 8, api.top);
        sleep(Duration::from_millis(1000));
        assert_eq!(
            server.raw(&[
                "display-message",
                "-p",
                "-t",
                &board.id.0,
                "#{pane_in_mode}"
            ]),
            "1"
        );
        server.raw(&["send-keys", "-t", &board.id.0, "-X", "cancel"]);
        // With no board pane: the message line of the client.
        success(&run(&sandbox, &server, &["board", "pane", "close"]));
        let api = agent(&server, "api");
        sleep(Duration::from_millis(500));
        terminal.right_click(api.left + 11, api.top);
        terminal.wait_for("Zoom the pane of api: it fills the window.");
    }

    /// `loopness board show` with the version check on, and `releases` as the repository.
    fn show_with(sandbox: &Sandbox, check: &str, releases: &Path) -> String {
        let output = process::output(
            sandbox
                .command(env!("CARGO_BIN_EXE_loopness"))
                .current_dir(sandbox.path("work/shop"))
                .env("LOOPNESS_AGENT", "architect")
                .args(["board", "show"])
                .env("LOOPNESS_VERSION_CHECK", check)
                .env("LOOPNESS_RELEASES", releases),
        )
        .expect("run loopness");
        success(&output)
    }

    #[test]
    fn sc169_the_version_check() {
        let sandbox = project();
        std::fs::create_dir_all(sandbox.path("work/tags")).unwrap();
        sandbox.git("work/tags", &["init", "--quiet", "-b", "main"]);
        write(&sandbox.path("work/tags/README.md"), "loopness\n");
        commit_all(&sandbox, "work/tags", "release");
        sandbox.git(
            "work",
            &["init", "--bare", "--quiet", "-b", "main", "old.git"],
        );
        sandbox.git(
            "work",
            &["init", "--bare", "--quiet", "-b", "main", "new.git"],
        );
        let installed = concat!("v", env!("CARGO_PKG_VERSION"));
        for tag in ["v0.0.0", installed, "20261212"] {
            sandbox.git("work/tags", &["tag", tag]);
        }
        let old = sandbox.path("work/old.git");
        sandbox.git(
            "work/tags",
            &["push", "--quiet", &old.to_string_lossy(), "--tags"],
        );
        sandbox.git("work/tags", &["tag", "v99.0.0"]);
        sandbox.git("work/tags", &["tag", "not-a-version"]);
        let new = sandbox.path("work/new.git");
        sandbox.git(
            "work/tags",
            &["push", "--quiet", &new.to_string_lossy(), "--tags"],
        );
        let row = format!(" loopness {installed}");
        let last = |text: String| text.lines().last().unwrap_or_default().to_string();

        assert_eq!(
            last(show_with(&sandbox, "1", &new)),
            format!("{row}  new version v99.0.0")
        );

        assert_eq!(last(show_with(&sandbox, "1", &old)), row);
        let nowhere = sandbox.path("work/nowhere.git");
        assert_eq!(last(show_with(&sandbox, "1", &nowhere)), row);
        assert_eq!(last(show_with(&sandbox, "0", &new)), row);
        // With no value, the check asks the repository of Loopness. A fake git gives the answer: no
        // test goes to GitHub.
        let git = loopness::detect::program::find("git").expect("git on the PATH");
        sandbox.fake(
            "git",
            &format!(
                "case \"$*\" in\n*' ls-remote --tags --refs {}') printf 'c0\\trefs/tags/v98.0.0\\n'; exit 0 ;;\n\
                 *ls-remote*) exit 1 ;;\nesac\nexec '{}' \"$@\"",
                env!("CARGO_PKG_REPOSITORY"),
                git.display()
            ),
        );
        assert_eq!(
            last(show_with(&sandbox, "1", Path::new(""))),
            format!("{row}  new version v98.0.0")
        );
        // In a terminal, the row of a newer version is white on red.
        let titles = vec!["main".to_string(), "files".to_string()];
        let list = Services {
            newer: Some("0.0.2"),
            ..super::pane_list(Vec::new(), &titles, 60, None, "")
        };
        let lines = frame::services(&list);
        assert!(
            lines
                .last()
                .unwrap()
                .starts_with("\x1b[38;5;231;48;5;160;1m loopness v0.0.1  new version v0.0.2"),
            "{:?}",
            lines.last()
        );
    }

    #[test]
    fn sc309_the_edges_of_the_board_file() {
        let sandbox = project();
        let state = sandbox.path("work/shop/.loopness/state");
        let json = state.join("board.json");

        // A board file with no number of the next task: the first task is B1. A clear of an empty
        // board makes no archive.
        write(&json, "{\"items\": []}\n");
        success(&board(&sandbox, &["clear"]));
        assert!(!state.join("board-archive.jsonl").exists());
        assert_eq!(success(&board(&sandbox, &["add", "api", "One"])), "B1\n");
        // The states `integrated` and `review`, as a name and as a label.
        success(&board(&sandbox, &["add", "web", "Two"]));
        assert_eq!(
            success(&board(&sandbox, &["set", "B1", "integrated"])),
            "B1 integrated\n"
        );
        assert_eq!(
            success(&board(&sandbox, &["set", "B2", "review"])),
            "B2 review\n"
        );
        let text = success(&board(&sandbox, &["show"]));
        assert!(text.contains("integrated, not released"), "{text}");
        assert!(text.contains("in review"), "{text}");
        // A task that is not on the board: the error names the tasks.
        let error = failure(&board(&sandbox, &["set", "B9", "build"]));
        assert!(error.contains("The tasks: B1, B2"), "{error}");
        // A clear of 1 task tells "1 task".
        success(&board(&sandbox, &["rm", "B2"]));
        let text = success(&board(&sandbox, &["clear"]));
        assert!(
            text.starts_with("The board is clear: 1 task moved to"),
            "{text}"
        );
        // 4 done tasks and 1 more: 2 old done tasks go to the archive.
        for title in ["A", "B", "C", "D", "E"] {
            success(&board(&sandbox, &["add", "api", title]));
        }
        let mut saved = file(&sandbox);
        for item in saved.items.iter_mut().take(4) {
            item.status = Status::Done;
        }
        loopness::board::save(&state, &saved).unwrap();
        let last = saved.items[4].id.clone();
        assert_eq!(
            success(&board(&sandbox, &["set", &last, "done"])),
            format!("{last} done (2 old done tasks moved to the archive)\n")
        );

        // A board file that loopness cannot read, or that is not valid.
        let archive = state.join("board-archive.jsonl");
        std::fs::remove_file(&archive).unwrap();
        std::fs::create_dir_all(&archive).unwrap();
        success(&board(&sandbox, &["add", "api", "F"]));
        let error = failure(&board(&sandbox, &["clear"]));
        assert!(error.contains("cannot write"), "{error}");
        std::fs::remove_dir(&archive).unwrap();
        write(&json, "not json\n");
        let error = failure(&board(&sandbox, &["show"]));
        assert!(error.contains("is not a valid board file"), "{error}");
        std::fs::remove_file(&json).unwrap();
        std::fs::create_dir_all(&json).unwrap();
        let error = failure(&board(&sandbox, &["show"]));
        assert!(error.contains("cannot read"), "{error}");

        // A project with no service.
        let empty = Sandbox::complete();
        empty.project("shop", &[]);
        let error = failure(&board(&empty, &["add", "api", "One"]));
        assert!(
            error.contains("no service `api`. The services: none"),
            "{error}"
        );
    }

    /// The messages `facts` wait, and 1 try with no session comes: the result is the lines of the loop
    /// log about them, and the board after the try. B1 of `api` has the status `pr` and the head commit
    /// `aaa`, B2 is done, and B3 has the status `pr` and no pull request.
    fn tried(facts: Vec<Fact>) -> (Vec<String>, Board) {
        let sandbox = project();
        let server = TmuxServer::new();
        for (service, title) in [("api", "Login"), ("api", "Docs"), ("web", "Cart")] {
            success(&board(&sandbox, &["add", service, title]));
        }
        let mut saved = file(&sandbox);
        for (item, status) in saved
            .items
            .iter_mut()
            .zip([Status::Pr, Status::Done, Status::Pr])
        {
            item.status = status;
        }
        saved.items[0].pull = Some(loopness::board::pull::Seen {
            branch: "feat/x".to_string(),
            head: "aaa".to_string(),
            since: "2026-12-24T10:00:00Z".to_string(),
            told: Vec::new(),
        });
        for (at, fact) in facts.into_iter().enumerate() {
            loopness::board::messages::add(&mut saved, format!("M{at}"), fact);
        }
        let state = sandbox.path("work/shop/.loopness/state");
        loopness::board::save(&state, &saved).unwrap();
        let check = || {
            let output = sandbox.session_as(&server, "work/shop", "architect", &["board", "check"]);
            success(&output);
        };
        check();
        let after = file(&sandbox);
        // The second try comes 5 seconds later, not now.
        check();
        assert_eq!(file(&sandbox), after);
        let log = log(&sandbox);
        let lines = log.lines().filter_map(|line| line.split_once('\t'));
        let own = lines.filter(|(_, line)| !line.starts_with("board: "));
        (own.map(|(_, line)| line.to_string()).collect(), after)
    }

    const NO_SESSION: &str = "the session shop does not run. `loopness` starts it.";

    #[test]
    fn sc600_each_fact() {
        let ids = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<_>>();
        let fact = |tasks: &[&str], head: &str, event| Fact::Pull {
            service: "api".to_string(),
            tasks: ids(tasks),
            head: head.to_string(),
            event,
        };
        let checks = |tasks: &[&str], head: &str| fact(tasks, head, Event::Passed);
        // A merge stays true with a new head commit.
        let merged = |tasks: &[&str]| fact(tasks, "bbb", Event::Merged);

        let (lines, board) = tried(vec![
            Fact::Commit,
            checks(&["B1"], "aaa"),
            checks(&["B1"], "bbb"),
            checks(&["B3", "B1"], "aaa"),
            checks(&["B3"], "aaa"),
            checks(&["B2"], "aaa"),
            merged(&["B2", "B1"]),
            merged(&["B2", "B9"]),
        ]);

        let refused = |id: u32| format!("board → architect: M{id} (NOT sent: {NO_SESSION})");
        let dropped = |id: u32, cause: &str| format!("message dropped: M{id} ({cause})");
        let head = "the pull request has a new head commit";
        assert_eq!(
            lines,
            [
                refused(0),
                refused(1),
                dropped(2, head),
                refused(3),
                dropped(4, head),
                dropped(5, "the task B2 is done"),
                refused(6),
                dropped(7, "the task B2 is done, the task B9 is not on the board"),
            ]
        );
        // The IDs are different, and the message that waits has the cause.
        let left: Vec<(u32, &str)> = board
            .messages
            .iter()
            .filter(|message| message.end.is_none())
            .map(|message| (message.id, message.cause.as_str()))
            .collect();
        assert_eq!(left, [1, 2, 4, 7].map(|id| (id, NO_SESSION)));
    }

    #[test]
    fn sc600_no_list_of_the_panes() {
        // tmux cannot tell that the reviewer works again: the message waits.
        let (lines, board) = tried(vec![Fact::Reviewer {
            name: "codereview-api".to_string(),
            told: 7,
        }]);
        assert_eq!(lines.len(), 1, "{lines:#?}");
        assert!(
            lines[0].starts_with("board → architect: M0 (NOT sent: tmux "),
            "{lines:#?}"
        );
        assert_eq!(board.messages.len(), 1);
        assert_eq!(board.messages[0].end, None);
    }

    #[test]
    fn sc600_only_messages_that_are_not_true() {
        let gone = Fact::Pull {
            service: "api".to_string(),
            tasks: vec!["B2".to_string()],
            head: "aaa".to_string(),
            event: Event::Merged,
        };
        let (lines, board) = tried(vec![gone]);
        assert_eq!(lines, ["message dropped: M0 (the task B2 is done)"]);
        let ends: Vec<Option<End>> = board.messages.iter().map(|message| message.end).collect();
        assert_eq!(ends, [Some(End::Dropped)], "a popup can show it");
    }

    #[test]
    fn sc310_the_edges_of_the_commit_check() {
        let sandbox = project();
        let state = sandbox.path("work/shop/.loopness/state");
        let real = loopness::detect::program::find("git").expect("git on the PATH");
        let commit_at = |date: &str, file: &str| {
            write(&sandbox.path(&format!("work/shop/api/{file}")), file);
            sandbox.git("work/shop/api", &["add", "-A"]);
            let output = process::output(
                sandbox
                    .command(sandbox.path("bin/git"))
                    .current_dir(sandbox.path("work/shop/api"))
                    .env("GIT_COMMITTER_DATE", date)
                    .args(["commit", "--quiet", "-m", file]),
            )
            .unwrap();
            assert!(output.status.success(), "{output:?}");
        };
        sandbox.git("work/shop/api", &["init", "--quiet", "-b", "main"]);

        // A SHIP task of a folder with no commit: only a later commit counts.
        success(&board(&sandbox, &["add", "api", "First", "-s", "ship"]));
        assert!(file(&sandbox).items[0].ship_sha.is_none());
        commit_at("2000-01-01T00:00:00Z", "old.txt");
        assert_eq!(
            success(&board(&sandbox, &["check"])),
            "No SHIP task has a new commit.\n"
        );
        // A commit in the second of the status `ship` is not later.
        let mut same = file(&sandbox);
        same.items[0].ship_at = Some("2000-01-01T00:00:00Z".to_string());
        loopness::board::save(&state, &same).unwrap();
        assert_eq!(
            success(&board(&sandbox, &["check"])),
            "No SHIP task has a new commit.\n"
        );
        commit_at("2090-01-01T00:00:00Z", "new.txt");
        let text = success(&board(&sandbox, &["check"]));
        assert!(text.contains("B1"), "{text}");
        assert_eq!(file(&sandbox).items[0].status, Status::Done);

        // A task that is not SHIP any more when the check writes the board stays as it is.
        success(&board(&sandbox, &["add", "api", "Second", "-s", "ship"]));
        commit_at("2090-01-02T00:00:00Z", "second.txt");
        sandbox.fake(
            "git",
            &format!(
                "case \"$*\" in *--format=%s*) /usr/bin/sed 's/\"status\": \"ship\"/\"status\": \"build\"/' \
                 '{board}' > '{board}.new' && /bin/mv '{board}.new' '{board}';; esac\nexec '{real}' \"$@\"",
                board = state.join("board.json").display(),
                real = real.display()
            ),
        );
        success(&board(&sandbox, &["check"]));
        sandbox.link("git");
        let saved = file(&sandbox);
        let second = saved
            .items
            .iter()
            .find(|item| item.title == "Second")
            .unwrap();
        assert_eq!(second.status, Status::Build);

        // The problems of a SHIP task: no service, no folder, and no worktree in a work. The loop log
        // gets each 1 time.
        let mut saved = file(&sandbox);
        let mut item = saved.items[0].clone();
        item.status = Status::Ship;
        item.ship_sha = Some("0".repeat(40));
        let mut gone = item.clone();
        gone.id = "B90".to_string();
        gone.service = "gone".to_string();
        let mut web = item.clone();
        web.id = "B91".to_string();
        web.service = "web".to_string();
        saved.items = vec![gone, web];
        loopness::board::save(&state, &saved).unwrap();
        std::fs::remove_dir_all(sandbox.path("work/shop/web")).unwrap();
        success(&board(&sandbox, &["check"]));
        success(&board(&sandbox, &["check"]));
        let text = log(&sandbox);
        assert_eq!(
            text.matches("commit check: item B90: the project has no service gone")
                .count(),
            1,
            "{text}"
        );
        assert!(
            text.contains("commit check: item B91: the folder of web does not exist"),
            "{text}"
        );
        let work = sandbox.path("work/shop/.loopness/works/fix/state");
        let mut in_work = saved.clone();
        in_work.items.truncate(1);
        in_work.items[0].service = "api".to_string();
        loopness::board::save(&work, &in_work).unwrap();
        let output = process::output(
            sandbox
                .command(env!("CARGO_BIN_EXE_loopness"))
                .current_dir(sandbox.path("work/shop"))
                .env("LOOPNESS_WORK", "fix")
                .env("LOOPNESS_AGENT", "architect")
                .args(["board", "check"]),
        )
        .unwrap();
        success(&output);
        let text = std::fs::read_to_string(work.join("loop.log")).unwrap_or_default();
        assert!(
            text.contains("commit check: item B90: the work has no worktree of api"),
            "{text}"
        );
    }

    #[test]
    fn sc312_the_edges_of_the_git_state() {
        let (sandbox, root) = git_project();
        let config = config::load(&root).unwrap();
        // The integration flow, and the repository has no integration branch on origin: its work
        // is on the release branch.
        sandbox.git(
            "work/shop/api",
            &["update-ref", "-d", "refs/remotes/origin/develop"],
        );

        let api = state(&root, &config, "api");

        assert_eq!(api.branches[1], Some((0, 0)), "{:?}", api.branches);
    }

    /// The rows of the service list of `loopness board show` below the row of `service`.
    fn shown_below(output: &str, service: &str) -> Vec<String> {
        let lines: Vec<&str> = output.lines().collect();
        let at = lines
            .iter()
            .position(|line| line.starts_with(&format!(" - {service} ")))
            .unwrap_or_else(|| panic!("no row of {service}: {output}"));
        lines[at + 1..]
            .iter()
            .map(|line| line.to_string())
            .collect()
    }

    #[test]
    fn sc503_a_new_branch_shows() {
        let (sandbox, root) = git_project();
        let config = config::load(&root).unwrap();
        sandbox.git("work/shop/api", &["checkout", "--quiet", "main"]);
        assert_eq!(state(&root, &config, "api").branch.as_deref(), Some("main"));

        sandbox.git("work/shop/api", &["switch", "--quiet", "-c", "feat/y"]);
        let api = state(&root, &config, "api");

        assert_eq!(api.branch.as_deref(), Some("feat/y"));
        let titles = git::titles(&config);
        let lines = frame::services(&Services {
            rows: vec![ServiceRow {
                name: "api",
                cell: Cell::Closed,
                state: Some(&api),
                main_open: false,
                folder: "~/shop/api".to_string(),
            }],
            agents: &[],
            titles: &titles,
            width: 60,
            color: false,
            version: "loopness v0.0.1",
            newer: None,
            message: "",
            buttons: false,
            hover: None,
            tooltip: "",
            work: None,
        });
        assert_eq!(lines[4], "   feat/y", "{lines:#?}");
    }

    #[test]
    fn sc504_a_folder_with_no_branch() {
        let (sandbox, root) = git_project();
        let config = config::load(&root).unwrap();
        sandbox.git("work/shop/api", &["checkout", "--quiet", "--detach"]);
        let short = git_out(&sandbox, "work/shop/api", &["rev-parse", "--short", "HEAD"]);
        let plain = project();
        let plain_root = plain.real("work/shop");
        let plain_config = config::load(&plain_root).unwrap();

        let api = state(&root, &config, "api");
        let web = git::state(
            &plain_root,
            &plain_config,
            plain_config.service("web").unwrap(),
            false,
        );

        assert_eq!(api.branch, Some(format!("detached at {short}")));
        assert_eq!(web.branch, None, "a folder in no repository");
        let lines = frame::services(&Services {
            rows: vec![ServiceRow {
                name: "web",
                cell: Cell::Closed,
                state: Some(&web),
                main_open: true,
                folder: "~/shop/web".to_string(),
            }],
            agents: &[],
            titles: &[],
            width: 60,
            color: true,
            version: "loopness v0.0.1",
            newer: None,
            message: "",
            buttons: false,
            hover: None,
            tooltip: "",
            work: None,
        });
        assert!(lines[4].contains("\x1b[90m-\x1b[K"), "{:?}", lines[4]);
    }

    #[test]
    fn sc505_a_project_outside_the_home_folder() {
        // HOME is the folder `home` of the sandbox: the project is outside it.
        let sandbox = project();

        let output = success(&board(&sandbox, &["show"]));

        let below = shown_below(&output, "api");
        assert_eq!(below[0], "   -", "{output}");
        assert!(
            (below[1].starts_with("   /") || below[1].starts_with("   …"))
                && below[1].ends_with("/work/shop/api"),
            "{output}"
        );
        assert!(!output.contains('~'), "{output}");
    }

    #[test]
    fn sc508_the_wheel_below_the_pointer() {
        let services = ["api", "web", "s3", "s4", "s5", "s6", "s7", "s8"];
        let (_sandbox, server, terminal) = attached(&services, 30);
        settled(&terminal, &server);
        let (_, title) = terminal.find_in("SERVICES", "SERVICES");
        // The `lines:` row of the task list (above the title) and of the service box (below it).
        let markers = || -> (String, String) {
            let (mut tasks, mut box_row) = (String::new(), String::new());
            for (index, line) in terminal.screen().lines().enumerate() {
                if let Some(at) = line.find("lines: ") {
                    let text = line[at..].trim_end().to_string();
                    if index + 1 < title {
                        tasks = text;
                    } else {
                        box_row = text;
                    }
                }
            }
            (tasks, box_row)
        };
        until("the 2 lines: rows", || {
            let (tasks, box_row) = markers();
            tasks.starts_with("lines: 0 above") && box_row.starts_with("lines: 0 above")
        });
        let board = board_pane(&server).unwrap();

        terminal.wheel(board.left + 5, title + 3, true);

        until("a scroll of the services", || {
            markers().1.starts_with("lines: 3 above")
        });
        assert!(markers().0.starts_with("lines: 0 above"), "{:?}", markers());
        terminal.wheel(board.left + 5, 5, true);
        until("a scroll of the task list", || {
            markers().0.starts_with("lines: 3 above")
        });
        assert!(markers().1.starts_with("lines: 3 above"), "{:?}", markers());

        // An arrow key moves the task list, also with the pointer on the service box: a key has no
        // pointer position. The rows count from 1 in the pane: its last rows are the service box.
        board_input(
            &server,
            &board,
            &format!("\x1b[<35;5;{}M", board.height - 3),
        );
        board_input(&server, &board, "\x1b[B");
        until("a key Down", || markers().0.starts_with("lines: 4 above"));
        assert!(markers().1.starts_with("lines: 3 above"), "{:?}", markers());
        board_input(&server, &board, "\x1b[A");
        until("a key Up", || markers().0.starts_with("lines: 3 above"));
        assert!(markers().1.starts_with("lines: 3 above"), "{:?}", markers());
    }

    #[test]
    fn sc511_the_board_as_text() {
        let sandbox = project();

        // HOME holds the project: the paths start with `~`.
        let output = process::output(
            sandbox
                .command(env!("CARGO_BIN_EXE_loopness"))
                .current_dir(sandbox.path("work/shop"))
                .env("HOME", sandbox.real(""))
                .env("LOOPNESS_AGENT", "architect")
                .args(["board", "show"]),
        )
        .unwrap();

        let output = success(&output);
        for service in ["api", "web"] {
            let below = shown_below(&output, service);
            assert_eq!(below[0], "   -", "{output}");
            assert_eq!(below[1], format!("   ~/work/shop/{service}"), "{output}");
        }
        assert!(!output.contains("lines:"), "{output}");
    }

    #[test]
    fn sc314_the_edges_of_the_board_pane_commands() {
        let (sandbox, server) = session(&["api", "web"]);
        let says = |args: &[&str], text: &str| {
            let output = success(&run(&sandbox, &server, args));
            assert!(output.contains(text), "{args:?}: {output}");
        };
        says(&["board", "pane", "open"], "The board pane is open already");
        // The program of the board ended: `open` starts it again.
        let board = board_pane(&server).unwrap();
        let pid = server.raw(&["display", "-p", "-t", &board.id.0, "#{pane_pid}"]);
        process::status(std::process::Command::new("kill").args(["-TERM", &pid])).unwrap();
        until("a dead board", || {
            board_pane(&server).is_some_and(|pane| pane.dead)
        });
        says(&["board", "pane", "open"], "The board pane starts again");
        until("a live board", || {
            board_pane(&server).is_some_and(|pane| !pane.dead)
        });
        // `board show` while the session runs shows the pane of `api`. When the list of the panes
        // fails for a moment, it shows no pane. The board pane is closed: it lists the panes too.
        success(&run(&sandbox, &server, &["pane", "open", "api"]));
        success(&run(&sandbox, &server, &["board", "pane", "close"]));
        says(&["board", "show"], " + api");
        sandbox.tmux_before(
            "*'#{@loopness-agent}'?'#{@loopness-waiting}'?'#{@loopness-ship}'*",
            "rename-session -t =shop other",
        );
        says(&["board", "show"], " - api");
        sandbox.link("tmux");
        server.raw(&["rename-session", "-t", "=other", "shop"]);
        // A second close, then an open with no Architect.
        says(&["board", "pane", "close"], "The board pane is not open.");
        server.raw(&["kill-pane", "-t", &agent(&server, "architect").id.0]);
        let error = failure(&run(&sandbox, &server, &["board", "pane", "open"]));
        assert!(
            error.contains("the session has no pane of the Architect"),
            "{error}"
        );
    }

    #[test]
    fn sc315_the_folder_of_a_work_in_the_board() {
        // HOME holds the project: the board shows the folder of the work from `~`. The local
        // catalog of the sandbox, with its fake CLI, stays in `~/.config`.
        let sandbox = Sandbox::complete();
        sandbox.project("shop", &[]);
        write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
        std::os::unix::fs::symlink(sandbox.path("home/.config"), sandbox.path(".config")).unwrap();
        let server = TmuxServer::new();
        let output = process::output(
            sandbox
                .command(env!("CARGO_BIN_EXE_loopness"))
                .current_dir(sandbox.path("work/shop"))
                .env("HOME", sandbox.real(""))
                .env("LOOPNESS_TMUX_SOCKET", &server.name)
                .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
                .args(["--work", "fix", "--no-attach"]),
        )
        .unwrap();
        success(&output);
        server.raw(&[
            "resize-window",
            "-t",
            "=shop-fix:agents",
            "-x",
            "200",
            "-y",
            "50",
        ]);
        let board = server
            .tmux
            .panes("shop-fix", &["@loopness-board"])
            .unwrap()
            .into_iter()
            .find(|pane| pane.options[0] == "1")
            .expect("the board of the work");
        wait_for(&server.tmux, &board.id, "~/work/shop/.loopness/works/fix");
    }

    /// The row of the board pane, from 1, whose text has `text`.
    fn board_row(server: &TmuxServer, board: &PaneInfo, text: &str) -> usize {
        let screen = wait_for(&server.tmux, &board.id, text);
        screen.lines().position(|line| line.contains(text)).unwrap() + 1
    }

    /// Type `text` into the board pane: a mouse event in the SGR form, or a key.
    fn board_input(server: &TmuxServer, board: &PaneInfo, text: &str) {
        server.raw(&["send-keys", "-t", &board.id.0, "-l", text]);
    }

    fn press(x: usize, y: usize) -> String {
        format!("\x1b[<0;{x};{y}M")
    }

    /// Send `input` to the board until `done`. A new size of the board pane drops a click until the
    /// board draws its new frame (SC335), so the input goes again after 2 seconds. Each try makes the
    /// input again: the rows of the new frame are different.
    fn input_until(
        server: &TmuxServer,
        board: &PaneInfo,
        input: impl Fn() -> String,
        what: &str,
        mut done: impl FnMut() -> bool,
    ) {
        let start = Instant::now();
        loop {
            board_input(server, board, &input());
            let sent = Instant::now();
            while sent.elapsed() < Duration::from_secs(2) {
                if done() {
                    return;
                }
                sleep(Duration::from_millis(50));
            }
            assert!(start.elapsed() < Duration::from_secs(10), "no {what}");
        }
    }

    #[test]
    fn sc316_the_clicks_and_the_messages_of_the_board() {
        let (sandbox, server) = session(&["api", "web"]);
        success(&run(&sandbox, &server, &["pane", "open", "api"]));
        let board = board_pane(&server).unwrap();
        let screen = || server.raw(&["capture-pane", "-p", "-t", &board.id.0]);
        let web_panes = || {
            panes(&server)
                .iter()
                .filter(|pane| pane.options[0] == "web")
                .count()
        };

        // The pane of `api` made the board narrower. tmux shows the old frame in more rows until
        // the board draws again: then the first service is 2 rows below `SERVICES`.
        until("the new frame of the board", || {
            let screen = screen();
            let row = |text: &str| screen.lines().position(|line| line.contains(text));
            matches!((row("SERVICES"), row("▇ ")), (Some(title), Some(first)) if first == title + 2)
        });
        // In 1 read: a click on a row with no service and on the row of the Architect, a key, the
        // release of a button, and 2 clicks on `web`. Only the first click on `web` opens a pane.
        // Before the board knows a new size, it drops each click of a read (SC335). So the input
        // goes again until the pane of `web` shows: then the board took the clicks before it too.
        // A click on a pane that opens or that is open opens no pane.
        let before = panes(&server).len();
        let web = || board_row(&server, &board, "▇ web");
        let input = || {
            let web = press(3, web());
            let architect = press(3, board_row(&server, &board, " architect"));
            format!("{}{architect}x\x1b[<0;3;1m{web}{web}", press(3, 1))
        };
        input_until(&server, &board, input, "the pane of web", || {
            web_panes() > 0
        });
        sleep(Duration::from_millis(1500));
        assert_eq!(web_panes(), 1);
        assert_eq!(panes(&server).len(), before + 1, "only the pane of web");
        assert!(screen().contains("loopness v"), "no message: {}", screen());
        // The pane of `api` closes, and the board does not know it yet: the click tells the error.
        sandbox.tmux_before(
            "*select-window*",
            &format!("kill-pane -t {}", agent(&server, "api").id.0),
        );
        let api = || press(3, board_row(&server, &board, "▇ api"));
        input_until(&server, &board, api, "the error", || {
            screen().contains("api: tmux select-window failed")
        });
        sandbox.link("tmux");
        // The pane of `web` cannot open: its folder is gone. The board tells the cause, and the
        // message goes after its time.
        success(&run(&sandbox, &server, &["pane", "close", "web"]));
        std::fs::remove_dir_all(sandbox.path("work/shop/web")).unwrap();
        until("no web", || web_panes() == 0);
        // The board reads the panes again: `web` has no pane now.
        sleep(Duration::from_millis(4000));
        board_input(&server, &board, &press(3, web()));
        wait_for(
            &server.tmux,
            &board.id,
            "web: the folder of `web` does not exist",
        );
        let start = Instant::now();
        while screen().contains("the folder of `web`") {
            assert!(start.elapsed() < Duration::from_secs(40), "{}", screen());
            sleep(Duration::from_millis(500));
        }

        // The tooltip of a title-line button: a value with no tab, a time that is not a number,
        // and an old time show no tooltip. A tooltip goes after its time.
        const WAKE: &str = "\x1b[<255;1;1M";
        let tip = |value: &str, input: &str| {
            server.raw(&[
                "set-option",
                "-p",
                "-t",
                &board.id.0,
                "@loopness-tooltip",
                value,
            ]);
            board_input(&server, &board, input);
        };
        // The board does its input in order. So after the tooltip of the service at the pointer, the
        // board has read the value, and the next value cannot replace it too early.
        for (value, service) in [
            ("no tab", "api"),
            ("x\tnot a number", "web"),
            ("1\tan old tooltip", "api"),
        ] {
            let row = board_row(&server, &board, &format!("▇ {service}"));
            tip(value, &format!("{WAKE}\x1b[<35;3;{row}M"));
            let text = format!("Open the pane of {service}");
            wait_for(&server.tmux, &board.id, &text);
        }
        // With no pointer, an old tooltip has no place: the version shows.
        board_input(&server, &board, WAKE);
        wait_for(&server.tmux, &board.id, "loopness v");
        assert!(!screen().contains("an old tooltip"), "{}", screen());
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs_f64();
        tip(&format!("{:.3}\ta short tooltip", now - 3.0), WAKE);
        wait_for(&server.tmux, &board.id, "a short tooltip");
        let start = Instant::now();
        while screen().contains("a short tooltip") {
            assert!(start.elapsed() < Duration::from_secs(10), "{}", screen());
            sleep(Duration::from_millis(200));
        }
    }

    #[test]
    fn sc317_the_board_with_no_popup() {
        let (sandbox, server) = session(&["api", "web"]);
        success(&run(&sandbox, &server, &["board", "add", "api", "One"]));
        let board = board_pane(&server).unwrap();
        let blue = frame::blue_column(board.width);

        // No tmux client: the close cell and the blue cells tell it.
        let b1 = board_row(&server, &board, " B1 ");
        board_input(
            &server,
            &board,
            &press(frame::close_column(board.width), b1),
        );
        wait_for(&server.tmux, &board.id, "B1: no tmux client for the popup");
        let api = board_row(&server, &board, "▇ api");
        board_input(&server, &board, &press(blue, api));
        wait_for(&server.tmux, &board.id, "api: no tmux client for the popup");
        let codereview = board_row(&server, &board, " codereview");
        board_input(&server, &board, &press(blue, codereview));
        wait_for(
            &server.tmux,
            &board.id,
            "codereview: no tmux client for the popup",
        );

        // A config that is not valid: the board keeps the config from before, so the popup of
        // `api` gets its data. A board file that is not valid: the board tells it.
        let path = sandbox.path("work/shop/.loopness/loopness.toml");
        let config = read(&path);
        write(&path, "not [ valid\n");
        board_input(&server, &board, &press(blue, api));
        wait_for(&server.tmux, &board.id, "api: no tmux client for the popup");
        write(&path, &config);
        let json = sandbox.path("work/shop/.loopness/state/board.json");
        let tasks = read(&json);
        write(&json, "not json\n");
        // The message starts with the path of the board file, and the pane cuts its end. It has 1
        // space before it, and the path line of a service has 3.
        let start: String = sandbox
            .real("")
            .display()
            .to_string()
            .chars()
            .take(24)
            .collect();
        wait_for(&server.tmux, &board.id, &format!("\n {start}"));
        write(&json, &tasks);

        // A model that the catalog of the board does not have: a CLI of the person gets it after
        // the start of the board. The popups tell the error with the key of the config.
        let catalog = sandbox.path("home/.config/loopness/clis.toml");
        write(
            &catalog,
            &format!(
                "{}models = [{{ id = \"claude-opus-5-5\" }}, {{ id = \"claude-new\" }}]\n",
                read(&catalog)
            ),
        );
        for agent in ["api", "codereview"] {
            success(&run(
                &sandbox,
                &server,
                &["model", agent, "--model", "claude-new"],
            ));
        }
        board_input(&server, &board, &press(blue, api));
        wait_for(&server.tmux, &board.id, "api: services[0].model");
        board_input(&server, &board, &press(blue, codereview));
        wait_for(
            &server.tmux,
            &board.id,
            "codereview: agents.codereview.model",
        );

        // `pane open` from the board ends with no error text: the board tells that the pane did
        // not open.
        let real = loopness::detect::program::find("tmux").expect("tmux");
        sandbox.fake(
            "tmux",
            &format!(
                "case \"$*\" in *split-window*) kill -KILL $PPID;; esac\nexec '{}' \"$@\"",
                real.display()
            ),
        );
        let web = board_row(&server, &board, "▇ web");
        board_input(&server, &board, &press(3, web));
        wait_for(&server.tmux, &board.id, "web: the pane did not open");
        sandbox.link("tmux");
    }

    #[test]
    fn sc318_the_program_of_loopness_is_gone() {
        // A session from a copy of loopness: the board runs that copy, and an update removes it.
        let sandbox = Sandbox::complete();
        sandbox.project("shop", &["api"]);
        write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
        let server = TmuxServer::new();
        let copy = sandbox.path("copy/loopness");
        common::copy_program(&copy);
        let output = process::output(
            sandbox
                .command(&copy)
                .current_dir(sandbox.path("work/shop"))
                .env("LOOPNESS_TMUX_SOCKET", &server.name)
                .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
                .arg("--no-attach"),
        )
        .unwrap();
        success(&output);
        server.raw(&[
            "resize-window",
            "-t",
            "=shop:agents",
            "-x",
            "200",
            "-y",
            "50",
        ]);
        let board = board_pane(&server).expect("the board");
        board_row(&server, &board, "▇ api");
        std::fs::remove_file(&copy).unwrap();

        let message = "api: cannot start loopness: ";
        input_until(
            &server,
            &board,
            || press(3, board_row(&server, &board, "▇ api")),
            message,
            || server.tmux.capture(&board.id).unwrap().contains(message),
        );
    }

    #[test]
    fn sc319_the_answers_of_the_popups() {
        let (sandbox, server, terminal) = attached(&["api", "web"], 1);
        settled(&terminal, &server);
        let board = board_pane(&server).unwrap();
        let path = sandbox.path("work/shop/.loopness/loopness.toml");
        let model_title = "AI agent CLI, model and effort of api";
        let reviewers_title = "AI agent CLI, model and effort of each reviewer";
        let (x, y) = blue_cell(&terminal, &server, "▇ api");

        // A Save with no change changes nothing, and a click on a second blue cell while the popup
        // shows opens no second popup.
        let before = read(&path);
        terminal.click(x, y);
        terminal.wait_for(model_title);
        let web = board_row(&server, &board, "▇ web");
        board_input(
            &server,
            &board,
            &press(frame::blue_column(board.width), web),
        );
        let task = board_row(&server, &board, " B1 ");
        board_input(
            &server,
            &board,
            &press(frame::close_column(board.width), task),
        );
        sleep(Duration::from_millis(500));
        assert!(!terminal.screen().contains("Remove B1 from the board?"));
        terminal.click_text(" Save ", "Save");
        terminal.wait_gone(model_title);
        assert_eq!(read(&path), before);
        assert!(!terminal.screen().contains("model and effort of web"));
        // A config that loopness cannot write: the Save tells the error.
        let mode = Mode::set(&path, 0o444, 0o644);
        terminal.click(x, y);
        terminal.wait_for(model_title);
        terminal.click_text("Sonnet 5.5", "Sonnet 5.5");
        terminal.click_text(" Save ", "Save");
        terminal.wait_gone(model_title);
        wait_for(&server.tmux, &board.id, "api: ");
        drop(mode);
        assert_eq!(read(&path), before);

        // The reviewers popup: Cancel, a Save with no change, a Save that cannot write, and the
        // change of a part only.
        let (cx, cy) = blue_cell(&terminal, &server, " codereview");
        terminal.click(cx, cy);
        terminal.wait_for(reviewers_title);
        terminal.keys(&["c"]);
        terminal.wait_gone(reviewers_title);
        terminal.click(cx, cy);
        terminal.wait_for(reviewers_title);
        terminal.keys(&["s"]);
        terminal.wait_gone(reviewers_title);
        assert_eq!(read(&path), before);
        let mode = Mode::set(&path, 0o444, 0o644);
        terminal.click(cx, cy);
        terminal.wait_for(reviewers_title);
        terminal.click_text("Sonnet 5.5", "Sonnet 5.5");
        terminal.keys(&["s"]);
        terminal.wait_gone(reviewers_title);
        wait_for(&server.tmux, &board.id, "codereview: ");
        drop(mode);
        terminal.click(cx, cy);
        terminal.wait_for(reviewers_title);
        terminal.click_text("Security", "Tests");
        terminal.click_text("Haiku 5.5", "Haiku 5.5");
        terminal.keys(&["s"]);
        terminal.wait_gone(reviewers_title);
        terminal.wait_for("Saved: codereview.tests.");
        let config = read(&path);
        assert!(config.contains("[reviewers.parts.tests]"), "{config}");
        assert!(!config.contains("[agents.codereview]"), "{config}");
        // The removal of a task that loopness cannot write tells the error.
        let state = sandbox.path("work/shop/.loopness/state");
        let (_, row) = terminal.find_in(" B1 ", "B1");
        let column = board.left + frame::close_column(board.width);
        let mode = Mode::set(&state, 0o555, 0o755);
        terminal.click(column, row);
        terminal.wait_for("Remove B1 from the board?");
        terminal.click_text(" Yes ", "Yes");
        terminal.wait_gone("Remove B1 from the board?");
        wait_for(&server.tmux, &board.id, "B1: ");
        drop(mode);

        // The client goes before the popup shows: the popup tells the error of tmux. 1 terminal for
        // each popup.
        sandbox.tmux_before("*display-popup*", "detach-client -s =shop");
        terminal.click(x, y);
        wait_for(&server.tmux, &board.id, "api: tmux display-popup failed");
        // The message of the error takes the row of the version: the board shows its rows.
        let second = Terminal::attach(&server, "shop", 200, 50);
        second.wait_for("SERVICES");
        sandbox.tmux_before("*display-popup*", "detach-client -s =shop");
        // The attach after a detach can give the board a new size: the board drops a click until
        // it draws the new frame (SC335), so click again.
        let start = Instant::now();
        loop {
            second.click(cx, cy);
            sleep(Duration::from_millis(1000));
            let screen = server.raw(&["capture-pane", "-p", "-t", &board.id.0]);
            if screen.contains("codereview: tmux display-popup failed") {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "{screen}");
        }
        sandbox.link("tmux");
    }

    #[test]
    fn sc588_a_click_on_a_wait_with_no_popup() {
        let (sandbox, server) = session(&["api", "web"]);
        for service in ["api", "web"] {
            let args = ["board", "add", service, "One", "-s", "ship"];
            success(&run(&sandbox, &server, &args));
        }
        let board = board_pane(&server).unwrap();
        // The board can read its file between the 2 commands. The row of `web` then moves the row of
        // `api` up, so the test takes no row before it.
        wait_for(&server.tmux, &board.id, "web  your commit");
        // The row of `api` has the first match in the section: the service list is below it.
        let input = || press(8, board_row(&server, &board, " your commit"));
        let shows = |text: &str| {
            let screen = server.raw(&["capture-pane", "-p", "-t", &board.id.0]);
            screen.contains(text)
        };

        // No tmux client.
        let text = "api: no tmux client for the popup";
        input_until(&server, &board, input, text, || shows(text));

        // 2 clicks in 1 read open 1 popup: Close closes it, and no popup comes after it.
        let terminal = Terminal::attach(&server, "shop", 200, 50);
        // The message has the row of the version, so the test waits for a different row.
        terminal.wait_for("SERVICES");
        let clicks = || {
            let api = board_row(&server, &board, " your commit");
            format!("{}{}", press(8, api), press(8, api + 1))
        };
        input_until(&server, &board, clicks, "the popup", || {
            terminal.screen().contains("WAITS FOR  api")
        });
        terminal.keys(&["c"]);
        terminal.wait_gone("WAITS FOR  api");
        sleep(Duration::from_millis(1500));
        assert!(!terminal.screen().contains("WAITS FOR"));

        // 1 click directly after Close opens the popup again, also when it comes before the next pass
        // of the board: a pass comes each 2 seconds.
        let api = board_row(&server, &board, " your commit");
        for _ in 0..4 {
            board_input(&server, &board, &press(8, api));
            terminal.wait_for("WAITS FOR  api");
            terminal.keys(&["c"]);
            terminal.wait_gone("WAITS FOR  api");
            sleep(Duration::from_millis(300));
        }

        // The client goes before the popup shows. A second click finds no client, and its message
        // replaces the message of the first one: 1 click.
        sandbox.tmux_before("*display-popup*", "detach-client -s =shop");
        board_input(&server, &board, &press(8, api));
        wait_for(&server.tmux, &board.id, "api: tmux display-popup failed");
        sandbox.link("tmux");
    }

    #[test]
    fn sc321_the_board_pane_tells_a_new_version() {
        let sandbox = project();
        write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
        std::fs::create_dir_all(sandbox.path("work/tags")).unwrap();
        sandbox.git("work/tags", &["init", "--quiet", "-b", "main"]);
        write(&sandbox.path("work/tags/README.md"), "loopness\n");
        commit_all(&sandbox, "work/tags", "release");
        sandbox.git("work/tags", &["tag", "v99.0.0"]);
        sandbox.git(
            "work",
            &["init", "--bare", "--quiet", "-b", "main", "new.git"],
        );
        let new = sandbox.path("work/new.git");
        sandbox.git(
            "work/tags",
            &["push", "--quiet", &new.to_string_lossy(), "--tags"],
        );
        let start = |releases: &Path| {
            let server = TmuxServer::new();
            // The tmux server of the session has the variables: the board pane gets them.
            let output = process::output(
                sandbox
                    .command(env!("CARGO_BIN_EXE_loopness"))
                    .current_dir(sandbox.path("work/shop"))
                    .env("LOOPNESS_TMUX_SOCKET", &server.name)
                    .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
                    .env("LOOPNESS_VERSION_CHECK", "1")
                    .env("LOOPNESS_RELEASES", releases)
                    // The 2 starts use 1 state folder: the watcher of the first start can write its
                    // workspace.
                    .args(["--new", "--no-attach"]),
            )
            .unwrap();
            success(&output);
            server.raw(&[
                "resize-window",
                "-t",
                "=shop:agents",
                "-x",
                "200",
                "-y",
                "50",
            ]);
            let board = board_pane(&server).expect("the board");
            (server, board)
        };

        let (server, board) = start(&new);
        wait_for(&server.tmux, &board.id, "new version v99.0.0");
        drop(server);

        // A check with no answer: its git writes its process ID, then fails.
        let check = sandbox.path("check.pid");
        let git = loopness::detect::program::find("git").expect("git on the PATH");
        sandbox.fake(
            "git",
            &format!(
                "case \"$*\" in *nowhere.git*) echo $$ > '{}'; exit 1 ;; esac\nexec '{}' \"$@\"",
                check.display(),
                git.display()
            ),
        );
        let (server, board) = start(&sandbox.path("work/nowhere.git"));
        // `kill -0` finds a process until its parent reads its exit code.
        until("end of the check", || {
            let pid = std::fs::read_to_string(&check).unwrap_or_default();
            !pid.trim().is_empty()
                && !process::output(std::process::Command::new("kill").args(["-0", pid.trim()]))
                    .expect("run kill")
                    .status
                    .success()
        });
        success(&run(
            &sandbox,
            &server,
            &["board", "add", "api", "After the check"],
        ));
        // The board clears the screen and draws its rows from top to bottom: the last row comes
        // after the row of the task.
        until("last row with only the installed version", || {
            let screen = server.raw(&["capture-pane", "-p", "-t", &board.id.0]);
            let last = screen.trim_end().lines().last().unwrap_or_default();
            screen.contains("After the check")
                && last.trim() == concat!("loopness v", env!("CARGO_PKG_VERSION"))
        });
    }

    #[test]
    fn sc370_the_board_pane_whose_terminal_goes_away() {
        let sandbox = Sandbox::complete();
        sandbox.project("shop", &["api"]);
        sandbox.link("stty");
        // The terminal of a pane of a tmux server of the test.
        let terminal = TmuxServer::new();
        let tty = terminal.raw(&[
            "new-session",
            "-d",
            "-s",
            "t",
            "-x",
            "100",
            "-y",
            "40",
            "-P",
            "-F",
            "#{pane_tty}",
            "sleep 600",
        ]);
        let error = sandbox.path("watch-error.txt");
        // An output with no reader: the first frame cannot go out.
        let mut child = process::start(
            sandbox
                .command(env!("CARGO_BIN_EXE_loopness"))
                .current_dir(sandbox.path("work/shop"))
                .env(PROGRAM.0, PROGRAM.1)
                .args(["board", "watch"])
                .stdin(std::fs::File::open(tty.trim()).unwrap())
                .stdout(common::closed_pipe())
                .stderr(std::fs::File::create(&error).unwrap()),
        )
        .unwrap();

        // The board pane ends with no error, and the terminal gets its settings back.
        let start = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "the board pane did not end"
            );
            sleep(Duration::from_millis(50));
        };
        assert_eq!(read(&error), "");
        assert!(status.success());
        let settings = common::output_with_streams(
            std::process::Command::new("stty")
                .arg("-a")
                .stdin(std::fs::File::open(tty.trim()).unwrap())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped()),
        );
        let settings = String::from_utf8_lossy(&settings.stdout);
        let words: Vec<&str> = settings.split_whitespace().collect();
        assert!(
            words.contains(&"icanon") && words.contains(&"echo"),
            "{settings}"
        );
    }

    #[test]
    fn sc335_a_click_right_after_a_change_of_the_size() {
        let (_sandbox, server) = session(&["api", "web"]);
        let board = board_pane(&server).unwrap();
        let api_panes = || {
            panes(&server)
                .iter()
                .filter(|pane| pane.options[0] == "api")
                .count()
        };
        // No new size for 5 seconds: the pass of the board waits 2 seconds again. The board reads
        // each 2 seconds, so the new size comes in the middle between 2 reads, not at a read.
        let api = board_row(&server, &board, "▇ api");
        sleep(Duration::from_secs(5));
        // A smaller window, then at once a click on the row of `api` of the old frame. The board
        // does not know the new size yet: it drops the click.
        server.raw(&["resize-window", "-t", "=shop:agents", "-y", "44"]);
        board_input(&server, &board, &press(3, api));
        sleep(Duration::from_millis(1500));
        assert_eq!(api_panes(), 0);
        // After the new frame, a click on the new row of `api` opens its pane.
        let api = board_row(&server, &board, "▇ api");
        board_input(&server, &board, &press(3, api));
        until("the pane of api", || api_panes() == 1);
    }
}
