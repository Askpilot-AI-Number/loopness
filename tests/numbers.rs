//! SC224, SC326 and SC327 of `docs/scenarios/reviewers.md`: the review numbers and the task index
//! from written files. They run on each system.

mod common;

use common::write;
use std::process::Command;
use tempfile::TempDir;

/// Run `loopness review numbers` with `args` in the project `root`.
fn numbers(root: &std::path::Path, args: &[&str]) -> String {
    let output = loopness::process::output(
        Command::new(env!("CARGO_BIN_EXE_loopness"))
            .current_dir(root)
            .args(["review", "numbers"])
            .args(args),
    )
    .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn sc224_the_review_numbers() {
    let root = TempDir::new().unwrap();
    write(
        &root.path().join(".loopness/loopness.toml"),
        "schema = 1\n\n[project]\nname = \"shop\"\n\n[git]\nflow = \"trunk\"\nrelease = \"main\"\n\n[agents]\ncli = \"claude\"\n",
    );
    let events = [
        r#"{"time":"2026-12-12T09:55:00Z","event":"opened","reviewer":"codereview-api","services":["api"]}"#,
        r#"{"time":"2026-12-12T10:00:00Z","event":"dispatch","reviewer":"codereview-api"}"#,
        r#"{"time":"2026-12-12T10:01:00Z","event":"mode","reviewer":"codereview-api","mode":"solo"}"#,
        // A reviewer of the same name in the work `fix`, while the main review is open: a different
        // review, so it does not end the main review.
        r#"{"time":"2026-12-12T10:05:00Z","event":"opened","reviewer":"codereview-api","work":"fix","services":["api"]}"#,
        r#"{"time":"2026-12-12T10:10:00Z","event":"fixed","reviewer":"codereview-api"}"#,
        r#"{"time":"2026-12-12T10:30:00Z","event":"report","reviewer":"codereview-api","findings":[3,2,1],"verdict":"SHIP"}"#,
        r#"{"time":"2026-12-12T10:31:00Z","event":"closed","reviewer":"codereview-api"}"#,
        // A session stop leaves a review with no close: the next open of the name ends it.
        r#"{"time":"2026-12-12T10:40:00Z","event":"opened","reviewer":"codereview-web","services":["web"]}"#,
        r#"{"time":"2026-12-12T11:00:00Z","event":"opened","reviewer":"codereview-web","services":["web"]}"#,
        r#"{"time":"2026-12-12T11:01:00Z","event":"mode","reviewer":"codereview-web","mode":"parts"}"#,
        // A close with no report.
        r#"{"time":"2026-12-12T11:05:00Z","event":"opened","reviewer":"codereview-db","services":["db"]}"#,
        r#"{"time":"2026-12-12T11:06:00Z","event":"closed","reviewer":"codereview-db","forced":true}"#,
    ];
    write(
        &root.path().join(".loopness/state/reviews.jsonl"),
        &(events.join("\n") + "\n"),
    );

    let table = numbers(root.path(), &[]);

    let words = |reviewer: &str| -> Vec<String> {
        table
            .lines()
            .find(|line| line.contains(reviewer))
            .unwrap_or_else(|| panic!("no line of {reviewer}: {table}"))
            .split_whitespace()
            .map(str::to_string)
            .collect()
    };
    assert_eq!(
        words("codereview-api"),
        [
            "2026-12-12",
            "codereview-api",
            "api",
            "solo",
            "30",
            "1",
            "3/2/1",
            "SHIP"
        ],
        "{table}"
    );
    let web: Vec<&str> = table
        .lines()
        .filter(|line| line.contains("codereview-web"))
        .collect();
    assert_eq!(web.len(), 2, "{table}");
    let ended: Vec<&str> = web[0].split_whitespace().collect();
    assert_eq!(ended[4], "ended", "{table}");
    let open: Vec<&str> = web[1].split_whitespace().collect();
    assert_eq!(
        open,
        [
            "2026-12-12",
            "codereview-web",
            "web",
            "parts",
            "open",
            "0",
            "-",
            "-"
        ],
        "{table}"
    );
    assert_eq!(words("codereview-db")[4], "ended", "{table}");
    assert_eq!(words("fix/codereview-api")[4], "open", "{table}");
    assert!(
        table
            .contains("Reviews: 5 (1 complete, 2 ended with no report, 2 open). In parts mode: 1."),
        "{table}"
    );
    assert!(
        table.contains("Findings: 3 raised, 2 fixed, 1 accepted as-is (1 of 3)."),
        "{table}"
    );
    assert!(
        table.contains("Verdicts: 1 SHIP, 0 DO NOT SHIP."),
        "{table}"
    );
    let later = numbers(root.path(), &["--since", "2026-12-13"]);
    assert!(
        later.contains("Reviews: 0 (0 complete, 0 ended with no report, 0 open)."),
        "{later}"
    );
    let json: serde_json::Value = serde_json::from_str(&numbers(root.path(), &["--json"])).unwrap();
    assert_eq!(json.as_array().unwrap().len(), 5);
    assert_eq!(json[0]["minutes"], 30);
    assert_eq!(json[0]["verdict"], "SHIP");
}

#[test]
fn sc326_the_edges_of_the_review_numbers() {
    use loopness::review::numbers::{self, Event};
    let root = TempDir::new().unwrap();
    write(
        &root.path().join(".loopness/loopness.toml"),
        "schema = 1\n\n[project]\nname = \"shop\"\n\n[git]\nflow = \"trunk\"\nrelease = \"main\"\n\n[agents]\ncli = \"claude\"\n",
    );
    let run = |args: &[&str]| {
        loopness::process::output(
            Command::new(env!("CARGO_BIN_EXE_loopness"))
                .current_dir(root.path())
                .args(["review", "numbers"])
                .args(args),
        )
        .unwrap()
    };
    // No event file: no review.
    let table = numbers(root.path(), &[]);
    assert!(table.contains("Reviews: 0 (0 complete"), "{table}");
    // An event file that Loopness cannot read, and a date that is not valid.
    let events = root.path().join(".loopness/state/reviews.jsonl");
    std::fs::create_dir_all(&events).unwrap();
    let output = run(&[]);
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains("cannot read") && error.contains("reviews.jsonl"),
        "{error}"
    );
    // A failure to write an event stops nothing: the event is not in the file.
    let project = loopness::session::project(root.path(), None).unwrap();
    let event = Event {
        time: "2026-12-12T09:00:00Z".to_string(),
        event: "opened".to_string(),
        reviewer: "codereview-api".to_string(),
        ..Event::default()
    };
    numbers::record(&project, &event);
    assert_eq!(std::fs::read_dir(&events).unwrap().count(), 0);
    std::fs::remove_dir(&events).unwrap();
    let output = run(&["--since", "12/12/2026"]);
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains("`12/12/2026` is not a valid date in the form YYYY-MM-DD"),
        "{error}"
    );

    // A report of no open review and an event of an other kind count nothing. A report with no
    // dispatch counts the minutes from the open. 2 complete reviews give the median of 2 values.
    let lines = [
        r#"{"time":"2026-12-12T09:00:00Z","event":"report","reviewer":"codereview-x","findings":[9,9,9],"verdict":"SHIP"}"#,
        r#"{"time":"2026-12-12T10:00:00Z","event":"opened","reviewer":"codereview-a","services":["api"]}"#,
        r#"{"time":"2026-12-12T10:20:00Z","event":"report","reviewer":"codereview-a","findings":[1,1,0],"verdict":"SHIP"}"#,
        r#"{"time":"2026-12-12T11:00:00Z","event":"opened","reviewer":"codereview-b","services":["web"]}"#,
        r#"{"time":"2026-12-12T11:00:00Z","event":"dispatch","reviewer":"codereview-b"}"#,
        // A dispatch with a time that is not valid: the minutes count from the open.
        r#"{"time":"2026-12-12T12:00:00Z","event":"opened","reviewer":"codereview-c","services":["db"]}"#,
        r#"{"time":"later","event":"dispatch","reviewer":"codereview-c"}"#,
        r#"{"time":"2026-12-12T12:40:00Z","event":"report","reviewer":"codereview-c","findings":[0,0,0],"verdict":"SHIP"}"#,
        r#"{"time":"2026-12-12T13:00:00Z","event":"opened","reviewer":"codereview-d","services":["db"]}"#,
        r#"{"time":"2026-12-12T13:50:00Z","event":"report","reviewer":"codereview-d","findings":[0,0,0],"verdict":"SHIP"}"#,
        r#"{"time":"2026-12-12T11:10:00Z","event":"pause","reviewer":"codereview-b"}"#,
        r#"{"time":"2026-12-12T11:30:00Z","event":"report","reviewer":"codereview-b","findings":[2,1,1],"verdict":"DO NOT SHIP"}"#,
    ];
    write(&events, &(lines.join("\n") + "\n"));
    let table = numbers(root.path(), &[]);
    assert!(table.contains("Reviews: 4 (4 complete"), "{table}");
    assert!(!table.contains("codereview-x"), "{table}");
    let row = table
        .lines()
        .find(|line| line.contains("codereview-c"))
        .unwrap_or_default();
    assert_eq!(row.split_whitespace().nth(4), Some("40"), "{table}");
    // 4 values, 20, 30, 40 and 50: the median is the mean of the 2 in the middle.
    assert!(
        table.contains("Time: median 35 minutes from the dispatch to REVIEW COMPLETE."),
        "{table}"
    );

    // The verdict of a report: DO NOT SHIP, and a text that is no verdict.
    assert_eq!(
        numbers::report_values("Verdict: DO NOT SHIP"),
        (None, "DO NOT SHIP".to_string())
    );
    assert_eq!(
        numbers::report_values("Verdict: maybe"),
        (None, String::new())
    );
}

