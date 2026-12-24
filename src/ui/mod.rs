//! The user interface in tmux: the buttons of the title line and the popups
//! (`docs/scenarios/buttons.md`).
//!
//! A popup is `tmux display-popup` in the middle of the screen of a client. It runs the hidden
//! command `loopness popup DATA`, which draws the popup and reads the mouse and the keys. The exit
//! code of that command is the answer. The popup stays until the person selects a button.

pub mod buttons;
pub mod dialog;
pub mod form;
pub mod model;
pub mod reviewers;
pub mod sync;
pub mod wait;
pub mod worktree;

use crate::access::{ENV_PROGRAM, MARK};
use crate::messaging::log;
use crate::mux::{Mux, Tmux};
use crate::process;
use crate::statefile;
use anyhow::{Context, Result, bail};
use dialog::{LogView, Popup, View};
use form::{End, Form};
use model::{ModelChoice, ModelView, Selection};
use reviewers::{ReviewersChoice, ReviewersView};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// The data of the program in a popup: a dialog, the loop log of a file, a text file, or the CLI,
/// model and effort popup.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Data {
    Dialog(Popup),
    Log { log: PathBuf },
    Text { file: PathBuf, title: String },
    Model { model: ModelChoice },
    Reviewers { reviewers: ReviewersChoice },
    Sync { sync: sync::SyncChoice },
    CloseTree { close: worktree::CloseChoice },
    Wait { wait: wait::WaitChoice },
}

/// Show the popup on the screen of the client, and wait for the answer.
pub fn ask(tmux: &Tmux, client: &str, popup: &Popup) -> Result<i32> {
    open(tmux, client, &Data::Dialog(popup.clone()), popup.size())
}

/// Show the loop log of the file in a popup, and wait until the person closes it.
pub fn show_log(tmux: &Tmux, client: &str, file: &Path) -> Result<()> {
    let data = Data::Log {
        log: file.to_path_buf(),
    };
    open(tmux, client, &data, LogView::SIZE).map(drop)
}

/// Show the text file `file` with the title `title` in a popup, and wait until the person closes
/// it.
pub fn show_text(tmux: &Tmux, client: &str, file: &Path, title: &str) -> Result<()> {
    let data = Data::Text {
        file: file.to_path_buf(),
        title: title.to_string(),
    };
    open(tmux, client, &data, LogView::SIZE).map(drop)
}

/// Show the CLI, model and effort popup, and wait. The selection after Save, or None.
pub fn ask_model(tmux: &Tmux, client: &str, data: &ModelChoice) -> Result<Option<Selection>> {
    let size = ModelView::new(data.clone()).size(room(tmux, client)?);
    let _ = std::fs::remove_file(&data.result);
    let answer = open(
        tmux,
        client,
        &Data::Model {
            model: data.clone(),
        },
        size,
    )?;
    let text = std::fs::read_to_string(&data.result).ok();
    let _ = std::fs::remove_file(&data.result);
    if answer != dialog::OK {
        return Ok(None);
    }
    let text = text.context("the popup wrote no selection")?;
    Ok(Some(
        serde_json::from_str(&text).context("the selection of the popup is not valid")?,
    ))
}

/// Show the sync popup of a worktree, and wait. The answer: `sync::SYNCED`, `sync::FAILED` or
/// `dialog::CANCEL`.
pub fn ask_sync(tmux: &Tmux, client: &str, data: &sync::SyncChoice) -> Result<i32> {
    let data = Data::Sync { sync: data.clone() };
    open(tmux, client, &data, sync::SIZE)
}

/// Show the close popup of a worktree, and wait. The answer: `worktree::REMOVED`,
/// `worktree::FAILED` or `dialog::CANCEL`.
pub fn ask_close_tree(tmux: &Tmux, client: &str, data: &worktree::CloseChoice) -> Result<i32> {
    let data = Data::CloseTree {
        close: data.clone(),
    };
    open(tmux, client, &data, worktree::SIZE)
}

/// Show the popup of a row of `WAITS` of the board, and wait until the person closes it.
pub fn ask_wait(tmux: &Tmux, client: &str, data: &wait::WaitChoice) -> Result<i32> {
    let size = wait::WaitPopup::size(data);
    open(tmux, client, &Data::Wait { wait: data.clone() }, size)
}

