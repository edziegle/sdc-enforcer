//! How each supported language spells comments, docs and function bodies.

use ast_grep_language::SupportLang;

/// A language the enforcer can parse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Go,
    Rust,
}

/// The syntax facts the checker needs about one language.
pub(crate) struct Syntax {
    pub parser: SupportLang,
    pub comment_kinds: &'static [&'static str],
    pub body_kinds: &'static [&'static str],
    pub is_doc: fn(&str) -> bool,
    pub is_inner_doc: fn(&str) -> bool,
    pub line_doc_markers: &'static [&'static str],
}

impl Language {
    /// The language of the file at `path`, judged by its extension.
    pub fn from_path(path: &str) -> Option<Language> {
        let extension = path.rsplit_once('.')?.1;
        match extension {
            "go" => Some(Language::Go),
            "rs" => Some(Language::Rust),
            _ => None,
        }
    }

    pub(crate) fn syntax(self) -> Syntax {
        match self {
            Language::Go => Syntax {
                parser: SupportLang::Go,
                comment_kinds: &["comment"],
                body_kinds: &["block"],
                is_doc: |comment| comment.starts_with("//"),
                is_inner_doc: |_| false,
                line_doc_markers: &["//"],
            },
            Language::Rust => Syntax {
                parser: SupportLang::Rust,
                comment_kinds: &["line_comment", "block_comment"],
                body_kinds: &["block"],
                is_doc: is_rust_doc,
                is_inner_doc: is_rust_inner_doc,
                line_doc_markers: &["///", "//!"],
            },
        }
    }
}

fn is_rust_inner_doc(comment: &str) -> bool {
    comment.starts_with("//!") || comment.starts_with("/*!")
}

fn is_rust_doc(comment: &str) -> bool {
    let outer_line = comment.starts_with("///") && !comment.starts_with("////");
    let outer_block =
        comment.starts_with("/**") && !comment.starts_with("/***") && comment != "/**/";
    outer_line || outer_block || is_rust_inner_doc(comment)
}
