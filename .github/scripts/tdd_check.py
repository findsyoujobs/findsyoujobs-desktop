#!/usr/bin/env python3
"""CI check: a change that edits code also edits a test (AGENTS.md rule 7).

The hook .claude/hooks/tdd_gate.py forces test-first inside an agent session.
This check holds the same line for every pull request, whoever wrote it.
Run: python3 .github/scripts/tdd_check.py <git range>
"""

from __future__ import annotations

import os
import subprocess
import sys

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", ".claude", "hooks"))
is_gated_code, is_test = __import__("tdd_gate").is_gated_code, __import__("tdd_gate").is_test


def untested(paths: list[str]) -> list[str]:
    if any(is_test(p) for p in paths):
        return []
    return [p for p in paths if is_gated_code(p)]


def main() -> int:
    changed = subprocess.run(
        ["git", "diff", "--name-only", "--diff-filter=d", sys.argv[1]], check=True, capture_output=True, text=True
    ).stdout.split()
    missing = untested(changed)
    if not missing:
        return 0
    print("These files change code, and no test file changes with them:")
    print("\n".join(f"- {p}" for p in missing))
    return 1


if __name__ == "__main__":
    sys.exit(main())
