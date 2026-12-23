"""Tests for .github/scripts/mutation_check.py. Run: python3 -m unittest discover .github/scripts"""

import json
import os
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(__file__))
mutation_check = __import__("mutation_check")

SCRIPT = os.path.join(os.path.dirname(__file__), "mutation_check.py")
MAIN, APP, TYPES = "ui/src/main.tsx", "ui/src/App.tsx", "ui/src/api/types.ts"
UNTRIED = "StrykerJS could not run any of its 1 mutants, so no test was tried"


def log(files: int, mutants: int = 0) -> str:
    """The 2 log lines that StrykerJS 10.1.1 prints for a run, with its colors."""
    return (
        f"\x1b[32m18:46:05 (7954) INFO ProjectReader\x1b[39m Found {files} of 127 file(s) to be mutated.\n"
        f"\x1b[32m18:46:05 (7954) INFO Instrumenter\x1b[39m Instrumented {files} source file(s) with {mutants} mutant(s)\n"
    )


def hidden(count: int, total: int, *files: str) -> str:
    return (
        f"StrykerJS mutated {count} of the {total} changed files. It made no mutant in {', '.join(files)}. "
        "A setting in .github/stryker.config.mjs hides a changed file"
    )


def stryker(*mutants: tuple[str, int, str]) -> dict:
    files: dict[str, dict] = {}
    for path, line, status in mutants:
        mutant = {"mutatorName": "StringLiteral", "status": status, "location": {"start": {"line": line, "column": 1}}}
        files.setdefault(path, {"mutants": []})["mutants"].append(mutant)
    return {"schemaVersion": "2", "files": files}


def cargo(*summaries: str, **counts: int) -> dict:
    outcomes = [{"scenario": "Baseline", "summary": "Success"}]
    for index, summary in enumerate(summaries):
        outcomes.append({"scenario": {"Mutant": {"name": f"crates/core/src/app.rs:{index + 1}:5: replace f"}}, "summary": summary})
    totals = {
        "total_mutants": len(summaries),
        "caught": summaries.count("CaughtMutant"),
        "missed": summaries.count("MissedMutant"),
        "timeout": summaries.count("Timeout"),
        "unviable": summaries.count("Unviable"),
    }
    return {"outcomes": outcomes, **totals, **counts}


class Stryker(unittest.TestCase):
    """Grok's review of pull request 17, finding 3: `MUTATE=ui/src/main.tsx` mutated 0 files, scored NaN and exited 0."""

    def problems(self, report: dict, *changed: str, instrumented: int | None = None) -> list[str]:
        return mutation_check.stryker_problems(report, log(len(changed) if instrumented is None else instrumented), list(changed))

    def test_the_reviewers_run_that_mutated_0_files_fails(self):
        self.assertEqual(self.problems(stryker(), MAIN, instrumented=0), [hidden(0, 1, MAIN)])

    def test_a_hidden_file_beside_a_mutated_1_fails_although_the_score_is_100(self):
        self.assertEqual(self.problems(stryker((APP, 5, "Killed")), MAIN, APP, instrumented=1), [hidden(1, 2, MAIN)])

    def test_a_file_of_only_types_passes_because_stryker_read_it_and_found_nothing_to_mutate(self):
        self.assertEqual(self.problems(stryker(), TYPES), [])

    def test_a_log_that_does_not_count_the_mutated_files_fails(self):
        self.assertEqual(
            mutation_check.stryker_problems(stryker((APP, 5, "Killed")), "Done in 4 seconds.\n", [APP]),
            ["StrykerJS's log has no `Instrumented <n> source file(s)` line, so nothing shows which files it mutated"],
        )

    def test_every_mutant_killed_passes(self):
        self.assertEqual(self.problems(stryker((MAIN, 7, "Killed"), (MAIN, 8, "Killed")), MAIN), [])

    def test_a_timeout_fails_although_stryker_scores_it_as_detected(self):
        self.assertEqual(
            self.problems(stryker((MAIN, 7, "Killed"), (MAIN, 8, "Timeout")), MAIN), ["ui/src/main.tsx:8: StringLiteral Timeout"]
        )

    def test_a_survivor_no_coverage_and_an_ignored_mutant_fail(self):
        self.assertEqual(
            self.problems(stryker((APP, 3, "Survived"), (APP, 4, "NoCoverage"), (APP, 5, "Ignored")), APP),
            [
                "ui/src/App.tsx:3: StringLiteral Survived",
                "ui/src/App.tsx:4: StringLiteral NoCoverage",
                "ui/src/App.tsx:5: StringLiteral Ignored",
            ],
        )

    def test_a_run_whose_only_mutant_did_not_compile_fails(self):
        self.assertEqual(self.problems(stryker((APP, 3, "CompileError")), APP), [UNTRIED])

    def test_an_unviable_mutant_beside_a_killed_one_passes(self):
        self.assertEqual(self.problems(stryker((APP, 3, "CompileError"), (APP, 4, "Killed")), APP), [])


