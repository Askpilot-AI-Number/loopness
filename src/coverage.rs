//! The coverage of a coverage build (S13a, `docs/quality.md`). cargo-llvm-cov builds with
//! `--cfg coverage`, and a normal build has no code of this module. The profiler runtime writes the
//! coverage when the program exits. But tmux stops a long program (the board loop, `loopness init`
//! that waits for an answer) with SIGHUP (tmux 3.7c and 3.5a), and `Tmux.attach` replaces the
//! process with `exec`. Then the runtime writes nothing, so these functions write the coverage first
//! (SC295).

unsafe extern "C" {
    /// The function of the profiler runtime that writes the coverage file.
    fn __llvm_profile_write_file() -> i32;
    fn signal(number: i32, handler: usize) -> usize;
    fn raise(number: i32) -> i32;
    fn atexit(function: extern "C" fn()) -> i32;
}

/// SIGHUP and SIGTERM: the same numbers on Linux and macOS.
const SIGNALS: [i32; 2] = [1, 15];
/// `SIG_DFL` and `SIG_IGN` on Linux and macOS.
const DEFAULT: usize = 0;
const IGNORE: usize = 1;

/// Write the coverage of this process now.
pub fn save() {
    // SAFETY: a coverage build links the profiler runtime, which has this function.
    unsafe {
        __llvm_profile_write_file();
    }
}

/// On SIGHUP and SIGTERM: write the coverage, then end with the signal, as a normal build. A popup
/// gives tmux the number of the signal (`src/ui/dialog.rs`).
pub fn save_on_signal() {
    extern "C" fn stop(number: i32) {
        // A second signal in the write would make the coverage file corrupt.
        ignore();
        save();
        // The signal waits until this handler returns. Then its default action ends the process.
        // SAFETY: `SIG_DFL` is a valid handler.
        unsafe {
            signal(number, DEFAULT);
            raise(number);
        }
    }
    extern "C" fn quiet() {
        ignore();
    }
    for number in SIGNALS {
        // SAFETY: `stop` is a C function with the signature of a signal handler.
        unsafe {
            signal(number, stop as extern "C" fn(i32) as usize);
        }
    }
    // The exit runs the last function of `atexit` first, so this one runs before the runtime
    // writes the coverage: a signal in that write would make the file corrupt.
    // SAFETY: `quiet` is a C function with no argument.
    unsafe {
        atexit(quiet);
    }
}

/// Ignore SIGHUP and SIGTERM.
fn ignore() {
    for number in SIGNALS {
        // SAFETY: `SIG_IGN` is a valid handler.
        unsafe {
            signal(number, IGNORE);
        }
    }
}
