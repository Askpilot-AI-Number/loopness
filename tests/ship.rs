//! The scenarios of `docs/scenarios/ship.md`, SC439 to SC445 of `messaging.md`, and SC446 to SC451,
//! SC457, SC460, SC463, SC464 and SC583 to SC596 of `board.md`. The git repositories have a local
//! bare repository as `origin`, and `gh` is a program of the test: no test goes to GitHub.
#![cfg(unix)]

mod common;

use common::{Sandbox, Terminal, TmuxServer, UNTIL_GO, read, wait_for, write};
use loopness::board::{Board, Status};
use loopness::mux::{Mux, PaneId};
use loopness::process;
use loopness::statefile::LockFile;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

const API: &str = "work/shop/api";
const CONFIG: &str = "work/shop/.loopness/loopness.toml";
const STATE: &str = "work/shop/.loopness/state";

/// The exit code and the error output of a run.
fn code(output: &Output) -> (i32, String) {
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn success(output: &Output) -> String {
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Wait up to 20 seconds until `done` is true.
fn until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(20), "no {what}");
        sleep(Duration::from_millis(50));
    }
}

/// The output of git in `folder`.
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

fn commit(sandbox: &Sandbox, folder: &str, file: &str) {
    write(&sandbox.path(&format!("{folder}/{file}")), "text\n");
    sandbox.git(folder, &["add", "-A"]);
    sandbox.git(folder, &["commit", "--quiet", "-m", file]);
}

/// Make `folder` a repository on `main` with 1 commit and a bare `origin`. git ignores the files of
/// the fake CLI.
fn repository(sandbox: &Sandbox, folder: &str, name: &str) {
    sandbox.git(folder, &["init", "--quiet", "-b", "main"]);
    write(&sandbox.path(&format!("{folder}/.gitignore")), ".fake-*\n");
    commit(sandbox, folder, "start.txt");
    let bare = format!("{name}.git");
    sandbox.git("", &["init", "--quiet", "--bare", "-b", "main", &bare]);
    let origin = sandbox.path(&bare).display().to_string();
    sandbox.git(folder, &["remote", "add", "origin", &origin]);
    sandbox.git(folder, &["push", "--quiet", "-u", "origin", "main"]);
}

/// The project `shop` with `services`, each with its own repository, and the key `ship`. An empty
/// `ship` is no key.
fn project(services: &[&str], ship: &str) -> Sandbox {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", services);
    write(&sandbox.path(&format!("{STATE}/initialized")), "");
    for service in services {
        repository(&sandbox, &format!("work/shop/{service}"), service);
    }
    set_ship(&sandbox, ship);
    sandbox
}

fn set_ship(sandbox: &Sandbox, ship: &str) {
    let path = sandbox.path(CONFIG);
    let text: String = read(&path)
        .lines()
        .filter(|line| !line.starts_with("ship = "))
        .map(|line| format!("{line}\n"))
        .collect();
    let key = format!("release = \"main\"\nship = \"{ship}\"\n");
    let text = match ship {
        "" => text,
        _ => text.replace("release = \"main\"\n", &key),
    };
    write(&path, &text);
}

/// Change the project to the integration flow, with the folder of `api` on the new branch `develop`.
fn integration(sandbox: &Sandbox) {
    let text = read(&sandbox.path(CONFIG)).replace(
        "flow = \"trunk\"\n",
        "flow = \"integration\"\nintegration = \"develop\"\n",
    );
    write(&sandbox.path(CONFIG), &text);
    sandbox.git(API, &["switch", "--quiet", "-c", "develop"]);
    sandbox.git(API, &["push", "--quiet", "-u", "origin", "develop"]);
}

/// Start the session of `shop` with the variables `env`: each pane gets them.
fn start(sandbox: &Sandbox, env: &[(&str, &str)]) -> TmuxServer {
    start_program(sandbox, Path::new(env!("CARGO_BIN_EXE_loopness")), env)
}

/// `start` with the loopness program at `program`.
fn start_program(sandbox: &Sandbox, program: &Path, env: &[(&str, &str)]) -> TmuxServer {
    let server = TmuxServer::new();
    start_on(&server, sandbox, program, env);
    server
}

/// `start_program` on `server`.
fn start_on(server: &TmuxServer, sandbox: &Sandbox, program: &Path, env: &[(&str, &str)]) {
    let output = process::output(
        sandbox
            .command(program)
            .current_dir(sandbox.path("work/shop"))
            .env("LOOPNESS_TMUX_SOCKET", &server.name)
            .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
            .envs(env.iter().copied())
            .arg("--no-attach")
            .stdin(Stdio::null()),
    )
    .expect("run loopness");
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
}

fn architect(sandbox: &Sandbox, server: &TmuxServer, args: &[&str]) -> Output {
    sandbox.session_as(server, "work/shop", "architect", args)
}

fn pane(server: &TmuxServer, option: &str, value: &str) -> PaneId {
    let panes = server.tmux.panes("shop", &[option]).unwrap();
    panes
        .into_iter()
        .find(|pane| pane.options[0] == value)
        .unwrap_or_else(|| panic!("no pane with {option} = {value}"))
        .id
}

/// Start the session with the pane of `api`, and with no board pane: its commit check does not run.
fn send_session(sandbox: &Sandbox) -> TmuxServer {
    let server = start(sandbox, &[]);
    success(&architect(sandbox, &server, &["board", "pane", "close"]));
    success(&architect(sandbox, &server, &["pane", "open", "api"]));
    wait_for(
        &server.tmux,
        &pane(&server, "@loopness-agent", "api"),
        "agent=api",
    );
    server
}

/// The text that the fake CLI in `folder` got.
fn input(sandbox: &Sandbox, folder: &str) -> String {
    std::fs::read_to_string(sandbox.path(&format!("{folder}/.fake-input"))).unwrap_or_default()
}

fn to_architect(sandbox: &Sandbox) -> String {
    input(sandbox, "work/shop/.loopness/the-architect")
}

/// Run `loopness board ARGS` as the Architect, with no session.
fn board(sandbox: &Sandbox, args: &[&str]) -> String {
    let mut all = vec!["board"];
    all.extend(args);
    success(&sandbox.loopness_as("work/shop", "architect", &all))
}

/// Add a task of `service` with the status `pr`: only a `ship` task gets it.
fn add_pr(sandbox: &Sandbox, service: &str, title: &str) {
    let id = board(sandbox, &["add", service, title, "-s", "ship"]);
    board(sandbox, &["set", id.trim(), "pr"]);
}

fn saved(sandbox: &Sandbox) -> Board {
    loopness::board::load(&sandbox.path(STATE)).expect("a valid board")
}

fn statuses(sandbox: &Sandbox) -> Vec<Status> {
    saved(sandbox).items.iter().map(|i| i.status).collect()
}

fn log(sandbox: &Sandbox) -> String {
    std::fs::read_to_string(sandbox.path(&format!("{STATE}/loop.log"))).unwrap_or_default()
}

/// Send `text` to `api` as `sender`, and check the refusal: the exit code 7, `cause` in the error and
/// in the loop log, and no text in the pane.
fn refused(sandbox: &Sandbox, server: &TmuxServer, sender: &str, text: &str, cause: &str) {
    let before = input(sandbox, API);
    let output = sandbox.session_as(server, "work/shop", sender, &["send", "api", text]);
    let (exit, error) = code(&output);
    assert_eq!(exit, 7, "{error}");
    assert!(error.contains(cause), "{error}");
    assert_eq!(input(sandbox, API), before);
    let line = log(sandbox).lines().last().unwrap().to_string();
    let wanted = format!("\t{sender} → api: {text} (NOT sent: {cause})");
    assert!(line.ends_with(&wanted), "{line}");
}

#[test]
fn sc439_the_way_person_refuses_a_ship_dispatch() {
    let sandbox = project(&["api"], "");
    board(&sandbox, &["add", "api", "Login", "-s", "ship"]);
    let server = send_session(&sandbox);
    for file in ["a.txt", "b.txt", "c.txt"] {
        write(&sandbox.path(&format!("{API}/{file}")), "new\n");
    }

    refused(
        &sandbox,
        &server,
        "architect",
        "/shiploop tasks/x/",
        "`ship` is `person` in loopness.toml: the person commits",
    );

    assert_eq!(statuses(&sandbox), [Status::Ship]);
    commit(&sandbox, API, "d.txt");
    success(&architect(&sandbox, &server, &["board", "check"]));
    assert_eq!(statuses(&sandbox), [Status::Done]);
    until("COMMITTED", || {
        to_architect(&sandbox).contains("COMMITTED api: ")
    });
}

#[test]
fn sc440_a_ship_dispatch() {
    for (ship, call, typed) in [
        ("ask", "", "/shiploop tasks/x/"),
        ("auto", "skill_call = \"$<skill>\"\n", "$shiploop tasks/x/"),
    ] {
        let sandbox = project(&["api", "web"], ship);
        let catalog = sandbox.path("home/.config/loopness/clis.toml");
        write(&catalog, &format!("{}{call}", read(&catalog)));
        commit(&sandbox, API, ".claude/skills/shiploop/SKILL.md");
        board(&sandbox, &["add", "api", "Login", "-s", "ship"]);
        board(&sandbox, &["add", "api", "Later", "-s", "build"]);
        board(&sandbox, &["add", "web", "Cart", "-s", "ship"]);
        let server = send_session(&sandbox);
        for file in ["a.txt", "b.txt", "c.txt"] {
            write(&sandbox.path(&format!("{API}/{file}")), "new\n");
        }

        let output = architect(&sandbox, &server, &["send", "api", "/shiploop tasks/x/"]);

        assert_eq!(code(&output).0, 0, "{}", code(&output).1);
        assert_eq!(
            input(&sandbox, API),
            format!("\x1b[200~{typed}\x1b[201~\r"),
            "{ship}"
        );
        assert_eq!(
            statuses(&sandbox),
            [Status::Pr, Status::Build, Status::Ship]
        );
        assert!(log(&sandbox).contains("\tboard: B1 api ship → pr\n"));
        // An other message changes no task.
        board(&sandbox, &["set", "B1", "ship"]);
        success(&architect(&sandbox, &server, &["send", "api", "hello"]));
        assert_eq!(statuses(&sandbox)[0], Status::Ship);
    }

    // The text stays in the input line.
    let sandbox = project(&["api"], "ask");
    write(&sandbox.path(&format!("{API}/.fake-stuck")), "");
    board(&sandbox, &["add", "api", "Login", "-s", "ship"]);
    let server = send_session(&sandbox);
    let output = architect(&sandbox, &server, &["send", "api", "/shiploop"]);
    assert_eq!(code(&output).0, 3, "{}", code(&output).1);
    assert_eq!(statuses(&sandbox), [Status::Ship]);
}

#[test]
fn sc441_a_ship_dispatch_with_no_ship_task() {
    let sandbox = project(&["api", "web"], "auto");
    board(&sandbox, &["add", "api", "Login", "-s", "review"]);
    board(&sandbox, &["add", "web", "Cart", "-s", "ship"]);
    let server = send_session(&sandbox);

    refused(
        &sandbox,
        &server,
        "architect",
        "/shiploop",
        "no task of `api` has the status `ship`",
    );
    assert_eq!(statuses(&sandbox), [Status::Review, Status::Ship]);
}

#[test]
fn sc442_only_the_architect_sends_a_ship_dispatch() {
    let sandbox = project(&["api", "web"], "auto");
    board(&sandbox, &["add", "api", "Login", "-s", "ship"]);
    let server = send_session(&sandbox);

    refused(
        &sandbox,
        &server,
        "web",
        "/shiploop",
        "only the Architect sends a ship dispatch",
    );

    let output = architect(&sandbox, &server, &["send", "architect", "/shiploop"]);
    let (exit, error) = code(&output);
    assert_eq!(exit, 7, "{error}");
    assert!(error.contains("`architect` is not a service"), "{error}");
    assert_eq!(to_architect(&sandbox), "");
    assert_eq!(statuses(&sandbox), [Status::Ship]);
}

#[test]
fn sc443_a_git_skill_of_the_person_from_an_agent() {
    let sandbox = project(&["api"], "");
    board(&sandbox, &["add", "api", "Login", "-s", "ship"]);
    let server = send_session(&sandbox);

    for ship in ["", "person", "ask", "auto"] {
        set_ship(&sandbox, ship);
        for skill in ["gitpush", "gitbranchpush", "gitpr", "gitbranchpr"] {
            let cause = format!("only a person starts `{skill}`");
            refused(&sandbox, &server, "architect", &format!("/{skill}"), &cause);
        }
    }
    refused(
        &sandbox,
        &server,
        "architect",
        "/gitpush now",
        "only a person starts `gitpush`",
    );
    // The name in a text is not a skill call.
    success(&architect(
        &sandbox,
        &server,
        &["send", "api", "Do not run /gitpush"],
    ));
}

/// The project `shop` with `ship = "auto"`, and the services `api` and `worker` in the folder `backend`,
/// which is not a repository yet.
fn shared_project() -> Sandbox {
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &["api"]);
    write(&sandbox.path(&format!("{STATE}/initialized")), "");
    let text = read(&sandbox.path(CONFIG)).replace("path = \"api\"", "path = \"backend/api\"");
    let worker = "\n[[services]]\nname = \"worker\"\npath = \"backend/worker\"\nexec = \"host\"\n";
    write(&sandbox.path(CONFIG), &format!("{text}{worker}"));
    set_ship(&sandbox, "auto");
    for folder in ["api", "worker"] {
        write(
            &sandbox.path(&format!("work/shop/backend/{folder}/app.py")),
            "a\n",
        );
    }
    sandbox
}

#[test]
fn sc444_a_service_that_shares_its_repository() {
    let sandbox = shared_project();
    board(&sandbox, &["add", "api", "Login", "-s", "ship"]);
    let server = send_session(&sandbox);
    let send = || {
        let output = architect(&sandbox, &server, &["send", "api", "/shiploop"]);
        assert_eq!(code(&output).0, 7, "{}", code(&output).1);
        assert_eq!(input(&sandbox, "work/shop/backend/api"), "");
        code(&output).1
    };

    let error = send();
    assert!(
        error.contains("the folder of `api` is not in a git repository"),
        "{error}"
    );

    repository(&sandbox, "work/shop/backend", "backend");
    let error = send();
    assert!(
        error.contains("`api` and `worker` are in 1 repository"),
        "{error}"
    );
    assert_eq!(statuses(&sandbox), [Status::Ship]);
}

/// Run loopness as the Architect of the work `fix`.
fn in_work(sandbox: &Sandbox, server: &TmuxServer, args: &[&str]) -> Output {
    process::output(
        sandbox
            .command(env!("CARGO_BIN_EXE_loopness"))
            .current_dir(sandbox.path("work/shop"))
            .env("LOOPNESS_TMUX_SOCKET", &server.name)
            .env("LOOPNESS_TMUX_CONFIG", "/dev/null")
            .env("LOOPNESS_AGENT", "architect")
            .env("LOOPNESS_WORK", "fix")
            .args(args)
            .stdin(Stdio::null()),
    )
    .expect("run loopness")
}

#[test]
fn sc445_a_ship_dispatch_in_a_work() {
    let sandbox = project(&["api"], "auto");
    let server = start(&sandbox, &[]);
    success(&sandbox.session(&server, "work/shop", &["work", "open", "fix", "api"]));
    success(&sandbox.session(&server, "work/shop", &["--work", "fix", "--no-attach"]));
    success(&in_work(&sandbox, &server, &["pane", "open", "api"]));
    success(&in_work(
        &sandbox,
        &server,
        &["board", "add", "api", "Login", "-s", "ship"],
    ));

    let output = in_work(&sandbox, &server, &["send", "api", "/shiploop"]);

    let (exit, error) = code(&output);
    assert_eq!(exit, 7, "{error}");
    assert!(
        error.contains("the ship loop does not run in a work"),
        "{error}"
    );
    assert_eq!(
        input(&sandbox, "work/shop/.loopness/works/fix/tree/api"),
        ""
    );
}

#[test]
fn sc459_broadcast_sends_no_ship_dispatch_and_no_git_skill() {
    let sandbox = project(&["api", "web"], "auto");
    board(&sandbox, &["add", "api", "Login", "-s", "ship"]);
    let server = send_session(&sandbox);
    success(&architect(&sandbox, &server, &["pane", "open", "web"]));
    let web = pane(&server, "@loopness-agent", "web");
    wait_for(&server.tmux, &web, "agent=web");

    for (text, cause) in [
        ("/gitpush", "only a person starts `gitpush`"),
        ("/gitbranchpush", "only a person starts `gitbranchpush`"),
        ("/gitpr now", "only a person starts `gitpr`"),
        ("/gitbranchpr", "only a person starts `gitbranchpr`"),
        (
            "/shiploop tasks/x/",
            "a ship dispatch goes to 1 service, with `loopness send`",
        ),
    ] {
        let output = architect(&sandbox, &server, &["broadcast", text]);

        let (exit, error) = code(&output);
        assert_eq!(exit, 7, "{text}: {error}");
        assert!(error.contains(cause), "{error}");
        for folder in [API, "work/shop/web"] {
            assert_eq!(input(&sandbox, folder), "", "{text}: {folder}");
        }
        assert_eq!(to_architect(&sandbox), "", "{text}");
        let line = log(&sandbox).lines().last().unwrap().to_string();
        let wanted = format!("\tarchitect → all: {text} (NOT sent: {cause})");
        assert!(line.ends_with(&wanted), "{line}");
        assert_eq!(statuses(&sandbox), [Status::Ship]);
    }

    // The name in a text is not a skill call.
    let text = "Do not run /gitpush";
    success(&architect(&sandbox, &server, &["broadcast", text]));
    for folder in [API, "work/shop/web"] {
        assert!(input(&sandbox, folder).contains(text), "{folder}");
    }
}

