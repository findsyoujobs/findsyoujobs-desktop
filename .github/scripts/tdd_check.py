#!/usr/bin/env python3
"""CI check: a change that edits code also adds to a test (AGENTS.md rule 7).

The hook .claude/hooks/tdd_gate.py forces test-first inside an agent session.
This check holds the line for every pull request, whoever wrote it. It reads
the diff, builds nothing and runs nothing.

A file counts as a test file by its name or its folder, as the hook says. A
file under a tests folder is a test file only when it is code, so a README
there is not one. A crate's `.toml` or `.sql` is code.

A change to a test file counts as a test change only when all 3 hold:
1. It adds a line that is not blank, not an import, and not a line the change
   removes elsewhere. So a renamed test file, or a test moved to another file,
   counts only for the lines it changes. A rename beside a code change passes
   when another test in the change covers the code.
2. The file has a test in it afterwards: `#[test]` or `#[<path>::test]` in Rust,
   `test(` or `it(` in TypeScript and JavaScript, `def test_` in Python. The
   check reads no tests in other languages.
3. It removes no more assertions than it adds.

An assertion that can never fail counts as no assertion and as no line of code:
`assert!(true)`, `assert_eq!(x, x)` with the same text on both sides,
`expect(true).toBe(true)`, `expect(x);` with no matcher, `assertTrue(True)` and
their kin (never_fails). So a real assertion swapped for one of these is a lost
assertion, and a test change whose only new assertions are these does not count.

A code change with no test change fails. A change that deletes more tests than
it adds, or removes more assertions than it adds, fails when it touches no code,
because the test then goes with nothing to show for it. A feature removed with
its tests touches code, so it passes. A test that had an assertion that can fail
and keeps none fails, whatever else changes. A commented-out assertion is gone.

A change that adds a way to switch a test off fails, in any code file, with or
without a code change. SKIPS lists each way, and skip_cases/ holds 1 file per
entry that the check must fail. A skip that must stay names its path, its line
and its reason in skips.toml, which starts empty.

What it cannot see: a new test that asserts nothing, an assertion that never
runs, an assertion that holds for a reason the text does not show, such as
`assert!(x.len() >= 0)`, an assertion or a test's options split over lines, and
tests inside a source file, such as a Rust `mod tests`. reach_check.py runs the
tests and fails an assertion that never ran. Mutation testing and the verifier
catch the rest.

Run: python3 .github/scripts/tdd_check.py <git range>
"""

from __future__ import annotations

import os
import re
import subprocess
import sys
import tomllib
from collections import Counter
from collections.abc import Sequence
from dataclasses import dataclass, field

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", ".claude", "hooks"))
tdd_gate = __import__("tdd_gate")

CRATE_EXT = {".sql", ".toml"}
SCRIPT_EXT = (".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs")
SKIP_LIST = os.path.join(os.path.dirname(os.path.abspath(__file__)), "skips.toml")
SKIP_RULE = "A skip that must stay names its path, its line and its reason in .github/scripts/skips.toml"
TITLE_RULE = "The check cannot read the title of this `test.each`. Write it as a string, first in the bracket after the table"

_HEADER = "diff --git a/"
_RENAMED = "rename to "
_HUNK = re.compile(r"^@@ -\d+(,\d+)? \+(\d+)")
_STRING = re.compile(r'"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])*\'|`(?:\\.|[^`\\])*`')
_IMPORT = re.compile(r"^\s*((pub(\([^)]*\))?\s+)?(use|mod)\b|extern crate\b|import\b|from\s+\S+\s+import\b)")
_TEST = {
    ".rs": re.compile(r"#\[(\w+::)*test\b"),
    ".py": re.compile(r"^\s*(async\s+)?def test\w*\s*\("),
    **dict.fromkeys(SCRIPT_EXT, re.compile(r"(?<![.\w])(test|it)(\.each\s*(?=[(<`])|\s*\()")),
}
_ASSERTION = {
    ".rs": re.compile(r"\b\w*assert\w*!"),
    ".py": re.compile(r"\bassert\w*\b"),
    **dict.fromkeys(SCRIPT_EXT, re.compile(r"(?<![.\w])(expect|assert)\b")),
}
_TITLE = {
    ".rs": re.compile(r"\bfn\s+\w+"),
    ".py": re.compile(r"\bdef\s+\w+"),
}
_SCRIPT_TITLE = re.compile(rf"\(\s*({_STRING.pattern})")
_TEXT = {
    ".rs": re.compile(r"""//[^\n]*|/\*.*?\*/|\br(#*)".*?"\1|"(?:\\.|[^"\\])*"|'(?:\\.[^']*|[^'\\])'""", re.S),
    ".py": re.compile(r"""\#[^\n]*|\"{3}.*?\"{3}|'{3}.*?'{3}|"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'""", re.S),
    **dict.fromkeys(
        SCRIPT_EXT, re.compile(r"""//[^\n]*|/\*.*?\*/|"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|`(?:\\.|[^`\\])*`""", re.S)
    ),
}


