//! The label of a model for a person, in the title line of a pane.

/// The name of a model for a person: `claude-opus-5-5` gives `Opus 5.5`. The words of the ID that
/// are not numbers give the name, and the short numbers give the version. A long number is the date
/// of a model snapshot: it is not in the label. A text with a space is a display name, for example
/// `Gemini 4 Hydrogen (Low)` from Antigravity CLI, and it stays as it is.
pub fn model_label(model: &str) -> String {
    let model = model.trim();
    if model.contains(' ') {
        return model.to_string();
    }
    let (name, bracket) = match model.split_once('[') {
        Some((name, rest)) => (name, Some(rest)),
        None => (model, None),
    };
    let parts: Vec<&str> = name
        .split('-')
        .filter(|part| !part.is_empty() && *part != "claude")
        .collect();
    let number = |part: &str| part.chars().all(|c| c.is_ascii_digit());
    let words: Vec<String> = parts
        .iter()
        .filter(|part| !number(part))
        .map(|part| capitalize(part))
        .collect();
    let numbers: Vec<&str> = parts
        .iter()
        .copied()
        .filter(|part| number(part) && part.len() <= 2)
        .collect();
    let mut label = words.join(" ");
    if !numbers.is_empty() {
        if !label.is_empty() {
            label.push(' ');
        }
        label.push_str(&numbers.join("."));
    }
    if let Some(rest) = bracket {
        label.push_str(&format!(" [{rest}"));
    }
    if label.is_empty() {
        model.to_string()
    } else {
        label
    }
}

/// The model and the effort for the title line: `Opus 5.5 / high`. With no effort, the model only.
pub fn pane_label(model: &str, effort: &str) -> String {
    let label = model_label(model);
    if effort.is_empty() {
        label
    } else {
        format!("{label} / {effort}")
    }
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first
            .to_uppercase()
            .chain(chars.flat_map(char::to_lowercase))
            .collect(),
        None => String::new(),
    }
}
