"""Tests for lint_cases.py. Run: python3 -m unittest discover .github/scripts"""

import json
import os
import re
import tomllib
import unittest

from lint_cases import B2_WAITS, CASES, REPO, WAITS, clippy_found, eslint_found, missing, silent_waits


class LintCases(unittest.TestCase):
    def test_every_case_file_exists(self):
        for path, _, _ in CASES:
            self.assertTrue(os.path.exists(os.path.join(REPO, path)), path)

    def test_every_case_names_a_ban(self):
        for _, rule, ban in CASES:
            self.assertRegex(ban, r"^B\d+$", rule)

    def test_every_ban_in_the_rule_table_has_a_case(self):
        with open(os.path.join(REPO, "coding-agent/agents/ci-and-merge.md"), encoding="utf-8") as handle:
            table = re.findall(r"^\| Ban (B\d+):", handle.read(), re.M)
        self.assertTrue(table)
        self.assertEqual(sorted(set(table) - {ban for _, _, ban in CASES}), [])

    def test_ban_b4_has_a_case_for_each_way_around_the_client(self):
        b4 = {path for path, _, ban in CASES if ban == "B4"}
        ways = {
            "lint/cases/ts/built_global_pr10.ts",
            "lint/cases/ts/glob_pr10.ts",
            "lint/cases/ts/import_spec_pr10.ts",
            "lint/cases/ts/node_modules_path_pr10.ts",
            "lint/cases/ts/locale_coverage_0a2e5f5.test.ts",
            "lint/cases/ts/require_pr10.ts",
            "lint/cases/ts/sidecar_764f6e2.ts",
            "lint/cases/ts/tauri_global_pr10.ts",
            "lint/cases/ts/uses_hide_pr10.ts",
        }
        self.assertEqual(sorted(ways - b4), [])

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

    def test_clippy_toml_bans_exactly_the_waits_the_check_asks_for(self):
        with open(os.path.join(REPO, "clippy.toml"), "rb") as handle:
            banned = [method["path"] for method in tomllib.load(handle)["disallowed-methods"]]
        self.assertEqual(banned, WAITS)

    def test_each_wait_must_fire_by_its_own_name(self):
        found = {(B2_WAITS, "clippy::disallowed_methods", "method `a::sleep`\n = note: ban B2: a wait")}
        self.assertEqual(silent_waits(["a::sleep"], found, "linux"), [])
        self.assertEqual(
            silent_waits(["a::sleep", "a::slepe", "a::sleep_until"], found, "linux"),
            ["a::slepe fired no ban B2", "a::sleep_until fired no ban B2"],
        )

    def test_a_wait_that_fires_another_ban_or_another_lint_fails(self):
        for rule, note in (("clippy::disallowed_methods", "ban B1: a swallowed error"), ("deprecated", "ban B2: a wait")):
            found = {(B2_WAITS, rule, f"method `a::sleep`\n = note: {note}")}
            self.assertEqual(len(silent_waits(["a::sleep"], found, "linux")), 1, rule)

    def test_a_wait_never_fires_under_the_name_of_a_re_export(self):
        message = "method `futures_util::future::pending`\n = note: ban B2: a wait"
        found = {(B2_WAITS, "clippy::disallowed_methods", message)}
        self.assertEqual(silent_waits(["futures::future::pending"], found, "linux"), ["futures::future::pending fired no ban B2"])

    def test_a_call_through_a_re_export_has_its_own_case(self):
        self.assertIn(("lint/cases/rust/src/b2_pending_reexport.rs", "clippy::disallowed_methods", "B2"), CASES)
        self.assertNotIn("futures::future::pending", WAITS)

    def test_the_old_waits_a_channel_s_timed_send_and_a_runtime_s_timed_shutdown_are_banned(self):
        for path in ("std::thread::sleep_ms", "std::thread::park_timeout_ms", "tokio::sync::mpsc::Sender::send_timeout", "tokio::runtime::Runtime::shutdown_timeout"):
            self.assertIn(path, WAITS)

    def test_a_wait_must_fire_in_b2_waits_and_not_in_another_case(self):
        found = {("lint/cases/rust/src/boot_grace_2685b00.rs", "clippy::disallowed_methods", "method `a::sleep`\n = note: ban B2: a wait")}
        self.assertEqual(silent_waits(["a::sleep"], found, "linux"), ["a::sleep fired no ban B2"])

    def test_a_wait_of_a_macos_crate_must_fire_only_on_macos(self):
        waits = ["dispatch2::DispatchQueue::after"]
        self.assertEqual([len(silent_waits(waits, set(), system)) for system in ("darwin", "linux", "win32")], [1, 0, 0])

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

    def test_a_constant_assertion_and_a_constant_condition_have_a_case_each(self):
        """Grok's second review of pull request 17: `assert!(true)` and `if false` each switched the name test off."""
        self.assertEqual({rule for _, rule, ban in CASES if ban == "B5"}, {"clippy::assertions_on_constants", "no-constant-condition"})


if __name__ == "__main__":
    unittest.main()
