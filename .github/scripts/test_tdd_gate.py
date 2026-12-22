"""Tests for .claude/hooks/tdd_gate.py. Run: python3 -m unittest discover .github/scripts"""

import json
import os
import subprocess
import sys
import tempfile
import unittest

HOOK = os.path.join(os.path.dirname(__file__), "..", "..", ".claude", "hooks", "tdd_gate.py")
ROOT = "/repo"

_ids = iter(range(1, 10_000))


def _use(name, tool_input, ok=True, output=""):
    """1 tool call and its result, as 2 transcript lines."""
    i = f"t{next(_ids)}"
    use = {"type": "assistant", "message": {"content": [{"type": "tool_use", "id": i, "name": name, "input": tool_input}]}}
    result = {"type": "tool_result", "tool_use_id": i, "content": output}
    if not ok:
        result["is_error"] = True
    return [json.dumps(use), json.dumps({"type": "user", "message": {"content": [result]}})]


def edit(path, ok=True):
    return _use("Edit", {"file_path": f"{ROOT}/{path}"}, ok=ok)


def run_tests(passed, command="python3 -m unittest discover -s .github/scripts"):
    if passed:
        return _use("Bash", {"command": command}, output="Ran 3 tests in 0.1s\n\nOK")
    return _use("Bash", {"command": command}, ok=False, output="Exit code 1\nFAILED (failures=1)")


def _gate(lines, path, tool="Edit"):
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl", delete=False) as handle:
        handle.write("\n".join(lines) + "\n")
        transcript = handle.name
    try:
        payload = json.dumps({
            "tool_name": tool,
            "tool_input": {"file_path": path if path.startswith("/") else f"{ROOT}/{path}"},
            "transcript_path": transcript,
            "cwd": ROOT,
        })
        env = dict(os.environ, CLAUDE_PROJECT_DIR=ROOT)
        return subprocess.run([sys.executable, HOOK], input=payload, capture_output=True, text=True, env=env)
    finally:
        os.unlink(transcript)


CODE = "src/core/score.rs"
TEST = "src/core/score_test.rs"


class Blocks(unittest.TestCase):
    def test_code_edit_with_no_test_at_all_is_blocked(self):
        result = _gate([], CODE)
        self.assertEqual(result.returncode, 2)
        self.assertIn("test first", result.stderr)

    def test_test_written_but_never_run_is_blocked(self):
        result = _gate(edit(TEST), CODE)
        self.assertEqual(result.returncode, 2)

    def test_a_run_before_the_test_edit_does_not_count(self):
        result = _gate(run_tests(False) + edit(TEST), CODE)
        self.assertEqual(result.returncode, 2)

    def test_a_failed_test_edit_does_not_count(self):
        result = _gate(edit(TEST, ok=False) + run_tests(False), CODE)
        self.assertEqual(result.returncode, 2)

    def test_after_green_closes_a_cycle_new_code_needs_a_new_test(self):
        lines = edit(TEST) + run_tests(False) + edit(CODE) + run_tests(True)
        self.assertEqual(_gate(lines, CODE).returncode, 2)

    def test_a_non_test_command_is_not_a_test_run(self):
        lines = edit(TEST) + _use("Bash", {"command": "ls -la"}, ok=False, output="Exit code 1")
        self.assertEqual(_gate(lines, CODE).returncode, 2)

    def test_write_and_multiedit_are_gated_too(self):
        self.assertEqual(_gate([], "app/main.ts", tool="Write").returncode, 2)
        self.assertEqual(_gate([], ".claude/hooks/x.py", tool="MultiEdit").returncode, 2)

    def test_a_piped_run_that_printed_failed_counts_as_red_not_green(self):
        """`| tail` hides the exit code, so the gate reads the text too."""
        piped = _use("Bash", {"command": "cargo test 2>&1 | tail -5"}, output="test result: FAILED. 0 passed; 1 failed")
        lines = edit(TEST) + run_tests(False) + edit(CODE) + piped
        self.assertEqual(_gate(lines, CODE).returncode, 0)


class Allows(unittest.TestCase):
    def test_red_then_code_is_allowed(self):
        result = _gate(edit(TEST) + run_tests(False), CODE)
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_code_stays_allowed_while_the_test_is_still_red(self):
        lines = edit(TEST) + run_tests(False) + edit(CODE) + run_tests(False)
        self.assertEqual(_gate(lines, CODE).returncode, 0)

    def test_a_refactor_pin_that_passes_opens_the_cycle(self):
        """AGENTS.md rule 7: before a refactor, pin behaviour with a characterization test."""
        self.assertEqual(_gate(edit(TEST) + run_tests(True), CODE).returncode, 0)

    def test_a_rerun_before_any_code_edit_keeps_the_cycle_open(self):
        lines = edit(TEST) + run_tests(True) + run_tests(True)
        self.assertEqual(_gate(lines, CODE).returncode, 0)

    def test_the_next_cycle_opens_with_a_new_test_and_run(self):
        lines = edit(TEST) + run_tests(False) + edit(CODE) + run_tests(True) + edit(TEST) + run_tests(False)
        self.assertEqual(_gate(lines, CODE).returncode, 0)

    def test_test_files_are_never_gated(self):
        for path in ["src/core/score_test.rs", "tests/apply.rs", "app/list.test.tsx", "ui/a.spec.ts",
                     ".github/scripts/test_doclint.py", "x/__tests__/y.js", "core/z_test.py"]:
            self.assertEqual(_gate([], path).returncode, 0, path)

    def test_docs_and_config_are_never_gated(self):
        for path in ["coding-agent/docs/design/README.md", "Cargo.toml", ".github/workflows/repo.yml", "package.json"]:
            self.assertEqual(_gate([], path).returncode, 0, path)

    def test_design_exports_and_mockup_tools_are_not_gated(self):
        for path in ["coding-agent/design/mockup-tools/prove.py",
                     "coding-agent/design/2026-10-16-claude-design/app.js"]:
            self.assertEqual(_gate([], path).returncode, 0, path)

    def test_files_outside_the_repo_are_not_gated(self):
        self.assertEqual(_gate([], "/private/tmp/scratch/seek.mjs").returncode, 0)

    def test_other_tools_are_not_gated(self):
        self.assertEqual(_gate([], CODE, tool="Read").returncode, 0)

    def test_a_missing_transcript_blocks_code_rather_than_crash(self):
        payload = json.dumps({"tool_name": "Edit", "tool_input": {"file_path": f"{ROOT}/{CODE}"},
                              "transcript_path": "/nonexistent.jsonl", "cwd": ROOT})
        env = dict(os.environ, CLAUDE_PROJECT_DIR=ROOT)
        result = subprocess.run([sys.executable, HOOK], input=payload, capture_output=True, text=True, env=env)
        self.assertEqual(result.returncode, 2)


if __name__ == "__main__":
    unittest.main()
