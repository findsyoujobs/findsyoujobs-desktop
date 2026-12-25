"""Tests for crates/core/data/cut_titles.py. Run: python3 -m unittest discover .github/scripts"""

import gzip
import os
import subprocess
import sys
import tempfile
import unittest

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
SCRIPT = os.path.join(ROOT, "crates", "core", "data", "cut_titles.py")


def cut(postings, onet):
    with tempfile.TemporaryDirectory() as folder:
        paths = [os.path.join(folder, name) for name in ("postings.tsv.gz", "onet.txt", "titles.tsv.gz")]
        with gzip.open(paths[0], "wt", encoding="utf-8") as file:
            file.writelines(f"{board}\t{title}\n" for board, title in postings)
        with open(paths[1], "w", encoding="utf-8") as file:
            file.write("O*NET-SOC Code\tAlternate Title\tShort Title\tSource(s)\n")
            file.writelines(f"11-1011.00\t{title}\tn/a\t08\n" for title in onet)
        subprocess.run([sys.executable, SCRIPT, *paths], check=True, stdout=subprocess.PIPE)
        with gzip.open(paths[2], "rt", encoding="utf-8") as file:
            return file.read().splitlines()


class CutTitles(unittest.TestCase):
    def test_a_title_of_2_employers_comes_with_their_number_and_no_team_place_or_level(self):
        postings = [
            ("acme", "Senior Data Engineer, Payments (Berlin)"),
            ("acme", "Data Engineer II"),
            ("initech", "Data Engineer - Remote"),
            ("initech", "Sr. Data Engineer"),
            ("hooli", "Data Engineer"),
            ("hooli", "Pilot"),
        ]
        self.assertEqual(cut(postings, []), ["3\tData Engineer", "2\tSenior Data Engineer"])

    def test_a_team_a_level_and_a_title_of_1_employer_are_left_out(self):
        postings = [(board, title) for board in ("acme", "hooli") for title in ("Marketing", "Senior Manager")]
        self.assertEqual(cut([*postings, ("acme", "Baker")], []), [])

    def test_onets_titles_follow_the_shortest_first_with_no_bracket_and_no_repeat(self):
        postings = [("acme", "Baker"), ("hooli", "Baker")]
        onet = ["Registered Nurse (RN)", "baker", "Cook (Chef (Head))", "Broken (Bracket", "Cook"]
        self.assertEqual(cut(postings, onet), ["2\tBaker", "0\tCook", "0\tRegistered Nurse"])


if __name__ == "__main__":
    unittest.main()