#[test]
fn sc462_the_skill_call_of_each_cli() {
    let sandbox = project(&["api"], "person");
    let catalog = sandbox.path("home/.config/loopness/clis.toml");
    let text = read(&catalog);
    // The fake CLI has the form of Codex.
    write(&catalog, &format!("{text}skill_call = \"$<skill>\"\n"));
    board(&sandbox, &["add", "api", "Login", "-s", "ship"]);
    let server = send_session(&sandbox);
    let refused = |text: &str, cause: &str| refused(&sandbox, &server, "architect", text, cause);

    refused(
        "$shiploop",
        "`ship` is `person` in loopness.toml: the person commits",
    );
    set_ship(&sandbox, "auto");
    for skill in ["gitpush", "gitbranchpush", "gitpr", "gitbranchpr"] {
        let cause = format!("only a person starts `{skill}`");
        refused(&format!("${skill}"), &cause);
        let output = architect(&sandbox, &server, &["broadcast", &format!("${skill} now")]);
        assert_eq!(code(&output).0, 7, "{}", code(&output).1);
        assert!(code(&output).1.contains(&cause), "{}", code(&output).1);
    }
    let output = architect(&sandbox, &server, &["broadcast", "$shiploop"]);
    assert_eq!(code(&output).0, 7, "{}", code(&output).1);
    assert_eq!(input(&sandbox, API), "");
    board(&sandbox, &["set", "B1", "review"]);
    refused(
        "$shiploop tasks/x/",
        "no task of `api` has the status `ship`",
    );
    board(&sandbox, &["set", "B1", "ship"]);

    // The form of a CLI of the local catalog.
    write(&catalog, &format!("{text}skill_call = \":<skill>\"\n"));
    refused(":gitpush", "only a person starts `gitpush`");
    refused("$gitpush", "only a person starts `gitpush`");
    write(&catalog, &format!("{text}skill_call = \"$<skill>\"\n"));

    let output = architect(&sandbox, &server, &["send", "api", "$shiploop tasks/x/"]);

    assert_eq!(code(&output).0, 0, "{}", code(&output).1);
    let typed = "\x1b[200~$shiploop tasks/x/\x1b[201~\r";
    assert_eq!(input(&sandbox, API), typed);
    assert_eq!(statuses(&sandbox), [Status::Pr]);
    // With no mark of a skill call, the name is a text.
    success(&architect(&sandbox, &server, &["send", "api", "gitpush"]));
}

#[test]
fn sc460_the_status_pr_by_hand() {
    let sandbox = project(&["api"], "auto");
    board(&sandbox, &["add", "api", "Login", "-s", "review"]);
    let run = |sandbox: &Sandbox, agent: &str, args: &[&str]| {
        let mut all = vec!["board"];
        all.extend(args);
        sandbox.loopness_as("work/shop", agent, &all)
    };
    let fails = |output: &Output, cause: &str| {
        let (exit, error) = code(output);
        assert_eq!(exit, 2, "{error}");
        assert!(error.contains(cause), "no `{cause}`: {error}");
    };
    let set = ["set", "B1", "pr"];
    let from_ship = "only a task with the status `ship` can get `pr`";

    fails(&run(&sandbox, "architect", &set), from_ship);
    assert_eq!(statuses(&sandbox), [Status::Review]);
    let add = ["add", "api", "x", "-s", "pr"];
    fails(&run(&sandbox, "architect", &add), from_ship);
    assert_eq!(statuses(&sandbox), [Status::Review]);

    board(&sandbox, &["set", "B1", "ship"]);
    fails(&run(&sandbox, "api", &set), "only the Architect");
    set_ship(&sandbox, "person");
    fails(&run(&sandbox, "architect", &set), "`ship` is `person`");
    assert_eq!(statuses(&sandbox), [Status::Ship]);
    set_ship(&sandbox, "ask");
    assert_eq!(success(&run(&sandbox, "architect", &set)), "B1 pr\n");
    assert_eq!(statuses(&sandbox), [Status::Pr]);
    assert!(log(&sandbox).contains("\tboard: B1 api ship → pr\n"));
    fails(&run(&sandbox, "architect", &set), from_ship);

    // In a work.
    let server = TmuxServer::new();
    success(&sandbox.session(&server, "work/shop", &["work", "open", "fix", "api"]));
    let add = ["board", "add", "api", "Login", "-s", "ship"];
    success(&in_work(&sandbox, &server, &add));
    fails(
        &in_work(&sandbox, &server, &["board", "set", "B1", "pr"]),
        "the ship loop does not run in a work",
    );

    // A service that shares its repository.
    let sandbox = shared_project();
    repository(&sandbox, "work/shop/backend", "backend");
    board(&sandbox, &["add", "api", "Login", "-s", "ship"]);
    fails(
        &run(&sandbox, "architect", &set),
        "`api` and `worker` are in 1 repository",
    );
    assert_eq!(statuses(&sandbox), [Status::Ship]);
}

/// A `gh` with 1 pull request of the branch in `gh/branch`: `gh/list.json` and `gh/checks.json`.
/// `gh pr merge` runs `gh/merge.sh` in the folder of the service, and `gh pr view` runs `gh/view.sh`.
/// The board reads `api` first, and
/// `web` gets the list that `api` got: so a write of a test does not go between the 2 reads of 1
/// round. The board and `pr merge` can call it at the same time, so it writes that list in 1 step.
fn fake_gh(sandbox: &Sandbox) {
    let folder = sandbox.path("gh").display().to_string();
    gh_file(sandbox, "branch", "feat/x");
    gh_file(sandbox, "list.json", "[]");
    gh_file(sandbox, "checks.json", "[]");
    gh_file(sandbox, "view.sh", "");
    sandbox.recorder(
        "gh",
        &format!(
            "case \"$1 $2\" in\n\
             'pr list') case \"$PWD\" in */web) ;; *) /bin/cp '{folder}/list.json' \"{folder}/round.$$\" && /bin/mv \"{folder}/round.$$\" '{folder}/round.json' ;; esac\n\
             if [ \"$4\" = \"$(/bin/cat '{folder}/branch')\" ]; then /bin/cat '{folder}/round.json'; else printf '[]'; fi ;;\n\
             'pr checks') /bin/cat '{folder}/checks.json' ;;\n\
             'pr merge') . '{folder}/merge.sh' ;;\n\
             'pr view') . '{folder}/view.sh' ;;\n\
             *) exit 1 ;;\nesac"
        ),
    );
}

/// Write a file of the fake `gh` in 1 step: the board reads it at the same time.
fn gh_file(sandbox: &Sandbox, name: &str, text: &str) {
    let new = sandbox.path(&format!("gh/{name}.new"));
    write(&new, text);
    std::fs::rename(&new, sandbox.path(&format!("gh/{name}"))).expect("replace the file");
}

/// The values of the pull request 12 of the fake `gh`.
#[derive(Clone)]
struct Pull {
    state: &'static str,
    base: &'static str,
    head: String,
    mergeable: &'static str,
    /// The merge commit, or an empty text.
    merge: String,
    /// The branch is in a fork.
    fork: bool,
    /// The name and the bucket of each check.
    checks: Vec<(&'static str, &'static str)>,
}

impl Pull {
    fn new(head: &str, checks: &[(&'static str, &'static str)]) -> Pull {
        Pull {
            state: "OPEN",
            base: "main",
            head: head.to_string(),
            mergeable: "MERGEABLE",
            merge: String::new(),
            fork: false,
            checks: checks.to_vec(),
        }
    }

    /// The JSON of the pull request, in the form of gh 2.100.0.
    fn json(&self) -> String {
        let merge = match self.merge.as_str() {
            "" => "null".to_string(),
            commit => format!("{{\"oid\":\"{commit}\"}}"),
        };
        format!(
            "{{\"baseRefName\":\"{}\",\"headRefOid\":\"{}\",\"isCrossRepository\":{},\"mergeCommit\":{merge},\
             \"mergeable\":\"{}\",\"number\":12,\"state\":\"{}\",\"statusCheckRollup\":[{}],\
             \"url\":\"https://github.com/octo/api/pull/12\"}}",
            self.base,
            self.head,
            self.fork,
            self.mergeable,
            self.state,
            vec!["{\"__typename\":\"CheckRun\"}"; self.checks.len()].join(",")
        )
    }

    /// Make it the pull request of the fake `gh`: the checks first, so no read has the checks of the
    /// pull request before with the new head commit.
    fn show(&self, sandbox: &Sandbox) {
        let checks: Vec<String> = self
            .checks
            .iter()
            .map(|(name, bucket)| format!("{{\"bucket\":\"{bucket}\",\"name\":\"{name}\"}}"))
            .collect();
        gh_file(sandbox, "checks.json", &format!("[{}]", checks.join(",")));
        gh_file(sandbox, "list.json", &format!("[{}]", self.json()));
    }
}

/// The number of `gh pr COMMAND` calls.
fn calls(sandbox: &Sandbox, command: &str) -> usize {
    let start = format!("pr {command} ");
    let calls = sandbox.calls("gh");
    calls.iter().filter(|call| call.starts_with(&start)).count()
}

/// Wait until the board read the pull requests 2 times more: the second read started after now.
fn next_reads(sandbox: &Sandbox) {
    let before = calls(sandbox, "list");
    until("read of the pull request", || {
        calls(sandbox, "list") >= before + 3
    });
}

/// The folder of `api` on the branch `feat/x` with 1 commit on origin. The result is the commit.
fn feature(sandbox: &Sandbox) -> String {
    sandbox.git(API, &["switch", "--quiet", "-c", "feat/x"]);
    commit(sandbox, API, "login.txt");
    sandbox.git(API, &["push", "--quiet", "-u", "origin", "feat/x"]);
    git(sandbox, API, &["rev-parse", "HEAD"])
}

/// The session with a board pane that reads the pull requests each second, the task B1 with the
/// status `pr`, and the branch `feat/x`. A pull request with no check waits `wait` seconds.
fn watched(wait: &str) -> (Sandbox, TmuxServer, String) {
    let sandbox = project(&["api"], "ask");
    fake_gh(&sandbox);
    let head = feature(&sandbox);
    add_pr(&sandbox, "api", "Login");
    let server = start(
        &sandbox,
        &[
            ("LOOPNESS_PR_PERIOD", "1"),
            ("LOOPNESS_PR_CHECKS_WAIT", wait),
        ],
    );
    (sandbox, server, head)
}

/// Wait until the Architect gets `line` as 1 message, and check that it gets it 1 time.
fn told(sandbox: &Sandbox, line: &str) {
    let message = format!("\x1b[200~{line}\x1b[201~\r");
    until(line, || to_architect(sandbox).contains(&message));
    next_reads(sandbox);
    assert_eq!(to_architect(sandbox).matches(line).count(), 1);
    let logged = format!("\tpull request seen: {line}\n");
    assert_eq!(log(sandbox).matches(&logged).count(), 1);
}

#[test]
fn sc446_the_commit_of_a_pr_task() {
    let sandbox = project(&["api"], "ask");
    board(&sandbox, &["add", "api", "Login", "-s", "ship"]);
    board(&sandbox, &["set", "B1", "pr"]);

    feature(&sandbox);

    assert_eq!(
        board(&sandbox, &["check"]),
        "No SHIP task has a new commit.\n"
    );
    assert_eq!(statuses(&sandbox), [Status::Pr]);
    assert!(!log(&sandbox).contains("commit seen"), "{}", log(&sandbox));
}

#[test]
fn sc447_the_checks_of_a_pull_request_pass() {
    let (sandbox, server, head) = watched("120");
    // No pull request, then checks that run.
    next_reads(&sandbox);
    let running = [("tests", "pending"), ("lint", "pass"), ("docs", "pending")];
    Pull::new(&head, &running).show(&sandbox);
    next_reads(&sandbox);
    // A check that failed is not the end while an other check runs.
    let running = [("tests", "pending"), ("lint", "fail"), ("docs", "pending")];
    Pull::new(&head, &running).show(&sandbox);
    next_reads(&sandbox);
    assert_eq!(to_architect(&sandbox), "");

    let ended = [("tests", "pass"), ("lint", "pass"), ("docs", "skipping")];
    Pull::new(&head, &ended).show(&sandbox);

    let line = "CHECKS PASSED api: pull request 12, 3 checks. Board item B1.";
    told(&sandbox, line);
    assert_eq!(statuses(&sandbox), [Status::Pr]);
    // A new start of the board pane.
    success(&architect(&sandbox, &server, &["board", "pane", "close"]));
    success(&architect(&sandbox, &server, &["board", "pane", "open"]));
    told(&sandbox, line);
}

#[test]
fn sc448_a_check_of_a_pull_request_fails() {
    let (sandbox, _server, head) = watched("120");
    Pull::new(&head, &[("tests", "fail"), ("lint", "pass")]).show(&sandbox);
    told(
        &sandbox,
        "CHECKS FAILED api: pull request 12: tests. Board item B1.",
    );

    // The service pushes a fix. The checks run, then they pass.
    let running = [("tests", "pending"), ("lint", "pending")];
    Pull::new(&head, &running).show(&sandbox);
    next_reads(&sandbox);
    let new = "b".repeat(40);
    Pull::new(&new, &running).show(&sandbox);
    next_reads(&sandbox);
    Pull::new(&new, &[("tests", "pass"), ("lint", "pass")]).show(&sandbox);
    told(
        &sandbox,
        "CHECKS PASSED api: pull request 12, 2 checks. Board item B1.",
    );

    // The same head commit can have an other event: a person runs a check again, and it ends with
    // no success.
    Pull::new(&new, &[("tests", "cancel"), ("lint", "fail")]).show(&sandbox);
    told(
        &sandbox,
        "CHECKS FAILED api: pull request 12: tests, lint. Board item B1.",
    );
}

#[test]
fn sc449_a_pull_request_with_no_check() {
    let (sandbox, _server, head) = watched("6");
    let start = Instant::now();
    Pull::new(&head, &[]).show(&sandbox);
    until("the first read", || saved(&sandbox).items[0].pull.is_some());
    let line = "CHECKS NONE api: pull request 12 has no check. Board item B1.";
    until(line, || to_architect(&sandbox).contains(line));
    assert!(start.elapsed() >= Duration::from_secs(6), "too early");
    told(&sandbox, line);

    // A check comes in that time.
    let new = "c".repeat(40);
    Pull::new(&new, &[]).show(&sandbox);
    next_reads(&sandbox);
    Pull::new(&new, &[("tests", "pass")]).show(&sandbox);
    told(
        &sandbox,
        "CHECKS PASSED api: pull request 12, 1 checks. Board item B1.",
    );
    assert_eq!(to_architect(&sandbox).matches("CHECKS NONE").count(), 1);

    // The time has whole seconds: 120 full seconds pass in each case.
    let rest = |now: &str| loopness::board::pull::rest("2026-12-20T10:00:00Z", now, 120);
    assert_eq!(rest("2026-12-20T10:00:00Z"), 121);
    assert_eq!(rest("2026-12-20T10:02:00Z"), 1);
    assert_eq!(rest("2026-12-20T10:02:01Z"), 0);
    assert_eq!(rest("2026-12-20T10:05:00Z"), 0);
}

#[test]
fn sc450_a_pull_request_that_a_person_merged() {
    let (sandbox, _server, head) = watched("120");
    let mut pull = Pull::new(&head, &[("tests", "fail")]);
    pull.state = "MERGED";
    pull.merge = "d".repeat(40);
    pull.show(&sandbox);

    told(
        &sandbox,
        "MERGED api: pull request 12, not by the loop. Board item B1.",
    );
    assert_eq!(statuses(&sandbox), [Status::Pr]);
    assert!(!to_architect(&sandbox).contains("CHECKS"));
}

#[test]
fn sc451_gh_gives_an_error() {
    let (sandbox, server, head) = watched("120");
    sandbox.recorder(
        "gh",
        "printf 'error connecting to api.github.com\\n' >&2; exit 1",
    );
    next_reads(&sandbox);

    let text = log(&sandbox);
    let line =
        "\tpull request check: item B1: gh pr list failed: error connecting to api.github.com\n";
    assert_eq!(text.matches(line).count(), 1, "{text}");
    assert_eq!(to_architect(&sandbox), "");
    let pane = pane(&server, "@loopness-board", "1");
    let dead = server.raw(&["display-message", "-p", "-t", &pane.0, "#{pane_dead}"]);
    assert_eq!(dead, "0");
    // The watch continues when gh works again.
    fake_gh(&sandbox);
    Pull::new(&head, &[("tests", "pass")]).show(&sandbox);
    told(
        &sandbox,
        "CHECKS PASSED api: pull request 12, 1 checks. Board item B1.",
    );
}

