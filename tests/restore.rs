//! The scenarios SC525 to SC535 of `docs/scenarios/workspace.md`: the restore of the reviewers.
//! They need tmux 3.2 or newer.
#![cfg(unix)]

mod common;

use common::{Sandbox, TmuxServer, profile_variable, read, wait_for, write};
use loopness::mux::{Mux, PaneId};
use loopness::process;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CODEREVIEW: &str = "work/shop/.loopness/codereview";
const CONFIG: &str = "work/shop/.loopness/loopness.toml";
const WORKSPACE: &str = "work/shop/.loopness/state/workspace.json";
/// The message of the runner to a part that worked at the stop.
const CONTINUE: &str =
    "REVIEW RESTORED — continue your part. The session stopped and started again.";
/// The tests command of the gate: it notes each start in `gate-runs`, and it waits while the file
/// `wait` exists. A start while the run before still works gives the line `overlap`.
const GATE: &str = "if [ -f ../gate-pid ]; then read -r old < ../gate-pid; \
kill -0 \"$old\" 2>/dev/null && echo overlap >> ../gate-runs; fi\n\
echo $$ > ../gate-pid\necho start >> ../gate-runs\n\
while [ -e ../wait ]; do sleep 0.1 || exit 1; done\necho '1 passed'\n";

/// The project `shop` and its tmux server.
struct Shop {
    sandbox: Sandbox,
    server: TmuxServer,
}

/// The process IDs of a program that is paused. It continues at the drop, also after a failure.
struct Paused(Vec<String>);

impl Paused {
    fn signal(&self, name: &str) {
        let status = process::status(Command::new("kill").arg(name).args(&self.0));
        assert!(status.unwrap().success(), "kill {name} {:?}", self.0);
    }
}

impl Drop for Paused {
    fn drop(&mut self) {
        self.signal("-CONT");
    }
}

impl Shop {
    /// The session of the project with the services and the config text `extra`, in a window of
    /// 200 x 50. Each service is a git repository with a change of 3 lines and the gate `GATE`.
    fn new(services: &[&str], extra: &str) -> Shop {
        let sandbox = Sandbox::complete();
        sandbox.project("shop", services);
        sandbox.link("sleep");
        write(&sandbox.path("work/shop/.loopness/state/initialized"), "");
        write(&sandbox.path("work/shop/gate.sh"), GATE);
        let config = sandbox.path(CONFIG);
        let text = read(&config).replace(
            "exec = \"host\"\n",
            "exec = \"host\"\n[services.checks]\ntests = \"sh ../gate.sh\"\n",
        );
        write(&config, &format!("{text}\n{extra}"));
        for service in services {
            let folder = format!("work/shop/{service}");
            let file = sandbox.path(&format!("{folder}/calc.py"));
            sandbox.git(&folder, &["init", "--quiet"]);
            write(&file, "1\n2\n3\n");
            sandbox.git(&folder, &["add", "-A"]);
            sandbox.git(&folder, &["commit", "--quiet", "-m", "first"]);
            write(&file, "one\ntwo\nthree\n");
        }
        write(&sandbox.path(&format!("{CODEREVIEW}/.fake-args")), "");
        let shop = Shop {
            sandbox,
            server: TmuxServer::new(),
        };
        shop.start();
        shop
    }

    /// `new` with parts mode for each change.
    fn parts(services: &[&str], extra: &str) -> Shop {
        let config = format!("[reviewers]\nmode = \"parts\"\nsmall_diff_lines = 1\n{extra}");
        Shop::new(services, &config)
    }

    fn environment(&self) -> Vec<(&str, &str)> {
        vec![
            ("LOOPNESS_TMUX_SOCKET", self.server.name.as_str()),
            ("LOOPNESS_TMUX_CONFIG", "/dev/null"),
            ("LOOPNESS_WORKSPACE_PERIOD", "0.2"),
            ("LOOPNESS_REVIEW_POLL", "0.2"),
            ("LOOPNESS_REVIEW_CLOSE_STEP", "0.2"),
        ]
    }

    /// The command of loopness as the agent `agent` (empty: a person), with no terminal.
    fn command(&self, agent: &str, args: &[&str]) -> Command {
        let mut command = self.sandbox.command(env!("CARGO_BIN_EXE_loopness"));
        command
            .current_dir(self.sandbox.path("work/shop"))
            .envs(self.environment())
            .env("LOOPNESS_AGENT", agent)
            .args(args)
            .stdin(Stdio::null());
        command
    }

    /// Run loopness as the agent `agent`. The result is its output.
    fn run(&self, agent: &str, args: &[&str]) -> String {
        let output = process::output(&mut self.command(agent, args)).expect("run loopness");
        assert!(output.status.success(), "{args:?}: {}", text(&output));
        text(&output)
    }

    /// Run `loopness` of a person in a terminal of 200 x 50. The result is the screen at its end.
    fn start(&self) -> String {
        let outer = TmuxServer::new();
        let mut env = vec![
            "TERM=xterm".to_string(),
            format!("PATH={}", self.sandbox.path("bin").display()),
            format!("HOME={}", self.sandbox.path("home").display()),
            "LOOPNESS_VERSION_CHECK=0".to_string(),
        ];
        let own = self.environment();
        env.extend(own.iter().map(|(name, value)| format!("{name}={value}")));
        env.extend(profile_variable());
        let script = format!(
            "cd '{}' && /usr/bin/env -i {} {} --no-attach; printf 'exit=%s\\n' \"$?\"; /bin/sleep 600",
            self.sandbox.path("work/shop").display(),
            env.join(" "),
            env!("CARGO_BIN_EXE_loopness"),
        );
        let size = ["-x", "200", "-y", "50"];
        let mut args = vec!["new-session", "-d", "-s", "t"];
        args.extend(size);
        args.extend(["sh", "-c", &script]);
        outer.raw(&args);
        let pane = PaneId(outer.raw(&["list-panes", "-t", "=t", "-F", "#{pane_id}"]));
        let screen = wait_for(&outer.tmux, &pane, "exit=");
        assert!(screen.contains("exit=0"), "{screen}");
        screen
    }

    fn stop(&self) {
        self.run("", &["--stop"]);
    }

    fn open_reviewer(&self, service: &str) {
        self.run("architect", &["reviewer", "open", service]);
    }

    /// Start the review `folder` of `service` in parts mode, with the parts `skip` skipped.
    fn review(&self, service: &str, folder: &str, skip: &str) {
        let bundle = self
            .sandbox
            .path("work/shop/.loopness/the-architect/tasks/b1");
        write(&bundle.join("scenarios.md"), "# Scenarios\n");
        let bundle = bundle.display().to_string();
        let lead = format!("codereview-{service}");
        let mut args = vec!["review", "start", service, "--folder", folder];
        args.extend(["--bundle", &bundle, "--skip", skip]);
        let output = self.run(&lead, &args);
        assert!(output.starts_with("mode: parts"), "{output}");
    }

    fn folder(&self, name: &str) -> PathBuf {
        self.sandbox.real(CODEREVIEW).join("tasks").join(name)
    }

    /// The pane with the agent name `agent`: the review box with `review_box`, else the CLI.
    fn find(&self, agent: &str, review_box: bool) -> Option<PaneId> {
        let options = ["@loopness-agent", "@loopness-box"];
        let panes = self.server.tmux.panes("shop", &options).ok()?;
        panes
            .into_iter()
            .find(|pane| pane.options[0] == agent && (pane.options[1] == "1") == review_box)
            .map(|pane| pane.id)
    }

    fn pane(&self, agent: &str) -> PaneId {
        self.find(agent, false)
            .unwrap_or_else(|| panic!("no pane of {agent}"))
    }

    fn review_box(&self, agent: &str) -> PaneId {
        self.find(agent, true).expect("the review box")
    }

    fn option(&self, agent: &str, name: &str) -> String {
        let value = self.server.tmux.pane_option(&self.pane(agent), name);
        value.unwrap().unwrap_or_default()
    }

    fn set(&self, agent: &str, name: &str, value: &str) {
        let pane = self.pane(agent);
        self.server
            .tmux
            .set_pane_option(&pane, name, value)
            .unwrap();
    }

    /// The agent works, in the CLI session `id`.
    fn session(&self, agent: &str, id: &str, state: &str) {
        self.set(agent, "@loopness-cli-session", id);
        self.set(agent, "@loopness-state", state);
    }

    /// The screen of the pane of `agent`, with each wrapped line joined.
    fn screen(&self, agent: &str) -> String {
        let Some(pane) = self.find(agent, false) else {
            return String::new();
        };
        self.server
            .raw(&["capture-pane", "-p", "-J", "-S", "-200", "-t", &pane.0])
    }