/// Show the reviewers popup, and wait. The selection of each reviewer after Save, or None.
pub fn ask_reviewers(
    tmux: &Tmux,
    client: &str,
    data: &ReviewersChoice,
) -> Result<Option<BTreeMap<String, Selection>>> {
    let size = ReviewersView::new(data.clone()).size(room(tmux, client)?);
    let _ = std::fs::remove_file(&data.result);
    let answer = open(
        tmux,
        client,
        &Data::Reviewers {
            reviewers: data.clone(),
        },
        size,
    )?;
    let text = std::fs::read_to_string(&data.result).ok();
    let _ = std::fs::remove_file(&data.result);
    if answer != dialog::OK {
        return Ok(None);
    }
    let text = text.context("the popup wrote no selection")?;
    Ok(Some(
        serde_json::from_str(&text).context("the selection of the popup is not valid")?,
    ))
}

/// The cells of a row of the widest popup on the screen of the client: the border of tmux takes 1
/// cell at each side.
fn room(tmux: &Tmux, client: &str) -> Result<usize> {
    Ok(tmux.client_size(client)?.0.saturating_sub(2).max(1))
}

fn open(tmux: &Tmux, client: &str, data: &Data, size: (usize, usize)) -> Result<i32> {
    let (screen_width, screen_height) = tmux.client_size(client)?;
    let (width, height) = size;
    // The border of tmux takes 1 cell at each side. tmux shows no popup larger than the screen.
    let width = width.min(screen_width.saturating_sub(2)).max(1) + 2;
    let height = height.min(screen_height.saturating_sub(2)).max(1) + 2;
    let program = std::env::current_exe().context("cannot find the loopness program")?;
    let program = program.to_string_lossy();
    let json = serde_json::to_vec(data)?;
    let data = hex(&json);
    // tmux 3.7c refuses a command of about 16 KiB ("command too long"): large data goes in a file.
    // The popup ends before `popup` returns, so the file is removed after it, also after an error.
    if data.len() <= MAX_ARGUMENT {
        return tmux.popup(client, width, height, &[&program, "popup", &data]);
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos());
    let path = std::env::temp_dir().join(format!(
        "loopness-popup-{}-{nanos}.json",
        std::process::id()
    ));
    write_private(&path, &json)
        .with_context(|| format!("cannot write the data of the popup to {}", path.display()))?;
    let marked = format!("{FILE_MARK}{}", path.display());
    let answer = tmux.popup(client, width, height, &[&program, "popup", &marked]);
    let _ = std::fs::remove_file(&path);
    answer
}

/// Write the new file `path` that only its owner can read: the temporary folder of Linux is
/// shared.
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(bytes)
}

/// The longest data of a popup in the command line of tmux, in bytes.
const MAX_ARGUMENT: usize = 8000;
/// The start of the data of a popup that is in a file: the path of the file comes after it.
const FILE_MARK: &str = "@";

/// The hidden command `popup`: the program in a popup. The result is the answer.
pub fn run(data: &str) -> Result<u8> {
    let bytes = match data.strip_prefix(FILE_MARK) {
        Some(path) => std::fs::read(path)
            .with_context(|| format!("cannot read the data of the popup in {path}"))?,
        None => unhex(data).context("the data of the popup is not valid")?,
    };
    let data: Data =
        serde_json::from_slice(&bytes).context("the data of the popup is not valid")?;
    let saved = stty(&["-g"])?;
    // No line mode, no echo, and no signals: C-c is a byte of the input, and it does nothing. No
    // flow control: with it, C-s stops the output, and on Linux the popup then stops too.
    stty(&[
        "-icanon", "-echo", "-isig", "-ixon", "min", "1", "time", "0",
    ])?;
    let mut out = crate::output::Stdout;
    // Hide the cursor, write no text past the right edge, and ask for the presses of the mouse in
    // the SGR form.
    let _ = write!(out, "\x1b[?25l\x1b[?7l\x1b[?1000h\x1b[?1006h");
    let answer = match &data {
        Data::Dialog(popup) => serve(popup, &mut out),
        Data::Log { log } => serve_log(log, None, &mut out),
        Data::Text { file, title } => serve_log(file, Some(title), &mut out),
        Data::Model { model } => serve_model(model, &mut out),
        Data::Reviewers { reviewers } => serve_reviewers(reviewers, &mut out),
        Data::Sync { sync } => serve_sync(sync, &mut out),
        Data::CloseTree { close } => serve_close(close, &mut out),
        Data::Wait { wait } => serve_wait(wait, &mut out),
    };
    let _ = write!(out, "\x1b[?1006l\x1b[?1000l\x1b[?7h\x1b[?25h\x1b[0m");
    let _ = out.flush();
    let _ = stty(&[saved.trim()]);
    Ok(u8::try_from(answer).unwrap_or(1))
}

