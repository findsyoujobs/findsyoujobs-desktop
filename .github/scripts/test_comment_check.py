"""Tests for comment_check.py. Run: python3 -m unittest discover .github/scripts"""

import os
import shutil
import subprocess
import sys
import tempfile
import unittest

from comment_check import check_diff

SCRIPT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "comment_check.py")


def diff(path, *added):
    body = "".join(f"+{line}\n" for line in added)
    return f"diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -0,0 +1,{len(added)} @@\n{body}"


class CommentCheck(unittest.TestCase):
    def test_old_app_narration_from_commit_ca3607e_fails(self):
        text = diff(
            "ui/src/surfaces/BrowserSurface.tsx",
            "  // The URL bar starts empty (the surface opens on about:blank) and then tracks",
            '  const [url, setUrl] = useState("");',
            "            editingRef.current = false;  // let the resolved URL settle back in",
        )
        problems = check_diff(text)
        self.assertEqual([p.split(": ")[0] for p in problems], [
            "ui/src/surfaces/BrowserSurface.tsx:1",
            "ui/src/surfaces/BrowserSurface.tsx:3",
        ])

    def test_rust_line_and_block_comments_fail(self):
        text = diff("core/src/runner.rs", "let x = 1; // retry once more", "/* old path */", "let y = 2;")
        self.assertEqual(len(check_diff(text)), 2)

    def test_python_and_shell_comments_fail(self):
        self.assertEqual(len(check_diff(diff("tools/a.py", "x = 1  # magic"))), 1)
        self.assertEqual(len(check_diff(diff("tools/a.sh", "# start the app", "echo hi"))), 1)

    def test_doc_comments_pass(self):
        text = diff(
            "core/src/lib.rs",
            "//! The runner crate.",
            "/// Starts 1 operation and returns its id.",
            "pub fn start() {}",
        )
        self.assertEqual(check_diff(text), [])

    def test_jsdoc_block_passes(self):
        text = diff("ui/src/api.ts", "/**", " * Returns the job list.", " */", "export function jobs() {}")
        self.assertEqual(check_diff(text), [])

    def test_plain_block_comment_lines_all_fail(self):
        text = diff("ui/src/api.ts", "/*", " * old code", " */", "export const a = 1;")
        self.assertEqual(len(check_diff(text)), 3)

    def test_license_header_passes(self):
        self.assertEqual(check_diff(diff("core/src/lib.rs", "// SPDX-License-Identifier: AGPL-3.0-only")), [])

    def test_copyright_in_the_first_5_lines_passes(self):
        self.assertEqual(check_diff(diff("core/src/lib.rs", "// Copyright 2026 the findsyoujobs authors")), [])
        text = diff("core/src/lib.rs", "", "", "", "", "// Copyright 2026 the findsyoujobs authors")
        self.assertEqual(check_diff(text), [])

    def test_copyright_after_line_5_fails(self):
        text = diff("core/src/lib.rs", "", "", "", "", "", "// Copyright 2026, the retry loop below")
        self.assertEqual([p.split(": ")[0] for p in check_diff(text)], ["core/src/lib.rs:6"])

    def test_copyright_in_a_later_hunk_fails(self):
        text = ("diff --git a/a.py b/a.py\n--- a/a.py\n+++ b/a.py\n@@ -40,0 +41,1 @@\n"
                "+x = 1  # Copyright note: keep this order\n")
        self.assertEqual([p.split(": ")[0] for p in check_diff(text)], ["a.py:41"])

    def test_a_copyright_block_after_line_5_fails_on_every_line(self):
        text = diff("a.rs", "", "", "", "", "", "/* Copyright 2026", " * retry once more", " */")
        self.assertEqual([p.split(": ")[0] for p in check_diff(text)], ["a.rs:6", "a.rs:7", "a.rs:8"])

    def test_a_copyright_block_in_the_header_keeps_only_its_first_line(self):
        text = diff("a.rs", "/* Copyright 2026", " * retry once more", " */", "fn a() {}")
        self.assertEqual([p.split(": ")[0] for p in check_diff(text)], ["a.rs:2", "a.rs:3"])

    def test_a_kept_first_line_does_not_keep_the_rest_of_its_block(self):
        for first in ["/* https://issues.chromium.org/issues/40123456", "/* SPDX-License-Identifier: AGPL-3.0-only"]:
            text = diff("a.rs", first, " * retry once more", " */", "fn a() {}")
            self.assertEqual([p.split(": ")[0] for p in check_diff(text)], ["a.rs:2", "a.rs:3"], first)

    def test_a_one_line_copyright_block_in_the_header_passes(self):
        self.assertEqual(check_diff(diff("a.rs", "/* Copyright 2026 the findsyoujobs authors */", "fn a() {}")), [])

    def test_link_to_an_outside_constraint_passes(self):
        text = diff("core/src/cdp.rs", "// Chrome drops the event, https://issues.chromium.org/issues/40123456")
        self.assertEqual(check_diff(text), [])

    def test_suppression_with_a_reason_passes_and_without_fails(self):
        ok = diff("ui/src/a.ts", "// eslint-disable-next-line no-console -- the CLI prints to stdout")
        bad = diff("ui/src/a.ts", "// eslint-disable-next-line no-console")
        self.assertEqual(check_diff(ok), [])
        self.assertEqual(len(check_diff(bad)), 1)

    def test_prettier_ignore_and_shebang_pass(self):
        self.assertEqual(check_diff(diff("ui/src/a.ts", "// prettier-ignore")), [])
        self.assertEqual(check_diff(diff("tools/a.py", "#!/usr/bin/env python3")), [])

    def test_slashes_and_hashes_inside_strings_pass(self):
        text = diff(
            "ui/src/a.ts",
            'const u = "https://example.com/a";',
            "const t = `a // b`;",
            "const c = '#fff';",
        )
        self.assertEqual(check_diff(text), [])
        self.assertEqual(check_diff(diff("tools/a.py", 'color = "#fff"')), [])

    def test_python_docstring_passes(self):
        self.assertEqual(check_diff(diff("tools/a.py", '"""Print the test map."""')), [])

    def test_no_folder_of_code_is_exempt(self):
        self.assertNotEqual(check_diff(diff("coding-agent/design/mockup-tools/x.py", "# note")), [])

    def test_lint_cases_and_docs_are_not_checked(self):
        self.assertEqual(check_diff(diff("lint/cases/use-effect.tsx", "// note")), [])
        self.assertEqual(check_diff(diff("coding-agent/docs/test.md", "# A heading")), [])

    def test_removed_lines_are_not_checked(self):
        text = "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1 +0,0 @@\n-// gone\n"
        self.assertEqual(check_diff(text), [])

    def test_message_names_the_fix(self):
        problem = check_diff(diff("core/src/a.rs", "// why"))[0]
        self.assertIn("rename, extract or type", problem)


