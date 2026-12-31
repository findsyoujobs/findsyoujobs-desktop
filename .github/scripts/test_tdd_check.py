"""Tests for .github/scripts/tdd_check.py. Run: python3 -m unittest discover .github/scripts"""

import os
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(__file__))
tdd_check = __import__("tdd_check")
check = tdd_check.check

SCRIPT = os.path.join(os.path.dirname(__file__), "tdd_check.py")
SKIP_CASES = os.path.join(os.path.dirname(__file__), "skip_cases")
TEST_PATH = {".rs": "crates/core/tests/score.rs", ".ts": "ui/src/score.test.ts", ".py": ".github/scripts/test_score.py"}


def hunk(header: str, *lines: str) -> str:
    """A `git diff` of 1 file: its header, then 1 hunk whose lines start with a space, `+` or `-`.

    Each line is a string of its own, because comment_check.py reads `#[test]` on a line of a long string as a comment.
    """
    return header + "@@ -1,6 +1,6 @@\n" + "".join(f"{line}\n" for line in lines)


def modified(path: str) -> str:
    return f"diff --git a/{path} b/{path}\nindex 3333333..4444444 100644\n--- a/{path}\n+++ b/{path}\n"


def new_file(path: str, text: str) -> str:
    lines = text.splitlines()
    header = f"diff --git a/{path} b/{path}\nnew file mode 100644\nindex 0000000..1111111\n"
    if not lines:
        return header
    body = "".join(f"+{line}\n" for line in lines)
    return f"{header}--- /dev/null\n+++ b/{path}\n@@ -0,0 +1,{len(lines)} @@\n{body}"


def deleted_file(path: str, text: str) -> str:
    lines = text.splitlines()
    body = "".join(f"-{line}\n" for line in lines)
    return (
        f"diff --git a/{path} b/{path}\ndeleted file mode 100644\nindex 1111111..0000000\n"
        f"--- a/{path}\n+++ /dev/null\n@@ -1,{len(lines)} +0,0 @@\n{body}"
    )


CODE_CHANGE = hunk(modified("crates/core/src/score.rs"), " pub fn score() -> u8 {", "-    1", "+    2", " }")

UNTESTED = "crates/core/src/score.rs: changes code, and no change to a test comes with it"
RENAME_ALONE = "crates/core/tests/scoring.rs: does not count as a test change, because it renames a test file and adds no line to it"
MOVED = "does not count as a test change, because it only adds lines that the change removes elsewhere"

RENAMED_TEST = """\
diff --git a/crates/core/tests/score.rs b/crates/core/tests/scoring.rs
similarity index 100%
rename from crates/core/tests/score.rs
rename to crates/core/tests/scoring.rs
"""

RENAMED_TEST_WITH_ITS_IMPORT_FIXED = hunk(
    "diff --git a/crates/core/tests/score.rs b/crates/core/tests/scoring.rs\nsimilarity index 90%\n"
    "rename from crates/core/tests/score.rs\nrename to crates/core/tests/scoring.rs\nindex 3333333..4444444 100644\n"
    "--- a/crates/core/tests/score.rs\n+++ b/crates/core/tests/scoring.rs\n",
    "-use findsyoujobs_core::score;",
    "+use findsyoujobs_core::scoring::score;",
    " ",
    " #[test]",
    " fn the_score_is_2() {",
    "     assert_eq!(score(), 2);",
    " }",
)

EMPTY_TEST = """\
diff --git a/ui/src/score.test.ts b/ui/src/score.test.ts
new file mode 100644
index 0000000..e69de29
"""

ASSERTION_REPLACED_BY_A_CALL = hunk(
    modified("crates/core/tests/score.rs"),
    " use findsyoujobs_core::score;",
    " ",
    " #[test]",
    " fn the_score_is_2() {",
    "-    assert_eq!(score(), 2);",
    "+    score();",
    " }",
)

ASSERTION_DELETED = hunk(
    modified("crates/core/tests/score.rs"),
    " use findsyoujobs_core::score;",
    " ",
    " #[test]",
    " fn the_score_is_2() {",
    "-    assert_eq!(score(), 2);",
    " }",
)

RUST_HELPER_UNDER_TESTS = """\
diff --git a/crates/core/tests/common/mod.rs b/crates/core/tests/common/mod.rs
new file mode 100644
index 0000000..5555555
--- /dev/null
+++ b/crates/core/tests/common/mod.rs
@@ -0,0 +1,7 @@
+pub fn fixture() -> u8 {
+    2
+}
+
+pub fn assert_is_2(value: u8) {
+    assert_eq!(value, 2);
+}
"""

TS_HELPER_UNDER_TESTS = """\
diff --git a/ui/src/__tests__/render.ts b/ui/src/__tests__/render.ts
new file mode 100644
index 0000000..5555555
--- /dev/null
+++ b/ui/src/__tests__/render.ts
@@ -0,0 +1,3 @@
+export function isMain(html: string): boolean {
+  return /^<main\\b/.test(html);
+}
"""

DELETED_TEST = """\
diff --git a/ui/src/title.test.ts b/ui/src/title.test.ts
deleted file mode 100644
index 6666666..0000000
--- a/ui/src/title.test.ts
+++ /dev/null
@@ -1,6 +0,0 @@
-import { expect, test } from "vitest";
-import html from "../index.html?raw";
-
-test("the document title is the app's name", () => {
-  expect(html).toMatch(/<title>Finds you jobs<\\/title>/);
-});
"""

