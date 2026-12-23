//! loopness runs a plan, build and review loop of AI coding agents in tmux.
//!
//! This crate is the library of the `loopness` binary. `docs/ARCHITECTURE.md` gives the modules
//! that each session of `docs/ROADMAP.md` adds.

// Only `src/output.rs` prints: `println!` and `eprintln!` stop the program when the output is closed.
#![deny(clippy::print_stdout, clippy::print_stderr)]
// Only `src/process.rs` starts a process (`clippy.toml`).
#![deny(clippy::disallowed_methods)]

pub mod access;
pub mod agentcli;
pub mod assets;
pub mod board;
pub mod catalog;
pub mod cli;
pub mod config;
#[cfg(all(coverage, unix))]
pub mod coverage;
pub mod detect;
pub mod exec;
pub mod init;
pub mod lockfile;
pub mod messaging;
pub mod mux;
// On Windows, loopness runs in WSL, as for `selfupdate`.
#[cfg(not(windows))]
pub mod offer;
pub mod output;
pub mod packs;
pub mod process;
pub mod project;
pub mod pull;
pub mod review;
// On Windows, loopness runs in WSL: `self-update` runs there (`main.rs`).
#[cfg(not(windows))]
pub mod selfupdate;
pub mod session;
pub mod ui;
pub mod vcs;

/// The version of loopness, from `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
