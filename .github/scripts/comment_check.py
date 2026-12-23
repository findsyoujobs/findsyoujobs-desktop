#!/usr/bin/env python3
"""CI check: a change adds no comment to code, outside pstack Comment Sicko's keep list.

Kept: license headers (SPDX anywhere, "Copyright" only in a file's first 5
lines), doc comments (`///`, `//!`, `/** */`, Python docstrings),
a comment that links an outside constraint, a lint suppression that gives its
reason after ` -- `, `prettier-ignore` and a shebang. A kept line keeps only
itself: the rest of a `/*` block it opens still fails. Only added lines count,
so comments already in the tree fail nothing. The diff shows each changed file
whole, so an added line inside a `/*` block that opens on an older line fails.

Run: python3 .github/scripts/comment_check.py <git range>
"""

from __future__ import annotations

import os
import re
import subprocess
import sys

SLASH = {".rs", ".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".swift", ".kt", ".css"}
HASH = {".py", ".sh"}
UNCHECKED = ("lint/cases/",)
HEADER_LINES = 5
WHOLE_FILE_CONTEXT = "--unified=1000000000"
FIX = "delete it. If the code needs it, rename, extract or type it so the code says it (pstack Comment Sicko)"

_STRING = re.compile(r'"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])*\'|`(?:\\.|[^`\\])*`')
_KEEP = re.compile(
    r"SPDX-License-Identifier|https?://|prettier-ignore|^#!|"
    r"(eslint-disable(-next-line|-line)?|noqa|type: ignore)\S*.* -- \S"
)


def _comment(code: str, ext: str) -> str | None:
    bare = _STRING.sub('""', code)
    if ext in HASH:
        at = bare.find("#")
        return bare[at:] if at >= 0 else None
    found = [i for i in (bare.find("//"), bare.find("/*")) if i >= 0]
    return bare[min(found):] if found else None


def _check_file(path: str, lines: list[tuple[int, str, bool]]) -> list[str]:
    ext = os.path.splitext(path)[1]
    problems, block, doc = [], False, False
    for number, code, added in lines:
        if block:
            if added and not doc:
                problems.append(f"{path}:{number}: block comment, {FIX}")
            block = "*/" not in code
            continue
        comment = _comment(code, ext)
        if comment is None:
            continue
        opens = comment.startswith("/*")
        if opens:
            block, doc = "*/" not in comment, comment.startswith("/**")
        if not added or (opens and doc) or _kept(comment, number):
            continue
        problems.append(f"{path}:{number}: comment {comment.strip()!r}, {FIX}")
    return problems


def _kept(comment: str, number: int) -> bool:
    if _KEEP.search(comment) or comment.startswith(("///", "//!")):
        return True
    return "Copyright" in comment and number <= HEADER_LINES


def check_diff(text: str) -> list[str]:
    files: dict[str, list[tuple[int, str, bool]]] = {}
    path, number = None, 0
    for line in text.splitlines():
        if line.startswith("+++ "):
            name = line[4:].removeprefix("b/")
            ext = os.path.splitext(name)[1]
            path = name if ext in SLASH | HASH and not name.startswith(UNCHECKED) else None
        elif line.startswith("@@"):
            number = int(re.search(r"\+(\d+)", line).group(1))
        elif line.startswith(("+", " ")):
            if path:
                files.setdefault(path, []).append((number, line[1:], line.startswith("+")))
            number += 1
    return [p for name, lines in files.items() for p in _check_file(name, lines)]


def main() -> int:
    text = subprocess.run(
        ["git", "diff", WHOLE_FILE_CONTEXT, "--diff-filter=d", sys.argv[1]], check=True, capture_output=True, text=True
    ).stdout
    problems = check_diff(text)
    print("\n".join(problems))
    print(f"{len(problems)} added comment(s).")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
