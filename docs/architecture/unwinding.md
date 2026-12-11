# Errors across backends

The hardest cross-backend requirement in the language, and the reason this page
exists before any backend does.

Kryth has three failure channels: `Result`, exceptions, and panics. All three
must behave identically in the VM, AOT, JIT and hybrid modes.

## What must match

| Behaviour                        | Must match |
| -------------------------------- | ---------- |
| `Result` propagation via `?`     | yes        |
| Exception payload and catch site | yes        |
| Drop order during unwinding      | yes        |
| Panic message and exit code      | yes        |
| Stack trace shape                | yes        |

A conformance case asserts on drop order during an unwind, because that is the
first thing to break when two backends implement unwinding differently.

## How each backend does it

- **VM:** an explicit handler stack; unwinding is a loop that pops frames and
  runs drops.
- **AOT:** platform unwinding tables (Itanium ABI personality routine on Linux
  and macOS, SEH on Windows), with landing pads that run drops.
- **JIT:** registered frame information so the same unwinder can walk JIT frames.
- **Hybrid:** one unwinder, walking frames from both engines, which is why the
  calling convention has to be settled early.

## Rules

- A destructor that throws during an unwind aborts the process. This is a hard
  rule, not a preference: continuing is undefined in every language that tried.
- An exception never crosses an FFI boundary. The compiler rejects it.
- A panic is not catchable by `try`/`catch`.
