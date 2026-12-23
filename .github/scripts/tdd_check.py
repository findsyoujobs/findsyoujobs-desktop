#!/usr/bin/env python3
"""CI check: a change that edits code also edits a test (AGENTS.md rule 7).

The hook .claude/hooks/tdd_gate.py forces test-first inside an agent session.
This check holds the line for every pull request, whoever wrote it. It reads 2
rules more strictly than the hook. A file under a tests folder counts as a test
only when it is code, so a fixture or a README there is not a test. A crate's
`.toml` or `.sql` is code.
Run: python3 .github/scripts/tdd_check.py <git range>
"""

from __future__ import annotations

import os
import subprocess
import sys

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", ".claude", "hooks"))
tdd_gate = __import__("tdd_gate")

CRATE_EXT = {".sql", ".toml"}


def _is_code_file(path: str) -> bool:
    ext = os.path.splitext(path)[1]
    return ext in tdd_gate.CODE_EXT or (path.startswith("crates/") and ext in CRATE_EXT)


def is_test(path: str) -> bool:
    return tdd_gate.is_test(os.path.basename(path)) or (tdd_gate.is_test(path) and _is_code_file(path))


def untested(paths: list[str]) -> list[str]:
    if any(is_test(p) for p in paths):
        return []
    return [p for p in paths if _is_code_file(p) and not is_test(p)]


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
