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
to name it a test, so a product file may not bring one into the build. The check
fails when an added line of a product file does 1 of these:
- Rust: any `path` attribute or `include!`, however it is split, since neither
  names its file in a way this check can trust. A `mod tests` or `mod x_test`
  outside `#[cfg(test)]`, or an `include_str!` of a test file.
- TypeScript, JavaScript and Python: an import of a test file.
- Cargo.toml: a `path` or `build` that names a file this check does not count,
  except for a test target or a dev-dependency. A library or binary stays in src/.
A new symlink fails too. Any file may load recorded data.

A binary file has no lines. git also calls a file binary when it holds a NUL byte
or .gitattributes says so, which would hide code, so the check fails on such a
file unless _BINARY names its ending.

The pull request from this repository's `build` to its `main` has no limit,
because it lands changes that were each verified before they entered `build`. The
checks for hidden code still hold there. No label, title, body or other branch
name changes what this does.

Run in CI: python3 .github/scripts/size_check.py <git range> <event json path>
"""

from __future__ import annotations

import ast
import json
import os
import posixpath
import re
import subprocess
import sys
import tomllib
from collections.abc import Iterator

import tdd_check

LIMIT = 800
_UNCOUNTED = re.compile(
    r"ui/src/api/(types\.ts|schema\.json)|Cargo\.lock|pnpm-lock\.yaml|lint/package-lock\.json"
    r"|.*\.md"
    r"|(.*/)?(fixtures|snapshots)/.*\.(json|html|htm|xml|txt|csv|har|snap)"
)
_BINARY = re.compile(r".*\.(png|jpg|jpeg|gif|webp|ico|icns|woff|woff2|pdf)")

_RUST_TOKEN = re.compile(r"""//[^\n]*|/\*|\b[bc]?r(#*)".*?"\1|"(?:\\.|[^"\\])*"|'(?:\\.[^']*|[^'\\])'""", re.S)
_COMMENT_EDGE = re.compile(r"(/\*)|\*/")
_BRACKET = re.compile(r"([(\[{])|[)\]}]")
_RUST_BANNED = {
    "a `path` attribute": re.compile(r"#\s*(?:!\s*)?\[\s*(?:cfg_attr\s*\([^\]]*?,\s*)?(?:r#)?path\s*="),
    "`include!`": re.compile(r"\binclude\b\s*(?:!(?!=)|as\b)"),
}
_RUST_DATA = re.compile(r"\binclude_(?:str|bytes)\s*!\s*[(\[{]")
_RUST_MOD = re.compile(
    r"((?:#\s*\[[^\]]*\]\s*)*)(?:pub\b\s*(?:\([^)]*\)\s*)?)?"
    r"\b(mod\s+(?:r#)?(?:(tests|__tests__)\s*[;{]|(\w+_test)\s*;))"
)
_QUOTED = re.compile(r'"([^"]*)"')
_SCRIPT_IMPORT = re.compile(r"""(?:\bfrom|\bimport|\brequire\s*\(|\bimport\s*\()\s*["'`]([./][^"'`]*)["'`]""")


def is_test_file(path: str) -> bool:
    """The 1 rule for a file that is not product code, since it tests it: the TDD checks' rule, and lint/cases/."""
    return tdd_check.tdd_gate.is_test(path) or path.startswith("lint/cases/")


def counts(path: str) -> bool:
    return not (_UNCOUNTED.fullmatch(path) or is_test_file(path))


def _is_hidden_code(importer: str, path: str) -> bool:
    if path.startswith("."):
        path = posixpath.normpath(posixpath.join(posixpath.dirname(importer), path))
    return is_test_file(path) and not _UNCOUNTED.fullmatch(path)


def _load(name: str) -> str:
    return f"a load of the test file `{name}`"


def _blank(text: str) -> str:
    return re.sub(r"[^\n]", " ", text)


def _past_close(text: str, at: int, edges: re.Pattern[str]) -> int:
    """The end of what opened just before `at`. `edges` finds each opener, as its group 1, and each closer."""
    depth = 1
    while depth and (edge := edges.search(text, at)):
        depth += 1 if edge[1] else -1
        at = edge.end()
    return at


