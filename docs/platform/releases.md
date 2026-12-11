# Release artifacts

Every tag `v*` triggers `.github/workflows/release.yml`, which builds seven
targets and attaches them to the GitHub release.

| Target                        | Archive                                     |
| ----------------------------- | ------------------------------------------- |
| `x86_64-unknown-linux-gnu`    | `nexil-<version>-x86_64-unknown-linux-gnu.tar.gz` |
| `aarch64-unknown-linux-gnu`   | `nexil-<version>-aarch64-unknown-linux-gnu.tar.gz` |
| `aarch64-unknown-linux-musl`  | `nexil-<version>-aarch64-unknown-linux-musl.tar.gz` |
| `x86_64-apple-darwin`         | `nexil-<version>-x86_64-apple-darwin.tar.gz` |
| `aarch64-apple-darwin`        | `nexil-<version>-aarch64-apple-darwin.tar.gz` |
| `x86_64-pc-windows-msvc`      | `nexil-<version>-x86_64-pc-windows-msvc.tar.gz` |
| `aarch64-linux-android`       | `nexil-<version>-aarch64-linux-android.tar.gz` |

## Policy

- A release that cannot produce the Termux artifact is not published. The
  pipeline failure is the release blocker.
- Checksums are printed in the release notes. Verify before installing.
- Artifacts are built from the tagged commit with `--locked`, so the lockfile is
  the actual dependency set.
- The Core profile is what ships; an LLVM-enabled build is a separate artifact
  once the backend exists.
