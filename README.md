# Nexil

Nexil is the toolchain for [Kryth](https://github.com/indpriyanshuraj/Kryth):
compiler frontend, type checker, bytecode VM, optional LLVM backends, package
manager, formatter, linter, language server and release engineering.

Kryth is the language. Nexil is everything that makes it usable.

> **Status: pre-alpha.** The lexer, the parser and a first type checker work;
> `nexil check` reports syntax and type errors. There is no code generator and no
> runtime yet. The architecture, CI and release
> pipeline are in place so that language work can start without building
> infrastructure first.

## What is here now

```text
crates/
├── nexil-diag/     spans, positions and the diagnostic renderer
├── nexil-ast/      the syntax tree, with a span on every node
├── nexil-lexer/    tokeniser, including indentation blocks
├── nexil-parser/   parser from tokens to the syntax tree
├── nexil-types/    name resolution and type checking
└── nexil-cli/      the `nexil` binary: `version`, `lex`, `check`
```

```bash
cargo run -p nexil-cli -- check examples/hello.kryth
cargo run -p nexil-cli -- lex examples/hello.kryth
cargo run -p nexil-cli -- version
```

## Design constraints

- **The VM never needs LLVM.** `nexil` builds and runs on a phone with no C
  toolchain. LLVM is a cargo feature, not a prerequisite.
- **Termux is first class.** Every release publishes an
  `aarch64-linux-android` binary, so nobody compiles a compiler on a phone.
- **One frontend.** The parser and type checker are shared by the VM, AOT and
  JIT backends. There is no second implementation of the language anywhere.
- **Specification first.** Behaviour comes from the Kryth specification and its
  decision records. Nexil does not invent language rules.

## Building

```bash
cargo build                    # Core profile: no LLVM
cargo build --features llvm    # adds the native backend (planned)
cargo test --workspace
cargo fmt --all
cargo clippy --all-targets -- -D warnings
```

Core has no C dependencies. If a change makes `cargo build` require LLVM, it is
wrong.

## Documentation

```bash
cd docs
npm install
npm run docs:dev
```

## Repository map

| Path                   | Contents                                          |
| ---------------------- | ------------------------------------------------- |
| `crates/nexil-lexer/`  | Tokeniser                                          |
| `crates/nexil-cli/`    | `nexil` binary                                     |
| `docs/architecture/`   | Pipeline, backends, ABI notes                      |
| `docs/guide/`          | Install, CLI, manifest                             |
| `docs/platform/`       | Termux and Android packaging                       |
| `docs/contributing/`   | Workflow, commits, signing, style                  |
| `.github/workflows/`   | CI and release pipeline                            |

Start with [`AGENT.md`](AGENT.md).

## Licence

Apache License 2.0. See [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).
