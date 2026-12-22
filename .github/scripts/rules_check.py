#!/usr/bin/env python3
"""CI check: each rule in coding-agent/AGENTS.md's rule table names a file that enforces it.

pstack's `/correct` keeps this table so a rule that nothing enforces shows up as
a repeat. The check fails when a row names no file, names a file that doesn't
exist, or when a hook or CI script enforces no row.

Run: python3 .github/scripts/rules_check.py
"""

from __future__ import annotations

import glob
import os
import re
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
HEADING = "## Rules and what enforces them"
NOT_CHECKS = {".github/scripts/board.py"}
_PATH = re.compile(r"`([^`\s]+\.[a-z]+)`")


def _rows(text: str) -> list[tuple[str, list[str]]]:
    if HEADING not in text:
        raise ValueError(f"AGENTS.md has no '{HEADING}' section")
    block = text[text.index(HEADING) :].split("\n## ", 1)[0]
    lines = [line for line in block.splitlines() if line.startswith("| ")][1:]
    rows = []
    for line in lines:
        rule, enforcer = [cell.strip() for cell in line.strip().strip("|").split("|")][:2]
        rows.append((rule, _PATH.findall(enforcer)))
    return rows


def _checks(root: str) -> list[str]:
    found = glob.glob(os.path.join(root, ".claude/hooks/*")) + glob.glob(os.path.join(root, ".github/scripts/*.py"))
    paths = sorted(os.path.relpath(p, root) for p in found if os.path.isfile(p))
    return [p for p in paths if not os.path.basename(p).startswith("test_") and p not in NOT_CHECKS]


def check(root: str = REPO) -> list[str]:
    with open(os.path.join(root, "coding-agent/AGENTS.md"), encoding="utf-8") as handle:
        rows = _rows(handle.read())
    problems, named = [], set()
    for rule, paths in rows:
        if not paths:
            problems.append(f"Rule '{rule}' names no file that enforces it")
        for path in paths:
            named.add(path)
            if not os.path.exists(os.path.join(root, path)):
                problems.append(f"Rule '{rule}' names `{path}`, which doesn't exist")
    problems += [f"`{p}` enforces no rule in the table" for p in _checks(root) if p not in named]
    return problems


def main() -> int:
    problems = check()
    print("\n".join(problems))
    print(f"{len(problems)} rule table problem(s).")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