#[test]
fn sc457_the_edges_of_the_watch() {
    let sandbox = project(&["api", "web"], "ask");
    fake_gh(&sandbox);
    let head = feature(&sandbox);
    sandbox.git("work/shop/web", &["switch", "--quiet", "-c", "feat/x"]);
    for (service, title) in [("api", "Login"), ("api", "Logout"), ("web", "Cart")] {
        add_pr(&sandbox, service, title);
    }
    // A closed pull request, then a pull request of a fork.
    let mut pull = Pull::new(&head, &[("tests", "pass")]);
    pull.state = "CLOSED";
    pull.show(&sandbox);
    let _server = start(&sandbox, &[("LOOPNESS_PR_PERIOD", "1")]);
    next_reads(&sandbox);
    pull.state = "OPEN";
    pull.fork = true;
    pull.show(&sandbox);
    next_reads(&sandbox);
    assert_eq!(to_architect(&sandbox), "");

    // The open pull request counts, also when a newer one is closed.
    let mut closed = pull.clone();
    closed.fork = false;
    closed.state = "CLOSED";
    closed.head = "e".repeat(40);
    pull.fork = false;
    let list = format!("[{},{}]", closed.json(), pull.json());
    gh_file(&sandbox, "list.json", &list);
    let lines = [
        "CHECKS PASSED api: pull request 12, 1 checks. Board items B1, B2.",
        "CHECKS PASSED web: pull request 12, 1 checks. Board item B3.",
    ];
    let message = format!("\x1b[200~{}\x1b[201~\r", lines.join("\r"));
    until("the 2 lines", || to_architect(&sandbox) == message);
    next_reads(&sandbox);
    assert_eq!(to_architect(&sandbox), message);
    for line in lines {
        assert!(log(&sandbox).contains(&format!("\tpull request seen: {line}\n")));
    }

    // In the same round, `api` has a pull request and `web` has none. First, a read of `web` that
    // runs now ends.
    sandbox.git("work/shop/web", &["switch", "--quiet", "main"]);
    next_reads(&sandbox);
    gh_file(
        &sandbox,
        "checks.json",
        "[{\"bucket\":\"fail\",\"name\":\"tests\"}]",
    );
    told(
        &sandbox,
        "CHECKS FAILED api: pull request 12: tests. Board items B1, B2.",
    );
    assert!(!to_architect(&sandbox).contains("CHECKS FAILED web"));

    // A branch of the git flow has no pull request: gh gets no call.
    sandbox.git(API, &["switch", "--quiet", "main"]);
    let project = || {
        let root = sandbox.path("work/shop");
        let config = loopness::config::load(&root).expect("a valid config");
        loopness::session::Project::new(root, config, None)
    };
    gh_file(&sandbox, "branch", "main");
    let before = calls(&sandbox, "list");
    let (branch, pull) = loopness::board::pull::read(&project(), "api").unwrap();
    assert_eq!((branch.as_str(), pull), ("main", None));
    sandbox.git(API, &["switch", "--quiet", "--detach"]);
    let (branch, pull) = loopness::board::pull::read(&project(), "api").unwrap();
    assert_eq!((branch.as_str(), pull), ("", None));
    sleep(Duration::from_millis(2500));
    assert!(calls(&sandbox, "list") <= before + 1, "a read that ran");
}

/// Push the commits of `feat/x`. The result is its head commit.
fn push(sandbox: &Sandbox) -> String {
    sandbox.git(API, &["push", "--quiet", "origin", "feat/x"]);
    git(sandbox, API, &["rev-parse", "HEAD"])
}

#[test]
fn sc457_a_pull_request_of_older_work() {
    // The folder is on the branch of a pull request from before, and the new work is not committed.
    let sandbox = project(&["api"], "ask");
    fake_gh(&sandbox);
    let old = feature(&sandbox);
    write(&sandbox.path(&format!("{API}/new-work.txt")), "new\n");
    board(&sandbox, &["add", "api", "Login", "-s", "ship"]);
    board(&sandbox, &["set", "B1", "pr"]);
    let mut pull = Pull::new(&old, &[("tests", "pass")]);
    pull.show(&sandbox);
    let server = start(&sandbox, &[("LOOPNESS_PR_PERIOD", "1")]);
    next_reads(&sandbox);
    pull.state = "MERGED";
    pull.show(&sandbox);
    next_reads(&sandbox);
    assert_eq!(to_architect(&sandbox), "");
    assert_eq!(saved(&sandbox).items[0].pull, None);

    // A person merges the pull request of the task before the board saw it.
    commit(&sandbox, API, "more.txt");
    pull.head = push(&sandbox);
    pull.show(&sandbox);
    told(
        &sandbox,
        "MERGED api: pull request 12, not by the loop. Board item B1.",
    );
    drop(server);

    // The folder has a commit that the pull request does not have, and it was clean at `ship`.
    let sandbox = project(&["api"], "ask");
    fake_gh(&sandbox);
    let old = feature(&sandbox);
    commit(&sandbox, API, "more.txt");
    board(&sandbox, &["add", "api", "Login", "-s", "ship"]);
    board(&sandbox, &["set", "B1", "pr"]);
    Pull::new(&old, &[("tests", "pass")]).show(&sandbox);
    let _server = start(&sandbox, &[("LOOPNESS_PR_PERIOD", "1")]);
    next_reads(&sandbox);
    assert_eq!(to_architect(&sandbox), "");

    // After the push, the pull request has the commit.
    let head = push(&sandbox);
    Pull::new(&head, &[("tests", "pass")]).show(&sandbox);
    told(
        &sandbox,
        "CHECKS PASSED api: pull request 12, 1 checks. Board item B1.",
    );

    // A second task with work that is not committed: the line names only the first task.
    write(&sandbox.path(&format!("{API}/new-work.txt")), "new\n");
    board(&sandbox, &["add", "api", "Logout", "-s", "ship"]);
    board(&sandbox, &["set", "B2", "pr"]);
    Pull::new(&head, &[("tests", "fail")]).show(&sandbox);
    told(
        &sandbox,
        "CHECKS FAILED api: pull request 12: tests. Board item B1.",
    );
    assert_eq!(saved(&sandbox).items[1].pull, None);
}

#[test]
fn sc457_the_problems_of_the_watch() {
    let sandbox = project(&["api"], "ask");
    feature(&sandbox);
    add_pr(&sandbox, "api", "Login");
    let state = sandbox.path(STATE);
    let mut saved = saved(&sandbox);
    let mut gone = saved.items[0].clone();
    gone.id = "B90".to_string();
    gone.service = "gone".to_string();
    let mut web = saved.items[0].clone();
    web.id = "B2".to_string();
    web.service = "web".to_string();
    saved.items.extend([gone, web]);
    loopness::board::save(&state, &saved).unwrap();
    let text = read(&sandbox.path(CONFIG));
    let web = "\n[[services]]\nname = \"web\"\npath = \"web\"\nexec = \"host\"\n";
    write(&sandbox.path(CONFIG), &format!("{text}{web}"));

    // No gh in the sandbox.
    let _server = start(&sandbox, &[("LOOPNESS_PR_PERIOD", "1")]);

    let lines = [
        "item B1: gh is not on the PATH",
        "item B90: the project has no service gone",
        "item B2: git failed in ",
    ];
    until("the 3 lines", || {
        lines.iter().all(|line| log(&sandbox).contains(line))
    });
    sleep(Duration::from_millis(2500));
    for line in lines {
        assert_eq!(log(&sandbox).matches(line).count(), 1, "{line}");
    }
    assert_eq!(to_architect(&sandbox), "");
}

/// Each run of the tests runs the line of `round` that writes a note. rustc calculates the count of
/// that line from other counts. A board that tmux stops during a read of a pull request makes the
/// count 1 lower, and a full run starts about 415 boards. So this test writes more notes than that
/// (`docs/quality.md`).
#[test]
fn sc457_a_note_for_each_task() {
    const TASKS: usize = 500;
    let sandbox = project(&["api"], "ask");
    feature(&sandbox);
    add_pr(&sandbox, "api", "Login");
    let mut saved = saved(&sandbox);
    let first = saved.items[0].clone();
    saved.items = (1..=TASKS)
        .map(|number| {
            let mut item = first.clone();
            item.id = format!("B{number}");
            item
        })
        .collect();
    loopness::board::save(&sandbox.path(STATE), &saved).unwrap();
    sandbox.recorder("gh", "printf 'no network\\n' >&2; exit 1");

    let _server = start(&sandbox, &[("LOOPNESS_PR_PERIOD", "1")]);

    let notes = || log(&sandbox).matches("\tpull request check: ").count();
    until("a note for each task", || notes() >= TASKS);
    next_reads(&sandbox);
    assert_eq!(notes(), TASKS);
    let text = log(&sandbox);
    for number in 1..=TASKS {
        let line = format!("\tpull request check: item B{number}: gh pr list failed: no network\n");
        assert_eq!(text.matches(&line).count(), 1, "B{number}");
    }
    assert_eq!(to_architect(&sandbox), "");
}

#[test]
fn sc457_a_change_during_the_read() {
    let sandbox = project(&["api", "web"], "ask");
    fake_gh(&sandbox);
    let head = feature(&sandbox);
    sandbox.git("work/shop/web", &["switch", "--quiet", "-c", "feat/x"]);
    add_pr(&sandbox, "api", "Login");
    add_pr(&sandbox, "web", "Cart");
    let pull = Pull::new(&head, &[("tests", "pass")]);
    pull.show(&sandbox);
    // The Architect changes B1 while the board reads the pull request of `api`.
    let list = format!("[{}]", pull.json());
    sandbox.recorder(
        "gh",
        &format!(
            "case \"$1 $2 $PWD\" in\n\
             'pr list '*/api) /usr/bin/sed '1,/\"pr\"/s/\"pr\"/\"build\"/' '{board}' > '{board}.new' && /bin/mv '{board}.new' '{board}' ;;\n\
             esac\n\
             case \"$2\" in list) printf '%s' '{list}' ;; *) printf '[{{\"name\":\"tests\",\"bucket\":\"pass\"}}]' ;; esac",
            board = sandbox.path(&format!("{STATE}/board.json")).display()
        ),
    );
    let program = sandbox.path("copy/loopness");
    common::copy_program(&program);
    let _server = start_program(&sandbox, &program, &[("LOOPNESS_PR_PERIOD", "1")]);

    told(
        &sandbox,
        "CHECKS PASSED web: pull request 12, 1 checks. Board item B2.",
    );
    assert_eq!(statuses(&sandbox), [Status::Build, Status::Pr]);
    assert!(!to_architect(&sandbox).contains("api"));

    // The program of loopness is gone: the board sends the message itself, with no other program.
    std::fs::remove_file(&program).unwrap();
    let mut merged = pull.clone();
    merged.state = "MERGED";
    merged.checks.clear();
    let merged = format!("printf '%s' '[{}]'", merged.json().replace(&head, "e"));
    sandbox.recorder("gh", &merged);
    told(
        &sandbox,
        "MERGED web: pull request 12, not by the loop. Board item B2.",
    );
}

#[test]
fn sc463_the_watch_in_the_integration_flow() {
    let sandbox = project(&["api", "web"], "ask");
    fake_gh(&sandbox);
    integration(&sandbox);
    // `web` has no pull request. Its reads show that the board makes its rounds.
    sandbox.git("work/shop/web", &["switch", "--quiet", "-c", "feat/x"]);
    add_pr(&sandbox, "api", "Login");
    add_pr(&sandbox, "web", "Cart");
    // The same commit is the head of the 2 branches, and its checks passed: a read gives a message.
    let head = git(&sandbox, API, &["rev-parse", "HEAD"]);
    Pull::new(&head, &[("tests", "pass")]).show(&sandbox);
    gh_file(&sandbox, "branch", "develop");
    let _server = start(&sandbox, &[("LOOPNESS_PR_PERIOD", "1")]);

    for branch in ["develop", "main"] {
        sandbox.git(API, &["switch", "--quiet", branch]);
        gh_file(&sandbox, "branch", branch);
        next_reads(&sandbox);
        let read = format!("pr list --head {branch} ");
        let calls = sandbox.calls("gh");
        assert!(
            !calls.iter().any(|call| call.starts_with(&read)),
            "a read of `{branch}`: {calls:?}"
        );
        assert_eq!(to_architect(&sandbox), "");
    }
}

#[test]
fn sc464_the_default_time_between_2_reads() {
    // The test runs itself in a child process with the variable or with no variable: the other tests
    // use the environment of this process at the same time.
    const SECONDS: &str = "LOOPNESS_TEST_PERIOD_SECONDS";
    if let Ok(seconds) = std::env::var(SECONDS) {
        let period = loopness::board::pull::period();
        assert_eq!(period, Duration::from_secs(seconds.parse().unwrap()));
        return;
    }
    for (value, seconds) in [(None, "30"), (Some("1"), "1")] {
        let mut child = Command::new(std::env::current_exe().expect("the test program"));
        child
            .args(["--exact", "sc464_the_default_time_between_2_reads"])
            .env(SECONDS, seconds)
            .env_remove("LOOPNESS_PR_PERIOD");
        if let Some(value) = value {
            child.env("LOOPNESS_PR_PERIOD", value);
        }
        let output = process::output(&mut child).expect("run the test program");
        let text = success(&output);
        assert!(text.contains("1 passed"), "{text}");
    }
}

/// The project with the branch `feat/x` of `api`, its open pull request 12 with a passed check, and
/// B1 with the status `pr`. `gh pr merge` does what gh 2.100.0 does in a repository.
fn mergeable(flow: &str) -> (Sandbox, Pull) {
    let sandbox = project(&["api"], "ask");
    fake_gh(&sandbox);
    if flow == "integration" {
        integration(&sandbox);
    }
    let head = feature(&sandbox);
    add_pr(&sandbox, "api", "Login");
    let mut pull = Pull::new(&head, &[("tests", "pass"), ("docs", "skipping")]);
    pull.base = if flow == "integration" {
        "develop"
    } else {
        "main"
    };
    pull.show(&sandbox);
    merge_script(&sandbox, &pull, "");
    (sandbox, pull)
}

/// The steps of `gh pr merge`, then the shell text `end`.
fn merge_script(sandbox: &Sandbox, pull: &Pull, end: &str) {
    let mut merged = pull.clone();
    merged.state = "MERGED";
    merged.merge = "@".to_string();
    merged.mergeable = "UNKNOWN";
    gh_file(sandbox, "merged.json", &format!("[{}]", merged.json()));
    let folder = sandbox.path("gh").display().to_string();
    let base = pull.base;
    gh_file(
        sandbox,
        "merge.sh",
        &format!(
            "set -e\ngit switch --quiet {base}\ngit merge --quiet --no-ff -m 'Merge pull request 12' feat/x\n\
             git push --quiet origin {base}\ngit push --quiet origin --delete feat/x\ngit branch --quiet -D feat/x\n\
             /usr/bin/sed \"s/@/$(git rev-parse HEAD)/\" '{folder}/merged.json' > '{folder}/list.json'\n{end}"
        ),
    );
}

/// `loopness pr merge api` as `agent`, with the seconds `wait` for a pull request with no check.
fn merge_as(sandbox: &Sandbox, agent: &str, wait: &str) -> Output {
    process::output(
        sandbox
            .command(env!("CARGO_BIN_EXE_loopness"))
            .current_dir(sandbox.path("work/shop"))
            .env("LOOPNESS_AGENT", agent)
            .env("LOOPNESS_PR_CHECKS_WAIT", wait)
            .args(["pr", "merge", "api"])
            .stdin(Stdio::null()),
    )
    .expect("run loopness")
}

fn merge(sandbox: &Sandbox) -> Output {
    merge_as(sandbox, "architect", "120")
}

/// Check the end of a merge into `base`: the folder, the branches, the task, the log and `output`.
fn merged(sandbox: &Sandbox, output: &Output, base: &str, status: Status) {
    let text = success(output);
    assert_eq!(git(sandbox, API, &["branch", "--show-current"]), base);
    let head = git(sandbox, API, &["rev-parse", "HEAD"]);
    let origin = format!("{base}:");
    let origin = git(
        sandbox,
        "api.git",
        &["rev-parse", origin.trim_end_matches(':')],
    );
    assert_eq!(head, origin);
    let parents = git(sandbox, API, &["log", "-1", "--format=%P"]);
    assert_eq!(parents.split(' ').count(), 2, "a merge commit");
    assert_eq!(git(sandbox, API, &["branch", "--list", "feat/x"]), "");
    let short = &head[..7];
    let item = saved(sandbox).items[0].clone();
    assert_eq!(item.status, status);
    assert_eq!(item.note, format!("merged {short}, pull request 12"));
    let name = status.name();
    assert_eq!(
        text,
        format!("Pull request 12 of api is merged into {base}: {short}. B1 {name}.\n")
    );
    let line = format!("\tmerged: api {short}, pull request 12, item B1 {name}\n");
    assert_eq!(log(sandbox).matches(&line).count(), 1);
}

/// Merge the pull request as a person on GitHub: a merge commit on origin, from a different clone.
fn person_merges(sandbox: &Sandbox, pull: &mut Pull) {
    sandbox.git("", &["clone", "--quiet", "api.git", "person"]);
    let args = [
        "merge",
        "--quiet",
        "--no-ff",
        "-m",
        "Merge",
        "origin/feat/x",
    ];
    sandbox.git("person", &args);
    sandbox.git("person", &["push", "--quiet", "origin", "main"]);
    pull.state = "MERGED";
    pull.merge = git(sandbox, "person", &["rev-parse", "HEAD"]);
    pull.show(sandbox);
}

#[test]
fn sc452_the_merge() {
    let (sandbox, pull) = mergeable("trunk");
    let output = merge(&sandbox);
    merged(&sandbox, &output, "main", Status::Done);
    let call = format!(
        "pr merge 12 --merge --delete-branch --match-head-commit {}",
        pull.head
    );
    assert!(sandbox.calls("gh").contains(&call));
    assert_eq!(
        git(&sandbox, "api.git", &["branch", "--list", "feat/x"]),
        ""
    );

    let (sandbox, _) = mergeable("integration");
    let output = merge(&sandbox);
    merged(&sandbox, &output, "develop", Status::Integrated);

    // A pull request with no check: the second run comes after the wait. The first run refuses
    // with a long wait: with the wait 0, a new clock second in the run ends the wait.
    let (sandbox, mut pull) = mergeable("trunk");
    pull.checks.clear();
    pull.show(&sandbox);
    merge_script(&sandbox, &pull, "");
    assert_eq!(code(&merge_as(&sandbox, "architect", "120")).0, 2);
    // 1 whole second passes: the wait 0 is over.
    sleep(Duration::from_millis(1100));
    let output = merge_as(&sandbox, "architect", "0");
    merged(&sandbox, &output, "main", Status::Done);

    // A person merged it, also with a check that failed.
    let (sandbox, mut pull) = mergeable("trunk");
    pull.checks = vec![("tests", "fail")];
    person_merges(&sandbox, &mut pull);
    let output = merge(&sandbox);
    merged(&sandbox, &output, "main", Status::Done);
    assert_eq!(calls(&sandbox, "merge"), 0);
}

/// Run the merge as `agent`, and check that it refuses with `cause` and that no merge runs.
fn refuses(sandbox: &Sandbox, agent: &str, cause: &str) {
    let (exit, error) = code(&merge_as(sandbox, agent, "120"));
    assert_eq!(exit, 2, "{error}");
    assert!(error.contains(cause), "no `{cause}`: {error}");
    assert_eq!(calls(sandbox, "merge"), 0);
}

