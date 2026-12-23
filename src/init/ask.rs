//! The answers of `loopness init` and `loopness update` with no terminal, and the questions with 1
//! answer in a terminal.
//!
//! With no terminal, each question gets its default, and the output shows the question and the
//! answer. So the output of `init` in a script tells each decision. In a terminal, a person answers
//! in a form (`src/ui/form.rs`), and the output shows the answers of the form.

use crate::ui::form::{Choice, Form, Kind, Question};
use crate::{output, say, ui};
use std::io::IsTerminal;

pub struct Asker {
    /// A person answers in forms: the defaults here print nothing.
    interactive: bool,
}

/// True when a person can answer in a form: the input is a terminal, and the output has the look of
/// a terminal.
pub fn terminal() -> bool {
    std::io::stdin().is_terminal() && output::pretty()
}

/// Let a person select 1 of `choices`, below the last line of the terminal. None: the person
/// stopped the question.
pub fn select(title: &str, help: &str, choices: &[Choice]) -> Option<String> {
    let mut form = Form::one(|| Question {
        id: String::new(),
        step: "",
        title: title.to_string(),
        help: help.to_string(),
        kind: Kind::One(choices.to_vec()),
        default: Vec::new(),
    });
    let answered = ui::fill_in(&mut form, false).unwrap_or(false);
    let answer = form.given().values().flatten().next().cloned();
    answer.filter(|_| answered)
}

impl Asker {
    pub fn new(interactive: bool) -> Asker {
        Asker { interactive }
    }

    pub fn interactive(&self) -> bool {
        self.interactive
    }

    /// The title of the questions of a part.
    pub fn section(&self, title: &str) {
        if !self.interactive {
            output::section(title);
        }
    }

    /// Show that `question` has the answer `answer` from a file or from a default.
    pub fn answered(&self, question: &str, answer: &str) {
        if !self.interactive {
            output::question(question);
            output::write(&format!("{answer}\n"));
        }
    }

    /// The text `default`.
    pub fn text(&self, question: &str, default: &str) -> String {
        let shown = if default.is_empty() {
            "(none)"
        } else {
            default
        };
        self.answered(question, shown);
        default.to_string()
    }

    /// The answer `default`: yes or no.
    pub fn yes_no(&self, question: &str, default: bool) -> bool {
        self.answered(question, if default { "yes" } else { "no" });
        default
    }

    /// The index `default` of 1 of `options`.
    pub fn choice(&self, question: &str, options: &[String], default: usize) -> usize {
        if !self.interactive {
            for (index, option) in options.iter().enumerate() {
                say!("      {}. {option}", index + 1);
            }
        }
        self.answered(question, &options[default]);
        default
    }

    /// The indexes `default` of 0 or more of `count` items.
    pub fn numbers(&self, question: &str, count: usize, default: &[usize]) -> Vec<usize> {
        self.answered(question, &numbers_text(default, count));
        default.to_vec()
    }
}

fn numbers_text(numbers: &[usize], count: usize) -> String {
    if numbers.is_empty() {
        "none".to_string()
    } else if numbers.len() == count {
        "all".to_string()
    } else {
        let words: Vec<_> = numbers.iter().map(|n| (n + 1).to_string()).collect();
        words.join(" ")
    }
}
