# Pipeline

One frontend, several engines.

```text
Kryth source
    |
    v
nexil-lexer      tokens with byte spans
    |
    v
nexil-parser     AST, error recovery
    |
    v
nexil-types      name resolution, inference, typed IR
    |
    +--> bytecode compiler --> nexil-vm
    |
    `--> LLVM IR --> AOT executable
                  --> ORC JIT (optional)
```

## Invariants

1. **One frontend.** No backend has its own parser or type rules. A feature that
   cannot be expressed in the typed IR means the IR is wrong, not that the
   backend should special-case it.
2. **The VM is the reference.** A conformance case that passes on the VM and
   fails on AOT is an AOT bug.
3. **Core never needs LLVM.** The VM path is complete on its own.
4. **Spans survive.** Every IR node can be traced back to a byte range, so every
   diagnostic can point at source, in every backend.

## Crates

| Crate            | Responsibility                          | State       |
| ---------------- | --------------------------------------- | ----------- |
| `nexil-diag`     | Spans, line/column mapping, diagnostics | working     |
| `nexil-ast`      | Syntax tree, with spans on every node   | working     |
| `nexil-lexer`    | Tokens, including `INDENT`/`DEDENT`     | working     |
| `nexil-parser`   | Parser from tokens to `nexil-ast`       | planned     |
| `nexil-types`    | Resolution, inference, typed IR         | planned     |
| `nexil-vm`       | Bytecode compiler and interpreter       | planned     |
| `nexil-cli`      | The `nexil` binary                      | skeleton    |

Crates are added when there is something to put in them. An empty crate is a
promise the build has to keep.