class CargoMutants(unittest.TestCase):
    def test_caught_and_unviable_mutants_pass(self):
        self.assertEqual(mutation_check.cargo_problems(cargo("CaughtMutant", "Unviable"), ""), [])

    def test_a_missed_mutant_and_a_timeout_fail(self):
        self.assertEqual(
            mutation_check.cargo_problems(cargo("MissedMutant", "Timeout", "CaughtMutant"), ""),
            ["crates/core/src/app.rs:1:5: replace f: MissedMutant", "crates/core/src/app.rs:2:5: replace f: Timeout"],
        )

    def test_an_unviable_mutant_counted_as_caught_fails(self):
        self.assertEqual(
            mutation_check.cargo_problems(cargo("CaughtMutant", "Unviable", caught=2, unviable=0), ""),
            ["outcomes.json counts 2 caught and 0 unviable, but its mutants show 1 caught and 1 unviable"],
        )

    def test_a_failed_baseline_fails(self):
        outcomes = cargo("CaughtMutant")
        outcomes["outcomes"][0]["summary"] = "Failure"
        self.assertEqual(mutation_check.cargo_problems(outcomes, ""), ["The unmutated tree did not pass its tests: Failure"])

    def test_no_outcomes_passes_only_when_cargo_mutants_says_why(self):
        for log in (" INFO No mutants to filter\n", " INFO Diff file is empty\n", " INFO Diff changes no Rust source files\n"):
            with self.subTest(log=log):
                self.assertEqual(mutation_check.cargo_problems(None, log), [])
        self.assertEqual(
            mutation_check.cargo_problems(None, " INFO Auto-set test timeout to 26s\n"),
            ["cargo-mutants wrote no outcomes.json and did not say that no mutant sits on the changed lines"],
        )


