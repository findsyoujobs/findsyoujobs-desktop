"""Tests for .github/scripts/reach_check.py. Run: python3 -m unittest discover .github/scripts

These tests read text and run no Rust or TypeScript. The proof that the check sees a real dead assertion is
reach_cases/, which each run of the check in CI builds and runs beside the changed tests.
"""

import dataclasses
import json
import os
import subprocess
import tempfile
import unittest
from unittest import mock

import reach_check
from reach_check import LANGUAGES, Spot, check, dead_lines, mark

RUST, UI = LANGUAGES["rust"], LANGUAGES["ui"]
SPELLINGS = {
    "rust": ["if false", "if 1 == 2", "return;", "break;", "for name in NONE"],
    "ui": ["if (false)", "if (1 === 2)", "return;", "break;", "for (const name of [])", "test.skip("],
}


class Marking(unittest.TestCase):
    def test_each_rust_assertion_gets_its_number_and_the_rest_of_the_file_stays(self):
        text = (
            "fn a() {\n"
            '    assert_eq!(b, "assert!(c)"); // assert!(d)\n'
            "    match e {\n"
            "        Some(f) => std::assert![f],\n"
            "    }\n"
            "}\n"
        )
        marked, lines = mark(text, ".rs", 3, 7, "/marks")
        self.assertEqual(lines, [2, 4])
        self.assertTrue(
            marked.startswith(
                "fn a() {\n"
                '    crate::reached_3!(7, assert_eq, b, "assert!(c)"); // assert!(d)\n'
                "    match e {\n"
                "        Some(f) => crate::reached_3![8, std::assert, f],\n"
                "    }\n"
                "}\n"
            ),
            marked,
        )
        self.assertIn("macro_rules! reached_3", marked)
        self.assertIn('"/marks/ran/"', marked)

    def test_each_typescript_assertion_gets_its_number_and_the_rest_of_the_file_stays(self):
        text = (
            'import { assert, expect, test } from "vitest";\n'
            'test("expect(a)", async () => {\n'
            "  await expect(b).resolves.toBe(1); // expect(c)\n"
            "  assert.equal(d, 1);\n"
            "  spy.expect(e);\n"
            "});\n"
        )
        marked, lines = mark(text, ".ts", 0, 5, "/marks")
        self.assertEqual(lines, [3, 4])
        self.assertTrue(
            marked.startswith(
                'import { assert, expect, test } from "vitest";\n'
                'test("expect(a)", async () => {\n'
                "  await reached(5, expect)(b).resolves.toBe(1); // expect(c)\n"
                "  reached(6, assert).equal(d, 1);\n"
                "  spy.expect(e);\n"
                "});\n"
            ),
            marked,
        )
        self.assertIn("function reached(", marked)

    def test_product_code_above_a_rust_test_module_is_not_marked(self):
        text = "fn a() {\n    assert!(b);\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn c() {\n        assert!(d);\n    }\n}\n"
        self.assertEqual(mark(text, ".rs", 0, 0, "/marks", product=True)[1], [9])

    def test_product_code_with_no_test_module_has_nothing_to_mark(self):
        self.assertEqual(mark("fn a() {\n    assert!(b);\n}\n", ".rs", 0, 0, "/marks", product=True)[1], [])


class Verdict(unittest.TestCase):
    SPOTS = [Spot("a.rs", 4), Spot("a.rs", 9), Spot("b.rs", 2)]

    def test_an_assertion_that_was_built_and_never_ran_is_dead(self):
        self.assertEqual(dead_lines(self.SPOTS, built={0, 1, 2}, ran={0, 2}), [Spot("a.rs", 9)])

    def test_an_assertion_of_another_operating_system_is_not_dead(self):
        self.assertEqual(dead_lines(self.SPOTS, built={0, 2}, ran={0, 2}), [])


