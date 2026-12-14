//! How each supported language spells comments, docs and function bodies.

use ast_grep_core::Node;
use ast_grep_core::tree_sitter::StrDoc;
use ast_grep_language::SupportLang;

use crate::scanner::{self, ScanRules};

/// A language the enforcer can parse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Bash,
    Css,
    Elixir,
    Haskell,
    Hcl,
    Html,
    Json,
    Lua,
    Nix,
    Ruby,
    Yaml,
    HelmValues,
    CloudFormationYaml,
    CloudFormationJson,
    GitHubAction,
    C,
    Cpp,
    CSharp,
    Dart,
    Go,
    Java,
    JavaScript,
    Kotlin,
    Php,
    Python,
    Rust,
    Scala,
    Solidity,
    Swift,
    Tsx,
    TypeScript,
    HashComments,
    SlashComments,
    SlashAndMarkupComments,
    Ini,
    Sql,
    Markdown,
    Lisp,
    Vim,
    R,
    Clojure,
}

/// How the checker finds comments in one language.
pub(crate) enum Grammar {
    Ast(Syntax),
    Scan(&'static ScanRules),
}

const HASH: ScanRules = ScanRules {
    line_markers: &["#"],
    blocks: &[],
    quotes: &['"', '\''],
    markers_need_word_start: true,
    markers_only_at_line_start: false,
    skips_fences: false,
    skips_code_spans: false,
    doc_line_marker: None,
    find_doc_strings: |_| Vec::new(),
};

const SLASH: ScanRules = ScanRules {
    line_markers: &["//"],
    blocks: &[("/*", "*/")],
    quotes: &['"', '\'', '`'],
    markers_need_word_start: false,
    markers_only_at_line_start: false,
    skips_fences: false,
    skips_code_spans: false,
    doc_line_marker: None,
    find_doc_strings: |_| Vec::new(),
};

const SLASH_AND_MARKUP: ScanRules = ScanRules {
    blocks: &[("/*", "*/"), ("<!--", "-->")],
    ..SLASH
};

const CLOJURE: ScanRules = ScanRules {
    find_doc_strings: scanner::clojure_doc_strings,
    ..LISP
};

const R: ScanRules = ScanRules {
    doc_line_marker: Some("#'"),
    ..HASH
};

const INI: ScanRules = ScanRules {
    line_markers: &[";", "#"],
    blocks: &[],
    quotes: &[],
    markers_need_word_start: false,
    markers_only_at_line_start: true,
    skips_fences: false,
    skips_code_spans: false,
    doc_line_marker: None,
    find_doc_strings: |_| Vec::new(),
};

const SQL: ScanRules = ScanRules {
    line_markers: &["--"],
    blocks: &[("/*", "*/")],
    quotes: &['\'', '"'],
    ..BLANK_RULES
};

const MARKDOWN: ScanRules = ScanRules {
    line_markers: &[],
    blocks: &[("<!--", "-->")],
    quotes: &[],
    skips_fences: true,
    skips_code_spans: true,
    ..BLANK_RULES
};

const LISP: ScanRules = ScanRules {
    line_markers: &[";"],
    blocks: &[],
    quotes: &['"'],
    ..BLANK_RULES
};

const VIM: ScanRules = ScanRules {
    line_markers: &["\""],
    ..INI
};

const BLANK_RULES: ScanRules = ScanRules {
    line_markers: &[],
    blocks: &[],
    quotes: &[],
    markers_need_word_start: false,
    markers_only_at_line_start: false,
    skips_fences: false,
    skips_code_spans: false,
    doc_line_marker: None,
    find_doc_strings: |_| Vec::new(),
};

/// A node in a parsed source file.
pub(crate) type SyntaxNode<'a> = Node<'a, StrDoc<SupportLang>>;

/// The syntax facts the checker needs about one language.
pub(crate) struct Syntax {
    pub parser: SupportLang,
    pub comment_kinds: &'static [&'static str],
    pub body_kinds: &'static [&'static str],
    pub is_doc: fn(&str) -> bool,
    pub is_inner_doc: fn(&str) -> bool,
    pub line_doc_markers: &'static [&'static str],
    pub string_statement_kinds: &'static [&'static str],
    pub string_docstrings: bool,
    pub doc_continuation: Option<&'static str>,
    pub is_doc_string: fn(&SyntaxNode) -> bool,
}

