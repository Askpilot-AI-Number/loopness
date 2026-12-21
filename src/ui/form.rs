//! The question form of `loopness init` (`docs/scenarios/init.md`): 1 question at a time, a way back
//! to each answer, and a last page with all the answers. `loopness` and `loopness update` ask 1
//! question with it. This module makes the rows of the form and reads its input. It runs no
//! terminal.

use crate::output::{self, Style, bold, dim, paint};
use crate::ui::dialog::{Event, Scroll, events};
use std::collections::BTreeMap;

/// The answers of the form: the ID of a question, and its values.
pub type Given = BTreeMap<String, Vec<String>>;
/// The error of a text that is not a valid answer.
pub type Check<'a> = Box<dyn Fn(&str) -> Option<String> + 'a>;
/// The questions for the answers until now: an answer can change the next questions.
pub type Ask<'a> = Box<dyn Fn(&Given) -> Vec<Question<'a>> + 'a>;

/// 1 answer that a person can select.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub value: String,
    pub label: String,
    pub detail: String,
}

pub enum Kind<'a> {
    /// Select 1 choice.
    One(Vec<Choice>),
    /// Select 0 or more choices.
    Many(Vec<Choice>),
    /// Type a text.
    Text(Check<'a>),
    /// Type 0 or more names.
    List(Check<'a>),
}

pub struct Question<'a> {
    /// A question whose choices depend on a different answer has that answer in its ID. So a new
    /// answer there gives a question with no answer.
    pub id: String,
    pub step: &'static str,
    pub title: String,
    pub help: String,
    pub kind: Kind<'a>,
    /// The values before the person answers.
    pub default: Vec<String>,
}

impl Question<'_> {
    /// The values as a person reads them.
    fn text(&self, values: &[String]) -> String {
        if values.is_empty() {
            return "none".to_string();
        }
        let (Kind::One(choices) | Kind::Many(choices)) = &self.kind else {
            return values.join(", ");
        };
        let labels: Vec<&str> = choices
            .iter()
            .filter(|choice| values.contains(&choice.value))
            .map(|choice| choice.label.as_str())
            .collect();
        labels.join(", ")
    }
}

/// The text above the questions of a form with more than 1 question.
pub struct Head {
    pub title: String,
    pub detail: String,
    pub text: String,
}

/// How the form ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Submit,
    Cancel,
}

/// The state of the question on the screen.
#[derive(Default)]
struct Field {
    /// The selected choice.
    row: usize,
    /// The marked choices, or the names of the list.
    values: Vec<String>,
    text: Vec<u8>,
    error: Option<String>,
}

pub struct Form<'a> {
    /// None: 1 question with no last page.
    head: Option<Head>,
    ask: Ask<'a>,
    questions: Vec<Question<'a>>,
    given: Given,
    /// The question on the screen. After the last question: the last page.
    at: usize,
    field: Field,
}

/// The choices of the last page.
const SUBMIT: [&str; 2] = ["Submit the answers", "Go to the first question"];
const LAST_STEP: &str = "Submit";
const CANCEL: &str = "Ctrl-C cancel";
const INDENT: &str = "  ";
/// The rows below the question: an empty row, the line and the keys.
const FOOT: usize = 3;
/// The rows of the answers that need their space before the description and the help get theirs.
const BODY: usize = 5;

impl<'a> Form<'a> {
    /// A form with the questions of `ask` and a last page.
    pub fn new(head: Head, ask: Ask<'a>) -> Form<'a> {
        Form::start(Some(head), ask)
    }

    /// A form with only 1 question. Its answer ends the form.
    pub fn one(question: impl Fn() -> Question<'a> + 'a) -> Form<'a> {
        Form::start(None, Box::new(move |_| vec![question()]))
    }

