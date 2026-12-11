# Copilot instructions for Nexil

`AGENT.md` at the repository root is the single source of truth for how work is
done in this repository. Read it before suggesting code, documentation or
commits.

Read in this order:

1. `AGENT.md` — repository map, commands, conventions, commit and signing rules.
2. `docs/decisions/` — every settled design decision, with its trade-offs.
3. `docs/spec/` — the normative language and toolchain behaviour.
4. `ROADMAP.md` — what is in scope now and what is explicitly deferred.

Non-negotiable rules that are easy to get wrong:

- Do not invent Kryth syntax, type rules or standard-library APIs. If the
  specification does not define something, propose a decision record instead of
  guessing in code.
- Keep the language (Kryth) and the toolchain (Nexil) separate.
- Conventional Commits for every commit and pull request title:
  `feat: ...`, `fix: ...`, `chore: ...`.
- Every commit carries a `Signed-off-by` trailer. Use the GitHub noreply
  addresses listed in `AGENT.md`; never a personal email address.
- Branch names are `feat/<slug>`, `fix/<slug>`, `chore/<slug>`, and so on.
  Never commit directly to `main`.
- `CHANGELOG.md` and the relevant documentation page change in the same pull
  request that changes behaviour.

If a suggestion would conflict with `AGENT.md`, follow `AGENT.md` and say so.
