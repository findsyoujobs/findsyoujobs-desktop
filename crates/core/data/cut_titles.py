"""Cuts titles.tsv.gz, the job titles that the title box suggests.

It writes 1 "<number of employers><TAB><title>" a line, from 2 files:

- The titles of real postings, packed with gzip, 1 "<employer><TAB><title>" a line. A title stays when 2
  employers or more use it.
- "Alternate Titles.txt" of the O*NET database, as downloaded. A title that no 2 employers use has the number 0.

Run it by hand: python3 cut_titles.py postings.tsv.gz "Alternate Titles.txt" titles.tsv.gz
"""

import collections
import csv
import gzip
import re
import sys

LEVEL = r"senior|junior|staff|principal|lead|associate|group|head|director|manager|executive|vice|president|vp|svp|avp|team|leader|regional|and|of|assistant|supervisor|specialist|general"
BEFORE = re.compile(r"^(?:(?:senior|junior|staff|principal|lead|associate)\s+)+", re.I)
NUMBER = re.compile(r"(?:\s+(?:i|ii|iii|iv|v|\d+))+$", re.I)
INTERN = re.compile(r"\s+(?:intern|internship)$", re.I)
ONLY_LEVEL = re.compile(rf"(?:(?:{LEVEL})\s*)+", re.I)
CUT = re.compile(r"\s+[-–—|/@:~]\s*|[,|:;•(\[]|\s*[–—]\s*|-\s")
ROLE = re.compile(
    r"(?:.* )?(?:\w*(?:er|or|ist|yst|ant|ian|tect|tive|eer)|lead|counsel|associate|intern|paralegal|clerk|cook"
    r"|agent|steward|actuary|sdet|sre|sde|ceo|cto|cfo|ciso|tpm|hrbp)"
    r"|(?:.* )?(?:head|director|chief|member) of .*",
    re.I,
)


def name(title):
    """The job's name in a posting's title, without its team, its place and its number."""
    title = re.sub(r"^\s*(?:\([^()]*\)|\[[^\[\]]*\]|【[^】]*】)\s*", "", title)
    title = re.sub(r"\([^()]*\)|\[[^\[\]]*\]", " | ", title)
    title = " ".join(CUT.split(title.strip())[0].split()).strip(" .*-/&")
    title = re.sub(r"\bSr\b\.?", "Senior", title, flags=re.I)
    return NUMBER.sub("", re.sub(r"\bJr\b\.?", "Junior", title, flags=re.I))


def is_title(text):
    whole = text.replace("AI/ML", "AI").replace("UI/UX", "UI").replace("C++", "C")
    return (
        re.fullmatch(r"[A-Za-z][A-Za-z .&'’-]*", whole) is not None
        and 2 < len(text) <= 60
        and ROLE.fullmatch(text) is not None
        and ONLY_LEVEL.fullmatch(text) is None
    )


def without_brackets(title):
    while "(" in title:
        shorter = re.sub(r"\s*\([^()]*\)", "", title)
        if shorter == title:
            return ""
        title = shorter
    return "" if ")" in title else " ".join(title.split())


def cut(postings, alternate_titles):
    """The rows of the file: the number of employers and the title, the most employers first, then the shortest."""
    employers = collections.defaultdict(set)
    written = collections.defaultdict(collections.Counter)
    for employer, title in postings:
        named = name(title)
        for text in {named, INTERN.sub("", BEFORE.sub("", named))}:
            if is_title(text):
                employers[text.lower()].add(employer)
                written[text.lower()][text] += 1
    rows = {
        key: (len(names), written[key].most_common(1)[0][0]) for key, names in employers.items() if len(names) > 1
    }
    for title in map(without_brackets, alternate_titles):
        if title:
            rows.setdefault(title.lower(), (0, title))
    return sorted(rows.values(), key=lambda row: (-row[0], len(row[1]), row[1].lower()))


def main():
    postings, onet, out = sys.argv[1:]
    with gzip.open(postings, "rt", encoding="utf-8") as file:
        lines = [line.rstrip("\n").split("\t") for line in file]
    with open(onet, encoding="utf-8", newline="") as file:
        alternate = [row["Alternate Title"].strip() for row in csv.DictReader(file, delimiter="\t", quoting=csv.QUOTE_NONE)]
    rows = cut(lines, alternate)
    with open(out, "wb") as file:
        file.write(gzip.compress("".join(f"{count}\t{title}\n" for count, title in rows).encode(), 9, mtime=0))
    print(len(rows), "titles,", sum(1 for count, _ in rows if count), "from postings")


if __name__ == "__main__":
    main()
