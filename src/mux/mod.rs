//! The terminal multiplexer. Only this module controls a tmux server. Each other module uses the
//! [`Mux`] trait, so a native Windows backend stays possible (decision D3).

pub mod tmux;

pub use tmux::Tmux;

use anyhow::Result;
use std::path::{Path, PathBuf};

/// The ID of a pane, for example `%3` in tmux.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneId(pub String);

/// The program of a new pane: its folder, its command (the program, then its arguments) and the
/// environment variables that it gets in addition to the environment of the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneSpec {
    pub dir: PathBuf,
    pub command: Vec<String>,
    pub env: Vec<(String, String)>,
}

/// 1 pane of a session, with its position in its window and the values of some pane options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneInfo {
    pub id: PaneId,
    pub window: String,
    pub left: usize,
    pub top: usize,
    pub width: usize,
    pub height: usize,
    /// The program of the pane ended, and the pane stays (`remain-on-exit`).
    pub dead: bool,
    /// The value of each option that the caller asked for, in its order. Empty: not set.
    pub options: Vec<String>,
}

/// The owner of an option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope<'a> {
    Server,
    Session(&'a str),
    Window(&'a str),
}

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

    /// The text on the screen of the pane, with the escape sequences of its colors and attributes.
    fn capture_escaped(&self, pane: &PaneId) -> Result<String>;

    /// Set the pane option `name` (it starts with `@`) to `value`.
    fn set_pane_option(&self, pane: &PaneId, name: &str, value: &str) -> Result<()>;

    /// The value of the pane option `name`. None if nobody set it. An empty value counts as not set.
    fn pane_option(&self, pane: &PaneId, name: &str) -> Result<Option<String>>;

    /// Make each change of the pane options of `pane`, in 1 call when the multiplexer permits it.
    fn update_pane_options(&self, pane: &PaneId, changes: &[PaneOption]) -> Result<()>;

    /// Stop the server and each session on it.
    fn kill_server(&self) -> Result<()>;

    /// The version of the multiplexer program, for example `3.7c`.
    fn version(&self) -> Result<String>;

    /// Make the session `name` with 1 window `window` and 1 pane that runs `spec`. `size` is the
    /// width and the height of the window: None for the default of the multiplexer. The panes of the
    /// window stay open when their programs end, also a program that ends at once. The session has
    /// `options`, each a name and a value, from its first moment.
    fn create_session(
        &self,
        name: &str,
        window: &str,
        size: Option<(usize, usize)>,
        spec: &PaneSpec,
        options: &[(&str, &str)],
    ) -> Result<PaneId>;

    /// Make a new pane from a part of `target`: at its right (`side`) or below it. `percent` is the
    /// part of `target` that the new pane gets: None for the half. The focus does not change.
    fn split(
        &self,
        target: &PaneId,
        side: bool,
        percent: Option<usize>,
        spec: &PaneSpec,
    ) -> Result<PaneId>;

    /// Start `spec` again in a pane whose program ended.
    fn respawn(&self, pane: &PaneId, spec: &PaneSpec) -> Result<()>;

    fn kill_pane(&self, pane: &PaneId) -> Result<()>;

    /// Make a new window `name` in the session `session` with 1 pane that runs `spec`. The window
    /// that the person sees does not change. The pane stays open when its program ends, also a
    /// program that ends at once.
    fn new_window(&self, session: &str, name: &str, spec: &PaneSpec) -> Result<PaneId>;

    /// Close the window of the pane `pane`, with each pane of it.
    fn kill_window(&self, pane: &PaneId) -> Result<()>;

    fn kill_session(&self, name: &str) -> Result<()>;

    /// Each pane of the session `session` (or of the window, for a window ID such as `@3`), with the
    /// values of the pane options `options`.
    fn panes(&self, session: &str, options: &[&str]) -> Result<Vec<PaneInfo>>;

    /// The layout text of the window, with its width and its height.
    fn layout(&self, window: &str) -> Result<(String, usize, usize)>;

    /// Give the window the layout `text`: a checksum, a comma and the layout of the cells.
    fn select_layout(&self, window: &str, text: &str) -> Result<()>;

    /// When the window still has the layout `from`, make the swaps `swaps`, then give it the layout
    /// `to`, in 1 step of the multiplexer. With a different layout or a zoom, nothing changes, and that
    /// is no error. After the swaps, the list of the panes must have the order of `to`
    /// (`layout::swaps`): `select-layout` ignores the IDs in the text.
    fn change_layout(&self, window: &str, from: &str, swaps: &[(u32, u32)], to: &str)
    -> Result<()>;

    /// The 2 panes change places. The focus does not change.
    fn swap(&self, a: &PaneId, b: &PaneId) -> Result<()>;

    fn set_option(&self, scope: Scope, name: &str, value: &str) -> Result<()>;

    /// Run a shell command in the background, in the server.
    fn run_background(&self, command: &str) -> Result<()>;

    /// Show the session `name` in the terminal of this process. In a pane of the same server, the
    /// client changes its session. On success, this function does not return on Linux and macOS.
    fn attach(&self, name: &str) -> Result<()>;

    /// The value of the format `format` for the target `target` (a pane, a window or a session).
    fn display(&self, target: &str, format: &str) -> Result<String>;

    /// The width and the height of the client `client`.
    fn client_size(&self, client: &str) -> Result<(usize, usize)>;

    /// Show a popup of `width` x `height` cells in the middle of the screen of the client, with
    /// the program `command` (the program and its arguments) in it. Wait until the program ends,
    /// and give its exit code. A client that shows a popup already gives 0.
    fn popup(&self, client: &str, width: usize, height: usize, command: &[&str]) -> Result<i32>;

    /// A mouse event `key` (for example `MouseDown1Control0`) runs the shell command `command` in
    /// the background. In `command`, `#{pane_id}` is the pane of the event.
    fn bind_mouse(&self, key: &str, command: &str) -> Result<()>;

    /// The pane fills its window. In a window with a zoom, the zoom ends.
    fn zoom(&self, pane: &PaneId) -> Result<()>;

    /// Show `text` in the message line of the client for a short time.
    fn message(&self, client: &str, text: &str) -> Result<()>;

    /// The screen of the pane, with `lines` lines of its scrollback above it.
    fn capture_lines(&self, pane: &PaneId, lines: usize) -> Result<String>;

    /// The window of the pane becomes the current window, and the pane the active pane.
    fn focus(&self, pane: &PaneId) -> Result<()>;

    /// The names of the clients that show the session `session`: the client with the newest
    /// activity first.
    fn clients(&self, session: &str) -> Result<Vec<String>>;
}