    /// Wait up to `WAIT` until the pane of `agent` shows `text`. A failure gives its screen and the
    /// loop log: the sandbox is gone after the test.
    fn shows(&self, agent: &str, text: &str) {
        let start = Instant::now();
        while !self.screen(agent).contains(text) {
            if start.elapsed() >= common::WAIT {
                let log = self.sandbox.path("work/shop/.loopness/state/loop.log");
                panic!(
                    "no `{text}` in {agent}\nscreen:\n{}\nloop.log:\n{}",
                    self.screen(agent),
                    std::fs::read_to_string(log).unwrap_or_default()
                );
            }
            sleep(Duration::from_millis(50));
        }
    }

    /// The name of the window of the pane of `agent`.
    fn window(&self, agent: &str) -> String {
        let pane = self.pane(agent);
        self.server
            .raw(&["display", "-p", "-t", &pane.0, "#{window_name}"])
    }

    fn windows(&self) -> Vec<String> {
        let list = ["list-windows", "-t", "=shop", "-F", "#{window_name}"];
        let text = self.server.raw(&list);
        text.lines().map(str::to_string).collect()
    }

    /// The name, the place and the size of each pane of the window of the agents.
    fn geometry(&self) -> Vec<String> {
        let format = "#{@loopness-agent}#{@loopness-board} #{pane_left} #{pane_top} \
                      #{pane_width} #{pane_height}";
        let text = self
            .server
            .raw(&["list-panes", "-t", "=shop:agents", "-F", format]);
        let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
        lines.sort();
        lines
    }

    /// The step `name` of `state.json` of the review `folder`.
    fn step(&self, folder: &str, name: &str) -> Value {
        let path = self.folder(folder).join("state.json");
        let text = std::fs::read_to_string(path).unwrap_or_default();
        serde_json::from_str::<Value>(&text).unwrap_or_default()["steps"][name].clone()
    }

    /// Wait until the step `name` has the status `status`.
    fn status(&self, folder: &str, name: &str, status: &str) {
        self.wait_review(folder, &format!("{name} {status}"), || {
            self.step(folder, name)["status"] == status
        });
    }

    /// Wait for the end of the runner of a session that stopped.
    fn runner_ended(&self, folder: &str) {
        self.runners_ended(folder, 1);
    }

    /// Wait for the end of the runners of `count` sessions that stopped.
    fn runners_ended(&self, folder: &str, count: usize) {
        let log = self.folder(folder).join("runner.log");
        self.wait_review(folder, "end of the old runner", || {
            read(&log).matches("runner: the session ended").count() == count
        });
    }

    /// Change the time limit of a part from `old` to `new` minutes. A runner reads it at its start.
    fn time_limit(&self, old: &str, new: &str) {
        let config = self.sandbox.path(CONFIG);
        let line = |minutes: &str| format!("part_timeout_minutes = {minutes}\n");
        let text = read(&config);
        assert!(text.contains(&line(old)), "{text}");
        write(&config, &text.replace(&line(old), &line(new)));
    }

    /// Wait up to `WAIT` until `done` is true. A failure gives `runner.log` and `state.json` of the
    /// review `folder`: the sandbox is gone after the test.
    fn wait_review(&self, folder: &str, what: &str, done: impl Fn() -> bool) {
        let start = Instant::now();
        while !done() {
            if start.elapsed() >= common::WAIT {
                let file = |name: &str| {
                    std::fs::read_to_string(self.folder(folder).join(name)).unwrap_or_default()
                };
                panic!(
                    "no {what} in {folder}\nrunner.log:\n{}\nstate.json:\n{}",
                    file("runner.log"),
                    file("state.json")
                );
            }
            sleep(Duration::from_millis(50));
        }
    }

    fn result(&self, folder: &str, part: &str, findings: usize) {
        let file = self.folder(folder).join(format!("part-{part}.md"));
        write(&file, &format!("F1\n\nFindings: {findings}.\n"));
    }

    fn workspace(&self) -> Value {
        serde_json::from_str(&read(&self.sandbox.path(WORKSPACE))).unwrap()
    }

    /// Pause the runner of the review `folder` until the caller drops the result.
    fn pause_runner(&self, folder: &str) -> Paused {
        let run = format!("review run {}", self.folder(folder).display());
        let mut ps = Command::new("ps");
        let list = text(&process::output(ps.args(["-A", "-ww", "-o", "pid=,args="])).unwrap());
        let ids = list.lines().filter(|line| line.contains(&run));
        let ids = ids.map(|line| line.split_whitespace().next().unwrap().to_string());
        let paused = Paused(ids.collect());
        assert!(!paused.0.is_empty(), "{list}");
        paused.signal("-STOP");
        paused
    }

    /// Change each pane of the kind `kind` in the workspace of a session that stopped.
    fn change_panes(&self, kind: &str, change: impl Fn(&mut Value)) {
        let mut workspace = self.workspace();
        let panes = workspace["panes"].as_array_mut().unwrap();
        for pane in panes.iter_mut().filter(|pane| pane["kind"] == kind) {
            change(pane);
        }
        write(&self.sandbox.path(WORKSPACE), &workspace.to_string());
    }

    /// Change `state.json` of the review `folder`.
    fn change_state(&self, folder: &str, change: impl Fn(&mut Value)) {
        let file = self.folder(folder).join("state.json");
        let mut state: Value = serde_json::from_str(&read(&file)).unwrap();
        change(&mut state);
        write(&file, &state.to_string());
    }

    /// Take the lock of the runner of the review `folder`, as an old runner that did not end.
    fn lock(&self, folder: &str) -> std::fs::File {
        let file = self.folder(folder).join(".runner.lock");
        let lock = std::fs::File::create(file).unwrap();
        lock.lock().unwrap();
        lock
    }

    /// The argument lines of the CLIs in the folder of codereview.
    fn args(&self) -> String {
        read(&self.sandbox.path(&format!("{CODEREVIEW}/.fake-args")))
    }

    /// Make or remove a file that changes the fake CLI in the folder of codereview.
    fn fake(&self, name: &str, on: bool) {
        let path = self.sandbox.path(&format!("{CODEREVIEW}/{name}"));
        if on {
            write(&path, "");
        } else {
            std::fs::remove_file(path).unwrap();
        }
    }

    fn gate_runs(&self) -> Vec<String> {
        let path = self.sandbox.path("work/shop/gate-runs");
        let text = std::fs::read_to_string(path).unwrap_or_default();
        text.lines().map(str::to_string).collect()
    }

    fn log(&self) -> String {
        read(&self.sandbox.path("work/shop/.loopness/state/loop.log"))
    }
}

fn text(output: &Output) -> String {
    let error = String::from_utf8_lossy(&output.stderr);
    format!("{}{error}", String::from_utf8_lossy(&output.stdout))
}

/// Wait up to `WAIT` until `done` is true.
fn until(what: &str, done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < common::WAIT, "no {what}");
        sleep(Duration::from_millis(50));
    }
}

fn now() -> u64 {
    let time = SystemTime::now().duration_since(UNIX_EPOCH);
    time.unwrap().as_secs()
}

/// The pane `name` of the kind `kind` in a workspace.
fn saved<'a>(workspace: &'a Value, name: &str, kind: &str) -> &'a Value {
    let panes = workspace["panes"].as_array().unwrap();
    panes
        .iter()
        .find(|pane| pane["name"] == name && pane["kind"] == kind)
        .unwrap_or_else(|| panic!("no {kind} {name}: {workspace}"))
}

