//! The questions to a person in a terminal.
//!
//! With no terminal, each question gets its default, and the output shows the question and the
//! answer. So the output of `init` in a script tells each decision.

use std::io::{self, BufRead, IsTerminal, Write};

pub struct Asker {
    interactive: bool,
}

/// True when the input is a terminal: then a person can answer the questions.
pub fn terminal() -> bool {
    io::stdin().is_terminal()
}

impl Asker {
    pub fn new(interactive: bool) -> Asker {
        Asker { interactive }
    }

    pub fn interactive(&self) -> bool {
        self.interactive
    }

    /// Show that `question` has the answer `answer` from a file or from a default.
    pub fn answered(&self, question: &str, answer: &str) {
        println!("  ? {question} {answer}");
    }

    /// A line of the person, with no space at the start or the end. None at the end of the input.
    fn read(&self, prompt: &str) -> Option<String> {
        print!("  ? {prompt} ");
        let _ = io::stdout().flush();
        let mut line = String::new();
        match io::stdin().lock().read_line(&mut line) {
            Ok(0) | Err(_) => {
                println!();
                None
            }
            Ok(_) => Some(line.trim().to_string()),
        }
    }

    /// A text. An empty answer gives `default`.
    pub fn text(&self, question: &str, default: &str) -> String {
        if !self.interactive {
            self.answered(
                question,
                if default.is_empty() {
                    "(none)"
                } else {
                    default
                },
            );
            return default.to_string();
        }
        let prompt = if default.is_empty() {
            format!("{question}:")
        } else {
            format!("{question} [{default}]:")
        };
        match self.read(&prompt) {
            Some(answer) if !answer.is_empty() => answer,
            _ => default.to_string(),
        }
    }

    /// Yes or no.
    pub fn yes_no(&self, question: &str, default: bool) -> bool {
        if !self.interactive {
            self.answered(question, if default { "yes" } else { "no" });
            return default;
        }
        let hint = if default { "Y/n" } else { "y/N" };
        loop {
            match self
                .read(&format!("{question} [{hint}]"))
                .as_deref()
                .map(str::to_lowercase)
                .as_deref()
            {
                None | Some("") => return default,
                Some("y" | "yes") => return true,
                Some("n" | "no") => return false,
                Some(_) => println!("  Answer y or n."),
            }
        }
    }

    /// 1 of `options`. The result is the index of the option.
    pub fn choice(&self, question: &str, options: &[String], default: usize) -> usize {
        for (index, option) in options.iter().enumerate() {
            println!("      {}. {option}", index + 1);
        }
        if !self.interactive {
            self.answered(question, &options[default]);
            return default;
        }
        loop {
            let Some(answer) = self.read(&format!("{question} [{}]:", default + 1)) else {
                return default;
            };
            if answer.is_empty() {
                return default;
            }
            match answer.parse::<usize>() {
                Ok(number) if (1..=options.len()).contains(&number) => return number - 1,
                _ => println!("  Give a number from 1 to {}.", options.len()),
            }
        }
    }

    /// 0 or more of `count` items, by their numbers: for example `1 3`, `all` or `none`. The result
    /// has the indexes of the items.
    pub fn numbers(&self, question: &str, count: usize, default: &[usize]) -> Vec<usize> {
        let default_text = numbers_text(default, count);
        if !self.interactive {
            self.answered(question, &default_text);
            return default.to_vec();
        }
        loop {
            // The end of the input is an empty answer: the default.
            let answer = self
                .read(&format!(
                    "{question} Numbers, all or none [{default_text}]:"
                ))
                .unwrap_or_default();
            match answer.as_str() {
                "" => return default.to_vec(),
                "all" => return (0..count).collect(),
                "none" => return Vec::new(),
                _ => {}
            }
            let numbers: Option<Vec<usize>> = answer
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|word| !word.is_empty())
                .map(|word| {
                    word.parse::<usize>()
                        .ok()
                        .filter(|n| (1..=count).contains(n))
                        .map(|n| n - 1)
                })
                .collect();
            match numbers {
                Some(mut numbers) => {
                    numbers.sort_unstable();
                    numbers.dedup();
                    return numbers;
                }
                None => println!("  Give numbers from 1 to {count}, `all` or `none`."),
            }
        }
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