#[test]
fn sc327_the_edges_of_the_task_index() {
    let root = TempDir::new().unwrap();
    write(
        &root.path().join(".loopness/loopness.toml"),
        "schema = 1\n\n[project]\nname = \"shop\"\n\n[git]\nflow = \"trunk\"\nrelease = \"main\"\n\n[agents]\ncli = \"claude\"\n\n[[services]]\nname = \"api\"\npath = \"api\"\nexec = \"host\"\n\n[[services]]\nname = \"api-v2\"\npath = \"api-v2\"\nexec = \"host\"\n",
    );
    let index = |root: &std::path::Path| {
        loopness::process::output(
            Command::new(env!("CARGO_BIN_EXE_loopness"))
                .current_dir(root)
                .env("LOOPNESS_AGENT", "architect")
                .args(["review", "index"]),
        )
        .unwrap()
    };
    let tasks = root.path().join(".loopness/codereview/tasks");
    // No task file of a service: the longest service at the start of the name, and the topic
    // with no `-review` at its end. A name of no service: no service.
    write(
        &tasks.join("2026-12-10-api-v2-filters-review/notes.md"),
        "No finding.\n",
    );
    write(&tasks.join("2026-12-11-misc/notes.md"), "No finding.\n");
    let output = index(root.path());
    assert!(output.status.success(), "{output:?}");
    let text = std::fs::read_to_string(tasks.join("INDEX.md")).unwrap();
    assert!(text.contains("| 2026-12-11 | — | misc |"), "{text}");
    assert!(text.contains("| 2026-12-10 | api-v2 | filters |"), "{text}");
    // An index file or a tasks folder that Loopness cannot write.
    std::fs::remove_file(tasks.join("INDEX.md")).unwrap();
    std::fs::create_dir_all(tasks.join("INDEX.md")).unwrap();
    let output = index(root.path());
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains("cannot write") && error.contains("INDEX.md"),
        "{error}"
    );
    std::fs::remove_dir_all(&tasks).unwrap();
    write(&tasks, "");
    let output = index(root.path());
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("cannot make the folder"), "{error}");
}

