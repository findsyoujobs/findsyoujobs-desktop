"""Tests for crate_lints.py. Run: python3 -m unittest discover .github/scripts"""

import contextlib
import copy
import io
import os
import tempfile
import unittest

from crate_lints import REQUIRED_LINTS, check, main

PACKAGE = '[package]\nname = "{name}"\nversion = "0.1.0"\n'
WORKSPACE_LINTS = "\n[lints]\nworkspace = true\n"


def workspace_manifest(lints, members=("crates/*",)):
    lines = ["[workspace]", "members = [" + ", ".join(f'"{member}"' for member in members) + "]"]
    for table, levels in lints.items():
        lines += ["", f"[workspace.lints.{table}]"]
        lines += [f'{lint} = "{level}"' for lint, level in levels.items()]
    return "\n".join(lines) + "\n"


class ThisRepo(unittest.TestCase):
    def test_this_repo_passes_the_check_ci_runs(self):
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            code = main()
        self.assertEqual(code, 0, output.getvalue())


class CrateLints(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.root = self.dir.name
        self.workspace(workspace_manifest(REQUIRED_LINTS))

    def workspace(self, text):
        with open(os.path.join(self.root, "Cargo.toml"), "w", encoding="utf-8") as handle:
            handle.write(text)

    def crate(self, name, text):
        self.member(os.path.join("crates", name), text)

    def member(self, path, text):
        folder = os.path.join(self.root, path)
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, "Cargo.toml"), "w", encoding="utf-8") as handle:
            handle.write(text)

    def test_a_crate_with_the_workspace_lints_passes(self):
        self.crate("core", PACKAGE.format(name="core") + WORKSPACE_LINTS)
        self.assertEqual(check(self.root), [])

    def test_the_inline_form_passes(self):
        self.crate("core", "lints = { workspace = true }\n\n" + PACKAGE.format(name="core"))
        self.assertEqual(check(self.root), [])

    def test_a_crate_with_no_lints_table_fails(self):
        self.crate("app", PACKAGE.format(name="app"))
        self.assertEqual(check(self.root), ["crates/app/Cargo.toml lacks [lints] workspace = true"])

    def test_a_crate_with_lints_of_its_own_fails(self):
        self.crate("app", PACKAGE.format(name="app") + '\n[lints.rust]\nunsafe_code = "allow"\n')
        self.assertEqual(check(self.root), ["crates/app/Cargo.toml lacks [lints] workspace = true"])

    def test_workspace_false_fails(self):
        self.crate("app", PACKAGE.format(name="app") + "\n[lints]\nworkspace = false\n")
        self.assertEqual(check(self.root), ["crates/app/Cargo.toml lacks [lints] workspace = true"])

    def test_workspace_as_a_string_fails(self):
        self.crate("app", PACKAGE.format(name="app") + '\n[lints]\nworkspace = "true"\n')
        self.assertEqual(check(self.root), ["crates/app/Cargo.toml lacks [lints] workspace = true"])

    def test_only_the_crate_without_the_lints_is_named(self):
        self.crate("app", PACKAGE.format(name="app"))
        self.crate("core", PACKAGE.format(name="core") + WORKSPACE_LINTS)
        self.crate("store", PACKAGE.format(name="store"))
        self.assertEqual(
            check(self.root),
            [
                "crates/app/Cargo.toml lacks [lints] workspace = true",
                "crates/store/Cargo.toml lacks [lints] workspace = true",
            ],
        )

    def test_a_manifest_that_is_not_toml_fails_with_its_path(self):
        self.crate("app", "[lints\nworkspace = true\n")
        problems = check(self.root)
        self.assertEqual(len(problems), 1)
        self.assertTrue(problems[0].startswith("crates/app/Cargo.toml is not valid TOML: "), problems[0])

    def test_a_workspace_member_outside_crates_without_the_lints_fails(self):
        self.workspace(workspace_manifest(REQUIRED_LINTS, members=["crates/*", "verify"]))
        self.crate("core", PACKAGE.format(name="core") + WORKSPACE_LINTS)
        self.member("verify", PACKAGE.format(name="verify"))
        self.assertEqual(check(self.root), ["verify/Cargo.toml lacks [lints] workspace = true"])

    def test_a_workspace_member_outside_crates_with_the_lints_passes(self):
        self.workspace(workspace_manifest(REQUIRED_LINTS, members=["crates/*", "lint/cases/rust", "verify"]))
        self.crate("core", PACKAGE.format(name="core") + WORKSPACE_LINTS)
        self.member("lint/cases/rust", PACKAGE.format(name="lint-cases") + WORKSPACE_LINTS)
        self.member("verify", PACKAGE.format(name="verify") + WORKSPACE_LINTS)
        self.assertEqual(check(self.root), [])

    def test_a_member_glob_checks_each_crate_it_matches(self):
        self.workspace(workspace_manifest(REQUIRED_LINTS, members=["crates/*", "tools/*"]))
        self.crate("core", PACKAGE.format(name="core") + WORKSPACE_LINTS)
        self.member("tools/budget", PACKAGE.format(name="budget"))
        self.assertEqual(check(self.root), ["tools/budget/Cargo.toml lacks [lints] workspace = true"])

    def test_no_crate_at_all_fails(self):
        self.assertEqual(check(self.root), ["No crate under crates/ has a Cargo.toml"])

    def test_each_required_workspace_lint_that_is_missing_fails(self):
        self.crate("core", PACKAGE.format(name="core") + WORKSPACE_LINTS)
        for table, levels in REQUIRED_LINTS.items():
            for lint, level in levels.items():
                with self.subTest(lint=lint):
                    lints = copy.deepcopy(REQUIRED_LINTS)
                    del lints[table][lint]
                    self.workspace(workspace_manifest(lints))
                    self.assertEqual(
                        check(self.root), [f'Cargo.toml [workspace.lints.{table}] lacks {lint} = "{level}"']
                    )

    def test_a_workspace_lint_at_a_weaker_level_fails(self):
        self.crate("core", PACKAGE.format(name="core") + WORKSPACE_LINTS)
        lints = copy.deepcopy(REQUIRED_LINTS)
        lints["rust"]["unsafe_code"] = "deny"
        lints["clippy"]["unwrap_used"] = "warn"
        self.workspace(workspace_manifest(lints))
        self.assertEqual(
            check(self.root),
            [
                'Cargo.toml [workspace.lints.rust] lacks unsafe_code = "forbid"',
                'Cargo.toml [workspace.lints.clippy] lacks unwrap_used = "deny"',
            ],
        )

    def test_a_workspace_with_no_lints_table_fails_on_every_required_lint(self):
        self.crate("core", PACKAGE.format(name="core") + WORKSPACE_LINTS)
        self.workspace('[workspace]\nmembers = ["crates/*"]\n')
        self.assertEqual(len(check(self.root)), sum(len(levels) for levels in REQUIRED_LINTS.values()))

    def test_a_workspace_manifest_that_is_not_toml_fails_with_its_path(self):
        self.crate("core", PACKAGE.format(name="core") + WORKSPACE_LINTS)
        self.workspace("[workspace\n")
        problems = check(self.root)
        self.assertEqual(len(problems), 1)
        self.assertTrue(problems[0].startswith("Cargo.toml is not valid TOML: "), problems[0])

    def run_main(self):
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            code = main(self.root)
        return code, output.getvalue()

    def test_main_exits_1_and_names_a_crate_without_the_workspace_lints(self):
        self.crate("app", PACKAGE.format(name="app"))
        self.crate("core", PACKAGE.format(name="core") + WORKSPACE_LINTS)
        self.assertEqual(
            self.run_main(),
            (1, "crates/app/Cargo.toml lacks [lints] workspace = true\n1 crate lint problem(s).\n"),
        )

    def test_main_exits_0_when_every_crate_takes_the_workspace_lints(self):
        self.crate("core", PACKAGE.format(name="core") + WORKSPACE_LINTS)
        code, output = self.run_main()
        self.assertEqual(code, 0, output)


if __name__ == "__main__":
    unittest.main()
