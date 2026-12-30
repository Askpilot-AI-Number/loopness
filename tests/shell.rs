//! The reader of a shell command (`src/agentcli/shell.rs`), for the scenarios SC653 to SC657 and
//! SC665 of `docs/scenarios/agentcli.md`.

use loopness::agentcli::shell::read;
use std::time::{Duration, Instant};

/// An unknown word in the lists of this file.
const UNKNOWN: &str = "?";
/// The mark of a command that only prints a heredoc, after its words.
const PRINTS: &str = "<<";

/// The samples that the reader accepts, each with its commands.
fn accepted() -> Vec<(String, Vec<Vec<&'static str>>)> {
    let heredoc = |text: &str| format!("git commit -m \"$(cat <<'EOF'\n{text}EOF\n)\"");
    let message = vec![vec!["cat", PRINTS], vec!["git", "commit", "-m", UNKNOWN]];
    let mut samples: Vec<(String, Vec<Vec<&str>>)> = [
        // Words and characters.
        ("git status", vec![vec!["git", "status"]]),
        (" git\t status ", vec![vec!["git", "status"]]),
        (
            "git _-./:,@%+= a=b A9",
            vec![vec!["git", "_-./:,@%+=", "a=b", "A9"]],
        ),
        // Operators.
        (
            "git a && gh b || ps c; tmux d | docker e\ngit f",
            vec![
                vec!["git", "a"],
                vec!["gh", "b"],
                vec!["ps", "c"],
                vec!["tmux", "d"],
                vec!["docker", "e"],
                vec!["git", "f"],
            ],
        ),
        (
            "git a&&gh b||ps c;tmux d|docker e",
            vec![
                vec!["git", "a"],
                vec!["gh", "b"],
                vec!["ps", "c"],
                vec!["tmux", "d"],
                vec!["docker", "e"],
            ],
        ),
        (
            "git a &&\ngh b || \nps c |\n tmux d",
            vec![
                vec!["git", "a"],
                vec!["gh", "b"],
                vec!["ps", "c"],
                vec!["tmux", "d"],
            ],
        ),
        ("git a;", vec![vec!["git", "a"]]),
        ("git a\n", vec![vec!["git", "a"]]),
        // Single quotes.
        (
            "git 'a \"$X\" `b` \\ \n;' ''",
            vec![vec!["git", "a \"$X\" `b` \\ \n;", ""]],
        ),
        ("git 'a'\\''b'c", vec![vec!["git", "a'bc"]]),
        // Double quotes.
        (
            "git \"\\$a \\`b\\` \\\"c\\\" \\\\ d\\\ne \\x 'f' é\" \"\"",
            vec![vec!["git", "$a `b` \"c\" \\ de \\x 'f' é", ""]],
        ),
        // A backslash outside quotes.
        ("git a\\ b\\;\\$X\\é", vec![vec!["git", "a b;$Xé"]]),
        ("git a\\\nb \\\n c \\\n", vec![vec!["git", "ab", "c"]]),
        (
            "\\\ngit a && \\\n gh b",
            vec![vec!["git", "a"], vec!["gh", "b"]],
        ),
        ("git a\\\tb", vec![vec!["git", "a\tb"]]),
        // Heredocs.
        (
            "git a <<'EOF' -m b && gh c\nit's $X `d` \\ \" ) EOF\n EOF\nEOF\nps d",
            vec![
                vec!["git", "a", "-m", "b"],
                vec!["gh", "c"],
                vec!["ps", "d"],
            ],
        ),
        ("git a <<\"E_1\"\nE_1", vec![vec!["git", "a"]]),
        (
            "git a<<'E' &&\nx\nE\ngh b",
            vec![vec!["git", "a"], vec!["gh", "b"]],
        ),
        (
            "git a <<'E'\nE\ngh b <<'E'\nE\n",
            vec![vec!["git", "a"], vec!["gh", "b"]],
        ),
        (
            "git a <<'E' \"$(gh b)\" 'c'\nx\nE\n",
            vec![vec!["gh", "b"], vec!["git", "a", UNKNOWN, "c"]],
        ),
        // `"$( … )"`.
        (
            "git log \"$(git branch --show-current)\" x",
            vec![
                vec!["git", "branch", "--show-current"],
                vec!["git", "log", UNKNOWN, "x"],
            ],
        ),
        (
            "git \"a$(gh 'b)' \"c d\" e\\)f; ps g\n)h\"i",
            vec![
                vec!["gh", "b)", "c d", "e)f"],
                vec!["ps", "g"],
                vec!["git", UNKNOWN],
            ],
        ),
        // Only a `cat` with a heredoc has the mark.
        ("git \"$(cat)\"", vec![vec!["cat"], vec!["git", UNKNOWN]]),
        (
            "gh \"$(git a <<'E'\nx\nE\n)\"",
            vec![vec!["git", "a"], vec!["gh", UNKNOWN]],
        ),
        (
            "git commit -m \"$(cat <<'A'\nx\nA\n)\" -m \"$(cat<<\"B\"\ny\nB\n)\"",
            vec![
                vec!["cat", PRINTS],
                vec!["cat", PRINTS],
                vec!["git", "commit", "-m", UNKNOWN, "-m", UNKNOWN],
            ],
        ),
    ]
    .into_iter()
    .map(|(text, commands)| (text.to_string(), commands))
    .collect();
    // The usual messages. bash 3.2 reads them in the same way too.
    for text in [
        "",
        "fix(api): use `x` (#12)\n",
        "It's \"a (b\" and don't\n",
        "# Head (a)\n\n- one #5 (b) 'c d'\n",
        "a $X $5 \\n b\n",
        "a#b (c\nd)\n",
    ] {
        samples.push((heredoc(text), message.clone()));
    }
    samples
}

