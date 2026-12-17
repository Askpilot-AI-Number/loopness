//! The scenarios SC255 and SC256 of `docs/scenarios/gate.md`: the CC and the coverage of each
//! function, from the fixtures of `tests/fixtures/crap/`. They run on each system.

use loopness::catalog;
use loopness::review::complexity;
use loopness::review::crap::{self, Change};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

fn fixture(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/crap")
        .join(path)
}

/// The name, the first line, the last line and the CC of each function of a fixture file.
fn functions(path: &str) -> Vec<(String, usize, usize, i64)> {
    let languages = catalog::languages().unwrap();
    let (rules, grammar) = complexity::rules_of(&languages, path).expect("rules for the file");
    let text = fs::read_to_string(fixture(path)).unwrap();
    complexity::functions(&text, rules, grammar)
        .unwrap()
        .into_iter()
        .map(|function| (function.name, function.line, function.end, function.cc))
        .collect()
}

fn expected(rows: &[(&str, usize, usize, i64)]) -> Vec<(String, usize, usize, i64)> {
    rows.iter()
        .map(|(name, line, end, cc)| (name.to_string(), *line, *end, *cc))
        .collect()
}

#[test]
fn sc255_the_cc_of_each_language() {
    // Python: `elif`, a comprehension with `if`, `and`, `match` with 3 arms ("arms - 1"), a lambda
    // in a variable.
    assert_eq!(
        functions("python/calc.py"),
        expected(&[
            ("grade", 4, 9, 3),
            ("total", 12, 16, 3),
            ("total.price", 13, 14, 2),
            ("Cart.add", 20, 23, 3),
            ("Cart.kind", 25, 32, 3),
            ("double", 35, 35, 2),
            ("unused", 38, 41, 2),
        ])
    );
    // TypeScript: `??`, `for of`, `&&`, a `switch` with 2 cases and a default, `||` and a ternary.
    assert_eq!(
        functions("typescript/calc.ts"),
        expected(&[
            ("grade", 2, 9, 3),
            ("total", 11, 18, 3),
            ("total.price", 12, 12, 2),
            ("Cart.add", 21, 26, 3),
            ("Cart.kind", 28, 37, 3),
            ("double", 40, 40, 2),
            ("unused", 42, 44, 3),
        ])
    );
    // TSX: JSX, and a generic arrow function `<T,>`.
    assert_eq!(
        functions("tsx/view.tsx"),
        expected(&[("Badge", 2, 4, 3), ("first", 6, 6, 2)])
    );
    // JavaScript: the name from the key of a pair, `catch`, an anonymous arrow function.
    assert_eq!(
        functions("javascript/calc.js"),
        expected(&[
            ("grade", 2, 9, 3),
            ("save", 12, 14, 2),
            ("Store.load", 18, 24, 3),
            ("each", 27, 29, 1),
            ("each.<anonymous>", 28, 28, 2),
        ])
    );
    // Rust: a closure in a `let`, an `impl`, `match` with 3 arms.
    assert_eq!(
        functions("rust/src/calc.rs"),
        expected(&[
            ("grade", 3, 11, 3),
            ("total", 13, 22, 3),
            ("total.price", 14, 14, 1),
            ("Cart.add", 27, 32, 3),
            ("Cart.kind", 34, 40, 3),
            ("unused", 43, 45, 3),
        ])
    );
    // Go: a function literal in `:=`, methods, a `switch` with 2 cases and a default.
    assert_eq!(
        functions("go/calc.go"),
        expected(&[
            ("Grade", 4, 11, 3),
            ("Total", 13, 25, 2),
            ("Total.price", 14, 19, 2),
            ("Add", 29, 34, 3),
            ("Kind", 36, 45, 3),
            ("Unused", 47, 52, 3),
            ("Apply", 54, 61, 2),
            ("Apply.double", 55, 55, 1),
        ])
    );
    // Java: a lambda in a variable, `case` with no count for `default`.
    assert_eq!(
        functions("java/src/main/java/com/example/Calc.java"),
        expected(&[
            ("Calc.grade", 8, 15, 3),
            ("Calc.total", 17, 26, 3),
            ("Calc.total.price", 18, 18, 2),
            ("Calc.add", 28, 33, 3),
            ("Calc.kind", 35, 44, 3),
            ("Calc.unused", 46, 48, 3),
        ])
    );
    // An abstract method has no body: it is not a function. A lambda in the arguments of a call
    // has no name: the name of the call is not its name.
    assert_eq!(
        functions("java/src/main/java/com/example/Shape.java"),
        expected(&[
            ("Shape.twice", 8, 10, 2),
            ("Shape.each", 12, 14, 1),
            ("Shape.each.<anonymous>", 13, 13, 2),
        ])
    );

    // Each node kind of the rules is a node kind of its grammar.
    let languages = catalog::languages().unwrap();
    let mut grammars = BTreeSet::new();
    for language in &languages.languages {
        let Some(rules) = &language.complexity else {
            continue;
        };
        for grammar in rules.grammars.values() {
            grammars.insert(grammar.clone());
            let tree = complexity::grammar(grammar)
                .unwrap_or_else(|| panic!("loopness has the grammar `{grammar}`"));
            let kinds = rules
                .functions
                .iter()
                .chain(&rules.scopes)
                .chain(rules.decisions.keys());
            for kind in kinds {
                assert!(
                    tree.id_for_node_kind(kind, true) != 0
                        || tree.id_for_node_kind(kind, false) != 0,
                    "`{kind}` of `{}` is a node kind of the grammar `{grammar}`",
                    language.key
                );
            }
        }
    }
    assert_eq!(
        grammars.into_iter().collect::<Vec<_>>(),
        [
            "go",
            "java",
            "javascript",
            "python",
            "rust",
            "tsx",
            "typescript"
        ]
    );
}

