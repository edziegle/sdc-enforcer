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

#[test]
fn languages_without_doc_syntax_flag_every_comment() {
    let cases = [
        (Language::Bash, "#!/bin/bash\necho hi\n# no\n"),
        (Language::Css, "a {\n  color: red;\n  /* no */\n}\n"),
        (
            Language::Elixir,
            "defmodule A do\n  def f, do: 1\n  # no\nend\n",
        ),
        (Language::Haskell, "module A where\nf = 1\n-- no\n"),
        (
            Language::Hcl,
            "variable \"a\" {\n  type = string\n  # no\n}\n",
        ),
        (Language::Html, "<p>\n  hi\n  <!-- no -->\n</p>\n"),
        (Language::Json, "{\n  \"a\": 1\n  // no\n}\n"),
        (Language::Lua, "local a = 1\nprint(a)\n-- no\n"),
        (Language::Nix, "{\n  a = 1;\n  # no\n}\n"),
        (Language::Ruby, "def f\n  1\n  # no\nend\n"),
        (Language::Yaml, "a: 1\nb: 2\n# no\n"),
    ];
    for (language, source) in cases {
        assert_eq!(comment_lines(source, language), vec![3], "{language:?}");
    }
}

#[test]
fn javascript_string_statements_are_comments_except_directives() {
    let source = "\"use strict\";\nfunction f() {\n  \"explains f\";\n}\n";

    assert_eq!(comment_lines(source, Language::JavaScript), vec![3]);
}

#[test]
fn scanned_formats_flag_comments_outside_strings() {
    let cases = [
        (Language::HashComments, "a = \"x # not\"\nb = 1\n# no\n"),
        (
            Language::SlashComments,
            "message A {\n  int32 b = 1;\n  // no\n}\n",
        ),
        (
            Language::SlashAndMarkupComments,
            "<template>\n  <p/>\n  <!-- no -->\n</template>\n",
        ),
        (Language::Ini, "[a]\nb = c ; not\n; no\n"),
        (Language::Sql, "select 1;\nselect '--not';\n-- no\n"),
        (
            Language::Markdown,
            "# Title\n\n<!-- no -->\n\n```sh\n# fenced, fine\n```\n",
        ),
        (Language::Lisp, "(def a 1)\n(def b \"; not\")\n; no\n"),
        (Language::Vim, "set nu\nlet a = \"x\"\n\" no\n"),
    ];
    for (language, source) in cases {
        assert_eq!(comment_lines(source, language), vec![3], "{language:?}");
    }
}

#[test]
fn markdown_skips_code_spans_and_nested_fences() {
    let source = "\
Write `<!-- x -->` or ``a ` <!-- y -->`` inline.
````md
```html
<!-- in a nested fence -->
```
<!-- still fenced -->
````
<!-- no -->
";

    assert_eq!(comment_lines(source, Language::Markdown), vec![8]);
}

#[test]
fn helm_values_variants_are_detected() {
    for name in [
        "values.yaml",
        "values-prod.yaml",
        "chart/values.dev.yml",
        "values_ci.yaml",
    ] {
        assert_eq!(
            Language::detect(name, "a: 1\n"),
            Some(Language::HelmValues),
            "{name}"
        );
    }
    for name in ["valuesfile.yaml", "my-values.yaml"] {
        assert_eq!(
            Language::detect(name, "a: 1\n"),
            Some(Language::Yaml),
            "{name}"
        );
    }
}

#[test]
fn windows_path_separators_detect_special_file_names() {
    assert_eq!(
        Language::detect(r"chart\values.yaml", ""),
        Some(Language::HelmValues)
    );
    assert_eq!(Language::detect(r"dir\Gemfile", ""), Some(Language::Ruby));
}
