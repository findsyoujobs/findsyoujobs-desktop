"""Tests for proof_check.py. Run: python3 -m unittest discover .github/scripts"""

import unittest

from proof_check import check

VIDEO = "https://github.com/user-attachments/assets/0b1c2d3e-4f50-6172-8394-a5b6c7d8e9f0"
SHOT = "![The Discover list](https://github.com/user-attachments/assets/1a2b3c4d-5e6f-7081-92a3-b4c5d6e7f809)"


def body(*lines):
    return "## Why\n\nA reason.\n\n## Verification\n\n" + "\n".join(lines) + "\n"


class ProofCheck(unittest.TestCase):
    def test_core_change_with_a_video_passes(self):
        self.assertEqual(check(["core/src/runner.rs"], body(VIDEO)), [])

    def test_core_change_with_no_verification_section_fails(self):
        self.assertEqual(
            check(["core/src/runner.rs"], "## Why\n\nA reason.\n"),
            ["The pull request changes product code and has no ## Verification section"],
        )

    def test_core_change_with_no_video_fails(self):
        self.assertEqual(
            check(["core/src/runner.rs"], body("cargo test passed")),
            ["## Verification links no video of the change running"],
        )

    def test_screen_change_needs_a_screenshot_too(self):
        self.assertEqual(
            check(["ui/src/Discover.tsx"], body(VIDEO)),
            ["## Verification shows no screenshot of the changed screen"],
        )
        self.assertEqual(check(["ui/src/Discover.tsx"], body(VIDEO, SHOT)), [])

    def test_a_video_file_link_counts(self):
        self.assertEqual(check(["core/src/a.rs"], body("[the run](https://example.com/run.webm)")), [])

    def test_a_video_outside_the_section_does_not_count(self):
        text = VIDEO + "\n\n" + body("none")
        self.assertEqual(check(["core/src/a.rs"], text), ["## Verification links no video of the change running"])

    def test_docs_tests_tooling_and_cases_need_no_proof(self):
        changed = [
            "coding-agent/docs/test.md",
            ".github/scripts/testmap.py",
            ".claude/hooks/tdd_gate.py",
            "lint/eslint.bans.mjs",
            "lint/cases/ts/a.ts",
            "core/tests/runner_test.rs",
        ]
        self.assertEqual(check(changed, ""), [])

    def test_an_empty_body_fails_loud(self):
        self.assertEqual(
            check(["core/src/a.rs"], None),
            ["The pull request changes product code and has no ## Verification section"],
        )


if __name__ == "__main__":
    unittest.main()
