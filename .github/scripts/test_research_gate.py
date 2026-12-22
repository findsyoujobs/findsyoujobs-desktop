"""Tests for .claude/hooks/research_gate.py: the reminder to load the research skill."""

import json
import os
import subprocess
import sys
import tempfile
import unittest

HOOK = os.path.join(os.path.dirname(__file__), "..", "..", ".claude", "hooks", "research_gate.py")


def run(payload: dict, marker_dir: str) -> str:
    env = dict(os.environ, RESEARCH_GATE_DIR=marker_dir)
    out = subprocess.run([sys.executable, HOOK], input=json.dumps(payload), capture_output=True,
                         text=True, env=env, check=True)
    return out.stdout


def context(stdout: str) -> str:
    return json.loads(stdout)["hookSpecificOutput"]["additionalContext"] if stdout else ""


class ResearchGate(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp()

    def test_first_touch_of_the_doc_reminds(self):
        out = run({"session_id": "s1", "tool_name": "Read",
                   "tool_input": {"file_path": "/x/2026-11-22-form-submit-methods/submit-methods.md"}}, self.dir)
        self.assertIn("scientific-critical-thinking", context(out))

    def test_a_bash_command_on_the_doc_reminds(self):
        out = run({"session_id": "s1", "tool_name": "Bash",
                   "tool_input": {"command": "grep -n rank submit-methods.md"}}, self.dir)
        self.assertIn("scientific-critical-thinking", context(out))

    def test_second_touch_in_the_same_session_is_silent(self):
        p = {"session_id": "s1", "tool_name": "Edit", "tool_input": {"file_path": "a/submit-methods.md"}}
        run(p, self.dir)
        self.assertEqual(run(p, self.dir), "")

    def test_a_new_session_reminds_again(self):
        run({"session_id": "s1", "tool_name": "Read", "tool_input": {"file_path": "submit-methods.md"}}, self.dir)
        out = run({"session_id": "s2", "tool_name": "Read", "tool_input": {"file_path": "submit-methods.md"}}, self.dir)
        self.assertIn("scientific-critical-thinking", context(out))

    def test_other_files_are_silent(self):
        out = run({"session_id": "s1", "tool_name": "Read", "tool_input": {"file_path": "talk.md"}}, self.dir)
        self.assertEqual(out, "")

    def test_malformed_input_fails_loud(self):
        env = dict(os.environ, RESEARCH_GATE_DIR=self.dir)
        out = subprocess.run([sys.executable, HOOK], input="not json", capture_output=True, text=True, env=env)
        self.assertNotEqual(out.returncode, 0)


if __name__ == "__main__":
    unittest.main()
