# Security Policy

## Supported versions

Nexil is pre-1.0. Only the tip of the `main` branch receives security fixes.
Older tags are not patched.

| Version | Supported |
| ------- | --------- |
| `main`  | Yes       |
| tags    | No        |

## Reporting a vulnerability

**Do not open a public issue for a security problem.**

Private vulnerability reporting is enabled on this repository. Use it:

1. Open <https://github.com/indpriyanshuraj/Nexil/security/advisories/new>.
2. Describe the issue, the affected revision, your platform, and the smallest
   reproduction you can produce.
3. If the issue also affects Kryth, say so in the report.

You will get an acknowledgement as soon as a maintainer reads the advisory, and
a decision on severity and disclosure timing after triage. Credit is given in
the advisory and in `CHANGELOG.md` unless you ask to stay anonymous.

## What counts as a security issue

For Nexil:

- A compiler, runtime or toolchain bug that produces memory-unsafe behaviour in
  a program the language considers safe.
- Unsafe code that violates a documented invariant, or a documented invariant
  that is impossible to uphold.
- Sandbox or capability escapes in generated code.
- Dependency resolution that installs a package the manifest did not ask for.
- Package integrity checks that can be bypassed.
- Diagnostics or logs that leak secrets from the environment.
- Arbitrary code execution triggered by opening a project, running `check`, or
  formatting a file.

Ordinary compiler bugs, wrong error messages and crashes that do not corrupt
memory are normal bugs. Use the bug report form for those.

## Handling secrets

Never paste tokens, keys or credentials into an issue, a pull request, a log or
a commit. If a secret is committed by accident, revoke it first, then report the
exposure privately using the link above.
