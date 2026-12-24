"""Tests for kani_proofs.py. Run: python3 -m unittest discover .github/scripts"""

import os
import subprocess
import sys
import tempfile
import unittest

import kani_proofs

SCRIPT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "kani_proofs.py")
P11 = "p11_autonomy::p11_the_start_refuses_exactly_the_tables_with_an_unguarded_irreversible_action"

PROOF_SOURCE = "\n".join(
    [
        "use crate::x;",
        "",
        "#[kani::proof]",
        "#[kani::unwind(6)]",
        "fn p11_the_start_refuses_exactly_the_tables_with_an_unguarded_irreversible_action() {",
        "    kani::assume(true);",
        "}",
        "",
        "fn helper() {}",
    ]
)


def harness_log(*results: tuple[str, str]) -> str:
    lines = ["Kani Rust Verifier 0.69.0 (cargo plugin)", "CBMC 6.11.0"]
    for name, verdict in results:
        lines += [f"Checking harness {name}...", "SUMMARY:", " ** 0 of 1777 failed", f"VERIFICATION:- {verdict}", ""]
    passed = sum(1 for _, verdict in results if verdict == "SUCCESSFUL")
    lines.append(f"Complete - {passed} successfully verified harnesses, {len(results) - passed} failures, {len(results)} total.")
    return "\n".join(lines) + "\n"


class Expected(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def write(self, name: str, text: str) -> None:
        with open(os.path.join(self.dir.name, name), "w", encoding="utf-8") as handle:
            handle.write(text)

    def test_each_proof_attribute_names_its_module_and_function(self):
        self.write("p11_autonomy.rs", PROOF_SOURCE)
        self.write("lib.rs", "#[cfg(kani)]\nmod p11_autonomy;\n\n#[kani::proof]\npub fn root_proof() {}\n")
        self.assertEqual(kani_proofs.expected(self.dir.name), {P11, "root_proof"})

    def test_a_commented_out_proof_is_not_expected(self):
        self.write("p11_autonomy.rs", "// #[kani::proof]\nfn old() {}\n")
        self.assertEqual(kani_proofs.expected(self.dir.name), set())

    def test_the_real_proofs_are_found(self):
        self.assertIn(P11, kani_proofs.expected(kani_proofs.VERIFY_SRC))


class Check(unittest.TestCase):
    def test_every_expected_harness_verified_passes(self):
        self.assertEqual(kani_proofs.check({P11}, harness_log((P11, "SUCCESSFUL"))), [])

    def test_a_fake_cargo_kani_that_prints_nothing_fails(self):
        errors = kani_proofs.check({P11}, "")
        self.assertTrue(errors)
        self.assertIn(P11, "\n".join(errors))

    def test_a_summary_line_with_no_harness_run_fails(self):
        log = "Complete - 1 successfully verified harnesses, 0 failures, 1 total.\n"
        self.assertIn(f"Kani did not verify {P11}", kani_proofs.check({P11}, log))

    def test_a_failed_harness_fails(self):
        self.assertIn(f"Kani did not verify {P11}", kani_proofs.check({P11}, harness_log((P11, "FAILED"))))

    def test_a_harness_kani_ran_that_the_source_does_not_hold_fails(self):
        log = harness_log((P11, "SUCCESSFUL"), ("p99::stale", "SUCCESSFUL"))
        self.assertIn("Kani ran p99::stale, which verify/src does not hold", kani_proofs.check({P11}, log))

    def test_no_proof_in_the_source_fails(self):
        self.assertEqual(kani_proofs.check(set(), harness_log()), ["verify/src holds no #[kani::proof], so the Kani job proves nothing"])


class Main(unittest.TestCase):
    def run_on(self, log: str) -> subprocess.CompletedProcess:
        with tempfile.NamedTemporaryFile("w", suffix=".log", delete=False, encoding="utf-8") as handle:
            handle.write(log)
        self.addCleanup(os.remove, handle.name)
        return subprocess.run([sys.executable, SCRIPT, handle.name], capture_output=True, text=True)

    def test_it_passes_on_a_log_that_verified_every_real_proof(self):
        names = sorted(kani_proofs.expected(kani_proofs.VERIFY_SRC))
        log = harness_log(*[(name, "SUCCESSFUL") for name in names])
        result = self.run_on(log)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn(f"Kani verified the {len(names)} proofs of verify/src: {', '.join(names)}", result.stdout)

    def test_it_fails_on_an_empty_log(self):
        result = self.run_on("")
        self.assertEqual(result.returncode, 1)
        self.assertIn(f"Kani did not verify {P11}", result.stdout)


if __name__ == "__main__":
    unittest.main()
