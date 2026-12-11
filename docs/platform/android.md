# Android

Android is a build target. Termux is the development environment.

## Target

`aarch64-linux-android`, built against Bionic, packaged with the platform
linker conventions.

## Android is not Termux

| | Android app | Termux |
| --- | --- | --- |
| libc | Bionic | Bionic |
| Root | app sandbox | `$PREFIX` |
| Linker | platform | Termux toolchain |
| Executables | inside an APK | `$PREFIX/bin` |

A binary for one will not necessarily run in the other. The release pipeline
produces the Android/Termux binary; packaging for an APK is the application's
job.

## Native compilation

```bash
nexil build --mode=aot --target=aarch64-linux-android
```

Requires an Android NDK for linking. `nexil doctor` reports what it found.

## JIT

Frequently unavailable. Detected, explained, and not worked around by weakening
device security.
