"""Tests for .claude/hooks/unslop_stop.py. Run: python3 -m unittest discover .github/scripts"""

import json
import os
import subprocess
import sys
import tempfile
import unittest

HOOK = os.path.join(os.path.dirname(__file__), "..", "..", ".claude", "hooks", "unslop_stop.py")


def _entry(role, content):
    return json.dumps({"type": role, "message": {"role": role, "content": content}})


def _run(lines, active=False):
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl", delete=False) as handle:
        handle.write("\n".join(lines) + "\n")
        path = handle.name
    try:
        payload = json.dumps({"transcript_path": path, "stop_hook_active": active})
        return subprocess.run(
            [sys.executable, HOOK], input=payload, capture_output=True, text=True
        )
    finally:
        os.unlink(path)


class UnslopStop(unittest.TestCase):
    def test_clean_reply_passes(self):
        result = _run([_entry("user", "hi"), _entry("assistant", [{"type": "text", "text": "The test passed."}])])
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_em_dash_blocks_with_the_problem_named(self):
        result = _run([_entry("user", "hi"), _entry("assistant", [{"type": "text", "text": "It ran — fast."}])])
        self.assertEqual(result.returncode, 2)
        self.assertIn("em dash", result.stderr)

    def test_semicolon_and_arrow_block_in_a_reply(self):
        result = _run([_entry("user", "hi"), _entry("assistant", [{"type": "text", "text": "A ran; B → C."}])])
        self.assertEqual(result.returncode, 2)
        self.assertIn("semicolon", result.stderr)
        self.assertIn("arrow", result.stderr)

    def test_code_is_skipped(self):
        text = "Run `a; b`.\n\n```\nx = 1; y = 2 → 3\n```\n"
        result = _run([_entry("user", "hi"), _entry("assistant", [{"type": "text", "text": text}])])
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_only_this_turn_is_checked(self):
        lines = [
            _entry("user", "first"),
            _entry("assistant", [{"type": "text", "text": "Old reply — with a dash."}]),
            _entry("user", "second"),
            _entry("assistant", [{"type": "text", "text": "Reading the file."}]),
            _entry("user", [{"type": "tool_result", "tool_use_id": "t", "content": "a — b"}]),
            _entry("assistant", [{"type": "text", "text": "Done."}]),
        ]
        self.assertEqual(_run(lines).returncode, 0)

    def test_text_between_tool_calls_counts(self):
        lines = [
            _entry("user", "go"),
            _entry("assistant", [{"type": "text", "text": "Step one; then two."}]),
            _entry("user", [{"type": "tool_result", "tool_use_id": "t", "content": "ok"}]),
            _entry("assistant", [{"type": "text", "text": "Done."}]),
        ]
        self.assertEqual(_run(lines).returncode, 2)

    def test_a_loaded_skill_does_not_start_a_new_turn(self):
        skill = json.dumps({"type": "user", "isMeta": True, "message": {"role": "user", "content": [{"type": "text", "text": "Skill text"}]}})
        lines = [
            _entry("user", "go"),
            _entry("assistant", [{"type": "text", "text": "Before the skill; a slip."}]),
            skill,
            _entry("assistant", [{"type": "text", "text": "Done."}]),
        ]
        self.assertEqual(_run(lines).returncode, 2)

    def test_second_stop_is_allowed_so_it_never_loops(self):
        result = _run([_entry("user", "hi"), _entry("assistant", [{"type": "text", "text": "It ran — fast."}])], active=True)
        self.assertEqual(result.returncode, 0)


class PromptHook(unittest.TestCase):
    def test_it_names_the_project_skill_with_no_plugin_prefix(self):
        """A skill name with the removed plugin's prefix fails when the agent calls it."""
        path = os.path.join(os.path.dirname(HOOK), "unslop.sh")
        with open(path, encoding="utf-8") as handle:
            text = handle.read()
        self.assertIn("`unslop` skill", text)
        self.assertNotIn("pstack", text)


if __name__ == "__main__":
    unittest.main()