def _blank_strings(line: str) -> str:
    return _STRING.sub('""', line)


def code_only(text: str, ext: str) -> str:
    """`text` with each string and comment turned into spaces, so every other character keeps its place."""
    return _TEXT[ext].sub(lambda found: re.sub(r"[^\n]", " ", found.group(0)), text)


@dataclass(frozen=True)
class Skip:
    """A way to switch a test off. A first-statement skip is read only on a test's first statement."""

    label: str
    exts: tuple[str, ...]
    pattern: str
    first_statement: bool = False

    def finds(self, line: str) -> bool:
        return bool(re.search(self.pattern, _blank_strings(line)))


def _option(name: str) -> str:
    """A vitest option in the object between a test's name and its callback, such as `it("x", { skip: true }, () => {`."""
    return rf"(?<![.\w])(it|test|describe|suite)\b((?!=>).)*,\s*\{{[^}}]*\b{name}\s*:"


SKIPS = {
    "rust_ignore": Skip("`#[ignore]`", (".rs",), r"#\[\s*(ignore\b|cfg_attr\s*\(.*\bignore\b)"),
    "rust_cfg_off": Skip(
        "A `cfg` that is never true", (".rs",), r"#!?\[\s*cfg\s*\(\s*(any\s*\(\s*\)|not\s*\(\s*all\s*\(\s*\)\s*\)|false)\s*\)\s*\]"
    ),
    "rust_should_panic": Skip("`#[should_panic]`", (".rs",), r"#\[\s*should_panic\b"),
    "rust_early_exit": Skip(
        "A `return` or an exit as a test's first statement",
        (".rs",),
        r"^\s*(return\b|if\b.*\breturn\b|(std::)?process::exit\b)",
        first_statement=True,
    ),
    "script_skip": Skip("A `skip`, `skipIf` or `runIf`", SCRIPT_EXT, r"\.(skip|skipIf|runIf)\b|" + _option("skip")),
    "script_todo": Skip("A `todo`", SCRIPT_EXT, r"\.todo\b|" + _option("todo")),
    "script_only": Skip("An `only`", SCRIPT_EXT, r"\.only\b|" + _option("only")),
    "script_x": Skip("`xit`, `xtest` or `xdescribe`", SCRIPT_EXT, r"(?<![\w$.])x(it|test|describe)\s*\("),
    "script_fails": Skip("A `fails`", SCRIPT_EXT, r"\.fails\b|" + _option("fails")),
    "script_early_exit": Skip(
        "A bare `return` or an exit as a test's first statement",
        SCRIPT_EXT,
        r"^\s*(return\s*;?\s*(\}.*)?$|if\b.*\breturn\s*;?\s*\}?\s*$|process\.exit\b)",
        first_statement=True,
    ),
    "python_skip": Skip("A `unittest` skip decorator", (".py",), r"@\s*(unittest\.)?(skip|skipIf|skipUnless|expectedFailure)\b"),
    "python_skip_test": Skip("`skipTest` or `SkipTest`", (".py",), r"\.skipTest\s*\(|\bSkipTest\b"),
    "pytest_skip": Skip("A `pytest` skip or `xfail`", (".py",), r"\bpytest\.(mark\.)?(skip|skipif|xfail)\b"),
    "python_early_exit": Skip(
        "A `return` or an exit as a test's first statement",
        (".py",),
        r"^\s*(return\b|if\b.*:\s*return\b|sys\.exit\b|os\._exit\b|raise\s+SystemExit\b)",
        first_statement=True,
    ),
}