class TheCaseFiles(unittest.TestCase):
    def test_each_case_file_marks_a_dead_assertion_under_each_spelling(self):
        for name, language in LANGUAGES.items():
            with open(language.case, encoding="utf-8") as handle:
                text = handle.read()
            for spelling in SPELLINGS[name]:
                with self.subTest(language=name, spelling=spelling):
                    after = text[text.index(spelling) :]
                    self.assertIn(reach_check.NEVER_RUNS, after[: after.index("\n}")])

    def test_each_case_file_has_an_assertion_that_runs(self):
        for name, language in LANGUAGES.items():
            with self.subTest(language=name), open(language.case, encoding="utf-8") as handle:
                text = handle.read()
                lines = mark(text, os.path.splitext(language.seat)[1], 0, 0, "/marks")[1]
                self.assertGreater(len(lines), text.count(reach_check.NEVER_RUNS))


class ARun(unittest.TestCase):
    """A run in a small git repo, with a shell command in place of the test runner."""

    TEST = "crates/core/tests/a.rs"
    TEXT = "#[test]\nfn a() {\n    assert!(b);\n}\n"

    def repo(self) -> str:
        root = tempfile.mkdtemp()
        os.makedirs(os.path.join(root, "crates/core/tests"))
        git = ["git", "-C", root, "-c", "user.email=a@b", "-c", "user.name=a"]
        subprocess.run([*git, "init", "-q"], check=True)
        subprocess.run([*git, "commit", "-q", "--allow-empty", "-m", "base"], check=True)
        with open(os.path.join(root, self.TEST), "w", encoding="utf-8") as handle:
            handle.write(self.TEXT)
        subprocess.run([*git, "add", "-A"], check=True)
        subprocess.run([*git, "commit", "-q", "-m", "change"], check=True)
        return root

    def run_with(self, script: str) -> tuple[str, list[str]]:
        """The repo, and the problems of a run whose tests are `script`, with the marks folder as `$1`."""
        root = self.repo()
        language = dataclasses.replace(
            RUST, command=lambda root, paths, folder: ["sh", "-c", script, "sh", folder], built=lambda root, folder, count: set(range(count))
        )
        problems = check(root, "HEAD~1", language)
        self.assertEqual(os.listdir(os.path.join(root, "crates/core/tests")), ["a.rs"])
        with open(os.path.join(root, self.TEST), encoding="utf-8") as handle:
            self.assertEqual(handle.read(), self.TEXT)
        return root, problems

    def live(self) -> str:
        """The numbers of the case file's assertions that run. The changed test's only assertion is number 0."""
        with open(RUST.case, encoding="utf-8") as handle:
            text = handle.read()
        rows = text.splitlines()
        lines = mark(text, ".rs", 1, 1, "/marks")[1]
        return " ".join(str(number) for number, line in enumerate(lines, 1) if reach_check.NEVER_RUNS not in rows[line - 1])

    def test_a_changed_test_whose_assertion_never_ran_fails(self):
        _, problems = self.run_with(f'for n in {self.live()}; do : > "$1/ran/$n"; done')
        self.assertEqual(len(problems), 1)
        self.assertTrue(problems[0].startswith("crates/core/tests/a.rs:3: this assertion never ran"), problems)

    def test_a_changed_test_whose_assertion_ran_passes(self):
        _, problems = self.run_with(f'for n in 0 {self.live()}; do : > "$1/ran/$n"; done')
        self.assertEqual(problems, [])

    def test_a_test_that_changed_on_the_base_since_the_branch_left_it_is_not_read(self):
        root = self.repo()
        git = ["git", "-C", root, "-c", "user.email=a@b", "-c", "user.name=a"]
        subprocess.run([*git, "checkout", "-q", "-b", "branch"], check=True)
        subprocess.run([*git, "commit", "-q", "--allow-empty", "-m", "the branch's own change"], check=True)
        subprocess.run([*git, "checkout", "-q", "-b", "build", "HEAD~1"], check=True)
        with open(os.path.join(root, self.TEST), "a", encoding="utf-8") as handle:
            handle.write("fn b() {}\n")
        subprocess.run([*git, "commit", "-q", "-a", "-m", "the base moves on"], check=True)
        subprocess.run([*git, "checkout", "-q", "branch"], check=True)
        self.assertEqual(reach_check._changed(root, "build"), [])

    def test_a_run_that_calls_a_dead_case_alive_fails(self):
        _, problems = self.run_with('for n in $(seq 0 40); do : > "$1/ran/$n"; done')
        self.assertEqual(len(problems), 1)
        self.assertIn("the check does not work here", problems[0])

    def test_a_run_whose_marks_never_reach_the_disk_fails(self):
        _, problems = self.run_with("true")
        self.assertIn("the check does not work here", problems[0])

    def test_tests_that_fail_with_the_marks_in_them_fail_with_their_output(self):
        _, problems = self.run_with("echo broken build; false")
        self.assertEqual(len(problems), 1)
        self.assertIn("broken build", problems[0])


