"""Tests for the size cap. Run: python3 -m unittest discover .github/scripts"""

import os
import subprocess
import sys
import tempfile
import unittest

import size_check
from size_check import LIMIT

SCRIPT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "size_check.py")
UNCOUNTED = (
    "ui/src/api/types.ts",
    "ui/src/api/schema.json",
    "Cargo.lock",
    "pnpm-lock.yaml",
    "lint/package-lock.json",
    "coding-agent/docs/test.md",
    "crates/core/README.md",
    "fixtures/sources/ashby.json",
    *(f"crates/cdp/fixtures/a{ending}" for ending in (".json", ".html", ".htm", ".xml", ".txt", ".csv", ".har", ".snap")),
    "crates/core/tests/snapshots/app__jobs.snap",
)
COUNTED = (
    "crates/core/src/app.rs",
    "crates/core/tests/app.rs",
    "ui/src/App.test.tsx",
    "ui/src/index.css",
    "ui/src/i18n/locales/de.json",
    "crates/core/tests/fixtures/mod.rs",
    ".github/workflows/ci.yml",
    ".github/workflows/pnpm-lock.yaml",
    "crates/store/migrations/0002_jobs.sql",
    "schema.json.rs",
    "foo.fixture.rs",
    *(
        f"{folder}/real_code{ending}"
        for folder in ("tests/fixtures", "generated", "tests/snapshots")
        for ending in (".rs", ".ts", ".tsx", ".js", ".mjs", ".py", ".css", ".toml", ".yml", ".yaml", ".sql", ".sh")
    ),
    "data.json",
    "fixtures.json",
    "docs/a.html",
    "fixtures2/a.json",
    "my-fixtures/a.json",
    "Fixtures/a.json",
    "fixtures/A.JSON",
    "fixtures/run",
    "LICENSE",
    "crates/cdp/tests/recorded/chrome-159.jsonl",
    "ui/src/__snapshots__/App.test.tsx.snap",
)

class SizeCheck(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = folder.name
        self.git("init", "--quiet")
        self.write("old/moved.rs", 2000)
        self.commit()

    def git(self, *arguments):
        identity = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"]
        subprocess.run(["git", *identity, *arguments], cwd=self.root, check=True, capture_output=True)

    def write(self, path, lines):
        os.makedirs(os.path.join(self.root, os.path.dirname(path)), exist_ok=True)
        with open(os.path.join(self.root, path), "w", encoding="utf-8") as handle:
            handle.writelines(f"{path} {number}\n" for number in range(lines))

    def commit(self):
        self.git("add", "--all")
        self.git("commit", "--quiet", "--message", "x")

    def run_script(self, *extra, **environment):
        self.commit()
        command = [sys.executable, SCRIPT, "HEAD~1..HEAD", *extra]
        return subprocess.run(command, cwd=self.root, capture_output=True, text=True, env=os.environ | environment)

    def test_the_limit_is_800_lines(self):
        self.assertEqual(LIMIT, 800)

    def test_a_change_at_the_limit_passes_and_1_more_line_fails(self):
        self.write("crates/core/src/a.rs", LIMIT)
        self.assertEqual(self.run_script().returncode, 0)
        self.write("crates/core/src/b.rs", LIMIT + 1)
        self.assertEqual(self.run_script().returncode, 1)

    def test_the_message_names_the_count_the_limit_and_the_3_largest_files_and_says_to_split(self):
        for path, lines in (("a.rs", 100), ("b.rs", 400), ("c é.rs", 300), ("d.rs", 200)):
            self.write(f"crates/core/src/{path}", lines)
        said = self.run_script().stdout
        self.assertIn("adds 1000 lines", said)
        self.assertIn("the limit is 800", said)
        self.assertIn("Split the row", said)
        places = [said.index(name) for name in ("b.rs: 400", "c é.rs: 300", "d.rs: 200")]
        self.assertEqual(places, sorted(places))
        self.assertNotIn("a.rs", said)

    def test_product_and_test_code_counts_and_generated_recorded_and_doc_files_do_not(self):
        for paths, counted in ((UNCOUNTED, False), (COUNTED, True)):
            for path in paths:
                with self.subTest(path):
                    self.assertIs(size_check.counts(path), counted)

    def test_a_moved_file_counts_only_the_lines_added_to_it(self):
        os.makedirs(os.path.join(self.root, "new"))
        self.git("mv", "old/moved.rs", "new/moved.rs")
        with open(os.path.join(self.root, "new/moved.rs"), "a", encoding="utf-8") as handle:
            handle.write("added\nadded\n")
        result = self.run_script()
        self.assertEqual((result.returncode, result.stdout), (0, "The pull request adds 2 lines of code, and the limit is 800\n"))

    def test_a_binary_file_and_removed_lines_count_as_0(self):
        with open(os.path.join(self.root, "icon.png"), "wb") as handle:
            handle.write(b"\0\n" * 5000)
        self.git("rm", "--quiet", "old/moved.rs")
        self.assertIn("adds 0 lines", self.run_script().stdout)

    def test_no_branch_name_turns_the_check_off(self):
        for number, branch in enumerate(("gh-readonly-queue/evil", "gh-readonly-queue/main/pr-7-abc")):
            self.git("checkout", "--quiet", "-b", branch)
            self.write(f"crates/core/src/{number}.rs", LIMIT + 1)
            result = self.run_script(branch, HEAD_REF=branch, GITHUB_HEAD_REF=branch)
            self.assertEqual(result.returncode, 1, branch)
            self.assertIn("adds 801 lines", result.stdout)

    def test_5000_lines_of_code_in_a_fixtures_folder_fail_and_5000_lines_of_recorded_data_pass(self):
        for path in (
            "ui/src/fixtures/index.css",
            "crates/app/fixtures/tauri.conf.toml",
            "fixtures/ci.yml",
            "crates/store/fixtures/0002.sql",
        ):
            with self.subTest(path):
                self.write(path, 5000)
                self.assertEqual(self.run_script().returncode, 1)
        self.write("fixtures/jobs.json", 5000)
        self.assertEqual(self.run_script().returncode, 0)

    def test_code_that_git_shows_as_binary_fails_since_its_lines_cannot_be_counted(self):
        with open(os.path.join(self.root, ".gitattributes"), "w", encoding="utf-8") as handle:
            handle.write("*.rs -diff\n")
        self.commit()
        for path, start in (("crates/core/src/a.rs", ""), ("ui/src/a.ts", "// \0\n")):
            self.write(path, 5000)
            with open(os.path.join(self.root, path), "r+", encoding="utf-8") as handle:
                handle.write(start)
            result = self.run_script()
            self.assertEqual(result.returncode, 1, path)
            self.assertIn(f"git shows {path} as binary", result.stdout)
        self.git("rm", "--quiet", "crates/core/src/a.rs", "ui/src/a.ts")
        self.assertEqual(self.run_script().returncode, 0)

    def test_recorded_data_and_images_that_git_shows_as_binary_count_as_0(self):
        for path in ("fixtures/har/a.har", "crates/app/icons/a.icns", "ui/public/a.woff2"):
            os.makedirs(os.path.join(self.root, os.path.dirname(path)), exist_ok=True)
            with open(os.path.join(self.root, path), "wb") as handle:
                handle.write(b"\0\n" * 5000)
        result = self.run_script()
        self.assertEqual((result.returncode, result.stdout), (0, "The pull request adds 0 lines of code, and the limit is 800\n"))


if __name__ == "__main__":
    unittest.main()