    fn start(head: Option<Head>, ask: Ask<'a>) -> Form<'a> {
        let given = Given::new();
        let mut form = Form {
            head,
            questions: ask(&given),
            ask,
            given,
            at: 0,
            field: Field::default(),
        };
        form.go(0);
        form
    }

    pub fn given(&self) -> &Given {
        &self.given
    }

    /// Each question with its answer, as a person reads them.
    pub fn summary(&self) -> Vec<(String, String)> {
        self.questions
            .iter()
            .filter_map(|question| {
                let values = self.given.get(&question.id)?;
                Some((question.title.clone(), question.text(values)))
            })
            .collect()
    }

    /// Show the question `at` with its answer, or with its default.
    fn go(&mut self, at: usize) {
        self.at = at;
        self.field = Field::default();
        let Some(question) = self.questions.get(at) else {
            return;
        };
        let values = self.given.get(&question.id).unwrap_or(&question.default);
        match &question.kind {
            Kind::One(choices) => {
                self.field.row = choices
                    .iter()
                    .position(|choice| values.contains(&choice.value))
                    .unwrap_or(0);
            }
            Kind::Many(_) | Kind::List(_) => self.field.values = values.clone(),
            Kind::Text(_) => self.field.text = values.concat().into_bytes(),
        }
    }

    /// Read the keys of `input`. The result is the end of the form, and the rest of the input that
    /// can be the start of a key.
    pub fn input(&mut self, input: &[u8]) -> (Option<End>, Vec<u8>) {
        let (events, rest) = events(input);
        for event in events {
            if let Some(end) = self.event(event) {
                return (Some(end), Vec::new());
            }
        }
        (None, rest)
    }

    fn event(&mut self, event: Event) -> Option<End> {
        match event {
            // Ctrl-C.
            Event::Key(3) => return Some(End::Cancel),
            Event::Key(b'\r' | b'\n') => return self.enter(),
            Event::Previous => self.go(self.at.saturating_sub(1)),
            Event::Next | Event::Key(b'\t') => {
                let question = self.questions.get(self.at);
                if question.is_some_and(|question| self.given.contains_key(&question.id)) {
                    self.go(self.at + 1);
                }
            }
            Event::Scroll(Scroll::Rows(rows) | Scroll::Wheel(rows, _, _)) => {
                let last = self.choices().saturating_sub(1);
                let row = self.field.row.saturating_add_signed(rows.signum() as isize);
                self.field.row = row.min(last);
            }
            Event::Key(key) => self.key(key),
            _ => {}
        }
        None
    }

    /// The number of the choices on the screen.
    fn choices(&self) -> usize {
        match self.questions.get(self.at).map(|question| &question.kind) {
            None => SUBMIT.len(),
            Some(Kind::One(choices) | Kind::Many(choices)) => choices.len(),
            Some(_) => 0,
        }
    }

    /// A key that is not Enter: a number, Space, Backspace or a character of a text.
    fn key(&mut self, key: u8) {
        let field = &mut self.field;
        match self.questions.get(self.at).map(|question| &question.kind) {
            Some(Kind::Many(choices)) if key == b' ' => {
                let value = &choices[field.row].value;
                match field.values.iter().position(|marked| marked == value) {
                    Some(at) => drop(field.values.remove(at)),
                    None => field.values.push(value.clone()),
                }
            }
            Some(Kind::Text(_) | Kind::List(_)) => field.edit(key),
            _ => {
                let number = usize::from(key.wrapping_sub(b'1'));
                if number < self.choices() {
                    self.field.row = number;
                }
            }
        }
    }

    /// Record the answer on the screen, and go on. An answer that is not valid shows its error.
    fn enter(&mut self) -> Option<End> {
        let Some(question) = self.questions.get(self.at) else {
            if self.field.row == 0 {
                return Some(End::Submit);
            }
            self.go(0);
            return None;
        };
        let field = &mut self.field;
        let text = String::from_utf8_lossy(&field.text).trim().to_string();
        let values = match &question.kind {
            Kind::One(choices) => vec![choices[field.row].value.clone()],
            Kind::Many(choices) => choices
                .iter()
                .map(|choice| choice.value.clone())
                .filter(|value| field.values.contains(value))
                .collect(),
            Kind::List(_) if text.is_empty() => field.values.clone(),
            Kind::Text(check) | Kind::List(check) => {
                field.error = check(&text);
                if field.error.is_some() {
                    return None;
                }
                if matches!(question.kind, Kind::List(_)) {
                    field.add(text);
                    return None;
                }
                vec![text]
            }
        };
        self.record(values)
    }

    /// Record `values` for the question on the screen, and show the next question.
    fn record(&mut self, values: Vec<String>) -> Option<End> {
        let id = self.questions[self.at].id.clone();
        self.given.insert(id, values);
        self.questions = (self.ask)(&self.given);
        if self.head.is_none() {
            return Some(End::Submit);
        }
        self.go(self.at + 1);
        None
    }

    /// The rows of the form in a window of `width` x `height`. A low window has no description, and
    /// then no help.
    pub fn frame(&self, width: usize, height: usize) -> Vec<String> {
        let (body, at) = self.body(width);
        let mut rows = Vec::new();
        for (text, help) in [(true, true), (false, true), (false, false)] {
            rows = self.top(width, text);
            rows.extend(self.title(width, help));
            if rows.len() + body.len().min(BODY) + FOOT <= height {
                break;
            }
        }
        let room = height.saturating_sub(rows.len() + FOOT).max(1);
        rows.extend(view(body, at, room));
        rows.push(String::new());
        rows.push(line(width));
        let keys = cut(&self.keys(), width.saturating_sub(2));
        rows.push(format!("{INDENT}{}", dim(&keys)));
        if self.head.is_some() {
            rows.splice(0..0, banner(width, height.saturating_sub(rows.len())));
        }
        rows
    }

    /// The rows above the question: what the form is for, its description (`text`), the line and the
    /// steps.
    fn top(&self, width: usize, text: bool) -> Vec<String> {
        let Some(head) = &self.head else {
            return vec![line(width), String::new()];
        };
        let room = width.saturating_sub(head.title.chars().count() + 4);
        let detail = cut_left(&head.detail, room);
        let mut rows = vec![format!(
            "{INDENT}{}{INDENT}{}",
            bold(&head.title),
            dim(&detail)
        )];
        if text {
            rows.extend(output::rows(&dim(&head.text), width));
        }
        rows.extend([line(width), self.steps(width), String::new()]);
        rows
    }

    /// The steps of the form: green with each answer, blue for the step on the screen. A narrow window
    /// has only the step on the screen.
    fn steps(&self, width: usize) -> String {
        let now = self
            .questions
            .get(self.at)
            .map_or(LAST_STEP, |question| question.step);
        let mut steps: Vec<&str> = Vec::new();
        for question in &self.questions {
            if !steps.contains(&question.step) {
                steps.push(question.step);
            }
        }
        steps.push(LAST_STEP);
        let parts: Vec<String> = steps
            .into_iter()
            .map(|step| {
                let open = step == LAST_STEP
                    || self.questions.iter().any(|question| {
                        question.step == step && !self.given.contains_key(&question.id)
                    });
                if step == now {
                    format!(
                        "{} {}",
                        paint(Style::Blue, "■"),
                        paint(Style::Blue, &bold(step))
                    )
                } else if open {
                    dim(&format!("□ {step}"))
                } else {
                    format!("{} {step}", paint(Style::Green, "✓"))
                }
            })
            .collect();
        let row = format!("{INDENT}{}", parts.join("    "));
        if output::visible(&row).chars().count() > width {
            return format!("{INDENT}{}", paint(Style::Blue, &format!("■ {now}")));
        }
        row
    }

    /// The title of the question with its number, and its help (`help`). Or the title of the last page.
    fn title(&self, width: usize, help: bool) -> Vec<String> {
        let Some(question) = self.questions.get(self.at) else {
            let title = format!("{INDENT}{}", bold("Check your answers"));
            return vec![title, String::new()];
        };
        let count = match &self.head {
            Some(_) => format!("question {} of {}", self.at + 1, self.questions.len()),
            None => String::new(),
        };
        // The number has 2 empty columns at its right, and 2 or more at its left.
        let room = width.saturating_sub(count.chars().count() + 4);
        let title = cut(&question.title, room.saturating_sub(2));
        let space = " ".repeat(room.saturating_sub(title.chars().count()));
        let row = format!("{INDENT}{}{space}{}", bold(&title), dim(&count));
        let mut rows = vec![row];
        if help {
            rows.extend(output::rows(&dim(&question.help), width));
        }
        rows.push(String::new());
        rows
    }

    /// The answers of the question, and the row that the person uses now. Or the last page: each
    /// answer, then Submit and the way back.
    fn body(&self, width: usize) -> (Vec<String>, usize) {
        let field = &self.field;
        match self.questions.get(self.at).map(|question| &question.kind) {
            Some(Kind::One(choices)) => (choice_rows(choices, field.row, None, width), field.row),
            Some(Kind::Many(choices)) => {
                let marked = Some(field.values.as_slice());
                (choice_rows(choices, field.row, marked, width), field.row)
            }
            Some(_) => {
                let rows = field.rows(width);
                let last = rows.len() - 1;
                (rows, last)
            }
            None => {
                let mut rows = self.answer_rows(width);
                rows.push(String::new());
                let at = rows.len() + field.row;
                let choices = SUBMIT.map(|label| Choice {
                    value: String::new(),
                    label: label.to_string(),
                    detail: String::new(),
                });
                rows.extend(choice_rows(&choices, field.row, None, width));
                (rows, at)
            }
        }
    }

    /// 1 row for each answer: the title of the question, and the answer.
    fn answer_rows(&self, width: usize) -> Vec<String> {
        let size = 22.min(width / 2);
        self.summary()
            .into_iter()
            .map(|(title, text)| {
                let title = cut(&title, size.saturating_sub(1));
                let text = cut(&text, width.saturating_sub(size + 4));
                format!("    {}{text}", dim(&format!("{title:<size$}")))
            })
            .collect()
    }

    /// The keys of the question on the screen.
    fn keys(&self) -> String {
        let own = match self.questions.get(self.at).map(|question| &question.kind) {
            None => "↑↓ select   Enter",
            Some(Kind::One(_)) => "↑↓ select   Enter record",
            Some(Kind::Many(_)) => "↑↓ move   Space select   Enter record",
            Some(Kind::Text(_)) => "Enter record",
            Some(Kind::List(_)) => "Enter add, empty to go on   Backspace remove",
        };
        let ways = match (&self.head, self.questions.get(self.at)) {
            (None, _) => "",
            (_, Some(_)) => "   ← previous   → next",
            (_, None) => "   ← previous",
        };
        format!("{own}{ways}   {CANCEL}")
    }
}

impl Field {
    /// A key in a text. Backspace removes the last character. In an empty field, it removes the last
    /// name of the list.
    fn edit(&mut self, key: u8) {
        self.error = None;
        match key {
            8 | 127 if self.text.is_empty() => drop(self.values.pop()),
            8 | 127 => {
                let mut text = String::from_utf8_lossy(&self.text).into_owned();
                text.pop();
                self.text = text.into_bytes();
            }
            b' '.. => self.text.push(key),
            _ => {}
        }
    }

