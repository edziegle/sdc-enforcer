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
    assert_eq!(
        violations(over_lines, Language::Ruby),
        vec![too_many_lines_at(1, 4)]
    );
}

#[test]
fn haddock_docs_are_docs_and_binding_comments_are_not() {
    let source = "-- | A thing.\n-- More.\nf :: Int\nf = 1\n  where\n    -- no\n    g = 2\n";

    assert_eq!(violations(source, Language::Haskell), vec![comment_at(6)]);
}

#[test]
fn ldoc_comments_continue_across_plain_lines_and_function_comments_are_not_docs() {
    let source = "--- A thing.\n-- More.\n-- Even more.\n-- Most.\nlocal function f()\n  -- no\n  return 1\nend\n";

    assert_eq!(
        violations(source, Language::Lua),
        vec![too_many_lines_at(1, 4), comment_at(6)]
    );
}

#[test]
fn haddock_docs_are_capped() {
    let source = "-- | One.\n-- Two.\n-- Three.\n-- Four.\nf :: Int\nf = 1\n";

    assert_eq!(
        violations(source, Language::Haskell),
        vec![too_many_lines_at(1, 4)]
    );
}

#[test]
fn elixir_doc_attributes_are_capped_and_comments_are_not_docs() {
    let source = "defmodule A do\n  @moduledoc \"\"\"\n  One.\n  Two.\n  Three.\n  Four.\n  \"\"\"\n\n  # no\n  @doc \"Does f.\"\n  def f, do: 1\nend\n";

    assert_eq!(
        violations(source, Language::Elixir),
        vec![too_many_lines_at(2, 4), comment_at(9)]
    );
}

#[test]
fn roxygen_lines_are_docs_and_other_r_comments_are_not() {
    let source = "#' One.\n#' Two.\n#' Three.\n#' Four.\nf <- function(x) {\n  # no\n  x\n}\n";

    assert_eq!(
        violations(source, Language::R),
        vec![too_many_lines_at(1, 4), comment_at(6)]
    );
}

#[test]
fn clojure_docstrings_are_capped_and_semicolon_comments_are_not_docs() {
    let source = "(ns a.core \"The namespace.\")\n(defn f\n  \"One.\n  Two.\n  Three.\n  Four.\"\n  [x]\n  ; no\n  x)\n";

    assert_eq!(
        violations(source, Language::Clojure),
        vec![too_many_lines_at(3, 4), comment_at(8)]
    );
}

#[test]
fn terraform_descriptions_are_capped_and_comments_are_not_docs() {
    let source = "variable \"a\" {\n  # no\n  description = <<EOT\nOne.\nTwo.\nThree.\nFour.\nEOT\n  type = string\n}\n\noutput \"b\" {\n  description = \"The b.\"\n  value       = 1\n}\n";

    assert_eq!(
        violations(source, Language::Hcl),
        vec![comment_at(2), too_many_lines_at(3, 4)]
    );
}

#[test]
fn helm_doc_comments_are_capped_and_other_comments_are_not_docs() {
    let source = "# -- One.\n# Two.\n# Three.\n# Four.\nreplicas: 1\nimage:\n  # -- The tag.\n  tag: v1\n  # no\n  pull: Always\n";

    assert_eq!(
        violations(source, Language::HelmValues),
        vec![too_many_lines_at(1, 4), comment_at(9)]
    );
}

#[test]
fn cloudformation_descriptions_are_capped() {
    let yaml = "AWSTemplateFormatVersion: \"2010-09-09\"\nDescription: |\n  One.\n  Two.\n  Three.\n  Four.\nParameters:\n  Name:\n    Type: String\n    Description: The name.\n";
    let json = "{\n  \"AWSTemplateFormatVersion\": \"2010-09-09\",\n  \"Description\": \"one two three four five six\"\n}\n";
    let few_words = Limits {
        max_words: 5,
        max_lines: 3,
    };

    assert_eq!(
        violations(yaml, Language::CloudFormationYaml),
        vec![too_many_lines_at(2, 4)]
    );
    assert_eq!(
        check(
            json,
            Language::CloudFormationJson,
            &few_words,
            &ChangedLines::All
        ),
        vec![Violation {
            line: 3,
            kind: ViolationKind::DocstringTooManyWords { words: 6, max: 5 },
        }]
    );
}

#[test]
fn github_action_descriptions_are_capped() {
    let source = "name: Greet\ndescription: Greets.\ninputs:\n  who:\n    description: >-\n      One.\n      Two.\n      Three.\n      Four.\n    required: true\n# no\nruns:\n  using: node20\n  main: index.js\n";

    assert_eq!(
        violations(source, Language::GitHubAction),
        vec![too_many_lines_at(5, 4), comment_at(11)]
    );
}