#[test]
fn sc453_the_merge_refuses() {
    let (sandbox, pull) = mergeable("trunk");
    let mut other = pull.clone();
    other.checks = vec![("tests", "fail"), ("lint", "cancel"), ("docs", "pass")];
    other.show(&sandbox);
    refuses(&sandbox, "architect", "did not pass: tests, lint");
    other.checks = vec![("tests", "pending"), ("lint", "fail")];
    other.show(&sandbox);
    refuses(
        &sandbox,
        "architect",
        "a check of pull request 12 still runs",
    );
    let mut other = pull.clone();
    other.mergeable = "CONFLICTING";
    other.show(&sandbox);
    refuses(
        &sandbox,
        "architect",
        "GitHub reports a conflict of pull request 12",
    );
    pull.show(&sandbox);

    refuses(&sandbox, "api", "only the Architect merges");
    set_ship(&sandbox, "person");
    refuses(&sandbox, "architect", "`ship` is `person`");
    set_ship(&sandbox, "auto");
    write(&sandbox.path(&format!("{API}/new.txt")), "new\n");
    refuses(&sandbox, "architect", "`api` has 1 uncommitted files");
    std::fs::remove_file(sandbox.path(&format!("{API}/new.txt"))).unwrap();
    assert_eq!(statuses(&sandbox), [Status::Pr]);
    board(&sandbox, &["set", "B1", "ship"]);
    refuses(
        &sandbox,
        "architect",
        "no task of `api` has the status `pr`",
    );

    // With no difference, the merge runs.
    board(&sandbox, &["set", "B1", "pr"]);
    let output = merge(&sandbox);
    merged(&sandbox, &output, "main", Status::Done);
}

#[test]
fn sc461_the_merge_in_a_work_and_in_a_shared_repository() {
    // A board file with the status `pr`: no command writes it there.
    let to_pr = |state: &Path| {
        let mut board = loopness::board::load(state).unwrap();
        board.items[0].status = Status::Pr;
        loopness::board::save(state, &board).unwrap();
    };
    let backend = "work/shop/backend";
    let sandbox = shared_project();
    repository(&sandbox, backend, "backend");
    sandbox.git(backend, &["switch", "--quiet", "-c", "feat/x"]);
    commit(&sandbox, backend, "login.txt");
    sandbox.git(backend, &["push", "--quiet", "-u", "origin", "feat/x"]);
    let head = git(&sandbox, backend, &["rev-parse", "HEAD"]);
    fake_gh(&sandbox);
    let pull = Pull::new(&head, &[("tests", "pass")]);
    pull.show(&sandbox);
    merge_script(&sandbox, &pull, "");
    board(&sandbox, &["add", "api", "Login", "-s", "ship"]);
    to_pr(&sandbox.path(STATE));

    refuses(
        &sandbox,
        "architect",
        "`api` and `worker` are in 1 repository",
    );

    assert_eq!(sandbox.calls("gh"), Vec::<String>::new());
    let branch = git(&sandbox, backend, &["branch", "--show-current"]);
    assert_eq!(branch, "feat/x");
    assert_eq!(statuses(&sandbox), [Status::Pr]);

    // In a work.
    let sandbox = project(&["api"], "auto");
    fake_gh(&sandbox);
    let server = TmuxServer::new();
    success(&sandbox.session(&server, "work/shop", &["work", "open", "fix", "api"]));
    let add = ["board", "add", "api", "Login", "-s", "ship"];
    success(&in_work(&sandbox, &server, &add));
    to_pr(&sandbox.path("work/shop/.loopness/works/fix/state"));
    let (exit, error) = code(&in_work(&sandbox, &server, &["pr", "merge", "api"]));
    assert_eq!(exit, 2, "{error}");
    let cause = "the ship loop does not run in a work";
    assert!(error.contains(cause), "{error}");
    assert_eq!(sandbox.calls("gh"), Vec::<String>::new());
}

#[test]
fn sc454_pr_status() {
    let (sandbox, mut pull) = mergeable("trunk");
    pull.checks = vec![("tests", "fail"), ("lint", "pass")];
    pull.show(&sandbox);
    let status = |args: &[&str]| {
        let mut all = vec!["pr", "status"];
        all.extend(args);
        sandbox.loopness_as("work/shop", "architect", &all)
    };
    let text = |checks: &str, merge: &str| {
        format!(
            "service api: pull request 12\n  URL: https://github.com/octo/api/pull/12\n  branch: feat/x into main\n  \
             head commit: {}\n{checks}  merge: {merge}\n",
            pull.head
        )
    };

    let failed = text(
        "  check tests: failure\n  check lint: success\n",
        "GitHub can merge it",
    );
    assert_eq!(success(&status(&["api"])), failed);
    assert_eq!(success(&status(&[])), failed);

    // The other results, and the other answers about the merge.
    let mut other = pull.clone();
    // A name with a newline stays in 1 line.
    other.checks = vec![("a\\n b", "skipping"), ("b", "cancel"), ("c", "pending")];
    let checks = "  check a b: skipped\n  check b: cancelled\n  check c: running\n";
    for (state, mergeable, words) in [
        ("OPEN", "CONFLICTING", "no: GitHub reports a conflict"),
        ("OPEN", "UNKNOWN", "GitHub did not tell it yet"),
        ("MERGED", "UNKNOWN", "merged already"),
        ("CLOSED", "UNKNOWN", "no: the pull request is closed"),
    ] {
        other.state = state;
        other.mergeable = mergeable;
        other.show(&sandbox);
        assert_eq!(success(&status(&["api"])), text(checks, words));
    }
    other.checks.clear();
    other.show(&sandbox);
    let none = text("  checks: none\n", "no: the pull request is closed");
    assert_eq!(success(&status(&["api"])), none);

    gh_file(&sandbox, "list.json", "[]");
    let (exit, error) = code(&status(&["api"]));
    assert_eq!(exit, 2);
    let words = "the branch `feat/x` of `api` has no pull request";
    assert!(error.contains(words), "{error}");
    assert_eq!(success(&status(&[])), format!("{words}\n"));

    board(&sandbox, &["set", "B1", "done"]);
    assert_eq!(success(&status(&[])), "No task has the status `pr`.\n");
    assert_eq!(code(&status(&["nobody"])).0, 2);
}

#[test]
fn sc456_the_other_refusals_of_the_merge() {
    let (sandbox, pull) = mergeable("trunk");
    let no_pull = "the branch `feat/x` of `api` has no pull request";
    let mut other = pull.clone();
    other.state = "CLOSED";
    other.show(&sandbox);
    refuses(&sandbox, "architect", no_pull);
    gh_file(&sandbox, "list.json", "[]");
    refuses(&sandbox, "architect", no_pull);
    let mut other = pull.clone();
    other.base = "develop";
    other.show(&sandbox);
    refuses(
        &sandbox,
        "architect",
        "goes into `develop`, not into `main`",
    );
    let mut other = pull.clone();
    other.head = "f".repeat(40);
    other.show(&sandbox);
    refuses(
        &sandbox,
        "architect",
        "is not the head commit of pull request 12",
    );
    // The same for a pull request that a person merged: the local commit must not go away.
    other.state = "MERGED";
    other.show(&sandbox);
    refuses(
        &sandbox,
        "architect",
        "is not the head commit of pull request 12",
    );
    let mut other = pull.clone();
    other.checks.clear();
    other.show(&sandbox);
    refuses(&sandbox, "architect", "pull request 12 has no check yet");
    assert_eq!(statuses(&sandbox), [Status::Pr]);

    // A folder on the target branch, with no read of a pull request before.
    let mut saved = saved(&sandbox);
    saved.items[0].pull = None;
    loopness::board::save(&sandbox.path(STATE), &saved).unwrap();
    pull.show(&sandbox);
    sandbox.git(API, &["switch", "--quiet", "main"]);
    refuses(
        &sandbox,
        "architect",
        "the branch `main` of `api` has no pull request",
    );

    // git cannot read the folder, and the config does not have the service.
    let real = loopness::detect::program::find("git").expect("git on the PATH");
    let fails = format!(
        "case \"$*\" in *status*) exit 1 ;; esac\nexec '{}' \"$@\"",
        real.display()
    );
    sandbox.fake("git", &fails);
    refuses(&sandbox, "architect", "git failed in ");
    sandbox.link("git");
    let text = read(&sandbox.path(CONFIG)).replace("name = \"api\"", "name = \"web\"");
    write(&sandbox.path(CONFIG), &text);
    refuses(&sandbox, "architect", "the project has no service api");
}

#[test]
fn sc465_the_merge_with_the_folder_on_an_other_branch() {
    let (sandbox, _) = mergeable("trunk");
    let server = start(&sandbox, &[("LOOPNESS_PR_PERIOD", "1")]);
    told(
        &sandbox,
        "CHECKS PASSED api: pull request 12, 2 checks. Board item B1.",
    );
    drop(server);
    let seen = saved(&sandbox).items[0].pull.clone();
    assert_eq!(seen.expect("the read of the board").branch, "feat/x");

    // The same commit: only the branch is different.
    sandbox.git(API, &["switch", "--quiet", "-c", "feat/y"]);
    refuses(
        &sandbox,
        "architect",
        "the branch `feat/y` of `api` has no pull request",
    );
    assert_eq!(statuses(&sandbox), [Status::Pr]);
}

#[test]
fn sc456_gh_fails_at_the_merge() {
    // gh refuses the merge.
    let (sandbox, pull) = mergeable("trunk");
    gh_file(
        &sandbox,
        "merge.sh",
        "printf 'the base branch policy prohibits the merge\\n' >&2; exit 1",
    );
    let (exit, error) = code(&merge(&sandbox));
    assert_eq!(exit, 2);
    assert!(
        error.contains("gh pr merge failed: the base branch policy prohibits the merge"),
        "{error}"
    );
    assert_eq!(statuses(&sandbox), [Status::Pr]);
    let told = || saved(&sandbox).items[0].pull.clone().unwrap().told;
    assert!(told().is_empty(), "the board tells a merge of a person");

    // gh ends with no error, and GitHub does not show the merge.
    gh_file(&sandbox, "merge.sh", "exit 0");
    let (exit, error) = code(&merge(&sandbox));
    assert_eq!(exit, 2);
    assert!(error.contains("does not show pull request 12 as merged"));
    assert_eq!(told(), [loopness::board::pull::Event::Merged]);

    // gh merges, and then it fails.
    merge_script(&sandbox, &pull, "exit 1");
    let output = merge(&sandbox);
    merged(&sandbox, &output, "main", Status::Done);
}

#[test]
fn sc456_a_second_run_of_the_merge() {
    let (sandbox, mut pull) = mergeable("trunk");
    person_merges(&sandbox, &mut pull);
    // The local `main` has a commit that origin does not have: the fast-forward fails.
    sandbox.git(API, &["switch", "--quiet", "main"]);
    let start = git(&sandbox, API, &["rev-parse", "HEAD"]);
    commit(&sandbox, API, "own.txt");
    sandbox.git(API, &["switch", "--quiet", "feat/x"]);
    let (exit, error) = code(&merge(&sandbox));
    assert_eq!(exit, 2);
    assert!(
        error.contains("pull request 12 is merged (") && error.contains("git merge --quiet"),
        "{error}"
    );
    assert_eq!(statuses(&sandbox), [Status::Pr]);
    assert_eq!(git(&sandbox, API, &["branch", "--show-current"]), "main");

    // The folder is on `main` already: the task has the branch.
    sandbox.git(API, &["reset", "--quiet", "--hard", &start]);
    let output = merge(&sandbox);
    merged(&sandbox, &output, "main", Status::Done);

    // A local branch with a commit that the pull request does not have stays. The task has no HEAD of
    // the status `ship`: the folder had no commit at that time.
    let (sandbox, mut pull) = mergeable("trunk");
    person_merges(&sandbox, &mut pull);
    sandbox.git(API, &["branch", "--quiet", "keep"]);
    let mut board = saved(&sandbox);
    board.items[0].ship_sha = None;
    board.items[0].pull = Some(loopness::board::pull::Seen {
        branch: "feat/x".to_string(),
        head: pull.head.clone(),
        since: "2026-12-20T10:00:00Z".to_string(),
        told: Vec::new(),
    });
    loopness::board::save(&sandbox.path(STATE), &board).unwrap();
    commit(&sandbox, API, "later.txt");
    sandbox.git(API, &["switch", "--quiet", "main"]);
    success(&merge(&sandbox));
    assert_eq!(statuses(&sandbox), [Status::Done]);
    assert_ne!(git(&sandbox, API, &["branch", "--list", "feat/x"]), "");
}

#[test]
fn sc456_the_merge_of_older_work() {
    // The new work is in the stash, so the folder is clean at the head commit of the pull request.
    let stashed = || {
        let (sandbox, pull) = mergeable("trunk");
        board(&sandbox, &["set", "B1", "build"]);
        write(&sandbox.path(&format!("{API}/new-work.txt")), "new\n");
        board(&sandbox, &["set", "B1", "ship"]);
        board(&sandbox, &["set", "B1", "pr"]);
        sandbox.git(API, &["stash", "--quiet", "--include-untracked"]);
        (sandbox, pull)
    };
    let cause = "pull request 12 does not have the work of B1";

    // A person merged the pull request of the older work.
    let (sandbox, mut pull) = stashed();
    person_merges(&sandbox, &mut pull);
    refuses(&sandbox, "architect", cause);
    assert_eq!(statuses(&sandbox), [Status::Pr]);
    assert_eq!(saved(&sandbox).items[0].pull, None);
    assert_eq!(git(&sandbox, API, &["branch", "--show-current"]), "feat/x");

    // The pull request of the older work is open.
    let (sandbox, mut pull) = stashed();
    refuses(&sandbox, "architect", cause);
    assert_eq!(statuses(&sandbox), [Status::Pr]);

    // The service commits and pushes the work: the merge runs.
    sandbox.git(API, &["stash", "pop", "--quiet"]);
    commit(&sandbox, API, "more.txt");
    pull.head = push(&sandbox);
    pull.show(&sandbox);
    merge_script(&sandbox, &pull, "");
    let output = merge(&sandbox);
    merged(&sandbox, &output, "main", Status::Done);
}

#[test]
fn sc456_the_board_tells_no_merge_of_the_loop() {
    let (sandbox, _) = mergeable("trunk");
    let _server = start(&sandbox, &[("LOOPNESS_PR_PERIOD", "1")]);
    until("CHECKS PASSED", || {
        to_architect(&sandbox).contains("CHECKS PASSED api: pull request 12, 2 checks.")
    });
    // The merge takes 3 seconds after GitHub shows it: the board reads the merged pull request.
    let script = read(&sandbox.path("gh/merge.sh"));
    gh_file(&sandbox, "merge.sh", &format!("{script}/bin/sleep 3"));
    let output = merge(&sandbox);
    merged(&sandbox, &output, "main", Status::Done);
    assert!(!to_architect(&sandbox).contains("MERGED"));
}

/// Start the session of `shop` with `--new` and the flags `flags`, with the pane of `api` and with no
/// board pane. The result has the output of the start.
fn ship_session(sandbox: &Sandbox, flags: &[&str]) -> (TmuxServer, String) {
    let server = TmuxServer::new();
    let mut args = vec!["--no-attach", "--new"];
    args.extend(flags);
    let output = success(&sandbox.session(&server, "work/shop", &args));
    server.raw(&[
        "resize-window",
        "-t",
        "=shop:agents",
        "-x",
        "200",
        "-y",
        "50",
    ]);
    success(&architect(sandbox, &server, &["board", "pane", "close"]));
    success(&architect(sandbox, &server, &["pane", "open", "api"]));
    wait_for(
        &server.tmux,
        &pane(&server, "@loopness-agent", "api"),
        "agent=api",
    );
    (server, output)
}

/// The lines of `loopness info` that start with `ship`.
fn ship_lines(output: &Output) -> Vec<String> {
    let text = success(output);
    let lines = text.lines().filter(|line| line.starts_with("ship"));
    lines.map(str::to_string).collect()
}

/// The agent of each pane of the session `shop`, with the pane.
fn agent_panes(server: &TmuxServer) -> Vec<(PaneId, String)> {
    let panes = server.tmux.panes("shop", &["@loopness-agent"]).unwrap();
    let panes = panes.into_iter();
    panes
        .map(|pane| (pane.id, pane.options[0].clone()))
        .collect()
}

/// True when the tmux server of the test has the session `session`.
fn has_session(server: &TmuxServer, session: &str) -> bool {
    server.tmux.has_session(session).unwrap_or(false)
}

#[test]
fn sc549_the_flag_at_a_start() {
    let sandbox = project(&["api"], "person");
    board(&sandbox, &["add", "api", "Login", "-s", "ship"]);
    let before = read(&sandbox.path(CONFIG));

    let (server, output) = ship_session(&sandbox, &["--ship", "ask"]);

    assert!(
        output.contains("The ship way of the session shop is ask.\n"),
        "{output}"
    );
    let lines = ["ship: ask", "ship of loopness.toml: person"];
    assert_eq!(ship_lines(&architect(&sandbox, &server, &["info"])), lines);
    assert_eq!(read(&sandbox.path(CONFIG)), before);
    let output = architect(&sandbox, &server, &["send", "api", "/shiploop tasks/x/"]);
    assert_eq!(code(&output).0, 0, "{}", code(&output).1);
    assert_eq!(statuses(&sandbox), [Status::Pr]);
    // `board set <id> pr` has the same conditions as a ship dispatch.
    board(&sandbox, &["add", "api", "Cart", "-s", "ship"]);
    success(&architect(&sandbox, &server, &["board", "set", "B2", "pr"]));
    assert_eq!(statuses(&sandbox), [Status::Pr, Status::Pr]);
    // A terminal outside the session: no agent, and the same tmux server.
    let outside = sandbox.session(&server, "work/shop", &["info"]);
    assert_eq!(ship_lines(&outside), lines);
}

