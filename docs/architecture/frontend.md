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

- items: `fn`, `struct`, `enum`, `impl`, `import`, `const`, with `pub` and
  `pub(pkg)`;
- statements: `let`, `var`, assignment, expression statements;
- expressions: literals, paths, calls with named arguments, field access,
  indexing, the `?` operator, unary and binary operators with the documented
  precedence, open and closed ranges, `if`/`else`, `match` with guards,
  `for`/`while`/`loop`, `break`, `continue`, struct literals and blocks;
- patterns: wildcard, binding, literal, range, variant with payload, tuple;
- types: paths with generic arguments, references, tuples, `()`.

Not parsed yet, and named as such in the diagnostic rather than guessed at:
`trait`, `try`/`catch`, `async`, `mod`, closures and attributes.

One provisional rule: a single lower-case name in a pattern binds, while
`UpperCamelCase` names a variant or constant. Proper resolution decides that
later; the case convention is what the parser can do without a type checker.

Rules the parser follows:

- every node carries a span; no node is constructed without one;
- recovery is at statement boundaries inside a block, so one mistake produces
  one diagnostic instead of a cascade;
- a trailing expression stays in tail position even when a newline separates it
  from the closing brace, which is what makes implicit returns work;
- the parser never invents a production. If the grammar does not allow it, it is
  an error.

## Type checker

Implemented in `crates/nexil-types`, as a single pass over the tree.

Checks today:

- name resolution: locals, constants, functions, struct fields, enum variants,
  methods and associated functions;
- expression types, with the documented literal defaults (`Int`, `Float64`);
- argument count and types, including named arguments matched by name;
- arithmetic, comparison and logic operands;
- `if` conditions and branch agreement, `match` arm agreement, `while` conditions;
- struct literal completeness, duplicate fields and field types;
- a function body against its declared return type;
- `self` bound to the `impl` target.

Not checked yet, and named rather than guessed:

- generics, traits and `impl` coherence;
- `match` exhaustiveness — arm types are checked, coverage is not;
- ownership, borrows and moves, which is the next pass;
- `?`, which needs `Result` and `Option` from the standard library.

### The `Unknown` type

The standard library is not described to the checker, so a name introduced by an
`import` has no signature and is given `Unknown`. `Unknown` is compatible with
every type and silences the checks it touches, which keeps `println("hello")`
from being an error while `std.io` is still being designed. It is a deliberate,
documented hole: when the library exists, imports resolve to real signatures and
the hole closes.
