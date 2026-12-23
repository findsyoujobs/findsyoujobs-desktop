#!/usr/bin/env python3
"""CI check: a pull request adds at most LIMIT lines of hand-written product code.

On 2026-12-23, 7 verified pull requests of 4,000 to 16,000 lines could not
merge. A small one is reviewed, tested and merged on its own. The limit keeps
the code a reviewer must read small, so tests don't count.

Every added line counts, except in 4 kinds of file: a test file (is_test_file),
a generated file or a lock file that _UNCOUNTED names by its path, a `.md` doc,
and recorded data, which is a data file in a `fixtures` or `snapshots` folder. A
moved file counts only the lines added to it.

A file is a test file by its path alone, so a Rust `mod tests` inside a source
file counts as product code. No test runner has to collect a file for its path
to name it a test, so the check also fails when an added line of a product file
loads a test file: a `#[path]`, an `include!`, a `mod` or an import. A
`#[cfg(test)]` item may load one, and so may any file load recorded data.

A binary file has no lines. git also calls a file binary when it holds a NUL byte
or .gitattributes says so, which would hide code, so the check fails on such a
file unless _BINARY names its ending.

No label, title, body or branch name changes what this does.

Run in CI: python3 .github/scripts/size_check.py <git range>
"""

from __future__ import annotations

import os
import posixpath
import re
import subprocess
import sys

import tdd_check

LIMIT = 800
_UNCOUNTED = re.compile(
    r"ui/src/api/(types\.ts|schema\.json)|Cargo\.lock|pnpm-lock\.yaml|lint/package-lock\.json"
    r"|.*\.md"
    r"|(.*/)?(fixtures|snapshots)/.*\.(json|html|htm|xml|txt|csv|har|snap)"
)
_BINARY = re.compile(r".*\.(png|jpg|jpeg|gif|webp|ico|icns|woff|woff2|pdf)")

_RUST_FILE = re.compile(r"#!?\[.*\bpath\s*=|\binclude(_str|_bytes)?!")
_RUST_MOD = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(tests|\w+_test)\s*;")
_QUOTED = re.compile(r'"([^"]*)"')
_SCRIPT_IMPORT = re.compile(r"""(?:\bfrom|\bimport|\brequire\s*\(|\bimport\s*\()\s*["']([./][^"']*)["']""")
_PYTHON_FROM = re.compile(r"^\s*from\s+([\w.]+)\s+import\s+\(?([\w ,]*)")
_PYTHON_IMPORT = re.compile(r"""(?:^\s*import\s+|(?:__import__|import_module)\(\s*["'])([\w.]+)""")


def is_test_file(path: str) -> bool:
    """The 1 rule for a file that is not product code, since it tests it: the TDD checks' rule, and lint/cases/."""
    return tdd_check.tdd_gate.is_test(path) or path.startswith("lint/cases/")


def counts(path: str) -> bool:
    return not (_UNCOUNTED.fullmatch(path) or is_test_file(path))


def _for_tests_only(lines: list[str], index: int) -> bool:
    """Whether the attributes of the item at `index` hold `#[cfg(test)]`."""
    first = last = index
    while first and lines[first - 1].lstrip().startswith("#["):
        first -= 1
    while last + 1 < len(lines) and lines[last].lstrip().startswith("#["):
        last += 1
    return any(line.strip() == "#[cfg(test)]" for line in lines[first : last + 1])


def _targets(ext: str, lines: list[str], index: int) -> list[tuple[str, list[str]]]:
    """Each thing the line loads: its name, and the paths it can stand for."""
    line = lines[index]
    if ext == ".rs":
        found = _QUOTED.findall(line) if _RUST_FILE.search(line) else []
        module = _RUST_MOD.match(line)
        if (not found and not module) or _for_tests_only(lines, index):
            return []
        names = [(name, [name]) for name in found]
        return names + ([(module[1], [f"{module[1]}.rs", f"{module[1]}/mod.rs"])] if module else [])
    if ext in tdd_check.SCRIPT_EXT:
        found = [(name, name.split("?")[0]) for name in _SCRIPT_IMPORT.findall(line)]
        return [(name, [path, f"{path}.ts", f"{path}.tsx", f"{path}/index.ts"]) for name, path in found]
    if ext != ".py":
        return []
    modules = [(name, name) for name in _PYTHON_IMPORT.findall(line)]
    for package, imported in _PYTHON_FROM.findall(line):
        modules.append((package, package))
        names = [name.split()[0] for name in imported.split(",") if name.strip()]
        modules += [(name, f"{package}.{name}") for name in names if not package.strip(".") or name.startswith("test_")]
    paths = [(name, module.strip(".").replace(".", "/")) for name, module in modules]
    return [(name, [f"{path}.py", f"{path}/__init__.py"]) for name, path in paths if path]


def _is_hidden_code(importer: str, path: str) -> bool:
    if path.startswith("."):
        path = posixpath.normpath(posixpath.join(posixpath.dirname(importer), path))
    return is_test_file(path) and not _UNCOUNTED.fullmatch(path)


def loaded_tests(diff: str) -> list[str]:
    """Each added line of a product file that loads a test file."""
    problems = []
    for change in tdd_check.parse(diff):
        if is_test_file(change.path):
            continue
        ext = os.path.splitext(change.path)[1]
        for index, added in enumerate(change.after_added):
            for name, paths in _targets(ext, change.after, index) if added else []:
                relative = [f"./{path}" if ext == ".rs" and not path.startswith(("/", ".")) else path for path in paths]
                if any(_is_hidden_code(change.path, path) for path in relative):
                    problems.append(
                        f"{change.path}:{change.after_numbers[index]}: product code loads the test file `{name}`. "
                        "Test files don't count toward the size limit, so move that code out of the test file"
                    )
                    break
    return problems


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
    loads = loaded_tests(tdd_check.whole_file_diff(sys.argv[1]))
    for problem in loads:
        print(problem)
    added = {path: count or 0 for path, count in judged.items()}
    total = sum(added.values())
    print(f"The pull request adds {total} lines of product code, and the limit is {LIMIT}")
    if total <= LIMIT:
        return 1 if loads else 0
    for path in sorted(added, key=added.__getitem__, reverse=True)[:3]:
        print(f"  {path}: {added[path]}")
    print("Test files don't count, but a Rust `mod tests` inside a source file does, because the check reads a file's path")
    print("Split the row of the plan into smaller rows, and open 1 pull request for each")
    return 1


if __name__ == "__main__":
    sys.exit(main())