#[test]
fn sc525_a_reviewer_in_solo_mode() {
    let extra = "[agents.codereview]\nmodel = \"claude-sonnet-5-5\"\neffort = \"low\"\n";
    let shop = Shop::new(&["api", "web"], extra);
    shop.run("architect", &["pane", "open", "api", "web"]);
    shop.open_reviewer("api");
    let lead = "codereview-api";
    shop.run(lead, &["review", "start", "api", "--folder", "r1"]);
    // The box has 2 rows in solo mode.
    let review_box = shop.review_box(lead);
    wait_for(&shop.server.tmux, &review_box, "the mode of loopness.toml");
    until("the box of 2 rows", || {
        shop.server.size("shop", lead).1 == 2
    });
    shop.session(lead, "R1", "busy");
    shop.set(lead, "@loopness-review-opened", &(now() - 300).to_string());
    let before = shop.geometry();
    let columns = shop.server.columns("shop");
    let place = |columns: &[Vec<String>]| {
        let column = columns.iter().find(|c| c.contains(&"api".to_string()));
        let column = column.unwrap();
        let at = column.iter().position(|name| name == "api").unwrap();
        column[at + 1].clone()
    };
    assert_eq!(place(&columns), lead);

    shop.stop();
    let workspace = shop.workspace();
    let screen = shop.start();

    // The Architect, `api`, `web` and the lead.
    assert!(
        screen.contains("The session shop is restored: 4 agents."),
        "{screen}"
    );
    assert!(!screen.contains("codereview-api:"), "{screen}");
    assert_eq!(shop.windows(), ["agents", lead]);
    assert_eq!(shop.window(lead), lead);
    assert!(shop.args().contains("--resume R1"), "{}", shop.args());
    assert_eq!(shop.option(lead, "@loopness-cli-session"), "R1");
    assert_eq!(shop.option(lead, "@loopness-state"), "idle");
    let title = "REVIEW: API · Claude Code";
    assert_eq!(shop.option(lead, "@loopness-title"), title);
    assert_eq!(shop.server.columns("shop"), columns);
    let review_box = shop.review_box(lead);
    wait_for(&shop.server.tmux, &review_box, "the mode of loopness.toml");
    let box_title = shop.server.tmux.pane_option(&review_box, "@loopness-title");
    assert_eq!(box_title.unwrap().as_deref(), Some(title));
    // The box shows its rows and asks for its height: the layout stays.
    sleep(Duration::from_secs(2));
    assert_eq!(shop.geometry(), before);

    let list = shop.run("architect", &["reviewer", "list"]);
    assert!(list.contains("Reviewers: 1\n"), "{list}");
    assert!(list.contains("codereview-api  services: api"), "{list}");
    assert!(list.contains("open: 5 min  review in work"), "{list}");
    shop.run("api", &["send", "codereview", "FIXED api: done"]);
    shop.shows(lead, "got: FIXED api: done");
    shop.shows(
        "architect",
        "got: RESTORED shop: codereview-api worked at the stop.",
    );

    // The workspace has the facts of the lead and of the box.
    let pane = saved(&workspace, lead, "lead");
    let folder = shop.sandbox.real(CODEREVIEW).display().to_string();
    assert_eq!(pane["folder"], folder);
    assert_eq!(pane["model"], "claude-sonnet-5-5");
    assert_eq!(pane["effort"], "low");
    assert_eq!(pane["window"], "hidden");
    for (option, value) in [
        ("@loopness-review", "api"),
        ("@loopness-review-mode", "solo"),
        (
            "@loopness-review-cause",
            "the mode of loopness.toml is solo",
        ),
    ] {
        assert_eq!(pane["options"][option], value, "{pane}");
        assert_eq!(shop.option(lead, option), value);
    }
    let root = shop.sandbox.real("work/shop").display().to_string();
    assert_eq!(saved(&workspace, lead, "box")["folder"], root);

    // A box that the person made small has its height from before a minimize.
    shop.run("architect", &["pane", "minimize", lead]);
    shop.stop();
    shop.start();
    let review_box = shop.review_box(lead);
    let height = shop
        .server
        .tmux
        .pane_option(&review_box, "@loopness-height");
    assert_eq!(height.unwrap().as_deref(), Some("2"));
    sleep(Duration::from_secs(2));
    assert_eq!(shop.server.size("shop", lead).1, 1);
}

#[test]
fn sc526_a_reviewer_that_sent_its_report() {
    let shop = Shop::new(&["api"], "");
    shop.run("architect", &["pane", "open", "api"]);
    shop.open_reviewer("api");
    let lead = "codereview-api";
    let report = "REVIEW COMPLETE — tasks/x/ — SHIP";
    shop.run(lead, &["send", "architect", report]);

    shop.stop();
    shop.start();

    let review_box = shop.review_box(lead);
    wait_for(&shop.server.tmux, &review_box, "REVIEW COMPLETE sent");
    let list = shop.run("architect", &["reviewer", "list"]);
    assert!(list.contains("REVIEW COMPLETE sent"), "{list}");
    assert!(!list.contains("close scheduled"), "{list}");
    let output = shop.run("architect", &["reviewer", "close", lead]);
    assert!(
        output.contains("Closed: the reviewer `codereview-api`."),
        "{output}"
    );
    assert_eq!(shop.windows(), ["agents"]);
    assert!(shop.find(lead, true).is_none());
}

#[test]
fn sc527_a_review_in_parts_mode_that_is_complete() {
    let extra = "[reviewers.parts.tests]\nmodel = \"claude-haiku-5-5\"\neffort = \"low\"\n";
    let shop = Shop::parts(&["api"], extra);
    shop.run("architect", &["pane", "open", "api"]);
    shop.open_reviewer("api");
    shop.review("api", "r1", "");
    let lead = "codereview-api";
    let parts = [
        ("correctness", 2, "226"),
        ("scenarios", 0, "46"),
        ("tests", 1, "226"),
        ("security", 0, "46"),
    ];
    for (part, findings, _) in parts {
        shop.status("r1", part, "running");
        shop.result("r1", part, findings);
    }
    shop.shows(lead, "got: PARTS DONE");
    until("the end of the message", || {
        !shop.folder("r1").join("message.txt").exists()
    });
    for (part, ..) in parts {
        let id = format!("P-{part}");
        shop.session(&format!("{lead}-{part}"), &id, "idle");
    }
    let state = read(&shop.folder("r1").join("state.json"));
    let runner_log = read(&shop.folder("r1").join("runner.log"));

    shop.stop();
    let workspace = shop.workspace();
    let screen = shop.start();

    assert!(
        screen.contains("The session shop is restored: 7 agents."),
        "{screen}"
    );
    let review_box = shop.review_box(lead);
    let box_text = wait_for(&shop.server.tmux, &review_box, "security    no findings");
    assert!(box_text.contains("gate        green"), "{box_text}");
    assert!(box_text.contains("correctness 2 findings"), "{box_text}");
    assert!(box_text.contains("tests       1 finding"), "{box_text}");
    let colors = shop.server.tmux.capture_escaped(&review_box).unwrap();
    for (part, _, color) in parts {
        let agent = format!("{lead}-{part}");
        assert_eq!(shop.window(&agent), agent);
        assert!(shop.args().contains(&format!("--resume P-{part}")));
        assert_eq!(shop.option(&agent, "@loopness-review-part"), part);
        assert_eq!(shop.option(&agent, "@loopness-review-lead"), lead);
        let title = format!("PART {}: {lead}", part.to_uppercase());
        assert_eq!(shop.option(&agent, "@loopness-title"), title);
        let row = colors.lines().find(|line| line.contains(part)).unwrap();
        assert!(row.contains(&format!("38;5;{color}m")), "{row:?}");
    }
    // A click on the row of the tests part: line 5 of the box.
    until("the window of the tests part", || {
        let click = ["send-keys", "-t", &review_box.0, "-l", "\x1b[<0;5;5M"];
        shop.server.raw(&click);
        sleep(Duration::from_millis(300));
        let active = ["display", "-p", "-t", "=shop:", "#{window_name}"];
        shop.server.raw(&active) == "codereview-api-tests"
    });
    // No runner starts.
    sleep(Duration::from_secs(1));
    assert_eq!(read(&shop.folder("r1").join("state.json")), state);
    assert_eq!(read(&shop.folder("r1").join("runner.log")), runner_log);
    assert!(!shop.screen(lead).contains("got:"), "{}", shop.screen(lead));
    // The workspace has the facts of each part.
    let pane = saved(&workspace, "codereview-api-tests", "part");
    let folder = shop.sandbox.real(CODEREVIEW).display().to_string();
    assert_eq!(pane["folder"], folder);
    assert_eq!(pane["model"], "claude-haiku-5-5");
    assert_eq!(pane["effort"], "low");
}

