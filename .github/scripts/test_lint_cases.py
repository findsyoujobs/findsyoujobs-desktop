"""Tests for lint_cases.py. Run: python3 -m unittest discover .github/scripts"""

import json
import os
import unittest

from lint_cases import CASES, REPO, clippy_found, eslint_found, missing


class LintCases(unittest.TestCase):
    def test_every_case_file_exists(self):
        for path, _, _ in CASES:
            self.assertTrue(os.path.exists(os.path.join(REPO, path)), path)

    def test_every_case_names_a_ban(self):
        for _, rule, ban in CASES:
            self.assertRegex(ban, r"^B\d+$", rule)

    def test_a_case_that_fires_its_ban_passes(self):
        found = {("lint/cases/ts/a.ts", "no-restricted-globals", "ban B2: a timer hides a race")}
        self.assertEqual(missing([("lint/cases/ts/a.ts", "no-restricted-globals", "B2")], found), [])

    def test_a_case_that_fires_nothing_fails(self):
        self.assertEqual(
            missing([("lint/cases/ts/a.ts", "no-restricted-globals", "B2")], set()),
            ["lint/cases/ts/a.ts: no-restricted-globals with ban B2 did not fire"],
        )

    def test_the_right_rule_with_another_ban_fails(self):
        found = {("lint/cases/ts/a.ts", "no-restricted-syntax", "ban B3: effect")}
        self.assertEqual(len(missing([("lint/cases/ts/a.ts", "no-restricted-syntax", "B1")], found)), 1)

    def test_a_built_in_lint_needs_only_to_fire(self):
        found = {("lint/cases/rust/src/a.rs", "clippy::let_underscore_must_use", "non-binding `let`")}
        self.assertEqual(missing([("lint/cases/rust/src/a.rs", "clippy::let_underscore_must_use", "B1")], found), [])

    def test_clippy_json_is_read(self):
        line = json.dumps({
            "reason": "compiler-message",
            "message": {
                "code": {"code": "clippy::disallowed_methods"},
                "rendered": "error: use of a disallowed method\n  = note: ban B2: a fixed wait",
                "spans": [{"file_name": "lint/cases/rust/src/a.rs", "is_primary": True}],
            },
        })
        self.assertEqual(
            clippy_found(line + "\n" + json.dumps({"reason": "build-finished"})),
            {("lint/cases/rust/src/a.rs", "clippy::disallowed_methods", "error: use of a disallowed method\n  = note: ban B2: a fixed wait")},
        )

    def test_eslint_json_is_read(self):
        report = json.dumps([{
            "filePath": os.path.join(REPO, "lint/cases/ts/a.ts"),
            "messages": [{"ruleId": "no-restricted-globals", "message": "ban B2: x"}],
        }])
        self.assertEqual(eslint_found(report), {("lint/cases/ts/a.ts", "no-restricted-globals", "ban B2: x")})


if __name__ == "__main__":
    unittest.main()
