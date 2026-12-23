#!/usr/bin/env python3
"""CI check: every ban fires on the real past mistake that caused it.

Each case under lint/cases/ is code from a commit that made the mistake, named
in its file name. A name that ends in `_pr<n>` holds code from the review of
pull request n, which found a way around the ban. The check runs Clippy and ESLint on the cases and fails when
a case does not raise its rule. A rule we configure must also carry its ban's
id in the message, and a built-in lint keeps its own message. A ban that
stops firing protects nothing, so this check runs on every pull request.

Run: python3 .github/scripts/lint_cases.py
"""

from __future__ import annotations

import json
import os
import subprocess
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

CASES = [
    ("lint/cases/rust/src/emit_173aa7a.rs", "clippy::let_underscore_must_use", "B1"),
    ("lint/cases/ts/get_job_c241680.ts", "no-restricted-syntax", "B1"),
    ("lint/cases/ts/promise_34b9ccd.ts", "no-restricted-syntax", "B1"),
    ("lint/cases/rust/src/identity_pr17.rs", "clippy::assertions_on_constants", "B5"),
    ("lint/cases/ts/app_test_pr17.tsx", "no-constant-condition", "B5"),
    ("lint/cases/rust/src/boot_grace_2685b00.rs", "clippy::disallowed_methods", "B2"),
    ("lint/cases/ts/handshake_6a78b5a.ts", "no-restricted-globals", "B2"),
    ("lint/cases/ts/place_box_82a0be2.ts", "no-restricted-globals", "B2"),
    ("lint/cases/ts/url_bar_ca3607e.tsx", "no-restricted-imports", "B3"),
    ("lint/cases/ts/tracker_menu_c241680.tsx", "no-restricted-syntax", "B3"),
    ("lint/cases/ts/open_external_808cf34.ts", "no-restricted-syntax", "B4"),
    ("lint/cases/ts/app_version_9bbb4dd.ts", "no-restricted-syntax", "B4"),
    ("lint/cases/ts/built_global_pr10.ts", "no-restricted-syntax", "B4"),
    ("lint/cases/ts/glob_pr10.ts", "no-restricted-syntax", "B4"),
    ("lint/cases/ts/import_spec_pr10.ts", "no-restricted-syntax", "B4"),
    ("lint/cases/ts/locale_coverage_0a2e5f5.test.ts", "no-restricted-syntax", "B4"),
    ("lint/cases/ts/node_modules_path_pr10.ts", "no-restricted-syntax", "B4"),
    ("lint/cases/ts/require_pr10.ts", "no-restricted-globals", "B4"),
    ("lint/cases/ts/sidecar_764f6e2.ts", "no-restricted-syntax", "B4"),
    ("lint/cases/ts/tauri_global_pr10.ts", "no-restricted-syntax", "B4"),
    ("lint/cases/ts/uses_hide_pr10.ts", "no-restricted-syntax", "B4"),
]


BUILT_IN = {"clippy::assertions_on_constants", "clippy::let_underscore_must_use", "no-constant-condition"}


def missing(cases, found: set[tuple[str, str, str]]) -> list[str]:
    return [
        f"{path}: {rule} with ban {ban} did not fire"
        for path, rule, ban in cases
        if not any(p == path and r == rule and (rule in BUILT_IN or f"ban {ban}:" in m) for p, r, m in found)
    ]


def clippy_found(output: str) -> set[tuple[str, str, str]]:
    found = set()
    for line in output.splitlines():
        record = json.loads(line)
        message = record.get("message") or {}
        code = (message.get("code") or {}).get("code")
        if record.get("reason") == "compiler-message" and code:
            for span in message["spans"]:
                if span["is_primary"]:
                    found.add((span["file_name"], code, message["rendered"]))
    return found


def eslint_found(output: str) -> set[tuple[str, str, str]]:
    return {
        (os.path.relpath(result["filePath"], REPO), m["ruleId"], m["message"])
        for result in json.loads(output)
        for m in result["messages"]
        if m.get("ruleId")
    }


def main() -> int:
    clippy = subprocess.run(
        ["cargo", "clippy", "--quiet", "-p", "lint-cases", "--message-format=json"],
        cwd=REPO, capture_output=True, text=True,
    )
    eslint = subprocess.run(["npm", "run", "--silent", "cases"], cwd=os.path.join(REPO, "lint"), capture_output=True, text=True)
    if not eslint.stdout.strip():
        print(eslint.stderr)
        return 1
    problems = missing(CASES, clippy_found(clippy.stdout) | eslint_found(eslint.stdout))
    print("\n".join(problems))
    print(f"{len(CASES) - len(problems)} of {len(CASES)} bans fired on their past mistakes.")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
