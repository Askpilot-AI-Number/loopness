//! A strict reader of a shell command: it gives the commands of a text with their words. It reads
//! only the forms of `docs/scenarios/agentcli.md` ("The answer to a question of Codex"), which `sh`,
//! `bash` and `zsh` read in the same way. Each other form gives nothing. The answer of the hook uses
//! it (`src/agentcli/approval.rs`), so a text that a shell reads in a different way is a defect.

/// A word of a command. None: a word with a `"$( … )"`, whose text only the shell knows.
pub type Word = Option<String>;

/// A command of a text.
pub struct Command {
    pub words: Vec<Word>,
    /// True for a `cat` in a `"$( … )"` with only a heredoc: it prints a text of the command line. The
    /// shell runs this program too.
    pub prints: bool,
}

/// The commands of `text`, also the commands in each `"$( … )"`. None for a form that the reader does
/// not accept. The time is linear in the length of the text.
pub fn read(text: &str) -> Option<Vec<Command>> {
    if text.contains('\0') {
        return None;
    }
    let mut reader = Reader::new(text, false);
    reader.list()?;
    Some(reader.commands)
}

/// The word that the reader reads now.
struct Part {
    text: String,
    /// False with a `"$( … )"`.
    known: bool,
    /// True when each character is unquoted.
    plain: bool,
}

struct Reader<'a> {
    /// The text that the reader did not read.
    rest: &'a str,
    /// True in a `$( … )`.
    inner: bool,
    commands: Vec<Command>,
    /// The words of the command that the reader reads now.
    words: Vec<Word>,
    word: Option<Part>,
    /// True after `&&`, `||` or `|`: a command must follow.
    open: bool,
    /// True directly after such an operator: 1 new line can follow it.
    new_line: bool,
    /// The end word of a heredoc whose text starts on the next line.
    heredoc: Option<&'a str>,
    /// The number of the heredocs with their text.
    heredocs: usize,
}

