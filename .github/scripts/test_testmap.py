"""Tests for testmap.py. Run: python3 -m unittest discover .github/scripts"""

import os
import tempfile
import unittest

from testmap import check_code, check_docs

SPEC = (
    "| # | Requirement | Label |\n|---|---|---|\n"
    '| <a id="r5-1"></a>R5.1 | 19 sources ship | Requirement |\n'
    '| <a id="r5-2"></a>R5.2 | Short postings drop | Requirement |\n'
)
PARTS = (
    "### 2.1 The parts\n\n| Part | Version | Step | The harm when it is wrong | Properties | J tests | Live |\n"
    "|---|---|---|---|---|---|---|\n"
    "| Discovery | v0.1.0 | 5 | Missed jobs | [P1][vp1] | [J5.1][t-j5] | [J5.2][t-j5] |\n\n"
    "### 2.2 The layers\n\n"
)
TEST = PARTS + (
    "## 11. The catalogue\n\n| ID | Case | Checks | Proves |\n|---|---|---|---|\n"
    "| J5.1 | Scan | Jobs show | [R5.1][sp5-1] |\n"
    "| J5.2 | Short | Dropped | [R5.2][sp5-2] |\n\n"
    "## 12. Left to module tests\n\n- Step 5: none.\n\n## 13. What breaks this plan\n"
)
VERIFY = (
    "| ID | Property | Requirements | Method | File |\n|---|---|---|---|---|\n"
    '| <a id="p1"></a>P1 | No duplicate | [R5.1][sp5-1] | Kani | `verify/src/p1.rs` |\n'
)