_TRUTHY = {"true", "True", "!false", "not False"}
_FALSY = {"false", "False", "0", "None", "null", "undefined", '""', "''"}
_SAME_SIDES = {
    "assert_eq", "assert.equal", "assert.strictEqual", "assert.deepEqual", "assert.deepStrictEqual",
    "toBe", "toEqual", "toStrictEqual", "assertEqual", "assertEquals", "assertIs", "assertListEqual",
    "assertDictEqual", "assertTupleEqual", "assertSetEqual", "assertSequenceEqual", "assertMultiLineEqual",
    "assertCountEqual", "assertAlmostEqual", "assertGreaterEqual", "assertLessEqual",
}
_DISTINCT_SIDES = {"assert_ne", "assert.notEqual", "assert.notStrictEqual", "not.toBe", "not.toEqual", "assertNotEqual"}
_RUST_ASSERT = re.compile(r"(?:debug_)?(assert|assert_eq|assert_ne)!\s*\((.*)\)")
_SCRIPT_ASSERT = re.compile(r"(assert(?:\.\w+)?)\((.*)\)")
_EXPECT_CALL = re.compile(r"expect\((.*)\)\s*(;?)")
_EXPECT = re.compile(r"expect\((.*?)\)\.((?:not\.)?\w+)\((.*)\)")
_PYTHON_ASSERT = re.compile(r"(?:self\.)?(assert\w*)\((.*)\)|assert\s+(.*)")
_COMPARISON = re.compile(r"^(.+?)\s*(===|==|>=|<=)\s*(.+)$")
_NUMBER = re.compile(r"^-?\d+(\.\d+)?$")
_QUOTED = re.compile(r"""^(".*"|'.*'|`.*`)$""")


def _args(text: str) -> list[str]:
    """The arguments of a call, split at the commas outside brackets and strings."""
    args, depth, start = [], 0, 0
    bare = _STRING.sub(lambda string: "_" * len(string.group(0)), text)
    for index, char in enumerate(bare):
        depth += (char in "([{") - (char in ")]}")
        if char == "," and depth == 0:
            args.append(text[start:index].strip())
            start = index + 1
    return [*args, text[start:].strip()] if text.strip() else args


def _expects_nothing(line: str) -> bool:
    """Whether `line` is an `expect` call with no matcher, such as `expect(score());`. With no semicolon the
    matcher can be on the next line, so then only a literal subject counts."""
    match = _EXPECT_CALL.fullmatch(line.strip())
    if not match:
        return False
    subject, depth = _STRING.sub('""', match.group(1)), 0
    for char in subject:
        depth += (char == "(") - (char == ")")
        if depth < 0:
            return False
    return bool(match.group(2)) or _literal(match.group(1).strip())


def _bare(text: str) -> str:
    return re.sub(r"\s+", "", text)


def _literal(text: str) -> bool:
    return text in _TRUTHY | _FALSY or bool(_NUMBER.match(text) or _QUOTED.match(text))


def _truthy(text: str) -> bool:
    return text in _TRUTHY or (_literal(text) and text not in _FALSY and text not in ("0.0", "-0"))


def _holds(expression: str) -> bool:
    match = _COMPARISON.match(expression)
    return _truthy(expression) or bool(match and _bare(match.group(1)) == _bare(match.group(3)))


def _sides_never_fail(name: str, first: str, second: str | None) -> bool:
    if second is None:
        return False
    if name in _SAME_SIDES:
        return _bare(first) == _bare(second)
    return name in _DISTINCT_SIDES and _literal(first) and _literal(second) and _bare(first) != _bare(second)


def _expect_never_fails(subject: str, matcher: str, args: list[str]) -> bool:
    if matcher in _SAME_SIDES | _DISTINCT_SIDES:
        return _sides_never_fail(matcher, subject, args[0] if args else None)
    return {
        "toBeTruthy": _truthy(subject) or subject in ("[]", "{}"),
        "toBeFalsy": subject in _FALSY,
        "toBeNull": subject == "null",
        "toBeUndefined": subject == "undefined",
        "toBeDefined": _literal(subject) and subject != "undefined",
    }.get(matcher, False)