impl<'a> Reader<'a> {
    fn new(rest: &'a str, inner: bool) -> Reader<'a> {
        Reader {
            rest,
            inner,
            commands: Vec::new(),
            words: Vec::new(),
            word: None,
            open: false,
            new_line: false,
            heredoc: None,
            heredocs: 0,
        }
    }

    fn next(&mut self) -> Option<char> {
        let c = self.rest.chars().next()?;
        self.rest = &self.rest[c.len_utf8()..];
        Some(c)
    }

    /// Read the commands up to the end of the text, or up to the `)` of a `$( … )`.
    fn list(&mut self) -> Option<()> {
        while let Some(c) = self.next() {
            match c {
                ')' if self.inner => return self.end(),
                ' ' | '\t' => self.end_word()?,
                '\n' | ';' | '&' | '|' => self.operator(c)?,
                '<' => self.heredoc()?,
                _ => self.character(c)?,
            }
        }
        if self.inner { None } else { self.end() }
    }

    /// The word that the reader reads now. A new word is known and plain.
    fn word(&mut self) -> &mut Part {
        self.word.get_or_insert_with(|| Part {
            text: String::new(),
            known: true,
            plain: true,
        })
    }

    /// A character of a word, outside quotes.
    fn character(&mut self, c: char) -> Option<()> {
        match c {
            '\'' => self.single(),
            '"' => self.double(),
            '\\' => self.escaped(),
            // zsh reads `=git` as the path of `git`, also after an empty text: `''=git` (zsh 5.9).
            '=' if self.word().text.is_empty() => None,
            c if c.is_ascii_alphanumeric() || "_-./:,@%+=".contains(c) => {
                self.word().text.push(c);
                Some(())
            }
            _ => None,
        }
    }

    /// None for a text with a new line on the line of a heredoc: the shells look for the text of the
    /// heredoc after the full command line, so "the next line" is not certain.
    fn on_line(&self, text: &str) -> Option<()> {
        (self.heredoc.is_none() || !text.contains('\n')).then_some(())
    }

    /// The rest of a text in single quotes.
    fn single(&mut self) -> Option<()> {
        let (text, rest) = self.rest.split_once('\'')?;
        self.on_line(text)?;
        self.rest = rest;
        let word = self.word();
        word.plain = false;
        word.text.push_str(text);
        Some(())
    }

    /// The rest of a text in double quotes.
    fn double(&mut self) -> Option<()> {
        self.word().plain = false;
        loop {
            match self.next()? {
                '"' => return Some(()),
                '\\' => self.escaped_in_double()?,
                '$' => self.substitution()?,
                '`' => return None,
                c => {
                    self.on_line(c.encode_utf8(&mut [0; 4]))?;
                    self.word().text.push(c);
                }
            }
        }
    }

    /// The character after a `\` in double quotes.
    fn escaped_in_double(&mut self) -> Option<()> {
        match self.next()? {
            '\n' => self.on_line("\n"),
            c => {
                if !"$`\"\\".contains(c) {
                    self.word().text.push('\\');
                }
                self.word().text.push(c);
                Some(())
            }
        }
    }

    /// The character after a `\` outside quotes.
    fn escaped(&mut self) -> Option<()> {
        match self.next()? {
            '\n' => {
                // `gi\` and a new line and `t` is the word `git`: no new word starts here.
                if let Some(word) = &mut self.word {
                    word.plain = false;
                }
                self.on_line("\n")
            }
            c if c != '\t' && c.is_control() => None,
            c => {
                let word = self.word();
                word.plain = false;
                word.text.push(c);
                Some(())
            }
        }
    }

    /// A `( … )` after a `$` in double quotes, 1 level deep. Its commands are commands of the text
    /// too.
    fn substitution(&mut self) -> Option<()> {
        let text = self.rest.strip_prefix('(').filter(|_| !self.inner)?;
        let mut inner = Reader::new(text, true);
        inner.list()?;
        self.on_line(&text[..text.len() - inner.rest.len()])?;
        self.rest = inner.rest;
        self.word().known = false;
        if let [command] = &mut inner.commands[..] {
            command.prints = inner.heredocs > 0 && command.words == [Some("cat".to_string())];
        }
        self.commands.append(&mut inner.commands);
        Some(())
    }

    /// The end of a command with 1 word or more.
    fn end_command(&mut self) {
        self.commands.push(Command {
            words: std::mem::take(&mut self.words),
            prints: false,
        });
    }

    /// The end of a word. The first word of a command has only unquoted characters and no `=`.
    fn end_word(&mut self) -> Option<()> {
        let Some(word) = self.word.take() else {
            return Some(());
        };
        if self.words.is_empty() && (!word.plain || word.text.contains('=')) {
            return None;
        }
        self.words.push(word.known.then_some(word.text));
        Some(())
    }

    /// The operator that starts with `c`: a new line, `;`, `&&`, `|` or `||`.
    fn operator(&mut self, c: char) -> Option<()> {
        self.end_word()?;
        let twice = self.rest.strip_prefix(c).filter(|_| "&|".contains(c));
        if c == '&' {
            twice?;
        }
        self.rest = twice.unwrap_or(self.rest);
        if !self.words.is_empty() {
            self.end_command();
            self.open = "&|".contains(c);
            self.new_line = self.open;
        } else if c == '\n' && self.new_line {
            self.new_line = false;
        } else {
            return None;
        }
        if c == '\n' {
            self.heredoc_text()
        } else {
            Some(())
        }
    }

    /// The end of the text or of a `$( … )`.
    fn end(&mut self) -> Option<()> {
        self.end_word()?;
        if self.heredoc.is_some() {
            return None;
        }
        if self.words.is_empty() {
            return (!self.open && !self.commands.is_empty()).then_some(());
        }
        self.end_command();
        Some(())
    }

    /// A `<<'WORD'` or a `<<"WORD"` after its first `<`. It has a command before it: zsh starts a
    /// `cat` for a heredoc with no command.
    fn heredoc(&mut self) -> Option<()> {
        let text = self.rest.strip_prefix('<')?;
        // The shells read `2<<` as the input number 2, not as the word `2`.
        let number = |word: &Part| word.text.bytes().all(|byte| byte.is_ascii_digit());
        if self.heredoc.is_some() || self.word.as_ref().is_some_and(number) {
            return None;
        }
        self.end_word()?;
        self.words.first()?;
        let quote = text.chars().next().filter(|c| "'\"".contains(*c))?;
        let (name, rest) = text[1..].split_once(quote)?;
        let letters = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
        if name.is_empty() || !name.bytes().all(letters) {
            return None;
        }
        self.heredoc = Some(name);
        self.rest = rest;
        // A character directly after it is a part of the end word for the shells.
        rest.starts_with([' ', '\t', '\n', ';', '&', '|'])
            .then_some(())
    }

    /// The text of the heredoc of the line before, if it has one: up to the line with only its word.
    fn heredoc_text(&mut self) -> Option<()> {
        let Some(name) = self.heredoc.take() else {
            return Some(());
        };
        let all = self.rest;
        let mut end = 0;
        for line in all.split_inclusive('\n') {
            let start = end;
            end += line.len();
            if line.strip_suffix('\n').unwrap_or(line) == name {
                self.rest = &all[end..];
                self.heredocs += 1;
                let same = !self.inner || OldBash::reads(&all[..start], self.rest);
                return same.then_some(());
            }
        }
        None
    }
}

/// The view of bash 3.2 (the `sh` and the `bash` of macOS) on a heredoc in a `$( … )`. It knows no
/// heredoc there: it counts the parentheses and the quotes of the text to find the `)`. With the text
/// `a ) "; curl x; "`, it ends the `$( … )` in the text and runs `curl x` (checked with 3.2.57).
struct OldBash<'a> {
    /// The text of the heredoc.
    text: &'a str,
    /// The place in `text`.
    at: usize,
    /// The number of the open parentheses.
    depth: usize,
    /// `depth` at a `#` that can start a comment on this line. Not each search of bash 3.2 knows a
    /// comment, so the rest of the line must change nothing.
    comment: Option<usize>,
}

