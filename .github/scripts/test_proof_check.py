"""Tests for proof_check.py. Run: python3 -m unittest discover .github/scripts"""

import unittest

from proof_check import check

VIDEO = "https://github.com/user-attachments/assets/0b1c2d3e-4f50-6172-8394-a5b6c7d8e9f0"
SHOT = "![The Discover list](https://github.com/user-attachments/assets/1a2b3c4d-5e6f-7081-92a3-b4c5d6e7f809)"
NO_SECTION = "The pull request changes product code and has no ## Verification section"
NO_VIDEO = "## Verification links no video of the change running"
NO_SHOT = "## Verification shows no screenshot of the changed screen"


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

    def test_docs_tests_and_lint_need_no_proof(self):
        changed = [
            "coding-agent/docs/test.md",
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

    def test_crate_toml_and_sql_need_a_test_but_no_video(self):
        """tdd_check.py asks for a test with a crate's .toml or .sql. This check asks for no video."""
        self.assertEqual(check(["crates/app/Cargo.toml", "crates/core/migrations/0001.sql"], ""), [])

    def test_every_file_the_ui_ships_needs_a_video(self):
        """Grok round 2, finding 6: a .css or .html change under ui/ needed no video and no screenshot."""
        for changed in [["ui/src/app.css"], ["ui/index.html"], ["ui/src/app.css", "ui/index.html"]]:
            self.assertEqual(check(changed, ""), [NO_SECTION], changed)
        self.assertEqual(check(["ui/src/app.css"], body(VIDEO)), [NO_SHOT])
        self.assertEqual(check(["ui/index.html"], body(VIDEO, SHOT)), [])
        self.assertEqual(check(["ui/public/icon.svg"], body("none")), [NO_VIDEO])
        self.assertEqual(check(["ui/src/list.test.tsx"], ""), [])


COUNTERSIGN = "Countersigned by the verifier: https://github.com/findsyoujobs/findsyoujobs/pull/9#issuecomment-1"
UNSIGNED = "A change to a check needs a line `Countersigned by the verifier: <URL>`"


class Countersign(unittest.TestCase):
    """A change to a workflow, a CI script or a hook loosens a gate, so the verifier countersigns it."""

    def test_each_check_folder_needs_the_countersign(self):
        for path in [".github/workflows/repo.yml", ".github/scripts/testmap.py", ".github/scripts/test_doclint.py",
                     ".github/actions/debian-packages/action.yml", ".claude/hooks/tdd_gate.py", ".claude/settings.json"]:
            self.assertEqual(check([path], body("none")), [UNSIGNED], path)

    def test_a_countersign_line_with_a_url_passes(self):
        self.assertEqual(check([".github/workflows/repo.yml"], body("none", COUNTERSIGN)), [])

    def test_a_pending_countersign_fails(self):
        self.assertEqual(check([".claude/hooks/tdd_gate.py"], body("Countersigned by the verifier: pending")), [UNSIGNED])

    def test_the_line_must_start_with_the_words(self):
        text = body("Not yet " + COUNTERSIGN)
        self.assertEqual(check([".github/scripts/testmap.py"], text), [UNSIGNED])

    def test_a_countersign_outside_verification_counts(self):
        text = "## Why\n\n" + COUNTERSIGN + "\n"
        self.assertEqual(check([".github/scripts/testmap.py"], text), [])

    def test_an_empty_body_fails_loud(self):
        self.assertEqual(check([".github/workflows/repo.yml"], None), [UNSIGNED])

    def test_other_tooling_needs_no_countersign(self):
        self.assertEqual(check([".claude/settings.local.json", ".claude/skills/unslop/SKILL.md",
                                ".github/pull_request_template.md"], ""), [])


if __name__ == "__main__":
    unittest.main()