class Programs(unittest.TestCase):
    """The command for the Rust tests, with a shell script in place of cargo."""

    def test_nextest_runs_only_the_test_programs_that_hold_a_mark(self):
        with tempfile.TemporaryDirectory() as root:
            crates = [{"manifest_path": f"{root}/crates/{name}/Cargo.toml", "name": f"our-{name}"} for name in ("core", "cdp")]
            built = {f"our-core::{name}": {"binary-path": f"{root}/{name}-1a"} for name in ("scan", "mail", "apply")}
            files = {
                "metadata": json.dumps({"packages": crates}),
                "nextest": json.dumps({"rust-binaries": built}),
                "cargo": '#!/bin/sh\nexec /bin/cat "${0%/*}/$1"\n',
                "apply-1a.d": "apply.rs /marks/built/4\n",
                "mail-1a.d": "mail.rs /marks.rs\n",
                "scan-1a.d": "scan.rs /marks/built/19\n",
            }
            for name, text in files.items():
                with open(os.path.join(root, name), "w", encoding="utf-8") as handle:
                    handle.write(text)
            os.chmod(os.path.join(root, "cargo"), 0o755)
            with mock.patch.dict(os.environ, PATH=root):
                command = RUST.command(root, ["crates/core/tests/apply.rs", "crates/core/tests/scan/main.rs"], "/marks")
        programs = "binary_id(=our-core::apply) + binary_id(=our-core::scan)"
        self.assertEqual(command, ["cargo", "nextest", "run", "-p", "our-core", "-E", programs])

    def test_a_machine_without_nextest_is_told_so_in_1_line(self):
        with tempfile.TemporaryDirectory() as root:
            cargo = os.path.join(root, "cargo")
            with open(cargo, "w", encoding="utf-8") as handle:
                handle.write('#!/bin/sh\n[ "$1" = metadata ] && echo \'{"packages": []}\' && exit\nexit 101\n')
            os.chmod(cargo, 0o755)
            with mock.patch.dict(os.environ, PATH=root), self.assertRaisesRegex(SystemExit, r"\ANo cargo-nextest here\. .+\Z"):
                RUST.command(root, ["crates/core/tests/apply.rs"], "/marks")


class ChangedFiles(unittest.TestCase):
    def test_only_the_tests_of_the_language_are_read(self):
        paths = [
            "crates/core/tests/a.rs",
            "crates/core/src/app.rs",
            "ui/src/App.tsx",
            "ui/src/App.test.tsx",
            "ui/index.html",
            "lint/cases/rust/src/b.rs",
            ".github/scripts/test_c.py",
        ]
        self.assertEqual([p for p in paths if RUST.reads(p)], ["crates/core/tests/a.rs", "crates/core/src/app.rs"])
        self.assertEqual([p for p in paths if UI.reads(p)], ["ui/src/App.test.tsx"])


if __name__ == "__main__":
    unittest.main()