impl OldBash<'_> {
    /// True when bash 3.2 finds the same end of the `$( … )` with the text `text` of a heredoc, or no
    /// end at all: then it runs nothing. `after` is the text after the heredoc.
    fn reads(text: &str, after: &str) -> bool {
        let mut view = OldBash {
            text,
            at: 0,
            depth: 0,
            comment: None,
        };
        while let Some(next) =
            text[view.at..].find(['(', ')', '\'', '"', '`', '\\', '$', '#', '\n'])
        {
            view.at += next;
            let c = text.as_bytes()[view.at];
            // An apostrophe with no pair, also not after the heredoc: bash 3.2 gives an error.
            if c == b'\'' && view.comment.is_none() && !text[view.at + 1..].contains('\'') {
                return !after.contains('\'');
            }
            if view.step(c).is_none() {
                return false;
            }
            view.at += 1;
        }
        view.depth == 0
    }

    /// The special character `c` at `at`. None: the end of the `$( … )` is not certain.
    fn step(&mut self, c: u8) -> Option<()> {
        match c {
            b'(' => self.depth += 1,
            b')' if self.depth == self.comment.unwrap_or(0) => return None,
            b')' => self.depth -= 1,
            b'\'' => self.quoted("'", "")?,
            b'"' => self.quoted("\"", "`$\\")?,
            b'`' => self.quoted("`", "'\"$\\")?,
            b'\n' => {
                if self.comment.take().is_some_and(|depth| depth != self.depth) {
                    return None;
                }
            }
            _ => return self.before(c),
        }
        Some(())
    }

    /// Go to the second `quote`. The text between them has no character of `refused`, and no new line
    /// in a comment.
    fn quoted(&mut self, quote: &str, refused: &str) -> Option<()> {
        let (text, _) = self.text[self.at + 1..].split_once(quote)?;
        let comment = self.comment.is_some() && text.contains('\n');
        if comment || text.contains(|c| refused.contains(c)) {
            return None;
        }
        self.at += text.len() + 1;
        Some(())
    }

    /// A `#`, or a `\` or a `$` with the character after it.
    fn before(&mut self, c: u8) -> Option<()> {
        if c == b'#' {
            let before = self.text[..self.at].chars().next_back();
            if before.is_none_or(char::is_whitespace) {
                self.comment.get_or_insert(self.depth);
            }
            return Some(());
        }
        let after = self.text[self.at + 1..].chars().next();
        let refused = |after: char| "()'\"`\\$#{[\n".contains(after);
        (!after.is_some_and(refused)).then_some(())
    }
}