TEST_FUNCTION_DELETED = """\
diff --git a/.github/scripts/test_score.py b/.github/scripts/test_score.py
index 7777777..8888888 100644
--- a/.github/scripts/test_score.py
+++ b/.github/scripts/test_score.py
@@ -1,9 +1,6 @@
 import unittest


 class Score(unittest.TestCase):
     def test_the_score_is_2(self):
         self.assertEqual(2, 2)
-
-    def test_the_score_is_not_3(self):
-        self.assertNotEqual(2, 3)
"""

NEW_TEST_INPUT = hunk(
    modified("crates/core/tests/score.rs"),
    " use findsyoujobs_core::score;",
    " ",
    " #[test]",
    " fn the_score_of_a_fresh_job_is_2() {",
    '-    let job = "fresh";',
    '+    let job = "fresh and remote";',
    "     assert_eq!(score(job), 2);",
    " }",
)

RUST_TEST = "use findsyoujobs_core::score;\n\n#[test]\nfn the_score_is_2() {\n    assert_eq!(score(), 2);\n}\n"
TS_TEST = 'import { expect, it } from "vitest";\n\nit("scores 2", () => {\n  expect(score()).toBe(2);\n});\n'
TABLE_TESTS = {
    "a table": "test.each([2])(",
    "a table with a type": "test.each<number>([2])(",
    "a type that holds a function": "it.each<[string, (core: Core) => unknown]>([2])(",
    "a table and a type on lines of their own": "test.each<\n  number\n>([\n  2,\n])(",
    "a table that calls what a call returns": 'test.each([points(1)("bar")])(',
    "a table that holds brackets in a string": 'test.each([")(", 2])(',
    "a table in a template": "test.each`\n  points\n  ${2}\n`(",
    "a title on a line of its own": "test.each([2])(\n  ",
    "a space before the title's bracket": "test.each([2]) (",
}
UNREADABLE_TITLES = {
    "a title in a variable": "test.each([2])(title, (points) => {",
    "a table with no title": "test.each([2]);",
    "a table that does not end": "test.each([2",
}
PY_TEST = "import unittest\n\n\nclass Score(unittest.TestCase):\n    def test_the_score_is_2(self):\n        self.assertEqual(score(), 2)\n"


class TheFiveWaysAroundATest(unittest.TestCase):
    """The verifier of pull request 5 listed these. Each slipped past the check that only asked whether a test file changed."""

    def test_a_code_change_whose_only_test_change_is_a_renamed_test_file_fails(self):
        self.assertEqual(check(CODE_CHANGE + RENAMED_TEST), [UNTESTED, RENAME_ALONE])

    def test_a_renamed_test_file_whose_import_follows_the_rename_still_fails(self):
        self.assertEqual(check(CODE_CHANGE + RENAMED_TEST_WITH_ITS_IMPORT_FIXED), [UNTESTED, RENAME_ALONE])

    def test_a_code_change_whose_only_test_change_is_an_empty_test_file_fails(self):
        self.assertEqual(
            check(CODE_CHANGE + EMPTY_TEST),
            [UNTESTED, "ui/src/score.test.ts: does not count as a test change, because it adds no line of code"],
        )

    def test_a_code_change_whose_only_test_change_replaces_an_assertion_with_a_call_fails(self):
        self.assertEqual(
            check(CODE_CHANGE + ASSERTION_REPLACED_BY_A_CALL),
            [UNTESTED, "crates/core/tests/score.rs: does not count as a test change, because it removes more assertions than it adds"],
        )

    def test_a_code_change_whose_only_test_change_deletes_an_assertion_fails(self):
        self.assertEqual(
            check(CODE_CHANGE + ASSERTION_DELETED),
            [UNTESTED, "crates/core/tests/score.rs: does not count as a test change, because it adds no line of code"],
        )

    def test_a_code_change_whose_only_test_change_is_a_rust_helper_under_tests_fails(self):
        self.assertEqual(
            check(CODE_CHANGE + RUST_HELPER_UNDER_TESTS),
            [UNTESTED, "crates/core/tests/common/mod.rs: does not count as a test change, because it has no test in it"],
        )

    def test_a_regex_test_call_in_a_typescript_helper_is_not_a_test(self):
        self.assertEqual(
            check(CODE_CHANGE + TS_HELPER_UNDER_TESTS),
            [UNTESTED, "ui/src/__tests__/render.ts: does not count as a test change, because it has no test in it"],
        )

    def test_a_python_helper_with_no_test_function_is_not_a_test(self):
        helper = new_file("tests/helpers.py", "def make_job():\n    return {'title': 'x'}\n")
        self.assertEqual(
            check(CODE_CHANGE + helper),
            [UNTESTED, "tests/helpers.py: does not count as a test change, because it has no test in it"],
        )

    def test_a_deleted_test_file_with_no_code_change_fails(self):
        self.assertEqual(
            check(DELETED_TEST),
            ["The change deletes 1 test and changes no code: ui/src/title.test.ts"],
        )

    def test_a_test_function_deleted_with_no_code_change_fails(self):
        self.assertEqual(
            check(TEST_FUNCTION_DELETED),
            ["The change deletes 1 test and changes no code: .github/scripts/test_score.py"],
        )


def skip_cases() -> list[tuple[str, str, str]]:
    """Each file in skip_cases/ as its pattern's name, its language's extension and its text."""
    cases = []
    for name in sorted(os.listdir(SKIP_CASES)):
        pattern, ext, _ = name.split(".")
        with open(os.path.join(SKIP_CASES, name), encoding="utf-8") as handle:
            cases.append((pattern, f".{ext}", handle.read()))
    return cases


