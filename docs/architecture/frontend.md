# Frontend

## Lexer

Implemented in `crates/nexil-lexer`. It produces tokens with byte spans and one
typed error, and it does **not** classify keywords: every word is an identifier
and the parser decides, because the keyword set is a grammar concern.

Outstanding work:

- `INDENT`/`DEDENT` emission for indentation blocks. The rule: inside `(`,
  `[` and `{` the off-side rule is suspended; a tab advances to the next
  multiple of four columns; mixed tabs and spaces on one line is an error.
- Raw strings, character literals, nested block comments, Unicode escapes.
- Float exponents.
- Interning, once profiling says it matters.

## Parser

Planned. Requirements:

- Recursive descent with a Pratt expression parser using the precedence table in
  the Kryth grammar page.
- Error recovery at statement boundaries, so one mistake produces one
  diagnostic rather than a cascade.
- Every node carries a span; no node is constructed without one.
- The parser never guesses. If the grammar does not allow it, it is an error.

## Type checker

Planned. Name resolution, inference with the documented defaults, trait bounds,
`match` exhaustiveness, and a typed IR that every backend consumes.

Lifetime inference lives here and is non-lexical. There is no lifetime syntax to
parse (Kryth decision 0005).