/// Draw the popup, and wait for an answer. The answer of a terminal that went away is `gone`.
fn serve(popup: &Popup, out: &mut impl Write) -> i32 {
    let mut scroll = View::default();
    let mut input = std::io::stdin();
    let mut pending = Vec::new();
    let mut last = String::new();
    loop {
        let (width, height) = terminal_size().unwrap_or((60, 12));
        let frame = scroll.cut(popup.frame(width, height), height);
        if !draw(out, &frame.rows, height, &mut last) {
            return popup.gone();
        }
        let mut buffer = [0u8; 1024];
        match input.read(&mut buffer) {
            Ok(0) | Err(_) => return popup.gone(),
            Ok(count) => {
                pending.extend_from_slice(&buffer[..count]);
                scroll.read(&pending);
                let (answer, rest) = popup.answer(&pending, &frame.areas);
                if let Some(answer) = answer {
                    return answer;
                }
                pending = rest;
            }
        }
    }
}

/// Draw the CLI, model and effort popup, and wait for Save or Cancel. Save writes the selection
/// into the result file of the data.
fn serve_model(data: &ModelChoice, out: &mut impl Write) -> i32 {
    let mut view = ModelView::new(data.clone());
    let mut scroll = View::default();
    let mut input = std::io::stdin();
    let mut pending = Vec::new();
    let mut last = String::new();
    loop {
        let (width, height) = terminal_size().unwrap_or((60, 12));
        let frame = scroll.cut(view.frame(width, height), height);
        if !draw(out, &frame.rows, height, &mut last) {
            return dialog::CANCEL;
        }
        let mut buffer = [0u8; 1024];
        match input.read(&mut buffer) {
            Ok(0) | Err(_) => return dialog::CANCEL,
            Ok(count) => {
                pending.extend_from_slice(&buffer[..count]);
                scroll.read(&pending);
                let (answer, rest) = view.answer(&pending, &frame.areas);
                match answer {
                    Some(dialog::OK) => {
                        let text = serde_json::to_string(&view.selection()).unwrap_or_default();
                        return match statefile::replace(view.result(), text) {
                            Ok(()) => dialog::OK,
                            Err(_) => dialog::CANCEL,
                        };
                    }
                    Some(answer) => return answer,
                    None => pending = rest,
                }
            }
        }
    }
}

/// Draw the reviewers popup, and wait for Save or Cancel. Save writes the selection of each
/// reviewer into the result file of the data.
fn serve_reviewers(data: &ReviewersChoice, out: &mut impl Write) -> i32 {
    let mut view = ReviewersView::new(data.clone());
    let mut scroll = View::default();
    let mut input = std::io::stdin();
    let mut pending = Vec::new();
    let mut last = String::new();
    loop {
        let (width, height) = terminal_size().unwrap_or((60, 12));
        let frame = scroll.cut(view.frame(width, height), height);
        if !draw(out, &frame.rows, height, &mut last) {
            return dialog::CANCEL;
        }
        let mut buffer = [0u8; 1024];
        match input.read(&mut buffer) {
            Ok(0) | Err(_) => return dialog::CANCEL,
            Ok(count) => {
                pending.extend_from_slice(&buffer[..count]);
                scroll.read(&pending);
                let (answer, rest) = view.answer(&pending, &frame.areas);
                match answer {
                    Some(dialog::OK) => {
                        let text = serde_json::to_string(&view.selections()).unwrap_or_default();
                        return match statefile::replace(view.result(), text) {
                            Ok(()) => dialog::OK,
                            Err(_) => dialog::CANCEL,
                        };
                    }
                    Some(answer) => return answer,
                    None => pending = rest,
                }
            }
        }
    }
}

