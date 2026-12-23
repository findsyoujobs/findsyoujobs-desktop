#!/usr/bin/env python3
"""CI check: a pull request adds at most LIMIT lines of hand-written code and tests.

On 2026-12-23, 7 verified pull requests of 4,000 to 16,000 lines could not
merge. A small one is reviewed, tested and merged on its own.

Every added line counts, except in 3 kinds of file: a generated file or a lock
file that _UNCOUNTED names by its path, a `.md` doc, and recorded data, which is
a data file in a `fixtures` or `snapshots` folder. A moved file counts only the
lines added to it.

A binary file has no lines. git also calls a file binary when it holds a NUL byte
or .gitattributes says so, which would hide code, so the check fails on such a
file unless _BINARY names its ending.

No label, title, body or branch name changes what this does.

Run in CI: python3 .github/scripts/size_check.py <git range>
"""

from __future__ import annotations

import re
import subprocess
import sys

LIMIT = 800
_UNCOUNTED = re.compile(
    r"ui/src/api/(types\.ts|schema\.json)|Cargo\.lock|pnpm-lock\.yaml|lint/package-lock\.json"
    r"|.*\.md"
    r"|(.*/)?(fixtures|snapshots)/.*\.(json|html|htm|xml|txt|csv|har|snap)"
)
_BINARY = re.compile(r".*\.(png|jpg|jpeg|gif|webp|ico|icns|woff|woff2|pdf)")


def counts(path: str) -> bool:
    return not _UNCOUNTED.fullmatch(path)


def added_lines(numstat: str) -> dict[str, int | None]:
    """The added lines of each file in `git diff --numstat -z`, or None for a binary one. A moved file's 2 paths follow an empty one."""
    fields = iter(numstat.split("\0")[:-1])
    added = {}
    for entry in fields:
        count, _, path = entry.split("\t", 2)
        if not path:
            next(fields)
            path = next(fields)
        added[path] = None if count == "-" else int(count)
    return added


def main() -> int:
    command = ["git", "diff", "--numstat", "--find-renames", "--diff-filter=d", "-z", sys.argv[1]]
    numstat = subprocess.run(command, check=True, stdout=subprocess.PIPE).stdout.decode("utf-8")
    judged = {path: count for path, count in added_lines(numstat).items() if counts(path)}
    hidden = [path for path, count in judged.items() if count is None and not _BINARY.fullmatch(path)]
    for path in hidden:
        print(f"git shows {path} as binary, so its lines cannot be counted. Remove its NUL bytes or its .gitattributes mark, or add a real binary format's ending to size_check.py")
    if hidden:
        return 1
    added = {path: count or 0 for path, count in judged.items()}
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
