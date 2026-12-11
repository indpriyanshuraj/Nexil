# Accessibility

Nexil is developer tooling, so accessibility is mostly about text: terminal
output, error messages, documentation and editor integration. This file states
what the project commits to, so that accessibility is reviewable rather than
aspirational.

## Commitments

### Documentation

- The documentation site targets WCAG 2.2 level AA.
- Every page has one `h1`, a logical heading order and descriptive link text.
- Information is never carried by colour alone. Notes, warnings and statuses
  always carry a word as well as a colour.
- Images and diagrams ship with alt text. Decorative images use empty alt text.
- The site is usable at 200% zoom and at a 320 CSS pixel viewport width.
- Keyboard navigation works for every control; focus is always visible.
- Motion is minimal and respects `prefers-reduced-motion`.

### Command-line output

- Severity is marked with a word (`error`, `warning`, `note`), never only with
  colour.
- Colour is disabled automatically when the output is not a terminal, when
  `NO_COLOR` is set, or when `TERM=dumb`.
- Diagnostics stay readable in an 80-column terminal and wrap without losing
  the source location.
- Progress and spinner output is suppressed on non-interactive output so screen
  readers and log capture see a clean stream.
- `--output-format=json` exists for every command whose human output is not
  stable, so assistive tooling can consume structured data.

### Editor integration

- The language server does not require a GUI and works in any LSP client.
- Completion and hover text are plain text or Markdown, not ANSI escapes.
- Rename and code actions confirm destructive changes.

## Reviewing accessibility

A pull request that changes user-facing text, colours, terminal layout or the
documentation site should state how the change was checked. At minimum:

- colour-independence of any new status output;
- heading structure of any new documentation page;
- behaviour when output is piped to a file.

## Reporting an accessibility problem

Open an issue using the bug report form and choose `accessibility` as the area.
Accessibility bugs are treated as real bugs, not as feature requests.

## Credits

This policy is informed by the public accessibility statements of the Rust
project, the Python Software Foundation and the GOV.UK Design System, and by
WCAG 2.2.
