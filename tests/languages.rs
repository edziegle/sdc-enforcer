use sdc_enforcer::{ChangedLines, Language, Limits, Violation, ViolationKind, check};

const LIMITS: Limits = Limits {
    max_words: 50,
    max_lines: 3,
};

fn comment_lines(source: &str, language: Language) -> Vec<usize> {
    check(source, language, &LIMITS, &ChangedLines::All)
        .into_iter()
        .map(|Violation { line, kind }| {
            assert_eq!(kind, ViolationKind::Comment);
            line
        })
        .collect()
}

#[test]
fn javadoc_languages_allow_doc_blocks_and_flag_body_comments() {
    let cases = [
        (
            Language::Java,
            "/** A thing. */\nclass A {\n  void f() {\n    // no\n  }\n}\n",
        ),
        (
            Language::JavaScript,
            "/** A thing. */\nfunction f() {\n  f();\n  // no\n}\n",
        ),
        (
            Language::TypeScript,
            "/** A thing. */\nfunction f(): void {\n  f();\n  // no\n}\n",
        ),
        (
            Language::Tsx,
            "/** A thing. */\nfunction f() {\n  f();\n  // no\n}\n",
        ),
        (
            Language::Kotlin,
            "/** A thing. */\nfun f() {\n  f()\n  // no\n}\n",
        ),
        (
            Language::Php,
            "<?php\n/** A thing. */\nfunction f() {\n  // no\n}\n",
        ),
        (
            Language::Scala,
            "/** A thing. */\nobject A {\n  def f() = {\n    // no\n  }\n}\n",
        ),
    ];
    for (language, source) in cases {
        assert_eq!(comment_lines(source, language), vec![4], "{language:?}");
    }
}

#[test]
fn triple_slash_languages_allow_doc_lines_and_flag_body_comments() {
    let cases = [
        (
            Language::C,
            "/// A thing.\nvoid f(void) {\n  f();\n  // no\n}\n",
        ),
        (
            Language::Cpp,
            "/// A thing.\nvoid f() {\n  f();\n  // no\n}\n",
        ),
        (
            Language::CSharp,
            "/// A thing.\nclass A {\n  void F() {\n    // no\n  }\n}\n",
        ),
        (
            Language::Dart,
            "/// A thing.\nvoid f() {\n  f();\n  // no\n}\n",
        ),
        (
            Language::Solidity,
            "/// A thing.\ncontract A {\n  function f() public {\n    // no\n  }\n}\n",
        ),
        (
            Language::Swift,
            "/// A thing.\nfunc f() {\n  f()\n  // no\n}\n",
        ),
    ];
    for (language, source) in cases {
        assert_eq!(comment_lines(source, language), vec![4], "{language:?}");
    }
}