#[test]
fn sc653_the_commands_and_the_words_of_a_text() {
    for (text, commands) in accepted() {
        let read = read(&text).unwrap_or_else(|| panic!("no commands: {text}"));
        let read: Vec<Vec<&str>> = read
            .iter()
            .map(|command| {
                let word = |word| Option::as_deref(word).unwrap_or(UNKNOWN);
                let mark = command.prints.then_some(PRINTS);
                command.words.iter().map(word).chain(mark).collect()
            })
            .collect();
        assert_eq!(read, commands, "{text}");
    }
    // bash 3.2 gives a syntax error for 1 apostrophe with no pair, and it runs nothing.
    let text = "git commit -m \"$(cat <<'EOF'\nIt's `a` ) \"\nEOF\n)\" && gh b";
    assert!(read(text).is_some());
}

#[test]
fn sc654_a_form_that_the_reader_does_not_accept() {
    let texts = [
        // Characters.
        "git log ${X}",
        "git log $X",
        "git log $'x'",
        "git log $(gh b)",
        "git log `gh b`",
        "git log {a,b}",
        "git log *",
        "git log a?",
        "git log [a]",
        "git log ~",
        "git log a^",
        "git log !a",
        "git log # a",
        "git log a#b",
        "git log é",
        "git log a\u{a0}b",
        "git log\rstatus",
        "git log a\u{7}",
        "git log \\\u{7}",
        "git log \\\r",
        "git log 'a\0b'",
        "git log > a",
        "git log 2>&1",
        "git log < a",
        "git log <(curl x)",
        "git log >(curl x)",
        "(git log)",
        "git log )",
        "{ git log; }",
        // The first word, and `=`.
        "\"git\" status",
        "'git' status",
        "g\\it status",
        "git\\\nstatus",
        "gi\\\nt status",
        "X=1 git status",
        "git =a",
        "git ''=a",
        "git \"\"=a",
        "git \\\n=a",
        // Operators.
        "",
        " ",
        "\n",
        "git status & curl x",
        "git status &",
        "git status |& curl x",
        "git status &&& curl x",
        "git status &| curl x",
        "&& git a",
        "; git a",
        "\ngit a",
        "git a &&",
        "git a ||",
        "git a |",
        "git a && ;",
        "git a && || git b",
        "git a ;; git b",
        "git a;\ngit b",
        "git a\n\ngit b",
        "git a \\\n\n\n",
        // Only 1 new line after `&&`, `||` or `|`.
        "git a &&\n\ngit b",
        "git a ||\n\ngit b",
        "git a |\n \ngit b",
        "git a &&\n\\\n\ngit b",
        "git a &&\n",
        "git a <<'E' &&\nx\nE\n\ngit b",
        "git log \"$(git a &&\n\ngit b)\"",
        // Quotes with no end, and a `\` at the end.
        "git 'a",
        "git \"a",
        "git a\\",
        "git \"a\\",
        // Double quotes.
        "git \"$X\"",
        "git \"${X}\"",
        "git \"a $ b\"",
        "git \"$\"",
        "git \"`gh b`\"",
        "git \"$((1+1))\"",
        // `"$( … )"`.
        "git \"$()\"",
        "git \"$(gh a\"",
        "git \"$(gh a &&)\"",
        "git \"$(gh \"$(ps b)\")\"",
        "git \"$(gh > b)\"",
        "git \"$(cat <<'E')\"\nE\n",
        "git \"$(cat <<'E'\nx\nE)\"",
        "git \"$(cat <<'E'\nx\nE\"",
        // Heredocs.
        "git a <<E\nE\n",
        "git a <<\\E\nE\n",
        "git a <<-'E'\nE\n",
        "git a <<<'E'\nE\n",
        "git a << 'E'\nE\n",
        "git a <<''\n\n",
        "git a <<'E F'\nE F\n",
        "git a <<'E-F'\nE-F\n",
        "git a <<'E",
        "git a <<'E'x\nEx\nE\n",
        "git a <<'E'\\\nx\nEx\nE\n",
        "git a <<'E'",
        "git a <<'E' b",
        "git \"$(cat <<'E' )\"",
        "git a <<'E'\nx\n",
        "git a <<'E'\nE \n",
        "git a <<'E'\n E\n",
        "git a <<'E' <<'F'\nE\nF\n",
        "git a <<'E' 'b\nc'\nE\n",
        "git a <<'E' \"b\nc\"\nE\n",
        "git a <<'E' \"b\\\nc\"\nE\n",
        "git a <<'E' \\\n b\nE\n",
        "git a <<'E' \"$(gh b\n)\"\nE\n",
        // The shells take `2` as the number of the input.
        "docker volume 2<<'E' rm x\nE\n",
        "docker volume 12<<'E' rm x\nE\n",
        // zsh runs `cat` for a heredoc with no command.
        "<<'E'\nE\n",
        "git a && <<'E'\nE\ngit b",
    ];
    for text in texts {
        assert!(read(text).is_none(), "{text}");
    }
}

