#!/usr/bin/env python3
"""CI check: a pull request that changes product code shows proof, not only a diff.

Its body's `## Verification` section links a video of the change running. If
the change touches a screen file, the section also shows a screenshot. A
reviewing agent judges the proof (coding-agent/agents/build-flow.md). This check
only makes sure there is proof to judge.

App source in CODE_EXT needs the video. So does every file under `ui/` but a
test, such as a stylesheet, the HTML page or an icon, because the UI ships it.
A crate's `.toml` or `.sql` needs a test (tdd_check.py), not a video.

A change to a workflow, a local action, a CI script, a hook or
`.claude/settings.json` can loosen a gate, so its body needs a line `Countersigned by the verifier: <URL>`
(coding-agent/docs/test.md section 3, rule 1). Only a URL counts, so a pending
countersign stays red.

Run in CI: python3 .github/scripts/proof_check.py <git range> <event json path>
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", ".claude", "hooks"))
tdd_gate = __import__("tdd_gate")

TOOLING = (".github/", ".claude/", "lint/")
CHECKS = (".github/workflows/", ".github/actions/", ".github/scripts/", ".claude/hooks/", ".claude/settings.json")
SCREEN_EXT = {".tsx", ".jsx", ".css", ".html"}
UI = "ui/"
_COUNTERSIGN = re.compile(r"^Countersigned by the verifier: https?://\S+\s*$", re.M)
_VIDEO = re.compile(r"https://github\.com/user-attachments/assets/[0-9a-f-]{36}(?!\))|https?://\S+\.(mp4|webm|mov)\b")
_SHOT = re.compile(r"!\[[^\]]*\]\([^)]+\)")


def _section(text: str) -> str | None:
    match = re.search(r"^## Verification\s*$(.*?)(?=^## |\Z)", text, re.M | re.S)
    return match.group(1) if match else None


def _is_product(path: str) -> bool:
    if path.startswith(UI):
        return not tdd_gate.is_test(path)
    return tdd_gate.is_gated_code(path) and not path.startswith(TOOLING)


def check(changed: list[str], body: str | None) -> list[str]:
    problems = []
    if any(p.startswith(CHECKS) for p in changed) and not _COUNTERSIGN.search(body or ""):
        problems.append("A change to a check needs a line `Countersigned by the verifier: <URL>`")
    product = [p for p in changed if _is_product(p)]
    if not product:
        return problems
    section = _section(body or "")
    if section is None:
        return problems + ["The pull request changes product code and has no ## Verification section"]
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
