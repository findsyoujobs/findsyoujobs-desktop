"""Tests for site_name_check.py. Run: python3 -m unittest discover .github/scripts"""

import contextlib
import io
import os
import subprocess
import tempfile
import unittest

from site_name_check import ALLOWED, binary_problems, main, tree_problems

HOME = "crates/core/src/people/site.rs"
PROFILE = "crates/core/src/applicant.rs"


class ThisRepo(unittest.TestCase):
    def test_this_repo_passes_the_check_ci_runs(self):
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            code = main([])
        self.assertEqual(code, 0, output.getvalue())


class SiteNameCheck(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = folder.name
        subprocess.run(["git", "init", "-q", self.root], check=True)

    def write(self, path, text):
        full = os.path.join(self.root, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "wb") as handle:
            handle.write(text if isinstance(text, bytes) else text.encode("utf-8"))
        subprocess.run(["git", "-C", self.root, "add", "-f", path], check=True)
        return full

    def found(self):
        return [problem for problem in tree_problems(self.root) if "no file uses" not in problem]

    def test_the_name_planted_in_the_core_the_ui_or_a_locale_fails_with_its_line(self):
        self.write("crates/core/src/people/plan.rs", "fn plan() {}\n// asks go out on LinkedIn\n")
        self.write("ui/src/referrals/Off.tsx", "<h2>Connect LINKEDIN</h2>\n")
        self.write("ui/src/i18n/locales/en.json", '{\n  "off": "LinkedIn is not connected"\n}\n')
        found = self.found()
        self.assertEqual(len(found), 3, found)
        self.assertTrue(found[0].startswith("crates/core/src/people/plan.rs:2 "), found)
        self.assertTrue(found[1].startswith("ui/src/i18n/locales/en.json:2 "), found)
        self.assertTrue(found[2].startswith("ui/src/referrals/Off.tsx:1 "), found)

    def test_a_file_named_after_the_site_fails(self):
        self.write("ui/src/referrals/LinkedIn.tsx", "export {};\n")
        self.assertEqual(len(self.found()), 1)

    def test_the_crate_the_agents_files_the_tests_and_the_recorded_forms_may_name_it(self):
        for path in (
            "crates/linkedin/src/lib.rs",
            "coding-agent/specs/12-linkedin-plugin.md",
            ".claude/skills/verify-findsyoujobs/features/referrals.md",
            ".github/scripts/site_name_check.py",
            "README.md",
            "Cargo.lock",
            "fixtures/apply/greenhouse-login.html",
            "crates/core/tests/people.rs",
            "ui/src/referrals/Referrals.test.tsx",
            "ui/src/tests/fake-referrals.ts",
        ):
            self.write(path, "LinkedIn\n")
        self.assertEqual(self.found(), [])

    def test_an_allowed_file_may_say_only_what_its_entry_names(self):
        self.write(PROFILE, "    pub linkedin: String,\n")
        self.write(HOME, '#[cfg(feature = "linkedin")]\nname: findsyoujobs_linkedin::NAME,\n')
        self.assertEqual(self.found(), [])
        self.write(PROFILE, '    pub linkedin: String,\n    sign_in("LinkedIn"); let x = me.linkedin;\n')
        self.write(HOME, 'name: "LinkedIn",\n')
        self.assertEqual([one.split(" ")[0] for one in self.found()], [f"{PROFILE}:2", f"{HOME}:1"])

    def test_an_entry_that_no_file_uses_fails(self):
        self.assertEqual(len(tree_problems(self.root)), len(ALLOWED))

    def test_a_file_that_is_no_text_is_read_too(self):
        self.write("ui/src/logo.bin", b"\xff\xfe\x00linkedin")
        self.assertEqual(len(self.found()), 1)

    def test_a_binary_with_the_address_or_the_crate_in_it_fails_and_the_candidates_own_link_passes(self):
        for held in (b"\x00https://www.linkedin.com/feed", b"_ZN21findsyoujobs_linkedin5serve", b"findsyoujobs-linkedin"):
            self.assertEqual(len(binary_problems(self.write("app", b"\x7fELF" + held))), 1, held)
        self.assertEqual(binary_problems(self.write("app", b"\x7fELF\x00linkedin\x00linkedin.com\x00github.com")), [])

    def test_an_empty_binary_or_a_missing_one_is_no_pass(self):
        self.assertEqual(len(binary_problems(self.write("app", b""))), 1)
        with self.assertRaises(FileNotFoundError):
            binary_problems(os.path.join(self.root, "none"))


if __name__ == "__main__":
    unittest.main()
