//! The lines that the commands show to a person.

/// The title of a part of the output, after an empty line.
pub fn section(title: &str) {
    println!("\n{title}");
}

/// 1 line with a mark: `ok`, `note` or `fail`. A text with more than 1 line, for example a TOML
/// error, gets the same indent on each line.
pub fn line(mark: &str, text: &str) {
    let mut lines = text.trim_end().lines();
    println!("  {mark:<4}  {}", lines.next().unwrap_or_default());
    for next in lines {
        println!("        {next}");
    }
}
