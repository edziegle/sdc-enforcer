//! Finds comments and over-long docstrings in source code.

mod directives;
mod languages;
mod scanner;

pub use directives::{CustomDirectives, is_generated};
pub use languages::Language;

use languages::Grammar;

use std::collections::BTreeSet;

use ast_grep_core::Node;
use ast_grep_core::tree_sitter::{LanguageExt, StrDoc};
use ast_grep_language::SupportLang;

/// Caps on a single docstring.
pub struct Limits {
    pub max_words: usize,
    pub max_lines: usize,
}

/// Which lines of a file are checked.
pub enum ChangedLines {
    All,
    Only(BTreeSet<usize>),
}

impl ChangedLines {
    fn touches(&self, first_line: usize, last_line: usize) -> bool {
        if first_line > last_line {
            return false;
        }
        match self {
            ChangedLines::All => true,
            ChangedLines::Only(lines) => lines.range(first_line..=last_line).next().is_some(),
        }
    }
}

/// A rule broken at a line of a file.
#[derive(Debug, PartialEq, Eq)]
pub struct Violation {
    pub line: usize,
    pub kind: ViolationKind,
}

/// The rule a violation breaks.
#[derive(Debug, PartialEq, Eq)]
pub enum ViolationKind {
    Comment,
    DocstringTooManyLines { lines: usize, max: usize },
    DocstringTooManyWords { words: usize, max: usize },
}

/// Reports every violation on the checked lines of `source`.
pub fn check(
    source: &str,
    language: Language,
    limits: &Limits,
    changed: &ChangedLines,
) -> Vec<Violation> {
    check_allowing(
        source,
        language,
        limits,
        &CustomDirectives::default(),
        changed,
    )
}

/// Like [`check`], but also allows comments that match the repo's `custom` directives.
pub fn check_allowing(
    source: &str,
    language: Language,
    limits: &Limits,
    custom: &CustomDirectives,
    changed: &ChangedLines,
) -> Vec<Violation> {
    let is_directive = |text: &str, line: usize| {
        directives::is_directive(text, line, source_line(source, line), language, custom)
    };
    let syntax = match language.grammar() {
        Grammar::Ast(syntax) => syntax,
        Grammar::Scan(rules) => {
            return check_scanned(source, rules, limits, changed, is_directive);
        }
    };
    let is_comment = |kind: &str| syntax.comment_kinds.contains(&kind);
    let tree = syntax.parser.ast_grep(source);
    let mut violations = Vec::new();
    let mut docstrings: Vec<Docstring> = Vec::new();
    let root = tree.root();
    let comments = root.dfs().filter(|node| is_comment(&node.kind()));
    for node in comments {
        let text = node.text().trim_end().to_string();
        let first_line = node.start_pos().line() + 1;
        let last_line = first_line + text.lines().count().saturating_sub(1);
        let in_body = node
            .ancestors()
            .any(|ancestor| syntax.body_kinds.contains(&ancestor.kind().as_ref()));
        let own_line = starts_its_line(source, node.range().start);
        let documents_something =
            (syntax.is_inner_doc)(&text) || documents_next_item(&node, last_line, is_comment);
        let continues_doc = !in_body
            && own_line
            && syntax
                .doc_continuation
                .is_some_and(|marker| text.starts_with(marker))
            && docstrings.last().is_some_and(|previous| {
                previous.line_marker.is_some() && previous.last_line + 1 == first_line
            });
        if continues_doc {
            let previous = docstrings.last_mut().expect("continued docstring exists");
            previous.last_line = last_line;
            previous.words += count_words(&text);
            previous.content_lines += count_content_lines(&text);
            continue;
        }
        if in_body || !own_line || !documents_something || !(syntax.is_doc)(&text) {
            if !changed.touches(first_line, last_line) {
                continue;
            }
            if is_directive(&text, first_line) {
                continue;
            }
            violations.push(Violation {
                line: first_line,
                kind: ViolationKind::Comment,
            });
            continue;
        }
        let words = count_words(&text);
        let line_marker = syntax
            .line_doc_markers
            .iter()
            .copied()
            .find(|marker| text.starts_with(marker));
        match docstrings.last_mut() {
            Some(previous)
                if line_marker.is_some()
                    && previous.line_marker == line_marker
                    && previous.last_line + 1 == first_line =>
            {
                previous.last_line = last_line;
                previous.words += words;
                previous.content_lines += count_content_lines(&text);
            }
            _ => docstrings.push(Docstring {
                first_line,
                last_line,
                words,
                content_lines: count_content_lines(&text),
                line_marker,
            }),
        }
    }
    for node in root.dfs().filter(|node| (syntax.is_doc_string)(node)) {
        let text = node.text();
        let first_line = node.start_pos().line() + 1;
        docstrings.push(Docstring {
            first_line,
            last_line: first_line + text.lines().count().saturating_sub(1),
            words: count_words(&text),
            content_lines: count_content_lines(&text),
            line_marker: None,
        });
    }
    let string_statements = root
        .dfs()
        .filter(|node| is_string_statement(node, syntax.string_statement_kinds));
    for node in string_statements {
        let text = node.text();
        let first_line = node.start_pos().line() + 1;
        let last_line = first_line + text.lines().count().saturating_sub(1);
        if syntax.string_docstrings && is_python_docstring_position(&node) {
            docstrings.push(Docstring {
                first_line,
                last_line,
                words: count_words(&text),
                content_lines: count_content_lines(&text),
                line_marker: None,
            });
        } else if changed.touches(first_line, last_line) && !is_directive(&text, first_line) {
            violations.push(Violation {
                line: first_line,
                kind: ViolationKind::Comment,
            });
        }
    }
    violations.extend(
        docstrings
            .iter()
            .filter(|docstring| changed.touches(docstring.first_line, docstring.last_line))
            .flat_map(|docstring| docstring.violations(limits)),
    );
    violations.sort_by_key(|violation| violation.line);
    violations
}