class NoViableMutant(unittest.TestCase):
    """Grok's second review of pull request 17, finding 1: `1 mutant tested: 1 unviable` passed.

    A stand-in for cargo plays 2 tests: the product has the name after `assert=`, and the bundle has the product's name.
    """

    PRODUCT, BUNDLE, TEST = "crates/core/src/lib.rs", "crates/app/tauri.conf.json", "crates/core/tests/identity.rs"
    CARGO = f"#!/bin/sh\ngrep -q \"$(sed -n 's/^assert=//p' {TEST})\" {PRODUCT} && cmp -s {PRODUCT} {BUNDLE}\n"

    def run_check(self, product: tuple[str, str], test: tuple[str, str], *summaries: str) -> subprocess.CompletedProcess:
        """The check's run on a commit that takes the product's name and the test from the first text to the second."""
        root = tempfile.mkdtemp()
        git = ["git", "-C", root, "-c", "user.email=a@b", "-c", "user.name=a"]
        subprocess.run([*git, "init", "-q"], check=True)
        for at in (0, 1):
            for path, text in ((self.PRODUCT, product[at]), (self.BUNDLE, product[at]), (self.TEST, test[at])):
                os.makedirs(os.path.dirname(os.path.join(root, path)), exist_ok=True)
                with open(os.path.join(root, path), "w", encoding="utf-8") as handle:
                    handle.write(f"{text}\n")
            subprocess.run([*git, "add", "-A"], check=True)
            subprocess.run([*git, "commit", "-q", "-m", "x"], check=True)
        out = tempfile.mkdtemp()
        os.makedirs(os.path.join(out, "mutants.out"))
        for name, text in (("mutants.out/outcomes.json", json.dumps(cargo(*summaries))), ("log", ""), ("cargo", self.CARGO)):
            with open(os.path.join(out, name), "w", encoding="utf-8") as handle:
                handle.write(text)
        os.chmod(os.path.join(out, "cargo"), 0o755)
        result = subprocess.run(
            [sys.executable, SCRIPT, "cargo", out, os.path.join(out, "log"), "HEAD~1"],
            cwd=root, capture_output=True, text=True, env={**os.environ, "PATH": f"{out}:{os.environ['PATH']}"},
        )
        self.assertEqual(subprocess.run([*git, "status", "--short"], check=True, capture_output=True, text=True).stdout, "")
        return result

    def test_the_reviewers_name_change_with_its_assertion_gone_fails(self):
        result = self.run_check(("jobs", "hacked"), ("assert=jobs", "if false"), "Unviable")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("cargo-mutants could not build any of its 1 mutants, and every test passes with the change undone, so no test covers it", result.stdout)

    def test_a_name_change_whose_test_fails_with_the_change_undone_passes(self):
        result = self.run_check(("jobs", "roles"), ("assert=jobs", "assert=roles"), "Unviable", "Unviable")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_a_viable_mutant_is_enough_and_nothing_is_undone(self):
        result = self.run_check(("jobs", "hacked"), ("assert=jobs", "if false"), "Unviable", "CaughtMutant")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)


class Cli(unittest.TestCase):
    def _run(self, *args):
        return subprocess.run([sys.executable, SCRIPT, *args], capture_output=True, text=True)

    def _write(self, folder: str, name: str, text: str) -> str:
        path = os.path.join(folder, name)
        with open(path, "w", encoding="utf-8") as handle:
            handle.write(text)
        return path

    def test_cli_fails_the_reviewers_run(self):
        folder = tempfile.mkdtemp()
        report = self._write(folder, "mutation.json", json.dumps(stryker()))
        result = self._run("stryker", report, self._write(folder, "stryker.log", log(0)), MAIN)
        self.assertEqual(result.returncode, 1)
        self.assertIn(hidden(0, 1, MAIN), result.stdout)

    def test_cli_says_which_changed_file_has_no_mutant(self):
        folder = tempfile.mkdtemp()
        report = self._write(folder, "mutation.json", json.dumps(stryker((APP, 5, "Killed"))))
        result = self._run("stryker", report, self._write(folder, "stryker.log", log(2, 1)), f"{APP} {TYPES} ")
        self.assertEqual(result.returncode, 0, result.stdout)
        self.assertIn("1 mutants in 2 files: 1 killed. No code to mutate in: ui/src/api/types.ts", result.stdout)

    def test_cli_reads_a_cargo_output_folder(self):
        folder = tempfile.mkdtemp()
        os.makedirs(os.path.join(folder, "mutants.out"))
        self._write(folder, "mutants.out/outcomes.json", json.dumps(cargo("CaughtMutant", "Unviable")))
        result = self._run("cargo", folder, self._write(folder, "cargo-mutants.log", ""), "HEAD")
        self.assertEqual(result.returncode, 0, result.stdout)
        self.assertIn("2 mutants: 1 caught, 1 unviable", result.stdout)

    def test_cli_fails_a_cargo_folder_with_no_outcomes_and_no_reason(self):
        folder = tempfile.mkdtemp()
        log_path = self._write(folder, "cargo-mutants.log", "error: something broke\n")
        self.assertEqual(self._run("cargo", folder, log_path).returncode, 1)


if __name__ == "__main__":
    unittest.main()