def never_fails(line: str, ext: str) -> bool:
    """Whether `line` is 1 assertion that holds whatever the code under test does."""
    text = line.strip().rstrip(";").strip()
    if ext == ".rs":
        match = _RUST_ASSERT.fullmatch(text)
        if not match:
            return False
        name, args = match.group(1), _args(match.group(2))
        return _holds(args[0]) if name == "assert" else _sides_never_fail(name, args[0], args[1] if len(args) > 1 else None)
    if ext in SCRIPT_EXT:
        expect = _EXPECT.fullmatch(text)
        if expect:
            return _expect_never_fails(expect.group(1).strip(), expect.group(2), _args(expect.group(3)))
        if _expects_nothing(line):
            return True
        match = _SCRIPT_ASSERT.fullmatch(text)
        if not match:
            return False
        name, args = match.group(1), _args(match.group(2))
        if name in ("assert", "assert.ok"):
            return _truthy(args[0]) or args[0] in ("[]", "{}")
        return _sides_never_fail(name, args[0], args[1] if len(args) > 1 else None)
    if ext == ".py":
        match = _PYTHON_ASSERT.fullmatch(text)
        if not match:
            return False
        if match.group(3) is not None:
            return _holds(_args(match.group(3))[0])
        name, args = match.group(1), _args(match.group(2))
        second = args[1] if len(args) > 1 else None
        return {
            "assertTrue": _truthy(args[0]),
            "assertFalse": args[0] in _FALSY,
            "assertIsNone": args[0] == "None",
            "assertIsNotNone": _literal(args[0]) and args[0] != "None",
        }.get(name, _sides_never_fail(name, args[0], second))
    return False


@dataclass
class FileChange:
    path: str
    deleted: bool = False
    renamed: bool = False
    added: list[str] = field(default_factory=list)
    removed: list[str] = field(default_factory=list)
    before: list[str] = field(default_factory=list)
    after: list[str] = field(default_factory=list)
    after_added: list[bool] = field(default_factory=list)
    after_numbers: list[int] = field(default_factory=list)


def _is_code_file(path: str) -> bool:
    ext = os.path.splitext(path)[1]
    return ext in tdd_gate.CODE_EXT or (path.startswith("crates/") and ext in CRATE_EXT)


def is_test(path: str) -> bool:
    return tdd_gate.is_test(os.path.basename(path)) or (tdd_gate.is_test(path) and _is_code_file(path))


def _header_path(line: str) -> str:
    """The path of `diff --git a/<path> b/<path>`, or "" for a rename, whose `rename to` line names it."""
    rest = line[len(_HEADER) :]
    half = (len(rest) - len(" b/")) // 2
    return rest[:half] if rest == f"{rest[:half]} b/{rest[:half]}" else ""


def parse(diff: str) -> list[FileChange]:
    """Each file of a `git diff`, with its added, removed and resulting lines."""
    changes: list[FileChange] = []
    headers: list[str] = []
    in_hunk = False
    number = 0
    for line in diff.splitlines():
        if line.startswith("diff --git "):
            if not line.startswith(_HEADER):
                raise ValueError(f"tdd_check.py cannot read this diff header: {line}")
            changes.append(FileChange(_header_path(line)))
            headers.append(line)
            in_hunk = False
        elif not in_hunk:
            if line.startswith("deleted file mode"):
                changes[-1].deleted = True
            if line.startswith(_RENAMED):
                changes[-1].path = line[len(_RENAMED) :]
                changes[-1].renamed = True
            in_hunk = line.startswith("@@")
            if in_hunk:
                number = int(_HUNK.match(line).group(2))
        elif line.startswith("+"):
            changes[-1].added.append(line[1:])
            _keep(changes[-1], line[1:], True, number)
            number += 1
        elif line.startswith("-"):
            changes[-1].removed.append(line[1:])
            changes[-1].before.append(line[1:])
        elif line.startswith(" ") or line == "":
            changes[-1].before.append(line[1:])
            _keep(changes[-1], line[1:], False, number)
            number += 1
    for change, header in zip(changes, headers):
        if not change.path:
            raise ValueError(f"tdd_check.py cannot read this diff header: {header}")
    return changes


def _keep(change: FileChange, line: str, added: bool, number: int) -> None:
    change.after.append(line)
    change.after_added.append(added)
    change.after_numbers.append(number)


def _starts_test(ext: str, line: str) -> bool:
    return bool(_TEST[ext].search(code_only(line, ext)))


def _count_tests(ext: str, lines: list[str]) -> int:
    return sum(1 for line in lines if _starts_test(ext, line)) if ext in _TEST else 0


def _assertions(ext: str, lines: list[str]) -> list[str]:
    return [line for line in lines if _ASSERTION[ext].search(code_only(line, ext)) and not _IMPORT.match(line)]


def _can_fail(ext: str, lines: list[str]) -> int:
    return sum(1 for line in _assertions(ext, lines) if not never_fails(line, ext))


def _skip_spaces(text: str, start: int) -> int:
    return len(text) - len(text[start:].lstrip())


