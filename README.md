# Self Documenting Code Enforcer

We can yell at Claude all day to stop writing useless comments (which it often uses as a shortcut instead of doing the work needed). OR, we can make it mechanically painful for it to do the bad things.

Enter SDC Enforcer.

## Ethos

Even before Claude came along, code comments were a ruinous force, setting code aesthetic ablaze and slowing down code review. Now with Claude, and the insidious [CITATIONS] ways it uses comments, it's more important than ever to police these.

## Modes

### Outright Ban

No more code comments allowed, unless a specific tool needs them.

### Human-aware Ban

This is still TODO, because I'm not actually sure it's _worth_ doing yet; the gist is "allow some comments if it looks like a human wrote it, or it adds useful context."

## Docstrings

Docstrings are still useful, but without care or scrutiny agents will just use them as a replacement for their bad behavior with code comments, so we enforce rules here too.

### Supported Docstring Formats

- Java: Javadoc
- Python: docstrings (PEP 257)
- Go: Go doc comments
- TypeScript: TSDoc
- JavaScript: JSDoc
- Rust: Rustdoc
- Swift: Swift documentation comments (DocC)
- Kotlin: KDoc
- C#: XML documentation comments
- C / C++: Doxygen
- PHP: PHPDoc
- Ruby: YARD / RDoc
- Scala: Scaladoc
- Elixir: `@moduledoc` / `@doc`
- Haskell: Haddock
- Lua: LDoc
- Dart: Dart doc comments
- R: roxygen2
- Clojure: docstrings

### Infrastructure Documentation

- Terraform / Terragrunt: `description`
- CloudFormation: `Description`
- Helm: `# --` comments in `values.yaml` (helm-docs)
- GitHub Actions: `description`

## Usage

TODO
