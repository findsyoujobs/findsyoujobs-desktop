#!/usr/bin/env python3
"""The jobs of ci.yml that a change can affect: rust, ui and kani.

This file holds the only list of which paths affect which job. The first
pattern that matches a path decides it. A path that no pattern matches runs
every job, and so does an empty change, so a new folder is safe until someone
lists it. The UI job depends on every crate that crates/schema compiles, since
its codegen builds that crate. The Rust job depends on the generated files that
crates/schema's tests read. test_scope.py checks both against the tree.

Each job runs this script itself and skips its later steps. A required check
whose job depends on a failed job counts as skipped, which GitHub accepts as
passed.

The change is what HEAD holds since it left the base, so a base that moved on
adds nothing to it.

It runs before setup-python, on the Python of each runner, 3.9 on macOS.

Run in CI: python3 .github/scripts/scope.py <base commit>
"""

from __future__ import annotations

import re
import subprocess
import sys

JOBS = ("rust", "ui", "kani")
DOCS = re.compile(r"(coding-agent|docs)/|[^/]+\.md$|LICENSE$")
AFFECTS = (
    (DOCS, ()),
    (re.compile(r"crates/app/|crates/[^/]+/tests/|clippy\.toml$"), ("rust",)),
    (re.compile(r"verify/"), ("rust", "kani")),
    (re.compile(r"ui/src/api/(schema\.json|types\.ts)$|ui/scripts/"), ("rust", "ui")),
    (re.compile(r"ui/|pnpm-lock\.yaml$|eslint\.config\.mjs$"), ("ui",)),
)


def _affected(path: str) -> tuple[str, ...]:
    return next((jobs for pattern, jobs in AFFECTS if pattern.match(path)), JOBS)


def jobs(changed: list[str]) -> set[str]:
    return {job for path in changed for job in _affected(path)} if changed else set(JOBS)


def main() -> int:
    command = ["git", "diff", "--name-only", "--no-renames", "-z", f"{sys.argv[1]}...HEAD"]
    changed = subprocess.run(command, check=True, stdout=subprocess.PIPE).stdout.decode("utf-8").split("\0")[:-1]
    needed = jobs(changed)
    for path in changed:
        print(f"{path}: {', '.join(_affected(path)) or 'no job'}", file=sys.stderr)
    for job in JOBS:
        print(f"{job}={str(job in needed).lower()}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