def _after_brackets(code: str, start: int) -> int:
    """The index after the bracket that closes the one at `start`. The `>` of a `=>` closes no type."""
    opens, closes = ("<", ">") if code.startswith("<", start) else ("([{", ")]}")
    depth = 0
    for index in range(start, len(code)):
        depth += (code[index] in opens) - (code[index] in closes and code[index - 1 : index + 1] != "=>")
        if depth == 0:
            return index + 1
    return len(code)


def _title_bracket(text: str, code: str, start: int) -> int:
    """The index of the bracket that holds the title of a `test.each`, whose type or table starts at `start`."""
    start = _skip_spaces(text, start)
    if code.startswith("<", start):
        start = _skip_spaces(text, _after_brackets(code, start))
    template = _STRING.match(text, start)
    return _skip_spaces(text, template.end() if template else _after_brackets(code, start))


@dataclass(frozen=True)
class ScriptTest:
    """A `test` or `it` call by the line that it starts on. A title that is no string is None."""

    line: int
    has_table: bool
    title: str | None


def _script_tests(ext: str, lines: list[str]) -> list[ScriptTest]:
    text = "\n".join(lines)
    code = code_only(text, ext)
    tests = []
    for test in _TEST[ext].finditer(code):
        has_table = test.group(2).startswith(".each")
        bracket = _title_bracket(text, code, test.start(2) + len(".each")) if has_table else test.end() - 1
        title = _SCRIPT_TITLE.match(text, bracket)
        call = "" if has_table else f"{test.group(1)}("
        tests.append(ScriptTest(text.count("\n", 0, test.start()), has_table, f"{call}{title.group(1)}" if title else None))
    return tests


def _titles(ext: str, lines: list[str]) -> dict[int, str | None]:
    """The title of each test by its line, and None at the line of a function that is no test."""
    if ext in SCRIPT_EXT:
        return {test.line: test.title for test in _script_tests(ext, lines)}
    titles: dict[int, str | None] = {}
    marked = False
    for number, line in enumerate(lines):
        marked = marked or _starts_test(ext, line)
        found = _TITLE[ext].search(line)
        if found:
            titles[number], marked = found.group(0) if marked else None, False
    return titles


def _asserting(ext: str, lines: list[str]) -> dict[str, int]:
    """Each test in a file by its title, with how many of its lines hold an assertion that can fail."""
    tests: dict[str, int] = {}
    titles = _titles(ext, lines)
    title = None
    for number, line in enumerate(lines):
        title = titles.get(number, title)
        if title:
            tests[title] = tests.get(title, 0) + _can_fail(ext, [line])
    return tests


def _unread_titles(change: FileChange) -> list[str]:
    ext = os.path.splitext(change.path)[1]
    tests = _script_tests(ext, change.after) if ext in SCRIPT_EXT else []
    return [
        f"{change.path}:{change.after_numbers[test.line]}: {TITLE_RULE}" for test in tests if test.has_table and test.title is None
    ]


def _emptied(change: FileChange) -> list[str]:
    ext = os.path.splitext(change.path)[1]
    if ext not in _TEST:
        return []
    after = _asserting(ext, change.after)
    return [
        f"{change.path}: `{title}` had an assertion that can fail, and now has none"
        for title, count in _asserting(ext, change.before).items()
        if count and after.get(title) == 0
    ]


def _assertions_lost(change: FileChange) -> int:
    ext = os.path.splitext(change.path)[1]
    return _can_fail(ext, change.removed) - _can_fail(ext, change.added) if ext in _TEST else 0


def _why_not_a_test_change(change: FileChange, removed: Counter[str]) -> str | None:
    ext = os.path.splitext(change.path)[1]
    code = [line for line in change.added if line.strip() and not _IMPORT.match(line)]
    real = [line.strip() for line in code if not never_fails(line, ext)]
    new = [line for line in real if not _take(removed, line)]
    if not new:
        if real:
            return "it only adds lines that the change removes elsewhere"
        if code:
            return "its only new lines are assertions that can never fail"
        return "it renames a test file and adds no line to it" if change.renamed else "it adds no line of code"
    if ext not in _TEST:
        return f"the check reads no tests in {ext} files"
    if not _count_tests(ext, change.after):
        return "it has no test in it"
    if _can_fail(ext, change.removed) > _can_fail(ext, change.added):
        return "it removes more assertions than it adds"
    if _assertions(ext, change.added) and not _can_fail(ext, change.added):
        return "its only new assertions can never fail"
    return None