/// A `loopness` command of the popup: in the project root, with the variables of the session.
fn loopness_command(root: &Path, env: &[(String, String)], args: &[&str]) -> Result<Command> {
    let program = std::env::current_exe().context("cannot find the loopness program")?;
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(root)
        .envs(env.iter().map(|(key, value)| (key, value)))
        .env(ENV_PROGRAM, MARK)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    Ok(command)
}

/// Run `loopness work sync <work> <service> --events` in a thread: the receiver gets each event.
/// A command that ends with no end event gives an error event with its last line.
fn run_sync(data: &sync::SyncChoice) -> mpsc::Receiver<sync::SyncEvent> {
    let (sender, receiver) = mpsc::channel();
    let args = ["work", "sync", &data.work, &data.service, "--events"];
    let command = loopness_command(&data.root, &data.env, &args);
    std::thread::spawn(move || {
        let fail = |text: String| sync::SyncEvent::Error { text };
        let mut child = match command.and_then(|mut command| Ok(process::start(&mut command)?)) {
            Ok(child) => child,
            Err(error) => {
                let _ = sender.send(fail(format!("{error:#}")));
                return;
            }
        };
        let mut ended = false;
        // `loopness_command` pipes the output and the error output.
        let stdout = child.stdout.take().expect("the output is piped");
        // The program ignores a line that is not an event.
        let events = std::io::BufRead::lines(std::io::BufReader::new(stdout))
            .map_while(Result::ok)
            .filter_map(|line| serde_json::from_str::<sync::SyncEvent>(&line).ok());
        for event in events {
            ended |= matches!(
                event,
                sync::SyncEvent::End { .. } | sync::SyncEvent::Error { .. }
            );
            let _ = sender.send(event);
        }
        let mut error = String::new();
        let _ = child
            .stderr
            .take()
            .expect("the error output is piped")
            .read_to_string(&mut error);
        let code = child
            .wait()
            .ok()
            .and_then(|status| status.code())
            .unwrap_or(-1);
        if !ended {
            let text = error.lines().rfind(|line| !line.trim().is_empty()).map_or(
                format!("the sync ended with the code {code}"),
                str::to_string,
            );
            let _ = sender.send(fail(text));
        }
    });
    receiver
}

