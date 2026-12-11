# Changelog

All notable changes to this project are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
While the project is pre-1.0, the minor version may break compatibility.

## [Unreleased]

### Added

- `AGENT.md` documents how a pull request is merged: green CI, every review
  comment answered or declined with a reason, threads resolved, and CI re-run on
  the final commit.

### Changed

- The landing-page summary no longer describes the parser as unimplemented.
- `AGENT.md` presents the commit trailer block as an example of this
  repository's identity rather than a rule, so a fork substitutes its own.
- CI runs the test suite on Linux only for now; macOS and Windows return once
  the frontend is stable. Release artifacts for those targets are best-effort
  until then.

- `nexil-diag`: byte spans, line and column mapping, and a diagnostic renderer
  that prints the offending source line with a caret under the range. Severity
  is always a word, never only a colour.
- `nexil-ast`: the syntax tree for items, statements, expressions, types and
  patterns, with a span on every node and an S-expression dump for tests and
  for the future `nexil inspect --ast`.
- `nexil-types`: name resolution and type checking for expressions, statements,
  calls (including named arguments and methods), struct literals, `if` and
  `match` branches, and function bodies against their return types. Imported
  names are `Unknown`, which is compatible with everything, until the standard
  library is described to the checker.
- `nexil check` now runs the type checker after the parser.
- Parser: `struct`, `enum` and `impl` items; `match` with guards and variant
  patterns; `for`, `while` and `loop` with `break` and `continue`; the `?`
  operator; struct literals; tuple, literal and range patterns.
- `nexil-ast`: nodes for loops, `break`, `continue`, `?` and struct literals.
- `nexil-parser`: recursive descent with precedence climbing for expressions,
  statements and the `fn`/`import`/`const` items; statement-level error recovery;
  unimplemented constructs named in the diagnostic instead of guessed at.
- `nexil check <file>`: lexes and parses a file and renders every diagnostic with
  the offending source line and a caret.
- The lexer now emits `NEWLINE` inside brace blocks as well, so brace and
  indentation blocks both separate statements by newline.
- Lexer: `INDENT`/`DEDENT` emission so indentation blocks normalise to the same
  stream as brace blocks, `NEWLINE` outside brackets, raw strings, character
  literals, nested block comments and float exponents.
- Documentation site deploys to GitHub Pages on every push to `main`, and the
  status table on the landing page reflects what actually works.
- CI now refuses a pull request into `main` that does not touch `CHANGELOG.md`.

## [0.1.0] - 2026-12-11

### Added

- Cargo workspace with `nexil-lexer` and `nexil-cli`.
- Lexer for Kryth identifiers, integer and float literals, string literals with
  basic escapes, punctuation and two-character operators, with byte spans and
  a typed error.
- `nexil version` and `nexil lex <file>`.
- CI: `cargo fmt`, `cargo clippy -D warnings`, tests on Linux, macOS and
  Windows, documentation build, Conventional Commit pull request titles.
- Release pipeline for seven targets, including `aarch64-linux-android` for
  Android and Termux.
- Documentation site: architecture, CLI, manifest, platform and contribution
  pages.

[Unreleased]: https://github.com/indpriyanshuraj/Nexil/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/indpriyanshuraj/Nexil/releases/tag/v0.1.0
