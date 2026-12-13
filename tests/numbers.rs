//! SC224 of `docs/scenarios/reviewers.md`: the review numbers from a written event file. It runs
//! on each system.

mod common;

use common::write;
use std::process::Command;
use tempfile::TempDir;

/// Run `loopness review numbers` with `args` in the project `root`.
fn numbers(root: &std::path::Path, args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_loopness"))
        .current_dir(root)
        .args(["review", "numbers"])
        .args(args)
        .output()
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
