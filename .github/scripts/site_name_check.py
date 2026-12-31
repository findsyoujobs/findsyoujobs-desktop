#!/usr/bin/env python3
"""CI check: only the crate `linkedin` knows LinkedIn (coding-agent/specs/12-linkedin-plugin.md, R12.1).

With no argument it reads every file git tracks and fails on a line, or a file
name, that holds "linkedin" in any case. _FREE names the files it skips: the
crate itself, the docs, the agents' files, the tests, and the recorded forms of
employers. ALLOWED names what is left: the switch that builds the crate in, the
candidate's own profile link, which employers' forms ask for, the job boards
that the app can't read yet, and the address whose mails the app reads. An entry
that no file uses fails, so the list stays as short as it can be.

With the path of an app that was built without the crate, it fails if that file
holds the site's address or the crate's name. The candidate's own profile link
is in every build.

Run: python3 .github/scripts/site_name_check.py
     python3 .github/scripts/site_name_check.py target/debug/findsyoujobs
"""

from __future__ import annotations

import os
import re
import subprocess
import sys

from size_check import is_test_file

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
_NAME = re.compile(r"linkedin", re.I)
_FREE = re.compile(r"(crates/linkedin|coding-agent|fixtures|\.claude|\.github)/.*|[^/]+\.md|Cargo\.lock")
_FIELD = r'"linkedin"|\blinkedin:|\.linkedin\b'
ALLOWED = (
    ("the feature that builds the crate in", r"crates/(app|core)/Cargo\.toml", r"linkedin"),
    ("the 1 place that takes the crate", r"crates/core/src/people/site\.rs", r'feature = "linkedin"|findsyoujobs_linkedin::'),
    ("the spec and the design", r"crates/core/src/people/\w+\.rs", r"coding-agent/(specs/12-linkedin-plugin|docs/design/linkedin)\.md"),
    ("the candidate's profile link in the core", r"crates/core/src/(applicant|apply/rules|apply/words)\.rs", rf'{_FIELD}|"linkedin\.com"'),
    ("the candidate's profile link on a resume", r"crates/docs/src/tailor/about\.rs", r"linkedin\.com/in/|\[LinkedIn\]\(\{link\}\)"),
    ("the candidate's profile link on a screen", r"ui/src/(applicant/(Details\.tsx|store\.ts)|api/(schema\.json|types\.ts))", _FIELD),
    ("the label of the candidate's profile link", r"ui/src/i18n/locales/\w+\.json", r'"linkedin": "LinkedIn"'),
    ("a job board that the app can't read yet", r"crates/sources/data/boards\.toml|ui/src/discover/words\.ts", r'^linkedin = \[\]$|linkedin: "LinkedIn"'),
    ("the address whose mails the app reads", r"crates/mail/src/senders\.rs", r'"linkedin\.com"'),
)
_IN_THE_CRATE = (b"https://www.linkedin.com", b"findsyoujobs_linkedin", b"findsyoujobs-linkedin")


def _tracked(root: str) -> list[str]:
    listed = subprocess.run(["git", "-C", root, "ls-files", "-z"], check=True, stdout=subprocess.PIPE).stdout
    return sorted(listed.decode("utf-8").split("\0")[:-1])


def tree_problems(root: str = REPO) -> list[str]:
    problems, used = [], set()
    for path in _tracked(root):
        if _FREE.fullmatch(path) or is_test_file(path):
            continue
        if _NAME.search(path):
            problems.append(f"{path} is named after the site")
        with open(os.path.join(root, path), encoding="utf-8", errors="replace") as handle:
            lines = handle.read().split("\n")
        for number, line in enumerate(lines, 1):
            if not _NAME.search(line):
                continue
            for what, files, words in ALLOWED:
                if re.fullmatch(files, path) and re.search(words, line):
                    used.add(what)
                    line = re.sub(words, "", line)
            if _NAME.search(line):
                problems.append(f"{path}:{number} names the site outside its crate: {line.strip()[:120]}")
    problems += [f"ALLOWED has an entry that no file uses: {what}" for what, _, _ in ALLOWED if what not in used]
    return problems


def binary_problems(path: str) -> list[str]:
    with open(path, "rb") as handle:
        held = handle.read()
    if not held:
        return [f"{path} is empty"]
    found = [part.decode("ascii") for part in _IN_THE_CRATE if part in held]
    return [f"{path} was built without the crate and still holds {', '.join(found)}"] if found else []


def main(arguments: list[str]) -> int:
    problems = [problem for path in arguments for problem in binary_problems(path)] if arguments else tree_problems()
    print("\n".join(problems))
    print(f"{len(problems)} site name problem(s).")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
