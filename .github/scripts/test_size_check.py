"""Tests for the size cap. Run: python3 -m unittest discover .github/scripts"""

import json
import os
import subprocess
import sys
import tempfile
import unittest

import size_check
import tdd_check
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
TESTS = (
    "crates/core/tests/app.rs",
    "crates/core/tests/common/mod.rs",
    "crates/core/tests/fixtures/mod.rs",
    "crates/cdp/tests/recorded/chrome-159.jsonl",
    "crates/core/src/scoring_test.rs",
    ".github/scripts/test_size_check.py",
    "ui/src/App.test.tsx",
    "ui/src/title.test.ts",
    "ui/scripts/bans.test.mjs",
    "ui/src/__tests__/app.ts",
    "lint/cases/ts/glob_pr10.ts",
    "lint/cases/rust/src/lib.rs",
)
COUNTED = (
    "crates/core/src/app.rs",
    "crates/core/src/tests.rs",
    "crates/core/src/test_support.rs",
    "ui/src/test-setup.ts",
    "ui/src/contest.ts",
    "ui/src/latests/a.ts",
    "lint/eslint.bans.mjs",
    "ui/src/index.css",
    "ui/src/i18n/locales/de.json",
    ".github/workflows/ci.yml",
    ".github/workflows/pnpm-lock.yaml",
    "crates/store/migrations/0002_jobs.sql",
    "schema.json.rs",
    "foo.fixture.rs",
    *(
        f"{folder}/real_code{ending}"
        for folder in ("src/fixtures", "generated", "src/snapshots")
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

    def put(self, path, text):
        os.makedirs(os.path.join(self.root, os.path.dirname(path)), exist_ok=True)
        with open(os.path.join(self.root, path), "w", encoding="utf-8") as handle:
            handle.write(text)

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
        self.write("crates/core/tests/huge.rs", 5000)
        said = self.run_script().stdout
        self.assertIn("adds 1000 lines of product code", said)
        self.assertIn("the limit is 800", said)
        self.assertIn("Split the row", said)
        places = [said.index(name) for name in ("b.rs: 400", "c é.rs: 300", "d.rs: 200")]
        self.assertEqual(places, sorted(places))
        self.assertNotIn("a.rs", said)
        self.assertNotIn("huge.rs", said)
        self.assertIn("Test files don't count, but a Rust `mod tests` inside a source file does", said)

    def test_product_code_counts_and_test_generated_recorded_and_doc_files_do_not(self):
        for paths, counted in ((UNCOUNTED, False), (TESTS, False), (COUNTED, True)):
            for path in paths:
                with self.subTest(path):
                    self.assertIs(size_check.counts(path), counted)

    def test_this_check_and_tdd_check_agree_on_which_code_file_is_a_test(self):
        code = [path for path in (*TESTS, *COUNTED) if tdd_check._is_code_file(path) and not path.startswith("lint/cases/")]
        self.assertGreater(len(code), 20)
        for path in code:
            with self.subTest(path):
                self.assertIs(size_check.is_test_file(path), tdd_check.is_test(path))

    def test_a_pull_request_that_is_over_the_limit_only_with_its_tests_passes(self):
        self.write("crates/core/src/a.rs", LIMIT)
        self.write("crates/core/tests/a.rs", 5000)
        self.write("ui/src/a.test.ts", 5000)
        result = self.run_script()
        self.assertEqual((result.returncode, result.stdout), (0, "The pull request adds 800 lines of product code, and the limit is 800\n"))

    def test_a_moved_file_counts_only_the_lines_added_to_it(self):
        os.makedirs(os.path.join(self.root, "new"))
        self.git("mv", "old/moved.rs", "new/moved.rs")
        with open(os.path.join(self.root, "new/moved.rs"), "a", encoding="utf-8") as handle:
            handle.write("added\nadded\n")
        result = self.run_script()
        self.assertEqual((result.returncode, result.stdout), (0, "The pull request adds 2 lines of product code, and the limit is 800\n"))

    def test_a_binary_file_and_removed_lines_count_as_0(self):
        with open(os.path.join(self.root, "icon.png"), "wb") as handle:
            handle.write(b"\0\n" * 5000)
        self.git("rm", "--quiet", "old/moved.rs")
        self.assertIn("adds 0 lines", self.run_script().stdout)

    def run_on(self, head, base="main", head_repo="us/app"):
        """The check on GitHub's record of a pull request from `head` to `base` of the repository us/app."""
        with tempfile.NamedTemporaryFile("w", suffix=".json", encoding="utf-8") as event:
            ends = {"head": {"ref": head, "repo": head_repo and {"full_name": head_repo}}, "base": {"ref": base, "repo": {"full_name": "us/app"}}}
            json.dump({"pull_request": ends}, event)
            event.flush()
            return self.run_script(event.name, HEAD_REF=head, GITHUB_HEAD_REF=head)

    def test_no_other_branch_name_turns_the_limit_off(self):
        for number, branch in enumerate(("gh-readonly-queue/evil", "gh-readonly-queue/main/pr-7-abc", "build-2", "x/build")):
            self.git("checkout", "--quiet", "-b", branch)
            self.write(f"crates/core/src/{number}.rs", LIMIT + 1)
            result = self.run_on(branch)
            self.assertEqual(result.returncode, 1, branch)
            self.assertIn("adds 801 lines", result.stdout)

    def test_the_pull_request_that_lands_build_on_main_passes_over_the_limit_and_names_its_count(self):
        self.write("crates/core/src/a.rs", LIMIT + 1)
        result = self.run_on("build")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("adds 801 lines of product code", result.stdout)
        self.assertIn("lands `build` on `main`, so it has no limit", result.stdout)

    def test_a_branch_named_build_of_a_fork_or_into_another_branch_keeps_the_limit(self):
        for number, (base, head_repo) in enumerate((("main", "them/app"), ("main", None), ("release", "us/app"))):
            self.write(f"crates/core/src/{number}.rs", LIMIT + 1)
            self.assertEqual(self.run_on("build", base, head_repo).returncode, 1, (base, head_repo))

    def test_the_pull_request_that_lands_build_still_fails_on_code_that_hides_from_the_count(self):
        self.write("crates/x/tests/logic.rs", 10)
        os.makedirs(os.path.join(self.root, "crates/x/src"))
        os.symlink("../tests/logic.rs", os.path.join(self.root, "crates/x/src/logic.rs"))
        self.assertIn("found a symlink", self.run_on("build").stdout)
        self.write("crates/x/tests/more.rs", 10)
        os.symlink("../tests/more.rs", os.path.join(self.root, "crates/x/src/more.rs"))
        self.write("crates/core/src/a.rs", LIMIT + 1)
        self.assertEqual(self.run_on("build").returncode, 1)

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
        self.assertEqual((result.returncode, result.stdout), (0, "The pull request adds 0 lines of product code, and the limit is 800\n"))

    def assert_refused(self, path, text, line, found):
        self.put(path, text)
        result = self.run_script()
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(f"{path}:{line}: found {found}. Move the code into src/", result.stdout)
        self.git("rm", "--quiet", path)
        self.commit()

    def test_each_way_the_verifier_hid_801_lines_fails(self):
        self.write("crates/x/tests/support/mod.rs", 801)
        self.write("crates/h/tests/logic.rs", 801)
        self.commit()
        for path, text, line, found in (
            ("crates/x/src/lib.rs", 'include!(\n    "../tests/support/mod.rs"\n);\n', 1, "`include!`"),
            ("crates/x/src/lib.rs", '#[path =\n    "../tests/support/mod.rs"]\nmod logic;\n', 1, "a `path` attribute"),
            ("crates/x/src/lib.rs", 'include!(concat!(\n    "../tests/support/mod.rs"\n));\n', 1, "`include!`"),
            ("crates/x/Cargo.toml", '[[bin]]\nname = "x"\npath = "tests/support/mod.rs"\n', 3, '`path = "tests/support/mod.rs"` under `bin`'),
            ("crates/x/Cargo.toml", '[lib]\npath = "tests/support/mod.rs"\n', 2, '`path = "tests/support/mod.rs"` under `lib`'),
            ("crates/h/Cargo.toml", '[lib]\npath = "tests/logic.rs"\n', 2, '`path = "tests/logic.rs"` under `lib`'),
        ):
            with self.subTest(text):
                self.assert_refused(path, text, line, found)

    def test_a_rust_path_attribute_or_include_fails_however_it_is_spelled(self):
        for text, line, found in (
            ('#[path = "../tests/helpers/real_logic.rs"]\nmod logic;\n', 1, "a `path` attribute"),
            ('#[cfg(test)]\n#[path = "a_test.rs"]\nmod tests;\n', 2, "a `path` attribute"),
            ('#![path = "x.rs"]\n', 1, "a `path` attribute"),
            ('#[cfg_attr(\n    unix,\n    path = "logic_test.rs"\n)]\nmod logic;\n', 1, "a `path` attribute"),
            ('#[ // why\n    path // why\n    = "x.rs"]\nmod logic;\n', 1, "a `path` attribute"),
            ('#[/* a /* nested */ comment */ path = "x.rs"]\nmod logic;\n', 1, "a `path` attribute"),
            ('#[r#path = r"x.rs"]\nmod logic;\n', 1, "a `path` attribute"),
            ('include!("table.in");\n', 1, "`include!`"),
            ('include /* why */\n!\n("a.rs");\n', 1, "`include!`"),
            ('std::include![r#"../tests/a.rs"#];\n', 1, "`include!`"),
            ('const A: &str = r#"a " /* "#;\ninclude!{"a.rs"}\n', 2, "`include!`"),
            ("const A: &[u8] = br#\"a \" /* \"#;\ninclude!(\"a.rs\");\n", 2, "`include!`"),
            ('use std::include as load;\nload!("a.rs");\n', 1, "`include!`"),
        ):
            with self.subTest(text):
                self.assert_refused("crates/x/src/lib.rs", text, line, found)

    def test_product_code_that_loads_a_test_file_fails(self):
        for path, text, line, target in (
            ("crates/x/src/a.rs", 'const A: &str = include_str!("../tests/a.sql");\n', 1, "../tests/a.sql"),
            ("crates/x/src/a.rs", 'const A: &str = include_str!(\n    r#"../tests/a.sql"#\n);\n', 1, "../tests/a.sql"),
            ("crates/x/src/a.rs", 'const A: &[u8] = include_bytes /* why */ ! (\n    concat!(env!("A"), "/tests/a.bin")\n);\n', 1, "/tests/a.bin"),
            ("crates/x/src/lib.rs", "pub(crate) mod logic_test;\n", 1, "logic_test"),
            ("crates/x/src/lib.rs", "#[allow(dead_code)]\nmod tests;\n", 2, "tests"),
            ("crates/x/src/lib.rs", "mod /* why */\nlogic_test\n;\n", 1, "logic_test"),
            ("crates/x/src/lib.rs", "mod r#__tests__;\n", 1, "__tests__"),
            ("crates/x/src/lib.rs", "mod tests {\n    pub mod logic;\n}\n", 1, "tests"),
            ("ui/src/a.ts", 'import { a } from "./a.test";\n', 1, "./a.test"),
            ("ui/src/a.ts", 'import {\n  a,\n} from "./logic.test.ts";\n', 3, "./logic.test.ts"),
            ("ui/src/a.ts", 'import { a } from // why\n  "./a.test";\n', 1, "./a.test"),
            ("ui/src/a.ts", 'const a = await import(\n  /* why */\n  "./a.test"\n);\n', 1, "./a.test"),
            ("ui/src/a.ts", "const a = await import(`./a.test`);\n", 1, "./a.test"),
            ("ui/src/a.ts", 'const open = /\\/*/;\nimport a from "./a.test";\nconst close = "*/";\n', 2, "./a.test"),
            ("ui/src/a.tsx", 'export * from "./tests/logic";\n', 1, "./tests/logic"),
            ("ui/src/a.ts", 'import "../tests";\n', 1, "../tests"),
            ("ui/src/a.ts", 'const a = await import("./a.spec?raw");\n', 1, "./a.spec?raw"),
            ("ui/scripts/a.mjs", 'const a = require("./__tests__/a");\n', 1, "./__tests__/a"),
            ("ui/src/a.ts", 'import a from "../../lint/cases/ts/a";\n', 1, "../../lint/cases/ts/a"),
            (".github/scripts/a.py", "import os\nfrom test_logic import a\n", 2, "test_logic"),
            (".github/scripts/a.py", "def a():\n    import tests.logic\n", 2, "tests.logic"),
            (".github/scripts/a.py", "from . import a, test_logic\n", 1, "test_logic"),
            (".github/scripts/a.py", "from package import (\n    a,  # why\n    test_logic,\n)\n", 1, "test_logic"),
            (".github/scripts/a.py", "from \\\n    test_logic \\\n    import a\n", 1, "test_logic"),
            (".claude/hooks/a.py", 'a = __import__(\n    # why\n    r"test_logic"\n)\n', 1, "test_logic"),
            (".claude/hooks/a.py", 'a = importlib.import_module(\n    "test_logic"\n)\n', 1, "test_logic"),
        ):
            with self.subTest(text):
                self.assert_refused(path, text, line, f"a load of the test file `{target}`")

    def test_a_cargo_path_into_a_test_folder_or_a_lib_or_bin_path_outside_src_fails(self):
        for text, line, path, table in (
            ('[lib]\npath = "lib.rs"\n', 2, "lib.rs", "lib"),
            ('[[bin]]\nname = "x"\npath = "../y/src/main.rs"\n', 3, "../y/src/main.rs", "bin"),
            ('[lib]\npath = "src/tests/a.rs"\n', 2, "src/tests/a.rs", "lib"),
            ('lib = { path = "src/../tests/a.rs" }\n', 1, "src/../tests/a.rs", "lib"),
            ('[lib]\npath = """\ntests/a.rs"""\n', 3, "tests/a.rs", "lib"),
            ('[[example]]\nname = "x"\npath = "tests/a.rs"\n', 3, "tests/a.rs", "example"),
            ('[[bench]]\nname = "x"\npath = "src/a_test.rs"\n', 3, "src/a_test.rs", "bench"),
            ('[package]\nbuild = "tests/build.rs"\n', 2, "tests/build.rs", "package"),
            ('[dependencies]\nh = { path = "tests/h" }\n', 2, "tests/h", "dependencies.h"),
            ('[build-dependencies.h]\npath = "../tests"\n', 2, "../tests", "build-dependencies.h"),
            ("[workspace.dependencies]\nh = { path = 'tests/h' }\n", 2, "tests/h", "workspace.dependencies.h"),
        ):
            with self.subTest(text):
                key = "build" if table == "package" else "path"
                self.assert_refused("crates/x/Cargo.toml", text, line, f'`{key} = "{path}"` under `{table}`')

    def test_loading_that_hides_no_product_code_passes(self):
        for path, text in (
            ("crates/x/src/lib.rs", "#[cfg(test)]\nmod tests;\n"),
            ("crates/x/src/lib.rs", "#[cfg(test)]\n// why\n#[allow(dead_code)]\nmod tests {\n}\n"),
            ("crates/x/src/lib.rs", "mod contests;\nmod latest;\n"),
            ("crates/x/src/lib.rs", 'const A: &str = include_str!("../tests/fixtures/a.json");\n'),
            ("crates/x/src/lib.rs", 'const A: &[u8] = include_bytes!(\n    "../tests/snapshots/a.har"\n);\n'),
            ("crates/x/src/lib.rs", 'const A: &str = include_str!("../migrations/0001_a.sql");\nconst B: &str = "tests/a";\n'),
            ("crates/x/src/lib.rs", '// include!("a.rs") and #[path = "a.rs"]\n/* /* */ include!("a.rs") */\n'),
            ("crates/x/src/lib.rs", 'const A: &str = r#"\ninclude!("a.rs");\n#[path = "a.rs"]\n"#;\n'),
            ("crates/x/src/lib.rs", 'fn a(path: &str) -> String {\n    format!("{path}", path = path)\n}\n'),
            ("crates/x/src/lib.rs", "fn a(include: bool) -> bool {\n    include != false\n}\n"),
            ("crates/x/tests/a.rs", '#[path = "common/mod.rs"]\nmod common;\ninclude!("b_test.rs");\n'),
            ("crates/x/Cargo.toml", '[[test]]\nname = "a"\npath = "tests/a.rs"\n'),
            ("crates/x/Cargo.toml", '[lib]\npath = "src/a.rs"\n[[bin]]\nname = "b"\npath = "src/bin/b.rs"\n'),
            ("crates/x/Cargo.toml", '[dependencies]\ny = { path = "../y" }\n[dev-dependencies]\nh = { path = "tests/h" }\n'),
            ("crates/x/Cargo.toml", "[target.'cfg(unix)'.dev-dependencies]\nh = { path = \"tests/h\" }\n"),
            ("ui/src/a.test.ts", 'import { a } from "./b.test";\n'),
            ("ui/src/a.ts", 'import { test } from "vitest";\nimport { a } from "some-package/tests";\nimport { b } from "./latest";\n'),
            ("ui/src/a.ts", 'const files = ["**/*.test.ts", "tests/a"];\n'),
            (".github/scripts/a.py", "from test import support\nimport unittest\n"),
            (".github/scripts/a.py", "from tdd_check import SCRIPT_EXT, is_test\n"),
            (".github/scripts/a.py", '# import test_logic\nA = "from test_logic import a"\n'),
        ):
            with self.subTest(text):
                self.put(path, text)
                result = self.run_script()
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                self.git("rm", "--quiet", path)
                self.commit()

    def test_only_an_added_line_that_loads_a_test_file_fails(self):
        self.put("ui/src/a.ts", 'import { a } from "./a.test";\n')
        self.put("crates/x/Cargo.toml", '[lib]\npath = "tests/a.rs"\n')
        self.commit()
        self.put("ui/src/a.ts", 'import { a } from "./a.test";\nexport const b = a;\n')
        self.put("crates/x/Cargo.toml", '# why\n[lib]\npath = "tests/a.rs"\n')
        self.assertEqual(self.run_script().returncode, 0)

    def test_a_new_symlink_fails_since_it_can_name_a_test_file_from_src(self):
        self.write("crates/x/tests/logic.rs", 801)
        os.makedirs(os.path.join(self.root, "crates/x/src"))
        os.symlink("../tests/logic.rs", os.path.join(self.root, "crates/x/src/logic.rs"))
        result = self.run_script()
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("crates/x/src/logic.rs:1: found a symlink. Move the code into src/", result.stdout)

    def test_an_added_line_in_the_middle_of_an_import_fails(self):
        self.put("ui/src/a.ts", 'import a from\n  "./a";\n')
        self.commit()
        self.assert_refused("ui/src/a.ts", 'import a from\n  "./a.test";\n', 2, "a load of the test file `./a.test`")


if __name__ == "__main__":
    unittest.main()