def switched_off(path: str, line: int, pattern: str) -> str:
    return f"{path}:{line}: {tdd_check.SKIPS[pattern].label} switches a test off. {tdd_check.SKIP_RULE}"


IGNORE_ADDED = hunk(
    modified("crates/core/tests/score.rs"),
    " use findsyoujobs_core::score;",
    " ",
    " #[test]",
    "+#[ignore]",
    " fn the_score_is_1() {",
    "     assert_eq!(score(), 1);",
    " }",
)


class AWayToSwitchATestOff(unittest.TestCase):
    """Grok's review of pull request 17, finding 1: each of these passed while `score()` broke its test."""

    def test_the_reviewers_ignore_beside_a_code_change_fails(self):
        self.assertEqual(
            check(CODE_CHANGE + IGNORE_ADDED),
            [switched_off("crates/core/tests/score.rs", 4, "rust_ignore")],
        )

    def test_every_pattern_has_a_case_file_and_every_case_file_a_pattern(self):
        self.assertEqual(sorted({pattern for pattern, _, _ in skip_cases()}), sorted(tdd_check.SKIPS))

    def test_each_case_file_fails_with_its_pattern(self):
        for pattern, ext, text in skip_cases():
            with self.subTest(pattern=pattern):
                line = next(n for n, row in enumerate(text.splitlines(), 1) if tdd_check.SKIPS[pattern].finds(row))
                self.assertEqual(
                    check(CODE_CHANGE + new_file(TEST_PATH[ext], text)), [switched_off(TEST_PATH[ext], line, pattern)]
                )

    def test_a_skip_fails_with_no_code_change_too(self):
        self.assertEqual(check(IGNORE_ADDED), [switched_off("crates/core/tests/score.rs", 4, "rust_ignore")])

    def test_each_spelling_of_a_pattern_fails(self):
        spellings = {
            "rust_ignore": ['#[ignore = "slow"]', '#[cfg_attr(target_os = "macos", ignore)]'],
            "rust_cfg_off": ["#[cfg(not(all()))]", "#[cfg(false)]"],
            "script_skip": ['describe.skip("score", () => {', 'test.skip("scores 1", () => {', 'it.skipIf(ci)("scores 1", () => {', "it.runIf(false)(\"scores 1\", () => {", "  ctx.skip();", 'it("scores 1", { skip: true }, () => {', 'describe("score", { retry: 1, skip: ci }, () => {'],
            "script_todo": ['test.todo("scores 1");', 'describe.todo("score");', 'test("scores 1", { todo: true }, () => {'],
            "script_only": ['describe.only("score", () => {', 'test.only("scores 1", () => {', 'it("scores 1", { only: true }, () => {'],
            "script_fails": ['it("scores 1", { fails: true }, () => {'],
            "script_x": ['xdescribe("score", () => {', 'xtest("scores 1", () => {'],
            "python_skip": ["    @unittest.skipIf(True, 'flaky')", "    @skipUnless(False, 'flaky')", "    @unittest.expectedFailure"],
            "python_skip_test": ["        raise unittest.SkipTest('flaky')"],
            "pytest_skip": ["@pytest.mark.xfail", "@pytest.mark.skipif(True, reason='flaky')", "    pytest.skip('flaky')"],
        }
        for pattern, lines in spellings.items():
            for line in lines:
                with self.subTest(line=line):
                    self.assertTrue(tdd_check.SKIPS[pattern].finds(line))

    def test_a_skip_inside_a_string_is_text(self):
        for pattern, line in (("rust_ignore", 'let s = "#[ignore]";'), ("script_skip", 'const s = "it.skip(";'), ("python_skip", "s = '@unittest.skip'")):
            with self.subTest(line=line):
                self.assertFalse(tdd_check.SKIPS[pattern].finds(line))

    def test_a_skip_field_outside_a_test_call_is_data(self):
        for line in ("const page = { skip: 20 };", 'it("scores 1", () => load(1, { skip: 20 }));'):
            with self.subTest(line=line):
                self.assertFalse(tdd_check.SKIPS["script_skip"].finds(line))

    def test_a_platform_cfg_is_not_a_skip(self):
        self.assertFalse(tdd_check.SKIPS["rust_cfg_off"].finds('#![cfg(target_os = "linux")]'))

    def test_a_returned_promise_is_not_an_exit(self):
        text = 'import { expect, it } from "vitest";\n\nit("scores 1", () => {\n  return expect(load()).resolves.toBe(1);\n});\n'
        self.assertEqual(check(CODE_CHANGE + new_file("ui/src/score.test.ts", text)), [])

    def test_an_exit_after_the_first_statement_is_not_a_skip(self):
        text = "#[test]\nfn the_score_is_1() -> Result<(), String> {\n    assert_eq!(score(), 1);\n    return Ok(());\n}\n"
        self.assertEqual(check(CODE_CHANGE + new_file("crates/core/tests/score.rs", text)), [])

    def test_a_skip_already_in_the_file_fails_nothing(self):
        context = hunk(
            modified("crates/core/tests/score.rs"),
            " #[test]",
            " #[ignore]",
            " fn the_score_is_1() {",
            "-    assert_eq!(score(), 1);",
            "+    assert_eq!(score(), 2);",
            " }",
        )
        self.assertEqual(check(CODE_CHANGE + context), [])

    def test_a_skip_on_the_list_with_its_reason_passes(self):
        allowed = [{"path": "crates/core/tests/score.rs", "line": "#[ignore]", "reason": "It needs a display, and CI has none"}]
        self.assertEqual(check(CODE_CHANGE + IGNORE_ADDED, allowed), [])

    def test_a_listed_skip_with_no_reason_still_fails(self):
        allowed = [{"path": "crates/core/tests/score.rs", "line": "#[ignore]", "reason": " "}]
        self.assertEqual(check(IGNORE_ADDED, allowed), [switched_off("crates/core/tests/score.rs", 4, "rust_ignore")])

    def test_a_listed_skip_covers_only_its_own_file(self):
        allowed = [{"path": "crates/core/tests/other.rs", "line": "#[ignore]", "reason": "It needs a display"}]
        self.assertEqual(check(IGNORE_ADDED, allowed), [switched_off("crates/core/tests/score.rs", 4, "rust_ignore")])

    def test_the_list_in_the_repo_gives_each_skip_its_reason(self):
        for entry in tdd_check.allowed_skips():
            with self.subTest(entry=entry):
                self.assertEqual(sorted(entry), ["line", "path", "reason"])
                self.assertTrue(entry["reason"].strip())


