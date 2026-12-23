#!/usr/bin/env python3
"""CI check: Kani verified every proof in verify/src, and nothing else.

A cargo-kani that a job left behind, or a Kani that skipped a harness, would
otherwise pass the Kani job with fewer proofs than the source holds. The list
of proofs lives in 1 place: the `#[kani::proof]` functions in verify/src.
Run: python3 .github/scripts/kani_proofs.py <the log of cargo kani>
"""

from __future__ import annotations

import os
import re
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
VERIFY_SRC = os.path.join(REPO, "verify", "src")
_PROOF = re.compile(r"^\s*#\[kani::proof\]\s*$((?:\s*#\[[^\]]*\]\s*$)*)\s*(?:pub(?:\([^)]*\))?\s+)?fn\s+(\w+)", re.M)
_CHECKING = re.compile(r"^Checking harness (\S+)\.\.\.$", re.M)
_VERDICT = re.compile(r"^VERIFICATION:- (SUCCESSFUL|FAILED)$", re.M)


def expected(src: str) -> set[str]:
    names = set()
    for file in sorted(os.listdir(src)):
        if not file.endswith(".rs"):
            continue
        with open(os.path.join(src, file), encoding="utf-8") as handle:
            text = handle.read()
        module = file[: -len(".rs")]
        for match in _PROOF.finditer(text):
            names.add(match.group(2) if module == "lib" else f"{module}::{match.group(2)}")
    return names


def verified(log: str) -> tuple[set[str], set[str]]:
    ran, passed = set(), set()
    checks = list(_CHECKING.finditer(log))
    for index, check in enumerate(checks):
        end = checks[index + 1].start() if index + 1 < len(checks) else len(log)
        ran.add(check.group(1))
        verdicts = _VERDICT.findall(log, check.end(), end)
        if verdicts == ["SUCCESSFUL"]:
            passed.add(check.group(1))
    return ran, passed


def check(proofs: set[str], log: str) -> list[str]:
    if not proofs:
        return ["verify/src holds no #[kani::proof], so the Kani job proves nothing"]
    ran, passed = verified(log)
    errors = [f"Kani did not verify {name}" for name in sorted(proofs - passed)]
    errors += [f"Kani ran {name}, which verify/src does not hold" for name in sorted(ran - proofs)]
    return errors


def main() -> int:
    with open(sys.argv[1], encoding="utf-8") as handle:
        log = handle.read()
    proofs = expected(VERIFY_SRC)
    errors = check(proofs, log)
    if errors:
        print("\n".join(errors))
        return 1
    print(f"Kani verified the {len(proofs)} proofs of verify/src: {', '.join(sorted(proofs))}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
