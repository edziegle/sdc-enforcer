use sdc_enforcer::{ChangedLines, Language, Limits, Violation, ViolationKind, check};

const LIMITS: Limits = Limits {
    max_words: 50,
    max_lines: 3,
};

fn violations(source: &str) -> Vec<Violation> {
    check(source, Language::Python, &LIMITS, &ChangedLines::All)
}

fn comment_at(line: usize) -> Violation {
    Violation {
        line,
        kind: ViolationKind::Comment,
    }
}

#[test]
fn hash_comment_is_flagged_and_function_docstring_is_not() {
    let source = "def f():\n    \"\"\"Does a thing.\"\"\"\n    # no\n    return 1\n";

    assert_eq!(violations(source), vec![comment_at(3)]);
}

#[test]
fn docstring_over_line_cap_is_flagged() {
    let source = "def f():\n    \"\"\"One.\n\n    Two.\n    Three.\n    \"\"\"\n    return 1\n";

    assert_eq!(
        violations(source),
        vec![Violation {
            line: 2,
            kind: ViolationKind::DocstringTooManyLines { lines: 4, max: 3 },
        }]
    );
}

#[test]
fn string_statement_that_is_not_a_docstring_is_a_comment() {
    let source = "def f():\n    x = 1\n    \"\"\"Explains x.\"\"\"\n    return x\n";

    assert_eq!(violations(source), vec![comment_at(3)]);
}

#[test]
fn attribute_docstrings_in_module_and_class_bodies_are_docstrings() {
    let source =
        "LIMIT = 3\n\"\"\"The cap.\"\"\"\n\n\nclass A:\n    x = 1\n    \"\"\"The x.\"\"\"\n";

    assert_eq!(violations(source), vec![]);
}

#[test]
fn enclosure_only_lines_do_not_count_toward_the_line_cap() {
    let source = "def f():\n    \"\"\"\n    One.\n    Two.\n    Three.\n    \"\"\"\n    return 1\n";

    assert_eq!(violations(source), vec![]);
}
