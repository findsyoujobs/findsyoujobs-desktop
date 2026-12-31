#!/usr/bin/env python3
"""CI check: each assertion in a changed test file runs (AGENTS.md rule 7).

An assertion under `if false`, under `if 1 == 2`, after an early `return` or in
a loop that breaks first can't fail, and its test stays green whatever the code
does. A reader of the text can't list every such spelling, so this check runs
the tests. It rewrites each changed test file in place so that each assertion
first writes its own number to disk, runs the tests, puts the files back, and
fails each assertion whose number is missing.

Mutation testing does not catch this. cargo-mutants changes no string, so with
the app's name wrong and its assertion dead, no mutant survives.

Each run also tests the check itself. It puts a file from reach_cases/ among
the tests. Each line there that ends in `// never runs` holds a dead assertion.
If the run does not find exactly those lines, the check fails.

An assertion that is not built, such as one under `#[cfg(windows)]` on Linux, is
printed and does not fail. rustc's dep-info files say what was built.

What it cannot see: an assertion that runs and proves nothing, an assertion
whose failure the test catches, a `const` assertion, and Python's tests.

Run: python3 .github/scripts/reach_check.py <rust or ui> <base commit>
"""

from __future__ import annotations

import glob
import json
import os
import re
import subprocess
import sys
import tempfile
from collections.abc import Callable
from dataclasses import dataclass
from typing import NamedTuple

from tdd_check import SCRIPT_EXT, code_only, is_test

SCRIPTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(SCRIPTS))
CASES = os.path.join(SCRIPTS, "reach_cases")
NEVER_RUNS = "// never runs"

_RUST_ASSERTION = re.compile(r"((?:\w+::)*\w*assert\w*)!\s*([(\[{])")
_SCRIPT_ASSERTION = re.compile(r"(?<![.\w$])(expect|assert)(?=(?:\.\w+)?\s*[(<])")
_RUST_WRITER = "\n#[macro_export]\n" """macro_rules! reached_%(index)d {
    ($number:literal, $($name:ident)::+, $($rest:tt)*) => {{
        const _: &str = include_str!(concat!("%(folder)s/built/", $number));
        ::std::fs::write(concat!("%(folder)s/ran/", $number), "").unwrap();
        $($name)::+!($($rest)*)
    }};
}
"""
_SCRIPT_WRITER = """
import { writeFileSync as writeReached } from "node:fs";
function reached(number, assertion) {
  writeReached(`%(folder)s/ran/${number}`, "");
  return assertion;
}
"""


class Spot(NamedTuple):
    path: str
    line: int


def mark(text: str, ext: str, index: int, first: int, folder: str, product: bool = False) -> tuple[str, list[int]]:
    """`text` with each assertion writing its number to `folder`, counted from `first`, and the line of each.

    `index` keeps the Rust macros of 2 files in 1 crate apart. In a `product` file only the part from
    `#[cfg(test)]` on is tests.
    """
    bare = code_only(text, ext)
    start = bare.find("#[cfg(test)]") if product else 0
    pattern, writer = (_RUST_ASSERTION, _RUST_WRITER) if ext == ".rs" else (_SCRIPT_ASSERTION, _SCRIPT_WRITER)
    marked, lines, at = "", [], 0
    for found in pattern.finditer(bare):
        if not 0 <= start <= found.start():
            continue
        number, name = first + len(lines), found.group(1)
        lines.append(text.count("\n", 0, found.start()) + 1)
        call = f"crate::reached_{index}!{found.group(2)}{number}, {name}, " if ext == ".rs" else f"reached({number}, {name})"
        marked += text[at : found.start()] + call
        at = found.end()
    return marked + text[at:] + writer % {"index": index, "folder": folder}, lines


def dead_lines(spots: list[Spot], built: set[int], ran: set[int]) -> list[Spot]:
    return [spot for number, spot in enumerate(spots) if number in built and number not in ran]


def _cargo_metadata(root: str) -> dict:
    command = ["cargo", "metadata", "--no-deps", "--format-version", "1"]
    return json.loads(subprocess.run(command, cwd=root, check=True, stdout=subprocess.PIPE, text=True).stdout)


def _cargo_test(root: str, paths: list[str], folder: str) -> list[str]:
    """The run of each test program that holds a mark. The dep-info file of a program says so once it is built."""
    if subprocess.run(["cargo", "nextest", "--version"], capture_output=True).returncode:
        sys.exit("No cargo-nextest here. Install the version that .github/workflows/ci.yml names, then run this check again")
    crates = {os.path.dirname(package["manifest_path"]): package["name"] for package in _cargo_metadata(root)["packages"]}
    names = {crates[crate] for crate in crates for path in paths if os.path.join(root, path).startswith(f"{crate}/")}
    packages = [argument for name in sorted(names) for argument in ("-p", name)]
    listing = ["cargo", "nextest", "list", *packages, "--list-type", "binaries-only", "--message-format", "json"]
    built = json.loads(subprocess.run(listing, cwd=root, check=True, stdout=subprocess.PIPE, text=True).stdout)["rust-binaries"]
    marked = [name for name in sorted(built) if f"{folder}/built/" in _read(os.path.splitext(built[name]["binary-path"])[0] + ".d")]
    return ["cargo", "nextest", "run", *packages, "-E", " + ".join(f"binary_id(={name})" for name in marked)]


