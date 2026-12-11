# Project manifest

Provisional. The schema is not frozen until the package manager lands.

```toml
[package]
name = "my_app"
version = "0.1.0"
edition = "2026"
kind = "binary"            # binary | library
description = "An example"
license = "Apache-2.0"

[execution]
default = "vm"             # vm | aot | jit | hybrid
fallback = true            # allow fallback when the preferred mode is unavailable

[dependencies]
some_package = "1.2"

[profile.release]
opt-level = 3
lto = true
```

## Fields

| Field                 | Meaning                                              |
| --------------------- | ---------------------------------------------------- |
| `package.name`        | Root of every module path in this package             |
| `package.kind`        | `binary` uses `src/main.kryth`; `library` uses `src/lib.kryth` |
| `package.edition`     | Language edition, so old code keeps old rules         |
| `execution.default`   | Default execution mode for `run` and `build`          |
| `execution.fallback`  | Whether an unavailable mode may fall back, and to what |
| `dependencies`        | Version constraints, resolved into `kryth.lock`       |

## Lockfile

`kryth.lock` records the exact resolved versions and an integrity hash for each
package. It is generated, committed, and never edited by hand.

## Precedence

Command-line flags beat the manifest, which beats user configuration, which
beats toolchain defaults. A hard constraint in source or manifest cannot be
overridden by a lower layer.