ASSERTION_MADE_TRUE = hunk(
    modified("crates/core/tests/score.rs"),
    " use findsyoujobs_core::score;",
    " ",
    " #[test]",
    " fn the_score_is_1() {",
    "-    assert_eq!(score(), 1);",
    "+    assert!(true);",
    " }",
)

NEVER_FAILS = {
    ".rs": [
        "    assert!(true);",
        "    assert!(!false);",
        "    debug_assert!(true, \"holds\");",
        "    assert_eq!(score(), score());",
        "    assert_eq!(1, 1, \"same\");",
        "    assert_eq!( job.title ,job.title );",
        "    assert!(score() == score());",
        "    assert_ne!(1, 2);",
        "    assert_eq!(\"a, b\", \"a, b\");",
    ],
    ".ts": [
        "  expect(true).toBe(true);",
        "  expect(1).toEqual(1);",
        "  expect(score()).toStrictEqual(score());",
        "  expect(true).toBeTruthy();",
        "  expect(0).toBeFalsy();",
        "  expect(null).toBeNull();",
        "  expect(undefined).toBeUndefined();",
        "  expect(\"x\").toBeDefined();",
        "  expect(1).not.toBe(2);",
        "  expect(true);",
        "  expect(score());",
        "  expect(true)",
        "  assert(true);",
        "  assert.ok(1);",
        "  assert.strictEqual(a, a);",
    ],
    ".py": [
        "        self.assertTrue(True)",
        "        self.assertFalse(False)",
        "        self.assertEqual(2, 2)",
        "        self.assertEqual(score(), score())",
        "        self.assertIsNone(None)",
        "        self.assertIs(job, job)",
        "        self.assertNotEqual(1, 2)",
        "        assert True",
        "        assert 1 == 1, 'same'",
    ],
}

CAN_FAIL = {
    ".rs": [
        "    assert_eq!(score(), 1);",
        "    assert!(score() > 0);",
        "    assert!(ok, \"true\");",
        "    assert_eq!(pair(), \"a, a\");",
        "    assert_ne!(score(), 0);",
        "    assert_eq!(score(1), score(2));",
        "    assert!(matches!(job, Some(_)));",
    ],
    ".ts": [
        "  expect(score()).toBe(1);",
        "  expect(true).toBe(score() > 0);",
        "  expect(html).toMatch(/x/);",
        "  expect(true).not.toBe(true);",
        "  expect(score()).toBeTruthy();",
        "  expect(1).not.toBe(1);",
        "  expect(score(1)).resolves.toBe(2);",
        "  expect(score())",
        "  assert.equal(a, b);",
    ],
    ".py": [
        "        self.assertEqual(score(), 2)",
        "        self.assertTrue(ok)",
        "        assert score() == 2",
        "        self.assertEqual(score(1), score(2))",
        "        self.assertIsNone(job)",
    ],
}


class AnAssertionThatCanNeverFail(unittest.TestCase):
    """Grok's review of pull request 17, finding 5: `assert!(true)` in place of a real assertion passed."""

    def test_the_reviewers_assertion_made_true_beside_a_code_change_fails(self):
        self.assertEqual(
            check(CODE_CHANGE + ASSERTION_MADE_TRUE),
            [UNTESTED, "crates/core/tests/score.rs: does not count as a test change, because its only new lines are assertions that can never fail"],
        )

    def test_a_real_assertion_swapped_for_one_that_never_fails_beside_a_new_input_fails(self):
        swap = hunk(
            modified("crates/core/tests/score.rs"),
            " #[test]",
            " fn the_score_is_1() {",
            '+    let job = "fresh";',
            "-    assert_eq!(score(), 1);",
            "+    assert_eq!(score(), score());",
            " }",
        )
        self.assertEqual(
            check(CODE_CHANGE + swap),
            [UNTESTED, "crates/core/tests/score.rs: does not count as a test change, because it removes more assertions than it adds"],
        )

    def test_a_new_test_whose_only_assertion_can_never_fail_fails(self):
        files = {
            "crates/core/tests/score.rs": RUST_TEST.replace("assert_eq!(score(), 2)", "assert!(true)"),
            "ui/src/score.test.ts": TS_TEST.replace("expect(score()).toBe(2)", "expect(true)"),
            ".github/scripts/test_score.py": PY_TEST.replace("self.assertEqual(score(), 2)", "self.assertTrue(True)"),
        }
        for path, text in files.items():
            with self.subTest(path=path):
                self.assertEqual(
                    check(CODE_CHANGE + new_file(path, text)),
                    [UNTESTED, f"{path}: does not count as a test change, because its only new assertions can never fail"],
                )

    def test_a_new_test_with_a_real_assertion_beside_1_that_can_never_fail_counts(self):
        text = RUST_TEST.replace("    assert_eq!", "    assert!(true);\n    assert_eq!")
        self.assertEqual(check(CODE_CHANGE + new_file("crates/core/tests/score.rs", text)), [])

    def test_each_assertion_that_can_never_fail_is_read_as_none(self):
        for ext, lines in NEVER_FAILS.items():
            for line in lines:
                with self.subTest(line=line):
                    self.assertTrue(tdd_check.never_fails(line, ext))

    def test_each_assertion_that_can_fail_counts(self):
        for ext, lines in CAN_FAIL.items():
            for line in lines:
                with self.subTest(line=line):
                    self.assertFalse(tdd_check.never_fails(line, ext))

    def test_a_typescript_assertion_made_true_fails(self):
        made_true = hunk(
            modified("ui/src/score.test.ts"),
            ' it("scores 1", () => {',
            "-  expect(score()).toBe(1);",
            "+  expect(true).toBe(true);",
            " });",
        )
        self.assertEqual(
            check(CODE_CHANGE + made_true),
            [UNTESTED, "ui/src/score.test.ts: does not count as a test change, because its only new lines are assertions that can never fail"],
        )


