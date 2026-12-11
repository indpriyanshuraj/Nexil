# Contributing to Nexil

Nexil is an early-stage project. Small, focused, well-explained changes are
merged quickly; large speculative rewrites are not.

Before you write code, read [`AGENT.md`](AGENT.md). It describes the repository
map, the commands, the conventions and the commit rules. This file covers the
workflow around it.

## Setup

Rust 1.80 or newer, and Node 20 or newer for the documentation.
No LLVM and no C toolchain are needed for the Core profile.

```bash
git clone https://github.com/indpriyanshuraj/Nexil
cd Nexil
cargo build
cargo test --workspace
```

## Branch model

| Branch    | Purpose                                                       |
| --------- | ------------------------------------------------------------- |
| `main`    | Released, tested state. Squash-merged from `develop` only.    |
| `develop` | Integration branch. All pull requests target this branch.     |
| `<type>/<slug>` | Short-lived work branches, deleted after merge.         |

`main` has a clean, linear history: one commit per merged pull request, plus
release commits. Nothing is committed to `main` directly.

## Branch names

`<type>/<short-slug>`, lower case, hyphen separated:

```text
feat/pattern-matching
feat/lexer-indent-tokens
fix/range-parsing
chore/update-vitepress
docs/termux-guide
refactor/diagnostic-renderer
test/conformance-harness
perf/vm-dispatch
ci/release-matrix
```

Allowed types: `feat`, `fix`, `chore`, `docs`, `refactor`, `test`, `perf`,
`ci`, `build`, `revert`. `feat/` and `chore/` are the two you will use most.

## Pull request titles

Conventional Commits, because the title becomes the squash commit on `main`:

```text
feat: add range patterns to the parser
feat(lexer): tokenise indentation blocks
fix: reject duplicate struct fields
chore: bump vitepress to 1.6.4
```

Scope in parentheses is optional and should name the component, not the file.
A pull request whose title does not parse is not merged.

## Commits inside a branch

Also Conventional Commits. They are squashed, so they do not need to be
perfect, but they should be readable while the branch is open.

Every commit must carry a `Signed-off-by` trailer. Use `git commit -s`, or add
the trailer by hand. See [`docs/contributing/commits.md`](docs/contributing/commits.md)
for the exact trailer block, and
[`docs/contributing/signing.md`](docs/contributing/signing.md) for the signing
options, including the GitHub API method that produces a Verified commit.

**Never commit with a personal email address.** Use the GitHub noreply address
for your account; `AGENT.md` lists the ones this project uses.

## Before you open a pull request

- The branch is based on `develop`.
- `CHANGELOG.md` has an entry under `Unreleased` when behaviour or public
  surface changes.
- The relevant page under `docs/` is updated. A behaviour change without a
  documentation change is an incomplete change.
- A decision record is added under `docs/decisions/` when the pull request
  settles a question that was previously open. Do not silently decide.
- Formatting and tests pass locally.

## Review

One maintainer approval is enough. Review comments are about correctness,
scope and documentation; style is settled by the formatter and the linter, not
by opinion.

Pull requests that mix unrelated changes are sent back to be split.

## Merging into main

`develop` is merged into `main` as a single squashed commit, with the
`CHANGELOG.md` and documentation updates included in that commit. This is why
those two files are required before merge: they are the release note.

## Reporting

- Bugs and feature requests: issue forms.
- Security: private advisory, see [`SECURITY.md`](SECURITY.md).
- Conduct: private advisory marked as a conduct report, see
  [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md).

Related repository: [`Kryth`](https://github.com/indpriyanshuraj/Kryth).
