//! Recognizes comments that tools need, which the ban allows.

use std::sync::LazyLock;

use regex::Regex;

const DIRECTIVE_PATTERNS: [&str; 31] = [
    r"(?:(?:ruff|flake8):\s*)?noqa(?::\s*[A-Z]+[0-9]+(?:\s*,\s*[A-Z]+[0-9]+)*)?",
    r"ruff:\s*(?:disable|enable)\[[A-Z]+[0-9]+(?:\s*,\s*[A-Z]+[0-9]+)*\]",
    r"ruff:\s*isort:\s*skip(?:_file)?",
    r"ty:\s*ignore(?:\[[\w\-]+(?:\s*,\s*[\w\-]+)*\])?",
    r"type:\s*ignore(?:\[[\w\-]+(?:\s*,\s*[\w\-]+)*\])?",
    r"pyright:\s*ignore(?:\[\w+(?:\s*,\s*\w+)*\])?",
    r"pylint:\s*disable=[\w\-]+(?:\s*,\s*[\w\-]+)*",
    r"pragma:\s*no\s*cover",
    r"fmt:\s*(?:off|on|skip)",
    r"isort:\s*skip(?:_file)?",
    r"eslint-(?:disable|enable)(?:-next-line|-line)?(?:\s+[@\w\-/]+(?:\s*,\s*[@\w\-/]+)*)?",
    r"@ts-(?:expect-error|ignore|nocheck)",
    r"prettier-ignore",
    r"istanbul ignore (?:next|if|else|file)",
    r"c8 ignore (?:next|start|stop)(?: \d+)?",
    r"go:[a-z]+(?:\s.*)?",
    r"\+build .+",
    r"shellcheck(?:\s+(?:disable|enable|source|shell|external-sources)=\S+)+",
    r"frozen_string_literal:\s*(?:true|false)",
    r"rubocop:(?:disable|enable|todo)\s+[\w/]+(?:\s*,\s*[\w/]+)*",
    r"syntax=\S+",
    r"escape=\S",
    r"swiftlint:(?:disable|enable)(?::next|:this|:previous)?(?:\s+\w+)+",
    r"clang-format (?:off|on)",
    r"NOLINT(?:NEXTLINE|BEGIN|END)?(?:\([\w\-.,]+\))?",
    r"nolint(?::[\w,]+)?",
    r"SPDX-License-Identifier:\s*\S+(?:\s+(?:AND|OR|WITH)\s+\S+)*",
    r"yaml-language-server:\s*\$schema=\S+",
    r"@flow(?:\s+strict)?",
    r#"<reference (?:path|types|lib)="[^"]+"\s*/>"#,
    r"(?:use strict|use client|use server)",
];

static DIRECTIVE: LazyLock<Regex> = LazyLock::new(|| {
    let alternatives = DIRECTIVE_PATTERNS.map(|pattern| format!("(?:{pattern})"));
    Regex::new(&format!("^(?:{})$", alternatives.join("|"))).expect("directive patterns compile")
});

static COMMENT_MARKERS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^\s*(?:#+|//[/!]?|/\*+!?|--|;+|<!--|")\s*"#).expect("marker pattern compiles")
});

static COMMENT_CLOSERS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s*(?:\*+/|-->)\s*$").expect("closer pattern compiles"));

static ENCODING_COOKIE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^#.*?coding[:=]\s*[-\w.]+").expect("cookie pattern compiles"));

static PINNED_ACTION: LazyLock<Regex> = LazyLock::new(|| {
    let action = r"[\w.\-]+/[\w.\-/]+@[0-9a-f]{40}";
    Regex::new(&format!(
        r#"^\s*(?:-\s+)?uses:\s*(?:"{action}"|'{action}'|{action})\s+#"#
    ))
    .expect("pinned action pattern compiles")
});

static PINNED_ACTION_TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:tag=)?v?\d+(?:\.\d+)*(?:-[\w.]+)?$").expect("tag pattern compiles")
});

/// Whether `comment`, starting at 1-based `line` on `source_line`, is a directive some tool needs.
pub fn is_directive(comment: &str, line: usize, source_line: &str) -> bool {
    let comment = comment.trim();
    let first_line = comment.lines().next().unwrap_or_default();
    if line == 1 && first_line.starts_with("#!") {
        return true;
    }
    if line <= 2 && ENCODING_COOKIE.is_match(first_line) {
        return true;
    }
    if comment.contains('\n') {
        return false;
    }
    let body = COMMENT_MARKERS.replace(comment, "");
    let body = COMMENT_CLOSERS.replace(&body, "");
    let body = body
        .trim()
        .trim_end_matches(';')
        .trim()
        .trim_matches(['\'', '"', '`'])
        .trim();
    if PINNED_ACTION.is_match(source_line) && PINNED_ACTION_TAG.is_match(body) {
        return true;
    }
    DIRECTIVE.is_match(body)
}
