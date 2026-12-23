"""Link check: every reference in the main docs reaches a real target.

Fails on a missing file, a file git ignores, a bad anchor, an undefined or
unused label, a label that differs from another only in case, and a label that
matches the text inside its link, which GitHub renders broken. Web links are skipped, and so is
a target outside the repo: the old app's docs/internal is on 1 machine only.

Usage: python3 .github/scripts/linkcheck.py [files...]  (default: the main docs)
"""

from __future__ import annotations

import functools
import os
import re
import subprocess
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
MAIN_DOCS = re.compile(
    r"coding-agent/((AGENTS|VALUES|talk)\.md|docs/(dream|spec|test|verify)\.md|docs/design/[^/]+\.md|specs/[^/]+\.md|out-of-scope/[^/]+\.md|agents/[^/]+\.md)$"
)

_FENCE = re.compile(r"^```.*?^```[^\n]*$", re.M | re.S)
_CODE = re.compile(r"`[^`\n]*`")
_DEFINITION = re.compile(r"^\[([^\]]+)\]: (\S+)$")
_INLINE = re.compile(r"\]\(([^)\s]+)\)")
_REFERENCE = re.compile(r"\]\[([^\]]+)\]")
_INNER = re.compile(r"\[\[([^\[\]]+)\][^\[\]\n]*\]\[([^\]]+)\]")
_ANCHOR_TAG = re.compile(r'<a id="([^"]+)"')
_HEADING = re.compile(r"^#{1,6} (.+)$")
_LINK_MARKUP = re.compile(r"\[([^\]]*)\]\[[^\]]*\]|\[([^\]]*)\]\([^)]*\)")


def _blank_fences(text: str) -> str:
    """Keeps the line count, so a problem names its real line."""
    return _FENCE.sub(lambda m: "\n" * m.group(0).count("\n"), text)


def _blank_code(text: str) -> str:
    return _CODE.sub("", _blank_fences(text))


def _slug(heading: str) -> str:
    heading = _LINK_MARKUP.sub(lambda m: m.group(1) or m.group(2) or "", heading)
    heading = re.sub(r"[^\w\- ]", "", heading.replace("`", "").strip().lower())
    return heading.replace(" ", "-")


def _anchors(path: str) -> set[str]:
    with open(path, encoding="utf-8", errors="ignore") as handle:
        text = handle.read()
    found = set(_ANCHOR_TAG.findall(text))
    seen: dict[str, int] = {}
    for line in _blank_fences(text).splitlines():
        match = _HEADING.match(line)
        if match:
            slug = _slug(match.group(1))
            found.add(f"{slug}-{seen[slug]}" if slug in seen else slug)
            seen[slug] = seen.get(slug, 0) + 1
    return found


@functools.lru_cache(maxsize=None)
def _git_ignores(path: str) -> bool:
    """An ignored file exists on the author's disk and in no clone, so CI fails on it.

    `git check-ignore` exits 0 for ignored, 1 for not, and 128 for no repo. A tracked file is never ignored.
    """
    path = os.path.abspath(path)
    folder = path if os.path.isdir(path) else os.path.dirname(path)
    done = subprocess.run(["git", "-C", folder, "check-ignore", "-q", path], capture_output=True)
    return done.returncode == 0


def _target_problem(path: str, root: str, target: str) -> str | None:
    if re.match(r"[a-z]+:", target):
        return None
    file_part, _, fragment = target.partition("#")
    resolved = os.path.normpath(os.path.join(os.path.dirname(path), file_part)) if file_part else path
    if os.path.commonpath([os.path.abspath(root), os.path.abspath(resolved)]) != os.path.abspath(root):
        return None
    if not os.path.exists(resolved):
        return f"missing file: {target}"
    if _git_ignores(resolved):
        return f"file git ignores: {target}"
    if fragment and resolved.endswith(".md") and fragment not in _anchors(resolved):
        return f"bad anchor: {target}"
    return None


def check_file(path: str, root: str = REPO) -> list[tuple[int, str]]:
    """Return (line number, problem) for each broken link in 1 file."""
    with open(path, encoding="utf-8") as handle:
        lines = _blank_code(handle.read()).split("\n")
    definitions: dict[str, int] = {}
    problems: list[tuple[int, str]] = []
    used: set[str] = set()
    for number, line in enumerate(lines, start=1):
        definition = _DEFINITION.match(line)
        if definition:
            label, target = definition.groups()
            if label.lower() in definitions:
                problems.append((number, f"duplicate label: {label}"))
            definitions[label.lower()] = number
            problem = _target_problem(path, root, target)
            if problem:
                problems.append((number, problem))
            continue
        for target in _INLINE.findall(line):
            problem = _target_problem(path, root, target)
            if problem:
                problems.append((number, problem))
        for inner, label in _INNER.findall(line):
            if inner.lower() == label.lower():
                problems.append((number, f"label matches inner text: [[{inner}]][{label}]"))
    for number, line in enumerate(lines, start=1):
        if _DEFINITION.match(line):
            continue
        for label in _REFERENCE.findall(line):
            used.add(label.lower())
            if label.lower() not in definitions:
                problems.append((number, f"undefined label: {label}"))
    for number, line in enumerate(lines, start=1):
        definition = _DEFINITION.match(line)
        if definition and definition.group(1).lower() not in used:
            problems.append((number, f"unused label: {definition.group(1)}"))
    return problems


def _main_docs() -> list[str]:
    out = subprocess.run(
        ["git", "ls-files", "*.md"], capture_output=True, text=True, check=True, cwd=REPO
    ).stdout
    return [os.path.join(REPO, path) for path in out.splitlines() if MAIN_DOCS.fullmatch(path)]


def main(argv: list[str]) -> int:
    failures = 0
    for path in argv or _main_docs():
        for number, problem in check_file(path):
            print(f"{os.path.relpath(path, REPO)}:{number}: {problem}")
            failures += 1
    if failures:
        print(f"{failures} link problem(s).")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