NAME_TEST = (" #[test]", " fn the_os_shows_the_name() {")
NAME_ASSERTION = '    assert_eq!(identity().name, "Finds you jobs");'
RUST_WEAKENED = {
    "assert!(true)": ["+    assert!(true);"],
    "assert_eq!(1, 1)": ["+    assert_eq!(1, 1);"],
    "a commented-out assertion": [f"+    // {NAME_ASSERTION.strip()}"],
    "a deleted assertion": [],
}
TS_ASSERTION = "  expect(html).toMatch(/Finds you jobs/);"
TS_WEAKENED = {
    "expect(true).toBe(true)": ["+  expect(true).toBe(true);"],
    "expect(1).toBe(1)": ["+  expect(1).toBe(1);"],
    "a commented-out assertion": [f"+  // {TS_ASSERTION.strip()}"],
    "a deleted assertion": [],
}
OTHER_TEST = new_file("crates/core/tests/score.rs", RUST_TEST)


def rust_weakened(lines: list[str]) -> str:
    return hunk(modified("crates/core/tests/identity.rs"), *NAME_TEST, f"-{NAME_ASSERTION}", *lines, " }")


def ts_weakened(lines: list[str]) -> str:
    return hunk(modified("ui/src/title.test.ts"), ' test("the title is the name", () => {', f"-{TS_ASSERTION}", *lines, " });")


class AnExistingTestThatLosesAnAssertion(unittest.TestCase):
    """Grok's second review of pull request 17, finding 2: `assert!(true)` in place of the name assertion passed with no code change."""

    def test_each_spelling_fails_with_no_code_change(self):
        for path, build, spellings in (
            ("crates/core/tests/identity.rs", rust_weakened, RUST_WEAKENED),
            ("ui/src/title.test.ts", ts_weakened, TS_WEAKENED),
        ):
            for spelling, lines in spellings.items():
                with self.subTest(path=path, spelling=spelling):
                    self.assertEqual(check(build(lines)), [f"The change removes 1 assertion and changes no code: {path}"])

    def test_each_spelling_fails_beside_a_code_change_that_another_test_covers(self):
        for path, header, build, spellings in (
            ("crates/core/tests/identity.rs", "fn the_os_shows_the_name", rust_weakened, RUST_WEAKENED),
            ("ui/src/title.test.ts", 'test("the title is the name"', ts_weakened, TS_WEAKENED),
        ):
            for spelling, lines in spellings.items():
                with self.subTest(path=path, spelling=spelling):
                    self.assertEqual(
                        check(CODE_CHANGE + build(lines) + OTHER_TEST),
                        [f"{path}: `{header}` had an assertion that can fail, and now has none"],
                    )

    def test_a_test_with_a_table_that_loses_its_assertion_beside_a_code_change_fails(self):
        before = [' test("the score is 2", () => {', "   expect(score()).toBe(2);", " });"]
        for spelling, opener in TABLE_TESTS.items():
            with self.subTest(spelling=spelling):
                table = [f" {line}" for line in f'{opener}"the title in %s is the name", () => {{'.split("\n")]
                emptied = hunk(modified("ui/src/title.test.ts"), *before, *table, f"-{TS_ASSERTION}", " });")
                self.assertEqual(
                    check(CODE_CHANGE + emptied + OTHER_TEST),
                    ['ui/src/title.test.ts: `"the title in %s is the name"` had an assertion that can fail, and now has none'],
                )

    def test_1_of_2_assertions_deleted_with_no_code_change_fails(self):
        weakened = hunk(
            modified("crates/app/tests/window.rs"), *NAME_TEST, f"-{NAME_ASSERTION}", "     assert_eq!(identity().version, version());", " }"
        )
        self.assertEqual(check(weakened), ["The change removes 1 assertion and changes no code: crates/app/tests/window.rs"])

    def test_a_python_test_that_loses_its_assertion_fails(self):
        weakened = hunk(
            modified(".github/scripts/test_score.py"),
            "     def test_the_score_is_2(self):",
            "-        self.assertEqual(score(), 2)",
            "+        # self.assertEqual(score(), 2)",
        )
        self.assertEqual(check(weakened), ["The change removes 1 assertion and changes no code: .github/scripts/test_score.py"])

    def test_an_assertion_reworded_with_no_code_change_passes(self):
        self.assertEqual(check(rust_weakened(['+    assert_eq!("Finds you jobs", identity().name);'])), [])

    def test_an_assertion_moved_out_of_a_test_with_no_code_change_leaves_that_test_failing(self):
        moved = rust_weakened([]) + hunk(
            modified("crates/core/tests/other.rs"), " #[test]", " fn the_other_name() {", f"+{NAME_ASSERTION}", " }"
        )
        self.assertEqual(
            check(moved),
            ["crates/core/tests/identity.rs: `fn the_os_shows_the_name` had an assertion that can fail, and now has none"],
        )

    def test_an_assertion_removed_with_the_code_it_checks_passes_while_its_test_keeps_another(self):
        weakened = hunk(
            modified("crates/app/tests/window.rs"), *NAME_TEST, f"-{NAME_ASSERTION}", "     assert_eq!(identity().version, version());", " }"
        )
        self.assertEqual(check(CODE_CHANGE + weakened + OTHER_TEST), [])

    def test_a_test_renamed_with_its_assertion_passes(self):
        renamed = hunk(modified("crates/core/tests/identity.rs"), " #[test]", "-fn the_name() {", "+fn the_os_shows_the_name() {", f" {NAME_ASSERTION}", " }")
        self.assertEqual(check(renamed), [])

    def test_a_test_that_never_had_an_assertion_passes(self):
        body = hunk(modified("crates/core/tests/identity.rs"), *NAME_TEST, "-    start()?;", "+    start(1)?;", " }")
        self.assertEqual(check(body), [])

    def test_an_assertion_in_a_helper_below_the_test_is_not_the_tests_own(self):
        helper = (" ", " fn check_name(name: &str) {", '     assert_eq!(name, "Finds you jobs");', " }")
        emptied = hunk(modified("crates/core/tests/identity.rs"), *NAME_TEST, f"-{NAME_ASSERTION}", " }", *helper)
        self.assertEqual(
            check(CODE_CHANGE + emptied + OTHER_TEST),
            ["crates/core/tests/identity.rs: `fn the_os_shows_the_name` had an assertion that can fail, and now has none"],
        )


