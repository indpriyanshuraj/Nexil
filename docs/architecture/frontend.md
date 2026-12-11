# Frontend

## Lexer

Implemented in `crates/nexil-lexer`. It produces tokens with byte spans and one
typed error, and it does **not** classify keywords: every word is an identifier
and the parser decides, because the keyword set is a grammar concern.

Done:

- `INDENT`/`DEDENT` emission for indentation blocks, with the off-side rule
  suspended inside `(`, `[` and `{`. A tab advances to the next multiple of
  four columns, mixed tabs and spaces on one line is an error, and a dedent that
  matches no open block is an error rather than a guess.
- `NEWLINE` tokens outside brackets only, never two in a row.
- Raw strings (`r"..."`), character literals, nested block comments, float
  exponents.

Outstanding work:

- Unicode escapes (`\u{1F600}`) and `r#"..."#` raw strings.
- Interning, once profiling says it matters.
- Columns count bytes today; a terminal column is a later concern than a
  correct location.

## Parser

Implemented in `crates/nexil-parser`, as recursive descent with precedence
climbing over the table in the Kryth grammar page.

Parsed today:

- items: `fn`, `import`, `const`, with `pub` and `pub(pkg)`;
- statements: `let`, `var`, assignment, expression statements;
- expressions: literals, paths, calls with named arguments, field access,
  indexing, unary and binary operators with the documented precedence, ranges,
  `if`/`else`, blocks;
- types: paths with generic arguments, references, tuples, `()`.

Not parsed yet, and named as such in the diagnostic rather than guessed at:
`struct`, `enum`, `impl`, `trait`, `match`, `try`, `async`, `loop`, `mod`,
closures, attributes and the `?` operator.

Rules the parser follows:

- every node carries a span; no node is constructed without one;
- recovery is at statement boundaries inside a block, so one mistake produces
  one diagnostic instead of a cascade;
- a trailing expression stays in tail position even when a newline separates it
  from the closing brace, which is what makes implicit returns work;
- the parser never invents a production. If the grammar does not allow it, it is
  an error.

## Type checker

Planned. Name resolution, inference with the documented defaults, trait bounds,
`match` exhaustiveness, and a typed IR that every backend consumes.

Lifetime inference lives here and is non-lexical. There is no lifetime syntax to
parse (Kryth decision 0005).
