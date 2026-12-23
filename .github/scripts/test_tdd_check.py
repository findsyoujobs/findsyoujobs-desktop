"""Tests for .github/scripts/tdd_check.py. Run: python3 -m unittest discover .github/scripts"""

import os
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(__file__))
untested = __import__("tdd_check").untested

SCRIPT = os.path.join(os.path.dirname(__file__), "tdd_check.py")


class Untested(unittest.TestCase):
    def test_code_with_no_test_change_is_reported(self):
        self.assertEqual(untested(["src/core/score.rs", "coding-agent/docs/design/README.md"]), ["src/core/score.rs"])

    def test_code_with_a_test_change_passes(self):
        self.assertEqual(untested(["src/core/score.rs", "src/core/score_test.rs"]), [])

    def test_docs_and_config_alone_pass(self):
        self.assertEqual(untested(["coding-agent/talk.md", "Cargo.toml"]), [])

    def test_no_folder_of_code_is_exempt(self):
        self.assertEqual(untested(["coding-agent/design/mockup-tools/prove.py"]),
                         ["coding-agent/design/mockup-tools/prove.py"])

    def test_an_empty_change_passes(self):
        self.assertEqual(untested([]), [])

    def test_a_readme_under_tests_is_not_a_test(self):
        self.assertEqual(untested(["tests/README.md", "crates/core/src/x.rs"]), ["crates/core/src/x.rs"])
        self.assertEqual(untested(["ui/__tests__/notes.txt", "ui/src/a.ts"]), ["ui/src/a.ts"])

    def test_a_fixture_under_tests_is_not_a_test(self):
        """The session hook counts any file under a tests folder as a test. CI counts only code there."""
        self.assertEqual(untested(["tests/fixture.json", "crates/core/src/x.rs"]), ["crates/core/src/x.rs"])

    def test_a_code_file_under_tests_is_a_test(self):
        self.assertEqual(untested(["crates/core/tests/apply.rs", "crates/core/src/x.rs"]), [])

    def test_sql_and_toml_under_crates_are_code(self):
        self.assertEqual(untested(["crates/core/migrations/0001.sql"]), ["crates/core/migrations/0001.sql"])
        self.assertEqual(untested(["crates/core/Cargo.toml"]), ["crates/core/Cargo.toml"])

    def test_root_cargo_and_clippy_toml_stay_ungated(self):
        self.assertEqual(untested(["Cargo.toml", "clippy.toml"]), [])

    def test_a_sql_fixture_under_a_crates_tests_folder_is_a_test(self):
        self.assertEqual(untested(["crates/core/tests/seed.sql", "crates/core/src/x.rs"]), [])


class Cli(unittest.TestCase):
    def _repo(self, files):
        root = tempfile.mkdtemp()
        git = lambda *a: subprocess.run(["git", "-C", root, *a], check=True, capture_output=True)
        git("init", "-q")
        git("-c", "user.email=a@b", "-c", "user.name=a", "commit", "-q", "--allow-empty", "-m", "base")
        for name in files:
            path = os.path.join(root, name)
            os.makedirs(os.path.dirname(path), exist_ok=True)
            open(path, "w").write("x\n")
        git("add", "-A")
        git("-c", "user.email=a@b", "-c", "user.name=a", "commit", "-q", "-m", "change")
        return root

    def _run(self, root):
        return subprocess.run([sys.executable, SCRIPT, "HEAD~1..HEAD"], cwd=root, capture_output=True, text=True)

    def test_cli_fails_and_names_the_file(self):
        result = self._run(self._repo(["app/main.ts"]))
        self.assertEqual(result.returncode, 1)
        self.assertIn("app/main.ts", result.stdout)

    def test_cli_passes_with_a_test(self):
        result = self._run(self._repo(["app/main.ts", "app/main.test.ts"]))
        self.assertEqual(result.returncode, 0, result.stdout)


if __name__ == "__main__":
    unittest.main()
