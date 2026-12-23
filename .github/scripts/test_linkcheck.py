"""Tests for linkcheck.py. Run: python3 -m unittest discover .github/scripts"""

import os
import subprocess
import tempfile
import unittest

from linkcheck import MAIN_DOCS, check_file, main


class CheckFile(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.root = self.dir.name
        self.write("other.md", '# 1. The title\n\n| <a id="as6"></a>AS6 | row |\n')

    def write(self, name, text):
        path = os.path.join(self.root, name)
        with open(path, "w", encoding="utf-8") as handle:
            handle.write(text)
        return path

    def check(self, text):
        return check_file(self.write("doc.md", text), self.root)

    def test_good_links_pass(self):
        text = (
            "# A heading\n\n[up](#a-heading), [file](other.md), [t](other.md#1-the-title), "
            "[row][as6] and [[E6]][ev6].\n\n[as6]: other.md#as6\n[ev6]: other.md\n"
        )
        self.assertEqual(self.check(text), [])

    def test_missing_file_fails(self):
        self.assertEqual(self.check("[a](gone.md)\n"), [(1, "missing file: gone.md")])

    def test_a_file_git_ignores_fails(self):
        """It exists on the author's disk and is missing from every clone, CI's included."""
        subprocess.run(["git", "init", "-q", self.root], check=True)
        self.write(".gitignore", "dist/\n")
        os.mkdir(os.path.join(self.root, "dist"))
        self.write("dist/page.html", "<p>hi</p>\n")
        self.assertEqual(self.check("[a](dist/page.html)\n"), [(1, "file git ignores: dist/page.html")])

    def test_a_tracked_file_under_an_ignored_folder_passes(self):
        subprocess.run(["git", "init", "-q", self.root], check=True)
        self.write(".gitignore", "dist/\n")
        os.mkdir(os.path.join(self.root, "dist"))
        self.write("dist/page.html", "<p>hi</p>\n")
        subprocess.run(["git", "-C", self.root, "add", "-f", "dist/page.html"], check=True)
        self.assertEqual(self.check("[a](dist/page.html)\n"), [])

    def test_a_tracked_file_passes_when_the_doc_path_is_relative(self):
        subprocess.run(["git", "init", "-q", self.root], check=True)
        self.write(".gitignore", "dist/\n")
        os.makedirs(os.path.join(self.root, "sub", "dist"))
        self.write("sub/dist/page.html", "<p>hi</p>\n")
        subprocess.run(["git", "-C", self.root, "add", "-f", "sub/dist/page.html"], check=True)
        self.write("sub/doc.md", "[a](dist/page.html)\n")
        here = os.getcwd()
        os.chdir(self.root)
        self.addCleanup(os.chdir, here)
        self.assertEqual(check_file(os.path.join("sub", "doc.md"), "."), [])

    def test_bad_anchor_fails(self):
        self.assertEqual(self.check("[a](other.md#nope)\n"), [(1, "bad anchor: other.md#nope")])

    def test_bad_anchor_in_this_file_fails(self):
        self.assertEqual(self.check("[a](#nope)\n"), [(1, "bad anchor: #nope")])

    def test_undefined_label_fails(self):
        self.assertEqual(self.check("[a][gone]\n"), [(1, "undefined label: gone")])

    def test_unused_definition_fails(self):
        self.assertEqual(self.check("text\n\n[spare]: other.md\n"), [(3, "unused label: spare")])

    def test_definition_target_is_checked(self):
        self.assertEqual(self.check("[a][b]\n\n[b]: gone.md\n"), [(3, "missing file: gone.md")])

    def test_label_that_matches_its_inner_text_fails(self):
        """GitHub links the inner [E6] and shows the label as plain text."""
        text = "[[E6]][e6]\n\n[e6]: other.md\n"
        self.assertEqual(self.check(text), [(1, "label matches inner text: [[E6]][e6]")])

    def test_two_labels_that_differ_only_in_case_fail(self):
        text = "[a][x] [b][X]\n\n[x]: other.md\n[X]: other.md#as6\n"
        self.assertEqual(self.check(text), [(4, "duplicate label: X")])

    def test_web_links_are_skipped(self):
        self.assertEqual(self.check("[a](https://example.com/x#y)\n"), [])

    def test_a_target_outside_the_repo_is_skipped(self):
        """The old app's docs/internal is on the maintainer's machine only."""
        self.assertEqual(self.check("[a](../../../outside/gone.md#x)\n"), [])

    def test_code_is_skipped(self):
        self.assertEqual(self.check("`[a](gone.md)`\n\n```\n[b][c]\n```\n"), [])

    def test_code_in_a_heading_stays_in_its_anchor(self):
        self.assertEqual(self.check("### 5.1 `cdp` additions\n\n[a](#51-cdp-additions)\n"), [])

    def test_a_duplicate_heading_gets_a_number(self):
        self.assertEqual(self.check("# Same\n\n# Same\n\n[a](#same-1)\n"), [])


class Main(unittest.TestCase):
    def test_the_main_docs_pass(self):
        self.assertEqual(main([]), 0)

    def test_every_design_file_is_a_main_doc(self):
        self.assertTrue(MAIN_DOCS.search("coding-agent/docs/design/README.md"))
        self.assertTrue(MAIN_DOCS.search("coding-agent/docs/verify.md"))
        self.assertTrue(MAIN_DOCS.search("coding-agent/docs/design/applying.md"))
        self.assertFalse(MAIN_DOCS.search("coding-agent/docs/design/old/x.md"))
        self.assertTrue(MAIN_DOCS.search("coding-agent/docs/spec.md"))
        self.assertTrue(MAIN_DOCS.search("coding-agent/docs/test.md"))
        self.assertFalse(MAIN_DOCS.search("coding-agent/spec.md"))

    def test_every_agent_rule_file_is_a_main_doc(self):
        """The audit of 2026-12-23 checked the build flow's links by hand, because this check skipped the folder."""
        self.assertTrue(MAIN_DOCS.search("coding-agent/agents/build-flow.md"))
        self.assertTrue(MAIN_DOCS.search("coding-agent/agents/design-rules.md"))
        self.assertFalse(MAIN_DOCS.search("coding-agent/agents/old/x.md"))


if __name__ == "__main__":
    unittest.main()
