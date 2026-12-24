//! The model check (`docs/scenarios/catalog.md`): the model list of the account from the model
//! command of a CLI, for a CLI that keeps no model file. The board pane runs the command in the
//! background, and `loopness init` runs it when there is no kept list.
//!
//! The internal command `model-check` does 1 run. tmux stops the board pane with a signal, and the
//! pane can then stop no program. `model-check` lives on, and it stops the program.

use crate::access::{ENV_PROGRAM, MARK};
use crate::board::git;
use crate::catalog::{self, Cli, Model};
use crate::config::registry;
use crate::detect::program;
use crate::process;
use crate::review::parts::now;
use crate::session::reviewer;
use crate::statefile::LockFile;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// The variable that stops the check: `0`.
pub const ENV_CHECK: &str = "LOOPNESS_MODEL_CHECK";
/// The variable with the limit of a run in seconds: the tests give a shorter time.
const ENV_TIMEOUT: &str = "LOOPNESS_MODEL_TIMEOUT";
/// The limit of a run of the board pane, and of `loopness init`, in seconds.
const BOARD_LIMIT: f64 = 15.0;
const INIT_LIMIT: f64 = 5.0;
/// The time between 2 good runs, and after a failed run, in seconds.
const DAY: u64 = 24 * 60 * 60;
const HOUR: u64 = 60 * 60;
/// A lock of a process that stopped. A process has the lock only for the write of 1 small file.
const STALE: Duration = Duration::from_secs(60);

/// The kept list: the file of 1 CLI in the folder `registry::model_lists`. `catalog` reads the
/// models of it. The times are seconds since 1970.
#[derive(Default, Serialize, Deserialize)]
struct Kept {
    /// The last good run.
    good: u64,
    /// The last run. After a failed run, it is newer than `good`.
    run: u64,
    models: Vec<Model>,
}

impl Kept {
    /// The kept list at `path`. With no file that loopness can read, it has no run and no model.
    fn load(path: &Path) -> Kept {
        let text = fs::read(path).unwrap_or_default();
        serde_json::from_slice(&text).unwrap_or_default()
    }

    /// Write the list with a temporary file and a rename, so a reader never gets half a file.
    fn save(&self, path: &Path) -> Result<()> {
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&temporary, serde_json::to_string_pretty(self)? + "\n")?;
        Ok(fs::rename(&temporary, path)?)
    }

    /// True when the next run is due at the time `now`.
    fn due(&self, now: u64) -> bool {
        let wait = if self.run == self.good { DAY } else { HOUR };
        now.saturating_sub(self.run) >= wait
    }
}

/// True when loopness can run the model command of `cli`: the CLI has one, its program is on the
/// PATH, and the environment does not stop the check.
fn can_run(cli: &Cli) -> bool {
    cli.model_command.is_some()
        && std::env::var(ENV_CHECK).map_or(true, |value| value != "0")
        && program::find(&cli.program).is_some()
}

/// The check of the board pane: run the model command of `cli` when a run is due.
pub fn check(cli: &Cli) -> Result<()> {
    if can_run(cli) {
        let kept = Kept::load(&cli.kept_list(&registry::model_lists()?));
        if kept.due(now()) {
            refresh(cli, kept.run, BOARD_LIMIT);
        }
    }
    Ok(())
}

/// `cli` with its kept list, for `loopness init`. With no model in the list, the model command runs
/// first.
pub fn listed(cli: &Cli) -> Result<Cli> {
    let folder = registry::model_lists()?;
    let kept = Kept::load(&cli.kept_list(&folder));
    if can_run(cli) && kept.models.is_empty() {
        refresh(cli, kept.run, INIT_LIMIT);
    }
    Ok(cli.with_kept_list(&folder))
}

/// Start `model-check` for `cli`, and wait for its end. `seen` is the time of the last run in the
/// kept list, and `limit` the limit of the run in seconds. A run that fails gives no message.
fn refresh(cli: &Cli, seen: u64, limit: f64) {
    let limit = Duration::from_secs_f64(reviewer::seconds(ENV_TIMEOUT, limit));
    let _ = std::env::current_exe().and_then(|program| {
        process::status(
            Command::new(program)
                .args(["model-check", &cli.key])
                .args([limit.as_millis().to_string(), seen.to_string()])
                .env(ENV_PROGRAM, MARK)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null()),
        )
    });
}

/// The internal command `model-check`: run the model command of the CLI `key` 1 time, with a limit of
/// `limit` milliseconds, and keep its models. When the last run in the file is not `seen`, a
/// different process did the run.
pub fn run(key: &str, limit: u64, seen: u64) -> Result<()> {
    let starter = parent();
    leave_terminal();
    let clis = catalog::clis_without_caches()?;
    let cli = clis.get(key).context("the catalog has no such CLI")?;
    let source = cli.model_command.as_ref();
    let source = source.context("the CLI has no model command")?;
    let path = cli.kept_list(&registry::model_lists()?);
    let start = now();
    let mut kept = {
        let lock = path.with_extension("lock");
        let _lock = LockFile::take(&lock, Duration::ZERO, STALE, "the model check")?;
        let kept = Kept::load(&path);
        if kept.run != seen {
            return Ok(());
        }
        // The time of the run is in the file before the run: a different session then does not run
        // the command too, and a run that fails needs no more change.
        let kept = Kept { run: start, ..kept };
        kept.save(&path)?;
        kept
    };
    let mut command = Command::new(&cli.program);
    git::own_group(command.args(&source.args).stdin(Stdio::null()));
    let limit = Duration::from_millis(limit);
    // SIGKILL at once: a program can ignore SIGTERM, and the person of `init` waits for this process.
    let output = git::answer(&mut command, limit, &|| parent() == starter, &["-KILL"]);
    // The IDs are ASCII. A label can have other bytes, and loopness does not use it.
    let output = output.unwrap_or_default();
    let models = source.models(&String::from_utf8_lossy(&output), &cli.efforts);
    if models.is_empty() {
        return Ok(());
    }
    (kept.good, kept.models) = (start, models);
    kept.save(&path)
}

/// The process that started this one. When it ends, the number changes.
fn parent() -> u32 {
    #[cfg(unix)]
    {
        std::os::unix::process::parent_id()
    }
    // On Windows, loopness runs in WSL.
    #[cfg(not(unix))]
    {
        0
    }
}

/// Make a new session of this process, with no terminal: the model command cannot ask a question,
/// and the end of the board pane sends no signal to this process.
fn leave_terminal() {
    #[cfg(unix)]
    {
        unsafe extern "C" {
            fn setsid() -> i32;
        }
        // SAFETY: `setsid` is a C function of each Unix system with no argument. In a process that
        // is the first of its group, it only gives an error.
        unsafe {
            setsid();
        }
    }
}