def _take(removed: Counter[str], line: str) -> bool:
    if removed[line] <= 0:
        return False
    removed[line] -= 1
    return True


def _tests_lost(change: FileChange) -> int:
    ext = os.path.splitext(change.path)[1]
    return _count_tests(ext, change.removed) - _count_tests(ext, change.added)


def _first_statement(lines: list[str], marker: int, ext: str) -> tuple[int, str] | None:
    """The index and text of the first statement of the test whose marker is at `marker`."""
    for opener in range(marker, len(lines)):
        bare = _blank_strings(lines[opener])
        if ext == ".py" and bare.rstrip().endswith(":"):
            break
        if ext != ".py" and "{" in bare:
            rest = bare[bare.index("{") + 1 :]
            if rest.strip():
                return opener, rest
            break
    else:
        return None
    docstring = None
    for index in range(opener + 1, len(lines)):
        text = lines[index].strip()
        if docstring:
            docstring = None if docstring in text else docstring
            continue
        if not text or text.startswith(("//", "#")):
            continue
        if ext == ".py" and text[:3] in ('"""', "'''"):
            docstring = None if text.count(text[:3]) > 1 else text[:3]
            continue
        return index, lines[index]
    return None


def _skips(change: FileChange, allowed: Sequence[dict[str, str]]) -> list[str]:
    ext = os.path.splitext(change.path)[1]
    kept = {entry["line"].strip() for entry in allowed if entry["path"] == change.path and entry["reason"].strip()}
    found: list[tuple[int, Skip]] = []
    for skip in (skip for skip in SKIPS.values() if ext in skip.exts):
        if skip.first_statement:
            for marker, line in enumerate(change.after):
                first = _starts_test(ext, line) and _first_statement(change.after, marker, ext)
                if first and change.after_added[first[0]] and skip.finds(first[1]):
                    found.append((first[0], skip))
        else:
            found += [(i, skip) for i, added in enumerate(change.after_added) if added and skip.finds(change.after[i])]
    return [
        f"{change.path}:{change.after_numbers[i]}: {skip.label} switches a test off. {SKIP_RULE}"
        for i, skip in sorted(found, key=lambda item: item[0])
        if change.after[i].strip() not in kept
    ]


def allowed_skips() -> list[dict[str, str]]:
    with open(SKIP_LIST, "rb") as handle:
        return tomllib.load(handle)["skips"]


def check(diff: str, allowed: Sequence[dict[str, str]] = ()) -> list[str]:
    changes = parse(diff)
    code = [c for c in changes if _is_code_file(c.path) and not is_test(c.path)]
    tests = [c for c in changes if is_test(c.path)]
    problems: list[str] = []
    untested = [c.path for c in code if not c.deleted]
    removed = Counter(line.strip() for c in changes for line in c.removed if line.strip())
    reasons = {t.path: _why_not_a_test_change(t, removed) for t in tests}
    if untested and all(reasons.values()):
        problems += [f"{path}: changes code, and no change to a test comes with it" for path in untested]
        problems += [f"{path}: does not count as a test change, because {why}" for path, why in reasons.items()]
    for verb, noun, count in (("deletes", "test", _tests_lost), ("removes", "assertion", _assertions_lost)):
        lost = sum(count(t) for t in tests)
        if not code and lost > 0:
            losers = ", ".join(t.path for t in tests if count(t) > 0)
            problems.append(f"The change {verb} {lost} {noun}{'s' if lost > 1 else ''} and changes no code: {losers}")
            break
    if not problems:
        problems = [problem for test in tests for problem in _emptied(test)]
    problems += [problem for test in tests for problem in _unread_titles(test)]
    for change in changes:
        if _is_code_file(change.path) and not change.deleted:
            problems += _skips(change, allowed)
    return problems


def whole_file_diff(revisions: str) -> str:
    """The `git diff` of a range that `parse` reads, with each changed file whole."""
    return subprocess.run(
        [
            "git", "-c", "core.quotePath=false", "diff", "--find-renames", "--unified=1000000000", "--no-color", "--no-ext-diff",
            "--src-prefix=a/", "--dst-prefix=b/", revisions,
        ],
        check=True, capture_output=True, text=True, encoding="utf-8", errors="replace",
    ).stdout


def main() -> int:
    problems = check(whole_file_diff(sys.argv[1]), allowed_skips())
    print("\n".join(problems))
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