#[test]
fn sc528_a_review_in_parts_mode_that_ran_at_the_stop() {
    // A part that must live has a long time limit: on a slow computer, each step can take many seconds.
    let shop = Shop::parts(&["api"], "part_timeout_minutes = 60\n");
    shop.open_reviewer("api");
    // The message has the order of the windows. With a gate that ends before the first check of the
    // runner, `correctness` opens first. So the gate waits until the other parts run.
    let wait = shop.sandbox.path("work/shop/wait");
    write(&wait, "");
    shop.review("api", "r1", "");
    let lead = "codereview-api";
    for part in ["scenarios", "security", "tests", "correctness"] {
        if part == "correctness" {
            std::fs::remove_file(&wait).unwrap();
        }
        shop.status("r1", part, "running");
        shop.session(&format!("{lead}-{part}"), &format!("P-{part}"), "idle");
    }
    shop.session(lead, "L1", "idle");
    for (part, findings) in [("scenarios", 0), ("security", 3)] {
        shop.result("r1", part, findings);
        shop.status("r1", part, "done");
    }
    let working = ["tests", "correctness"];
    for part in working {
        shop.set(&format!("{lead}-{part}"), "@loopness-state", "busy");
    }

    shop.stop();
    shop.runner_ended("r1");
    // The start of each part was long before the stop.
    let started_long_ago = |parts: &[&str]| {
        shop.change_state("r1", |state| {
            assert_eq!(state["steps"]["runner"]["status"], "running");
            for part in parts {
                state["steps"][part]["started"] = json!(1000);
            }
        });
    };
    started_long_ago(&working);
    let restored = now();
    shop.start();

    for id in [
        "L1",
        "P-scenarios",
        "P-security",
        "P-tests",
        "P-correctness",
    ] {
        let args = shop.args();
        assert!(args.contains(&format!("--resume {id}")), "{args}");
    }
    for part in working {
        let agent = format!("{lead}-{part}");
        shop.shows(&agent, &format!("got: {CONTINUE}"));
        let step = shop.step("r1", part);
        assert_eq!(step["status"], "running", "{step}");
        assert!(step["started"].as_u64().unwrap() >= restored, "{step}");
        until("the end of the mark", || {
            shop.option(&agent, "@loopness-review-continue").is_empty()
        });
    }
    shop.shows(
        "architect",
        "got: RESTORED shop: codereview-api/tests, codereview-api/correctness worked at the stop.",
    );
    assert_eq!(shop.step("r1", "scenarios")["findings"], 0);
    assert_eq!(shop.step("r1", "security")["findings"], 3);
    assert_eq!(shop.gate_runs(), ["start"]);
    // `tests` ends with its result.
    assert!(!shop.screen(lead).contains("PARTS DONE"));
    shop.result("r1", "tests", 1);
    shop.status("r1", "tests", "done");
    let agent = format!("{lead}-tests");
    let message = format!("got: {CONTINUE}");
    assert_eq!(shop.screen(&agent).matches(&message).count(), 1);
    let no_message = |parts: &[&str]| {
        for part in parts {
            let screen = shop.screen(&format!("{lead}-{part}"));
            assert!(!screen.contains("got:"), "{screen}");
        }
    };
    no_message(&["scenarios", "security"]);

    // After a second restore, only `correctness` works. It comes to its time limit of 12 seconds.
    shop.stop();
    shop.runners_ended("r1", 2);
    started_long_ago(&["correctness"]);
    shop.time_limit("60", "0.2");
    let restored = now();
    shop.start();
    let done = format!(
        "got: PARTS DONE — {} — correctness timeout; scenarios 0 findings; tests 1 findings; security 3 findings.",
        shop.folder("r1").display()
    );
    shop.shows(lead, &done);
    assert!(now() >= restored + 11, "the time limit starts again");
    sleep(Duration::from_secs(1));
    assert_eq!(shop.screen(lead).matches("got: PARTS DONE").count(), 1);
    let step = shop.step("r1", "correctness");
    assert!(step["started"].as_u64().unwrap() >= restored, "{step}");
    no_message(&["scenarios", "security", "tests"]);

    // The gate runs at the stop, `correctness` waits for it, and `tests` works.
    shop.run(lead, &["review", "stop", "r1"]);
    shop.time_limit("0.2", "60");
    write(&shop.sandbox.path("work/shop/wait"), "");
    shop.review("api", "r2", "scenarios,security");
    shop.status("r2", "tests", "running");
    until("the second gate", || shop.gate_runs().len() == 2);
    shop.session(&agent, "P-tests-2", "busy");
    shop.stop();
    shop.start();
    until("the gate again", || shop.gate_runs().len() == 3);
    assert_eq!(shop.gate_runs(), ["start", "start", "start"]);
    assert_eq!(shop.step("r2", "gate")["status"], "running");
    assert_eq!(shop.step("r2", "correctness")["status"], "waiting");
    std::fs::remove_file(shop.sandbox.path("work/shop/wait")).unwrap();
    shop.status("r2", "gate", "green");
    shop.status("r2", "correctness", "running");
    let prompt = format!(
        "got: /codereview part correctness {}",
        shop.folder("r2").display()
    );
    shop.shows(&format!("{lead}-correctness"), &prompt);
    shop.shows(&agent, &format!("got: {CONTINUE}"));
}

#[test]
fn sc528_the_state_at_the_stop() {
    let shop = Shop::parts(&["api"], "");
    // The gate runs at the stop, so `correctness` waits.
    write(&shop.sandbox.path("work/shop/wait"), "");
    shop.open_reviewer("api");
    shop.review("api", "r1", "scenarios,security");
    let tests = "codereview-api-tests";
    let correctness = "codereview-api-correctness";
    shop.status("r1", "tests", "running");
    until("the gate", || shop.gate_runs() == ["start"]);
    shop.session(tests, "P-tests", "busy");
    shop.stop();
    shop.runner_ended("r1");
    // The gate was not complete, and the part wrote its result directly before the stop.
    shop.change_state("r1", |state| {
        state["steps"]["gate"]["status"] = json!("incomplete");
    });
    shop.result("r1", "tests", 1);
    let lock = shop.lock("r1");
    shop.start();
    // The part can take a text before the first read of the runner.
    shop.shows(tests, "❯");
    assert_eq!(shop.option(tests, "@loopness-review-continue"), "1");

    lock.unlock().unwrap();

    shop.status("r1", "correctness", "running");
    assert_eq!(shop.step("r1", "tests")["status"], "done");
    assert_eq!(shop.option(tests, "@loopness-review-continue"), "");
    let screen = shop.screen(tests);
    assert!(!screen.contains("got:"), "{screen}");
    assert_eq!(shop.gate_runs(), ["start"]);
    assert_eq!(shop.step("r1", "gate")["status"], "incomplete");

    // The pane of the part that worked does not come back.
    shop.stop();
    let mut workspace = shop.workspace();
    let panes = workspace["panes"].as_array_mut().unwrap();
    panes.retain(|pane| pane["name"] != correctness);
    write(&shop.sandbox.path(WORKSPACE), &workspace.to_string());
    shop.start();
    let folder = shop.folder("r1").display().to_string();
    let prompt = format!("got: /codereview part correctness {folder}");
    shop.shows(correctness, &prompt);
    shop.status("r1", "correctness", "running");
    assert!(!shop.screen("codereview-api").contains("PARTS DONE"));
    shop.result("r1", "correctness", 0);
    shop.shows("codereview-api", "got: PARTS DONE");
}

#[test]
fn sc621_the_complete_file_wins() {
    let shop = Shop::parts(&["api"], "");
    shop.open_reviewer("api");
    shop.review("api", "r1", "correctness");
    let lead = "codereview-api";
    let parts = ["scenarios", "tests", "security"];
    for part in parts {
        shop.status("r1", part, "running");
        shop.session(&format!("{lead}-{part}"), &format!("P-{part}"), "idle");
    }
    shop.session(lead, "L1", "idle");
    shop.status("r1", "gate", "green");
    shop.stop();
    shop.runner_ended("r1");
    shop.change_state("r1", |state| {
        state["steps"]["scenarios"] =
            json!({"status": "error", "detail": "no prompt", "started": 100, "ended": 100});
        state["steps"]["tests"] =
            json!({"status": "timeout", "detail": "no result", "started": 100, "ended": 130});
    });
    shop.result("r1", "scenarios", 2);
    shop.result("r1", "tests", 1);
    // `review status` with no session and no runner.
    let file = shop.folder("r1").join("state.json");
    let state = read(&file);
    let status = shop.run(lead, &["review", "status", "r1"]);
    assert!(
        status.contains("  scenarios    done, 2 findings\n"),
        "{status}"
    );
    assert!(
        status.contains("  tests        done, 1 finding\n"),
        "{status}"
    );
    assert_eq!(read(&file), state);

    // The box, before the runner writes the state: it waits for the lock.
    let lock = shop.lock("r1");
    shop.start();
    let review_box = shop.review_box(lead);
    wait_for(&shop.server.tmux, &review_box, "scenarios   2 findings");
    let screen = wait_for(
        &shop.server.tmux,
        &review_box,
        "tests       1 finding · 0:30",
    );
    assert!(!screen.contains("2 findings ·"), "{screen}");
    assert_eq!(shop.step("r1", "scenarios")["status"], "error");
    lock.unlock().unwrap();

    shop.status("r1", "scenarios", "done");
    shop.status("r1", "tests", "done");
    assert_eq!(shop.step("r1", "scenarios")["findings"], 2);
    assert_eq!(shop.step("r1", "tests")["ended"], 130);
    shop.result("r1", "security", 0);
    shop.shows(
        lead,
        "; scenarios 2 findings; tests 1 findings; security 0 findings.",
    );
    // Each part started 1 time only, before the stop, and it gets no message.
    let log = read(&shop.folder("r1").join("runner.log"));
    for part in ["scenarios", "tests"] {
        let start = format!("{part}: started in %");
        assert_eq!(log.matches(&start).count(), 1, "{log}");
        let screen = shop.screen(&format!("{lead}-{part}"));
        assert!(!screen.contains("got:"), "{screen}");
    }
}