fn check_scanned(
    source: &str,
    rules: &scanner::ScanRules,
    limits: &Limits,
    changed: &ChangedLines,
    is_directive: impl Fn(&str, usize) -> bool,
) -> Vec<Violation> {
    let mut violations = Vec::new();
    let mut docstrings: Vec<Docstring> = Vec::new();
    for comment in scanner::scan(rules, source) {
        let line = source_line(source, comment.first_line);
        let is_doc_line = rules
            .doc_line_marker
            .is_some_and(|marker| line.trim_start().starts_with(marker));
        if is_doc_line {
            let lines = count_content_lines(&comment.text);
            match docstrings.last_mut() {
                Some(previous) if previous.last_line + 1 == comment.first_line => {
                    previous.last_line = comment.last_line;
                    previous.words += count_words(&comment.text);
                    previous.content_lines += lines;
                }
                _ => docstrings.push(Docstring {
                    first_line: comment.first_line,
                    last_line: comment.last_line,
                    words: count_words(&comment.text),
                    content_lines: lines,
                    line_marker: rules.doc_line_marker,
                }),
            }
            continue;
        }
        if changed.touches(comment.first_line, comment.last_line)
            && !is_directive(&comment.text, comment.first_line)
        {
            violations.push(Violation {
                line: comment.first_line,
                kind: ViolationKind::Comment,
            });
        }
    }
    docstrings.extend(
        (rules.find_doc_strings)(source)
            .into_iter()
            .map(|doc| Docstring {
                first_line: doc.first_line,
                last_line: doc.last_line,
                words: count_words(&doc.text),
                content_lines: count_content_lines(&doc.text),
                line_marker: None,
            }),
    );
    violations.extend(
        docstrings
            .iter()
            .filter(|docstring| changed.touches(docstring.first_line, docstring.last_line))
            .flat_map(|docstring| docstring.violations(limits)),
    );
    violations.sort_by_key(|violation| violation.line);
    violations
}

