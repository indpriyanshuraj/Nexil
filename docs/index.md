---
layout: home

hero:
  name: Nexil
  text: The Kryth toolchain
  tagline: One frontend, a VM that never needs LLVM, optional native backends, and a Termux binary in every release.
  actions:
    - theme: brand
      text: Install
      link: /guide/install
    - theme: alt
      text: Architecture
      link: /architecture/overview

features:
  - title: Core builds on a phone
    details: No C dependencies, no LLVM. The bytecode VM is a supported engine, not a fallback.
  - title: One frontend, several engines
    details: The parser and type checker are shared. VM, AOT, JIT and hybrid differ only after the typed IR.
  - title: Termux in every release
    details: aarch64 Android binaries are published with each tag. You never build a compiler on your phone.
  - title: Honest about state
    details: "Pre-alpha. The front end works: lexer, parser, type checker and diagnostics. The VM, the backends and the package manager are designed and scheduled, not implemented."
---

## Status

| Component        | State       |
| ---------------- | ----------- |
| `nexil-diag`     | working     |
| `nexil-ast`      | working     |
| Lexer            | working     |
| Parser           | partial     |
| Type checker     | partial     |
| Bytecode VM      | not started |
| LLVM backend     | not started |
| Package manager  | not started |
| Language server  | not started |

`nexil version` and `nexil lex <file>` work today.
