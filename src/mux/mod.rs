//! The terminal multiplexer. Only this module controls a tmux server. Each other module uses the
//! [`Mux`] trait, so a native Windows backend stays possible (decision D3).

pub mod tmux;

pub use tmux::Tmux;

use anyhow::Result;
use std::path::Path;

/// The ID of a pane, for example `%3` in tmux.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneId(pub String);

/// A change of a pane option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneOption {
    /// Set the option to the value.
    Set(&'static str, String),
    /// Set the option to the result of a tmux format, for example a sum.
    Format(&'static str, String),
    /// Remove the option.
    Unset(&'static str),
}

/// The operations of loopness on a multiplexer server.
pub trait Mux {
    /// True if the server has a session with the name `name`.
    fn has_session(&self, name: &str) -> Result<bool>;

    /// Make a session `name` with 1 pane. The pane runs `command` (the program, then its
    /// arguments) in the folder `dir`. The result is the ID of the pane.
    fn new_session(&self, name: &str, dir: &Path, command: &[&str]) -> Result<PaneId>;

    /// Type `text` into the pane. Each character is text: no word is a key name.
    fn send_text(&self, pane: &PaneId, text: &str) -> Result<()>;

    /// Push the Enter key in the pane.
    fn send_enter(&self, pane: &PaneId) -> Result<()>;

    /// The text on the screen of the pane.
    fn capture(&self, pane: &PaneId) -> Result<String>;

    /// Set the pane option `name` (it starts with `@`) to `value`.
    fn set_pane_option(&self, pane: &PaneId, name: &str, value: &str) -> Result<()>;

    /// The value of the pane option `name`. None if nobody set it. An empty value counts as not set.
    fn pane_option(&self, pane: &PaneId, name: &str) -> Result<Option<String>>;

    /// Make each change of the pane options of `pane`, in 1 call when the multiplexer permits it.
    fn update_pane_options(&self, pane: &PaneId, changes: &[PaneOption]) -> Result<()>;

    /// Stop the server and each session on it.
    fn kill_server(&self) -> Result<()>;
}
