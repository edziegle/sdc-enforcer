use sdc_enforcer::{ChangedLines, Language, Limits, Violation, ViolationKind, check};

const DEFAULT_LIMITS: Limits = Limits {
    max_words: 50,
    max_lines: 3,
};

#[test]
fn plain_comment_on_changed_line_is_a_violation() {
    let source = "fn main() {\n    // say hello\n    println!(\"hi\");\n}\n";

    let violations = check(source, Language::Rust, &DEFAULT_LIMITS, &ChangedLines::All);

    assert_eq!(
        violations,
        vec![Violation {
            line: 2,
            kind: ViolationKind::Comment,
        }]
    );
}

#[test]
fn short_doc_comment_is_allowed() {
    let source = "/// Greets the user.\nfn main() {}\n";

    let violations = check(source, Language::Rust, &DEFAULT_LIMITS, &ChangedLines::All);

    assert_eq!(violations, vec![]);
}

#[test]
fn doc_comment_over_line_cap_is_a_violation() {
    let source = "/// One.\n/// Two.\n/// Three.\n/// Four.\nfn main() {}\n";

    let violations = check(source, Language::Rust, &DEFAULT_LIMITS, &ChangedLines::All);

    assert_eq!(
        violations,
        vec![Violation {
            line: 1,
            kind: ViolationKind::DocstringTooManyLines { lines: 4, max: 3 },
        }]
    );
}

#[test]
fn doc_comment_over_word_cap_is_a_violation() {
    let limits = Limits {
        max_words: 5,
        max_lines: 3,
    };
    let source = "/// Greets the user by\n/// their full name.\nfn main() {}\n";

    let violations = check(source, Language::Rust, &limits, &ChangedLines::All);

    assert_eq!(
        violations,
        vec![Violation {
            line: 1,
            kind: ViolationKind::DocstringTooManyWords { words: 7, max: 5 },
        }]
    );
}

#[test]
fn comment_on_unchanged_line_is_ignored() {
    let source = "fn main() {\n    // say hello\n    println!(\"hi\");\n}\n";
    let changed = ChangedLines::Only([3].into());

    let violations = check(source, Language::Rust, &DEFAULT_LIMITS, &changed);

    assert_eq!(violations, vec![]);
}

#[test]
fn docstring_with_any_changed_line_is_checked_whole() {
    let source = "/// One.\n/// Two.\n/// Three.\n/// Four.\nfn main() {}\n";
    let changed = ChangedLines::Only([4].into());

    let violations = check(source, Language::Rust, &DEFAULT_LIMITS, &changed);

    assert_eq!(
        violations,
        vec![Violation {
            line: 1,
            kind: ViolationKind::DocstringTooManyLines { lines: 4, max: 3 },
        }]
    );
}

#[test]
fn adjacent_module_and_item_docs_are_capped_separately() {
    let limits = Limits {
        max_words: 50,
        max_lines: 1,
    };
    let source = "//! The module.\n/// The function.\nfn main() {}\n";

    let violations = check(source, Language::Rust, &limits, &ChangedLines::All);

    assert_eq!(violations, vec![]);
}

#[test]
fn doc_comment_inside_function_body_is_a_comment() {
    let source = "fn main() {\n    /// Not documentation.\n    let x = 1;\n}\n";

    let violations = check(source, Language::Rust, &DEFAULT_LIMITS, &ChangedLines::All);

    assert_eq!(
        violations,
        vec![Violation {
            line: 2,
            kind: ViolationKind::Comment,
        }]
    );
}

#[test]
fn doc_comment_after_code_on_its_line_is_a_comment() {
    let source = "const A: u8 = 1; /// Trailing.\nconst B: u8 = 2;\n";

    let violations = check(source, Language::Rust, &DEFAULT_LIMITS, &ChangedLines::All);

    assert_eq!(
        violations,
        vec![Violation {
            line: 1,
            kind: ViolationKind::Comment,
        }]
    );
}

#[test]
fn doc_comment_with_nothing_to_document_is_a_comment() {
    let source = "fn main() {}\n/// Dangling.\n";

    let violations = check(source, Language::Rust, &DEFAULT_LIMITS, &ChangedLines::All);

    assert_eq!(
        violations,
        vec![Violation {
            line: 2,
            kind: ViolationKind::Comment,
        }]
    );
}

#[test]
fn tool_directive_is_allowed() {
    let source = "// SPDX-License-Identifier: MIT\nfn main() {}\n";

    let violations = check(source, Language::Rust, &DEFAULT_LIMITS, &ChangedLines::All);

    assert_eq!(violations, vec![]);
}

#[test]
fn go_doc_comment_is_allowed_and_body_comment_is_not() {
    let source = "package main\n\n// Main runs the program.\nfunc main() {\n\t// say hi\n}\n";

    let violations = check(source, Language::Go, &DEFAULT_LIMITS, &ChangedLines::All);

    assert_eq!(
        violations,
        vec![Violation {
            line: 5,
            kind: ViolationKind::Comment,
        }]
    );
}

#[test]
fn block_doc_enclosure_lines_do_not_count_toward_the_line_cap() {
    let source = "/**\n * One.\n * Two.\n * Three.\n */\nfn main() {}\n";

    let violations = check(source, Language::Rust, &DEFAULT_LIMITS, &ChangedLines::All);

    assert_eq!(violations, vec![]);
}
