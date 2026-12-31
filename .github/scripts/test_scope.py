"""Tests for the jobs a change needs. Run: python3 -m unittest discover .github/scripts"""

import glob
import os
import re
import subprocess
import sys
import tempfile
import tomllib
import unittest

import scope

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SCRIPT = os.path.join(REPO, ".github", "scripts", "scope.py")
NONE, RUST, UI, ALL = set(), {"rust"}, {"ui"}, {"rust", "ui", "kani"}
CASES = [
    (["coding-agent/docs/test.md"], NONE),
    (["README.md", "LICENSE", "docs/a/picture.png", "coding-agent/plans/step.html"], NONE),
    (["ui/src/App.tsx"], UI),
    (["ui/src/index.css", "ui/README.md", "eslint.config.mjs"], UI),
    (["pnpm-lock.yaml"], UI),
    (["ui/src/api/schema.json"], RUST | UI),
    (["ui/src/api/types.ts"], RUST | UI),
    (["ui/scripts/codegen.mjs"], RUST | UI),
    (["crates/app/src/lib.rs"], RUST),
    (["crates/core/tests/dispatch.rs", "clippy.toml"], RUST),
    (["crates/core/src/dispatch.rs"], ALL),
    (["crates/store/migrations/0001_settings.sql"], ALL),
    (["crates/schema/src/lib.rs"], ALL),
    (["crates/core/README.md"], ALL),
    (["verify/src/p11_autonomy.rs"], RUST | {"kani"}),
    (["Cargo.lock"], ALL),
    (["Cargo.toml"], ALL),
    (["rust-toolchain.toml"], ALL),
    ([".cargo/mutants.toml"], ALL),
    (["package.json"], ALL),
    (["lint/eslint.bans.mjs"], ALL),
    ([".github/workflows/ci.yml"], ALL),
    ([".github/runners/README.md"], ALL),
    ([".claude/hooks/tdd_gate.py"], ALL),
    (["a-folder-nobody-listed/file.txt"], ALL),
    (["coding-agent/AGENTS.md", "ui/src/App.tsx"], UI),
    (["coding-agent/AGENTS.md", "ui/src/App.tsx", "crates/app/src/main.rs"], RUST | UI),
    (["coding-agent/AGENTS.md", "Cargo.lock"], ALL),
    ([], ALL),
]


def crates_that_build(crate: str) -> set[str]:
    """The folders under crates/ that `crate` compiles, itself included when it is one."""
    with open(os.path.join(REPO, crate, "Cargo.toml"), "rb") as handle:
        manifest = tomllib.load(handle)
    tables = [manifest, *manifest.get("target", {}).values()]
    paths = [
        os.path.normpath(os.path.join(crate, dependency["path"]))
        for table in tables
        for kind in ("dependencies", "build-dependencies")
        for dependency in table.get(kind, {}).values()
        if "path" in dependency
    ]
    return {crate}.union(*(crates_that_build(path) for path in paths))


class Scope(unittest.TestCase):
    def test_each_set_of_changed_paths_runs_the_jobs_it_can_affect(self):
        for changed, expected in CASES:
            with self.subTest(changed=changed):
                self.assertEqual(scope.jobs(changed), expected)

    def test_a_crate_that_the_generated_types_or_a_proof_compile_runs_that_job(self):
        for crate, job in (("crates/schema", "ui"), ("verify", "kani")):
            built = crates_that_build(crate)
            self.assertIn("crates/core", built)
            for folder in built:
                self.assertIn(job, scope.jobs([f"{folder}/src/lib.rs"]), folder)

    def test_a_file_outside_the_crates_that_rust_code_reads_runs_the_rust_job(self):
        read = set()
        for path in glob.glob(os.path.join(REPO, "crates", "**", "*.rs"), recursive=True):
            with open(path, encoding="utf-8") as handle:
                read |= set(re.findall(r'"/\.\./\.\./([^"]+)"', handle.read()))
        self.assertIn("ui/src/api/schema.json", read)
        for path in read:
            self.assertIn("rust", scope.jobs([path]), path)


class CommandLine(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = folder.name
        self.git("init", "--quiet")
        self.write("crates/app/src/lib.rs", "pub fn a() {}\npub fn b() {}\n")
        self.commit()

    def git(self, *arguments):
        identity = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"]
        subprocess.run(["git", *identity, *arguments], cwd=self.root, check=True, capture_output=True)

    def write(self, path, text):
        os.makedirs(os.path.join(self.root, os.path.dirname(path)), exist_ok=True)
        with open(os.path.join(self.root, path), "w", encoding="utf-8") as handle:
            handle.write(text)

    def commit(self):
        self.git("add", "--all")
        self.git("commit", "--quiet", "--message", "x")

    def run_script(self, base="HEAD~1"):
        return subprocess.run([sys.executable, SCRIPT, base], cwd=self.root, capture_output=True, text=True)

    def test_it_prints_1_output_per_job(self):
        self.write("docs/é.md", "text")
        self.commit()
        self.assertEqual(self.run_script().stdout, "rust=false\nui=false\nkani=false\n")

    def test_a_file_moved_out_of_a_crate_counts_as_a_change_to_the_crate(self):
        os.makedirs(os.path.join(self.root, "docs"))
        self.git("mv", "crates/app/src/lib.rs", "docs/lib.rs")
        self.commit()
        self.assertEqual(self.run_script().stdout, "rust=true\nui=false\nkani=false\n")

    def test_a_branch_is_judged_by_its_own_change_when_its_base_moved_on_and_took_part_of_it(self):
        self.git("checkout", "--quiet", "-b", "branch")
        self.write("ui/src/App.tsx", "export {};\n")
        self.commit()
        self.git("checkout", "--quiet", "-b", "build", "HEAD~1")
        self.write("crates/app/src/lib.rs", "pub fn c() {}\n")
        self.commit()
        with self.subTest("the base moved on"):
            self.git("checkout", "--quiet", "branch")
            self.assertEqual(self.run_script("build").stdout, "rust=false\nui=true\nkani=false\n")
        with self.subTest("each took the other in"):
            self.git("branch", "before")
            self.git("merge", "--quiet", "--no-edit", "build")
            self.git("checkout", "--quiet", "build")
            self.git("merge", "--quiet", "--no-ff", "--no-edit", "before")
            self.git("checkout", "--quiet", "branch")
            self.write("ui/src/Next.tsx", "export {};\n")
            self.commit()
            result = self.run_script("build")
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn("ui=true\n", result.stdout)

    def test_a_base_that_git_does_not_know_fails_and_prints_no_output(self):
        result = self.run_script("0" * 40)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(result.stdout, "")


if __name__ == "__main__":
    unittest.main()
