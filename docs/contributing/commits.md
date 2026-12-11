# Commit and pull request conventions

This page is normative for Nexil. `AGENT.md` summarises it; this page has the
detail.

## Format

[Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/):

```text
<type>(<optional scope>): <summary>

<optional body>

<optional footers / trailers>
```

- **type** — one of `feat`, `fix`, `chore`, `docs`, `refactor`, `test`, `perf`,
  `ci`, `build`, `revert`.
- **scope** — the component, not the path: `lexer`, `parser`, `vm`, `cli`,
  `docs`, `ci`.
- **summary** — imperative, lower case, no trailing full stop, under 72
  characters.

Examples:

```text
feat(parser): support inclusive range patterns
fix(vm): keep stack depth after a caught exception
chore: update vitepress to 1.6.4
docs(termux): document prebuilt aarch64 packages
```

## Trailers

Every commit ends with this block, after a blank line:

```text
Co-authored-by: Priyanshu Raj <243560345+indpriyanshuraj@users.noreply.github.com>
Co-authored-by: sarvam-agents[bot] <330910099+sarvam-agents[bot]@users.noreply.github.com>
Signed-off-by: Priyanshu Raj (bot) <351790193+indpriyanshuraj-bot@users.noreply.github.com>
```

Rules:

- `Signed-off-by` is mandatory on every commit and every squashed commit on
  `main`. It is the Developer Certificate of Origin: by adding it you certify
  you have the right to submit the work under the project licence.
- `Co-authored-by` credits everyone who wrote the change, including automated
  agents. Add one line per co-author.
- `Reviewed-by` is optional. Add it when a named reviewer actually reviewed the
  change and wants to be recorded; omit it otherwise. GitHub pull request
  reviews are the primary record, and a `Reviewed-by` trailer that does not
  correspond to a real review is worse than no trailer.
- Use GitHub noreply addresses only. `AGENT.md` lists the addresses this
  project uses.

## Branch names

`<type>/<slug>`, where `<type>` matches the commit type you will use:

```text
feat/pattern-matching
fix/range-parsing
chore/update-vitepress
docs/termux-guide
```

`main` and `develop` are the only long-lived branches. Never commit to `main`.

## Pull request titles

The pull request title becomes the squash commit on `main`, so it must be a
valid Conventional Commit:

```text
feat: add range patterns to the parser
chore: bump documentation dependencies
```

The CI job `pr-title` enforces this.

## Squashing

- Pull requests target `develop` and are squash-merged into it.
- `develop` is squash-merged into `main` as one commit per release cycle.
- The squash commit body keeps the trailers. When GitHub's squash-merge dialog
  is used, copy the trailer block into the commit message box; the dialog does
  not add it for you.

## Signing

See [`signing.md`](signing.md). Two supported paths:

1. Local commits signed with an SSH or GPG key registered to your GitHub
   account, pushed with `git push`.
2. Commits created through the GitHub API, either the GraphQL
   `createCommitOnBranch` mutation or `PUT /repos/{owner}/{repo}/contents/{path}`.
   GitHub signs these with its own key, so they show as **Verified**.

Both are acceptable. Unsigned commits are not rejected, but `main` history is
expected to be Verified.
