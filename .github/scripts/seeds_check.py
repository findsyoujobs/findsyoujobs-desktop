#!/usr/bin/env python3
"""CI check: each seeded defect in verify/seeds applies to the code.

A seed is a patch that puts 1 defect into a rule, and Kani must then fail the
proof of that rule (coding-agent/docs/verify.md section 5, rule 5). Kani takes
minutes, so it does not run on a pull request without the label `slow-checks`.
`git apply` compares the lines around a defect, so a change beside a rule breaks
its seed. On 2027-01-02 pull request 170 did that, passed its own checks, and
fell out of the merge queue.

Run in CI: python3 .github/scripts/seeds_check.py
"""

from __future__ import annotations

import glob
import os
import subprocess
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def check(root: str = REPO) -> list[str]:
    seeds = sorted(glob.glob(os.path.join(root, "verify", "seeds", "*.patch")))
    if not seeds:
        return ["verify/seeds holds no patch"]
    problems = []
    for seed in seeds:
        tried = subprocess.run(["git", "apply", "--check", seed], cwd=root, capture_output=True, text=True)
        if tried.returncode:
            problems.append(f"{os.path.basename(seed)}: {tried.stderr.splitlines()[0]}")
    return problems


def main(root: str = REPO) -> int:
    problems = check(root)
    for problem in problems:
        print(problem)
    print(f"{len(problems)} seed problem(s).")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
