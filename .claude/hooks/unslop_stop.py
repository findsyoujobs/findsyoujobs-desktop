#!/usr/bin/env python3
"""Stop hook: lint the agent's reply for this turn against AGENTS.md rule 1.

The prompt hook (unslop.sh) states the rules, and replies still broke them
(maintainer, 2026-10-29). This hook reads every text block the agent wrote since
the last prompt and runs doclint's checks, plus semicolons and arrows, which
replies must not carry. On a problem it exits 2, so the agent rewrites once.
"""

from __future__ import annotations

import json
import os
import re
import sys

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", ".github", "scripts"))
lint_text = __import__("doclint").lint_text

_CODE_RE = re.compile(r"`[^`]*`|https?://\S+|\]\([^)]*\)")


def _is_prompt(entry: dict) -> bool:
    """A loaded skill's text is a meta user entry inside the same turn."""
    if entry.get("type") != "user" or entry.get("isMeta"):
        return False
    content = entry.get("message", {}).get("content")
    if isinstance(content, str):
        return True
    return any(block.get("type") != "tool_result" for block in content or [])


def turn_text(lines: list[str]) -> str:
    entries = [json.loads(line) for line in lines if line.strip()]
    start = max((i for i, e in enumerate(entries) if _is_prompt(e)), default=-1)
    texts = []
    for entry in entries[start + 1 :]:
        if entry.get("type") != "assistant":
            continue
        for block in entry.get("message", {}).get("content") or []:
            if isinstance(block, dict) and block.get("type") == "text":
                texts.append(block["text"])
    return "\n\n".join(texts)


def reply_problems(text: str) -> list[tuple[int, str]]:
    problems = lint_text(text)
    in_fence = False
    for number, line in enumerate(text.splitlines(), start=1):
        if line.lstrip().startswith("```"):
            in_fence = not in_fence
            continue
        prose = _CODE_RE.sub(" ", line)
        if in_fence:
            continue
        if ";" in prose:
            problems.append((number, "semicolon"))
        if "→" in prose or "->" in prose:
            problems.append((number, "arrow"))
    return sorted(problems)


def main() -> int:
    event = json.load(sys.stdin)
    if event.get("stop_hook_active"):
        return 0
    with open(event["transcript_path"], encoding="utf-8") as handle:
        text = turn_text(handle.readlines())
    problems = reply_problems(text)
    if not problems:
        return 0
    lines = text.splitlines()
    report = [f"- {problem}: {lines[n - 1].strip()[:120]}" for n, problem in problems]
    print(
        "Your reply breaks AGENTS.md rule 1. Rewrite the reply with these fixed:\n" + "\n".join(report),
        file=sys.stderr,
    )
    return 2


if __name__ == "__main__":
    sys.exit(main())