#[test]
fn sc550_the_flag_turns_the_loop_off_for_a_session() {
    let sandbox = project(&["api"], "auto");
    board(&sandbox, &["add", "api", "Login", "-s", "ship"]);

    let (server, _) = ship_session(&sandbox, &["--ship", "person"]);

    let lines = ["ship: person", "ship of loopness.toml: auto"];
    assert_eq!(ship_lines(&architect(&sandbox, &server, &["info"])), lines);
    refused(
        &sandbox,
        &server,
        "architect",
        "/shiploop",
        "the ship way of the session is `person`: the person commits",
    );
    assert_eq!(statuses(&sandbox), [Status::Ship]);
    let output = architect(&sandbox, &server, &["board", "set", "B1", "pr"]);
    let (exit, error) = code(&output);
    assert_eq!(exit, 2, "{error}");
    assert!(
        error.contains("the ship way of the session is `person`: the person commits"),
        "{error}"
    );
    assert_eq!(statuses(&sandbox), [Status::Ship]);
    let output = architect(&sandbox, &server, &["pr", "merge", "api"]);
    let (exit, error) = code(&output);
    assert_eq!(exit, 2, "{error}");
    assert!(
        error.contains("the ship way of the session is `person`: the person merges"),
        "{error}"
    );
}

#[test]
fn sc551_the_flag_with_a_session_that_runs() {
    let sandbox = project(&["api"], "");
    let server = start(&sandbox, &[]);
    let panes = agent_panes(&server);
    let info = || ship_lines(&architect(&sandbox, &server, &["info"]));
    assert_eq!(info(), ["ship: person"]);

    let output =
        success(&sandbox.session(&server, "work/shop", &["--ship", "auto", "--no-attach"]));

    assert!(
        output.contains("The ship way of the session shop is auto.\n"),
        "{output}"
    );
    assert_eq!(agent_panes(&server), panes);
    assert_eq!(info(), ["ship: auto", "ship of loopness.toml: person"]);
    let output =
        success(&sandbox.session(&server, "work/shop", &["--ship", "person", "--no-attach"]));
    assert!(
        output.contains("The ship way of the session shop is person.\n"),
        "{output}"
    );
    assert_eq!(info(), ["ship: person", "ship of loopness.toml: person"]);
}

#[test]
fn sc552_a_start_with_no_flag() {
    let sandbox = project(&["api"], "person");
    let (server, _) = ship_session(&sandbox, &["--ship", "auto"]);
    let info =
        |agent: &str| ship_lines(&sandbox.session_as(&server, "work/shop", agent, &["info"]));
    assert_eq!(
        info("architect"),
        ["ship: auto", "ship of loopness.toml: person"]
    );

    success(&sandbox.session(&server, "work/shop", &["--stop"]));
    assert!(!has_session(&server, "shop"));
    assert_eq!(info(""), ["ship: person"]);
    success(&sandbox.session(&server, "work/shop", &["--no-attach"]));

    // The session comes back from its workspace: the pane of `api` too.
    until("the pane of api", || {
        agent_panes(&server).iter().any(|(_, agent)| agent == "api")
    });
    assert_eq!(info("architect"), ["ship: person"]);
}

#[test]
fn sc553_the_flag_in_a_work() {
    let sandbox = project(&["api"], "");
    let server = TmuxServer::new();
    success(&sandbox.session(&server, "work/shop", &["work", "open", "fix", "api"]));

    let output = sandbox.session(&server, "work/shop", &["--work", "fix", "--ship", "ask"]);

    let (exit, error) = code(&output);
    assert_eq!(exit, 2, "{error}");
    assert!(
        error.contains("the ship loop does not run in a work"),
        "{error}"
    );
    assert!(!has_session(&server, "shop-fix"));
    assert!(!has_session(&server, "shop"));
}

#[test]
fn sc554_a_ship_way_that_is_not_correct() {
    let sandbox = project(&["api"], "");
    let server = TmuxServer::new();

    let output = sandbox.session(&server, "work/shop", &["--ship", "yes", "--no-attach"]);

    let (exit, error) = code(&output);
    assert_eq!(exit, 2, "{error}");
    for value in ["person", "ask", "auto"] {
        assert!(error.contains(value), "{error}");
    }
    assert!(!has_session(&server, "shop"));
    let help = success(&sandbox.loopness("work/shop", &["--help"]));
    let flag = help.split("--ship <WAY>").nth(1).expect(&help);
    for value in ["person", "ask", "auto"] {
        assert!(flag.contains(value), "{help}");
    }
}

#[test]
fn sc555_a_session_of_a_different_project() {
    let sandbox = project(&["api"], "ask");
    let (server, _) = ship_session(&sandbox, &["--ship", "auto"]);
    let other = "work/other/.loopness/loopness.toml";
    write(
        &sandbox.path(other),
        "schema = 1\n\n[project]\nname = \"shop\"\n\n[git]\nflow = \"trunk\"\nrelease = \"main\"\n\
         ship = \"person\"\n\n[agents]\ncli = \"claude\"\n",
    );

    let output = sandbox.session(&server, "work/other", &["info"]);

    assert_eq!(ship_lines(&output), ["ship: person"]);
    // The session `shop` of the first project keeps its way.
    let lines = ["ship: auto", "ship of loopness.toml: ask"];
    assert_eq!(ship_lines(&architect(&sandbox, &server, &["info"])), lines);
}

#[test]
fn sc577_the_form_of_the_recipient_for_each_skill_call() {
    let sandbox = project(&["api"], "auto");
    commit(&sandbox, API, ".claude/skills/shiploop/SKILL.md");
    let codereview = "work/shop/.loopness/codereview/.claude/skills/codereview/SKILL.md";
    write(&sandbox.path(codereview), "a skill\n");
    board(&sandbox, &["add", "api", "Login", "-s", "ship"]);
    let server = send_session(&sandbox);
    let send = |agent: &str, text: &str| {
        success(&architect(&sandbox, &server, &["send", agent, text]));
    };

    send("api", "$shiploop tasks/x/");

    let typed = |text: &str| format!("\x1b[200~{text}\x1b[201~\r");
    let ship = typed("/shiploop tasks/x/");
    assert_eq!(input(&sandbox, API), ship);
    assert_eq!(statuses(&sandbox), [Status::Pr]);
    send("api", "$HOME is the folder");
    assert_eq!(
        input(&sandbox, API),
        format!("{ship}{}", typed("$HOME is the folder"))
    );

    success(&architect(&sandbox, &server, &["reviewer", "open", "api"]));
    let lead = server
        .tmux
        .panes("shop", &["@loopness-agent", "@loopness-box"])
        .unwrap()
        .into_iter()
        .find(|pane| pane.options == ["codereview-api", ""])
        .expect("the lead")
        .id;
    wait_for(&server.tmux, &lead, "agent=codereview-api");
    let dispatches = || {
        let events = read(&sandbox.path(&format!("{STATE}/reviews.jsonl")));
        events.matches("\"dispatch\"").count()
    };
    send("codereview-api", "$codereview part tests");
    assert_eq!(dispatches(), 0);
    send("codereview-api", "$codereview review the changes");
    assert_eq!(dispatches(), 1);
    let review = "work/shop/.loopness/codereview";
    assert_eq!(
        input(&sandbox, review),
        format!(
            "{}{}",
            typed("/codereview part tests"),
            typed("/codereview review the changes")
        )
    );
}

/// The screen of the board pane.
fn board_screen(server: &TmuxServer) -> String {
    let board = pane(server, "@loopness-board", "1");
    server.raw(&["capture-pane", "-p", "-t", &board.0])
}

/// Wait until 1 row of the board has `text` and a time at its end: at its start, the pane can be too
/// narrow for the time. The result is the row with no loader, with 1 space between 2 words.
fn board_row(server: &TmuxServer, text: &str) -> String {
    let mut found = String::new();
    until(text, || {
        let screen = board_screen(server);
        let row = screen
            .lines()
            .find(|line| line.contains(text) && line.trim_end().ends_with(" min"));
        found = row.unwrap_or_default().to_string();
        row.is_some()
    });
    let words: Vec<&str> = found.split_whitespace().collect();
    words[1..].join(" ")
}

/// The loader of the row of the board that has `text`, read for 2 seconds: its characters.
fn loader_of(server: &TmuxServer, text: &str) -> std::collections::BTreeSet<char> {
    let start = Instant::now();
    let mut found = std::collections::BTreeSet::new();
    while start.elapsed() < Duration::from_secs(2) {
        let screen = board_screen(server);
        let row = screen.lines().find(|line| line.contains(text));
        found.extend(row.and_then(|row| row.chars().nth(1)));
    }
    found
}

/// The buckets of `gh pr checks` for `ended` passed checks and `run` checks that run.
fn checks(ended: usize, run: usize) -> Vec<(&'static str, &'static str)> {
    let mut checks = vec![("tests", "pass"); ended];
    checks.extend(vec![("mutants", "pending"); run]);
    checks
}

#[test]
fn sc583_the_checks_in_the_board() {
    let (sandbox, server, head) = watched("120");
    Pull::new(&head, &checks(15, 6)).show(&sandbox);

    let row = board_row(&server, "PR 12: 15 of 21 checks");

    assert_eq!(row, "api PR 12: 15 of 21 checks 0 min");
    let screen = board_screen(&server);
    let at = |text: &str| screen.lines().position(|line| line.contains(text));
    let title = at(" WAITS (1)").expect("the title");
    assert_eq!(at("PR 12:"), Some(title + 1), "{screen}");
    // The first row of the service list is empty.
    assert_eq!(at(" SERVICES"), Some(title + 3), "{screen}");
    let loader = loader_of(&server, "PR 12:");
    assert!(loader.len() > 3, "the loader moves: {loader:?}");
    assert!(loader.iter().all(|c| ('▂'..='▇').contains(c)), "{loader:?}");
    assert_eq!(to_architect(&sandbox), "", "no new message");
}

#[test]
fn sc584_the_states_of_a_pull_request_in_the_board() {
    let (sandbox, server, head) = watched("120");
    assert_eq!(
        board_row(&server, " the pull request"),
        "api the pull request 0 min"
    );
    for (checks, text) in [
        (vec![], "no check yet"),
        (
            vec![("tests", "fail"), ("lint", "pending")],
            "1 of 2 checks, 1 failed",
        ),
        (
            vec![("tests", "fail"), ("lint", "cancel")],
            "2 checks failed",
        ),
        (
            vec![("tests", "pass"), ("lint", "skipping")],
            "passed, the merge is next",
        ),
    ] {
        Pull::new(&head, &checks).show(&sandbox);
        board_row(&server, &format!("PR 12: {text}"));
    }
    sandbox.recorder("gh", "printf 'no network\n' >&2; exit 1");
    board_row(&server, "PR 12: cannot read GitHub");
    // After a good read, the task keeps its old problem, but the row does not show it.
    fake_gh(&sandbox);
    Pull::new(&head, &checks(1, 1)).show(&sandbox);
    board_row(&server, "PR 12: 1 of 2 checks");
    assert!(saved(&sandbox).items[0].pull_problem.is_some());
    // The branch has no pull request now.
    gh_file(&sandbox, "list.json", "[]");
    board_row(&server, "api  the pull request ");
}

#[test]
fn sc584_a_pull_request_of_older_work_in_the_board() {
    let sandbox = project(&["api"], "ask");
    fake_gh(&sandbox);
    let head = feature(&sandbox);
    // The work is not in the head commit of the pull request.
    write(&sandbox.path(&format!("{API}/new.txt")), "text\n");
    add_pr(&sandbox, "api", "Login");
    Pull::new(&head, &checks(1, 0)).show(&sandbox);
    let server = start(&sandbox, &[("LOOPNESS_PR_PERIOD", "1")]);
    next_reads(&sandbox);
    sleep(Duration::from_millis(2500));

    assert_eq!(
        board_row(&server, " the pull request"),
        "api the pull request 0 min"
    );
    assert!(!board_screen(&server).contains("PR 12"));

    // `gh` gives an error before a good read of the pull request of this work.
    sandbox.recorder("gh", "printf 'no network\n' >&2; exit 1");
    board_row(&server, "the pull request: cannot read GitHub");
}

#[test]
fn sc585_a_commit_of_the_person_in_the_board() {
    let sandbox = project(&["api"], "person");
    board(&sandbox, &["add", "api", "Login", "-s", "ship"]);
    let server = start(&sandbox, &[]);

    assert_eq!(board_row(&server, " your commit"), "api your commit 0 min");
    assert!(loader_of(&server, " your commit").len() > 3);

    commit(&sandbox, API, "login.txt");
    success(&architect(&sandbox, &server, &["board", "check"]));
    until("no wait", || !board_screen(&server).contains("WAITS ("));
    until("COMMITTED", || {
        to_architect(&sandbox).contains("COMMITTED api: ")
    });
}

#[test]
fn sc585_the_ship_way_of_the_session_in_the_board() {
    let sandbox = project(&["api"], "person");
    board(&sandbox, &["add", "api", "Login", "-s", "ship"]);
    let server = start(&sandbox, &[]);
    board_row(&server, " your commit");

    success(&sandbox.session(&server, "work/shop", &["--ship", "ask", "--no-attach"]));

    board_row(&server, " the ship dispatch, or your commit");
}

/// 1 check in the JSON of `gh pr checks` (gh 2.100.0) that started `minutes` ago. A check that runs has
/// an end in the year 1.
fn check(name: &str, bucket: &str, minutes: u64, took: u64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let start = now - minutes * 60 - 5;
    let end = match bucket {
        "pending" => "0001-01-01T00:00:00Z".to_string(),
        _ => loopness::messaging::log::utc_stamp(start + took * 60),
    };
    let start = loopness::messaging::log::utc_stamp(start);
    format!(
        "{{\"bucket\":\"{bucket}\",\"completedAt\":\"{end}\",\"name\":\"{name}\",\"startedAt\":\"{start}\"}}"
    )
}

#[test]
fn sc587_the_live_popup_of_a_pull_request() {
    let (sandbox, server, head) = watched("120");
    let end = [
        check("quality", "pass", 10, 8),
        check("docs", "skipping", 10, 0),
    ];
    let running = format!(
        "[{},{},{}]",
        check("mutants", "pending", 15, 0),
        end[0],
        end[1]
    );
    // The list tells that the pull request has checks.
    Pull::new(&head, &checks(2, 1)).show(&sandbox);
    gh_file(&sandbox, "checks.json", &running);
    let terminal = Terminal::attach(&server, "shop", 200, 50);
    terminal.settled(&server, "shop");
    terminal.wait_for("PR 12: 2 of 3 checks");

    terminal.click_text("PR 12: 2 of 3 checks", "2 of 3");

    terminal.wait_for("The board waits for the checks of pull request 12.");
    for text in [
        "WAITS FOR  api",
        "B1 Login",
        "feat/x",
        "https://github.com/octo/api/pull/12",
        "2 of 3 checks ended.",
        "Last read: ",
        "✓ quality",
        "8 min",
        "– 1 skipped",
        "the Architect gets CHECKS PASSED or CHECKS FAILED",
    ] {
        terminal.wait_for(text);
    }
    let (_, row) = terminal.find_in(" mutants ", "mutants");
    let line = terminal.screen().lines().nth(row - 1).unwrap().to_string();
    assert!(line.contains("15 min"), "{line}");
    // The button: a good run shows no error, and an error of `gh` shows.
    terminal.click_text(" Open on GitHub", "Open on GitHub");
    until("gh pr view", || calls(&sandbox, "view") == 1);
    let call = "pr view https://github.com/octo/api/pull/12 --web";
    assert!(sandbox.calls("gh").iter().any(|line| line == call));
    gh_file(&sandbox, "view.sh", "echo 'no browser found' >&2; exit 1");
    until("the error of gh", || {
        terminal.keys(&["o"]);
        sleep(Duration::from_millis(700));
        terminal.screen().contains("no browser found")
    });

    // The last check passes while the popup is open. The board writes `waits.json` directly after the
    // read. The time of that write has parts of a second, and the time `read` in the file has not.
    let state = sandbox.path(STATE);
    Pull::new(&head, &checks(3, 0)).show(&sandbox);
    until("the read of the board", || {
        let waits = loopness::board::waits::load(&state);
        let pull = waits.pull("api").and_then(|wait| wait.pull.as_ref());
        pull.is_some_and(|pull| pull.result() == loopness::vcs::Checks::Passed)
    });
    let file = std::fs::metadata(state.join("waits.json")).unwrap();
    let read = file.modified().unwrap();
    terminal.wait_for("3 of 3 checks ended.");
    let time = read.elapsed().unwrap();
    assert!(time <= Duration::from_secs(2), "{time:?}");
    // The delivery takes its own time.
    terminal.wait_for("The Architect got CHECKS PASSED.");
    until("the message", || {
        to_architect(&sandbox).contains("CHECKS PASSED")
    });

    // The task ends while the popup is open.
    board(&sandbox, &["set", "B1", "done", "-n", "merged abc1234"]);
    terminal.wait_for("The wait ended.");
    terminal.wait_for("B1 is done: merged abc1234");
    terminal.wait_for("https://github.com/octo/api/pull/12");
    sleep(Duration::from_millis(1500));
    terminal.click_text(" Close ", "Close");
    terminal.wait_gone("The wait ended.");
    until("no wait", || !board_screen(&server).contains("WAITS ("));
}

#[test]
fn sc587_the_popup_with_no_pull_request() {
    let (sandbox, server, _) = watched("120");
    let file = sandbox.path(&format!("{STATE}/waits.json"));
    until("the read with no pull request", || {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let waits: loopness::board::waits::Waits = serde_json::from_str(&text).unwrap_or_default();
        waits
            .pull("api")
            .is_some_and(|wait| wait.pull.is_none() && wait.branch == "feat/x")
    });
    let terminal = Terminal::attach(&server, "shop", 200, 50);
    terminal.settled(&server, "shop");

    terminal.click_text(" the pull request", "the pull request");

    terminal.wait_for("The board waits for the pull request of api.");
    terminal.wait_for("Branch:  feat/x");
}