def _rust_code(text: str) -> str:
    """`text` with each comment and string turned into spaces, so every other character keeps its place. Block comments nest."""
    parts, done, at = [], 0, 0
    while token := _RUST_TOKEN.search(text, at):
        at = _past_close(text, token.end(), _COMMENT_EDGE) if token[0] == "/*" else token.end()
        parts += [text[done : token.start()], _blank(text[token.start() : at])]
        done = at
    return "".join([*parts, text[done:]])


def _line(text: str, offset: int) -> int:
    return text.count("\n", 0, offset) + 1


def _rust_loads(importer: str, text: str) -> Iterator[tuple[int, int, str]]:
    code = _rust_code(text)
    for found, pattern in _RUST_BANNED.items():
        for match in pattern.finditer(code):
            yield _line(code, match.start()), _line(code, match.end()), found
    for match in _RUST_MOD.finditer(code):
        if "#[cfg(test)]" not in re.sub(r"\s", "", match[1]):
            yield _line(code, match.start(2)), _line(code, match.end(2)), _load(match[3] or match[4])
    for match in _RUST_DATA.finditer(code):
        end = _past_close(code, match.end(), _BRACKET)
        for name in _QUOTED.findall(text[match.end() : end]):
            if _is_hidden_code(importer, name if name.startswith(("/", ".")) else f"./{name}"):
                yield _line(code, match.start()), _line(code, end), _load(name)


def _script_loads(importer: str, ext: str, text: str) -> Iterator[tuple[int, int, str]]:
    uncommented = tdd_check._TEXT[ext].sub(lambda token: _blank(token[0]) if token[0].startswith("/") else token[0], text)
    for source in (text, uncommented):
        for match in _SCRIPT_IMPORT.finditer(source):
            path = match[1].split("?")[0]
            if any(_is_hidden_code(importer, path + ending) for ending in ("", ".ts", ".tsx", "/index.ts")):
                yield _line(source, match.start()), _line(source, match.end()), _load(match[1])


def _python_loads(importer: str, text: str) -> Iterator[tuple[int, int, str]]:
    for node in ast.walk(ast.parse(text)):
        modules = []
        if isinstance(node, ast.Import):
            modules = [(alias.name, alias.name) for alias in node.names]
        elif isinstance(node, ast.ImportFrom):
            package = node.module or ""
            modules = [(package, package)] + [
                (alias.name, f"{package}.{alias.name}") for alias in node.names if not package or alias.name.startswith("test_")
            ]
        elif isinstance(node, ast.Call) and node.args and isinstance(node.args[0], ast.Constant):
            if getattr(node.func, "attr", getattr(node.func, "id", "")) in ("__import__", "import_module"):
                modules = [(str(node.args[0].value), str(node.args[0].value))]
        for name, module in modules:
            path = module.strip(".").replace(".", "/")
            if path and any(_is_hidden_code(importer, path + ending) for ending in (".py", "/__init__.py")):
                yield node.lineno, node.end_lineno, _load(name)


def _cargo_paths(node: object, table: tuple[str, ...] = ()) -> Iterator[tuple[tuple[str, ...], str, str]]:
    """Each `path` of a Cargo.toml and the `build` of its package, with the table that holds it."""
    if isinstance(node, list):
        for item in node:
            yield from _cargo_paths(item, table)
    elif isinstance(node, dict):
        for key, value in node.items():
            if isinstance(value, str) and (key == "path" or (key == "build" and table == ("package",))):
                yield table, key, value
            else:
                yield from _cargo_paths(value, (*table, key))


def _hides_code(manifest: str, table: tuple[str, ...], path: str) -> bool:
    if table[0] == "test" or any(name.endswith("dev-dependencies") for name in table):
        return False
    folder = posixpath.dirname(manifest)
    target = posixpath.normpath(posixpath.join(folder, path))
    if table[0] in ("lib", "bin") and not target.startswith(posixpath.join(folder, "src/")):
        return True
    return not (counts(target) and counts(f"{target}/"))


