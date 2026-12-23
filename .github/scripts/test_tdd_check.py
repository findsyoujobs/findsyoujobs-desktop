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
