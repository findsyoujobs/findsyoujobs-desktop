"""Tests for the workflows' runners and check names. Run: python3 -m unittest discover .github/scripts

Each job reads its runner from a repository variable and falls back to the
hosted label when the variable is unset, so deleting the variables returns CI
to GitHub-hosted runners (.github/runners/README.md). Branch protection on
`main` requires the checks by name, so the names stay fixed.
"""

import glob
import os
import re
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
REQUIRED = {
    "Code changes carry tests",
    "Every ban fires on its past mistake",
    "Doc lint",
    "Developer Certificate of Origin",
    "No comments outside the keep list",
    "License record",
    "Proof in the pull request",
    "Rust (ubuntu-22.04)",
    "Rust (macos-15)",
    "Rust (windows-latest)",
    "UI (ubuntu-22.04)",
    "UI (macos-15)",
    "Kani",
}
_FROM_VARIABLE = re.compile(r"""^\$\{\{ fromJSON\(vars\.(\w+) \|\| '"([\w.-]+)"'\) \}\}$""")
_MATRIX_RUNNER = re.compile(r"""^\$\{\{ vars\.(\w+) \|\| '"([\w.-]+)"' \}\}$""")


def variable_for(hosted: str) -> str:
    return "RUNNER_" + re.sub(r"[-.]", "_", hosted).upper()


RUNNER_RESET = "runner-reset.yml"


def jobs(include_runner_reset: bool = False) -> list[tuple[str, str]]:
    found = []
    for path in sorted(glob.glob(os.path.join(REPO, ".github", "workflows", "*.yml"))):
        if os.path.basename(path) == RUNNER_RESET and not include_runner_reset:
            continue
        with open(path, encoding="utf-8") as handle:
            body = handle.read().split("\njobs:\n", 1)[1]
        for block in re.split(r"^  (?=[\w-]+:\s*$)", body, flags=re.M):
            if block.strip():
                found.append((os.path.basename(path), block))
    return found


def field(block: str, name: str) -> str:
    return re.search(rf"^    {name}: (.+)$", block, re.M).group(1).strip()


def matrix(block: str) -> list[tuple[str, str]]:
    return re.findall(r"^\s+- os: (\S+)\n\s+runner: (.+)$", block, re.M)


def matrix_os(block: str) -> list[str]:
    listed = re.search(r"^\s+os: \[(.+)\]$", block, re.M)
    if listed:
        return [name.strip() for name in listed.group(1).split(",")]
    return [os_name for os_name, _ in matrix(block)]


class Workflows(unittest.TestCase):
    def test_the_jobs_are_found(self):
        self.assertGreaterEqual(len(jobs()), 10)

    def test_every_job_reads_its_runner_from_a_variable_that_defaults_to_the_hosted_label(self):
        for workflow, block in jobs():
            runs_on = field(block, "runs-on")
            if runs_on == "${{ fromJSON(matrix.runner) }}":
                pairs = [(os_name, _MATRIX_RUNNER.match(runner)) for os_name, runner in matrix(block)]
                self.assertTrue(pairs, f"{workflow}: {runs_on} with no matrix of os and runner")
            else:
                pairs = [(None, _FROM_VARIABLE.match(runs_on))]
            for os_name, match in pairs:
                self.assertIsNotNone(match, f"{workflow}: {runs_on} reads no variable with a hosted default")
                variable, hosted = match.groups()
                self.assertEqual(variable, variable_for(hosted), f"{workflow}: {runs_on}")
                if os_name is not None:
                    self.assertEqual(os_name, hosted, f"{workflow}: the job name must print the hosted label")

    def test_the_checks_that_branch_protection_requires_keep_their_names(self):
        names = set()
        for _, block in jobs():
            name = field(block, "name")
            if "${{ matrix.os }}" in name:
                names |= {name.replace("${{ matrix.os }}", os_name) for os_name in matrix_os(block)}
            else:
                names.add(name)
        self.assertEqual(sorted(REQUIRED - names), [])

    def test_no_cache_keeps_a_build_output_or_a_tool(self):
        for workflow, block in jobs(include_runner_reset=True):
            self.assertNotIn("actions/cache", block, workflow)
            self.assertEqual(set(re.findall(r"^\s+cache: (.+)$", block, re.M)) - {"pnpm"}, set(), workflow)

    def test_python_is_installed_on_linux_only_since_the_macos_installer_needs_sudo_that_mac_local_lacks(self):
        steps = [
            step
            for _, block in jobs()
            for step in re.split(r"^      - ", block, flags=re.M)[1:]
            if "actions/setup-python" in step or "reach_check.py" in step
        ]
        self.assertEqual(len(steps), 4)
        for step in steps:
            self.assertRegex(step, r"(?m)^        if: runner\.os == 'Linux'")

    def test_the_kani_job_reinstalls_kani_checks_its_version_and_checks_every_proof_ran(self):
        kani = next(block for _, block in jobs() if field(block, "name") == "Kani")
        self.assertIn('cargo install --locked --force kani-verifier --version "$KANI_VERSION"', kani)
        self.assertIn('"Kani Rust Verifier $KANI_VERSION (cargo plugin)"', kani)
        self.assertIn("cargo kani -p findsyoujobs-verify | tee kani.log", kani)
        self.assertIn("python3 .github/scripts/kani_proofs.py kani.log", kani)

    def test_the_runner_reset_check_runs_on_the_runner_that_the_plant_ran_on(self):
        blocks = [block for workflow, block in jobs(include_runner_reset=True) if workflow == RUNNER_RESET]
        self.assertEqual(len(blocks), 2)
        for block in blocks:
            self.assertEqual(field(block, "runs-on"), '[self-hosted, "${{ matrix.runner }}"]')

    def test_a_variable_name_follows_its_hosted_label(self):
        self.assertEqual(variable_for("ubuntu-22.04"), "RUNNER_UBUNTU_22_04")
        self.assertEqual(variable_for("macos-15"), "RUNNER_MACOS_15")
        self.assertEqual(variable_for("ubuntu-latest"), "RUNNER_UBUNTU_LATEST")


if __name__ == "__main__":
    unittest.main()
