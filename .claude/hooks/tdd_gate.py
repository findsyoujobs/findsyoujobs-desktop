#!/usr/bin/env python3
"""PreToolUse hook: no code edit before a test edit and a run of the tests.

The maintainer wants TDD forced in this repo at all times (2026-10-30). The
hook reads the session transcript in order. A cycle opens when a test file is
edited and the tests then run, red for new behaviour or green for a refactor
pin. Code edits are allowed while a cycle is open. A green run after a code
edit closes the cycle, so the next change needs a new test first.

Design exports and the mockup tools are not product code, so their folder is not
gated.
"""

from __future__ import annotations

import json
import os
import re
import sys

GATED_TOOLS = {"Edit", "Write", "MultiEdit", "NotebookEdit"}
CODE_EXT = {".py", ".rs", ".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".swift", ".kt", ".sh"}
UNGATED_DIRS = ("coding-agent/design/",)

_TEST_NAME = re.compile(r"(^test_.*\.py$|_test\.(py|rs)$|\.(test|spec)\.[cm]?[jt]sx?$)")
_TEST_RUN = re.compile(
    r"\b(pytest|unittest|cargo (test|nextest)|vitest|jest|node --test|go test|swift test|bun test"
    r"|(npm|pnpm|yarn)( run)? test)\b|test_\w+\.py"
)
_RED = re.compile(r"\bFAILED\b|failures=\d|errors=\d|\b[1-9]\d* failed\b")
_GREEN = re.compile(r"\bOK\b|test result: ok|\b\d+ passed\b")


def is_test(rel: str) -> bool:
    parts = rel.split("/")
    return bool(_TEST_NAME.search(parts[-1])) or "tests" in parts[:-1] or "__tests__" in parts[:-1]


def is_gated_code(rel: str | None) -> bool:
    if rel is None or rel.startswith(UNGATED_DIRS) or is_test(rel):
        return False
    return os.path.splitext(rel)[1] in CODE_EXT


def _relative(path: str, root: str) -> str | None:
    root = root.rstrip("/") + "/"
    return path[len(root):] if path.startswith(root) else None


def _text(content) -> str:
    if isinstance(content, str):
        return content
    return "\n".join(b.get("text", "") for b in content or [] if isinstance(b, dict))


def events(lines: list[str], root: str) -> list[str]:
    """The session's steps in order: test, code, red, green."""
    uses, out = {}, []
    for line in lines:
        if not line.strip():
            continue
        content = json.loads(line).get("message", {}).get("content")
        for block in content if isinstance(content, list) else []:
            if block.get("type") == "tool_use":
                uses[block["id"]] = block
            elif block.get("type") == "tool_result" and block.get("tool_use_id") in uses:
                use, failed = uses[block["tool_use_id"]], bool(block.get("is_error"))
                if use["name"] in GATED_TOOLS and not failed:
                    rel = _relative(use["input"].get("file_path") or use["input"].get("notebook_path", ""), root)
                    if rel is not None and is_test(rel):
                        out.append("test")
                    elif is_gated_code(rel):
                        out.append("code")
                elif use["name"] == "Bash" and _TEST_RUN.search(use["input"].get("command", "")):
                    text = _text(block.get("content"))
                    if failed or _RED.search(text):
                        out.append("red")
                    elif _GREEN.search(text):
                        out.append("green")
    return out


def cycle_open(steps: list[str]) -> bool:
    state, edited = "closed", False
    for step in steps:
        if step == "test" and state == "closed":
            state = "written"
        elif step in ("red", "green") and state == "written":
            state, edited = "open", False
        elif step == "code" and state == "open":
            edited = True
        elif step == "green" and state == "open" and edited:
            state = "closed"
    return state == "open"


def main() -> int:
    event = json.load(sys.stdin)
    if event.get("tool_name") not in GATED_TOOLS:
        return 0
    root = os.environ.get("CLAUDE_PROJECT_DIR") or event.get("cwd", "")
    tool_input = event.get("tool_input", {})
    rel = _relative(tool_input.get("file_path") or tool_input.get("notebook_path", ""), root)
    if not is_gated_code(rel):
        return 0
    try:
        with open(event["transcript_path"], encoding="utf-8") as handle:
            steps = events(handle.readlines(), root)
    except (OSError, KeyError, ValueError):
        steps = []
    if cycle_open(steps):
        return 0
    print(
        f"TDD gate (AGENTS.md rule 7): {rel} is code. Write the test first. Edit a test file, "
        "run the tests and watch the new test fail for the right reason, then edit the code. "
        "For a refactor, pin the behaviour with a characterization test and run it first.",
        file=sys.stderr,
    )
    return 2


if __name__ == "__main__":
    sys.exit(main())