class Docs(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.root = self.dir.name
        for sub in ("coding-agent/specs", "coding-agent/docs"):
            os.makedirs(os.path.join(self.root, sub))
        self.write("coding-agent/specs/05-discovery.md", SPEC)
        self.write("coding-agent/docs/test.md", TEST)
        self.write("coding-agent/docs/verify.md", VERIFY)

    def write(self, name, text):
        with open(os.path.join(self.root, name), "w", encoding="utf-8") as handle:
            handle.write(text)

    def test_every_requirement_proved_passes(self):
        self.assertEqual(check_docs(self.root), [])

    def test_requirement_with_no_test_fails(self):
        self.write("coding-agent/specs/05-discovery.md", SPEC + '| <a id="r5-3"></a>R5.3 | 100 pages | Requirement |\n')
        self.assertEqual(check_docs(self.root), ["R5.3 has no J test and is not in test.md section 12"])

    def test_module_test_list_counts_as_proof(self):
        self.write("coding-agent/specs/05-discovery.md", SPEC + '| <a id="r5-3"></a>R5.3 | 100 pages | Requirement |\n')
        self.write("coding-agent/docs/test.md", TEST.replace("- Step 5: none.", "- Step 5: [R5.3][sp5-3]."))
        self.assertEqual(check_docs(self.root), [])

    def test_test_citing_a_missing_requirement_fails(self):
        self.write("coding-agent/docs/test.md", TEST.replace("[R5.2][sp5-2] |", "[R5.2][sp5-2], [R5.9][sp5-9] |"))
        self.assertEqual(check_docs(self.root), ["J5.2 cites R5.9, which no spec holds"])

    def test_property_citing_a_missing_requirement_fails(self):
        self.write("coding-agent/docs/verify.md", VERIFY.replace("[R5.1][sp5-1]", "[R5.7][sp5-7]"))
        self.assertEqual(check_docs(self.root), ["P1 cites R5.7, which no spec holds"])

    def test_property_with_no_requirement_fails(self):
        self.write("coding-agent/docs/verify.md", VERIFY.replace("[R5.1][sp5-1]", "none"))
        self.assertEqual(check_docs(self.root), ["P1 cites no requirement"])

    def test_duplicate_ids_fail(self):
        self.write("coding-agent/docs/test.md", TEST.replace("| J5.2 |", "| J5.1 |"))
        self.write("coding-agent/specs/05-discovery.md", SPEC + '| <a id="r5-2"></a>R5.2 | Again | Requirement |\n')
        self.assertEqual(
            sorted(check_docs(self.root)),
            ["J5.1 is listed twice", "Part 'Discovery' cites J5.2, which the catalogue doesn't hold", "R5.2 is listed twice"],
        )

    def test_part_row_missing_a_cell_fails(self):
        self.write("coding-agent/docs/test.md", TEST.replace(" [J5.2][t-j5] |\n", "\n"))
        self.assertEqual(
            check_docs(self.root),
            [
                "Part 'Discovery' has 6 cells, not 7",
                "J5.1 belongs to no part in test.md section 2.1",
                "J5.2 belongs to no part in test.md section 2.1",
                "P1 belongs to no part in test.md section 2.1",
            ],
        )

    def test_part_with_no_harm_fails(self):
        self.write("coding-agent/docs/test.md", TEST.replace("Missed jobs", "None"))
        self.assertEqual(check_docs(self.root), ["Part 'Discovery' names no harm"])

    def test_part_with_empty_properties_fails(self):
        self.write("coding-agent/docs/test.md", TEST.replace("[P1][vp1]", " "))
        self.assertEqual(
            check_docs(self.root),
            ["Part 'Discovery' names no properties, not even None", "P1 belongs to no part in test.md section 2.1"],
        )

    def test_part_may_say_none_yet_for_properties(self):
        self.write("coding-agent/docs/verify.md", VERIFY.replace("P1", "P2").replace("p1", "p2"))
        self.write("coding-agent/docs/test.md", TEST.replace("[P1][vp1]", "None yet").replace("| [J5.2][t-j5] |", "| [J5.2][t-j5], [P2][vp2] |"))
        self.assertEqual(check_docs(self.root), [])

    def test_part_citing_a_missing_property_fails(self):
        self.write("coding-agent/docs/test.md", TEST.replace("[P1][vp1]", "[P1][vp1], [P9][vp9]"))
        self.assertEqual(check_docs(self.root), ["Part 'Discovery' cites P9, which verify.md doesn't hold"])

    def test_part_with_no_j_test_fails(self):
        self.write("coding-agent/docs/test.md", TEST.replace("| [J5.1][t-j5] |", "| None |"))
        self.assertEqual(
            check_docs(self.root),
            ["Part 'Discovery' names no J test", "J5.1 belongs to no part in test.md section 2.1"],
        )

    def test_part_citing_a_missing_j_test_fails(self):
        self.write("coding-agent/docs/test.md", TEST.replace("[J5.1][t-j5] |", "[J5.1 to J5.3][t-j5] |"))
        self.assertEqual(check_docs(self.root), ["Part 'Discovery' cites J5.3, which the catalogue doesn't hold"])

    def test_part_range_covers_the_tests_between(self):
        self.write("coding-agent/docs/test.md", TEST.replace("[J5.1][t-j5] |", "[J5.1 to J5.2][t-j5] |").replace("| [J5.2][t-j5] |\n", "| None |\n"))
        self.assertEqual(check_docs(self.root), [])

    def test_part_with_empty_live_cell_fails(self):
        self.write("coding-agent/docs/test.md", TEST.replace("| [J5.2][t-j5] |\n", "|  |\n"))
        self.assertEqual(
            check_docs(self.root),
            ["Part 'Discovery' names no live gate, not even None", "J5.2 belongs to no part in test.md section 2.1"],
        )

    def test_j_test_in_no_part_fails(self):
        self.write("coding-agent/docs/test.md", TEST.replace("| [J5.2][t-j5] |\n", "| None |\n"))
        self.assertEqual(check_docs(self.root), ["J5.2 belongs to no part in test.md section 2.1"])

    def test_rig_and_red_team_tests_need_no_part(self):
        rows = "| J0.1 | Rig | Red | [R5.1][sp5-1] |\n| JR.1 | Cheat | Caught | [R5.1][sp5-1] |\n"
        self.write("coding-agent/docs/test.md", TEST.replace("| J5.2 | Short", rows + "| J5.2 | Short"))
        self.assertEqual(check_docs(self.root), [])

    def test_missing_parts_table_fails_loud(self):
        self.write("coding-agent/docs/test.md", TEST.replace("### 2.1 The parts", "### 2.1 Parts"))
        with self.assertRaises(ValueError):
            check_docs(self.root)

    def test_missing_verify_file_fails_loud(self):
        os.remove(os.path.join(self.root, "coding-agent/docs/verify.md"))
        with self.assertRaises(FileNotFoundError):
            check_docs(self.root)


class Code(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.root = self.dir.name
        for sub in ("coding-agent/specs", "coding-agent/docs", "tests"):
            os.makedirs(os.path.join(self.root, sub))
        for name, text in (
            ("coding-agent/specs/05-discovery.md", SPEC),
            ("coding-agent/docs/test.md", TEST),
            ("coding-agent/docs/verify.md", VERIFY),
        ):
            self.write(name, text)

    def write(self, name, text):
        with open(os.path.join(self.root, name), "w", encoding="utf-8") as handle:
            handle.write(text)

    def test_all_ids_in_code_pass(self):
        self.write("tests/discovery.spec.ts", "test('J5.1 scans', ...)\ntest('J5.2 drops', ...)\n")
        self.write("tests/p1.rs", "// P1 no duplicate\n")
        self.assertEqual(check_code(self.root, os.path.join(self.root, "tests")), [])

    def test_id_with_no_code_fails(self):
        self.write("tests/discovery.spec.ts", "test('J5.1 scans', ...)\n// P1\n")
        self.assertEqual(check_code(self.root, os.path.join(self.root, "tests")), ["J5.2 has no test code"])

    def test_code_id_missing_from_docs_fails(self):
        self.write("tests/discovery.spec.ts", "test('J5.1', ...)\ntest('J5.2', ...)\ntest('J5.9 extra', ...)\n// P1\n")
        self.assertEqual(
            check_code(self.root, os.path.join(self.root, "tests")),
            ["J5.9 is in test code but not in test.md or verify.md"],
        )


if __name__ == "__main__":
    unittest.main()
