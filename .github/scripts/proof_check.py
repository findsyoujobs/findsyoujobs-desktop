#!/usr/bin/env python3
"""CI check: a pull request that changes product code shows proof, not only a diff.

Its body's `## Verification` section links a video of the change running. If
the change touches a screen file, the section also shows a screenshot. A
reviewing agent judges the proof (coding-agent/agents/build-flow.md). This check
only makes sure there is proof to judge.

Run in CI: python3 .github/scripts/proof_check.py <git range> <event json path>
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", ".claude", "hooks"))
is_gated_code = __import__("tdd_gate").is_gated_code

TOOLING = (".github/", ".claude/", "lint/")
SCREEN_EXT = {".tsx", ".jsx", ".css", ".html"}
_VIDEO = re.compile(r"https://github\.com/user-attachments/assets/[0-9a-f-]{36}(?!\))|https?://\S+\.(mp4|webm|mov)\b")
_SHOT = re.compile(r"!\[[^\]]*\]\([^)]+\)")


def _section(text: str) -> str | None:
    match = re.search(r"^## Verification\s*$(.*?)(?=^## |\Z)", text, re.M | re.S)
    return match.group(1) if match else None


def check(changed: list[str], body: str | None) -> list[str]:
    product = [p for p in changed if is_gated_code(p) and not p.startswith(TOOLING)]
    if not product:
        return []
    section = _section(body or "")
    if section is None:
        return ["The pull request changes product code and has no ## Verification section"]
    problems = []
    if not _VIDEO.search(section):
        problems.append("## Verification links no video of the change running")
    if any(os.path.splitext(p)[1] in SCREEN_EXT for p in product) and not _SHOT.search(section):
        problems.append("## Verification shows no screenshot of the changed screen")
    return problems


def main() -> int:
    changed = subprocess.run(
        ["git", "diff", "--name-only", "--diff-filter=d", sys.argv[1]], check=True, capture_output=True, text=True
    ).stdout.split()
    with open(sys.argv[2], encoding="utf-8") as handle:
        body = json.load(handle)["pull_request"]["body"]
    problems = check(changed, body)
    print("\n".join(problems))
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
