# Installing Nexil

Nexil is pre-alpha and has no published release yet. Until `v0.1.0` is tagged,
build from source.

## From source

```bash
git clone https://github.com/indpriyanshuraj/Nexil
cd Nexil
cargo build --release
./target/release/nexil version
```

Rust 1.80 or newer. No LLVM and no C toolchain are required for the Core
profile; that is a hard constraint of the project, not a coincidence.

## Termux

Termux installs the published `aarch64-linux-android` binary; nothing is
compiled on the device.

```bash
curl -LO https://github.com/indpriyanshuraj/Nexil/releases/latest/download/nexil-aarch64-linux-android.tar.gz
tar xzf nexil-aarch64-linux-android.tar.gz
install -Dm755 nexil "$PREFIX/bin/nexil"
nexil version
```

See [Termux](../platform/termux.md) for what works and what does not.

## Profiles

Nexil ships in capability profiles, not editions. The language is identical in
all of them.

| Profile | Contents                                                  |
| ------- | --------------------------------------------------------- |
| Core    | CLI, frontend, type checker, bytecode compiler, VM, formatter |
| LLVM    | Core plus native ahead-of-time compilation                 |
| Full    | LLVM plus optional JIT, profiling and inspection           |

In source builds these are cargo features:

```bash
cargo build                        # Core
cargo build --features llvm        # LLVM profile, once the backend exists
```

## Verifying the download

Release artifacts are attached to the GitHub release. Compare the SHA-256
against the value in the release notes before installing:

```bash
sha256sum nexil-aarch64-linux-android.tar.gz
```
