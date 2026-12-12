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
