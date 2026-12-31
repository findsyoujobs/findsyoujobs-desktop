#!/usr/bin/env python3
"""CI check: the root Cargo.toml sets the required lints, and every workspace crate takes them.

The root Cargo.toml's `[workspace.lints]` holds the bans and the `unsafe` rule.
REQUIRED_LINTS lists them: coding-agent/docs/verify.md section 5 rule 6, and
bans B1, B2 and B5 of the rules table in coding-agent/agents/ci-and-merge.md. A
lint missing from the root, or set at a weaker level, fails the check. A crate
gets the lints only through `[lints] workspace = true`, and a crate without that
line skips every ban with no warning. The check reads every crate under crates/ and every crate
the root's `members` names, such as `verify`, the crate of the Kani proofs.

Run: python3 .github/scripts/crate_lints.py
"""

from __future__ import annotations

import glob
import os
import sys
import tomllib

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
REQUIRED_LINTS = {
    "rust": {"unsafe_code": "forbid", "unused_must_use": "deny"},
    "clippy": {
        "allow_attributes_without_reason": "deny",
        "assertions_on_constants": "deny",
        "dbg_macro": "deny",
        "disallowed_methods": "deny",
        "expect_used": "deny",
        "let_underscore_must_use": "deny",
        "panic": "deny",
        "todo": "deny",
        "unimplemented": "deny",
        "unwrap_used": "deny",
    },
}


def _manifest(root: str, path: str, problems: list[str]) -> dict | None:
    with open(path, "rb") as handle:
        try:
            return tomllib.load(handle)
        except tomllib.TOMLDecodeError as error:
            problems.append(f"{os.path.relpath(path, root)} is not valid TOML: {error}")
            return None


def _workspace_problems(workspace: dict) -> list[str]:
    lints = workspace.get("workspace", {}).get("lints", {})
    return [
        f'Cargo.toml [workspace.lints.{table}] lacks {lint} = "{level}"'
        for table, levels in REQUIRED_LINTS.items()
        for lint, level in levels.items()
        if lints.get(table, {}).get(lint) != level
    ]


def check(root: str = REPO) -> list[str]:
    problems: list[str] = []
    workspace = _manifest(root, os.path.join(root, "Cargo.toml"), problems)
    members = []
    if workspace is not None:
        problems += _workspace_problems(workspace)
        members = workspace.get("workspace", {}).get("members", [])
    crates = glob.glob(os.path.join(root, "crates", "*", "Cargo.toml"))
    if not crates:
        problems.append("No crate under crates/ has a Cargo.toml")
    manifests = set(crates)
    for member in members:
        manifests.update(glob.glob(os.path.join(root, member, "Cargo.toml")))
    for path in sorted(manifests):
        crate = _manifest(root, path, problems)
        if crate is not None and crate.get("lints") != {"workspace": True}:
            problems.append(f"{os.path.relpath(path, root)} lacks [lints] workspace = true")
    return problems


def main(root: str = REPO) -> int:
    problems = check(root)
    print("\n".join(problems))
    print(f"{len(problems)} crate lint problem(s).")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
