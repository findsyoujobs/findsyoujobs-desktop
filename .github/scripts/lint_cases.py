#!/usr/bin/env python3
"""CI check: every ban fires on the real past mistake that caused it.

Each case under lint/cases/ is code from a commit that made the mistake, named
in its file name. A name that ends in `_pr<n>` holds code from the review of
pull request n, which found a way around the ban. The check runs Clippy and ESLint on the cases and fails when
a case does not raise its rule. A rule we configure must also carry its ban's
id in the message, and a built-in lint keeps its own message. A ban that
stops firing protects nothing, so this check runs on every pull request.

`b2_waits.rs` comes from no commit. It calls each path of WAITS, which are the
paths clippy.toml bans under B2. `allow-invalid` there hides a path that names
nothing, such as a typo, so each path must fire in that file by its own name.
Clippy names a function by the crate that defines it, so WAITS holds no
re-export. `b2_pending_reexport.rs` calls 1 wait through a re-export instead.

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
    ("lint/cases/rust/src/b2_waits.rs", "clippy::disallowed_methods", "B2"),
    ("lint/cases/rust/src/b2_pending_reexport.rs", "clippy::disallowed_methods", "B2"),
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
B2_WAITS = "lint/cases/rust/src/b2_waits.rs"
WAITS = [
    "std::thread::sleep",
    "std::thread::sleep_ms",
    "tokio::time::sleep",
    "tokio::time::sleep_until",
    "tokio::time::timeout",
    "tokio::time::timeout_at",
    "tokio::time::interval",
    "tokio::time::interval_at",
    "std::future::pending",
    "futures_util::future::pending",
    "std::thread::park_timeout",
    "std::thread::park_timeout_ms",
    "std::sync::mpsc::Receiver::recv_timeout",
    "tokio::sync::mpsc::Sender::send_timeout",
    "tokio::runtime::Runtime::shutdown_timeout",
    "std::sync::Condvar::wait_timeout",
    "std::sync::Condvar::wait_timeout_while",
    "std::sync::Condvar::wait_timeout_ms",
    "dispatch2::DispatchQueue::after",
]
MACOS_CRATES = ("dispatch2::",)


def missing(cases, found: set[tuple[str, str, str]]) -> list[str]:
    return [
        f"{path}: {rule} with ban {ban} did not fire"
        for path, rule, ban in cases
        if not any(p == path and r == rule and (rule in BUILT_IN or f"ban {ban}:" in m) for p, r, m in found)
    ]


def silent_waits(waits: list[str], found: set[tuple[str, str, str]], system: str) -> list[str]:
    fired = [m for file, rule, m in found if file == B2_WAITS and rule == "clippy::disallowed_methods" and "ban B2:" in m]
    return [
        f"{path} fired no ban B2"
        for path in waits
        if (system == "darwin" or not path.startswith(MACOS_CRATES)) and not any(f"`{path}`" in m for m in fired)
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
    found = clippy_found(clippy.stdout) | eslint_found(eslint.stdout)
    silent, waits = missing(CASES, found), silent_waits(WAITS, found, sys.platform)
    print("\n".join(silent + waits))
    print(f"{len(CASES) - len(silent)} of {len(CASES)} bans fired on their past mistakes.")
    return 1 if silent + waits else 0


if __name__ == "__main__":
    sys.exit(main())