#[test]
fn sc529_a_scheduled_close() {
    let shop = Shop::new(&["api"], "");
    shop.open_reviewer("api");
    let lead = "codereview-api";
    let report = "REVIEW COMPLETE — tasks/x/ — SHIP";
    shop.run(lead, &["send", "architect", report]);
    shop.session(lead, "R1", "busy");
    let output = shop.run("architect", &["reviewer", "close", lead]);
    assert!(output.contains("Scheduled:"), "{output}");
    shop.stop();
    assert!(!shop.log().contains("closed (scheduled)"));
    // The restore waits for the input line of the CLI when the job closes the reviewer.
    shop.fake(".fake-quiet", true);

    let screen = shop.start();

    assert!(shop.args().contains("--resume R1"), "{}", shop.args());
    assert!(
        !screen.contains("codereview-api: its CLI session"),
        "{screen}"
    );
    until("the close of the reviewer", || {
        shop.log()
            .contains("reviewer codereview-api closed (scheduled)")
    });
    assert_eq!(shop.windows(), ["agents"]);
    assert!(shop.find(lead, true).is_none());
}

#[test]
fn sc530_each_reviewer_comes_back() {
    let shop = Shop::parts(&["api", "app", "bot", "web"], "");
    let services = ["api", "app", "bot"];
    let parts = ["correctness", "security"];
    for service in services {
        shop.open_reviewer(service);
        shop.review(service, service, "scenarios,tests");
    }
    for service in services {
        for part in parts {
            shop.status(service, part, "running");
            let agent = format!("codereview-{service}-{part}");
            shop.session(&agent, &format!("P-{service}-{part}"), "busy");
        }
    }

    shop.stop();
    shop.start();

    let list = shop.run("architect", &["reviewer", "list"]);
    assert!(list.contains("Reviewers: 3\n"), "{list}");
    for service in services {
        let review_box = shop.review_box(&format!("codereview-{service}"));
        let title = shop.server.tmux.pane_option(&review_box, "@loopness-title");
        let wanted = format!("REVIEW: {} · Claude Code", service.to_uppercase());
        assert_eq!(title.unwrap(), Some(wanted));
        for part in parts {
            let agent = format!("codereview-{service}-{part}");
            shop.shows(&agent, &format!("got: {CONTINUE}"));
            assert_eq!(shop.step(service, part)["status"], "running");
        }
    }
    let output = shop.run("architect", &["reviewer", "open", "web"]);
    assert!(
        output.contains("Opened: the reviewer `codereview-web` for web."),
        "{output}"
    );
}

#[test]
fn sc631_12_parts_at_the_same_time() {
    let services = ["api", "app", "bot"];
    // The old key has no effect.
    let shop = Shop::parts(&services, "part_limit = 6\n");
    let parts = ["correctness", "scenarios", "tests", "security"];
    // Each review starts while the parts of the reviews before work.
    for service in services {
        shop.open_reviewer(service);
        shop.review(service, service, "");
        for part in parts {
            shop.status(service, part, "running");
            // The hook of the CLI gives the state of a part that works.
            let agent = format!("codereview-{service}-{part}");
            shop.set(&agent, "@loopness-state", "busy");
        }
        assert_eq!(shop.step(service, "gate")["status"], "green");
    }

    for service in services {
        for part in parts {
            assert_eq!(shop.step(service, part)["status"], "running");
        }
    }
}

#[test]
fn sc635_a_restore_with_no_space_for_a_box() {
    let shop = Shop::parts(&["api", "web"], "");
    for service in ["api", "web"] {
        shop.open_reviewer(service);
        shop.review(service, service, "correctness,scenarios,tests");
        shop.status(service, "security", "running");
        shop.session(&format!("codereview-{service}-security"), service, "busy");
    }
    shop.stop();

    // The window gets small directly before the first box: it has space for 1 box (tmux 3.7c).
    let first_box = "*split-window*'sh -c :'*";
    let small = "resize-window -t =shop:agents -x 3 -y 4";
    shop.sandbox.tmux_before(first_box, small);

    let screen = shop.start();

    let note =
        "codereview-web: the window has no space for the review box. The review works with no box.";
    assert!(screen.contains(note), "{screen}");
    assert_eq!(screen.matches("no space for").count(), 1, "{screen}");
    assert!(shop.find("codereview-api", true).is_some());
    assert!(shop.find("codereview-web", true).is_none());
    for service in ["api", "web"] {
        let lead = format!("codereview-{service}");
        assert_eq!(shop.window(&lead), lead);
        shop.shows(&format!("{lead}-security"), &format!("got: {CONTINUE}"));
    }
    let list = shop.run("architect", &["reviewer", "list"]);
    assert!(list.contains("Reviewers: 2\n"), "{list}");
}

#[test]
fn sc531_the_message_to_a_part() {
    let shop = Shop::parts(&["api"], "");
    shop.open_reviewer("api");
    shop.review("api", "r1", "correctness,scenarios,tests");
    shop.status("r1", "security", "running");
    let part = "codereview-api-security";
    shop.session(part, "P1", "busy");
    shop.session("codereview-api", "L1", "idle");
    let message = format!("got: {CONTINUE}");
    let prompt = format!(
        "got: /codereview part security {}",
        shop.folder("r1").display()
    );

    // A dialog.
    shop.stop();
    shop.fake(".fake-dialog", true);
    shop.start();
    shop.shows(part, "enter to confirm");
    sleep(Duration::from_secs(2));
    let input = shop.sandbox.path(&format!("{CODEREVIEW}/.fake-input"));
    std::fs::remove_file(&input).unwrap();
    assert!(!shop.screen(part).contains("REVIEW RESTORED"));
    shop.fake(".fake-dialog", false);
    let pane = shop.pane(part);
    shop.server.raw(&["respawn-pane", "-k", "-t", &pane.0]);
    shop.shows(part, &message);
    sleep(Duration::from_secs(1));
    assert_eq!(shop.screen(part).matches("got:").count(), 1);

    // A text in the input line. The part did not work at this stop, and it has no result.
    shop.stop();
    shop.fake(".fake-quiet", true);
    let mut restore =
        process::start(shop.command("", &["--no-attach"]).stdout(Stdio::null())).unwrap();
    until("the pane of the part", || shop.find(part, false).is_some());
    for agent in [part, "codereview-api"] {
        shop.shows(agent, "fake claude");
        let pane = shop.pane(agent);
        shop.server
            .raw(&["send-keys", "-t", &pane.0, "-l", "a draft"]);
        shop.shows(agent, "❯ a draft");
    }
    assert!(restore.wait().unwrap().success());
    sleep(Duration::from_secs(2));
    assert!(!shop.screen(part).contains("REVIEW RESTORED"));
    let pane = shop.pane(part);
    shop.server.raw(&["send-keys", "-t", &pane.0, "Enter"]);
    shop.shows(part, &message);
    shop.fake(".fake-quiet", false);

    // A CLI session that does not resume, and a dialog before the prompt.
    shop.stop();
    shop.fake(".fake-no-session", true);
    shop.fake(".fake-dialog", true);
    let screen = shop.start();
    assert!(
        screen.contains(&format!("{part}: its CLI session did not resume.")),
        "{screen}"
    );
    let title = "PART SECURITY: codereview-api";
    assert_eq!(shop.option(part, "@loopness-title"), title);
    // The new CLI session got no prompt before the next stop.
    shop.shows(part, "enter to confirm");
    shop.session(part, "P2", "idle");
    shop.stop();
    shop.fake(".fake-no-session", false);
    shop.fake(".fake-dialog", false);
    shop.start();
    assert!(shop.args().contains("--resume P2"), "{}", shop.args());
    shop.shows(part, &prompt);
    sleep(Duration::from_secs(1));
    let screen = shop.screen(part);
    assert!(!screen.contains("REVIEW RESTORED"), "{screen}");
    assert_eq!(screen.matches("got:").count(), 1, "{screen}");
}