#[test]
fn sc587_close_directly_after_open_on_github() {
    let (sandbox, server, head) = watched("120");
    Pull::new(&head, &checks(1, 1)).show(&sandbox);
    let mark = sandbox.path("gh/opened");
    let script = format!("/bin/sleep 2; echo ok > '{}'", mark.display());
    gh_file(&sandbox, "view.sh", &script);
    let terminal = Terminal::attach(&server, "shop", 200, 50);
    terminal.settled(&server, "shop");
    terminal.click_text("PR 12: 1 of 2 checks", "1 of 2");
    terminal.wait_for(" Open on GitHub");

    terminal.keys(&["o"]);
    until("gh pr view", || calls(&sandbox, "view") == 1);
    terminal.keys(&["c"]);

    terminal.wait_gone("WAITS FOR  api");
    assert!(!mark.exists(), "gh does not hold the popup open");
    until("the end of gh", || mark.exists());
}

#[test]
fn sc588_the_live_popup_of_a_commit() {
    let sandbox = project(&["api"], "person");
    for number in 1..=4 {
        write(&sandbox.path(&format!("{API}/new-{number}.txt")), "text\n");
    }
    board(&sandbox, &["add", "api", "Login", "-s", "ship"]);
    let server = start(&sandbox, &[]);
    let terminal = Terminal::attach(&server, "shop", 200, 50);
    terminal.settled(&server, "shop");

    terminal.click_text(" your commit", "your commit");

    terminal.wait_for("The board waits for your commit in api.");
    for text in [
        "work/shop/api",
        "4 uncommitted files.",
        "B1 Login",
        "The board looks each 30 seconds.",
        "Architect gets COMMITTED",
    ] {
        terminal.wait_for(text);
    }
    assert!(!terminal.screen().contains("Open on GitHub"));
    sandbox.git(API, &["add", "-A"]);
    sandbox.git(API, &["commit", "--quiet", "-m", "Add the login"]);
    success(&architect(&sandbox, &server, &["board", "check"]));
    terminal.wait_for("The wait ended.");
    terminal.wait_for("B1 is done: committed ");
    terminal.click_text(" Close ", "Close");
    terminal.wait_gone("The wait ended.");
}

/// Count the calls of `gh`, `git`, `tmux` and `stty` of the board for 10 seconds: the lines of each
/// program.
fn count_calls(sandbox: &Sandbox) -> Vec<Vec<String>> {
    let lines = || ["gh", "git", "tmux", "stty"].map(|name| sandbox.calls(name));
    let before = lines();
    sleep(Duration::from_secs(10));
    lines()
        .into_iter()
        .zip(before)
        .map(|(after, before)| after[before.len()..].to_vec())
        .collect()
}

#[test]
fn sc589_the_cost_of_the_loader() {
    let sandbox = project(&["api"], "ask");
    let head = feature(&sandbox);
    fake_gh(&sandbox);
    Pull::new(&head, &checks(1, 1)).show(&sandbox);
    for name in ["git", "tmux", "stty"] {
        let real = loopness::detect::program::find(name).expect(name);
        sandbox.recorder(name, &format!("exec '{}' \"$@\"", real.display()));
    }
    add_pr(&sandbox, "api", "Login");
    let server = start(&sandbox, &[]);
    // The test looks at the screen with its own tmux: the recorder does not count it.
    let terminal = Terminal::attach(&server, "shop", 200, 50);
    board_row(&server, "PR 12: 1 of 2 checks");
    // The board draws each pass again for 3 seconds after a new size.
    sleep(Duration::from_secs(4));

    let with = count_calls(&sandbox);
    assert!(loader_of(&server, "PR 12:").len() > 3, "the loader moved");
    terminal.click_text("PR 12: 1 of 2 checks", "1 of 2");
    terminal.wait_for("WAITS FOR  api");
    sleep(Duration::from_secs(1));
    let mut popup = count_calls(&sandbox);
    terminal.keys(&["c"]);
    terminal.wait_gone("WAITS FOR  api");
    board(&sandbox, &["set", "B1", "build"]);
    until("no wait", || !board_screen(&server).contains("WAITS ("));
    sleep(Duration::from_secs(1));
    let without = count_calls(&sandbox);

    let kinds = |calls: &Vec<String>| -> std::collections::BTreeSet<String> {
        calls.iter().cloned().collect()
    };
    assert_eq!(with[0], Vec::<String>::new(), "gh");
    assert_eq!(with[1], Vec::<String>::new(), "git");
    // A pass of the board comes each 2 seconds: 1 pass more can be in the first 10 seconds.
    assert_eq!(kinds(&with[2]), kinds(&without[2]), "tmux");
    for (index, name) in [(2, "tmux"), (3, "stty")] {
        let pass = without[index].len().div_ceil(4);
        assert!(
            with[index].len() <= without[index].len() + pass,
            "{name}: {} calls with the loader, {} with no wait",
            with[index].len(),
            without[index].len()
        );
    }
    // The popup reads its own size 1 time each second: 11 times at the most in 10 seconds.
    let own = popup[3].len().saturating_sub(11);
    popup[3].truncate(own);
    for (index, name) in [(2, "tmux"), (3, "stty")] {
        let pass = without[index].len().div_ceil(4);
        assert!(
            popup[index].len() <= without[index].len() + pass,
            "{name}: {} calls of the board with the popup, {} with no wait",
            popup[index].len(),
            without[index].len()
        );
    }
}

#[test]
fn sc590_many_waits_in_a_small_pane() {
    let services = ["s1", "s2", "s3", "s4", "s5", "s6", "s7", "s8"];
    let sandbox = Sandbox::complete();
    sandbox.project("shop", &services);
    write(&sandbox.path(&format!("{STATE}/initialized")), "");
    for service in services {
        board(&sandbox, &["add", service, "Work", "-s", "ship"]);
    }
    let server = start(&sandbox, &[]);
    server.raw(&["resize-window", "-t", "=shop:", "-x", "160", "-y", "25"]);
    let terminal = Terminal::attach(&server, "shop", 160, 26);
    // The window has 25 rows, and the title of the pane has 1 of them.
    board_row(&server, "s1 ");
    let rows = || -> Vec<String> {
        let screen = board_screen(&server);
        let lines = screen
            .lines()
            .skip_while(|line| !line.contains("WAITS (8)"));
        lines.take(6).map(str::to_string).collect()
    };
    until("the section of 6 rows", || {
        let rows = rows();
        rows.len() == 6 && rows[5].contains("lines: 0 above, 4 below") && rows[1].contains("s1 ")
    });

    let (x, y) = terminal.find_in("WAITS (8)", "WAITS");
    // The title row is a row of the section too.
    terminal.wheel(x, y, true);

    until("the scroll", || {
        rows()[5].contains("lines: 3 above, 1 below")
    });
    let rows = rows();
    assert!(rows[1].contains("s4 "), "{rows:?}");
    terminal.motion(x + 2, y + 2);
    terminal.wait_for("Show the commit that the board waits for in s5.");
    terminal.click(x + 2, y + 2);
    terminal.wait_for("WAITS FOR  s5");
}

#[test]
fn sc591_a_start_with_an_old_waits_file() {
    let sandbox = project(&["api"], "ask");
    fake_gh(&sandbox);
    let head = feature(&sandbox);
    add_pr(&sandbox, "api", "Login");
    Pull::new(&head, &checks(2, 1)).show(&sandbox);
    let env = [("LOOPNESS_PR_PERIOD", "1")];
    let server = start(&sandbox, &env);
    board_row(&server, "PR 12: 2 of 3 checks");
    success(&sandbox.session(&server, "work/shop", &["--stop"]));
    let file = sandbox.path(&format!("{STATE}/waits.json"));
    let old = read(&file).replace(&head, &"f".repeat(40));
    assert!(old.contains(&"f".repeat(40)), "{old}");
    write(&file, &old);
    // The answer of `gh` comes only after the file `gh/go`.
    let gh = read(&sandbox.path("bin/gh"));
    let go = sandbox.path("gh/go");
    let folder = sandbox.path("").display().to_string();
    let wait = format!(
        "while [ ! -e '{}' ]; do [ -d '{folder}' ] || exit 1; /bin/sleep 0.05; done\n",
        go.display()
    );
    sandbox.fake("gh", &format!("{wait}{gh}"));

    let server = start(&sandbox, &env);

    assert_eq!(
        board_row(&server, " the pull request"),
        "api the pull request 0 min"
    );
    sleep(Duration::from_millis(2500));
    assert!(!board_screen(&server).contains("PR 12"));
    assert!(!read(&file).contains(&"f".repeat(40)), "{}", read(&file));
    write(&go, "");
    board_row(&server, "PR 12: 2 of 3 checks");
}

/// The seconds since 1970, `minutes` minutes and 5 seconds ago.
fn ago(minutes: u64) -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.unwrap().as_secs() - minutes * 60 - 5
}

/// The pane of the CLI of `agent`: a review box has the name of its reviewer too.
fn cli_pane(server: &TmuxServer, agent: &str) -> PaneId {
    let options = ["@loopness-agent", "@loopness-box"];
    let panes = server.tmux.panes("shop", &options).unwrap();
    let pane = panes.into_iter().find(|pane| pane.options == [agent, ""]);
    pane.unwrap_or_else(|| panic!("no pane of {agent}")).id
}

/// The last turn of `agent` ended `minutes` ago, as its hook writes it.
fn idle(server: &TmuxServer, agent: &str, minutes: u64) {
    let pane = cli_pane(server, agent);
    let set = |name: &str, value: &str| server.tmux.set_pane_option(&pane, name, value).unwrap();
    set("@loopness-idle-since", &ago(minutes).to_string());
    set("@loopness-state", "idle");
}

fn busy(server: &TmuxServer, agent: &str) {
    let pane = cli_pane(server, agent);
    let set = server
        .tmux
        .set_pane_option(&pane, "@loopness-state", "busy");
    set.unwrap();
}

/// The session with a board, the panes of `services`, and 1 reviewer for each service.
fn review_session(sandbox: &Sandbox, services: &[&str]) -> TmuxServer {
    let server = start(sandbox, &[]);
    open_reviewers(sandbox, &server, services);
    server
}

fn open_reviewers(sandbox: &Sandbox, server: &TmuxServer, services: &[&str]) {
    for service in services {
        success(&architect(sandbox, server, &["pane", "open", service]));
        let args = ["reviewer", "open", service];
        success(&architect(sandbox, server, &args));
        let lead = format!("codereview-{service}");
        wait_for(&server.tmux, &cli_pane(server, &lead), "agent=codereview");
    }
}

/// The message of a stuck reviewer of `service` after `minutes`.
fn idle_line(service: &str, minutes: u64) -> String {
    format!(
        "REVIEWER IDLE codereview-{service}: idle for {minutes} minutes, and its review is not complete. Services: {service} (idle)."
    )
}

/// The time in which the board reads the panes 2 times or more.
const TWO_READS: Duration = Duration::from_millis(5000);

#[test]
fn sc592_a_stuck_reviewer() {
    let sandbox = project(&["api"], "person");
    let server = review_session(&sandbox, &["api"]);
    idle(&server, "api", 40);
    idle(&server, "codereview-api", 30);

    let line = idle_line("api", 30);
    let message = format!("\x1b[200~{line}\x1b[201~\r");
    until(&line, || to_architect(&sandbox).contains(&message));

    until("the red row", || {
        board_screen(&server).contains("codereview-api  idle for 30 min")
    });
    let screen = board_screen(&server);
    let at = |text: &str| screen.lines().position(|line| line.contains(text));
    let title = at(" WAITS (1)").expect("the title");
    assert_eq!(at("idle for 30 min"), Some(title + 1), "{screen}");
    // Nothing works there: the row has no loader.
    let marks = loader_of(&server, "idle for 30 min");
    assert_eq!(marks.into_iter().collect::<String>(), " ");
    // A new board pane does not send the message again.
    success(&architect(&sandbox, &server, &["board", "pane", "close"]));
    success(&architect(&sandbox, &server, &["board", "pane", "open"]));
    until("the row of the new board", || {
        board_screen(&server).contains("codereview-api  idle for")
    });
    sleep(TWO_READS);
    assert_eq!(to_architect(&sandbox).matches("REVIEWER IDLE").count(), 1);
    let logged = format!("\treviewer idle: {line}\n");
    assert_eq!(
        log(&sandbox).matches(&logged).count(),
        1,
        "{}",
        log(&sandbox)
    );
}

#[test]
fn sc592_two_stuck_reviewers() {
    let sandbox = project(&["api", "web"], "person");
    let server = review_session(&sandbox, &["api", "web"]);
    for service in ["api", "web"] {
        idle(&server, service, 40);
    }
    // 1 tmux command: the board sees the 2 reviewers in the same read.
    let mut command: Vec<String> = Vec::new();
    for lead in ["codereview-api", "codereview-web"] {
        let pane = cli_pane(&server, lead).0;
        for (name, value) in [
            ("@loopness-idle-since", ago(30).to_string()),
            ("@loopness-state", "idle".to_string()),
        ] {
            if !command.is_empty() {
                command.push(";".to_string());
            }
            let set = ["set-option", "-p", "-t", &pane, name, &value];
            command.extend(set.map(str::to_string));
        }
    }
    let command: Vec<&str> = command.iter().map(String::as_str).collect();
    server.raw(&command);

    let (api, web) = (idle_line("api", 30), idle_line("web", 30));
    let message = format!("\x1b[200~{api}\r{web}\x1b[201~\r");
    until("1 message", || to_architect(&sandbox).contains(&message));
    assert_eq!(log(&sandbox).matches("\treviewer idle: ").count(), 2);
}

#[test]
fn sc592_an_error_of_the_board_file() {
    let sandbox = project(&["api"], "person");
    let server = review_session(&sandbox, &["api"]);
    // The board file does not take the message.
    let file = sandbox.path(&format!("{STATE}/board.json"));
    write(&file, "not json\n");
    idle(&server, "api", 40);
    idle(&server, "codereview-api", 30);
    until("the red row", || {
        board_screen(&server).contains("codereview-api  idle for 30 min")
    });
    sleep(TWO_READS);
    assert!(!log(&sandbox).contains("reviewer idle: "));
    let lead = cli_pane(&server, "codereview-api");
    let mark = server.tmux.pane_option(&lead, "@loopness-review-idle-told");
    assert_eq!(mark.unwrap().unwrap_or_default(), "", "no mark stays");
    let waits = loopness::board::waits::load(&sandbox.path(STATE));
    assert_eq!(waits.reviewers[0].told, "", "no message");

    std::fs::remove_file(&file).unwrap();

    until("the message", || {
        to_architect(&sandbox).contains("REVIEWER IDLE")
    });
    sleep(TWO_READS);
    assert_eq!(to_architect(&sandbox).matches("REVIEWER IDLE").count(), 1);
    assert_eq!(log(&sandbox).matches("\treviewer idle: ").count(), 1);
}

#[test]
fn sc593_a_busy_service_and_a_sent_report() {
    let sandbox = project(&["api"], "person");
    let server = review_session(&sandbox, &["api"]);
    busy(&server, "api");
    idle(&server, "codereview-api", 60);
    sleep(TWO_READS);
    assert!(!board_screen(&server).contains("WAITS ("));
    // The turn of the service ended 29 minutes ago.
    idle(&server, "api", 29);
    sleep(TWO_READS);
    assert!(!board_screen(&server).contains("WAITS ("));
    let report = ["send", "architect", "REVIEW COMPLETE — tasks/x/ — SHIP"];
    success(&sandbox.session_as(&server, "work/shop", "codereview-api", &report));
    idle(&server, "api", 60);
    sleep(TWO_READS);
    assert!(!board_screen(&server).contains("WAITS ("));
    assert!(!to_architect(&sandbox).contains("REVIEWER IDLE"));
}

/// Check for the time of 2 reads and more that no reviewer is stuck.
fn not_stuck(sandbox: &Sandbox, server: &TmuxServer, what: &str) {
    sleep(TWO_READS);
    assert!(!board_screen(server).contains("idle for"), "{what}");
    assert!(!to_architect(sandbox).contains("REVIEWER IDLE"), "{what}");
}

#[test]
fn sc638_the_wait_costs_no_idle_time() {
    let sandbox = project(&["api"], "person");
    sandbox.link("sleep");
    let set = ["service", "set", "api", "--tests", UNTIL_GO];
    success(&sandbox.loopness("work/shop", &set));
    sandbox.add_config("shop", "[reviewers]\nidle_minutes = 1\ngate_limit = 1\n");
    let server = review_session(&sandbox, &["api"]);
    let first = sandbox.start_gate("work/shop", &[("GO", "first")], &["api"]);
    until("the first gate", || sandbox.starts("shop") == 1);
    let env = [
        ("LOOPNESS_AGENT", "codereview-api"),
        ("LOOPNESS_TMUX_SOCKET", server.name.as_str()),
        ("LOOPNESS_TMUX_CONFIG", "/dev/null"),
    ];
    let mut own = sandbox.start_gate("work/shop", &env, &["api"]);
    assert!(own.line().contains("waits for a free place"));
    let lead = cli_pane(&server, "codereview-api");
    let waited = || {
        let value = server.tmux.pane_option(&lead, "@loopness-gate-waited");
        value.unwrap().unwrap_or_default()
    };
    until("the time of the wait", || !waited().is_empty());

    // The reviewer waits for its gate, and its last turn ended long ago.
    idle(&server, "api", 40);
    idle(&server, "codereview-api", 30);

    not_stuck(&sandbox, &server, "the gate waits");
    write(&sandbox.path("work/shop/first"), "");
    assert_eq!(first.end().0, 0);
    until("the gate of the reviewer", || sandbox.starts("shop") == 2);
    // The idle time starts again at the end of the wait.
    not_stuck(&sandbox, &server, "the gate runs");
    let end = waited();
    sleep(Duration::from_secs(2));
    assert_eq!(waited(), end, "no time after the wait");
    let set = |value: u64| {
        let value = value.to_string();
        let set = server
            .tmux
            .set_pane_option(&lead, "@loopness-gate-waited", &value);
        set.unwrap();
    };
    set(ago(2));
    let line = idle_line("api", 2);
    until(&line, || to_architect(&sandbox).contains(&line));
    write(&sandbox.path("work/shop/go"), "");
    assert_eq!(own.end().0, 0);
}

