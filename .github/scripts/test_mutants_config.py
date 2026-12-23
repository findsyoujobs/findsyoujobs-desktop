"""Tests for .cargo/mutants.toml, the cargo-mutants config. Run: python3 -m unittest discover .github/scripts

Each exclusion sits on a line of its own as a literal string, with its reason after `#`.
cargo-mutants refuses keys it does not know, so the reason can't be a field.

No exclusion may hide a file that ships in the app or a file a P property covers.
A file ships when git tracks it under `crates/` outside a `tests` folder. A P property
covers each product file its seeded defects in `verify/seeds/` change, because a seed
is a defect in that file the property must catch (coding-agent/docs/verify.md, section 5,
rule 5). `verify/**` stays excludable: it holds the Kani proofs, which `cargo test` does
not build, so each of its mutants would survive.

The glob match here takes `*` across folders and a glob with no slash as any part of a
path, so it can call a glob hiding when cargo-mutants would not. It never misses one.
"""

import fnmatch
import glob
import os
import re
import subprocess
import tomllib
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
CONFIG = os.path.join(REPO, ".cargo", "mutants.toml")
CI = os.path.join(REPO, ".github", "workflows", "ci.yml")
EXCLUSIONS = ("exclude_globs", "exclude_re")
KNOWN_KEYS = {"exclude_globs", "error_values"}
_EXPLAINED = re.compile(r"^\s*'([^']*)',?\s*#\s*\S")
_SEEDED = re.compile(r"^\+\+\+ b/(\S+)$", re.M)
_SKIP_ATTRIBUTE = re.compile(r"\bmutants::skip\b")
_CI_EXCLUDE = re.compile(r"cargo mutants\b.*\s(-e|--exclude|-E|--exclude-re|-F|--re|-f|--file)(\s|=)")


def unexplained(text: str) -> list[str]:
    """Each exclusion in `text` with no line of its own that gives its reason."""
    config = tomllib.loads(text)
    explained = {match.group(1) for match in map(_EXPLAINED.match, text.splitlines()) if match}
    return [value for key in EXCLUSIONS for value in config.get(key, []) if value not in explained]


def shipped() -> list[str]:
    files = subprocess.run(["git", "-C", REPO, "ls-files", "crates"], check=True, capture_output=True, text=True).stdout
    return [path for path in files.splitlines() if "tests" not in path.split("/")[:-1]]


def covered() -> list[str]:
    paths = set()
    for seed in glob.glob(os.path.join(REPO, "verify", "seeds", "*.patch")):
        with open(seed, encoding="utf-8") as handle:
            paths.update(_SEEDED.findall(handle.read()))
    return sorted(paths)


def hides(pattern: str, path: str) -> bool:
    parts = path.split("/")
    if "/" not in pattern.strip("/"):
        return any(fnmatch.fnmatchcase(part, pattern.strip("/")) for part in parts)
    prefixes = ["/".join(parts[:end]) for end in range(1, len(parts) + 1)]
    return any(fnmatch.fnmatchcase(prefix, pattern.rstrip("/")) for prefix in prefixes)


def refused(text: str, shipped_files: list[str], covered_files: list[str]) -> list[str]:
    """Each key or exclusion in the config `text` that can hide a shipped or a covered file from mutation."""
    config = tomllib.loads(text)
    problems = [f"{key}: a key this test does not know, so it may hide mutants" for key in config if key not in KNOWN_KEYS]
    for pattern in config.get("exclude_globs", []):
        for path in covered_files:
            if hides(pattern, path):
                problems.append(f"{pattern}: hides {path}, which a P property covers")
        for path in shipped_files:
            if path not in covered_files and hides(pattern, path):
                problems.append(f"{pattern}: hides {path}, which ships in the app")
    return problems


def skipped(files: dict[str, str]) -> list[str]:
    """Each file whose text marks a function `#[mutants::skip]`."""
    return [path for path, text in files.items() if _SKIP_ATTRIBUTE.search(text)]


class Exclusions(unittest.TestCase):
    def test_every_exclusion_in_the_config_gives_its_reason(self):
        with open(CONFIG, encoding="utf-8") as handle:
            self.assertEqual(unexplained(handle.read()), [])

    def test_an_exclusion_with_no_reason_is_reported(self):
        text = "exclude_re = [\n    'replace run',\n    'replace main', # only the window shows it\n]\n"
        self.assertEqual(unexplained(text), ["replace run"])

    def test_2_exclusions_on_1_line_are_reported(self):
        text = "exclude_globs = ['a/**', 'b/**'] # 1 reason for 2\n"
        self.assertEqual(unexplained(text), ["a/**", "b/**"])

    def test_an_empty_reason_is_reported(self):
        text = "exclude_globs = [\n    'a/**', #\n]\n"
        self.assertEqual(unexplained(text), ["a/**"])