def _cargo_loads(change: tdd_check.FileChange) -> Iterator[tuple[int, int, str]]:
    old = set(_cargo_paths(tomllib.loads("\n".join(change.before))))
    added = [(number, line) for number, line, new in zip(change.after_numbers, change.after, change.after_added) if new]
    for table, key, value in _cargo_paths(tomllib.loads("\n".join(change.after))):
        if (table, key, value) not in old and _hides_code(change.path, table, value):
            number = next((number for number, line in added if value in line), added[0][0])
            yield number, number, f'`{key} = "{value}"` under `{".".join(table)}`'


def _loads(change: tdd_check.FileChange) -> Iterator[tuple[int, int, str]]:
    """What a file brings into the build that may not count: its first and last line, and what it is."""
    ext = os.path.splitext(change.path)[1]
    text = "\n".join(change.after)
    if posixpath.basename(change.path) == "Cargo.toml":
        yield from _cargo_loads(change)
    elif ext == ".rs":
        yield from _rust_loads(change.path, text)
    elif ext == ".py":
        yield from _python_loads(change.path, text)
    elif ext in tdd_check.SCRIPT_EXT:
        yield from _script_loads(change.path, ext, text)


def _refusal(path: str, line: int, found: str) -> str:
    return f"{path}:{line}: found {found}. Move the code into src/, or another file that is not a test file, so it counts toward the size limit"


def loaded_tests(diff: str) -> list[str]:
    """Each place where an added line of a product file can bring in code that does not count."""
    problems = {}
    for change in tdd_check.parse(diff):
        if is_test_file(change.path) or not any(change.after_added):
            continue
        for first, last, found in _loads(change):
            added = change.after_added[first - 1 : last]
            if True in added:
                problems[_refusal(change.path, first + added.index(True), found)] = None
    return list(problems)


def new_symlinks(revisions: str) -> list[str]:
    command = ["git", "diff", "--raw", "--no-renames", "--diff-filter=d", "-z", revisions]
    fields = subprocess.run(command, check=True, stdout=subprocess.PIPE).stdout.decode("utf-8").split("\0")
    return [_refusal(path, 1, "a symlink") for entry, path in zip(fields[::2], fields[1::2]) if entry.split()[1] == "120000"]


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


def lands_build(event: dict) -> bool:
    head, base = (event["pull_request"][end] for end in ("head", "base"))
    names = (head["ref"], base["ref"])
    return names == ("build", "main") and head["repo"] is not None and head["repo"]["full_name"] == base["repo"]["full_name"]


def main() -> int:
    command = ["git", "diff", "--numstat", "--find-renames", "--diff-filter=d", "-z", sys.argv[1]]
    numstat = subprocess.run(command, check=True, stdout=subprocess.PIPE).stdout.decode("utf-8")
    judged = {path: count for path, count in added_lines(numstat).items() if counts(path)}
    hidden = [path for path, count in judged.items() if count is None and not _BINARY.fullmatch(path)]
    for path in hidden:
        print(f"git shows {path} as binary, so its lines cannot be counted. Remove its NUL bytes or its .gitattributes mark, or add a real binary format's ending to size_check.py")
    if hidden:
        return 1
    loads = new_symlinks(sys.argv[1]) + loaded_tests(tdd_check.whole_file_diff(sys.argv[1]))
    for problem in loads:
        print(problem)
    added = {path: count or 0 for path, count in judged.items()}
    total = sum(added.values())
    print(f"The pull request adds {total} lines of product code, and the limit is {LIMIT}")
    if total <= LIMIT:
        return 1 if loads else 0
    if len(sys.argv) > 2:
        with open(sys.argv[2], encoding="utf-8") as handle:
            if lands_build(json.load(handle)):
                print("It lands `build` on `main`, so it has no limit")
                return 1 if loads else 0
    for path in sorted(added, key=added.__getitem__, reverse=True)[:3]:
        print(f"  {path}: {added[path]}")
    print("Test files don't count, but a Rust `mod tests` inside a source file does, because the check reads a file's path")
    print("Split the row of the plan into smaller rows, and open 1 pull request for each")
    return 1


if __name__ == "__main__":
    sys.exit(main())
