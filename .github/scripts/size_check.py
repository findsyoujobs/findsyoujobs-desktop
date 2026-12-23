#!/usr/bin/env python3
"""CI check: a pull request adds at most LIMIT lines of hand-written code and tests.

On 2026-12-23, 7 verified pull requests of 4,000 to 16,000 lines could not
merge. A small one is reviewed, tested and merged on its own.

Every added line counts, except in a file that nobody wrote by hand or that is
not code: the generated types and their schema, a lock file, a snapshot, a doc,
and recorded data in a `fixtures` or `recorded` folder. A code file in such a
folder counts. A moved file counts only the lines added to it.

No label, flag or branch name turns this off, with 1 exception: a branch that
GitHub's merge queue made holds several pull requests, and each was judged.

Run in CI: python3 .github/scripts/size_check.py <git range> <head branch>
"""

from __future__ import annotations

import os
import re
import subprocess
import sys

from scope import DOCS

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", ".claude", "hooks"))
tdd_gate = __import__("tdd_gate")

LIMIT = 800
QUEUE_BRANCH = "gh-readonly-queue/"
_UNCOUNTED = re.compile(r"ui/src/api/(types\.ts|schema\.json)$|(.*/)?(Cargo\.lock|pnpm-lock\.yaml|package-lock\.json)$|.*\.(snap|md)$")
_RECORDED = re.compile(r"(.*/)?(fixtures|recorded)/")


def counts(path: str) -> bool:
    if DOCS.match(path) or _UNCOUNTED.match(path):
        return False
    return not _RECORDED.match(path) or os.path.splitext(path)[1] in tdd_gate.CODE_EXT


def added_lines(numstat: str) -> dict[str, int]:
    """The added lines of each file in `git diff --numstat -z`, where a moved file's 2 paths follow an empty one."""
    fields = iter(numstat.split("\0")[:-1])
    added = {}
    for entry in fields:
        count, _, path = entry.split("\t", 2)
        if not path:
            next(fields)
            path = next(fields)
        added[path] = 0 if count == "-" else int(count)
    return added


def main() -> int:
    if sys.argv[2].startswith(QUEUE_BRANCH):
        print(f"The merge queue made {sys.argv[2]}, and each pull request in it was judged on its own")
        return 0
    command = ["git", "diff", "--numstat", "--find-renames", "-z", sys.argv[1]]
    numstat = subprocess.run(command, check=True, stdout=subprocess.PIPE).stdout.decode("utf-8")
    added = {path: count for path, count in added_lines(numstat).items() if counts(path)}
    total = sum(added.values())
    print(f"The pull request adds {total} lines of code, and the limit is {LIMIT}")
    if total <= LIMIT:
        return 0
    for path in sorted(added, key=added.__getitem__, reverse=True)[:3]:
        print(f"  {path}: {added[path]}")
    print("Split the row of the plan into smaller rows, and open 1 pull request for each")
    return 1


if __name__ == "__main__":
    sys.exit(main())
