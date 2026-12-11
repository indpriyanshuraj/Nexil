# Roadmap

Nexil implements what Kryth specifies. The Kryth roadmap is the source of truth
for language scope; this page is the toolchain's own order of work.

Legend: `[x]` done, `[~]` in progress, `[ ]` planned, `[-]` deferred.

## M0 — Foundation

- [x] Workspace layout, licences, community files, security policy
- [x] CI: fmt, clippy, tests on three operating systems, docs build, PR titles
- [x] Release pipeline producing seven targets including `aarch64-linux-android`
- [x] Documentation site with architecture notes
- [x] `nexil` binary with `version` and `lex`

## M1 — Frontend

- [~] Lexer: identifiers, integers, floats, strings, punctuation, spans
- [ ] Comments, raw strings, escapes, char literals
- [ ] `INDENT`/`DEDENT` emission for indentation blocks (Kryth decision 0001)
- [ ] Parser producing an AST with spans
- [ ] Error recovery: one diagnostic per mistake, not a cascade
- [ ] `nexil check` reports syntax errors only

## M2 — Types

- [ ] Name resolution and module paths
- [ ] Type inference with the documented defaults
- [ ] Structs, enums, `impl`, traits, generics with bounds
- [ ] `match` exhaustiveness
- [ ] `Result`/`Option` and `?`
- [ ] Typed IR, backend independent

## M3 — VM

- [ ] Bytecode format with a version field and a validator
- [ ] Interpreter for the M1/M2 subset
- [ ] Panic and exception propagation with correct drop order
- [ ] `nexil run` end to end

## M4 — Ownership

- [ ] Move checking, use-after-move
- [ ] Non-lexical borrow checking
- [ ] Drop elaboration and deterministic drop order
- [ ] `Box`, `Shared`, `Arc`, `Weak`

## M5 — Tooling

- [ ] `nexil fmt` with both block styles
- [ ] `nexil lint`
- [ ] `nexil test`
- [ ] `nexil doctor`
- [ ] Language server: diagnostics, hover, completion, definition, references
- [ ] Tree-sitter grammar

## M6 — Packages

- [ ] `kryth.toml` and `kryth.lock` handling
- [ ] Deterministic resolution, integrity hashes
- [ ] `nexil add`, `remove`, `update`, `audit`
- [ ] Offline cache, required for Termux

## M7 — Native

- [ ] `llvm` cargo feature, isolated from Core
- [ ] AOT for desktop targets
- [ ] AOT for `aarch64-linux-android`
- [ ] Cross-backend conformance: VM and AOT agree

## M8 — JIT and hybrid

- [ ] ORC JIT behind a feature and a capability check
- [ ] Runtime dispatch between VM and native code
- [ ] Execution annotations honoured with documented precedence
- [ ] Explicit error when a hard constraint cannot be met

## Deferred

- [-] Self-hosting
- [-] Debug Adapter Protocol
- [-] Registry hosting

## Release policy

- Every tag publishes all seven targets, including the Termux binary.
- A release that cannot produce the Termux artifact is not released; the
  pipeline failure is the release blocker.
- Pre-1.0, minor versions may break compatibility. `CHANGELOG.md` says how.