/// bash 3.2 (`sh` and `bash` of macOS) looks for the `)` of a `$( … )` in the text of a heredoc too,
/// and it can then run a part of the text.
#[test]
fn sc655_a_text_that_bash_3_2_reads_in_a_different_way() {
    for text in [
        "a ) \"; curl x; \"",
        "one ) two `curl x` three",
        "a )",
        "(a",
        ":-)",
        "a '(' ) \"; curl x; \" (",
        "\"a",
        "\"a `b` $X\"",
        "\"a $X\"",
        "\"a \\\" b\"",
        "`a",
        "`a \\` b`",
        "`a 'b'`",
        "`a \"b\"`",
        "`a $X`",
        "a \\' b",
        "a \\) b",
        "a \\",
        "$(a)",
        "${a}",
        "$'a'",
        "# it's",
        "# a (\n)",
        "( # a )\n",
        "# a 'b\nc'",
        "a # \"b\nc\"",
        "\t# a )",
    ] {
        let command = format!("git commit -m \"$(cat <<'EOF'\n{text}\nEOF\n)\"");
        assert!(read(&command).is_none(), "{text}");
    }
    // An apostrophe with its pair after the heredoc.
    let command = "git commit -m \"$(cat <<'EOF'\nit's\nEOF\n)\"; git log ' ) \" ; curl x ; \" '";
    assert!(read(command).is_none());
    // Outside a `$( … )`, bash 3.2 knows a heredoc.
    assert!(read("git a <<'EOF'\na ) \"; curl x; \"\nEOF\n").is_some());
}

#[test]
fn sc665_a_long_command() {
    let size = 250_000;
    let long = |text: &str| text.repeat(size / text.len());
    let heredoc = |text: &str| format!("git a \"$(cat <<'E'\n{text}\nE\n)\"");
    for (name, text, accepted) in [
        ("1 quoted word", format!("git '{}'", long("a")), true),
        (
            "1 word in double quotes",
            format!("git \"{}\"", long("a")),
            true,
        ),
        ("commands with `;`", long("git a;"), true),
        ("commands with a heredoc", long("git a <<'E'\nE\n"), true),
        ("only `'`", long("'"), false),
        ("only `\\`", long("\\"), false),
        ("only `\"$(`", long("\"$("), false),
        (
            "many `\"$( … )\"`",
            format!("git {}", long("\"$(git a)\" ")),
            true,
        ),
        (
            "no end line",
            format!("git a <<'E'\n{}", long("F\n")),
            false,
        ),
        ("a heredoc with `'`", heredoc(&long("a'b'")), true),
        ("a heredoc with `(`", heredoc(&long("(")), false),
        ("a heredoc with `# '`", heredoc(&long("# ''\n")), true),
    ] {
        let start = Instant::now();
        let commands = read(&text);
        let time = start.elapsed();
        assert_eq!(commands.is_some(), accepted, "{name}");
        assert!(time < Duration::from_secs(1), "{name}: {time:?}");
    }
}