/// The rows of each function of the new file `file` in a copy of the fixture folder `folder`,
/// with the report `report`: (name, coverage in percent with 1 decimal).
fn coverage(folder: &str, file: &str, report: &str) -> Vec<(String, Option<f64>)> {
    let copy = tempfile::tempdir().unwrap();
    copy_folder(&fixture(folder), copy.path());
    let text = fs::read_to_string(fixture(folder).join(report)).unwrap();
    rows_in(copy.path(), "", file, &text)
}

/// The rows of the new file `file` in the service folder `folder` with the prefix `prefix`, with
/// the report text `report`: (name, coverage in percent with 1 decimal), in the order of the file.
fn rows_in(folder: &Path, prefix: &str, file: &str, report: &str) -> Vec<(String, Option<f64>)> {
    let changed: BTreeMap<String, Option<BTreeSet<usize>>> =
        [(file.to_string(), None)].into_iter().collect();
    let files = service_files(folder, folder);
    let change = Change {
        folder,
        changed: &changed,
        files: &files,
        start: "HEAD",
        prefix,
    };
    let languages = catalog::languages().unwrap();
    let text = report;
    let mut rows: Vec<(usize, String, Option<f64>)> = crap::rows(&languages, &change, text)
        .unwrap()
        .into_iter()
        .map(|row| {
            (
                row.line,
                row.name,
                row.cov.map(|cov| (cov * 10.0).round() / 10.0),
            )
        })
        .collect();
    rows.sort_by_key(|row| row.0);
    rows.into_iter().map(|(_, name, cov)| (name, cov)).collect()
}

/// The files of a service folder, as paths from `root` with `/`.
fn service_files(root: &Path, folder: &Path) -> BTreeSet<String> {
    let mut files = BTreeSet::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(service_files(root, &path));
        } else {
            let rest = path.strip_prefix(root).unwrap();
            let parts: Vec<String> = rest
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect();
            files.insert(parts.join("/"));
        }
    }
    files
}

