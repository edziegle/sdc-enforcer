use sdc_enforcer::{
    ChangedLines, CustomDirectives, Language, Limits, Violation, ViolationKind, check,
    check_allowing,
};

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

#[test]
fn blank_doc_lines_do_not_count_toward_the_line_cap() {
    let rust = "/// One.\n///\n/// Two.\n/// Three.\nfn main() {}\n";
    let java = "/**\n * One.\n *\n * Two.\n * Three.\n */\nclass A {}\n";
    let go = "package main\n\n// One.\n//\n// Two.\n// Three.\nfunc main() {}\n";

    assert_eq!(
        check(rust, Language::Rust, &DEFAULT_LIMITS, &ChangedLines::All),
        vec![]
    );
    assert_eq!(
        check(java, Language::Java, &DEFAULT_LIMITS, &ChangedLines::All),
        vec![]
    );
    assert_eq!(
        check(go, Language::Go, &DEFAULT_LIMITS, &ChangedLines::All),
        vec![]
    );
}

#[test]
fn doc_comment_separated_by_a_blank_line_is_a_comment() {
    let source = "/// Detached.\n\nfn main() {}\n";

    let violations = check(source, Language::Rust, &DEFAULT_LIMITS, &ChangedLines::All);

    assert_eq!(
        violations,
        vec![Violation {
            line: 1,
            kind: ViolationKind::Comment
        }]
    );
}

#[test]
fn doc_block_before_a_closing_brace_is_a_comment() {
    let source = "class A {\n  void f() {}\n  /** Dangling. */\n}\n";

    let violations = check(source, Language::Java, &DEFAULT_LIMITS, &ChangedLines::All);

    assert_eq!(
        violations,
        vec![Violation {
            line: 3,
            kind: ViolationKind::Comment
        }]
    );
}

#[test]
fn go_comment_separated_from_its_declaration_is_a_comment() {
    let source = "package main\n\n// Stray note.\n\nfunc main() {}\n";

    let violations = check(source, Language::Go, &DEFAULT_LIMITS, &ChangedLines::All);

    assert_eq!(
        violations,
        vec![Violation {
            line: 3,
            kind: ViolationKind::Comment
        }]
    );
}

#[test]
fn ruby_comment_before_end_is_a_comment() {
    let source = "class A\n  def f; end\n  # Dangling.\nend\n";

    let violations = check(source, Language::Ruby, &DEFAULT_LIMITS, &ChangedLines::All);

    assert_eq!(
        violations,
        vec![Violation {
            line: 3,
            kind: ViolationKind::Comment
        }]
    );
}

#[test]
fn doc_comment_followed_by_attribute_documents_the_item() {
    let source = "/// A point.\n#[derive(Debug)]\nstruct Point;\n";

    let violations = check(source, Language::Rust, &DEFAULT_LIMITS, &ChangedLines::All);

    assert_eq!(violations, vec![]);
}

#[test]
fn go_directives_are_allowed_only_in_go() {
    let go = "//go:build linux\n\npackage main\n\n//go:generate stringer -type=Pill\n//go:note not a directive\n// go:embed spaced.txt\n";
    let rust = "//go:build linux\n// +build linux\nfn main() {}\n";

    let go_lines: Vec<usize> = check(go, Language::Go, &DEFAULT_LIMITS, &ChangedLines::All)
        .into_iter()
        .map(|violation| violation.line)
        .collect();
    let rust_lines: Vec<usize> = check(rust, Language::Rust, &DEFAULT_LIMITS, &ChangedLines::All)
        .into_iter()
        .map(|violation| violation.line)
        .collect();

    assert_eq!(go_lines, vec![6, 7]);
    assert_eq!(rust_lines, vec![1, 2]);
}

#[test]
fn modern_tool_directives_are_allowed() {
    let source = "\
// biome-ignore lint/suspicious/noExplicitAny: third-party type
let a: any = f();
// oxlint-disable-next-line no-console
console.log(a);
/* v8 ignore next */
const b = /*#__PURE__*/ g();
const c = /* @__PURE__ */ g();
import(/* @vite-ignore */ path);
";

    let violations = check(
        source,
        Language::TypeScript,
        &DEFAULT_LIMITS,
        &ChangedLines::All,
    );

    assert_eq!(violations, vec![]);
}

#[test]
fn python_checker_directives_are_allowed() {
    let source = "# mypy: disable-error-code=\"union-attr\"\nimport subprocess  # nosec B404\nx = 1  # nosec\n";

    let violations = check(
        source,
        Language::Python,
        &DEFAULT_LIMITS,
        &ChangedLines::All,
    );

    assert_eq!(violations, vec![]);
}

#[test]
fn custom_directives_allow_matching_comments() {
    let custom = CustomDirectives::new(&["NOTE\\(\\w+\\)".to_string()]).expect("pattern compiles");
    let source = "fn main() {\n    // NOTE(ci)\n    // NOTE(ci) and more\n}\n";

    let violations = check_allowing(
        source,
        Language::Rust,
        &DEFAULT_LIMITS,
        &custom,
        &ChangedLines::All,
    );

    assert_eq!(
        violations,
        vec![Violation {
            line: 3,
            kind: ViolationKind::Comment
        }]
    );
}