def _cargo_built(root: str, folder: str, count: int) -> set[int]:
    number = re.compile(re.escape(f"{folder}/built/") + r"(\d+)")
    built: set[int] = set()
    for path in glob.glob(os.path.join(_cargo_metadata(root)["target_directory"], "debug", "**", "*.d"), recursive=True):
        with open(path, encoding="utf-8") as handle:
            built.update(map(int, number.findall(handle.read())))
    return built


@dataclass(frozen=True)
class Language:
    """The tests of 1 toolchain. `seat` is where a run puts the case file, and `built` gives the numbers of the built assertions."""

    root: str
    exts: tuple[str, ...]
    case: str
    seat: str
    command: Callable[[str, list[str], str], list[str]]
    built: Callable[[str, str, int], set[int]]

    def reads(self, path: str) -> bool:
        return path.startswith(self.root) and path.endswith(self.exts) and (path.endswith(".rs") or is_test(path))


LANGUAGES = {
    "rust": Language(
        "crates/", (".rs",), os.path.join(CASES, "dead.rs.txt"), "crates/core/tests/reach_cases.rs", _cargo_test, _cargo_built
    ),
    "ui": Language(
        "ui/",
        SCRIPT_EXT,
        os.path.join(CASES, "dead.test.ts.txt"),
        "ui/src/reach_cases.test.ts",
        lambda root, paths, folder: ["pnpm", "exec", "vitest", "run", "--root", "ui"],
        lambda root, folder, count: set(range(count)),
    ),
}


def _changed(root: str, base: str) -> list[str]:
    command = ["git", "diff", "--name-only", "--diff-filter=d", "-z", f"{base}...HEAD"]
    return subprocess.run(command, cwd=root, check=True, stdout=subprocess.PIPE, text=True).stdout.split("\0")[:-1]


def _read(path: str) -> str:
    with open(path, encoding="utf-8", newline="") as handle:
        return handle.read()


def _write(path: str, text: str) -> None:
    with open(path, "w", encoding="utf-8", newline="") as handle:
        handle.write(text)


def check(root: str, base: str, language: Language) -> list[str]:
    root = os.path.realpath(root)
    originals = {path: _read(os.path.join(root, path)) for path in _changed(root, base) if language.reads(path)}
    case = _read(language.case)
    spots: list[Spot] = []
    with tempfile.TemporaryDirectory() as folder:
        os.mkdir(os.path.join(folder, "built"))
        os.mkdir(os.path.join(folder, "ran"))
        try:
            for index, (path, text) in enumerate([*originals.items(), (language.seat, case)]):
                marked, lines = mark(text, os.path.splitext(path)[1], index, len(spots), folder, product=not is_test(path))
                spots += [Spot(path, line) for line in lines]
                _write(os.path.join(root, path), marked)
            for number in range(len(spots)):
                _write(os.path.join(folder, "built", str(number)), "")
            command = language.command(root, [*originals, language.seat], folder)
            tests = subprocess.run(command, cwd=root, capture_output=True, text=True)
        finally:
            for path, text in originals.items():
                _write(os.path.join(root, path), text)
            os.remove(os.path.join(root, language.seat))
        if tests.returncode:
            return [f"The tests fail once each assertion writes its number:\n{tests.stdout}{tests.stderr}"]
        built = language.built(root, folder, len(spots))
        dead = dead_lines(spots, built, {int(number) for number in os.listdir(os.path.join(folder, "ran"))})
    expected = [line for line, text in enumerate(case.splitlines(), 1) if text.endswith(NEVER_RUNS)]
    found = [spot.line for spot in dead if spot.path == language.seat]
    if found != expected:
        return [f"{language.case}: the dead assertions are on lines {expected} and the run found {found}, so the check does not work here"]
    for number, spot in enumerate(spots):
        if number not in built and spot.path != language.seat:
            print(f"{spot.path}:{spot.line}: not built on this operating system, so not checked")
    return [
        f"{spot.path}:{spot.line}: this assertion never ran, so its test passes whatever the code does. Make it run"
        for spot in dead
        if spot.path != language.seat
    ]


def main() -> int:
    problems = check(REPO, sys.argv[2], LANGUAGES[sys.argv[1]])
    print("\n".join(problems))
    print(f"{len(problems)} dead assertion problem(s).")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
