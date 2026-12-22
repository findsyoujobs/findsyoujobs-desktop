"""Doc lint: the hard rules of coding-agent/AGENTS.md rule 1, checked by CI.

Fails on an em dash, a section symbol, a banned word or phrase, or a negative
parallelism. Fenced code, inline code and URLs are skipped. A line that ends
with <!-- voice-ok --> is skipped, for the rare case where a banned word is the
only right word. Third-party text carried unchanged (THIRD_PARTY_NOTICES.md)
is skipped.

Usage: python3 .github/scripts/doclint.py [files...]  (default: every tracked .md)
"""

from __future__ import annotations

import re
import subprocess
import sys

BANNED_WORDS = """
delve realm harness unlock tapestry paradigm cutting-edge revolutionize
intricate intricacies showcasing crucial pivotal surpass meticulously vibrant
unparalleled underscore commendable meticulous emphasize boast groundbreaking
align foster showcase enhance holistic garner accentuate pioneering trailblazing
unleash versatile transformative redefine seamless optimize scalable robust
breakthrough empower streamline frictionless elevate adaptive effortless
data-driven insightful proactive mission-critical visionary disruptive reimagine
unprecedented intuitive leading-edge synergize democratize accelerate
state-of-the-art dynamic immersive predictive transparent proprietary integrated
plug-and-play turnkey future-proof paradigm-shifting supercharge enduring
interplay valuable captivate leverage synergy innovative game-changer testament
utilize facilitate substrate locus nexus bedrock flywheel endgame gold-plating
""".split()

BANNED_PHRASES = [
    "in order to",
    "it's important to note",
    "it's worth noting",
    "let's dive in",
    "at the end of the day",
    "moving forward",
    "in other words",
    "furthermore",
    "additionally",
    "moreover",
    "that being said",
    "with that in mind",
    "on top of that",
    "straightforward",
    "due to the fact that",
    "it is important to note",
    "north star",
]

SKIP_FILES = {"LICENSE", ".claude/skills/unslop/SKILL.md"}
SKIP_DIRS = (".claude/skills/scientific-critical-thinking/",)

_WORD_RE = re.compile(
    r"(?<![\w-])(" + "|".join(re.escape(w) for w in BANNED_WORDS) + r")(?![\w-])",
    re.IGNORECASE,
)
_NEGATIVE_PARALLEL_RES = [
    re.compile(r"\b(?:isn't|is not|aren't|are not|wasn't|was not)\b[^.!?]*[.!?]\s+(?:It's|It is|This is|That's|That is|They're|They are)\b"),
    re.compile(r"\bnot (?:just |only |about )?(?:a |an |the )?[\w-]+(?: [\w-]+){0,4}, (?:it's|it is|but)\b", re.IGNORECASE),
    re.compile(r"\bnot only\b[^.!?]*\bbut also\b", re.IGNORECASE),
    re.compile(r"\bLess [\w-]+(?: [\w-]+)?, more\b"),
]
_INLINE_CODE_RE = re.compile(r"`[^`]*`")
_URL_RE = re.compile(r"https?://\S+|\]\([^)]*\)")


def lint_text(text: str) -> list[tuple[int, str]]:
    """Return (line number, problem) for each line that breaks a hard rule."""
    problems: list[tuple[int, str]] = []
    in_fence = False
    for number, line in enumerate(text.splitlines(), start=1):
        if line.lstrip().startswith("```"):
            in_fence = not in_fence
            continue
        if in_fence or line.rstrip().endswith("<!-- voice-ok -->"):
            continue
        prose = _URL_RE.sub(" ", _INLINE_CODE_RE.sub(" ", line))
        if "—" in prose:
            problems.append((number, "em dash"))
        if "§" in prose:
            problems.append((number, "section symbol"))
        lowered = prose.lower()
        for phrase in BANNED_PHRASES:
            if phrase in lowered:
                problems.append((number, f"banned phrase: {phrase}"))
        if any(rx.search(prose) for rx in _NEGATIVE_PARALLEL_RES):
            problems.append((number, "negative parallelism"))
        for match in _WORD_RE.finditer(prose):
            problems.append((number, f"banned word: {match.group(1).lower()}"))
    return problems


def _tracked_markdown() -> list[str]:
    out = subprocess.run(
        ["git", "ls-files", "*.md"], capture_output=True, text=True, check=True
    ).stdout
    return [path for path in out.splitlines() if path]


def main(argv: list[str]) -> int:
    paths = argv or _tracked_markdown()
    failures = 0
    for path in paths:
        if path in SKIP_FILES or path.startswith(SKIP_DIRS):
            continue
        with open(path, encoding="utf-8") as handle:
            for number, problem in lint_text(handle.read()):
                print(f"{path}:{number}: {problem}")
                failures += 1
    if failures:
        print(f"{failures} doc lint problem(s). Rules: coding-agent/AGENTS.md rule 1")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