/// Draw the sync popup: the question, then the live view of the sync. While the sync runs, the view
/// draws again each frame of the spinner.
fn serve_sync(data: &sync::SyncChoice, out: &mut impl Write) -> i32 {
    let input = crate::board::pane::read_input();
    let mut popup = sync::SyncPopup::new(data.clone());
    let mut scroll = View::default();
    let mut events: Option<mpsc::Receiver<sync::SyncEvent>> = None;
    let mut pending = Vec::new();
    let mut last = String::new();
    // The size of the terminal is a `stty` process: read it 1 time each second, not each frame of
    // the spinner.
    let mut size = (60, 12);
    let mut size_at: Option<std::time::Instant> = None;
    loop {
        if let (Some(receiver), Some(view)) = (&events, popup.view.as_mut()) {
            while let Ok(event) = receiver.try_recv() {
                view.apply(&event);
            }
        }
        if size_at.is_none_or(|at| at.elapsed() >= Duration::from_secs(1)) {
            size = terminal_size().unwrap_or(size);
            size_at = Some(std::time::Instant::now());
        }
        let (width, height) = size;
        let frame = scroll.cut(popup.frame(width, height), height);
        if !draw(out, &frame.rows, height, &mut last) {
            return dialog::CANCEL;
        }
        match input.recv_timeout(Duration::from_millis(sync::SPIN_MILLIS)) {
            Ok(Some(chunk)) => {
                pending.extend_from_slice(&chunk);
                scroll.read(&pending);
                let (answer, rest) = popup.answer(&pending, &frame.areas);
                pending = rest;
                match answer {
                    Some(sync::SyncAnswer::Start) => {
                        popup.start();
                        events = Some(run_sync(data));
                    }
                    Some(sync::SyncAnswer::End(code)) => return code,
                    None => {}
                }
            }
            // The terminal went away. A sync that runs ends by itself.
            Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => return dialog::CANCEL,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}

/// Draw the close popup: the check and the question, then the close, then its result.
fn serve_close(data: &worktree::CloseChoice, out: &mut impl Write) -> i32 {
    let input = crate::board::pane::read_input();
    let mut popup = worktree::ClosePopup::new(data.clone());
    let mut scroll = View::default();
    let mut done: Option<mpsc::Receiver<(i32, Vec<String>)>> = None;
    let mut pending = Vec::new();
    let mut last = String::new();
    loop {
        if let Some(result) = done.as_ref().and_then(|receiver| receiver.try_recv().ok()) {
            popup.result = Some(result);
        }
        let (width, height) = terminal_size().unwrap_or((60, 12));
        let frame = scroll.cut(popup.frame(width, height), height);
        if !draw(out, &frame.rows, height, &mut last) {
            return dialog::CANCEL;
        }
        match input.recv_timeout(Duration::from_millis(200)) {
            Ok(Some(chunk)) => {
                pending.extend_from_slice(&chunk);
                scroll.read(&pending);
                let (answer, rest) = popup.answer(&pending, &frame.areas);
                pending = rest;
                match answer {
                    Some(worktree::CloseAnswer::Start) => {
                        popup.running = true;
                        let (sender, receiver) = mpsc::channel();
                        let args = ["work", "remove", &data.work, &data.service];
                        let command = loopness_command(&data.root, &data.env, &args);
                        std::thread::spawn(move || {
                            let result = command
                                .and_then(|mut command| Ok(process::output(&mut command)?))
                                .map(|output| {
                                    let text = format!(
                                        "{}{}",
                                        String::from_utf8_lossy(&output.stdout),
                                        String::from_utf8_lossy(&output.stderr)
                                    );
                                    let lines: Vec<String> = text
                                        .lines()
                                        .map(str::trim)
                                        .filter(|line| !line.is_empty())
                                        .map(str::to_string)
                                        .collect();
                                    (output.status.code().unwrap_or(1), lines)
                                })
                                .unwrap_or_else(|error| (1, vec![format!("{error:#}")]));
                            let _ = sender.send(result);
                        });
                        done = Some(receiver);
                    }
                    Some(worktree::CloseAnswer::End(code)) => return code,
                    None => {}
                }
            }
            Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => return dialog::CANCEL,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}

/// Draw the popup of a wait of the board, until the person closes it. It reads the files of the board
/// and the size of the terminal (a `stty` process) 1 time each second. Between 2 reads, only the
/// loader of a check that runs moves.
fn serve_wait(data: &wait::WaitChoice, out: &mut impl Write) -> i32 {
    let input = crate::board::pane::read_input();
    let mut popup = wait::WaitPopup::new(data.clone(), log::local_offset());
    let mut scroll = View::default();
    let mut pending = Vec::new();
    let mut last = String::new();
    let mut size = (60, 12);
    let started = std::time::Instant::now();
    let mut read_at: Option<std::time::Instant> = None;
    loop {
        if read_at.is_none_or(|at| at.elapsed() >= Duration::from_secs(1)) {
            popup.read();
            size = terminal_size().unwrap_or(size);
            read_at = Some(std::time::Instant::now());
        }
        popup.collect();
        let (width, height) = size;
        let now = crate::board::waits::seconds_now();
        let frame = popup.frame(width, height, now, started.elapsed());
        let frame = scroll.cut(frame, height);
        if !draw(out, &frame.rows, height, &mut last) {
            return dialog::CLOSE;
        }
        match input.recv_timeout(crate::review::boxes::FRAME) {
            Ok(Some(chunk)) => {
                pending.extend_from_slice(&chunk);
                scroll.read(&pending);
                let (answer, rest) = popup.answer(&pending, &frame.areas);
                pending = rest;
                match answer {
                    Some(wait::WaitAnswer::Open) => popup.open(),
                    Some(wait::WaitAnswer::Go) => return wait::GO,
                    Some(wait::WaitAnswer::Close) => return dialog::CLOSE,
                    None => {}
                }
            }
            Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => return dialog::CLOSE,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}

/// Show the loop log of the file, or the text file with the title `title`, and wait until the
/// person closes the popup. A thread reads the keys, so the popup can show a new line of the log
/// each second.
fn serve_log(file: &Path, title: Option<&str>, out: &mut impl Write) -> i32 {
    let offset = log::local_offset();
    let receiver = crate::board::pane::read_input();
    let mut view = title.map_or_else(LogView::default, |title| LogView::text(title, Vec::new()));
    let mut stamp = None;
    let mut pending = Vec::new();
    let mut last = String::new();
    loop {
        let now = std::fs::metadata(file)
            .ok()
            .map(|meta| (meta.len(), meta.modified().ok()));
        if now != stamp {
            stamp = now;
            view.set_entries(entries(file, title.is_some(), offset));
        }
        let (width, height) = terminal_size().unwrap_or((60, 12));
        let frame = view.frame(width, height);
        if !draw(out, &frame.rows, height, &mut last) {
            return dialog::NO;
        }
        match receiver.recv_timeout(Duration::from_secs(1)) {
            Ok(Some(chunk)) => {
                pending.extend_from_slice(&chunk);
                let (answer, rest) = view.answer(&pending, &frame.areas);
                if let Some(answer) = answer {
                    return answer;
                }
                pending = rest;
            }
            Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => return dialog::NO,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}

/// The rows of the popup of `file`: the lines of a text file, or the entries of a loop log in the
/// local time.
fn entries(file: &Path, text: bool, offset: i64) -> Vec<(String, String)> {
    if text {
        return std::fs::read_to_string(file)
            .unwrap_or_default()
            .lines()
            .map(|line| (String::new(), line.to_string()))
            .collect();
    }
    log::read(file, 2000)
        .into_iter()
        .map(|(time, text)| (log::local_time(time, offset), text))
        .collect()
}

/// Draw the rows when they changed. False when the terminal went away.
pub(crate) fn draw(
    out: &mut impl Write,
    rows: &[String],
    height: usize,
    last: &mut String,
) -> bool {
    let text: String = rows
        .iter()
        .take(height)
        .enumerate()
        .map(|(index, row)| format!("\x1b[{};1H{row}", index + 1))
        .collect();
    if text == *last {
        return true;
    }
    let ok = write!(out, "\x1b[0m\x1b[H\x1b[2J{text}")
        .and_then(|()| out.flush())
        .is_ok();
    *last = text;
    ok
}

/// The width and the height of the window for a question. A terminal with no size, for example a
/// serial console, has 80 x 24. None: the terminal went away.
fn window() -> Option<(usize, usize)> {
    match terminal_size()? {
        (0, _) | (_, 0) => Some((80, 24)),
        size => Some(size),
    }
}

/// Drop the keys that wait in the input, for example a second Enter: they are not the answer of the
/// next question. It ends after 0.1 seconds with no key.
fn drop_keys() -> Result<()> {
    stty(&["min", "0", "time", "1"])?;
    let mut input = std::io::stdin();
    while matches!(input.read(&mut [0u8; 1024]), Ok(1..)) {}
    Ok(())
}

/// Let the person fill in the form: in the full window (`full`), or below the last line of the
/// terminal. False: the person stopped it with Ctrl-C, or the terminal went away.
pub fn fill_in(form: &mut Form, full: bool) -> Result<bool> {
    let saved = stty(&["-g"])?;
    stty(&["-icanon", "-echo", "-isig", "-ixon"])?;
    drop_keys()?;
    // A read ends after 0.5 seconds with no key, so the form gets a new size of the window.
    stty(&["min", "0", "time", "5"])?;
    let mut out = crate::output::Stdout;
    let (start, end) = match full {
        true => ("\x1b[?1049h\x1b[?25l", "\x1b[?25h\x1b[?1049l"),
        false => ("\x1b[?25l", "\x1b[?25h"),
    };
    let _ = write!(out, "{start}");
    let answer = serve_form(form, full, &mut out);
    let _ = write!(out, "{end}");
    let _ = out.flush();
    let _ = stty(&[saved.trim()]);
    Ok(answer == Some(End::Submit))
}

/// Draw the form and read its keys, until it ends. None: the terminal went away.
fn serve_form(form: &mut Form, full: bool, out: &mut impl Write) -> Option<End> {
    let mut input = std::io::stdin();
    let mut pending = Vec::new();
    let mut last = String::new();
    let mut shown = Vec::new();
    loop {
        let (width, height) = window()?;
        if full {
            draw(out, &form.frame(width, height), height, &mut last);
        } else {
            // The cursor is in the row below the form.
            draw_below(out, form.frame(width, height - 1), width, &mut shown);
        }
        let mut buffer = [0u8; 1024];
        let count = input.read(&mut buffer).ok()?;
        pending.extend_from_slice(&buffer[..count]);
        let (end, rest) = form.input(&pending);
        if end.is_some() {
            return end;
        }
        pending = rest;
    }
}

/// Draw `rows` below the last line of the terminal, in the place of the rows `shown`. In a window that
/// got narrower, the terminal gave each wide row more lines. Each row replaces 1 line: when a program
/// clears the full screen, tmux 3.7c puts the old text into the history (`scroll-on-clear`).
fn draw_below(out: &mut impl Write, rows: Vec<String>, width: usize, shown: &mut Vec<String>) {
    if rows == *shown {
        return;
    }
    let lines: usize = shown
        .iter()
        .map(|row| crate::output::visible(row).chars().count())
        .map(|size| size.div_ceil(width).max(1))
        .sum();
    let up = match lines {
        0 => String::new(),
        lines => format!("\x1b[{lines}A"),
    };
    let text: String = rows.iter().map(|row| format!("\r\x1b[2K{row}\n")).collect();
    let _ = write!(out, "{up}{text}\x1b[J").and_then(|()| out.flush());
    *shown = rows;
}

/// Ask a question with yes or no in a bar over the full width, after an empty line. Enter and `y`
/// are yes. `n` and Ctrl-C are no. The bar stays, with the answer.
pub fn confirm(question: &str) -> Result<bool> {
    let saved = stty(&["-g"])?;
    stty(&["-icanon", "-echo", "-isig"])?;
    drop_keys()?;
    stty(&["min", "1", "time", "0"])?;
    let width = window().map_or(80, |(width, _)| width);
    crate::output::gap();
    let rows = crate::output::bar(question, "Enter yes   n no", width);
    crate::output::write(&format!("\x1b[?25l{}\n", rows.join("\n")));
    let answer = yes_or_no();
    let answered = crate::output::bar(question, if answer { "yes" } else { "no" }, width);
    let (up, text) = (rows.len(), answered.join("\n"));
    crate::output::write(&format!("\x1b[{up}A\r\x1b[J{text}\x1b[?25h\n"));
    // Enter after `y` or `n` is not the answer of the next question.
    let _ = drop_keys();
    let _ = stty(&[saved.trim()]);
    Ok(answer)
}

/// Read keys until 1 of them is yes or no. The end of the input is no.
fn yes_or_no() -> bool {
    let mut input = std::io::stdin();
    let mut key = [0u8; 1];
    while matches!(input.read(&mut key), Ok(1)) {
        match key[0] {
            b'\r' | b'\n' | b'y' | b'Y' => return true,
            3 | b'n' | b'N' => return false,
            _ => {}
        }
    }
    false
}

/// The width and the height of the terminal of this process.
pub(crate) fn terminal_size() -> Option<(usize, usize)> {
    let text = stty(&["size"]).ok()?;
    let mut numbers = text.split_whitespace().map(str::parse::<usize>);
    let rows = numbers.next()?.ok()?;
    let columns = numbers.next()?.ok()?;
    Some((columns, rows))
}

/// Run `stty` on the terminal of this process.
pub(crate) fn stty(args: &[&str]) -> Result<String> {
    let mut command = Command::new("stty");
    command
        .args(args)
        .stdin(Stdio::inherit())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let output = process::start(&mut command)
        .and_then(Child::wait_with_output)
        .context("cannot start stty")?;
    if !output.status.success() {
        bail!(
            "stty failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The bytes as hex digits: the shell and tmux change nothing in them.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str) -> Result<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        bail!("an odd number of hex digits");
    }
    text.as_bytes()
        .chunks(2)
        .map(|pair| {
            std::str::from_utf8(pair)
                .ok()
                .and_then(|pair| u8::from_str_radix(pair, 16).ok())
                .context("not a hex digit")
        })
        .collect()
}
