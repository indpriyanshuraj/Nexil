# Commit signing

`Nexil` accepts two ways of producing a signed commit. Choose per environment:
local development uses a key you control; automation uses the GitHub API.

## Why it matters

A signed commit shows **Verified** next to it on GitHub. That badge is the only
evidence a reader has that the commit really came from the account it claims.
`main` is expected to be Verified end to end.

## Option A — local commit with your own key (preferred for humans)

### SSH signing, recommended

SSH signing needs no GPG tooling and reuses a key you already have.

```bash
# 1. Create a key if you do not have one.
ssh-keygen -t ed25519 -C "you@users.noreply.github.com"

# 2. Tell git to sign with it.
git config --global gpg.format ssh
git config --global user.signingkey ~/.ssh/id_ed25519.pub
git config --global commit.gpgsign true

# 3. Add the public key to GitHub twice:
#    - Settings -> SSH and GPG keys -> New SSH key            (authentication)
#    - Settings -> SSH and GPG keys -> New SSH key -> Signing  (signing)
```

### GPG signing

```bash
gpg --full-generate-key                       # choose ed25519
gpg --list-secret-keys --keyid-format=long
git config --global user.signingkey <KEY_ID>
git config --global commit.gpgsign true
gpg --armor --export <KEY_ID>                 # paste into GitHub -> GPG keys
```

### Identity

```bash
git config --global user.name  "Your Name"
git config --global user.email "<ID>+<login>@users.noreply.github.com"
```

The noreply address is mandatory. A personal address leaks into public history
and cannot be removed.

## Option B — commit through the GitHub API (preferred for automation)

Commits created by the API are signed by GitHub itself and show as Verified.
No key management is involved.

### GraphQL `createCommitOnBranch` (branch-on-commit)

This is the cleanest way to add or change several files in one signed commit.
`expectedHeadOid` is a concurrency guard: if the branch moved, the mutation
fails instead of overwriting.

`payload.json`:

```json
{
  "query": "mutation($input: CreateCommitOnBranchInput!) { createCommitOnBranch(input: $input) { commit { oid url } } }",
  "variables": {
    "input": {
      "branch": {
        "repositoryNameWithOwner": "indpriyanshuraj/Nexil",
        "branchName": "develop"
      },
      "message": {
        "headline": "feat(lexer): tokenise indentation blocks",
        "body": "Explain the change.\n\nCo-authored-by: Priyanshu Raj <243560345+indpriyanshuraj@users.noreply.github.com>\nCo-authored-by: sarvam-agents[bot] <330910099+sarvam-agents[bot]@users.noreply.github.com>\nSigned-off-by: Priyanshu Raj (bot) <351790193+indpriyanshuraj-bot@users.noreply.github.com>"
      },
      "fileChanges": {
        "additions": [
          { "path": "path/to/file", "contents": "<base64 of file contents>" }
        ]
      },
      "expectedHeadOid": "<sha of the current branch head>"
    }
  }
}
```

```bash
gh api graphql --input payload.json
```

- `contents` is base64, and must not contain newlines.
- Deletions go in `fileChanges.deletions` as `[{ "path": "..." }]`.
- The branch must already exist; this mutation cannot create the first commit of
  an empty repository.

### REST contents API (creates the first commit of an empty repository)

```bash
gh api -X PUT repos/indpriyanshuraj/Nexil/contents/README.md \
  -f message="chore: initial commit" \
  -f content="$(base64 -w0 README.md)"
```

To update an existing file, add `-f sha=<blob sha of the current file>`.

A commit created this way is **not** signed: GitHub signs commits made through
`createCommitOnBranch` and the web interface, not commits written by the REST
contents endpoint. It is still the right tool for one job, because the first
commit of an empty repository cannot be created any other way. Expect that one
root commit to show as unverified; everything after it can be Verified.

### Squash merges

A squash merge performed in the GitHub web UI or through the API is signed by
GitHub, so it lands on `main` as Verified even when the individual branch
commits were not signed. This is why `main` can stay clean and Verified while
work happens on `develop`.

## Checking a commit

```bash
git log --show-signature -1
gh api repos/indpriyanshuraj/Nexil/commits/<sha> --jq '.commit.verification'
```

`{ "verified": true, "reason": "valid" }` means the signature checks out.