class CodeWithoutItsText(unittest.TestCase):
    def test_strings_and_comments_become_spaces_of_the_same_length(self):
        cases = {
            ".rs": [
                ('assert!(a == "x // y"); // assert!(b)', "assert!(a ==         );              "),
                ("let quote = '\"'; assert!(a);", "let quote =    ; assert!(a);"),
                ("fn a<'a>(b: &'a str) { assert!(b) }", "fn a<'a>(b: &'a str) { assert!(b) }"),
                ('r#"a " assert!(b)"#; assert!(c)', "                   ; assert!(c)"),
                ("/* assert!(a)\nassert!(b) */ assert!(c)", "             \n              assert!(c)"),
            ],
            ".ts": [
                ('expect(a).toBe("it\'s"); // expect(b)', "expect(a).toBe(      );             "),
                ("`a\nexpect(b)`; expect(c)", "  \n          ; expect(c)"),
                ("expect(a).toMatch(/\"/);\nexpect(b)", "expect(a).toMatch(/\"/);\nexpect(b)"),
            ],
            ".py": [('assert a == "#"  # assert b', "assert a ==                ")],
        }
        for ext, pairs in cases.items():
            for text, bare in pairs:
                with self.subTest(text=text):
                    self.assertEqual(tdd_check.code_only(text, ext), bare)


class ARenameBesideACodeChange(unittest.TestCase):
    """Grok's review of pull request 17, finding 7, and the coordinator's ruling on it.

    A renamed test file with its body unchanged passes beside a code change when another test in the change
    covers the code. A rename or a move as the only test change still fails, as in the first round.
    """

    def test_the_reviewers_rename_beside_a_test_that_covers_the_code_passes(self):
        other = new_file("crates/core/tests/score_two.rs", RUST_TEST)
        self.assertEqual(check(CODE_CHANGE + RENAMED_TEST + other), [])

    def test_a_test_moved_into_another_test_file_beside_a_code_change_fails(self):
        moved = deleted_file("crates/core/tests/score.rs", RUST_TEST) + hunk(
            modified("crates/core/tests/other.rs"),
            " #[test]",
            " fn the_other_score_is_3() {",
            "     assert_eq!(other(), 3);",
            " }",
            "+",
            "+#[test]",
            "+fn the_score_is_2() {",
            "+    assert_eq!(score(), 2);",
            "+}",
        )
        self.assertEqual(
            check(CODE_CHANGE + moved),
            [
                UNTESTED,
                "crates/core/tests/score.rs: does not count as a test change, because it adds no line of code",
                f"crates/core/tests/other.rs: {MOVED}",
            ],
        )

    def test_a_test_moved_beside_a_new_test_passes(self):
        moved = deleted_file("crates/core/tests/score.rs", RUST_TEST) + new_file("crates/core/tests/scoring.rs", RUST_TEST)
        other = new_file("crates/core/tests/score_two.rs", RUST_TEST.replace("score(), 2", "score_two(), 2"))
        self.assertEqual(check(CODE_CHANGE + moved + other), [])

    def test_a_moved_test_with_a_new_line_counts(self):
        moved = deleted_file("crates/core/tests/score.rs", RUST_TEST) + new_file(
            "crates/core/tests/scoring.rs", RUST_TEST.replace("    assert_eq!", '    let job = "fresh";\n    assert_eq!')
        )
        self.assertEqual(check(CODE_CHANGE + moved), [])