fn new_board(sandbox: &Sandbox, server: &TmuxServer, between: impl FnOnce()) {
    success(&architect(sandbox, server, &["board", "pane", "close"]));
    between();
    success(&architect(sandbox, server, &["board", "pane", "open"]));
    until("the new board", || {
        board_screen(server).contains("codereview")
    });
}

#[test]
fn sc593_the_pane_of_a_service_closes() {
    let sandbox = project(&["api"], "person");
    let server = review_session(&sandbox, &["api"]);
    // The turn of `api` ended 5 minutes ago. The reviewer waits for 60 minutes.
    idle(&server, "api", 5);
    idle(&server, "codereview-api", 60);
    not_stuck(&sandbox, &server, "the turn ended 5 minutes ago");
    server.raw(&["kill-pane", "-t", &cli_pane(&server, "api").0]);
    not_stuck(&sandbox, &server, "then the pane closed");
    new_board(&sandbox, &server, || {});
    not_stuck(&sandbox, &server, "a new board");
}

#[test]
fn sc593_the_pane_of_a_service_closes_in_a_turn() {
    let sandbox = project(&["api", "web"], "person");
    let server = review_session(&sandbox, &["api", "web"]);
    for service in ["api", "web"] {
        busy(&server, service);
        idle(&server, &format!("codereview-{service}"), 60);
    }
    not_stuck(&sandbox, &server, "the services work");
    // The board sees that the pane of `api` closes. The pane of `web` closes while no board runs.
    server.raw(&["kill-pane", "-t", &cli_pane(&server, "api").0]);
    not_stuck(&sandbox, &server, "the pane of api closed");
    let web = cli_pane(&server, "web");
    new_board(&sandbox, &server, || {
        server.raw(&["kill-pane", "-t", &web.0]);
    });
    not_stuck(&sandbox, &server, "the pane of web closed");
}

#[test]
fn sc592_an_error_of_the_mark() {
    let sandbox = project(&["api"], "person");
    let server = review_session(&sandbox, &["api"]);
    let real = loopness::detect::program::find("tmux").expect("tmux");
    let told = "@loopness-review-idle-told";
    sandbox.fake(
        "tmux",
        &format!(
            "case \"$*\" in *'set-option '*' {told} '*) echo 'no mark' >&2; exit 1 ;; esac\nexec '{}' \"$@\"",
            real.display()
        ),
    );
    idle(&server, "api", 40);
    idle(&server, "codereview-api", 30);
    // With no mark, the board does not send the message: else each read sends it again.
    until("the red row", || {
        board_screen(&server).contains("codereview-api  idle for 30 min")
    });
    let waits = || loopness::board::waits::load(&sandbox.path(STATE));
    let wait = waits().reviewers[0].clone();
    assert_eq!(wait.told, "", "the Architect got no message");
    sleep(TWO_READS);
    assert!(!to_architect(&sandbox).contains("REVIEWER IDLE"));
    // The message waits for its mark: no read adds a second one.
    assert_eq!(saved(&sandbox).messages.len(), 1);

    sandbox.link("tmux");
    until("the message", || {
        to_architect(&sandbox).contains("REVIEWER IDLE")
    });
    until("the time of the message", || {
        !waits().reviewers[0].told.is_empty()
    });
    sleep(TWO_READS);
    assert_eq!(to_architect(&sandbox).matches("REVIEWER IDLE").count(), 1);
}

/// The board process ends hard while it waits for the lock of the board file: no mark is in the pane, so
/// the next board sends the message.
#[test]
fn sc592_a_board_that_ends_before_the_message() {
    let sandbox = project(&["api"], "person");
    let server = review_session(&sandbox, &["api"]);
    let lock = take(&sandbox, "board.lock");
    idle(&server, "api", 40);
    idle(&server, "codereview-api", 30);
    sleep(TWO_READS);
    let board = pane(&server, "@loopness-board", "1");
    let value = |format: &str| server.raw(&["display", "-p", "-t", &board.0, format]);
    let pid = value("#{pane_pid}");
    let kill = process::status(Command::new("kill").args(["-9", pid.trim()]));
    assert!(kill.unwrap().success());
    until("the end of the board", || value("#{pane_dead}") == "1");
    drop(lock);

    success(&architect(&sandbox, &server, &["board", "pane", "open"]));

    until("the message", || pastes(&sandbox, "REVIEWER IDLE") == 1);
    sleep(TWO_READS);
    assert_eq!(pastes(&sandbox, "REVIEWER IDLE"), 1);
}

#[test]
fn sc594_a_second_idle_period_and_the_key() {
    let sandbox = project(&["api"], "person");
    let server = review_session(&sandbox, &["api"]);
    let count = || to_architect(&sandbox).matches("REVIEWER IDLE").count();
    let row = |shows: bool, what: &str| {
        until(what, || board_screen(&server).contains("idle for") == shows);
    };
    idle(&server, "api", 40);
    idle(&server, "codereview-api", 31);
    until("the first message", || count() == 1);
    row(true, "the row");

    busy(&server, "codereview-api");
    row(false, "a row that goes");
    // The time of the message is before the new idle period. The test moves it, not the clock.
    let lead = cli_pane(&server, "codereview-api");
    let told = "@loopness-review-idle-told";
    assert!(server.tmux.pane_option(&lead, told).unwrap().is_some());
    let before = ago(33).to_string();
    server.tmux.set_pane_option(&lead, told, &before).unwrap();
    idle(&server, "codereview-api", 32);
    until("the second message", || count() == 2);
    let line = idle_line("api", 32);
    assert!(to_architect(&sandbox).contains(&line));
    row(true, "the second row");

    // The board reads the key while it runs.
    let config = read(&sandbox.path(CONFIG));
    let key = |minutes: u64| {
        let text = format!("{config}\n[reviewers]\nidle_minutes = {minutes}\n");
        write(&sandbox.path(CONFIG), &text);
    };
    key(0);
    row(false, "no row with 0");
    busy(&server, "codereview-api");
    server.tmux.set_pane_option(&lead, told, "").unwrap();
    idle(&server, "api", 6);
    idle(&server, "codereview-api", 6);
    sleep(TWO_READS);
    assert_eq!(count(), 2, "no message with 0");
    key(5);
    until("the message after 5 minutes", || {
        to_architect(&sandbox).contains(&idle_line("api", 6))
    });
}

#[test]
fn sc596_a_click_on_a_stuck_reviewer() {
    let sandbox = project(&["api"], "person");
    let server = review_session(&sandbox, &["api"]);
    idle(&server, "api", 40);
    idle(&server, "codereview-api", 34);
    let terminal = Terminal::attach(&server, "shop", 200, 50);
    terminal.settled(&server, "shop");
    let row = "codereview-api  idle for 3";
    terminal.wait_for(row);
    let window = || server.raw(&["display", "-p", "-t", "=shop:", "#{window_name}"]);
    assert_eq!(window(), "agents");

    terminal.click_text(row, "idle for");

    terminal.wait_for("The reviewer codereview-api is idle, and its review is not complete.");
    terminal.wait_for("api (idle)");
    terminal.wait_for("Message to the Architect: ");
    // The reviewer works again: the popup stays until Close.
    busy(&server, "codereview-api");
    terminal.wait_for("The wait ended.");
    terminal.click_text(" Close ", "Close");
    terminal.wait_gone("The wait ended.");
    assert_eq!(window(), "agents");

    idle(&server, "codereview-api", 34);
    terminal.click_text(row, "idle for");
    terminal.click_text(" Go to the pane ", "Go to the pane");
    until("the hidden window", || window() == "codereview-api");
    terminal.wait_for("agent=codereview-api");

    // The pane of the reviewer goes while the popup is open.
    server.raw(&["select-window", "-t", "=shop:agents"]);
    terminal.click_text(row, "idle for");
    terminal.wait_for("Go to the pane");
    let lead = cli_pane(&server, "codereview-api");
    server.raw(&["kill-pane", "-t", &lead.0]);
    terminal.keys(&["g"]);
    terminal.wait_for("codereview-api: `codereview-api` has no pane.");
}

/// The text of a person in the input line of the Architect: the board can type nothing.
fn draft(server: &TmuxServer, text: &str) {
    let architect = cli_pane(server, "architect");
    server.raw(&["send-keys", "-t", &architect.0, "-l", text]);
    wait_for(&server.tmux, &architect, &format!("❯ {text}"));
}

/// The person submits the draft: the input line is empty.
fn submit_draft(server: &TmuxServer) {
    let architect = cli_pane(server, "architect");
    server.raw(&["send-keys", "-t", &architect.0, "Enter"]);
}

/// The number of the lines of the loop log that end with `text`.
fn logged(sandbox: &Sandbox, text: &str) -> usize {
    let log = log(sandbox);
    let ends = |line: &&str| line.split_once('\t').is_some_and(|(_, line)| line == text);
    log.lines().filter(ends).count()
}

/// Wait until the first refusal of the message `line` is in the loop log.
fn waits_for(sandbox: &Sandbox, line: &str, cause: &str) {
    let refused = format!("board → architect: {line} (NOT sent: {cause})");
    until(&refused, || logged(sandbox, &refused) == 1);
}

/// The time of 2 tries of the board and more.
const TWO_TRIES: Duration = Duration::from_secs(12);
const DRAFT: &str = "the input line has text";
const PASSED: &str = "CHECKS PASSED api: pull request 12, 1 checks. Board item B1.";

#[test]
fn sc598_a_draft_in_the_input_line() {
    let (sandbox, server, head) = watched("120");
    draft(&server, "hello");
    Pull::new(&head, &[("tests", "pass")]).show(&sandbox);
    waits_for(&sandbox, PASSED, DRAFT);
    sleep(TWO_TRIES);
    assert_eq!(to_architect(&sandbox), "hello", "the draft stays alone");

    submit_draft(&server);
    let start = Instant::now();

    let message = format!("hello\r\x1b[200~{PASSED}\x1b[201~\r");
    until(PASSED, || to_architect(&sandbox) == message);
    assert!(start.elapsed() <= Duration::from_secs(10));
    sleep(TWO_TRIES);
    assert_eq!(to_architect(&sandbox), message, "1 time");
}

/// The number of the pastes of `line` to the Architect.
fn pastes(sandbox: &Sandbox, line: &str) -> usize {
    to_architect(sandbox).matches(line).count()
}

/// Take the lock `file` of the state folder, as a different command does. The board also takes these locks:
/// a write into its lock file is not a lock, because the board removes the file.
fn take(sandbox: &Sandbox, file: &str) -> LockFile {
    let path = sandbox.path(&format!("{STATE}/{file}"));
    let wait = Duration::from_secs(20);
    LockFile::take(&path, wait, Duration::from_secs(60), "the board").unwrap()
}

/// Longer than the wait for the lock of the board file (10 seconds), and shorter than the age of a lock
/// that a command left (30 seconds).
const NO_WRITE: Duration = Duration::from_secs(15);

/// A stopped command left the lock of the board file: no write gets into the file. The board types
/// nothing, because it cannot keep the result.
#[test]
fn sc598_a_board_file_that_takes_no_write() {
    let (sandbox, server, head) = watched("120");
    draft(&server, "hello");
    Pull::new(&head, &[("tests", "pass")]).show(&sandbox);
    waits_for(&sandbox, PASSED, DRAFT);
    // With the lock of the messages, no try of the board is between its write and its paste.
    let no_try = take(&sandbox, "send.lock");
    let lock = take(&sandbox, "board.lock");
    submit_draft(&server);
    drop(no_try);

    sleep(NO_WRITE);

    assert_eq!(to_architect(&sandbox), "hello\r");
    drop(lock);
    arrives(&sandbox, PASSED);
}

/// Each Enter that loopness types from now on waits until the file `go` exists.
fn hold_enter(sandbox: &Sandbox, go: &Path) {
    let real = loopness::detect::program::find("tmux").expect("tmux");
    let (go, real) = (go.display(), real.display());
    // The program ends when the sandbox is gone.
    let body = format!(
        "case \"$*\" in *'send-keys '*' Enter')\n\
         while [ ! -e '{go}' ]; do [ -e \"$0\" ] || exit 1; /bin/sleep 0.05; done ;;\n\
         esac\nexec '{real}' \"$@\""
    );
    sandbox.fake("tmux", &body);
}

/// The board file takes no write after the paste: the board keeps the result, and it does not type the
/// message again.
#[test]
fn sc598_a_result_that_the_board_file_does_not_take() {
    let (sandbox, server, head) = watched("120");
    draft(&server, "hello");
    Pull::new(&head, &[("tests", "pass")]).show(&sandbox);
    waits_for(&sandbox, PASSED, DRAFT);
    // With the lock of the messages, no try of the board runs.
    let no_try = take(&sandbox, "send.lock");
    let first = saved(&sandbox).messages[0].tried.clone();
    let go = sandbox.path("go");
    hold_enter(&sandbox, &go);
    submit_draft(&server);
    drop(no_try);
    until("the paste", || pastes(&sandbox, PASSED) == 1);
    // The result comes after the Enter, and the Enter waits for `go`.
    let lock = take(&sandbox, "board.lock");
    write(&go, "");

    sleep(NO_WRITE);

    let messages = saved(&sandbox).messages;
    assert_eq!(messages[0].end, None, "the file did not take the result");
    // The file has the time of this try, from before the paste. The try before it was 5 seconds earlier.
    let tried = |stamp: &str| loopness::messaging::log::parse_stamp(stamp).unwrap();
    let (first, this) = (tried(&first), tried(&messages[0].tried));
    assert!(this > first, "{this}: {first}");
    assert_eq!(pastes(&sandbox, PASSED), 1);
    drop(lock);
    until("the end", || {
        let messages = saved(&sandbox).messages;
        messages.iter().all(|message| message.end.is_some())
    });
    arrives(&sandbox, PASSED);
}

/// The paste of `lines` in 1 message, with 1 Enter.
fn pasted(lines: &[&str]) -> String {
    format!("\x1b[200~{}\x1b[201~\r", lines.join("\r"))
}

/// The board finds a new commit of `api`: the result is the text of its message `COMMITTED`.
fn committed(sandbox: &Sandbox, server: &TmuxServer, name: &str) -> String {
    board(sandbox, &["add", "api", name, "-s", "ship"]);
    write(&sandbox.path(&format!("{API}/{name}.txt")), name);
    sandbox.git(API, &["add", "-A"]);
    sandbox.git(API, &["commit", "--quiet", "-m", name]);
    success(&architect(sandbox, server, &["board", "check"]));
    let short = git(sandbox, API, &["rev-parse", "--short=7", "HEAD"]);
    let id = saved(sandbox).items.last().unwrap().id.clone();
    format!("COMMITTED api: {short} {name}. Board item {id} is done.")
}

/// The message of `committed` waits with the cause `cause`.
fn commit_waits(sandbox: &Sandbox, server: &TmuxServer, name: &str, cause: &str) -> String {
    let line = committed(sandbox, server, name);
    waits_for(sandbox, &line, cause);
    line
}

/// Wait until the Architect got `line` 1 time, after 2 tries more too.
fn arrives(sandbox: &Sandbox, line: &str) {
    let message = pasted(&[line]);
    until(line, || to_architect(sandbox).contains(&message));
    sleep(Duration::from_secs(6));
    assert_eq!(to_architect(sandbox).matches(line).count(), 1);
    assert_eq!(logged(sandbox, &format!("board → architect: {line}")), 1);
}

#[test]
fn sc599_a_pane_that_is_not_ready() {
    let sandbox = project(&["api"], "person");
    let folder = "work/shop/.loopness/the-architect";
    let question = sandbox.path(&format!("{folder}/.fake-dialog"));
    write(&question, "");
    let server = start(&sandbox, &[]);
    let first = cli_pane(&server, "architect");
    wait_for(&server.tmux, &first, "enter to confirm");

    // A question waits for a person.
    let line = commit_waits(&sandbox, &server, "one", "the pane waits for a person");
    assert_eq!(to_architect(&sandbox), "");
    // The new program in the pane asks nothing.
    std::fs::remove_file(&question).unwrap();
    server.raw(&["respawn-pane", "-k", "-t", &first.0]);
    arrives(&sandbox, &line);

    // The CLI ended. The new one shows its input line 1 second after its start: no text goes to it
    // before that.
    write(
        &sandbox.path("work/shop/.loopness/the-architect/.fake-late"),
        "",
    );
    server.raw(&["send-keys", "-t", &first.0, "C-d"]);
    until("the end of the CLI", || {
        server.raw(&["display", "-p", "-t", &first.0, "#{pane_dead}"]) == "1"
    });
    let line = commit_waits(&sandbox, &server, "two", "the CLI of the pane ended");
    success(&architect(
        &sandbox,
        &server,
        &["pane", "open", "architect"],
    ));
    arrives(&sandbox, &line);

    // No pane of the Architect. The window has a different agent pane.
    success(&architect(&sandbox, &server, &["pane", "open", "api"]));
    server.raw(&["kill-pane", "-t", &cli_pane(&server, "architect").0]);
    let line = commit_waits(&sandbox, &server, "three", "no pane");
    success(&architect(
        &sandbox,
        &server,
        &["pane", "open", "architect"],
    ));
    arrives(&sandbox, &line);
}

