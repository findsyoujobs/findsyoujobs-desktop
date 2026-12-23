#!/usr/bin/env python3
"""CI check: a mutation run passes only when every mutant in the changed code was caught.

StrykerJS and cargo-mutants each exit 0 on runs that prove nothing. When a
setting hides every changed file, StrykerJS mutates 0 files, scores the run as
NaN, and NaN is not below its break threshold. When a setting hides 1 of 2
changed files, the other file alone sets the score. StrykerJS also counts a
timeout as a detected mutant. This check reads each mutant's own outcome and
fails:

- a StrykerJS run that mutated fewer files than the change names,
- a survived, uncovered, ignored or timed-out StrykerJS mutant,
- a StrykerJS run whose mutants all failed to compile or start,
- a missed or timed-out cargo-mutants mutant, and a baseline that failed,
- a cargo-mutants run with no viable mutant whose change no test notices,
- a summary that counts an unviable mutant as caught.

A changed file with nothing to mutate, such as a file of only types, passes:
StrykerJS counts it as mutated with 0 mutants, and the check prints its name.
The count is in StrykerJS's log and not in its report.

An unviable mutant, one that does not compile, is neither caught nor missed.
cargo-mutants writes no outcomes.json when no mutant sits on the changed
lines. That passes only when its log says so.

cargo-mutants can't build a mutant of a function that returns a type with no
`Default`. On 2026-12-23 that was 6 of the 18 functions in crates/, both actions
among them. So when no mutant of a change is viable, this check tries 1 of its
own: it undoes the change to every product file under crates/, keeps the tests,
and runs them. If they all pass, no test covers the change. If 1 fails or no
longer compiles, a test needs the change.

Run: python3 .github/scripts/mutation_check.py stryker <mutation.json> <log> "<changed files>"
     python3 .github/scripts/mutation_check.py cargo <output folder> <log> <base commit>
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys

STRYKER_CAUGHT = {"Killed"}
STRYKER_UNVIABLE = {"CompileError", "RuntimeError"}
CARGO_CAUGHT = "CaughtMutant"
CARGO_UNVIABLE = "Unviable"
CARGO_NO_MUTANTS = ("No mutants to filter", "Diff file is empty", "Diff changes no Rust source files")
_INSTRUMENTED = re.compile(r"Instrumented (\d+) source file\(s\)")


def _statuses(report: dict) -> list[str]:
    return [mutant["status"] for entry in report["files"].values() for mutant in entry["mutants"]]


def _without_mutants(report: dict, changed: list[str]) -> list[str]:
    return [path for path in changed if path not in report["files"]]


def stryker_problems(report: dict, log: str, changed: list[str]) -> list[str]:
    instrumented = _INSTRUMENTED.search(log)
    if not instrumented:
        return ["StrykerJS's log has no `Instrumented <n> source file(s)` line, so nothing shows which files it mutated"]
    problems = []
    if int(instrumented.group(1)) != len(changed):
        problems.append(
            f"StrykerJS mutated {instrumented.group(1)} of the {len(changed)} changed files. It made no mutant in "
            f"{', '.join(_without_mutants(report, changed))}. A setting in .github/stryker.config.mjs hides a changed file"
        )
    for path, entry in report["files"].items():
        for mutant in entry["mutants"]:
            if mutant["status"] not in STRYKER_CAUGHT | STRYKER_UNVIABLE:
                line = mutant["location"]["start"]["line"]
                problems.append(f"{path}:{line}: {mutant['mutatorName']} {mutant['status']}")
    statuses = _statuses(report)
    if statuses and set(statuses) <= STRYKER_UNVIABLE:
        problems.append(f"StrykerJS could not run any of its {len(statuses)} mutants, so no test was tried")
    return problems


def cargo_problems(outcomes: dict | None, log: str) -> list[str]:
    if outcomes is None:
        if any(reason in log for reason in CARGO_NO_MUTANTS):
            return []
        return ["cargo-mutants wrote no outcomes.json and did not say that no mutant sits on the changed lines"]
    problems = []
    caught = unviable = 0
    for outcome in outcomes["outcomes"]:
        if outcome["scenario"] == "Baseline":
            if outcome["summary"] != "Success":
                problems.append(f"The unmutated tree did not pass its tests: {outcome['summary']}")
            continue
        caught += outcome["summary"] == CARGO_CAUGHT
        unviable += outcome["summary"] == CARGO_UNVIABLE
        if outcome["summary"] not in (CARGO_CAUGHT, CARGO_UNVIABLE):
            problems.append(f"{outcome['scenario']['Mutant']['name']}: {outcome['summary']}")
    if (outcomes["caught"], outcomes["unviable"]) != (caught, unviable):
        problems.append(
            f"outcomes.json counts {outcomes['caught']} caught and {outcomes['unviable']} unviable, "
            f"but its mutants show {caught} caught and {unviable} unviable"
        )
    return problems


def undone_problems(outcomes: dict, base: str) -> list[str]:
    """With no viable mutant, whether every test passes once the product under crates/ is as it was at `base`."""
    if outcomes["unviable"] != outcomes["total_mutants"]:
        return []
    product = subprocess.run(
        ["git", "diff", "--binary", base, "HEAD", "--", "crates", ":!crates/*/tests/*"], check=True, capture_output=True
    ).stdout
    subprocess.run(["git", "apply", "--reverse"], input=product, check=True)
    try:
        noticed = subprocess.run(["cargo", "test", "--workspace"]).returncode != 0
    finally:
        subprocess.run(["git", "apply"], input=product, check=True)
    if noticed:
        return []
    return [
        f"cargo-mutants could not build any of its {outcomes['total_mutants']} mutants, and every test passes with the change "
        "undone, so no test covers it. Test what the change does. If it changes no behaviour, derive Default on the type the "
        "function returns, so that cargo-mutants can build a mutant"
    ]


def _stryker_summary(report: dict, changed: list[str]) -> str:
    statuses, empty = _statuses(report), _without_mutants(report, changed)
    killed = sum(status in STRYKER_CAUGHT for status in statuses)
    summary = f"{len(statuses)} mutants in {len(changed)} files: {killed} killed"
    return f"{summary}. No code to mutate in: {', '.join(empty)}" if empty else summary


def _cargo_summary(outcomes: dict) -> str:
    return f"{outcomes['total_mutants']} mutants: {outcomes['caught']} caught, {outcomes['unviable']} unviable"


def _read(path: str) -> str:
    with open(path, encoding="utf-8") as handle:
        return handle.read()


def main() -> int:
    tool = sys.argv[1]
    if tool == "stryker":
        with open(sys.argv[2], encoding="utf-8") as handle:
            report = json.load(handle)
        changed = sys.argv[4].split()
        problems = stryker_problems(report, _read(sys.argv[3]), changed)
        if not problems:
            print(_stryker_summary(report, changed))
    elif tool == "cargo":
        path = os.path.join(sys.argv[2], "mutants.out", "outcomes.json")
        outcomes = None
        if os.path.exists(path):
            with open(path, encoding="utf-8") as handle:
                outcomes = json.load(handle)
            print(_cargo_summary(outcomes))
        problems = cargo_problems(outcomes, _read(sys.argv[3]))
        if outcomes and not problems:
            problems = undone_problems(outcomes, sys.argv[4])
    else:
        raise SystemExit(f"mutation_check.py knows no tool {tool!r}: use stryker or cargo")
    print("\n".join(problems))
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
