# Style and review expectations

## General

- Prose is plain English, present tense, second person where it addresses the
  reader. No marketing adjectives.
- Every claim about behaviour points at a decision record or a specification
  section. If no such document exists, write one first.
- Line width in Markdown is not enforced. Wrap at a natural clause boundary.
- One sentence per line is not required, but do not leave a 600-character line
  inside a table or a list item.

## Rust (Nexil)

- `cargo fmt` is authoritative; do not argue about layout in review.
- `cargo clippy --all-targets -- -D warnings` must pass.
- No `unsafe` without a `// SAFETY:` comment stating the invariant that makes it
  sound.
- Public items have doc comments. Errors are typed; `anyhow` is for the CLI
  boundary only.
- Prefer explicit matches over boolean flag parameters.

## Kryth source in documentation

Every Kryth snippet in the documentation is an example, not a grammar
definition, unless it appears in `docs/spec/`. Mark examples with a comment:

```kryth
// Example: illustrative, not normative.
```

## Review

Reviewers check, in this order:

1. Does it do what the description says, and nothing else?
2. Is the behaviour specified or decided somewhere?
3. Are tests and documentation included?
4. Are trailers, changelog and branch rules respected?

Formatting and naming are not review topics. If the formatter or linter can
decide it, it is not a comment.
