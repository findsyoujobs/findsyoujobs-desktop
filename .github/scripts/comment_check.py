#!/usr/bin/env python3
"""CI check: a change adds no comment to code, outside pstack Comment Sicko's keep list.

Kept: license headers (SPDX anywhere, "Copyright" only in a file's first 5
lines), doc comments (`///`, `//!`, `/** */`, Python docstrings),
a comment that links an outside constraint, a lint suppression that gives its
reason after ` -- `, a comment in a test file that opens with
`@ts-expect-error -- ` and a reason, `prettier-ignore` and a shebang. A product
file that needs `@ts-expect-error` has a hole in its types, so it fails. An
ESLint directive that turns off a rule of lint/eslint.bans.mjs, or every rule,
fails even with a reason, since it is a way around a ban. A kept line keeps only
itself: the rest of a `/*` block it opens still fails. In TypeScript and
JavaScript the check reads a template string across lines and through its
`${}` parts, so a `/*` inside one is text. Only added lines count,
so comments already in the tree fail nothing. The diff shows each changed file
whole, so an added line inside a `/*` block that opens on an older line fails.

Run: python3 .github/scripts/comment_check.py <git range>
"""

from __future__ import annotations

import os
import re
import subprocess
import sys

SCRIPT = {".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs"}
SLASH = {".rs", ".swift", ".kt", ".css", *SCRIPT}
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
BAN_RULES = {"no-restricted-globals", "no-restricted-imports", "no-restricted-properties", "no-restricted-syntax"}
BAN_FIX = "Fix the code the ban names (coding-agent/agents/ci-and-merge.md, the rules table)"
_DIRECTIVE = re.compile(r"^(?://|/\*)\s*(eslint-disable(?:-next-line|-line)?|eslint)(?=\s|\*/|$)(.*)")
_REASON = re.compile(r"\s-{2,}\s")
_CONFIGURED = re.compile(r"([\w@/-]+)\s*:")
_TYPE_TEST = re.compile(r"^(//|/\*)\s*@ts-expect-error -- \S")
_TEST_FILE = re.compile(r"\.test\.[cm]?[jt]sx?$")


def _blank_script(code: str, open_spans: list[str]) -> str:
    """`code` with its strings and template text blanked. `open_spans` holds the templates and `${` parts
    still open from the lines before, and the function leaves in it those still open after this line."""
    out, at = [], 0
    while at < len(code):
        char = code[at]
        if open_spans and open_spans[-1] == "`":
            if code.startswith("${", at):
                open_spans.append("{")
                out.append("  ")
                at += 2
                continue
            if char == "`":
                open_spans.pop()
            out.append(" " * len(code[at : at + 2]) if char == "\\" else " ")
            at += 2 if char == "\\" else 1
            continue
        if code.startswith(("//", "/*"), at):
            out.append(code[at:])
            break
        if char in "\"'":
            end = at + 1
            while end < len(code) and code[end] != char:
                end += 2 if code[end] == "\\" else 1
            out.append('""')
            at = end + 1
            continue
        if char == "`" or (char == "{" and open_spans):
            open_spans.append(char)
        elif char == "}" and open_spans:
            open_spans.pop()
        out.append(" " if char == "`" else char)
        at += 1
    return "".join(out)


def _comment(bare: str, ext: str) -> str | None:
    if ext in HASH:
        at = bare.find("#")
        return bare[at:] if at >= 0 else None
    found = [i for i in (bare.find("//"), bare.find("/*")) if i >= 0]
    return bare[min(found):] if found else None


def _check_file(path: str, lines: list[tuple[int, str, bool]]) -> list[str]:
    ext = os.path.splitext(path)[1]
    problems, block, doc, open_spans = [], False, False, []
    for number, code, added in lines:
        if block:
            if added and not doc:
                problems.append(f"{path}:{number}: block comment, {FIX}")
            block = "*/" not in code
            continue
        bare = _blank_script(code, open_spans) if ext in SCRIPT else _STRING.sub('""', code)
        comment = _comment(bare, ext)
        if comment is None:
            continue
        opens = comment.startswith("/*")
        if opens:
            block, doc = "*/" not in comment, comment.startswith("/**")
        if added and _turns_off_a_ban(comment):
            problems.append(f"{path}:{number}: {comment.strip()!r} turns off a ban, and no reason allows that. {BAN_FIX}")
            continue
        if not added or (opens and doc) or _kept(path, comment, number):
            continue
        problems.append(f"{path}:{number}: comment {comment.strip()!r}, {FIX}")
    return problems


def _turns_off_a_ban(comment: str) -> bool:
    found = _DIRECTIVE.match(comment)
    if found is None:
        return False
    directive, rest = found.groups()
    named = _REASON.split(rest.split("*/")[0], maxsplit=1)[0]
    if directive == "eslint":
        return any(rule in BAN_RULES for rule in _CONFIGURED.findall(named))
    rules = [rule.strip() for rule in named.split(",") if rule.strip()]
    return not rules or any(rule in BAN_RULES for rule in rules)


def _kept(path: str, comment: str, number: int) -> bool:
    if _KEEP.search(comment) or comment.startswith(("///", "//!")):
        return True
    if _TYPE_TEST.search(comment):
        return bool(_TEST_FILE.search(path))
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
