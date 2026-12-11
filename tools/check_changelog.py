#!/usr/bin/env python3
"""Validate CHANGELOG.md.

    python tools/check_changelog.py --self
    python tools/check_changelog.py --require-entry
    python tools/check_changelog.py --diff origin/main...HEAD --require-entry

`--self` checks the file's structure. `--require-entry` additionally demands a
real bullet under `## [Unreleased]`, which is what a pull request into `main` has
to provide. `--diff` checks that the file changed at all.
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CHANGELOG = ROOT / "CHANGELOG.md"
SECTIONS = ("Added", "Changed", "Deprecated", "Removed", "Fixed", "Security")
PLACEHOLDER = "nothing yet"


def read() -> str:
    if not CHANGELOG.is_file():
        raise SystemExit("CHANGELOG.md is missing")
    return CHANGELOG.read_text(encoding="utf-8")


def unreleased_body(text: str) -> str | None:
    """The text between `## [Unreleased]` and the next `## [` heading."""
    start = text.find("## [Unreleased]")
    if start < 0:
        return None
    rest = text[start + len("## [Unreleased]"):]
    end = rest.find("\n## [")
    return rest if end < 0 else rest[:end]


def check_structure(text: str) -> list[str]:
    problems = []
    if not text.startswith("# Changelog"):
        problems.append("the file must start with '# Changelog'")
    if unreleased_body(text) is None:
        problems.append("missing a '## [Unreleased]' section")
    for heading in re.findall(r"^### (.+)$", text, re.MULTILINE):
        if heading.strip() not in SECTIONS:
            problems.append(f"unknown section '### {heading.strip()}'")
    for label in re.findall(r"^## \[(.+?)\]", text, re.MULTILINE):
        if label != "Unreleased" and not re.fullmatch(r"\d+\.\d+\.\d+", label):
            problems.append(f"version '{label}' is not semver")
    return problems


def unreleased_bullets(text: str) -> list[str]:
    """Top-level bullets under Unreleased, ignoring fenced code blocks."""
    body = unreleased_body(text) or ""
    bullets = []
    in_fence = False
    for line in body.splitlines():
        stripped = line.strip()
        if stripped.startswith("```"):
            in_fence = not in_fence
            continue
        if in_fence:
            continue
        if stripped.startswith(("- ", "* ")) and PLACEHOLDER not in stripped.lower():
            bullets.append(stripped)
    return bullets


def check_entry(text: str) -> list[str]:
    if not unreleased_bullets(text):
        return ["no entry under '## [Unreleased]'; add a bullet describing the change"]
    return []


def base_ref_of(rev_range: str) -> str:
    return rev_range.split("...")[0].split("..")[0]


def check_new_entry(rev_range: str) -> list[str]:
    """Require a bullet that this branch adds, not one that was already there."""
    base = base_ref_of(rev_range)
    result = subprocess.run(
        ["git", "show", f"{base}:CHANGELOG.md"],
        capture_output=True,
        text=True,
        cwd=ROOT,
    )
    if result.returncode != 0:
        # No changelog on the base branch: any entry will do.
        return check_entry(read())
    already = set(unreleased_bullets(result.stdout))
    added = [b for b in unreleased_bullets(read()) if b not in already]
    if not added:
        return ["this branch adds no entry under '## [Unreleased]'"]
    return []


def check_diff(rev_range: str) -> list[str]:
    result = subprocess.run(
        ["git", "diff", "--name-only", rev_range],
        capture_output=True,
        text=True,
        cwd=ROOT,
    )
    if result.returncode != 0:
        return [f"git diff failed: {result.stderr.strip()}"]
    if "CHANGELOG.md" not in result.stdout.split():
        return ["CHANGELOG.md was not updated"]
    return []


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self", action="store_true", help="validate the file")
    parser.add_argument("--require-entry", action="store_true", help="require an Unreleased bullet")
    parser.add_argument("--diff", metavar="RANGE", help="require CHANGELOG.md in a diff")
    args = parser.parse_args()

    text = read()
    problems = check_structure(text)
    if args.diff:
        problems += check_diff(args.diff)
    if args.require_entry:
        problems += check_new_entry(args.diff) if args.diff else check_entry(text)

    for problem in problems:
        print(problem, file=sys.stderr)
    if problems:
        return 1
    print("CHANGELOG.md is well formed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
