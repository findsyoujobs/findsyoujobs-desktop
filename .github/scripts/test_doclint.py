"""Tests for doclint.py. Run: python3 -m unittest discover .github/scripts"""

import unittest

from doclint import lint_text, main


class LintText(unittest.TestCase):
    def test_em_dash_fails(self):
        self.assertEqual(lint_text("a — b"), [(1, "em dash")])

    def test_section_symbol_fails(self):
        self.assertEqual(lint_text("see § 3"), [(1, "section symbol")])

    def test_banned_word_fails_any_case(self):
        self.assertEqual(lint_text("A Robust design."), [(1, "banned word: robust")])

    def test_plain_word_and_metaphor_noun_fail(self):
        self.assertEqual(
            lint_text("Utilize the bedrock."),
            [(1, "banned word: utilize"), (1, "banned word: bedrock")],
        )

    def test_banned_phrase_fails(self):
        self.assertEqual(lint_text("Do it in order to win."), [(1, "banned phrase: in order to")])

    def test_word_inside_a_longer_word_passes(self):
        self.assertEqual(lint_text("The realignment ran."), [])

    def test_inline_code_is_skipped(self):
        self.assertEqual(lint_text("Set `optimize = true` here."), [])

    def test_fenced_code_is_skipped(self):
        self.assertEqual(lint_text("```\nrobust — x\n```\nplain"), [])

    def test_url_is_skipped(self):
        self.assertEqual(lint_text("See https://example.com/robust-guide now."), [])

    def test_opt_out_marker_skips_the_line(self):
        self.assertEqual(lint_text("A proprietary license. <!-- voice-ok -->"), [])

    def test_line_numbers_count_from_1(self):
        self.assertEqual(lint_text("ok\nok\nseamless"), [(3, "banned word: seamless")])

    def test_negation_then_reframe_fails(self):
        self.assertEqual(
            lint_text("This isn't mass applying. It's targeted volume."),
            [(1, "negative parallelism")],
        )

    def test_not_x_comma_its_y_fails(self):
        self.assertEqual(
            lint_text("The tool is not a toy, it's a workbench."),
            [(1, "negative parallelism")],
        )

    def test_not_only_but_also_fails(self):
        self.assertEqual(
            lint_text("It scores not only the title but also the body."),
            [(1, "negative parallelism")],
        )

    def test_less_x_more_y_fails(self):
        self.assertEqual(lint_text("Less talk, more code."), [(1, "negative parallelism")])

    def test_plain_negation_passes(self):
        self.assertEqual(lint_text("The app doesn't load a font from Google Fonts."), [])

    def test_negation_then_unrelated_sentence_passes(self):
        self.assertEqual(lint_text("Mail is off by default. Turning it on shows consent."), [])

    def test_condition_with_not_passes(self):
        self.assertEqual(lint_text("If the posting names none, the app uses the user's place."), [])

    def test_negative_parallelism_opt_out(self):
        self.assertEqual(lint_text("Not X. Y, quoted on purpose: \"This isn't X. It's Y.\" <!-- voice-ok -->"), [])


class CarriedText(unittest.TestCase):
    def test_the_carried_unslop_skill_is_skipped(self):
        """The skill names every banned word, so a lint of it can only fail."""
        self.assertEqual(main([".claude/skills/unslop/SKILL.md"]), 0)

    def test_the_carried_research_skill_is_skipped(self):
        """K-Dense's text is carried unchanged (THIRD_PARTY_NOTICES.md), so its words are not ours to fix."""
        self.assertEqual(main([".claude/skills/scientific-critical-thinking/SKILL.md",
                               ".claude/skills/scientific-critical-thinking/references/core_capabilities.md"]), 0)


if __name__ == "__main__":
    unittest.main()
