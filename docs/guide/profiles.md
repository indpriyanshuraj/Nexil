# Profiles and features

Nexil is distributed in capability profiles. They are the same toolchain with
different compiled-in backends, not separate products.

## Core

```bash
cargo build
```

Lexer, parser, type checker, IR, bytecode compiler, VM, formatter, diagnostics.

- Pure Rust. No C dependencies, no LLVM.
- Builds on Termux in a couple of minutes.
- This is the profile the Termux artifact ships.

## LLVM

```bash
cargo build --features llvm
```

Adds ahead-of-time compilation and LLVM optimisation passes.

- Requires LLVM development libraries and a linker.
- Produces native executables and libraries.
- Isolated behind one feature so a broken LLVM install cannot block language
  work.

## Full

Adds optional JIT (ORC), profiling and advanced inspection on top of LLVM.

## Why features and not editions

A separate "Termux edition" would fork the language by accident. A feature flag
cannot: the source tree is identical, the language is identical, and a missing
capability produces a diagnostic rather than a different dialect.
See Kryth decision 0006.