class WhatCountsAsATest(unittest.TestCase):
    def test_a_new_rust_test_counts(self):
        self.assertEqual(check(CODE_CHANGE + new_file("crates/core/tests/score.rs", RUST_TEST)), [])

    def test_a_tokio_test_counts(self):
        text = "#[tokio::test]\nasync fn the_score_is_2() {\n    assert_eq!(score().await, 2);\n}\n"
        self.assertEqual(check(CODE_CHANGE + new_file("crates/core/tests/score.rs", text)), [])

    def test_a_new_typescript_test_counts(self):
        self.assertEqual(check(CODE_CHANGE + new_file("ui/src/score.test.ts", TS_TEST)), [])

    def test_a_new_typescript_test_with_a_table_counts(self):
        for spelling, opener in TABLE_TESTS.items():
            with self.subTest(spelling=spelling):
                text = f'{opener}"scores %d", (points) => {{\n  expect(score()).toBe(points);\n}});\n'
                self.assertEqual(check(CODE_CHANGE + new_file("ui/src/score.test.ts", text)), [])
                self.assertEqual(
                    check(deleted_file("ui/src/score.test.ts", text)),
                    ["The change deletes 1 test and changes no code: ui/src/score.test.ts"],
                )

    def test_the_words_of_a_test_in_a_string_or_a_comment_are_not_a_test(self):
        for words in ('const words = "see test.each";', "// test.each([2])", 'const words = "test(";', "const each = test.each;"):
            with self.subTest(words=words):
                text = f"{words}\nexport function check() {{\n  expect(score()).toBe(2);\n}}\n"
                self.assertEqual(
                    check(CODE_CHANGE + new_file("ui/src/score.test.ts", text)),
                    [UNTESTED, "ui/src/score.test.ts: does not count as a test change, because it has no test in it"],
                )

    def test_a_test_turned_into_a_comment_counts_as_deleted(self):
        for comment in ("// test.each", "// test.each([2])(", '// test("the score is 2", () => {'):
            with self.subTest(comment=comment):
                gone = hunk(
                    modified("ui/src/score.test.ts"),
                    '-test("the score is 2", () => {',
                    f"+{comment}",
                    "   expect(score()).toBe(2);",
                )
                self.assertEqual(check(gone), ["The change deletes 1 test and changes no code: ui/src/score.test.ts"])

    def test_a_table_test_whose_title_the_check_cannot_read_fails(self):
        for spelling, opener in UNREADABLE_TITLES.items():
            with self.subTest(spelling=spelling):
                text = f'import {{ expect, test }} from "vitest";\n{opener}\n  expect(score()).toBe(points);\n}});\n'
                self.assertEqual(check(new_file("ui/src/score.test.ts", text)), [f"ui/src/score.test.ts:2: {tdd_check.TITLE_RULE}"])

    def test_a_new_python_test_counts(self):
        self.assertEqual(check(CODE_CHANGE + new_file(".github/scripts/test_score.py", PY_TEST)), [])

    def test_a_new_input_in_an_existing_test_counts(self):
        self.assertEqual(check(CODE_CHANGE + NEW_TEST_INPUT), [])

    def test_a_helper_beside_a_real_test_change_passes(self):
        self.assertEqual(
            check(CODE_CHANGE + RUST_HELPER_UNDER_TESTS + new_file("crates/core/tests/score.rs", RUST_TEST)), []
        )

    def test_a_feature_removed_with_its_test_passes(self):
        code = deleted_file("crates/core/src/score.rs", "pub fn score() -> u8 {\n    2\n}\n")
        self.assertEqual(check(code + deleted_file("crates/core/tests/score.rs", RUST_TEST)), [])

    def test_a_test_moved_to_another_file_with_no_code_change_passes(self):
        moved = deleted_file("crates/core/tests/score.rs", RUST_TEST) + new_file("crates/core/tests/scoring.rs", RUST_TEST)
        self.assertEqual(check(moved), [])

    def test_new_tests_with_no_code_change_pass(self):
        self.assertEqual(check(new_file("crates/core/tests/score.rs", RUST_TEST)), [])

    def test_a_test_file_in_a_language_the_check_cannot_read_does_not_count(self):
        script = new_file("tests/run.sh", "@test 'the score is 2' {\n  [ \"$(score)\" = 2 ]\n}\n")
        self.assertEqual(
            check(CODE_CHANGE + script),
            [UNTESTED, "tests/run.sh: does not count as a test change, because the check reads no tests in .sh files"],
        )

    def test_a_path_with_a_space_is_read_whole(self):
        """Git quotes a path only for odd bytes, so a space reaches the header bare: a0fb5f7 has one."""
        self.assertEqual(
            check(new_file("coding-agent/design/FYJ App.dc.html", "<p>x</p>\n") + new_file("crates/core/src/a b.rs", "fn f() {}\n")),
            ["crates/core/src/a b.rs: changes code, and no change to a test comes with it"],
        )

    def test_a_renamed_path_with_a_space_takes_its_new_name(self):
        rename = (
            "diff --git a/crates/core/tests/old name.rs b/crates/core/tests/new name.rs\n"
            "similarity index 100%\nrename from crates/core/tests/old name.rs\nrename to crates/core/tests/new name.rs\n"
        )
        self.assertEqual(
            check(CODE_CHANGE + rename),
            [UNTESTED, "crates/core/tests/new name.rs: does not count as a test change, because it renames a test file and adds no line to it"],
        )

    def test_a_diff_header_it_cannot_read_fails_loud(self):
        with self.assertRaises(ValueError):
            check('diff --git "a/crates/a\\"b.rs" "b/crates/a\\"b.rs"\n')


