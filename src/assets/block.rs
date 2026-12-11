//! The managed block in an instruction file, for example `AGENTS.md`.
//!
//! The block is the text between the 2 marker lines. loopness changes only that text. The text of
//! the person before and after the block stays.

use anyhow::{Result, bail};

/// The start of the first marker line. A line that starts with this text starts the block.
pub const BEGIN_PREFIX: &str = "<!-- loopness:begin";
/// The first marker line that loopness writes.
pub const BEGIN: &str = "<!-- loopness:begin: loopness writes this block. `loopness update` replaces a change in it. -->";
/// The second marker line.
pub const END: &str = "<!-- loopness:end -->";

/// The block text in its standard form: no empty line at the start or at the end, and 1 line end.
pub fn normalize(block: &str) -> String {
    format!("{}\n", block.trim_matches('\n').trim_end())
}

/// The text of the block in `text`, in its standard form. None if `text` has no complete block.
pub fn get(text: &str) -> Option<String> {
    split(text).map(|(_, block, _)| normalize(block))
}

/// An error if `text` has a block that is not complete: a marker line with no second marker line,
/// or more than 1 block. Then loopness cannot know where the block ends, and a write of the block
/// could remove text of the person.
pub fn check(text: &str) -> Result<()> {
    let begins = text
        .lines()
        .filter(|line| line.starts_with(BEGIN_PREFIX))
        .count();
    let ends = text.lines().filter(|line| line.trim() == END).count();
    match (begins, ends) {
        (0, 0) => Ok(()),
        (1, 1) if split(text).is_some() => Ok(()),
        _ => bail!(
            "it has {begins} first marker lines and {ends} second marker lines. A file can have 1 block \
             only, with the first marker line before the second. Correct the file, then run loopness again."
        ),
    }
}

/// `text` with `block` between the 2 marker lines. If `text` has a block, only the block changes.
/// If not, the block goes at the end, after 1 empty line.
pub fn put(text: &str, block: &str) -> String {
    let wrapped = format!("{BEGIN}\n{}{END}\n", normalize(block));
    if let Some((before, _, after)) = split(text) {
        return format!("{before}{wrapped}{after}");
    }
    if text.trim().is_empty() {
        return wrapped;
    }
    format!("{}\n\n{wrapped}", text.trim_end_matches('\n'))
}

/// The text before the first marker line, the text between the marker lines, and the text after the
/// second marker line.
fn split(text: &str) -> Option<(&str, &str, &str)> {
    let mut start = None;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let end = offset + line.len();
        match start {
            None if line.starts_with(BEGIN_PREFIX) => start = Some((offset, end)),
            Some((begin, inner)) if line.trim() == END => {
                return Some((&text[..begin], &text[inner..offset], &text[end..]));
            }
            _ => {}
        }
        offset = end;
    }
    None
}
