//! The queue of the gates (`docs/scenarios/gate.md`, "The queue of the gates"): a full test suite can
//! use much memory, so no more than `[reviewers] gate_limit` gates of the computer run their tests at
//! the same time. The other gates wait.
//!
//! A place is a lock of the system on a file in the folder `gates` beside the registry. The system
//! releases it at the end of the process, also after `kill -9`. The files stay: a file that goes while
//! a gate opens it gives 2 gates the same place.

use super::parts::{ENV_GATE_STOP, ENV_GATE_WAIT};
use crate::config::registry;
use crate::messaging::log;
use crate::mux::{Mux, PaneId, Tmux};
use crate::output;
use crate::review::parts::now;
use crate::session::panes::pane_of;
use crate::session::{self, Project, named_panes};
use crate::statefile;
use anyhow::{Context, Result, bail};
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

/// The pane option of the agent that started a gate: the last time at which the gate waited, in seconds
/// since 1970. The idle time of a reviewer does not start before it (`src/board/idle.rs`).
pub const WAITED: &str = "@loopness-gate-waited";
/// The time between 2 looks for a free place.
const STEP: Duration = Duration::from_secs(1);
/// The time between 2 tries of `turn.lock`, for 1 `STEP`: a gate has this lock for a short time only.
const TURN_STEP: Duration = Duration::from_millis(50);
/// The steps in a row with no answer of tmux after which its server is gone. 1 error is not a proof: a
/// busy tmux server can refuse a call.
const NO_ANSWER: usize = 10;

/// True when `lock`, the result of `File::try_lock`, is the lock. False: a different process has it.
fn is_locked(lock: Result<(), TryLockError>) -> Result<bool> {
    match lock {
        Ok(()) => Ok(true),
        Err(TryLockError::WouldBlock) => Ok(false),
        Err(TryLockError::Error(error)) => Err(error).context("cannot take a lock of the queue"),
    }
}

/// Take the lock `turn` in 1 `STEP`. False: a different process keeps it, for example a process that a
/// person stopped with Ctrl-Z.
fn take_turn(turn: &File) -> Result<bool> {
    let end = Instant::now() + STEP;
    loop {
        let locked = is_locked(turn.try_lock())?;
        if locked || Instant::now() >= end {
            return Ok(locked);
        }
        sleep(TURN_STEP);
    }
}

/// Take a place in `folder`. With `limit` taken places or more, or with no turn, the result is the cause
/// of the wait. 0: no limit, and no wait.
fn take(folder: &Path, limit: usize) -> Result<Result<File, String>> {
    std::fs::create_dir_all(folder)
        .with_context(|| format!("cannot make the folder {}", folder.display()))?;
    // 1 gate at a time counts and takes: else 2 gates take the last place.
    let path = folder.join("turn.lock");
    let turn = statefile::open_lock(&path)?;
    if limit > 0 && !take_turn(&turn)? {
        let path = path.display();
        return Ok(Err(format!("A different process has the lock {path}.")));
    }
    let (mut free, mut taken) = (None, 0);
    for number in 1.. {
        let path = folder.join(format!("place-{number}.lock"));
        if free.is_some() && !path.exists() {
            break;
        }
        let place = statefile::open_lock(&path)?;
        if is_locked(place.try_lock())? {
            free.get_or_insert(place);
        } else {
            taken += 1;
        }
    }
    let free = free.filter(|_| limit == 0 || taken < limit);
    Ok(free.ok_or_else(|| match taken {
        1 => "1 gate runs on this computer.".to_string(),
        _ => format!("{taken} gates run on this computer."),
    }))
}

/// The place of the gate of `service`, after the wait for it. The gate has it until the result goes.
/// None: loopness cannot use the folder of the places, and the gate runs with no wait.
pub fn place(project: &Project, service: &str) -> Result<Option<File>> {
    let limit = project.config.reviewers.gate_limit;
    let mut wait = None;
    loop {
        match registry::gates().and_then(|folder| take(&folder, limit)) {
            Ok(Ok(place)) => return Ok(Some(place)),
            Ok(Err(cause)) => wait
                .get_or_insert_with(|| Wait::start(project, service, &cause))
                .step()?,
            Err(error) => {
                let text = format!("gate {service}: runs with no wait for a free place: {error:#}");
                output::error("note", &text);
                return Ok(None);
            }
        }
    }
}

/// The wait of a gate.
struct Wait {
    /// The file that tells the runner of parts mode that the gate waits.
    file: Option<PathBuf>,
    /// The file whose presence stops the gate.
    stop: Option<PathBuf>,
    /// The pane of the agent that started the gate. None for a gate of the runner.
    pane: Option<OwnPane>,
}