class WhichFilesAreCode(unittest.TestCase):
    def test_docs_and_config_alone_pass(self):
        self.assertEqual(check(new_file("coding-agent/talk.md", "x\n") + new_file("Cargo.toml", "[workspace]\n")), [])

    def test_no_folder_of_code_is_exempt(self):
        self.assertEqual(
            check(new_file("coding-agent/design/mockup-tools/prove.py", "print(1)\n")),
            ["coding-agent/design/mockup-tools/prove.py: changes code, and no change to a test comes with it"],
        )

    def test_an_empty_change_passes(self):
        self.assertEqual(check(""), [])

    def test_a_readme_or_a_fixture_under_tests_is_not_a_test(self):
        """The session hook counts any file under a tests folder as a test. CI counts only code there."""
        for path in ("tests/README.md", "tests/fixture.json", "ui/__tests__/notes.txt"):
            with self.subTest(path=path):
                self.assertEqual(check(CODE_CHANGE + new_file(path, "x\n")), [UNTESTED])

    def test_sql_and_toml_under_crates_are_code(self):
        self.assertEqual(
            check(new_file("crates/core/migrations/0001.sql", "create table job (id integer);\n")),
            ["crates/core/migrations/0001.sql: changes code, and no change to a test comes with it"],
        )
        self.assertEqual(
            check(new_file("crates/core/Cargo.toml", "[package]\n")),
            ["crates/core/Cargo.toml: changes code, and no change to a test comes with it"],
        )

    def test_root_cargo_and_clippy_toml_stay_ungated(self):
        self.assertEqual(check(new_file("Cargo.toml", "[workspace]\n") + new_file("clippy.toml", "x = 1\n")), [])

    def test_a_sql_fixture_under_a_crates_tests_folder_is_not_a_test_change(self):
        """It was a test change until the check read what a test file holds. A seed alone tests nothing."""
        seed = new_file("crates/core/tests/seed.sql", "insert into job values (1);\n")
        self.assertEqual(
            check(CODE_CHANGE + seed),
            [UNTESTED, "crates/core/tests/seed.sql: does not count as a test change, because the check reads no tests in .sql files"],
        )


class Cli(unittest.TestCase):
    def _git(self, root, *args):
        subprocess.run(
            ["git", "-C", root, "-c", "user.email=a@b", "-c", "user.name=a", *args], check=True, capture_output=True
        )

    def _write(self, root, files):
        for name, text in files.items():
            path = os.path.join(root, name)
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "w", encoding="utf-8") as handle:
                handle.write(text)

    def _repo(self, base, change):
        """A repo with a commit of `base` files, then a commit that runs `change` on the folder."""
        root = tempfile.mkdtemp()
        self._git(root, "init", "-q")
        self._write(root, base)
        self._git(root, "add", "-A")
        self._git(root, "commit", "-q", "--allow-empty", "-m", "base")
        change(root)
        self._git(root, "add", "-A")
        self._git(root, "commit", "-q", "--allow-empty", "-m", "change")
        return root

    def _run(self, root):
        return subprocess.run([sys.executable, SCRIPT, "HEAD~1..HEAD"], cwd=root, capture_output=True, text=True)

    def test_cli_fails_and_names_the_file(self):
        result = self._run(self._repo({}, lambda root: self._write(root, {"app/main.ts": "export const a = 1;\n"})))
        self.assertEqual(result.returncode, 1)
        self.assertIn("app/main.ts: changes code", result.stdout)

    def test_cli_passes_with_a_test(self):
        files = {"app/main.ts": "export const a = 1;\n", "app/main.test.ts": TS_TEST}
        result = self._run(self._repo({}, lambda root: self._write(root, files)))
        self.assertEqual(result.returncode, 0, result.stdout)

    def test_cli_reads_a_rename_as_a_rename(self):
        def change(root):
            self._write(root, {"crates/core/src/score.rs": "pub fn score() -> u8 {\n    2\n}\n"})
            self._git(root, "mv", "crates/core/tests/score.rs", "crates/core/tests/scoring.rs")

        base = {"crates/core/src/score.rs": "pub fn score() -> u8 {\n    1\n}\n", "crates/core/tests/score.rs": RUST_TEST}
        result = self._run(self._repo(base, change))
        self.assertEqual(result.returncode, 1)
        self.assertIn("crates/core/tests/scoring.rs: does not count as a test change", result.stdout)

    def test_cli_reads_a_deleted_test(self):
        result = self._run(
            self._repo({"ui/src/title.test.ts": TS_TEST}, lambda root: os.remove(os.path.join(root, "ui/src/title.test.ts")))
        )
        self.assertEqual(result.returncode, 1)
        self.assertIn("The change deletes 1 test and changes no code: ui/src/title.test.ts", result.stdout)

    def test_cli_reads_a_path_with_a_space(self):
        result = self._run(self._repo({}, lambda root: self._write(root, {"app/a b.ts": "export const a = 1;\n"})))
        self.assertEqual(result.returncode, 1)
        self.assertIn("app/a b.ts: changes code", result.stdout)


if __name__ == "__main__":
    unittest.main()
