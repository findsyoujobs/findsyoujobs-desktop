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


def _use(name, tool_input, ok=True, output="", cwd=None):
    """1 tool call and its result, as 2 transcript lines."""
    i = f"t{next(_ids)}"
    use = {"type": "assistant", "message": {"content": [{"type": "tool_use", "id": i, "name": name, "input": tool_input}]}}
    if cwd:
        use["cwd"] = cwd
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


def _run(payload, project_dir=ROOT):
    env = {k: v for k, v in os.environ.items() if k != "CLAUDE_PROJECT_DIR"}
    if project_dir:
        env["CLAUDE_PROJECT_DIR"] = project_dir
    return subprocess.run([sys.executable, HOOK], input=json.dumps(payload), capture_output=True, text=True, env=env)


def _hook(lines, payload):
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl", delete=False) as handle:
        handle.write("\n".join(lines) + "\n")
    try:
        return _run(dict(payload, transcript_path=handle.name))
    finally:
        os.unlink(handle.name)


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

    def test_no_folder_of_code_is_exempt(self):
        self.assertEqual(_gate([], "coding-agent/design/mockup-tools/prove.py").returncode, 2)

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


class NullFields(unittest.TestCase):
    """A null field raised, and a hook that exits 1 does not block, so the edit ran."""

    def test_a_null_tool_input_or_path_has_no_file_to_gate(self):
        for tool_input in [None, {"file_path": None}, {"file_path": None, "notebook_path": None}]:
            result = _run({"tool_name": "Edit", "tool_input": tool_input, "transcript_path": None, "cwd": None})
            self.assertEqual(result.returncode, 0, tool_input)
            self.assertNotIn("Traceback", result.stderr)

    def test_a_null_transcript_path_blocks_code_like_a_missing_one(self):
        payload = {"tool_name": "Edit", "tool_input": {"file_path": f"{ROOT}/{CODE}"}, "transcript_path": None}
        for project_dir in [ROOT, None]:
            result = _run(dict(payload, cwd=ROOT if project_dir else None), project_dir)
            self.assertEqual(result.returncode, 2, project_dir)
            self.assertIn("test first", result.stderr)

    def test_null_fields_in_the_transcript_add_no_step(self):
        nulls = _use("Bash", None) + _use("Bash", {"command": None})
        nulls += _use("Edit", {"file_path": None, "notebook_path": None})
        nulls += _use("Bash", {"command": "cargo test"}, output=[{"type": "text", "text": None}])
        nulls += [json.dumps({"type": "user", "message": None})]
        blocked = _gate(nulls, CODE)
        self.assertEqual(blocked.returncode, 2)
        self.assertNotIn("Traceback", blocked.stderr)
        self.assertEqual(_gate(edit(TEST) + nulls + run_tests(False), CODE).returncode, 0)


class RelativePaths(unittest.TestCase):
    """Only an absolute path under the root matched, so a relative code path skipped the block."""

    def test_a_relative_code_path_is_gated(self):
        for tool in ["Edit", "Write"]:
            self.assertEqual(_run({"tool_name": tool, "tool_input": {"file_path": CODE}, "cwd": ROOT}).returncode, 2, tool)
        inside = {"tool_name": "Edit", "tool_input": {"file_path": "score.rs"}, "cwd": f"{ROOT}/src/core"}
        self.assertEqual(_run(inside).returncode, 2)
        beside = {"tool_name": "Edit", "tool_input": {"file_path": "../src/core/score.rs"}, "cwd": f"{ROOT}/ui"}
        self.assertEqual(_run(beside).returncode, 2)

    def test_a_dot_dot_out_of_a_tests_folder_is_code(self):
        self.assertEqual(_gate([], f"{ROOT}/tests/../{CODE}").returncode, 2)

    def test_relative_test_and_code_edits_make_a_cycle(self):
        lines = _use("Edit", {"file_path": TEST}, cwd=ROOT) + run_tests(False)
        result = _hook(lines, {"tool_name": "Edit", "tool_input": {"file_path": CODE}, "cwd": ROOT})
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_a_relative_path_with_no_absolute_cwd_is_blocked(self):
        for cwd in [None, "src/core"]:
            result = _run({"tool_name": "Edit", "tool_input": {"file_path": "score.rs"}, "cwd": cwd})
            self.assertEqual(result.returncode, 2, cwd)
            self.assertIn("score.rs is a relative path", result.stderr)


if __name__ == "__main__":
    unittest.main()
