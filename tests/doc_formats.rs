use sdc_enforcer::{ChangedLines, Language, Limits, Violation, ViolationKind, check};

const LIMITS: Limits = Limits {
    max_words: 50,
    max_lines: 3,
};

fn violations(source: &str, language: Language) -> Vec<Violation> {
    check(source, language, &LIMITS, &ChangedLines::All)
}

fn comment_at(line: usize) -> Violation {
    Violation {
        line,
        kind: ViolationKind::Comment,
    }
}

fn too_many_lines_at(line: usize, lines: usize) -> Violation {
    Violation {
        line,
        kind: ViolationKind::DocstringTooManyLines { lines, max: 3 },
    }
}

#[test]
fn ruby_comments_above_definitions_are_docs_and_body_comments_are_not() {
    let source = "# A thing.\n# @return [Integer]\ndef f\n  1\n  # no\nend\n";

    assert_eq!(violations(source, Language::Ruby), vec![comment_at(5)]);
}

#[test]
fn ruby_doc_markers_are_not_words_and_lines_are_capped() {
    let fifty_words = ["word"; 25].join(" ");
    let at_cap = format!("# {fifty_words}\n# {fifty_words}\ndef f\nend\n");
    let over_lines = "# One.\n# Two.\n# Three.\n# Four.\ndef f\nend\n";

    assert_eq!(violations(&at_cap, Language::Ruby), vec![]);
    assert_eq!(violations(over_lines, Language::Ruby), vec![too_many_lines_at(1, 4)]);
}
