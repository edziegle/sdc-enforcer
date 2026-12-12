//! Finds comments and over-long docstrings in source code.

mod directives;

use std::collections::BTreeSet;

use ast_grep_core::tree_sitter::LanguageExt;
use ast_grep_language::SupportLang;

/// A language the enforcer can parse.
pub enum Language {
    Rust,
}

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
    _language: Language,
    limits: &Limits,
    changed: &ChangedLines,
) -> Vec<Violation> {
    let tree = SupportLang::Rust.ast_grep(source);
    let mut violations = Vec::new();
    let mut docstrings: Vec<Docstring> = Vec::new();
    let root = tree.root();
    let comments = root.dfs().filter(|node| is_comment_kind(&node.kind()));
    for node in comments {
        let text = node.text().trim_end().to_string();
        let first_line = node.start_pos().line() + 1;
        let last_line = first_line + text.lines().count() - 1;
        let in_body = node.ancestors().any(|ancestor| ancestor.kind() == "block");
        let own_line = starts_its_line(source, node.range().start);
        let documents_something = is_inner_doc(&text)
            || node
                .next_all()
                .any(|sibling| !is_comment_kind(&sibling.kind()));
        if in_body || !own_line || !documents_something || !is_rust_doc(&text) {
            if !changed.touches(first_line, last_line) {
                continue;
            }
            let source_line = source.lines().nth(first_line - 1).unwrap_or_default();
            if directives::is_directive(&text, first_line, source_line) {
                continue;
            }
            violations.push(Violation {
                line: first_line,
                kind: ViolationKind::Comment,
            });
            continue;
        }
        let words = count_doc_words(&text);
        let line_marker = line_doc_marker(&text);
        match docstrings.last_mut() {
            Some(previous)
                if line_marker.is_some()
                    && previous.line_marker == line_marker
                    && previous.last_line + 1 == first_line =>
            {
                previous.last_line = last_line;
                previous.words += words;
            }
            _ => docstrings.push(Docstring {
                first_line,
                last_line,
                words,
                line_marker,
            }),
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

struct Docstring {
    first_line: usize,
    last_line: usize,
    words: usize,
    line_marker: Option<&'static str>,
}

fn line_doc_marker(comment: &str) -> Option<&'static str> {
    ["///", "//!"]
        .into_iter()
        .find(|marker| comment.starts_with(marker))
}

impl Docstring {
    fn violations(&self, limits: &Limits) -> Vec<Violation> {
        let lines = self.last_line - self.first_line + 1;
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

const DOC_MARKERS: [&str; 6] = ["///", "//!", "/**", "/*!", "*/", "*"];

fn count_doc_words(comment: &str) -> usize {
    comment
        .lines()
        .map(|line| {
            let line = line.trim();
            let line = DOC_MARKERS
                .iter()
                .find_map(|marker| line.strip_prefix(marker))
                .unwrap_or(line);
            line.trim_end().trim_end_matches("*/")
        })
        .map(|line| line.split_whitespace().count())
        .sum()
}

fn is_comment_kind(kind: &str) -> bool {
    matches!(kind, "line_comment" | "block_comment")
}

fn is_inner_doc(comment: &str) -> bool {
    comment.starts_with("//!") || comment.starts_with("/*!")
}

fn starts_its_line(source: &str, offset: usize) -> bool {
    let line_start = source[..offset]
        .rfind('\n')
        .map_or(0, |newline| newline + 1);
    source[line_start..offset].trim().is_empty()
}

fn is_rust_doc(comment: &str) -> bool {
    let outer_line = comment.starts_with("///") && !comment.starts_with("////");
    let outer_block =
        comment.starts_with("/**") && !comment.starts_with("/***") && comment != "/**/";
    outer_line || outer_block || is_inner_doc(comment)
}