#[test]
fn sc531_a_part_that_cannot_take_the_message_now() {
    let shop = Shop::parts(&["api"], "");
    let fake = format!(
        "{}/tests/fixtures/fake-claude.sh",
        env!("CARGO_MANIFEST_DIR")
    );
    shop.open_reviewer("api");
    shop.review("api", "r1", "correctness,scenarios,tests");
    shop.status("r1", "security", "running");
    let part = "codereview-api-security";
    shop.session(part, "P1", "busy");
    shop.stop();
    // The CLI shows a question 1 second after its input line, in the time `settle_ms`.
    let catalog = shop.sandbox.path("home/.config/loopness/clis.toml");
    write(
        &catalog,
        &format!(
            "{}[clis.screen]\ninput = \"box\"\nprompt_mark = \"❯\"\ndialog_marks = [\"enter to confirm\"]\nsettle_ms = 2000\n",
            read(&catalog)
        ),
    );
    shop.fake(".fake-late-dialog", true);
    shop.start();
    shop.shows(part, "enter to confirm");
    sleep(Duration::from_secs(2));
    let log = shop.folder("r1").join("runner.log");
    assert!(
        !read(&log).contains("security: continues"),
        "{}",
        read(&log)
    );

    // The CLI ended, and its screen still shows an empty input line: nothing is typed, and the
    // runner tries again.
    let pane = shop.pane(part);
    let rule = "─".repeat(30);
    let ended = format!("printf '\\033[2J\\033[H\\n\\n{rule}\\n❯ \\n{rule}\\n'");
    shop.server
        .raw(&["respawn-pane", "-k", "-t", &pane.0, &ended]);
    until("a try", || {
        read(&log).contains("security: continues (send exit 6)")
    });
    assert_eq!(shop.option(part, "@loopness-review-continue"), "1");
    shop.fake(".fake-late-dialog", false);
    shop.server
        .raw(&["respawn-pane", "-k", "-t", &pane.0, &fake]);
    shop.shows(part, &format!("got: {CONTINUE}"));
    until("the end of the mark", || {
        shop.option(part, "@loopness-review-continue").is_empty()
    });
    assert_eq!(shop.screen(part).matches("got:").count(), 1);
}

#[test]
fn sc531_a_part_that_does_not_submit_the_message() {
    let shop = Shop::parts(&["api"], "");
    shop.open_reviewer("api");
    shop.review("api", "r1", "correctness,scenarios");
    let tests = "codereview-api-tests";
    for part in ["tests", "security"] {
        shop.status("r1", part, "running");
    }
    // `security` has no CLI session ID in the workspace.
    shop.session(tests, "P-tests", "busy");
    shop.stop();
    shop.fake(".fake-stuck", true);

    shop.start();

    shop.shows(tests, &format!("❯ {CONTINUE}"));
    let log = shop.folder("r1").join("runner.log");
    until("the end of the send", || {
        read(&log).contains("tests: continues (send exit 3)")
    });
    until("the send to security", || {
        read(&log).contains("security: continues (send exit 3)")
    });
    shop.fake(".fake-stuck", false);
    let folder = shop.folder("r1").display().to_string();
    let prompt = format!("got: /codereview part security {folder}");
    let message = format!("got: {CONTINUE}");
    for (agent, text) in [(tests, &message), ("codereview-api-security", &prompt)] {
        let pane = shop.pane(agent);
        shop.server.raw(&["send-keys", "-t", &pane.0, "Enter"]);
        shop.shows(agent, text);
    }
    // The input lines are empty: a new send could type now.
    sleep(Duration::from_secs(2));
    for agent in [tests, "codereview-api-security"] {
        let screen = shop.screen(agent);
        assert_eq!(screen.matches("got:").count(), 1, "{screen}");
    }
    assert!(!shop.screen("codereview-api-security").contains(CONTINUE));
}

#[test]
fn sc532_the_runner_of_a_session_that_stopped() {
    let shop = Shop::parts(&["api"], "");
    shop.open_reviewer("api");
    write(&shop.sandbox.path("work/shop/wait"), "");
    let lead = "codereview-api";
    shop.session(lead, "L1", "idle");
    shop.review("api", "r1", "correctness,scenarios,tests");
    shop.status("r1", "security", "running");
    until("the gate", || shop.gate_runs().len() == 1);

    shop.stop();
    shop.start();

    until("the new gate", || shop.gate_runs().len() == 2);
    // No line `overlap`: the old gate ended before.
    assert_eq!(shop.gate_runs(), ["start", "start"]);
    shop.runner_ended("r1");
    assert_eq!(shop.step("r1", "gate")["status"], "running");
    assert_eq!(shop.step("r1", "runner")["status"], "running");
    assert!(!shop.folder("r1").join("gate.stop").exists());

    // The input line of the lead has a text at the end of the review: the lead gets no message.
    let pane = shop.pane(lead);
    shop.server
        .raw(&["send-keys", "-t", &pane.0, "-l", "a draft"]);
    shop.shows(lead, "❯ a draft");
    shop.result("r1", "security", 2);
    std::fs::remove_file(shop.sandbox.path("work/shop/wait")).unwrap();
    shop.status("r1", "runner", "done");
    let message = shop.folder("r1").join("message.txt");
    until("the message", || message.exists());
    assert!(read(&message).starts_with("PARTS DONE"));
    assert!(!shop.screen(lead).contains("got:"), "{}", shop.screen(lead));
    // The old runner waits for the input line of the lead. It is paused during the restart, so the
    // next pane that it reads is the new pane of the lead, with the same ID.
    let paused = shop.pause_runner("r1");
    shop.stop();
    // The CLI of the lead shows its input line after 1 second.
    shop.fake(".fake-late", true);
    shop.start();
    assert_eq!(shop.pane(lead), pane);
    drop(paused);
    shop.shows(lead, "security 2 findings");
    until("the end of the message", || !message.exists());
    sleep(Duration::from_secs(1));
    assert_eq!(shop.screen(lead).matches("got:").count(), 1);
    assert_eq!(shop.gate_runs().len(), 2);
    let log = read(&shop.folder("r1").join("runner.log"));
    assert!(!log.contains("error"), "{log}");
    // The new runner gave the lead the message, not the old runner.
    assert_eq!(log.matches("runner: the session ended").count(), 2, "{log}");
    assert!(!log.contains("runner: the review is complete"), "{log}");
    assert!(
        log.contains("codereview-api: Claude Code is ready."),
        "{log}"
    );
}

#[test]
fn sc532_the_new_runner_waits_for_the_old_runner() {
    let shop = Shop::parts(&["api"], "");
    shop.open_reviewer("api");
    write(&shop.sandbox.path("work/shop/wait"), "");
    let lead = "codereview-api";
    shop.review("api", "r1", "correctness,scenarios");
    let agents = ["tests", "security"].map(|part| format!("{lead}-{part}"));
    for (part, agent) in ["tests", "security"].iter().zip(&agents) {
        shop.status("r1", part, "running");
        shop.session(agent, &format!("P-{part}"), "busy");
    }
    shop.stop();
    shop.runner_ended("r1");
    // The test has the lock, as an old runner that did not end.
    let lock = std::fs::File::create(shop.folder("r1").join(".runner.lock")).unwrap();
    lock.lock().unwrap();
    shop.start();
    sleep(Duration::from_secs(1));
    assert_eq!(shop.gate_runs(), ["start"]);
    // The old runner completes `security`.
    let file = shop.folder("r1").join("state.json");
    let mut state: Value = serde_json::from_str(&read(&file)).unwrap();
    state["steps"]["security"]["status"] = json!("done");
    write(&file, &state.to_string());
    lock.unlock().unwrap();
    shop.shows(&agents[0], &format!("got: {CONTINUE}"));
    until("the gate", || shop.gate_runs().len() == 2);
    sleep(Duration::from_secs(1));
    assert_eq!(shop.option(&agents[1], "@loopness-review-continue"), "");
    assert!(!shop.screen(&agents[1]).contains("got:"));

    // The review stops while the new runner waits: it starts no gate.
    shop.stop();
    until("the end of the second runner", || {
        let log = read(&shop.folder("r1").join("runner.log"));
        log.matches("runner: the session ended").count() == 2
    });
    lock.lock().unwrap();
    shop.start();
    shop.run(lead, &["review", "stop", "r1"]);
    lock.unlock().unwrap();
    shop.status("r1", "runner", "stopped");
    sleep(Duration::from_secs(1));
    assert_eq!(shop.gate_runs().len(), 2);
    assert_eq!(shop.windows(), ["agents", lead]);
}

