# Contribution workflow

Full rules: [`CONTRIBUTING.md`](https://github.com/indpriyanshuraj/Nexil/blob/main/CONTRIBUTING.md).

## 1. Branch from `develop`

```bash
git switch develop && git pull
git switch -c feat/lexer-indent-tokens
```

## 2. Commit with a sign-off

```bash
git commit -s -m "feat(lexer): emit INDENT and DEDENT tokens"
```

Add the rest of the trailer block by hand; see [commits](commits.md).

## 3. Check locally

```bash
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test --workspace
```

## 4. Run the language conformance suite

```bash
git clone https://github.com/indpriyanshuraj/Kryth
python Kryth/tools/conformance.py --run "$(pwd)/target/debug/nexil"
```

## 5. Open the pull request against `develop`

Title in Conventional Commits: `feat(lexer): emit INDENT and DEDENT tokens`.

## 6. Merge

Squash-merge into `develop`; `develop` is squash-merged into `main` with the
`CHANGELOG.md` and documentation updates included.

## Sent back without review

- A change that makes Core require LLVM or a C toolchain.
- A conformance failure "fixed" by editing the case.
- A language rule invented in the parser.
- A behaviour change with no changelog entry.
- A personal email address or secret in the diff.
