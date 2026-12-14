//! Finds comments by scanning text, for formats without an AST parser.

use std::sync::LazyLock;

use regex::Regex;

/// How one text format spells comments and strings.
pub(crate) struct ScanRules {
    pub line_markers: &'static [&'static str],
    pub blocks: &'static [(&'static str, &'static str)],
    pub quotes: &'static [char],
    pub markers_need_word_start: bool,
    pub markers_only_at_line_start: bool,
    pub skips_fences: bool,
    pub skips_code_spans: bool,
    pub doc_line_marker: Option<&'static str>,
    pub find_doc_strings: fn(&str) -> Vec<ScannedComment>,
}

/// A comment found by the scanner, with its 1-based line span.
pub(crate) struct ScannedComment {
    pub first_line: usize,
    pub last_line: usize,
    pub text: String,
}

const WORD_BOUNDARIES: &str = " \t;|&(){}";

struct OpenBlock {
    closer: &'static str,
    first_line: usize,
    text: String,
}

/// Every comment in `source` under `rules`.
pub(crate) fn scan(rules: &ScanRules, source: &str) -> Vec<ScannedComment> {
    let mut comments = Vec::new();
    let mut block: Option<OpenBlock> = None;
    let mut quote: Option<String> = None;
    let mut fence: Option<Fence> = None;
    let line_count = source.split('\n').count();
    for (number, line) in (1..).zip(source.split('\n')) {
        let trimmed = line.trim_start();
        if rules.skips_fences && block.is_none() {
            match &fence {
                Some(open) => {
                    if open.is_closed_by(trimmed) {
                        fence = None;
                    }
                    continue;
                }
                None => {
                    if let Some(opened) = Fence::opened_by(trimmed) {
                        fence = Some(opened);
                        continue;
                    }
                }
            }
        }
        if rules.markers_only_at_line_start {
            if rules
                .line_markers
                .iter()
                .any(|marker| trimmed.starts_with(marker))
            {
                comments.push(ScannedComment {
                    first_line: number,
                    last_line: number,
                    text: trimmed.to_string(),
                });
            }
            continue;
        }
        if quote.as_ref().is_some_and(|open| open.chars().count() == 1) {
            quote = None;
        }
        if let Some(open) = block.as_mut() {
            open.text.push('\n');
        }
        let mut index = 0;
        while index < line.len() {
            let rest = &line[index..];
            if let Some(open) = block.as_mut() {
                match rest.find(open.closer) {
                    None => {
                        open.text.push_str(rest);
                        break;
                    }
                    Some(offset) => {
                        let end = offset + open.closer.len();
                        open.text.push_str(&rest[..end]);
                        let closed = block.take().expect("block is open");
                        comments.push(ScannedComment {
                            first_line: closed.first_line,
                            last_line: number,
                            text: closed.text,
                        });
                        index += end;
                        continue;
                    }
                }
            }
            if let Some(open) = &quote {
                if rest.starts_with('\\') {
                    index += char_len_at(line, index);
                    if index < line.len() {
                        index += char_len_at(line, index);
                    }
                } else if rest.starts_with(open.as_str()) {
                    index += open.len();
                    quote = None;
                } else {
                    index += char_len_at(line, index);
                }
                continue;
            }
            if rules.skips_code_spans && rest.starts_with('`') {
                index += code_span_len(rest);
                continue;
            }
            if let Some((opener, closer)) = rules
                .blocks
                .iter()
                .find(|(opener, _)| rest.starts_with(opener))
            {
                block = Some(OpenBlock {
                    closer,
                    first_line: number,
                    text: opener.to_string(),
                });
                index += opener.len();
                continue;
            }
            let at_word_start = !rules.markers_need_word_start
                || line[..index]
                    .chars()
                    .last()
                    .is_none_or(|previous| WORD_BOUNDARIES.contains(previous));
            if at_word_start
                && rules
                    .line_markers
                    .iter()
                    .any(|marker| rest.starts_with(marker))
            {
                comments.push(ScannedComment {
                    first_line: number,
                    last_line: number,
                    text: rest.to_string(),
                });
                break;
            }
            match rules
                .quotes
                .iter()
                .find(|&&candidate| rest.starts_with(candidate))
            {
                Some(&candidate) => {
                    let triple = candidate.to_string().repeat(3);
                    let opened = if rest.starts_with(&triple) {
                        triple
                    } else {
                        candidate.to_string()
                    };
                    index += opened.len();
                    quote = Some(opened);
                }
                None => index += char_len_at(line, index),
            }
        }
    }
    if let Some(open) = block {
        comments.push(ScannedComment {
            first_line: open.first_line,
            last_line: line_count,
            text: open.text,
        });
    }
    comments
}

struct Fence {
    marker: char,
    length: usize,
}

impl Fence {
    fn opened_by(trimmed: &str) -> Option<Fence> {
        let marker = trimmed.chars().next().filter(|c| matches!(c, '`' | '~'))?;
        let length = run_length(trimmed, marker);
        let info = &trimmed[length..];
        (length >= 3 && !(marker == '`' && info.contains('`'))).then_some(Fence { marker, length })
    }

    fn is_closed_by(&self, trimmed: &str) -> bool {
        let length = run_length(trimmed, self.marker);
        length >= self.length && trimmed[length..].trim().is_empty()
    }
}

fn run_length(text: &str, marker: char) -> usize {
    text.chars().take_while(|&c| c == marker).count() * marker.len_utf8()
}

/// The length of the code span starting at `rest`, or of its opening backticks if it never closes.
fn code_span_len(rest: &str) -> usize {
    let opening = run_length(rest, '`');
    let mut index = opening;
    while let Some(offset) = rest[index..].find('`') {
        let start = index + offset;
        let closing = run_length(&rest[start..], '`');
        if closing == opening {
            return start + closing;
        }
        index = start + closing;
    }
    opening
}

fn char_len_at(line: &str, index: usize) -> usize {
    line[index..].chars().next().map_or(1, char::len_utf8)
}

static CLOJURE_DOC_FORM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"\((?:defn-?|defmacro|defmulti|defprotocol|ns)\s+(?:\^\S+\s+)*[^\s()\[\]"]+\s+""#)
        .expect("clojure doc form pattern compiles")
});

/// The docstrings of Clojure definitions and namespaces in `source`.
pub(crate) fn clojure_doc_strings(source: &str) -> Vec<ScannedComment> {
    CLOJURE_DOC_FORM
        .find_iter(source)
        .filter_map(|form| {
            let opening_quote = form.end() - 1;
            let closing_quote = closing_quote_after(source, opening_quote)?;
            let line_of = |offset: usize| source[..offset].matches('\n').count() + 1;
            Some(ScannedComment {
                first_line: line_of(opening_quote),
                last_line: line_of(closing_quote),
                text: source[opening_quote..=closing_quote].to_string(),
            })
        })
        .collect()
}

fn closing_quote_after(source: &str, opening_quote: usize) -> Option<usize> {
    let mut escaped = false;
    for (offset, character) in source[opening_quote + 1..].char_indices() {
        match character {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => return Some(opening_quote + 1 + offset),
            _ => {}
        }
    }
    None
}
