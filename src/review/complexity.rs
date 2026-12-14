//! The cyclomatic complexity (CC) of each function of a source file, for the CRAP check of the gate
//! (S10a, `docs/scenarios/gate.md`). tree-sitter reads the file, and the rules of
//! `[languages.complexity]` in `assets/catalog/languages.toml` give the node kinds. The code only
//! knows the grammar crates: a grammar is code, not data.

use crate::catalog::{Complexity, Languages};
use anyhow::{Context, Result, bail};
use tree_sitter::{Language, Node, Parser};

/// A function of a source file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Function {
    /// The names of the scopes and of the functions around it, then its own name, with `.`.
    pub name: String,
    /// The first line, from 1.
    pub line: usize,
    /// The last line.
    pub end: usize,
    /// The start of the body: the line from 1, and the column from 0 in bytes. A unit of the
    /// coverage report belongs to the function from there to `end`.
    pub body: (usize, usize),
    pub cc: i64,
}

/// The grammar crate of a grammar key of `languages.toml`.
pub fn grammar(key: &str) -> Option<Language> {
    let language = match key {
        "python" => tree_sitter_python::LANGUAGE,
        "typescript" => tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
        "tsx" => tree_sitter_typescript::LANGUAGE_TSX,
        "javascript" => tree_sitter_javascript::LANGUAGE,
        "rust" => tree_sitter_rust::LANGUAGE,
        "go" => tree_sitter_go::LANGUAGE,
        "java" => tree_sitter_java::LANGUAGE,
        _ => return None,
    };
    Some(language.into())
}

/// The rules and the grammar key of the file `path`, from its extension. None: no rules.
pub fn rules_of<'a>(languages: &'a Languages, path: &str) -> Option<(&'a Complexity, &'a str)> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let (_, extension) = name.rsplit_once('.')?;
    let extension = extension.to_lowercase();
    languages.languages.iter().find_map(|language| {
        let rules = language.complexity.as_ref()?;
        rules
            .grammars
            .get(&extension)
            .map(|grammar| (rules, grammar.as_str()))
    })
}

/// True when `path` gets no rows (a test file, a migration): its name is a `skip_files` name, or a
/// folder of its path is a `skip_folders` name.
pub fn is_skipped(rules: &Complexity, path: &str) -> bool {
    let mut parts: Vec<&str> = path.split('/').collect();
    let name = parts.pop().unwrap_or(path);
    parts
        .iter()
        .any(|folder| rules.skip_folders.iter().any(|skip| skip == folder))
        || rules
            .skip_files
            .iter()
            .any(|pattern| matches(pattern, name))
}

/// A name with `*` for each text: `test_*.py`, `*.test.*`.
pub(crate) fn matches(pattern: &str, name: &str) -> bool {
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or("");
    let Some(mut rest) = name.strip_prefix(first) else {
        return false;
    };
    let parts: Vec<&str> = parts.collect();
    let Some((last, middle)) = parts.split_last() else {
        return rest.is_empty();
    };
    for part in middle {
        match rest.find(part) {
            Some(index) => rest = &rest[index + part.len()..],
            None => return false,
        }
    }
    rest.len() >= last.len() && rest.ends_with(last)
}

/// A parser for `language`. A build with no `Cargo.lock` (`cargo install` with no `--locked`) can
/// get a grammar of a version that the tree-sitter of the build does not read: then an error
/// (verified with the source of tree-sitter 0.27.2).
fn parser_of(language: &Language, grammar: &str) -> Result<Parser> {
    let mut parser = Parser::new();
    parser
        .set_language(language)
        .with_context(|| format!("cannot load the grammar `{grammar}`"))?;
    Ok(parser)
}

/// A frame of the walk: a scope or a function that the walk is in.
struct Frame {
    depth: usize,
    name: String,
    /// The index of the function in the list, for a function.
    function: Option<usize>,
}

/// The functions of `text` with the rules `rules` and the grammar `grammar`.
pub fn functions(text: &str, rules: &Complexity, grammar: &str) -> Result<Vec<Function>> {
    let Some(language) = self::grammar(grammar) else {
        bail!("loopness has no grammar `{grammar}`");
    };
    let mut parser = parser_of(&language, grammar)?;
    // `parse` gives no tree only to a parser with no language (tree-sitter 0.27.2).
    let tree = parser
        .parse(text, None)
        .expect("the parser has its language");
    let source = text.as_bytes();
    let mut found: Vec<Function> = Vec::new();
    let mut frames: Vec<Frame> = Vec::new();
    let mut cursor = tree.walk();
    let mut depth = 0;
    loop {
        let node = cursor.node();
        let kind = node.kind();
        if rules.functions.iter().any(|function| function == kind)
            && let Some(body) = node.child_by_field_name("body")
        {
            let own = own_name(node, source).unwrap_or_else(|| "<anonymous>".to_string());
            let start = body.start_position();
            found.push(Function {
                name: qualified(&frames, &own),
                line: node.start_position().row + 1,
                end: node.end_position().row + 1,
                body: (start.row + 1, start.column),
                cc: 1,
            });
            frames.push(Frame {
                depth,
                name: own,
                function: Some(found.len() - 1),
            });
        } else if rules.scopes.iter().any(|scope| scope == kind) {
            let name = field_text(node, "name", source)
                .or_else(|| field_text(node, "type", source))
                .unwrap_or_else(|| "<anonymous>".to_string());
            frames.push(Frame {
                depth,
                name,
                function: None,
            });
        } else if let Some(weight) = rules.decisions.get(kind)
            && let Some(index) = frames.iter().rev().find_map(|frame| frame.function)
        {
            found[index].cc += weight;
        }
        if cursor.goto_first_child() {
            depth += 1;
            continue;
        }
        loop {
            while frames.last().is_some_and(|frame| frame.depth == depth) {
                frames.pop();
            }
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return Ok(found);
            }
            depth -= 1;
        }
    }
}

/// The names of the frames, then `own`, with `.`.
fn qualified(frames: &[Frame], own: &str) -> String {
    let mut parts: Vec<&str> = frames.iter().map(|frame| frame.name.as_str()).collect();
    parts.push(own);
    parts.join(".")
}

/// The name of a function: its `name` field. Else the function is the `value` or the `right` of
/// a node that names it, for example `const price = (item) => ...` or `price: function () {}`. A
/// list of 1 value (Go: `price := func...`) can be between the function and that node. A function
/// in the arguments of a call has no name: the name of the call is not its name.
fn own_name(node: Node, source: &[u8]) -> Option<String> {
    if let Some(name) = field_text(node, "name", source) {
        return Some(name);
    }
    let parent = node.parent()?;
    named_value(parent, node, source).or_else(|| {
        (parent.named_child_count() == 1)
            .then(|| parent.parent())
            .flatten()
            .and_then(|holder| named_value(holder, parent, source))
    })
}

/// The name that `holder` gives to `value`, when `value` is its `value` or its `right` field.
fn named_value(holder: Node, value: Node, source: &[u8]) -> Option<String> {
    let is_value = ["value", "right"].into_iter().any(|field| {
        holder
            .child_by_field_name(field)
            .is_some_and(|child| child.id() == value.id())
    });
    if !is_value {
        return None;
    }
    ["name", "key", "left", "pattern"]
        .into_iter()
        .find_map(|field| field_text(holder, field, source))
}

/// The text of the field `field` of `node`, on 1 line.
fn field_text(node: Node, field: &str, source: &[u8]) -> Option<String> {
    let child = node.child_by_field_name(field)?;
    let text = child.utf8_text(source).ok()?;
    Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
}