#[test]
fn sc532_the_files_of_a_runner_before() {
    let shop = Shop::parts(&["api"], "");
    shop.open_reviewer("api");
    let lead = "codereview-api";
    let file = |name: &str| shop.folder("r1").join(name);
    // A new review in the folder of a review before.
    std::fs::create_dir_all(shop.folder("r1")).unwrap();
    write(&file("message.txt"), "PARTS DONE — old");
    write(&file("gate.stop"), "");
    write(&shop.sandbox.path("work/shop/wait"), "");
    shop.review("api", "r1", "correctness,scenarios,tests");
    shop.status("r1", "security", "running");
    assert!(!file("message.txt").exists());
    assert!(!file("gate.stop").exists());
    // A restore whose runner before left the file.
    shop.stop();
    shop.runner_ended("r1");
    write(&file("gate.stop"), "");
    shop.start();
    until("the gate again", || shop.gate_runs().len() == 2);
    std::fs::remove_file(shop.sandbox.path("work/shop/wait")).unwrap();
    until("the end of the gate", || {
        shop.step("r1", "gate")["status"] != "running"
    });
    assert_eq!(shop.step("r1", "gate")["status"], "green");
    shop.result("r1", "security", 0);
    shop.shows(lead, "got: PARTS DONE");
    until("the end of the message", || !file("message.txt").exists());
    assert!(!shop.screen(lead).contains("DONE — old"));

    // The old runner gives the lead the message while the new runner waits.
    shop.stop();
    write(&file("message.txt"), "PARTS DONE — late");
    let lock = shop.lock("r1");
    shop.start();
    std::fs::remove_file(file("message.txt")).unwrap();
    lock.unlock().unwrap();
    until("the end of the new runner", || {
        read(&file("runner.log")).contains("runner: the review is complete")
    });
    sleep(Duration::from_secs(1));
    assert!(!shop.screen(lead).contains("got:"), "{}", shop.screen(lead));
}

#[test]
fn sc532_a_stop_while_a_part_starts() {
    let shop = Shop::parts(&["api"], "");
    shop.open_reviewer("api");
    let part = "codereview-api-security";
    // The CLI of the part shows no input line: the runner waits, and the part has no prompt.
    shop.fake(".fake-quiet", true);
    shop.review("api", "r1", "correctness,scenarios,tests");
    until("the pane of the part", || shop.find(part, false).is_some());
    shop.shows(part, "fake claude");
    assert_eq!(shop.step("r1", "security")["status"], "waiting");

    shop.stop();
    let workspace = shop.workspace();
    saved(&workspace, part, "part");
    shop.runner_ended("r1");
    assert_eq!(shop.step("r1", "security")["status"], "waiting");
    shop.fake(".fake-quiet", false);
    shop.start();

    let prompt = format!(
        "got: /codereview part security {}",
        shop.folder("r1").display()
    );
    shop.shows(part, &prompt);
    shop.status("r1", "security", "running");
    assert_eq!(shop.windows(), ["agents", "codereview-api", part]);
    assert_eq!(shop.screen(part).matches("got:").count(), 1);

    // The person closes the pane of the lead: the runner ends. The stop file ends its tries.
    let lead = shop.pane("codereview-api");
    shop.server.raw(&["kill-pane", "-t", &lead.0]);
    shop.result("r1", "security", 0);
    shop.status("r1", "runner", "done");
    write(&shop.folder("r1").join("stop"), "");
    let log = shop.folder("r1").join("runner.log");
    until("the end of the tries", || {
        read(&log).contains("message to codereview-api (send exit 2): PARTS DONE")
    });
}

#[test]
fn sc533_a_reviewer_that_cannot_come_back() {
    let shop = Shop::parts(&["api"], "");
    shop.run("architect", &["pane", "open", "api"]);
    shop.open_reviewer("api");
    shop.review("api", "r1", "correctness,scenarios,tests");
    shop.status("r1", "security", "running");
    shop.stop();
    let workspace = shop.workspace();
    let check = |cause: &str| {
        let screen = shop.start().replace('\n', "");
        let note = format!("codereview-api: its pane did not come back: {cause}");
        assert!(screen.contains(&note), "{screen}");
        assert_eq!(screen.matches("its pane did not").count(), 1, "{screen}");
        assert!(screen.contains("is restored: 2 agents."), "{screen}");
        assert_eq!(shop.windows(), ["agents"]);
        assert_eq!(shop.server.columns("shop").concat().len(), 2);
        shop.stop();
    };
    let change = |change: &dyn Fn(&mut Vec<Value>)| {
        let mut workspace = workspace.clone();
        change(workspace["panes"].as_array_mut().unwrap());
        write(&shop.sandbox.path(WORKSPACE), &workspace.to_string());
    };

    change(&|panes| panes.retain(|pane| pane["kind"] != "lead"));
    check("the workspace does not have its lead.");
    change(&|panes| {
        let lead = panes.iter_mut().find(|pane| pane["kind"] == "lead");
        lead.unwrap()["options"] = json!({});
    });
    check("the workspace does not have the services of its review.");
    let folder = shop.sandbox.path(CODEREVIEW);
    let moved = shop.sandbox.path("work/shop/.loopness/moved");
    std::fs::rename(&folder, &moved).unwrap();
    change(&|_| {});
    check("the folder of `codereview` does not exist");
    std::fs::rename(&moved, &folder).unwrap();

    // A name that is not the name of a reviewer.
    for name in ["other", "codereview-a.b", "codereview-A"] {
        change(&|panes| {
            panes.retain(|pane| pane["kind"] != "box" && pane["kind"] != "part");
            let lead = panes.iter_mut().find(|pane| pane["kind"] == "lead");
            lead.unwrap()["name"] = json!(name);
        });
        let screen = shop.start();
        let note = "its pane did not come back: it is not the name of a reviewer.";
        assert!(screen.contains(&format!("{name}: {note}")), "{screen}");
        assert_eq!(shop.windows(), ["agents"], "{name}");
        shop.stop();
    }
}

#[test]
fn sc533_a_pane_with_the_name_or_the_options_of_a_different_pane() {
    let shop = Shop::parts(&["api", "web"], "");
    shop.run("architect", &["pane", "open", "api"]);
    shop.open_reviewer("api");
    shop.review("api", "r1", "correctness,scenarios,tests");
    shop.status("r1", "security", "running");
    shop.stop();
    shop.runner_ended("r1");
    let workspace = read(&shop.sandbox.path(WORKSPACE));
    // A part with the name of a service that has no pane.
    shop.change_panes("part", |pane| pane["name"] = json!("web"));
    let screen = shop.start();
    assert!(
        screen.contains("web: its pane did not come back: it is not the name of a part."),
        "{screen}"
    );
    assert!(shop.find("web", false).is_none());
    let output = process::output(&mut shop.command("architect", &["send", "web", "hello"]));
    assert_eq!(output.unwrap().status.code(), Some(2));
    shop.stop();

    // The lead of the box and of the part is the pane of a service.
    write(&shop.sandbox.path(WORKSPACE), &workspace);
    shop.change_panes("box", |pane| pane["name"] = json!("api"));
    shop.change_panes("part", |pane| {
        pane["name"] = json!("api-security");
        pane["options"]["@loopness-review-lead"] = json!("api");
    });
    let screen = shop.start();
    assert!(
        screen.contains("api: its pane did not come back: the workspace does not have its lead."),
        "{screen}"
    );
    assert!(shop.find("api", true).is_none());
    assert!(shop.find("api-security", false).is_none());
    shop.stop();

    // The pane of the service has the options of a lead and of a part.
    write(&shop.sandbox.path(WORKSPACE), &workspace);
    shop.change_panes("agent", |pane| {
        let options = pane["options"].as_object_mut().unwrap();
        for (name, value) in [
            ("@loopness-review-close", "1000"),
            ("@loopness-review", "api"),
            ("@loopness-review-lead", "codereview-api"),
            ("@loopness-review-part", "security"),
        ] {
            options.insert(name.to_string(), json!(value));
        }
    });
    shop.start();
    sleep(Duration::from_secs(1));
    for agent in ["architect", "api"] {
        for option in [
            "@loopness-review-close",
            "@loopness-review",
            "@loopness-review-lead",
            "@loopness-review-part",
            "@loopness-review-continue",
        ] {
            assert_eq!(shop.option(agent, option), "", "{agent} {option}");
        }
    }
    assert!(!shop.log().contains("closed (scheduled)"));
}

/// The names of the files in `folder`, also in its folders. Not `INDEX.md`: the close of each reviewer
/// writes it into `tasks/`.
fn files(folder: &std::path::Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files(&path));
        }
        found.push(path);
    }
    found.retain(|path| !path.ends_with("INDEX.md"));
    found.sort();
    found
}

