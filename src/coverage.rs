//! The coverage of a coverage build (S13a, `docs/quality.md`). cargo-llvm-cov builds with
//! `--cfg coverage`, and a normal build has no code of this module. The profiler runtime writes the
//! coverage when the program exits. But tmux stops a long program (the board loop, `loopness init`
//! that waits for an answer) with SIGHUP (tmux 3.7c and 3.5a), and `Tmux.attach` replaces the
//! process with `exec`. Then the runtime writes nothing, so these functions write the coverage first
//! (SC295).

use libc::{SIG_BLOCK, SIG_DFL, SIG_SETMASK, SIGHUP, SIGTERM, sighandler_t};
use std::io::{PipeReader, Read};
use std::mem::{MaybeUninit, forget};
use std::os::fd::IntoRawFd;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Mutex, MutexGuard};

unsafe extern "C" {
    /// The function of the profiler runtime that writes the coverage file.
    fn __llvm_profile_write_file() -> i32;
}

const SIGNALS: [i32; 2] = [SIGHUP, SIGTERM];

/// The lock of the coverage file: 2 writes at the same time, or an end of the program in a write, make
/// the file corrupt.
static FILE: Mutex<()> = Mutex::new(());
/// The input of the pipe from the signal handler to the thread that writes the coverage.
static PIPE: AtomicI32 = AtomicI32::new(-1);
/// The number of the signal that came. 0: no signal.
static CAME: AtomicI32 = AtomicI32::new(0);

fn lock() -> MutexGuard<'static, ()> {
    FILE.lock().expect("a write of the coverage does not panic")
}

/// Write the coverage of this process now. No other write starts before the caller drops the result.
fn write_file() -> MutexGuard<'static, ()> {
    let file = lock();
    // SAFETY: a coverage build links the profiler runtime, which has this function.
    unsafe {
        __llvm_profile_write_file();
    }
    file
}

/// Set the action of the signals.
fn action(action: sighandler_t) {
    for number in SIGNALS {
        // SAFETY: the callers give `SIG_DFL` or `stop`, a function with the signature of a handler.
        unsafe {
            libc::signal(number, action);
        }
    }
}

/// The signal handler. It does only steps that are safe in a handler.
extern "C" fn stop(number: i32) {
    CAME.store(number, Ordering::SeqCst);
    // SAFETY: a signal handler can call `write`, and the pipe stays open until the program ends.
    unsafe {
        libc::write(PIPE.load(Ordering::SeqCst), c"!".as_ptr().cast(), 1);
    }
}

fn catch() {
    action(stop as extern "C" fn(i32) as sighandler_t);
}

/// The time between `save` and the end of the process with `exec`: no other write of the coverage
/// starts, and a signal has its default action. If the `exec` fails, the drop ends this time.
#[must_use]
pub struct Saved {
    _file: MutexGuard<'static, ()>,
}

impl Drop for Saved {
    fn drop(&mut self) {
        catch();
    }
}

/// Write the coverage of this process before an `exec`. The caller keeps the result until the `exec`
/// failed. A signal that came before the end of this function ends the process here.
pub fn save() -> Saved {
    let file = write_file();
    // The coverage is complete, so a signal can end the process at once from now on.
    action(SIG_DFL);
    // The thread `end` cannot end the process: it waits for the lock, and the `exec` stops it.
    // SAFETY: `raise` takes each number. The number 0 is no signal, and it does nothing.
    unsafe {
        libc::raise(CAME.load(Ordering::SeqCst));
    }
    Saved { _file: file }
}

/// On SIGHUP and SIGTERM: write the coverage, then end with the signal, as a normal build. A popup
/// gives tmux the number of the signal (`src/ui/dialog.rs`).
///
/// A thread writes the coverage, not the signal handler: the runtime calls `malloc`. If the signal
/// comes in a call of `malloc`, the thread of that call has the lock of the heap. A handler that calls
/// `malloc` then waits for its own thread, for ever.
pub fn save_on_signal() {
    extern "C" fn quiet() {
        forget(lock());
    }
    // A program that loopness starts gets no pipe and no handler: `exec` removes both.
    let (signals, input) = std::io::pipe().expect("a pipe at the start of the program");
    PIPE.store(input.into_raw_fd(), Ordering::SeqCst);
    // The new thread gets the signal mask of this one, so it never runs the handler. A handler in that
    // thread could store the number after `save` read it.
    let mut blocked = MaybeUninit::uninit();
    let mut before = MaybeUninit::uninit();
    // SAFETY: `sigemptyset` fills the first mask, and `pthread_sigmask` fills the second one.
    unsafe {
        libc::sigemptyset(blocked.as_mut_ptr());
        for number in SIGNALS {
            libc::sigaddset(blocked.as_mut_ptr(), number);
        }
        libc::pthread_sigmask(SIG_BLOCK, blocked.as_ptr(), before.as_mut_ptr());
        std::thread::spawn(move || end(signals));
        libc::pthread_sigmask(SIG_SETMASK, before.as_ptr(), null_mut());
    }
    catch();
    // The exit runs the last function of `atexit` first, so this one runs before the runtime
    // writes the coverage: `end` then waits for the lock, and it does not stop that write.
    // SAFETY: `quiet` is a C function with no argument.
    unsafe {
        libc::atexit(quiet);
    }
}

/// Wait for a signal. Then write the coverage, and end the program with that signal.
fn end(mut signals: PipeReader) {
    let read = signals.read_exact(&mut [0]);
    read.expect("the input of the pipe stays open");
    // No other write starts before the end of the program.
    forget(write_file());
    action(SIG_DFL);
    // This thread blocks the signal, so the signal goes to the process.
    // SAFETY: `kill` takes each number.
    unsafe {
        libc::kill(libc::getpid(), CAME.load(Ordering::SeqCst));
    }
}