/// Whether the comment ending at `last_line` sits directly above a named item, with only
/// other comments and no blank line between them.
fn documents_next_item(
    comment: &Node<StrDoc<SupportLang>>,
    last_line: usize,
    is_comment: impl Fn(&str) -> bool,
) -> bool {
    let mut previous_end = last_line;
    for sibling in comment.next_all() {
        let start = sibling.start_pos().line() + 1;
        if start > previous_end + 1 {
            return false;
        }
        if !is_comment(&sibling.kind()) {
            return sibling.is_named();
        }
        previous_end = start + sibling.text().trim_end().lines().count().saturating_sub(1);
    }
    false
}

fn source_line(source: &str, line: usize) -> &str {
    source.lines().nth(line - 1).unwrap_or_default()
}

fn is_string_statement(node: &Node<StrDoc<SupportLang>>, string_kinds: &[&str]) -> bool {
    node.kind() == "expression_statement"
        && node
            .child(0)
            .is_some_and(|child| string_kinds.contains(&child.kind().as_ref()))
        && node.children().filter(|child| child.is_named()).count() == 1
}

fn is_python_docstring_position(node: &Node<StrDoc<SupportLang>>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    let definition = parent
        .parent()
        .map(|definition| definition.kind().to_string());
    let in_module = parent.kind() == "module";
    let in_class = parent.kind() == "block" && definition.as_deref() == Some("class_definition");
    let in_function =
        parent.kind() == "block" && definition.as_deref() == Some("function_definition");
    let previous = node
        .prev_all()
        .find(|sibling| sibling.is_named() && sibling.kind() != "comment");
    let first_statement = previous.is_none();
    let follows_assignment = previous.is_some_and(|statement| {
        statement.kind() == "expression_statement"
            && statement
                .child(0)
                .is_some_and(|child| child.kind() == "assignment")
    });
    (first_statement && (in_module || in_class || in_function))
        || (follows_assignment && (in_module || in_class))
}

fn count_words(docstring: &str) -> usize {
    content_lines(docstring)
        .into_iter()
        .flat_map(str::split_whitespace)
        .filter(|token| token.chars().any(char::is_alphanumeric))
        .count()
}

fn count_content_lines(docstring: &str) -> usize {
    content_lines(docstring).len()
}

fn content_lines(docstring: &str) -> Vec<&str> {
    let lines: Vec<&str> = docstring.lines().collect();
    let heredoc = lines.len() >= 2 && lines[0].trim_start().starts_with("<<");
    let inside = if heredoc {
        &lines[1..lines.len() - 1]
    } else {
        &lines[..]
    };
    inside
        .iter()
        .copied()
        .filter(|line| !is_non_content_line(line.trim()))
        .collect()
}

fn is_non_content_line(line: &str) -> bool {
    if line.is_empty() {
        return true;
    }
    let unprefixed = line.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let quote = ["\"\"\"", "'''", "\"", "'"].contains(&unprefixed);
    let block = ["/**", "/*!", "*/", "**/", "*"].contains(&line);
    let line_marker = [
        "//", "///", "//!", "#", "#'", "# --", "--", "---", "-- |", "-- ^",
    ]
    .contains(&line);
    let yaml_block_scalar =
        line.starts_with(['|', '>']) && line.chars().all(|c| "|>-+0123456789".contains(c));
    quote || block || line_marker || yaml_block_scalar
}

struct Docstring {
    first_line: usize,
    last_line: usize,
    words: usize,
    content_lines: usize,
    line_marker: Option<&'static str>,
}

impl Docstring {
    fn violations(&self, limits: &Limits) -> Vec<Violation> {
        let lines = self.content_lines;
        let too_many_lines =
            (lines > limits.max_lines).then_some(ViolationKind::DocstringTooManyLines {
                lines,
                max: limits.max_lines,
            });
        let too_many_words =
            (self.words > limits.max_words).then_some(ViolationKind::DocstringTooManyWords {
                words: self.words,
                max: limits.max_words,
            });
        [too_many_lines, too_many_words]
            .into_iter()
            .flatten()
            .map(|kind| Violation {
                line: self.first_line,
                kind,
            })
            .collect()
    }
}

fn starts_its_line(source: &str, offset: usize) -> bool {
    let line_start = source[..offset]
        .rfind('\n')
        .map_or(0, |newline| newline + 1);
    source[line_start..offset].trim().is_empty()
}
