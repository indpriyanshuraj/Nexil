# Termux

Termux is a first-class target for Nexil. The commitment is concrete: **every
release publishes an `aarch64-linux-android` binary**, so nobody builds a
compiler on a phone.

## Why the Core profile exists

LLVM is large, slow to build, and awkward on Android. If the toolchain needed
LLVM to run a program, Termux support would mean "build LLVM first", which is
not support.

Core is pure Rust with no C dependencies:

```bash
cargo build          # works on a phone
```

## Installing

```bash
curl -LO https://github.com/indpriyanshuraj/Nexil/releases/latest/download/nexil-aarch64-linux-android.tar.gz
tar xzf nexil-aarch64-linux-android.tar.gz
install -Dm755 nexil "$PREFIX/bin/nexil"
nexil version
```

## What works today

`nexil version` and `nexil lex`. That is all there is.

## What will work

- `run`, `check`, `fmt`, `lint`, `test` on the bytecode VM.
- Offline dependency cache, so a build does not need the network.
- `nexil doctor` reporting the Termux environment, `$PREFIX`, the linker it
  found, and whether JIT is available.

## What will not

- **JIT.** Android's executable memory policy usually blocks it. The runtime
  detects this, reports the reason, and does not suggest weakening device
  security.
- **AOT without an NDK.** Native compilation needs a linker and a sysroot.
  `pkg install binutils` helps; a full NDK is a large install on a phone. The VM
  needs neither.

## Building from source on Termux

```bash
pkg install rust git
git clone https://github.com/indpriyanshuraj/Nexil
cd Nexil
cargo build --release
```

If this fails, it is a bug: Core has no C dependencies by design.

## Terminal behaviour

Diagnostics fit an 80-column terminal, severity is marked with a word as well as
a colour, and colour is disabled when output is piped or `NO_COLOR` is set.