class NothingThatShipsIsHidden(unittest.TestCase):
    """Grok's review of pull request 17, finding 2: `'crates/app/**'` with a reason hid `run` from mutation."""

    SHIPPED = ["crates/app/src/lib.rs", "crates/app/src/main.rs", "crates/core/src/dispatch.rs", "crates/core/src/lib.rs"]
    COVERED = ["crates/core/src/dispatch.rs"]

    def test_the_reviewers_crates_app_exclusion_is_refused(self):
        text = "exclude_globs = [\n    'crates/app/**', # the window needs a display\n]\n"
        self.assertEqual(
            refused(text, self.SHIPPED, self.COVERED),
            [
                "crates/app/**: hides crates/app/src/lib.rs, which ships in the app",
                "crates/app/**: hides crates/app/src/main.rs, which ships in the app",
            ],
        )

    def test_the_config_in_the_repo_hides_nothing_that_ships_or_that_a_p_property_covers(self):
        with open(CONFIG, encoding="utf-8") as handle:
            self.assertEqual(refused(handle.read(), shipped(), covered()), [])

    def test_the_repo_lists_shipped_and_covered_files(self):
        self.assertIn("crates/app/src/lib.rs", shipped())
        self.assertNotIn("crates/app/tests/start.rs", shipped())
        self.assertEqual(covered(), ["crates/core/src/dispatch.rs", "crates/core/src/link.rs"])

    def test_a_file_a_p_property_covers_is_refused_by_name(self):
        text = "exclude_globs = [\n    'dispatch.rs', # slow\n]\n"
        self.assertEqual(refused(text, self.SHIPPED, self.COVERED), ["dispatch.rs: hides crates/core/src/dispatch.rs, which a P property covers"])

    def test_a_glob_that_names_a_folder_hides_its_files(self):
        text = "exclude_globs = [\n    'crates/core', # slow\n]\n"
        self.assertEqual(len(refused(text, self.SHIPPED, self.COVERED)), 2)

    def test_the_proofs_and_the_lint_cases_stay_excludable(self):
        text = "exclude_globs = [\n    'lint/cases/**', # past mistakes\n    'verify/**', # Kani proofs\n]\n"
        self.assertEqual(refused(text, self.SHIPPED, self.COVERED), [])

    def test_a_key_that_hides_mutants_by_name_is_refused(self):
        for key, value in (("exclude_re", "['replace run']"), ("examine_globs", "['lint/**']"), ("examine_re", "['x']"), ("skip_calls", "['run']")):
            with self.subTest(key=key):
                self.assertEqual(
                    refused(f"{key} = {value}\n", self.SHIPPED, self.COVERED), [f"{key}: a key this test does not know, so it may hide mutants"]
                )

    def test_no_function_in_the_repo_is_marked_mutants_skip(self):
        files = {}
        for path in shipped() + covered():
            with open(os.path.join(REPO, path), encoding="utf-8", errors="replace") as handle:
                files[path] = handle.read()
        self.assertEqual(skipped(files), [])

    def test_a_mutants_skip_attribute_is_found(self):
        self.assertEqual(skipped({"crates/app/src/lib.rs": "#[mutants::skip]\npub fn run() {}\n", "a.rs": "fn a() {}\n"}), ["crates/app/src/lib.rs"])

    def test_the_ci_command_excludes_nothing(self):
        with open(CI, encoding="utf-8") as handle:
            commands = [line for line in handle if "cargo mutants" in line and "--version" not in line]
        self.assertTrue(commands)
        self.assertEqual([line.strip() for line in commands if _CI_EXCLUDE.search(line)], [])

    def test_an_exclusion_on_the_ci_command_is_found(self):
        self.assertTrue(_CI_EXCLUDE.search('cargo mutants --in-diff d -e "crates/app/**"'))
        self.assertFalse(_CI_EXCLUDE.search('cargo mutants --in-diff "$RUNNER_TEMP/rust.diff" --in-place --output "$RUNNER_TEMP"'))


if __name__ == "__main__":
    unittest.main()