    /// Add a name to the list, if the list does not have it.
    fn add(&mut self, name: String) {
        if self.values.contains(&name) {
            self.error = Some(format!("`{name}` is in the list already."));
        } else {
            self.values.push(name);
            self.text.clear();
        }
    }

    /// The names of the list, the text with its cursor, and the error.
    fn rows(&self, width: usize) -> Vec<String> {
        // The sign and its spaces take 6 columns. A text has 4 columns before it, and its cursor.
        let room = width.saturating_sub(6);
        let mut rows: Vec<String> = self
            .values
            .iter()
            .map(|name| format!("    {} {}", paint(Style::Green, "✓"), cut(name, room)))
            .collect();
        let text = String::from_utf8_lossy(&self.text).into_owned();
        // The end of a long text is at the cursor.
        let skip = text.chars().count().saturating_sub(room);
        let text: String = text.chars().skip(skip).collect();
        rows.push(format!("{INDENT}{} {text}▏", paint(Style::Blue, "❯")));
        if let Some(error) = &self.error {
            // A long word, for example a path, stays in 1 row and is cut.
            let error = output::rows(&format!("{INDENT}✗ {error}"), width);
            let sign = paint(Style::Red, "✗");
            rows.extend(
                error
                    .iter()
                    .map(|row| cut(row, width).replacen('✗', &sign, 1)),
            );
        }
        rows
    }
}

/// The rows of `choices`. The row `at` is blue. `marked` has the values of the marked choices of a
/// question with more than 1 answer. With None, each choice has its number.
fn choice_rows(
    choices: &[Choice],
    at: usize,
    marked: Option<&[String]>,
    width: usize,
) -> Vec<String> {
    let size = choices
        .iter()
        .map(|choice| choice.label.chars().count())
        .max()
        .unwrap_or(0);
    // The numbers of a list with 10 choices or more have the same width.
    let digits = choices.len().to_string().len();
    choices
        .iter()
        .enumerate()
        .map(|(index, choice)| {
            let sign = match marked {
                None => format!("{:>digits$}.", index + 1),
                Some(marked) if marked.contains(&choice.value) => paint(Style::Green, "■"),
                Some(_) => "□".to_string(),
            };
            let left = output::visible(&sign).chars().count() + 5;
            let size = size.min(width.saturating_sub(left));
            let label = cut(&choice.label, size);
            let label = format!("{label:<size$}");
            let detail = cut(&choice.detail, width.saturating_sub(left + size + 2));
            let detail = match detail.is_empty() {
                true => detail,
                false => format!("{INDENT}{}", dim(&detail)),
            };
            if index == at {
                let (sign, label) = (paint(Style::Blue, &sign), paint(Style::Blue, &label));
                format!("{INDENT}{} {sign} {label}{detail}", paint(Style::Blue, "❯"))
            } else {
                format!("    {} {label}{detail}", dim(&sign))
            }
        })
        .collect()
}

/// The part of `rows` that fits into `room` rows and has the row `at`. The first and the last row tell
/// the number of the hidden rows, when the window has the space for them.
fn view(rows: Vec<String>, at: usize, room: usize) -> Vec<String> {
    if rows.len() <= room {
        return rows;
    }
    if room < 3 {
        return rows.into_iter().skip(at).take(1).collect();
    }
    let inner = room - 2;
    let above = (at + 1).saturating_sub(inner);
    let below = rows.len() - above - inner;
    let hint = |arrow: &str, count: usize| match count {
        0 => String::new(),
        count => dim(&format!("    {arrow} {count} more")),
    };
    let mut shown = vec![hint("↑", above)];
    shown.extend(rows.into_iter().skip(above).take(inner));
    shown.push(hint("↓", below));
    shown
}

fn line(width: usize) -> String {
    dim(&"─".repeat(width))
}

/// `text` in `width` columns or less, with `…` at the place of the rest.
fn cut(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_string();
    }
    if width == 0 {
        return String::new();
    }
    let mut short: String = text.chars().take(width.saturating_sub(1)).collect();
    short.push('…');
    short
}

/// `text` in `width` columns or less, with `…` at the place of its start.
fn cut_left(text: &str, width: usize) -> String {
    let count = text.chars().count();
    if count <= width {
        return text.to_string();
    }
    let rest: String = text.chars().skip(count + 1 - width.max(1)).collect();
    format!("…{rest}")
}

/// The banner above the form, when it fits into the `room` rows that the form does not need: the
/// banner of 5 rows or of 1 row, with an empty row above and below it.
fn banner(width: usize, room: usize) -> Vec<String> {
    for width in [width, 0] {
        let banner = output::banner(width);
        if banner.len() + 2 <= room {
            let mut rows = vec![String::new()];
            rows.extend(banner);
            rows.push(String::new());
            return rows;
        }
    }
    Vec::new()
}