/// A session with the reviewer `codereview-api`, whose review `r1` ran at the stop, and the folder
/// `outside` with the same state. The part waits: a runner would start its CLI.
fn stopped_review() -> (Shop, PathBuf) {
    let shop = Shop::parts(&["api"], "");
    shop.open_reviewer("api");
    write(&shop.sandbox.path("work/shop/wait"), "");
    shop.review("api", "r1", "correctness,scenarios,tests");
    shop.status("r1", "security", "running");
    shop.stop();
    shop.runner_ended("r1");
    std::fs::remove_file(shop.sandbox.path("work/shop/wait")).unwrap();
    let mut workspace = shop.workspace();
    let panes = workspace["panes"].as_array_mut().unwrap();
    panes.retain(|pane| pane["kind"] != "part");
    write(&shop.sandbox.path(WORKSPACE), &workspace.to_string());
    let outside = shop.sandbox.real("work").join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    (shop, outside)
}

/// Start the session. The reviewer comes back with 1 note with the cause `cause`, and nothing of its
/// review starts. `folders` do not change, also at the close of the reviewer.
fn does_not_continue(shop: &Shop, cause: &str, folders: &[&std::path::Path]) {
    let workspace = read(&shop.sandbox.path(WORKSPACE));
    let before: Vec<_> = folders.iter().map(|folder| files(folder)).collect();
    let gates = shop.gate_runs();
    let screen = shop.start();
    let note = format!("codereview-api: its review did not continue: {cause}.");
    assert_eq!(screen.matches(&note).count(), 1, "{note}\n{screen}");
    sleep(Duration::from_secs(1));
    assert_eq!(shop.windows(), ["agents", "codereview-api"], "{cause}");
    assert_eq!(shop.option("codereview-api", "@loopness-review-folder"), "");
    shop.run(
        "architect",
        &["reviewer", "close", "codereview-api", "--force"],
    );
    let after: Vec<_> = folders.iter().map(|folder| files(folder)).collect();
    assert_eq!(after, before, "{cause}");
    assert_eq!(shop.gate_runs(), gates, "{cause}");
    shop.stop();
    write(&shop.sandbox.path(WORKSPACE), &workspace);
}

#[test]
fn sc535_a_review_folder_outside_the_tasks() {
    let (shop, outside) = stopped_review();
    let state: Value = serde_json::from_str(&read(&shop.folder("r1").join("state.json"))).unwrap();
    let tasks = shop.sandbox.real(CODEREVIEW).join("tasks");
    std::os::unix::fs::symlink(&outside, tasks.join("link")).unwrap();
    let cause = "the review folder is not in the tasks folder of codereview";
    let up = "../".repeat(tasks.components().count());
    let rest = outside.strip_prefix("/").unwrap().display().to_string();
    for folder in [
        outside.display().to_string(),
        format!("{}/{up}{rest}", tasks.display()),
        tasks.join("link").display().to_string(),
        tasks.display().to_string(),
    ] {
        let mut state = state.clone();
        state["review"]["folder"] = json!(folder);
        state["steps"]["security"]["status"] = json!("waiting");
        write(&outside.join("state.json"), &state.to_string());
        write(&outside.join("message.txt"), "a text");
        shop.change_panes("lead", |pane| {
            pane["options"]["@loopness-review-folder"] = json!(folder);
        });
        does_not_continue(&shop, cause, &[&outside, &tasks]);
    }
}

#[test]
fn sc535_a_review_folder_with_wrong_values() {
    let (shop, outside) = stopped_review();
    let folder = shop.folder("r1");
    let state = read(&folder.join("state.json"));
    let check = |cause: &str| {
        does_not_continue(
            &shop,
            cause,
            &[&outside, &shop.sandbox.real(CODEREVIEW).join("tasks")],
        );
        write(&folder.join("state.json"), &state);
    };

    let wrong = "its `state.json` is the state of a different review";
    shop.change_state("r1", |state| state["review"]["lead"] = json!("api"));
    check(wrong);
    let other = outside.display().to_string();
    shop.change_state("r1", |state| state["review"]["folder"] = json!(other));
    check(wrong);
    shop.change_state("r1", |state| {
        state["review"]["services"][0]["name"] = json!("../../../../../../outside/api");
    });
    check("a service of the review is not in loopness.toml");

    write(&folder.join("state.json"), "{");
    check("loopness cannot read its `state.json`");

    // A symbolic link in the folder, or in the folder of the report of the gate.
    let target = outside.join("target");
    write(&target, "a text of the person");
    let link = |name: &str| {
        let _ = std::fs::remove_file(folder.join(name));
        std::os::unix::fs::symlink(&target, folder.join(name)).unwrap();
    };
    for name in ["runner.log", "gate-api/gate.md"] {
        link(name);
        check("the review folder has a symbolic link");
        assert_eq!(read(&target), "a text of the person");
        std::fs::remove_file(folder.join(name)).unwrap();
    }

    // A folder that is gone.
    let moved = folder.with_file_name("moved");
    std::fs::rename(&folder, &moved).unwrap();
    does_not_continue(&shop, "the review folder does not exist", &[&outside]);
    std::fs::rename(&moved, &folder).unwrap();

    // The CLI of a part starts in the folder of the config. A link in a folder of the lead is not a
    // problem: the runner does not write there.
    std::fs::create_dir_all(folder.join("probes")).unwrap();
    std::os::unix::fs::symlink(&target, folder.join("probes/link")).unwrap();
    write(&outside.join(".fake-args"), "");
    shop.change_state("r1", |state| {
        state["review"]["codereview"] = json!(other);
        state["steps"]["security"]["status"] = json!("waiting");
    });
    let starts = shop.args().lines().count();
    shop.start();
    shop.shows("codereview-api-security", "got: /codereview part security");
    assert_eq!(read(&outside.join(".fake-args")), "");
    assert_eq!(shop.args().lines().count(), starts + 2, "{}", shop.args());
}

#[test]
fn sc534_no_part_waits_for_a_part_of_a_different_review() {
    // The old key has no effect.
    let shop = Shop::parts(&["api", "web"], "part_limit = 1\n");
    shop.open_reviewer("api");
    shop.open_reviewer("web");
    shop.review("api", "r1", "correctness,scenarios,tests");
    shop.status("r1", "gate", "green");
    shop.status("r1", "security", "running");
    let (first, second) = ("codereview-api-security", "codereview-web-correctness");
    shop.session(first, "P1", "busy");
    write(&shop.sandbox.path("work/shop/wait"), "");
    shop.review("web", "r2", "scenarios,tests,security");
    until("the gate of web", || shop.gate_runs().len() == 2);
    assert_eq!(shop.step("r2", "correctness")["status"], "waiting");
    shop.stop();
    // The part does not get its message: its CLI shows a dialog.
    shop.fake(".fake-dialog", true);

    shop.start();

    shop.shows(first, "enter to confirm");
    until("the gate of web again", || shop.gate_runs().len() == 3);
    assert!(shop.find(second, false).is_none());
    // The CLI of the first part keeps its dialog, and a new CLI has none.
    shop.fake(".fake-dialog", false);
    std::fs::remove_file(shop.sandbox.path("work/shop/wait")).unwrap();
    shop.shows(second, "got: /codereview part correctness");
    shop.status("r2", "correctness", "running");
    assert_eq!(shop.option(first, "@loopness-review-continue"), "1");
    let pane = shop.pane(first);
    shop.server.raw(&["respawn-pane", "-k", "-t", &pane.0]);
    shop.shows(first, &format!("got: {CONTINUE}"));
}

#[test]
fn sc594_a_restore_starts_the_idle_time_again() {
    let shop = Shop::new(&["api"], "");
    shop.run("architect", &["pane", "open", "api"]);
    shop.open_reviewer("api");
    let lead = "codereview-api";
    let since = "@loopness-idle-since";
    let told = "@loopness-review-idle-told";
    shop.session(lead, "R1", "idle");
    shop.session("api", "A1", "idle");
    let stop = now();
    for agent in ["api", lead] {
        shop.set(agent, since, &(stop - 3600).to_string());
    }
    shop.set(lead, told, &(stop - 60).to_string());

    shop.stop();
    shop.start();

    for agent in ["api", lead] {
        let time: u64 = shop.option(agent, since).parse().expect("the time");
        assert!(time >= stop, "{agent}: {time} is before {stop}");
    }
    assert_eq!(shop.option(lead, "@loopness-review"), "api");
    assert_eq!(
        shop.option(lead, told),
        "",
        "the new idle time gets its message"
    );
}
