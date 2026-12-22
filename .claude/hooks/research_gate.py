#!/usr/bin/env python3
"""PreToolUse hook: load the research skill before the first touch of submit-methods.md.

The maintainer, 2026-12-02: the agent ran experiments without a researcher's
discipline, so the vendored skill `scientific-critical-thinking` applies to every
read or write of the doc. The reminder fires once per session, to keep context small.
"""

from __future__ import annotations

import json
import os
import sys
import tempfile

DOC = "submit-methods.md"
REMINDER = (
    "Before you read or write submit-methods.md, invoke the skill `scientific-critical-thinking` once. "
    "For an experiment plan, read its references/experimental_design.md. Control every variable "
    "except the one under test, and give no reason for a sample size the maintainer chose."
)


def main() -> None:
    payload = json.loads(sys.stdin.read())
    if DOC not in json.dumps(payload.get("tool_input", {})):
        return
    folder = os.environ.get("RESEARCH_GATE_DIR", tempfile.gettempdir())
    marker = os.path.join(folder, f"fyj-research-gate-{payload['session_id']}")
    if os.path.exists(marker):
        return
    open(marker, "w").close()
    print(json.dumps({"hookSpecificOutput": {"hookEventName": "PreToolUse", "additionalContext": REMINDER}}))


if __name__ == "__main__":
    main()
