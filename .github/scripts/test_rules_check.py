"""Tests for rules_check.py. Run: python3 -m unittest discover .github/scripts"""

import os
import tempfile
import unittest

from rules_check import check

TABLE = (
    "# CI and merges\n\n## Rules and what enforces them\n\n"
    "| Rule | Enforced by |\n|---|---|\n"
    "| A code change carries a test | `.github/scripts/tdd_check.py` |\n"
    "| Ban B2: no timer as a wait | `clippy.toml`, `lint/eslint.bans.mjs` |\n\n"
    "## Stop and ask when\n"
)


class RulesCheck(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.root = self.dir.name
        for name in (".github/scripts/tdd_check.py", "clippy.toml", "lint/eslint.bans.mjs"):
            self.write(name, "x\n")
        self.write("coding-agent/agents/ci-and-merge.md", TABLE)

    def write(self, name, text):
        path = os.path.join(self.root, name)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as handle:
            handle.write(text)

    def test_every_enforcer_exists_passes(self):
        self.assertEqual(check(self.root), [])

    def test_a_missing_enforcer_fails(self):
        os.remove(os.path.join(self.root, "clippy.toml"))
        self.assertEqual(check(self.root), ["Rule 'Ban B2: no timer as a wait' names `clippy.toml`, which doesn't exist"])

    def test_a_rule_with_no_enforcer_fails(self):
        self.write("coding-agent/agents/ci-and-merge.md", TABLE.replace("| `.github/scripts/tdd_check.py` |", "| Judgment |"))
        self.assertEqual(
            check(self.root),
            [
                "Rule 'A code change carries a test' names no file that enforces it",
                "`.github/scripts/tdd_check.py` enforces no rule in the table",
            ],
        )

    def test_a_check_missing_from_the_table_fails(self):
        self.write(".claude/hooks/new_gate.py", "x\n")
        self.write(".claude/hooks/test_new_gate.py", "x\n")
        self.assertEqual(check(self.root), ["`.claude/hooks/new_gate.py` enforces no rule in the table"])

    def test_a_missing_table_fails_loud(self):
        self.write("coding-agent/agents/ci-and-merge.md", "# CI and merges\n")
        with self.assertRaises(ValueError):
            check(self.root)


if __name__ == "__main__":
    unittest.main()