HEADER = "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n"
CHANGED_BODY = HEADER + "@@ -1,4 +1,4 @@\n /*\n- * old\n+ * retry once more\n */\n fn a() {}\n"


class OpenerOutsideTheChange(unittest.TestCase):
    """Grok round 2, finding 5: a changed line inside a /* block passed when the opener was an older line."""

    def test_a_context_line_opens_the_block(self):
        self.assertEqual([p.split(": ")[0] for p in check_diff(CHANGED_BODY)], ["a.rs:2"])

    def test_a_context_line_opens_a_doc_block(self):
        self.assertEqual(check_diff(CHANGED_BODY.replace(" /*\n", " /**\n")), [])

    def test_a_comment_on_a_context_line_fails_nothing(self):
        text = HEADER + "@@ -1,2 +1,2 @@\n // old note\n-fn a() {}\n+fn b() {}\n"
        self.assertEqual(check_diff(text), [])

    def test_the_reviewers_repo_fails(self):
        repo = tempfile.mkdtemp(prefix="comment_check_")
        self.addCleanup(shutil.rmtree, repo)

        def git(*args):
            subprocess.run(["git", "-C", repo, *args], check=True, capture_output=True)

        git("init", "-q")
        for key, value in [("user.name", "test"), ("user.email", "test@example.com"), ("commit.gpgsign", "false")]:
            git("config", key, value)
        for body in [" * old", " * retry once more"]:
            with open(os.path.join(repo, "a.rs"), "w", encoding="utf-8") as handle:
                handle.write(f"/*\n{body}\n */\n")
            git("add", "a.rs")
            git("commit", "-qm", body)
        result = subprocess.run([sys.executable, SCRIPT, "HEAD~1..HEAD"], cwd=repo, capture_output=True, text=True)
        self.assertEqual(result.returncode, 1, result.stdout)
        self.assertIn("a.rs:2: block comment", result.stdout)


if __name__ == "__main__":
    unittest.main()
