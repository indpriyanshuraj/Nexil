# Bytecode format

Provisional. Nothing is implemented; this page exists so the format is designed
before it is emitted.

## Requirements

- **Versioned.** A header carries a format version and the compiler version that
  produced it.
- **Validated.** Every load checks the version, the checksum and the structure
  before execution. Invalid input is an error.
- **Portable.** No host pointer sizes, no host endianness assumptions in the
  encoding.
- **Stable enough to cache.** Build caching depends on it, so a change that
  invalidates existing files must bump the version.

## Sketch

```text
magic       "KRYTHBC\0"
version     u16
flags       u16        little endian, no JIT-only sections
checksum    u64        over the body
body        constants, types, function table, code
```

## Not promised

`.kbc` is not a stable interchange format. It is an implementation detail of the
toolchain until a decision record says otherwise. Do not ship it as a build
artifact for other tools to consume.

## Cache keys

A cached artifact is valid only for the same compiler version, target, feature
set, backend options and source hashes. Any change in those invalidates it.
