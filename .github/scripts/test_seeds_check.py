"""Tests for seeds_check.py. Run: python3 -m unittest discover .github/scripts"""

import contextlib
import io
import os
import tempfile
import unittest

from seeds_check import check, main

RULE = "use std::io;\n\npub fn opens(link: &str) -> bool {\n    link.starts_with(\"https:\")\n}\n"
BELOW = "\npub fn open(link: &str) {\n    run(link)\n}\n"
SEED = """--- a/crates/core/src/link.rs
+++ b/crates/core/src/link.rs
@@ -2,6 +2,6 @@
 
 pub fn opens(link: &str) -> bool {
-    link.starts_with("https:")
+    link.starts_with("http")
 }
 
 pub fn open(link: &str) {
"""


class Seeds(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = folder.name
        self.write("crates/core/src/link.rs", RULE + BELOW)
        self.write("verify/seeds/p20_links.patch", SEED)

    def write(self, path, text):
        whole = os.path.join(self.root, path)
        os.makedirs(os.path.dirname(whole), exist_ok=True)
        with open(whole, "w", encoding="utf-8") as handle:
            handle.write(text)

    def test_a_seed_whose_lines_stand_in_the_code_passes(self):
        self.assertEqual(check(self.root), [])

    def test_the_check_changes_no_file(self):
        check(self.root)
        with open(os.path.join(self.root, "crates/core/src/link.rs"), encoding="utf-8") as handle:
            self.assertEqual(handle.read(), RULE + BELOW)

    def test_code_that_moved_down_passes(self):
        self.write("crates/core/src/link.rs", "use std::fs;\n" + RULE + BELOW)
        self.assertEqual(check(self.root), [])

    def test_a_new_function_below_the_rule_is_reported_as_on_pull_request_170(self):
        self.write("crates/core/src/link.rs", RULE + "\npub fn open_folder() {}\n" + BELOW)
        self.assertEqual(check(self.root), ["p20_links.patch: error: patch failed: crates/core/src/link.rs:2"])

    def test_each_seed_that_fails_is_named(self):
        self.write("verify/seeds/p11_gone.patch", SEED.replace("link.rs", "gone.rs"))
        self.write("verify/seeds/p11_no_patch.patch", "not a patch\n")
        found = check(self.root)
        self.assertEqual([line.split(":")[0] for line in found], ["p11_gone.patch", "p11_no_patch.patch"])

    def test_a_folder_with_no_seed_fails(self):
        os.remove(os.path.join(self.root, "verify/seeds/p20_links.patch"))
        self.assertEqual(check(self.root), ["verify/seeds holds no patch"])

    def test_the_exit_code_and_the_output_name_the_seed(self):
        self.write("crates/core/src/link.rs", BELOW)
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            self.assertEqual(main(self.root), 1)
        self.assertIn("p20_links.patch", output.getvalue())


if __name__ == "__main__":
    unittest.main()
