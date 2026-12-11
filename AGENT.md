# AGENT.md

Instructions for automated agents and for humans who want the same map.

## What this repository is

`Nexil` is the **toolchain** for the Kryth language: lexer, parser, type checker,
IR, bytecode compiler, VM, LLVM backends, CLI, package manager, formatter,
linter and language server.

`Kryth` (https://github.com/indpriyanshuraj/Kryth) is the **language**:
specification, decision records, conformance suite, standard library sources.

Language behaviour is decided in Kryth and implemented here. Never the reverse.

## Sources of truth, in order

1. Kryth `docs/decisions/` — settled language decisions.
2. Kryth `docs/spec/` — normative language behaviour.
3. Kryth `tests/conformance/` — the executable contract.
4. This file — build, structure and process conventions.
5. `docs/` in this repository — toolchain design, which is ours to decide.

If the specification is silent, propose a decision record in Kryth. Do not
implement a plausible guess and call it a feature.

## The two rules that matter most

1. **Core must build without LLVM.** `cargo build` with no features must work on
   a machine with no C toolchain. Anything that breaks this is a release blocker.
2. **No invented language rules.** The parser is a transcription of the Kryth
   grammar, not a design document.

## Repository map

```text
Cargo.toml              workspace root
crates/nexil-lexer/     tokeniser (working)
crates/nexil-cli/       `nexil` binary (skeleton)
docs/architecture/      pipeline, backends, ABI, packaging
docs/guide/             install, CLI, manifest
docs/platform/          termux, android
docs/contributing/      workflow, commits, signing, style
.github/workflows/      ci.yml, release.yml
```

## Commands

```bash
cargo build                          # Core, no LLVM
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo run -p nexil-cli -- lex <file>
cd docs && npm ci && npm run docs:build
```

MSRV is declared in `Cargo.toml` under `workspace.package.rust-version`. Raising
it is a `chore:` pull request with a note in `CHANGELOG.md`.

`Cargo.lock` is committed. Releases build with `--locked`, so a dependency
change and its lockfile update belong in the same commit.

## Branches

| Branch    | Use                                                          |
| --------- | ------------------------------------------------------------ |
| `main`    | Tested state. Squash-merged from `develop`. Never committed to directly. |
| `develop` | Integration. All pull requests target this branch.           |
| `<type>/<slug>` | Work branches, deleted after merge.                     |

Branch names: `feat/<slug>`, `fix/<slug>`, `chore/<slug>`, `docs/<slug>`,
`refactor/<slug>`, `test/<slug>`, `perf/<slug>`, `ci/<slug>`, `build/<slug>`,
`revert/<slug>`.

## Commits and pull requests

Conventional Commits. Pull request titles become the squash commit on `main`:

```text
feat(lexer): tokenise indentation blocks
fix(vm): keep stack depth after a caught exception
chore: bump vitepress
```

Every commit ends with a trailer block. **The block below is an example of the
identity this repository uses today; it is not a rule for your fork.** If you
fork Nexil or contribute from another account, sign off with your own name and
your own GitHub noreply address. The shape is what matters, not these lines:

```text
Co-authored-by: Priyanshu Raj <243560345+indpriyanshuraj@users.noreply.github.com>
Co-authored-by: sarvam-agents[bot] <330910099+sarvam-agents[bot]@users.noreply.github.com>
Signed-off-by: Priyanshu Raj (bot) <351790193+indpriyanshuraj-bot@users.noreply.github.com>
```

- `Signed-off-by` is mandatory and must be yours. It is the Developer Certificate
  of Origin: you are certifying that you have the right to submit the work under
  the project licence.
- `Co-authored-by` credits everyone who wrote the change, including automated
  agents. One line per co-author.
- `Reviewed-by` is optional, and only for a review that actually happened.
- Never use a personal email address anywhere: commits, files, issues, logs. Use
  the `@users.noreply.github.com` address of the account that made the commit.

Full detail: [`docs/contributing/commits.md`](docs/contributing/commits.md).

## Before merging a pull request

A pull request is merged by someone who has read everything attached to it.
Automated reviewers comment too, and their comments are not decoration.

1. **Every CI job is green.** A red job is never merged "because the failure is
   unrelated". Either fix it, or say in the pull request why the check itself is
   wrong, and fix the check in the same change.
2. **Read every review comment**, human or automated (Codex, Copilot and
   friends). The automated ones are frequently right about edge cases.
3. **Answer each one**, and say which of the three you did:
   - fixed it, in a new commit on the same branch;
   - fixed it differently, with the reason the alternative is better;
   - declined it, with something a reader can check: a decision record, a
     specification line, or a measurement.
4. **Resolve the thread** once it is addressed. An unresolved comment is an
   unaddressed comment.
5. **Re-run CI after the last commit.** The merge happens on a green run of the
   final commit, not of an earlier one.

A suggestion that turns out to be wrong still gets an answer: the next reader
will have the same question.

## Signed commits

Two paths, documented in
[`docs/contributing/signing.md`](docs/contributing/signing.md):

- **Local:** SSH or GPG key registered to the GitHub account, then
  `git commit -S` and `git push`.
- **API:** GraphQL `createCommitOnBranch`, or `PUT /repos/{owner}/{repo}/contents/{path}`.
  GitHub signs these, so they are Verified with no local key. Use this for
  automation and for the first commit of an empty repository.

`main` is expected to be Verified end to end. GitHub squash merges are signed by
GitHub.

## CI/CD map

| Workflow                      | Trigger                  | Does                                                     |
| ----------------------------- | ------------------------ | -------------------------------------------------------- |
| `.github/workflows/ci.yml`    | push to `main`/`develop`, PRs | `fmt`, `clippy -D warnings`, tests on Linux, docs build, markdown lint, changelog gate, PR title check |
| `.github/workflows/release.yml` | tag `v*`, manual       | builds every target including `aarch64-linux-android`, attaches tarballs to the release |

Only Linux runs the test suite for now; macOS and Windows are dropped from CI
until the frontend is stable, so their release artifacts are best-effort until
then. Release targets:

| Target                        | Why                                   |
| ----------------------------- | ------------------------------------- |
| `x86_64-unknown-linux-gnu`    | desktop Linux                         |
| `aarch64-unknown-linux-gnu`   | ARM servers, 64-bit ARM Linux         |
| `aarch64-unknown-linux-musl`  | static Linux binaries                 |
| `x86_64-apple-darwin`         | Intel macOS                           |
| `aarch64-apple-darwin`        | Apple silicon                         |
| `x86_64-pc-windows-msvc`      | Windows                               |
| `aarch64-linux-android`       | **Android and Termux**, shipped every release |

Repository settings that matter to this workflow, which code cannot set:

- **Automatically delete head branches**: leave it **off**. It deletes `develop`
  after a `develop` to `main` merge, which breaks the branch model. If it is on,
  recreate `develop` at `main` after each release merge:

- Pages source must be **GitHub Actions** if the docs site is deployed here.
- Branch protection on `main`: require the CI checks, linear history, no direct
  pushes.

## Security and conduct reporting

Private vulnerability reporting is **enabled**. Use
<https://github.com/indpriyanshuraj/Nexil/security/advisories/new> for security
issues and for Code of Conduct incidents. The form is visible only to
maintainers.

Public issues are fine for bugs, feature requests and design questions about the
toolchain. Language design questions belong in the Kryth repository. Never put a
secret, a token, a private path or personal information in an issue.

## Working with the language repository

```bash
git clone https://github.com/indpriyanshuraj/Kryth
python Kryth/tools/conformance.py --run "$(pwd)/target/debug/nexil"
```

A conformance failure is never fixed by editing the case. Either the
implementation is wrong or the specification is; decide which, and if it is the
specification, change it in Kryth first with a decision record.