#[test]
fn sc599_a_cli_that_shows_no_input_line() {
    let sandbox = project(&["api"], "person");
    let quiet = sandbox.path("work/shop/.loopness/the-architect/.fake-quiet");
    write(&quiet, "");
    let server = start(&sandbox, &[]);
    let line = commit_waits(&sandbox, &server, "one", "the pane shows no input line");
    assert_eq!(to_architect(&sandbox), "");

    // The person types and submits a text: then the input line shows.
    draft(&server, "hello");
    submit_draft(&server);

    arrives(&sandbox, &line);
}

/// A session with a `settle_ms` of 8 seconds for the CLI of the Architect.
fn settles() -> (Sandbox, TmuxServer) {
    let sandbox = project(&["api"], "person");
    let catalog = sandbox.path("home/.config/loopness/clis.toml");
    let screen = "[clis.screen]\ninput = \"box\"\nprompt_mark = \"❯\"\nsettle_ms = 8000\n";
    write(&catalog, &format!("{}{screen}", read(&catalog)));
    let server = start(&sandbox, &[]);
    (sandbox, server)
}

/// `settle_ms` is only for a try after a refusal.
#[test]
fn sc599_the_first_try_has_no_settle_time() {
    let (sandbox, server) = settles();
    wait_for(&server.tmux, &cli_pane(&server, "architect"), "❯");
    let start = Instant::now();

    let line = committed(&sandbox, &server, "one");

    until(&line, || pastes(&sandbox, &line) == 1);
    let time = start.elapsed();
    assert!(time < Duration::from_secs(8), "{time:?}");
}

/// The input line of a CLI that starts can show before its question: after a refusal, the board looks
/// again after `settle_ms`.
#[test]
fn sc599_a_pane_that_changes_in_the_settle_time() {
    let (sandbox, server) = settles();
    draft(&server, "hello");
    let line = commit_waits(&sandbox, &server, "one", DRAFT);

    // The next try starts in 6 seconds or less, and it looks again 8 seconds after its start. The
    // pane is not ready at that time.
    submit_draft(&server);
    sleep(Duration::from_millis(6000));
    draft(&server, "more");
    sleep(Duration::from_secs(9));
    assert_eq!(to_architect(&sandbox), "hello\rmore");

    submit_draft(&server);
    arrives(&sandbox, &line);
}

/// A message that waits, and then it is not true any more.
#[test]
fn sc600_a_merge_while_the_message_waits() {
    let (sandbox, mut pull) = mergeable("trunk");
    let server = start(&sandbox, &[("LOOPNESS_PR_PERIOD", "1")]);
    let passed = "CHECKS PASSED api: pull request 12, 2 checks. Board item B1.";
    arrives(&sandbox, passed);
    draft(&server, "hello");
    person_merges(&sandbox, &mut pull);
    let line = "MERGED api: pull request 12, not by the loop. Board item B1.";
    waits_for(&sandbox, line, DRAFT);

    success(&merge(&sandbox));

    let dropped = format!("message dropped: {line} (the task B1 is done)");
    until(&dropped, || logged(&sandbox, &dropped) == 1);
    submit_draft(&server);
    sleep(TWO_TRIES);
    assert!(!to_architect(&sandbox).contains("MERGED"));
    assert_eq!(logged(&sandbox, &dropped), 1);
    assert_eq!(saved(&sandbox).messages.len(), 1, "the end, for a popup");
}

#[test]
fn sc600_a_new_head_commit_while_the_message_waits() {
    let (sandbox, server, head) = watched("120");
    draft(&server, "hello");
    Pull::new(&head, &[("tests", "pass")]).show(&sandbox);
    waits_for(&sandbox, PASSED, DRAFT);

    write(&sandbox.path(&format!("{API}/more.txt")), "more");
    sandbox.git(API, &["add", "-A"]);
    sandbox.git(API, &["commit", "--quiet", "-m", "more"]);
    let head = git(&sandbox, API, &["rev-parse", "HEAD"]);
    Pull::new(&head, &[("tests", "pending")]).show(&sandbox);

    let dropped = format!("message dropped: {PASSED} (the pull request has a new head commit)");
    until(&dropped, || logged(&sandbox, &dropped) == 1);
    submit_draft(&server);
    sleep(TWO_TRIES);
    assert_eq!(to_architect(&sandbox), "hello\r");
}

/// At the next try, the input line is empty, and the 1 message is not true any more: the CLI of the
/// Architect gets no paste and no Enter.
#[test]
fn sc600_a_try_with_only_a_dropped_message() {
    let (sandbox, server, head) = watched("120");
    draft(&server, "hello");
    Pull::new(&head, &[("tests", "pass")]).show(&sandbox);
    waits_for(&sandbox, PASSED, DRAFT);
    // The lock of the messages holds the next try until the 2 changes are complete.
    let lock = sandbox.path(&format!("{STATE}/send.lock"));
    until("the lock", || std::fs::File::create_new(&lock).is_ok());
    submit_draft(&server);
    until("the submit", || to_architect(&sandbox) == "hello\r");
    board(&sandbox, &["set", "B1", "done"]);
    std::fs::remove_file(&lock).unwrap();

    let dropped = format!("message dropped: {PASSED} (the task B1 is done)");
    until(&dropped, || logged(&sandbox, &dropped) == 1);

    sleep(TWO_TRIES);
    assert_eq!(to_architect(&sandbox), "hello\r");
}

/// B2 goes into the same pull request while the message for B1 waits, and then B1 ends: the message is
/// still true for B2.
#[test]
fn sc600_a_second_task_after_the_event() {
    let (sandbox, server, head) = watched("120");
    draft(&server, "hello");
    Pull::new(&head, &[("tests", "pass")]).show(&sandbox);
    waits_for(&sandbox, PASSED, DRAFT);
    add_pr(&sandbox, "api", "Second");
    until("the pull request of B2", || {
        saved(&sandbox).items[1].pull.is_some()
    });
    board(&sandbox, &["set", "B1", "done"]);
    until("the board with no B1", || {
        !board_screen(&server).contains("Login")
    });
    let terminal = Terminal::attach(&server, "shop", 200, 50);
    terminal.settled(&server, "shop");
    terminal.click_text("PR 12: passed", "passed");
    terminal.wait_for("B2 Second");
    sleep(TWO_TRIES);
    terminal.wait_for("The checks of pull request 12 passed. The message CHECKS PASSED waits for");

    submit_draft(&server);

    let line = "CHECKS PASSED api: pull request 12, 1 checks. Board items B1, B2.";
    arrives(&sandbox, line);
    terminal.wait_for("The Architect got CHECKS PASSED.");
    assert!(!log(&sandbox).contains("message dropped: "));
}

/// The message goes with its last task. When the task comes back with the same head commit, the message
/// comes again.
#[test]
fn sc600_a_task_that_comes_back() {
    let (sandbox, server, head) = watched("120");
    draft(&server, "hello");
    Pull::new(&head, &[("tests", "pass")]).show(&sandbox);
    waits_for(&sandbox, PASSED, DRAFT);
    board(&sandbox, &["set", "B1", "review"]);
    let dropped = format!("message dropped: {PASSED} (the task B1 is review)");
    until(&dropped, || logged(&sandbox, &dropped) == 1);

    submit_draft(&server);
    board(&sandbox, &["set", "B1", "ship"]);
    board(&sandbox, &["set", "B1", "pr"]);

    arrives(&sandbox, PASSED);
}

#[test]
fn sc600_a_reviewer_that_works_again_or_closes() {
    let sandbox = project(&["api", "web"], "person");
    let server = review_session(&sandbox, &["api", "web"]);
    draft(&server, "hello");
    for service in ["api", "web"] {
        idle(&server, service, 40);
        idle(&server, &format!("codereview-{service}"), 30);
        waits_for(&sandbox, &idle_line(service, 30), DRAFT);
    }

    busy(&server, "codereview-api");
    let web = cli_pane(&server, "codereview-web");
    server.raw(&["kill-pane", "-t", &web.0]);

    for service in ["api", "web"] {
        let dropped = format!(
            "message dropped: {} (codereview-{service} is not idle now, or it is closed)",
            idle_line(service, 30)
        );
        until(&dropped, || logged(&sandbox, &dropped) == 1);
    }
    submit_draft(&server);
    sleep(TWO_TRIES);
    assert!(!to_architect(&sandbox).contains("REVIEWER IDLE"));
}

#[test]
fn sc601_two_messages_in_their_order() {
    let sandbox = project(&["api", "web"], "ask");
    fake_gh(&sandbox);
    let head = feature(&sandbox);
    add_pr(&sandbox, "api", "Login");
    let server = start(&sandbox, &[("LOOPNESS_PR_PERIOD", "1")]);
    open_reviewers(&sandbox, &server, &["web"]);
    draft(&server, "hello");
    Pull::new(&head, &[("tests", "pass")]).show(&sandbox);
    waits_for(&sandbox, PASSED, DRAFT);
    idle(&server, "web", 40);
    idle(&server, "codereview-web", 30);
    let first = idle_line("web", 30);
    waits_for(&sandbox, &first, DRAFT);
    sleep(TWO_TRIES);

    // The idle time of the message is the time of the delivery.
    idle(&server, "codereview-web", 34);
    submit_draft(&server);

    let line = idle_line("web", 34);
    let message = format!("hello\r{}", pasted(&[PASSED, &line]));
    until("1 message", || to_architect(&sandbox) == message);
    let ends = [PASSED, &line].map(|line| format!("board → architect: {line}"));
    until("the ends", || {
        ends.iter().all(|end| logged(&sandbox, end) == 1)
    });
    // 1 line for each first refusal, and 1 for each end.
    assert_eq!(log(&sandbox).matches("board → architect: ").count(), 4);
}

#[test]
fn sc602_a_stop_and_a_start() {
    let (sandbox, server, head) = watched("120");
    draft(&server, "hello");
    Pull::new(&head, &[("tests", "pass")]).show(&sandbox);
    waits_for(&sandbox, PASSED, DRAFT);

    success(&sandbox.session_as(&server, "work/shop", "", &["--stop"]));
    assert_eq!(to_architect(&sandbox), "hello");
    let loopness = Path::new(env!("CARGO_BIN_EXE_loopness"));
    start_on(&server, &sandbox, loopness, &[("LOOPNESS_PR_PERIOD", "1")]);

    arrives(&sandbox, PASSED);
}

#[test]
fn sc603_a_cli_that_does_not_submit() {
    let (sandbox, server, head) = watched("120");
    write(
        &sandbox.path("work/shop/.loopness/the-architect/.fake-stuck"),
        "",
    );
    let architect = cli_pane(&server, "architect");
    wait_for(&server.tmux, &architect, "❯");
    Pull::new(&head, &[("tests", "pass")]).show(&sandbox);

    let line = format!("board → architect: {PASSED} (NOT submitted)");
    until(&line, || logged(&sandbox, &line) == 1);

    sleep(TWO_TRIES);
    let message = format!("\x1b[200~{PASSED}\x1b[201~\r\r\r");
    assert_eq!(to_architect(&sandbox), message, "1 paste and 3 Enter");
    // The popup of the pull request needs the end: the Architect did not get the message.
    let messages = saved(&sandbox).messages;
    assert_eq!(messages.len(), 1);
    let stays = loopness::board::messages::End::Stays;
    assert_eq!(messages[0].end, Some(stays));
}

#[test]
fn sc604_the_row_and_the_live_popup() {
    let (sandbox, server, head) = watched("120");
    draft(&server, "hello");
    Pull::new(&head, &[("tests", "pass")]).show(&sandbox);
    let row = "architect  1 message waits";
    let terminal = Terminal::attach(&server, "shop", 200, 50);
    terminal.settled(&server, "shop");
    terminal.wait_for(row);
    let marks = loader_of(&server, "1 message waits");
    assert!(marks.len() > 1, "the loader moves: {marks:?}");

    terminal.click_text(row, "message");
    for text in [
        "WAITS FOR  architect",
        "The board has 1 message for the Architect, and it cannot type it.",
        "Cause:   the input line has text",
        "Last try: ",
        PASSED,
        "Next: submit or delete the text in the input line of the Architect.",
        "The board tries again each 5 seconds.",
    ] {
        terminal.wait_for(text);
    }
    terminal.click_text(" Go to the pane ", "Go to the pane");
    terminal.wait_gone("Go to the pane");
    until("the pane of the Architect", || {
        server.raw(&["display", "-p", "-t", "=shop:", "#{pane_id}"])
            == cli_pane(&server, "architect").0
    });

    // The Architect gets the message while the popup is open: the popup stays until Close.
    terminal.click_text(row, "message");
    terminal.wait_for("Next: submit or delete");
    submit_draft(&server);
    terminal.wait_for("The wait ended.");
    terminal.wait_for("The Architect got the message.");
    until("no row", || {
        !board_screen(&server).contains("message waits")
    });
    sleep(Duration::from_millis(1500));
    assert!(!terminal.screen().contains("Next: "));
    terminal.click_text(" Close ", "Close");
    terminal.wait_gone("The wait ended.");
}

#[test]
fn sc604_the_live_popup_of_a_pull_request() {
    let (sandbox, server, head) = watched("120");
    draft(&server, "hello");
    Pull::new(&head, &[("tests", "pass")]).show(&sandbox);
    waits_for(&sandbox, PASSED, DRAFT);
    let terminal = Terminal::attach(&server, "shop", 200, 50);
    terminal.settled(&server, "shop");

    terminal.click_text("PR 12: passed", "passed");

    terminal.wait_for("The checks of pull request 12 passed. The message CHECKS PASSED waits for");
    submit_draft(&server);
    terminal.wait_for("The Architect got CHECKS PASSED.");
    assert!(to_architect(&sandbox).contains(&pasted(&[PASSED])));
}

#[test]
fn sc604_no_pane_of_an_agent() {
    let sandbox = project(&["api"], "person");
    let server = start(&sandbox, &[]);
    server.raw(&["kill-pane", "-t", &cli_pane(&server, "architect").0]);
    let line = commit_waits(&sandbox, &server, "one", "no pane");
    let row = "architect  1 message waits";
    until("the row", || board_screen(&server).contains(row));
    let terminal = Terminal::attach(&server, "shop", 200, 50);
    terminal.click_text(row, "message");
    terminal.wait_for("Cause:   no pane");
    terminal.wait_for(
        "Next: run `loopness --stop`, then `loopness`: the start restores the Architect.",
    );

    success(&sandbox.session_as(&server, "work/shop", "", &["--stop"]));
    let loopness = Path::new(env!("CARGO_BIN_EXE_loopness"));
    start_on(&server, &sandbox, loopness, &[]);

    cli_pane(&server, "architect");
    arrives(&sandbox, &line);
}

/// The programs that a board with no message starts in 10 seconds. The numbers are from a run of this
/// test on version 0.7.0.
#[test]
fn sc605_no_message_and_no_cost() {
    let sandbox = project(&["api"], "ask");
    for name in ["gh", "git", "tmux", "stty"] {
        let real = loopness::detect::program::find(name).expect(name);
        sandbox.recorder(name, &format!("exec '{}' \"$@\"", real.display()));
    }
    let _server = start(&sandbox, &[]);
    sleep(Duration::from_secs(6));

    let calls = count_calls(&sandbox);

    assert_eq!(calls[0], Vec::<String>::new(), "gh");
    assert_eq!(calls[1], Vec::<String>::new(), "git");
    // 5 passes of the board with 4 calls each, and 4 rounds of the watcher of the workspace with 4
    // calls each: 36. 1 pass and 1 round more can be in the 10 seconds. No call reads a screen.
    let kinds: std::collections::BTreeSet<&str> = calls[2]
        .iter()
        .filter_map(|call| call.split_whitespace().nth(5))
        .collect();
    let known = ["display-message", "list-panes", "show-options"];
    assert_eq!(kinds.into_iter().collect::<Vec<_>>(), known);
    assert!(calls[2].len() <= 44, "{:#?}", calls[2]);
    assert!(calls[3].len() <= 6, "{:#?}", calls[3]);
}

/// The dialog that comes after the text, in the place of the input line.
const ASK: &str = "\x1b[2J\x1b[HDo you want to proceed?\nesc to cancel\nDIALOG SHOWN\n";

/// A dialog comes after the text of a ship dispatch, and after a message of the board. The report
/// of a reviewer is in `tests/reviewers.rs`.
#[test]
fn sc650_what_follows_a_message_with_no_enter() {
    let sandbox = project(&["api"], "ask");
    board(&sandbox, &["add", "api", "Login", "-s", "ship"]);
    let server = send_session(&sandbox);
    write(&sandbox.path(&format!("{API}/.fake-ask")), ASK);
    let api = pane(&server, "@loopness-agent", "api").0;
    let paste = |pane: &str| format!("*'send-keys -t {pane} -l '*");
    sandbox.tmux_shows_after(&paste(&api), &api, "DIALOG SHOWN");

    let output = architect(&sandbox, &server, &["send", "api", "/shiploop tasks/x/"]);

    assert_eq!(code(&output).0, 3, "{}", code(&output).1);
    let typed = "\x1b[200~/shiploop tasks/x/\x1b[201~";
    assert_eq!(input(&sandbox, API), typed);
    assert_eq!(statuses(&sandbox), [Status::Ship]);

    let (sandbox, server, head) = watched("120");
    let folder = "work/shop/.loopness/the-architect";
    write(&sandbox.path(&format!("{folder}/.fake-ask")), ASK);
    let architect = cli_pane(&server, "architect");
    wait_for(&server.tmux, &architect, "❯");
    sandbox.tmux_shows_after(&paste(&architect.0), &architect.0, "DIALOG SHOWN");
    Pull::new(&head, &[("tests", "pass")]).show(&sandbox);

    let line = format!("board → architect: {PASSED} (NOT submitted)");
    until(&line, || logged(&sandbox, &line) == 1);

    sleep(TWO_TRIES);
    assert_eq!(
        to_architect(&sandbox),
        format!("\x1b[200~{PASSED}\x1b[201~")
    );
    // The popup of the pull request reads this end: "its CLI did not take it".
    let ends: Vec<_> = saved(&sandbox).messages.iter().map(|m| m.end).collect();
    assert_eq!(ends, [Some(loopness::board::messages::End::Stays)]);
}