struct OwnPane {
    tmux: Tmux,
    id: PaneId,
    /// The answer of `ask` while the pane is there.
    here: String,
    /// The steps in a row with no answer of tmux.
    no_answer: usize,
}

impl Wait {
    fn start(project: &Project, service: &str, cause: &str) -> Wait {
        let text = format!("gate {service}: waits for a free place. {cause}");
        output::error("note", &text);
        let path = |name| std::env::var_os(name).map(PathBuf::from);
        let stop = path(ENV_GATE_STOP);
        let wait = Wait {
            file: path(ENV_GATE_WAIT),
            // The runner is a job of tmux, and tmux 3.7c gives it the `LOOPNESS_AGENT` of the Architect.
            // It stops its gate with the stop file, and it writes that it is alive.
            pane: match stop {
                Some(_) => None,
                None => own_pane(project),
            },
            stop,
        };
        if let Some(file) = &wait.file {
            let _ = statefile::replace(file, "");
        }
        wait
    }

    /// Wait for 1 step. An error when the review stopped, or when the pane of the agent that started the
    /// gate is gone.
    fn step(&mut self) -> Result<()> {
        let stopped = self.stop.as_ref().is_some_and(|file| file.exists());
        if stopped || self.pane.as_mut().is_some_and(OwnPane::is_gone) {
            bail!("the review stopped: the gate did not start its checks");
        }
        sleep(STEP);
        Ok(())
    }
}

impl OwnPane {
    /// The PID of the tmux server and the ID of the pane `id`: a new server gives the same IDs again. For
    /// a pane that is gone, tmux 3.7c gives an empty ID and exit 0.
    fn ask(tmux: &Tmux, id: &PaneId) -> Result<String> {
        tmux.display(&id.0, "#{pid} #{pane_id}")
    }

    /// True when the pane is gone. The pane gets the time of the wait while it is there.
    fn is_gone(&mut self) -> bool {
        let Ok(answer) = OwnPane::ask(&self.tmux, &self.id) else {
            self.no_answer += 1;
            return self.no_answer >= NO_ANSWER;
        };
        self.no_answer = 0;
        let here = answer == self.here;
        if here {
            // After an error, the next step writes the time again.
            let time = now().to_string();
            let _ = self.tmux.set_pane_option(&self.id, WAITED, &time);
        }
        !here
    }
}

impl Drop for Wait {
    fn drop(&mut self) {
        if let Some(file) = &self.file {
            let _ = std::fs::remove_file(file);
        }
    }
}

/// The pane of the agent that runs this command. None: a person or a program runs it, or no session of
/// the project runs.
fn own_pane(project: &Project) -> Option<OwnPane> {
    let tmux = session::server_of(project).ok()?;
    let panes = named_panes(&tmux, project.session()).ok()?;
    let id = pane_of(&panes, &log::sender())?.id.clone();
    Some(OwnPane {
        here: OwnPane::ask(&tmux, &id).ok()?,
        tmux,
        id,
        no_answer: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_places_of_the_gates() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path().join("gates");
        let take = |limit| take(&folder, limit).unwrap();
        let run = |gates| format!("{gates} gates run on this computer.");
        let first = take(2).expect("the first place");
        let second = take(2).expect("the second place");
        assert_eq!(take(2).unwrap_err(), run(2));
        assert_eq!(take(1).unwrap_err(), run(2));
        // No limit: the gate has a place, and it counts.
        let third = take(0).expect("a place with no limit");
        assert_eq!(take(3).unwrap_err(), run(3));
        // A place in the middle becomes free. The count reads each file after it.
        drop(second);
        assert_eq!(take(2).unwrap_err(), run(2));
        let second = take(3).expect("the free place");
        assert_eq!(take(3).unwrap_err(), run(3));
        drop((first, second, third));
        drop(take(1).expect("each place is free"));
        // The files stay, and there is no file for each gate that ran.
        let files = std::fs::read_dir(&folder).unwrap().count();
        assert_eq!(files, 5, "4 places and the lock of the turn");
    }

    #[test]
    fn a_lock_of_a_different_process_and_an_error() {
        assert!(is_locked(Ok(())).unwrap());
        assert!(!is_locked(Err(TryLockError::WouldBlock)).unwrap());
        // For example a file system with no locks: not a place that a gate has.
        let error = std::io::Error::other("no locks available");
        let error = is_locked(Err(TryLockError::Error(error))).unwrap_err();
        assert_eq!(
            format!("{error:#}"),
            "cannot take a lock of the queue: no locks available"
        );
    }
}