/// The real shells read each accepted sample as the reader does.
#[cfg(unix)]
mod real {
    use super::{PRINTS, UNKNOWN, accepted};
    use loopness::{detect::program, process};
    use std::collections::BTreeSet;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::process::{Command, Stdio};

    /// A folder with only programs that write their arguments into a file of `$LOG`, then end with
    /// the exit code `$CODE`.
    fn programs() -> tempfile::TempDir {
        let bin = tempfile::TempDir::new().unwrap();
        for name in ["git", "gh", "ps", "tmux", "docker", "cat", "curl"] {
            // `read` of `sh` is in the shell: `cat` prints its input with no other program.
            let input = match name {
                "cat" => "while IFS= read -r line; do printf '%s\\n' \"$line\"; done",
                _ => ":",
            };
            let body = format!(
                "#!/bin/sh\nprintf '%s\\0' {name} \"$@\" > \"$LOG/$$\"\n{input}\nexit \"$CODE\"\n"
            );
            // `cp` writes the program: see `Sandbox::fake`.
            let draft = bin.path().join("draft");
            fs::write(&draft, body).unwrap();
            fs::set_permissions(&draft, fs::Permissions::from_mode(0o755)).unwrap();
            let mut copy = Command::new("cp");
            let copied = process::status(copy.arg("-p").arg(&draft).arg(bin.path().join(name)));
            assert!(copied.unwrap().success());
        }
        bin
    }

    /// The commands that `shell` runs for `text`, each with its words. Its PATH has only `bin`, the
    /// folder of [`programs`], and each program ends with the exit code `code`.
    fn runs(shell: &Path, bin: &Path, text: &str, code: &str) -> Vec<Vec<String>> {
        let log = tempfile::TempDir::new().unwrap();
        let mut command = Command::new(shell);
        command.env_clear().env("PATH", bin).env("LOG", log.path());
        command.env("CODE", code).current_dir(log.path());
        command.args(["-c", text]).stdin(Stdio::null());
        let output = process::output(&mut command).unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert_eq!(error, "", "{}: {text}", shell.display());
        let files = fs::read_dir(log.path()).unwrap();
        files
            .map(|file| {
                let text = fs::read_to_string(file.unwrap().path()).unwrap();
                let words = text.strip_suffix('\0').unwrap().split('\0');
                words.map(str::to_string).collect()
            })
            .collect()
    }

    /// True when a run has the words of `command`. An unknown word is each text.
    fn same(run: &[String], command: &[&str]) -> bool {
        let word = |(run, word): (&String, &&str)| *word == UNKNOWN || run == word;
        let command = command.strip_suffix(&[PRINTS]).unwrap_or(command);
        run.len() == command.len() && run.iter().zip(command).all(word)
    }

    /// Each accepted sample gives the same words in `shell` as in the reader, and no other command.
    fn compare(shell: &Path, bin: &Path) {
        for (text, commands) in accepted() {
            // With the exit code 0, a command after `||` does not run, and with 1, a command after
            // `&&` does not run.
            let mut all = runs(shell, bin, &text, "0");
            all.extend(runs(shell, bin, &text, "1"));
            let place = format!("{}: {text}\n{all:?}", shell.display());
            let mut seen = BTreeSet::new();
            for run in &all {
                let known = commands.iter().position(|command| same(run, command));
                assert!(known.is_some(), "{run:?} in {place}");
                seen.extend(known);
            }
            let different: BTreeSet<_> = commands.iter().collect();
            assert_eq!(seen.len(), different.len(), "{place}");
        }
    }

    #[test]
    fn sc654_the_real_shells_read_the_same_words() {
        let shells = ["sh", "bash", "zsh"].into_iter().filter_map(program::find);
        let shells: Vec<_> = shells.collect();
        assert!(shells.len() >= 2, "the tests need sh and bash");
        let bin = programs();
        let bin = bin.path();
        std::thread::scope(|scope| {
            for shell in &shells {
                scope.spawn(move || compare(shell, bin));
            }
        });
    }
}