#[test]
fn sc337_a_date_out_of_range() {
    let root = TempDir::new().unwrap();
    write(
        &root.path().join(".loopness/loopness.toml"),
        "schema = 1\n\n[project]\nname = \"shop\"\n\n[git]\nflow = \"trunk\"\nrelease = \"main\"\n\n[agents]\ncli = \"claude\"\n",
    );
    for date in ["2026-13-45", "2026-02-30", "2026-00-10"] {
        let output = loopness::process::output(
            Command::new(env!("CARGO_BIN_EXE_loopness"))
                .current_dir(root.path())
                .args(["review", "numbers", "--since", date]),
        )
        .unwrap();
        assert!(!output.status.success(), "{date}");
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            error.contains(&format!(
                "`{date}` is not a valid date in the form YYYY-MM-DD"
            )),
            "{error}"
        );
    }
    // A time of an event with a value out of range is not a time. A dispatch at the minute 61 or
    // the second 60: the minutes count from the open. A report at the hour 25: no minutes.
    let events = [
        r#"{"time":"2026-12-12T10:00:00Z","event":"opened","reviewer":"codereview-a","services":["api"]}"#,
        r#"{"time":"2026-12-12T10:61:00Z","event":"dispatch","reviewer":"codereview-a"}"#,
        r#"{"time":"2026-12-12T10:30:00Z","event":"report","reviewer":"codereview-a","findings":[0,0,0],"verdict":"SHIP"}"#,
        r#"{"time":"2026-12-12T12:00:00Z","event":"opened","reviewer":"codereview-b","services":["web"]}"#,
        r#"{"time":"2026-12-12T12:00:60Z","event":"dispatch","reviewer":"codereview-b"}"#,
        r#"{"time":"2026-12-12T12:20:00Z","event":"report","reviewer":"codereview-b","findings":[0,0,0],"verdict":"SHIP"}"#,
        r#"{"time":"2026-12-12T13:00:00Z","event":"opened","reviewer":"codereview-c","services":["db"]}"#,
        r#"{"time":"2026-12-12T25:20:00Z","event":"report","reviewer":"codereview-c","findings":[0,0,0],"verdict":"SHIP"}"#,
        // A review across an hour, with seconds: 19 minutes and 30 seconds.
        r#"{"time":"2026-12-12T14:50:30Z","event":"opened","reviewer":"codereview-d","services":["api"]}"#,
        r#"{"time":"2026-12-12T15:10:00Z","event":"report","reviewer":"codereview-d","findings":[0,0,0],"verdict":"SHIP"}"#,
    ];
    write(
        &root.path().join(".loopness/state/reviews.jsonl"),
        &(events.join("\n") + "\n"),
    );
    let table = numbers(root.path(), &["--since", "2026-02-28"]);
    let minutes = |reviewer: &str| {
        table
            .lines()
            .find(|line| line.contains(reviewer))
            .and_then(|line| line.split_whitespace().nth(4))
            .unwrap_or_default()
            .to_string()
    };
    assert_eq!(minutes("codereview-a"), "30", "{table}");
    assert_eq!(minutes("codereview-b"), "20", "{table}");
    assert_eq!(minutes("codereview-c"), "open", "{table}");
    assert_eq!(minutes("codereview-d"), "19", "{table}");
}
