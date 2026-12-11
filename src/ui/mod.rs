//! The user interface in tmux: the buttons of the title line and the popups
//! (`docs/scenarios/buttons.md`).
//!
//! A popup is `tmux display-popup` in the middle of the screen of a client. It runs the hidden
//! command `loopness popup DATA`, which draws the popup and reads the mouse and the keys. The exit
//! code of that command is the answer. The popup stays until the person selects a button.

pub mod buttons;
pub mod dialog;

use crate::mux::{Mux, Tmux};
use anyhow::{Context, Result, bail};
use dialog::Popup;
use std::io::{Read, Write};
use std::process::{Command, Stdio};

/// Show the popup on the screen of the client, and wait for the answer.
pub fn ask(tmux: &Tmux, client: &str, popup: &Popup) -> Result<i32> {
    let (screen_width, screen_height) = tmux.client_size(client)?;
    let (width, height) = popup.size();
    // The border of tmux takes 1 cell at each side. tmux shows no popup larger than the screen.
    let width = width.min(screen_width.saturating_sub(2)).max(1) + 2;
    let height = height.min(screen_height.saturating_sub(2)).max(1) + 2;
    let program = std::env::current_exe().context("cannot find the loopness program")?;
    let program = program.to_string_lossy();
    let data = hex(&serde_json::to_vec(popup)?);
    tmux.popup(client, width, height, &[&program, "popup", &data])
}

/// The hidden command `popup`: the program in a popup. The result is the answer.
pub fn run(data: &str) -> Result<u8> {
    let bytes = unhex(data).context("the data of the popup is not valid")?;
    let popup: Popup =
        serde_json::from_slice(&bytes).context("the data of the popup is not valid")?;
    let saved = stty(&["-g"])?;
    // No line mode, no echo, and no signals: C-c is a byte of the input, and it does nothing. No
    // flow control: with it, C-s stops the output, and on Linux the popup then stops too.
    stty(&[
        "-icanon", "-echo", "-isig", "-ixon", "min", "1", "time", "0",
    ])?;
    let mut out = std::io::stdout();
    // Hide the cursor, write no text past the right edge, and ask for the presses of the mouse in
    // the SGR form.
    let _ = write!(out, "\x1b[?25l\x1b[?7l\x1b[?1000h\x1b[?1006h");
    let answer = serve(&popup, &mut out);
    let _ = write!(out, "\x1b[?1006l\x1b[?1000l\x1b[?7h\x1b[?25h\x1b[0m");
    let _ = out.flush();
    let _ = stty(&[saved.trim()]);
    Ok(u8::try_from(answer).unwrap_or(1))
}

/// Draw the popup, and wait for an answer. The answer of a terminal that went away is `gone`.
fn serve(popup: &Popup, out: &mut impl Write) -> i32 {
    let mut input = std::io::stdin();
    let mut pending = Vec::new();
    let mut last = String::new();
    loop {
        let (width, height) = terminal_size().unwrap_or((60, 12));
        let frame = popup.frame(width, height);
        let text: String = frame
            .rows
            .iter()
            .take(height)
            .enumerate()
            .map(|(index, row)| format!("\x1b[{};1H{row}", index + 1))
            .collect();
        if text != last {
            if write!(out, "\x1b[0m\x1b[H\x1b[2J{text}")
                .and_then(|()| out.flush())
                .is_err()
            {
                return popup.gone();
            }
            last = text;
        }
        let mut buffer = [0u8; 1024];
        match input.read(&mut buffer) {
            Ok(0) | Err(_) => return popup.gone(),
            Ok(count) => {
                pending.extend_from_slice(&buffer[..count]);
                let (answer, rest) = popup.answer(&pending, &frame.areas);
                if let Some(answer) = answer {
                    return answer;
                }
                pending = rest;
            }
        }
    }
}

/// The width and the height of the terminal of this process.
fn terminal_size() -> Option<(usize, usize)> {
    let text = stty(&["size"]).ok()?;
    let mut numbers = text.split_whitespace().map(str::parse::<usize>);
    let rows = numbers.next()?.ok()?;
    let columns = numbers.next()?.ok()?;
    Some((columns, rows))
}

/// Run `stty` on the terminal of this process.
fn stty(args: &[&str]) -> Result<String> {
    let output = Command::new("stty")
        .args(args)
        .stdin(Stdio::inherit())
        .output()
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
    if text.len() % 2 != 0 {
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