impl Language {
    /// The language of the file at `path`, judged by its name, extension, or shebang line.
    pub fn detect(path: &str, source: &str) -> Option<Language> {
        let name = path
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(path)
            .to_lowercase();
        Language::from_file_name(&name)
            .or_else(|| Language::from_extension(name.rsplit_once('.')?.1))
            .or_else(|| Language::from_shebang(source))
            .map(|language| language.refine_by_content(source))
    }

    fn refine_by_content(self, source: &str) -> Language {
        let cloudformation = source.contains("AWSTemplateFormatVersion");
        match self {
            Language::Yaml if cloudformation => Language::CloudFormationYaml,
            Language::Json if cloudformation => Language::CloudFormationJson,
            other => other,
        }
    }

    fn from_file_name(name: &str) -> Option<Language> {
        match name {
            "gemfile" | "rakefile" | "brewfile" | "podfile" | "vagrantfile" => Some(Language::Ruby),
            ".bashrc" | ".bash_profile" | ".zshrc" | ".zprofile" | ".zshenv" | ".zlogin"
            | ".profile" | ".envrc" => Some(Language::Bash),
            _ if is_helm_values_file(name) => Some(Language::HelmValues),
            "action.yaml" | "action.yml" => Some(Language::GitHubAction),
            "makefile" | "gnumakefile" | "dockerfile" | "containerfile" | "justfile"
            | "cmakelists.txt" => Some(Language::HashComments),
            ".vimrc" | ".gvimrc" => Some(Language::Vim),
            _ if name.starts_with("dockerfile.") || name.starts_with("containerfile.") => {
                Some(Language::HashComments)
            }
            _ => None,
        }
    }

