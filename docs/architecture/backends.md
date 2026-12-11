# Backends

## Bytecode VM

The baseline engine.

- Consumes bytecode produced by the shared frontend.
- Validates the bytecode before executing it: an invalid `.kbc` file is an error,
  never undefined behaviour.
- Defines observable behaviour for every conformance case.
- Implemented in safe Rust; any `unsafe` needs a `// SAFETY:` comment.

## AOT

- LLVM backend behind the `llvm` cargo feature.
- Target selection is explicit. A host default is a convenience, never a guess
  about the user's intent.
- Produces executables and libraries for desktop targets and
  `aarch64-linux-android`.
- A glibc Linux binary is not a Termux binary: different libc, different linker,
  different packaging.

## JIT

- LLVM ORC, optional, behind a feature and a runtime capability check.
- On Android, executable memory is frequently unavailable. The runtime reports
  the specific reason and continues on the VM.
- Never required for a program to run.

## Hybrid

- VM and native code in one process.
- Needs a stable internal calling convention, stable function identity, dispatch
  trampolines, and defined exception and drop behaviour across the boundary.
- Late milestone, but the IR is designed for it now.

## What must not happen

- A backend silently substituting another execution mode.
- A backend with its own type rules.
- A missing capability surfacing as a linker error instead of a diagnostic.
