//! The start of a process. Each start in loopness goes through this module (`docs/ARCHITECTURE.md`).
//!
//! On macOS, Rust 1.100.1 makes a pipe in 2 steps: the pipe, and then the mark that a new process
//! does not get it. A process that an other thread starts between the 2 steps gets a copy of the
//! pipe, and the reader of the pipe then waits for the end of that process. So only 1 thread at a
//! time starts a process. A process that runs stops no other start.

use std::io::Result;
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::Mutex;

static START: Mutex<()> = Mutex::new(());

/// Start `command`.
#[expect(
    clippy::disallowed_methods,
    reason = "the 1 start of a process in loopness"
)]
pub fn start(command: &mut Command) -> Result<Child> {
    // No thread panics while it starts a process: the release profile has `panic = "abort"`.
    let _start = START.lock().expect("a start of a process does not panic");
    command.spawn()
}

/// Run `command` with no input, and give its output and its error output.
pub fn output(command: &mut Command) -> Result<Output> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    start(command)?.wait_with_output()
}

/// Run `command`, and give its exit status.
pub fn status(command: &mut Command) -> Result<ExitStatus> {
    start(command)?.wait()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    /// The time between the 2 steps of a pipe is too short for a test. So the test itself is the
    /// start that runs now: it holds the lock of a start.
    #[test]
    fn sc579_a_start_waits_for_the_start_before_it() {
        let (sender, ends) = mpsc::channel();
        let first = START.lock().unwrap();
        let second = std::thread::spawn(move || {
            let mut command = Command::new("sh");
            let echo = output(command.args(["-c", "echo text; echo error >&2"]));
            sender.send(echo.unwrap()).unwrap();
        });
        assert!(ends.recv_timeout(Duration::from_millis(500)).is_err());
        drop(first);
        let echo = ends.recv().unwrap();
        second.join().unwrap();
        assert_eq!(echo.stdout, b"text\n");
        assert_eq!(echo.stderr, b"error\n");

        // A start does not wait for the end of a program that runs.
        let mut long = start(Command::new("sleep").arg("30")).unwrap();
        let code = status(Command::new("sh").args(["-c", "exit 3"])).unwrap();
        assert_eq!(code.code(), Some(3));
        assert!(long.try_wait().unwrap().is_none());
        long.kill().unwrap();
        long.wait().unwrap();
    }
}