fn copy_folder(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            fs::create_dir_all(&target).unwrap();
            copy_folder(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn percents(rows: &[(&str, f64)]) -> Vec<(String, Option<f64>)> {
    rows.iter()
        .map(|(name, cov)| (name.to_string(), Some(*cov)))
        .collect()
}

#[test]
fn sc256_the_coverage_of_each_function() {
    // Cobertura of coverage.py 7.18.0: the `<source>` /srv/calc of a container. Each line is 1
    // unit, and each branch of `condition-coverage` is 1 unit. The `def` line runs at import: it
    // is not a line of the function, so `unused` is 0%.
    assert_eq!(
        coverage("python", "calc.py", "coverage.xml"),
        percents(&[
            ("grade", 77.8),
            ("total", 100.0),
            ("total.price", 100.0),
            ("Cart.add", 100.0),
            ("Cart.kind", 36.4),
            ("double", 100.0),
            ("unused", 0.0),
        ])
    );
    // LCOV of vitest 5.1.2 (V8): `DA` lines and `BRDA` branches. Line 12 has the body of
    // `price`, so it is a line of `price`, not of `total`.
    assert_eq!(
        coverage("typescript", "calc.ts", "lcov.info"),
        percents(&[
            ("grade", 77.8),
            ("total", 100.0),
            ("total.price", 66.7),
            ("Cart.add", 100.0),
            ("Cart.kind", 42.9),
            ("double", 66.7),
            ("unused", 0.0),
        ])
    );
    // LCOV of cargo-llvm-cov 0.9.1, with the container path /srv/calc/src/calc.rs.
    assert_eq!(
        coverage("rust", "src/calc.rs", "lcov.info"),
        percents(&[
            ("grade", 85.7),
            ("total", 100.0),
            ("total.price", 100.0),
            ("Cart.add", 100.0),
            ("Cart.kind", 66.7),
            ("unused", 0.0),
        ])
    );
    // The Go profile of go 1.27.5: the module path example.com/calc/calc.go. A block counts its
    // statements: `Apply` has 4 of 5 statements (80%), with a block of 2. A block has its column:
    // on line 55, the block `double := func...` ran and belongs to `Apply`, and the body of
    // `double` did not run.
    assert_eq!(
        coverage("go", "calc.go", "coverage.out"),
        percents(&[
            ("Grade", 80.0),
            ("Total", 100.0),
            ("Total.price", 100.0),
            ("Add", 100.0),
            ("Kind", 50.0),
            ("Unused", 0.0),
            ("Apply", 80.0),
            ("Apply.double", 0.0),
        ])
    );
    // JaCoCo XML of JaCoCo 0.8.12: the package path com/example/Calc.java names the file under
    // src/main/java. `ci` gives the line, and `mb` and `cb` give the branches.
    assert_eq!(
        coverage("java", "src/main/java/com/example/Calc.java", "jacoco.xml"),
        percents(&[
            ("Calc.grade", 77.8),
            ("Calc.total", 100.0),
            ("Calc.total.price", 66.7),
            ("Calc.add", 85.7),
            ("Calc.kind", 42.9),
            ("Calc.unused", 0.0),
        ])
    );

    // 1 tool run has 1 base. The report of the root of a repository (vitest in a monorepo) names
    // `src/index.ts` of 2 services: the path with the prefix of the service wins, so the 0% of
    // `packages/web` does not count for `packages/api`.
    let monorepo = tempfile::tempdir().unwrap();
    fs::create_dir_all(monorepo.path().join("src")).unwrap();
    fs::write(
        monorepo.path().join("src/index.ts"),
        "export function add(a: number, b: number): number {\n  return a + b;\n}\n",
    )
    .unwrap();
    let lcov = "TN:\nSF:packages/api/src/index.ts\nDA:2,1\nend_of_record\nTN:\nSF:packages/web/src/index.ts\nDA:2,0\nend_of_record\n";
    assert_eq!(
        rows_in(monorepo.path(), "packages/api/", "src/index.ts", lcov),
        percents(&[("add", 100.0)])
    );
    // A report of this computer: the absolute path in the service folder names the file, and the
    // paths out of it do not count, also when 2 of them have 1 base.
    let here = tempfile::tempdir().unwrap();
    fs::write(here.path().join("calc.py"), "def calc():\n    return 1\n").unwrap();
    fs::write(here.path().join("util.py"), "def util():\n    return 2\n").unwrap();
    let lcov = format!(
        "TN:\nSF:{}/calc.py\nDA:2,1\nend_of_record\nTN:\nSF:/other/place/calc.py\nDA:2,0\nend_of_record\nTN:\nSF:/other/place/util.py\nDA:2,0\nend_of_record\n",
        here.path().display()
    );
    assert_eq!(
        rows_in(here.path(), "", "calc.py", &lcov),
        percents(&[("calc", 100.0)])
    );
    // A container with the service folder in /app, and a package `app` in the service: the base
    // /app/ of the 2 paths wins, so /app/main.py is `main.py`, not `app/main.py`.
    let container = tempfile::tempdir().unwrap();
    fs::create_dir_all(container.path().join("app")).unwrap();
    fs::write(
        container.path().join("main.py"),
        "def main():\n    return 1\n",
    )
    .unwrap();
    fs::write(
        container.path().join("app/main.py"),
        "def run():\n    return 2\n",
    )
    .unwrap();
    let lcov = "TN:\nSF:/app/main.py\nDA:2,1\nend_of_record\nTN:\nSF:/app/app/main.py\nDA:2,0\nend_of_record\n";
    assert_eq!(
        rows_in(container.path(), "", "main.py", lcov),
        percents(&[("main", 100.0)])
    );

    // A report of an unknown format is an error with its first line.
    let languages = catalog::languages().unwrap();
    let changed: BTreeMap<String, Option<BTreeSet<usize>>> =
        [("calc.py".to_string(), None)].into_iter().collect();
    let files = service_files(&fixture("python"), &fixture("python"));
    let change = Change {
        folder: &fixture("python"),
        changed: &changed,
        files: &files,
        start: "HEAD",
        prefix: "",
    };
    let empty = crap::rows(
        &languages,
        &change,
        "<?xml version=\"1.0\" ?>\n<coverage></coverage>\n",
    )
    .unwrap_err()
    .to_string();
    assert_eq!(empty, "the coverage report lists no file");
    let error = crap::rows(&languages, &change, "cat: coverage.xml: No such file\n")
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("not LCOV, Cobertura XML, JaCoCo XML or a Go profile")
            && error.contains("Its first line: cat: coverage.xml: No such file"),
        "{error}"
    );
}

#[test]
fn sc323_the_edges_of_the_reports_and_the_rules() {
    use loopness::review::coverage::{self, Unit};
    /// The line, the total and the covered count of each unit of each file.
    type Lines = Vec<(String, Vec<(usize, u64, u64)>)>;
    let lines = |text: &str| -> Lines {
        coverage::read(text)
            .unwrap()
            .into_iter()
            .map(|(path, units)| {
                let units = units
                    .iter()
                    .map(
                        |Unit {
                             line,
                             total,
                             covered,
                             ..
                         }| (*line, *total, *covered),
                    )
                    .collect();
                (path, units)
            })
            .collect()
    };
    // An XML text that is not Cobertura or JaCoCo is not a report.
    let error = coverage::read("<html></html>\n").unwrap_err().to_string();
    assert!(error.contains("Its first line: <html></html>"), "{error}");
    // LCOV: a `DA` line or a `BRDA` line that is not valid counts nothing.
    assert_eq!(
        lines("SF:calc.py\nDA:x,1\nDA:3\nBRDA:3,0,0\nDA:4,1\nend_of_record\n"),
        [("calc.py".to_string(), vec![(4, 1, 1)])]
    );
    // The Go profile: a line with an other count of words, with no `:`, with no `.` or with a
    // value that is not a number counts nothing.
    let profile = "mode: set\nonly two\ncalc.go 1 1\ncalc.go:3,4.2 1 1\ncalc.go:x.1,4.2 1 1\ncalc.go:5.1,6.2 2 1\n";
    assert_eq!(lines(profile), [("calc.go".to_string(), vec![(5, 2, 2)])]);
    // Cobertura with 2 sources: the paths stay as the report gives them.
    let cobertura = "<?xml version=\"1.0\" ?>\n<coverage><sources><source>/a</source><source>/b</source></sources><packages><package><classes><class filename=\"calc.py\"><lines><line number=\"2\" hits=\"1\"/></lines></class></classes></package></packages></coverage>\n";
    assert_eq!(lines(cobertura), [("calc.py".to_string(), vec![(2, 1, 1)])]);
    // Cobertura with 1 source and a new line after `</source>`, as coverage.py 7.18.0 writes it: a
    // relative path starts at the source, and an absolute path stays.
    let cobertura = "<?xml version=\"1.0\" ?>\n<coverage>\n\t<sources>\n\t\t<source>/srv/calc</source>\n\t</sources>\n\t<packages><package><classes><class filename=\"calc.py\"><lines><line number=\"2\" hits=\"1\"/></lines></class><class filename=\"/opt/lib/util.py\"><lines><line number=\"3\" hits=\"1\"/></lines></class></classes></package></packages>\n</coverage>\n";
    assert_eq!(
        lines(cobertura),
        [
            ("/opt/lib/util.py".to_string(), vec![(3, 1, 1)]),
            ("/srv/calc/calc.py".to_string(), vec![(2, 1, 1)]),
        ]
    );
    // JaCoCo: a class of the default package has no folder, and the path of a different class is
    // its package and its file name.
    let jacoco = "<?xml version=\"1.0\" ?>\n<report name=\"calc\"><package name=\"\"><sourcefile name=\"Calc.java\"><line nr=\"3\" mi=\"0\" ci=\"2\" mb=\"0\" cb=\"0\"/></sourcefile></package><package name=\"com/example\"><class name=\"com/example/Util\" sourcefilename=\"Util.java\"/><sourcefile name=\"Util.java\"><line nr=\"4\" mi=\"0\" ci=\"1\" mb=\"0\" cb=\"0\"/></sourcefile></package></report>\n";
    assert_eq!(
        lines(jacoco),
        [
            ("Calc.java".to_string(), vec![(3, 1, 1)]),
            ("com/example/Util.java".to_string(), vec![(4, 1, 1)]),
        ]
    );

    // A grammar that Loopness does not have.
    let languages = catalog::languages().unwrap();
    let (rules, _) = complexity::rules_of(&languages, "calc.py").unwrap();
    assert!(complexity::grammar("cobol").is_none());
    let error = complexity::functions("x = 1\n", rules, "cobol")
        .unwrap_err()
        .to_string();
    assert_eq!(error, "loopness has no grammar `cobol`");
    // A skip pattern with a `*` at each end and in the middle: `*.test.*`.
    let (rules, _) = complexity::rules_of(&languages, "src/calc.ts").unwrap();
    assert!(complexity::is_skipped(rules, "src/calc.test.ts"));
    assert!(!complexity::is_skipped(rules, "src/calc.ts"));
    // A skip pattern with no `*`: only that name.
    let (rules, _) = complexity::rules_of(&languages, "conftest.py").unwrap();
    assert!(complexity::is_skipped(rules, "conftest.py"));
    assert!(!complexity::is_skipped(rules, "myconftest.py"));
    // A changed file that is not UTF-8 gets no row.
    let folder = tempfile::tempdir().unwrap();
    fs::write(
        folder.path().join("calc.py"),
        b"def calc():\n    return '\xff'\n",
    )
    .unwrap();
    assert_eq!(
        rows_in(
            folder.path(),
            "",
            "calc.py",
            "SF:calc.py\nDA:2,1\nend_of_record\n"
        ),
        []
    );
}
