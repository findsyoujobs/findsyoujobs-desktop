"""Tests for comment_check.py. Run: python3 -m unittest discover .github/scripts"""

import unittest

from comment_check import check_diff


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


if __name__ == "__main__":
    unittest.main()