    fn from_shebang(source: &str) -> Option<Language> {
        let interpreter_line = source.lines().next()?.strip_prefix("#!")?;
        interpreter_line
            .split(|c: char| c.is_whitespace() || c == '/')
            .map(|word| word.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.'))
            .find_map(|interpreter| match interpreter {
                "python" | "uv" => Some(Language::Python),
                "bash" | "sh" | "zsh" | "dash" | "ksh" => Some(Language::Bash),
                "node" => Some(Language::JavaScript),
                "deno" | "bun" => Some(Language::TypeScript),
                "ruby" => Some(Language::Ruby),
                "perl" => Some(Language::HashComments),
                _ => None,
            })
    }

    fn from_extension(extension: &str) -> Option<Language> {
        match extension {
            "toml" | "mk" | "dockerfile" | "containerfile" | "cfg" | "conf" | "properties"
            | "env" | "gitignore" | "gitattributes" | "dockerignore" | "editorconfig" | "pl"
            | "pm" | "ps1" | "fish" | "cmake" | "tmux" | "just" => Some(Language::HashComments),
            "scss" | "less" | "sass" | "proto" | "groovy" | "gradle" | "zig" | "kdl" => {
                Some(Language::SlashComments)
            }
            "vue" | "svelte" => Some(Language::SlashAndMarkupComments),
            "ini" => Some(Language::Ini),
            "sql" => Some(Language::Sql),
            "md" | "markdown" | "mdx" => Some(Language::Markdown),
            "clj" | "cljs" | "cljc" | "edn" => Some(Language::Clojure),
            "el" | "lisp" | "scm" => Some(Language::Lisp),
            "vim" => Some(Language::Vim),
            "r" => Some(Language::R),
            "sh" | "bash" | "zsh" | "ksh" | "bats" => Some(Language::Bash),
            "css" => Some(Language::Css),
            "ex" | "exs" => Some(Language::Elixir),
            "hs" => Some(Language::Haskell),
            "hcl" | "tf" | "tfvars" => Some(Language::Hcl),
            "html" | "htm" | "xhtml" | "xml" | "svg" | "plist" | "xsd" => Some(Language::Html),
            "json" | "jsonc" | "json5" => Some(Language::Json),
            "lua" => Some(Language::Lua),
            "nix" => Some(Language::Nix),
            "rb" | "rake" | "gemspec" => Some(Language::Ruby),
            "yml" | "yaml" => Some(Language::Yaml),
            "c" | "h" => Some(Language::C),
            "cc" | "cpp" | "cxx" | "hpp" | "hh" | "hxx" | "ino" => Some(Language::Cpp),
            "cs" => Some(Language::CSharp),
            "dart" => Some(Language::Dart),
            "go" => Some(Language::Go),
            "java" => Some(Language::Java),
            "js" | "mjs" | "cjs" | "jsx" => Some(Language::JavaScript),
            "kt" | "kts" => Some(Language::Kotlin),
            "php" => Some(Language::Php),
            "py" | "pyi" | "pyw" => Some(Language::Python),
            "rs" => Some(Language::Rust),
            "scala" | "sc" | "sbt" => Some(Language::Scala),
            "sol" => Some(Language::Solidity),
            "swift" => Some(Language::Swift),
            "tsx" => Some(Language::Tsx),
            "ts" | "mts" | "cts" => Some(Language::TypeScript),
            _ => None,
        }
    }

    pub(crate) fn grammar(self) -> Grammar {
        let syntax = match self {
            Language::HashComments => return Grammar::Scan(&HASH),
            Language::SlashComments => return Grammar::Scan(&SLASH),
            Language::SlashAndMarkupComments => return Grammar::Scan(&SLASH_AND_MARKUP),
            Language::Ini => return Grammar::Scan(&INI),
            Language::Sql => return Grammar::Scan(&SQL),
            Language::Markdown => return Grammar::Scan(&MARKDOWN),
            Language::Lisp => return Grammar::Scan(&LISP),
            Language::Vim => return Grammar::Scan(&VIM),
            Language::R => return Grammar::Scan(&R),
            Language::Clojure => return Grammar::Scan(&CLOJURE),
            Language::Bash => no_doc_syntax(SupportLang::Bash),
            Language::Css => no_doc_syntax(SupportLang::Css),
            Language::Elixir => Syntax {
                is_doc_string: is_elixir_doc_attribute,
                ..no_doc_syntax(SupportLang::Elixir)
            },
            Language::Haskell => Syntax {
                comment_kinds: &["comment", "haddock"],
                body_kinds: &["bind", "function"],
                is_doc: |comment| {
                    ["-- |", "-- ^", "-- $", "-- *", "{-|"]
                        .iter()
                        .any(|marker| comment.starts_with(marker))
                },
                is_inner_doc: |comment| {
                    ["-- ^", "-- $", "-- *"]
                        .iter()
                        .any(|marker| comment.starts_with(marker))
                },
                ..no_doc_syntax(SupportLang::Haskell)
            },
            Language::Hcl => Syntax {
                is_doc_string: is_hcl_description,
                ..no_doc_syntax(SupportLang::Hcl)
            },
            Language::Html => no_doc_syntax(SupportLang::Html),
            Language::Json => no_doc_syntax(SupportLang::Json),
            Language::Lua => Syntax {
                body_kinds: &["function_declaration", "function_definition"],
                is_doc: |comment| comment.starts_with("---") && !comment.starts_with("----"),
                line_doc_markers: &["---"],
                doc_continuation: Some("--"),
                ..no_doc_syntax(SupportLang::Lua)
            },
            Language::Nix => no_doc_syntax(SupportLang::Nix),
            Language::Ruby => Syntax {
                body_kinds: &["method", "singleton_method", "block", "do_block", "lambda"],
                is_doc: |comment| comment.starts_with('#'),
                line_doc_markers: &["#"],
                ..no_doc_syntax(SupportLang::Ruby)
            },
            Language::Yaml => no_doc_syntax(SupportLang::Yaml),
            Language::CloudFormationYaml => Syntax {
                is_doc_string: |node| is_mapping_value_for(node, "Description"),
                ..no_doc_syntax(SupportLang::Yaml)
            },
            Language::CloudFormationJson => Syntax {
                is_doc_string: |node| is_mapping_value_for(node, "\"Description\""),
                ..no_doc_syntax(SupportLang::Json)
            },
            Language::GitHubAction => Syntax {
                is_doc_string: |node| is_mapping_value_for(node, "description"),
                ..no_doc_syntax(SupportLang::Yaml)
            },
            Language::HelmValues => Syntax {
                is_doc: |comment| comment.starts_with("# --"),
                line_doc_markers: &["# --"],
                doc_continuation: Some("#"),
                ..no_doc_syntax(SupportLang::Yaml)
            },
            Language::C => triple_slash(SupportLang::C, &["comment"], &["compound_statement"]),
            Language::Cpp => triple_slash(SupportLang::Cpp, &["comment"], &["compound_statement"]),
            Language::CSharp => triple_slash(SupportLang::CSharp, &["comment"], &["block"]),
            Language::Dart => triple_slash(
                SupportLang::Dart,
                &["comment", "documentation_comment"],
                &["block", "function_body"],
            ),
            Language::Solidity => triple_slash(
                SupportLang::Solidity,
                &["comment"],
                &["function_body", "block_statement"],
            ),
            Language::Swift => triple_slash(
                SupportLang::Swift,
                &["comment", "multiline_comment"],
                &["function_body", "lambda_literal"],
            ),
            Language::Go => Syntax {
                parser: SupportLang::Go,
                comment_kinds: &["comment"],
                body_kinds: &["block"],
                is_doc: |comment| comment.starts_with("//"),
                is_inner_doc: |_| false,
                line_doc_markers: &["//"],
                string_statement_kinds: &[],
                string_docstrings: false,
                doc_continuation: None,
                is_doc_string: |_| false,
            },
            Language::Java => javadoc(
                SupportLang::Java,
                &["line_comment", "block_comment"],
                &["block", "constructor_body"],
            ),
            Language::JavaScript => ecmascript(SupportLang::JavaScript),
            Language::Kotlin => javadoc(
                SupportLang::Kotlin,
                &["line_comment", "multiline_comment"],
                &["function_body", "lambda_literal"],
            ),
            Language::Php => javadoc(SupportLang::Php, &["comment"], &["compound_statement"]),
            Language::Scala => javadoc(
                SupportLang::Scala,
                &["comment", "block_comment"],
                &["block"],
            ),
            Language::Tsx => ecmascript(SupportLang::Tsx),
            Language::TypeScript => ecmascript(SupportLang::TypeScript),
            Language::Python => Syntax {
                parser: SupportLang::Python,
                comment_kinds: &["comment"],
                body_kinds: &[],
                is_doc: |_| false,
                is_inner_doc: |_| false,
                line_doc_markers: &[],
                string_statement_kinds: &["string", "concatenated_string"],
                string_docstrings: true,
                doc_continuation: None,
                is_doc_string: |_| false,
            },
            Language::Rust => Syntax {
                parser: SupportLang::Rust,
                comment_kinds: &["line_comment", "block_comment"],
                body_kinds: &["block"],
                is_doc: is_rust_doc,
                is_inner_doc: is_rust_inner_doc,
                line_doc_markers: &["///", "//!"],
                string_statement_kinds: &[],
                string_docstrings: false,
                doc_continuation: None,
                is_doc_string: |_| false,
            },
        };
        Grammar::Ast(syntax)
    }
}

fn is_helm_values_file(name: &str) -> bool {
    let Some(stem) = name
        .strip_suffix(".yaml")
        .or_else(|| name.strip_suffix(".yml"))
    else {
        return false;
    };
    stem.strip_prefix("values")
        .is_some_and(|variant| variant.is_empty() || variant.starts_with(['-', '.', '_']))
}

fn is_mapping_value_for(node: &SyntaxNode, key: &str) -> bool {
    node.parent().is_some_and(|pair| {
        matches!(
            pair.kind().as_ref(),
            "block_mapping_pair" | "flow_pair" | "pair"
        ) && pair.field("key").is_some_and(|name| name.text() == key)
            && pair
                .field("value")
                .is_some_and(|value| value.range() == node.range())
    })
}

fn is_hcl_description(node: &SyntaxNode) -> bool {
    node.kind() == "expression"
        && node.parent().is_some_and(|attribute| {
            attribute.kind() == "attribute"
                && attribute
                    .child(0)
                    .is_some_and(|name| name.text() == "description")
        })
}

fn is_elixir_doc_attribute(node: &SyntaxNode) -> bool {
    let attribute_call = node
        .parent()
        .filter(|arguments| arguments.kind() == "arguments")
        .and_then(|arguments| arguments.parent())
        .filter(|call| call.kind() == "call");
    let Some(call) = attribute_call else {
        return false;
    };
    let names_doc = call
        .child(0)
        .is_some_and(|name| matches!(name.text().as_ref(), "doc" | "moduledoc" | "typedoc"));
    let is_attribute = call.parent().is_some_and(|operator| {
        operator.kind() == "unary_operator" && operator.text().starts_with('@')
    });
    matches!(node.kind().as_ref(), "string" | "sigil") && names_doc && is_attribute
}

fn no_doc_syntax(parser: SupportLang) -> Syntax {
    Syntax {
        parser,
        comment_kinds: &["comment"],
        body_kinds: &[],
        is_doc: |_| false,
        is_inner_doc: |_| false,
        line_doc_markers: &[],
        string_statement_kinds: &[],
        string_docstrings: false,
        doc_continuation: None,
        is_doc_string: |_| false,
    }
}

fn ecmascript(parser: SupportLang) -> Syntax {
    Syntax {
        string_statement_kinds: &["string", "template_string"],
        ..javadoc(parser, &["comment"], &["statement_block"])
    }
}

fn javadoc(
    parser: SupportLang,
    comment_kinds: &'static [&'static str],
    body_kinds: &'static [&'static str],
) -> Syntax {
    Syntax {
        parser,
        comment_kinds,
        body_kinds,
        is_doc: is_javadoc,
        is_inner_doc: |_| false,
        line_doc_markers: &[],
        string_statement_kinds: &[],
        string_docstrings: false,
        doc_continuation: None,
        is_doc_string: |_| false,
    }
}

fn triple_slash(
    parser: SupportLang,
    comment_kinds: &'static [&'static str],
    body_kinds: &'static [&'static str],
) -> Syntax {
    Syntax {
        parser,
        comment_kinds,
        body_kinds,
        is_doc: |comment| is_triple_slash(comment) || is_javadoc(comment),
        is_inner_doc: |_| false,
        line_doc_markers: &["///"],
        string_statement_kinds: &[],
        string_docstrings: false,
        doc_continuation: None,
        is_doc_string: |_| false,
    }
}

fn is_triple_slash(comment: &str) -> bool {
    comment.starts_with("///") && !comment.starts_with("////")
}

fn is_javadoc(comment: &str) -> bool {
    comment.starts_with("/**") && !comment.starts_with("/***") && !comment.starts_with("/**/")
}

fn is_rust_inner_doc(comment: &str) -> bool {
    comment.starts_with("//!") || comment.starts_with("/*!")
}

fn is_rust_doc(comment: &str) -> bool {
    is_triple_slash(comment) || is_javadoc(comment) || is_rust_inner_doc(comment)
}
