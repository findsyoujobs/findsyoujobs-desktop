"""Test map: every requirement has a proof, and every proof names a real requirement.

A requirement is a row `| <a id="r5-1"></a>R5.1 | ... |` in coding-agent/specs/.
It is proved by a J test row in coding-agent/docs/test.md section 11, or listed
in that file's section 12 for module tests. Each row of test.md section 2.1, the
parts table, names its harm, its properties, its J tests and its live gate, and
every J test outside J0 (the rig) and JR (the red team) and every property
belongs to at least 1 part. A property row
`| <a id="p1"></a>P1 | ... |` in coding-agent/docs/verify.md is a formal check
and must cite at least 1 requirement. With --code DIR, every J and P id in the
docs must appear in a file under DIR, and every id under DIR must be in the docs.

Usage: python3 .github/scripts/testmap.py [--code DIR]
"""

from __future__ import annotations

import collections
import glob
import os
import re
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

_REQ_ROW = re.compile(r'^\| <a id="r\d+-\d+"></a>(R\d+\.\d+) \|', re.M)
_J_ROW = re.compile(r"^\| (J[\dWR]+\.\d+) \|(.*)$", re.M)
_P_ROW = re.compile(r'^\| <a id="p\d+"></a>(P\d+) \|(.*)$', re.M)
_CITE = re.compile(r"\[(R\d+\.\d+)\]")
_CODE_ID = re.compile(r"\b(J[\dWR]+\.\d+|P\d+)\b")
_J_SPAN = re.compile(r"(J[\dWR]+)\.(\d+)(?: to \1\.(\d+))?")
_P_ID = re.compile(r"\b(P\d+)\b")
_PARTS = "### 2.1 The parts"
_NO_PART = ("J0.", "JR.")


def _read(path: str) -> str:
    with open(path, encoding="utf-8") as handle:
        return handle.read()


def _twice(ids: list[str]) -> list[str]:
    return [f"{i} is listed twice" for i, n in collections.Counter(ids).items() if n > 1]


def _docs(root: str):
    specs = sorted(glob.glob(os.path.join(root, "coding-agent/specs/*.md")))
    reqs = [r for path in specs for r in _REQ_ROW.findall(_read(path))]
    test = _read(os.path.join(root, "coding-agent/docs/test.md"))
    jrows = _J_ROW.findall(test)
    start = test.index("## 12. Left to module tests")
    module = set(_CITE.findall(test[start : test.index("\n## 13.", start)]))
    prows = _P_ROW.findall(_read(os.path.join(root, "coding-agent/docs/verify.md")))
    return reqs, jrows, module, prows


def _part_rows(test: str) -> list[list[str]]:
    if _PARTS not in test:
        raise ValueError(f"test.md has no '{_PARTS}' section")
    start = test.index(_PARTS)
    block = test[start : test.index("\n### ", start + 1)]
    lines = [line for line in block.splitlines() if line.startswith("| ")]
    return [[cell.strip() for cell in line.strip().strip("|").split("|")] for line in lines[1:]]


def _j_cited(cell: str, catalogue: list[str], part: str, problems: list[str]) -> set[str]:
    cited = set()
    for group, first, last in _J_SPAN.findall(cell):
        low, high = int(first), int(last or first)
        for end in {low, high}:
            if f"{group}.{end}" not in catalogue:
                problems.append(f"Part '{part}' cites {group}.{end}, which the catalogue doesn't hold")
        cited.update(j for j in catalogue if j.split(".")[0] == group and low <= int(j.split(".")[1]) <= high)
    return cited


def check_parts(test: str, jids: list[str], pids: list[str]) -> list[str]:
    problems, claimed_j, claimed_p = [], set(), set()
    for cells in _part_rows(test):
        part = cells[0]
        if len(cells) != 7:
            problems.append(f"Part '{part}' has {len(cells)} cells, not 7")
            continue
        _, _, _, harm, props, jtests, live = cells
        if harm in ("", "None"):
            problems.append(f"Part '{part}' names no harm")
        if not props:
            problems.append(f"Part '{part}' names no properties, not even None")
        for pid in _P_ID.findall(props + " " + live):
            claimed_p.add(pid)
            if pid not in pids:
                problems.append(f"Part '{part}' cites {pid}, which verify.md doesn't hold")
        if props == "All":
            claimed_p.update(pids)
        tested = _j_cited(jtests, jids, part, problems)
        if not tested:
            problems.append(f"Part '{part}' names no J test")
        if not live:
            problems.append(f"Part '{part}' names no live gate, not even None")
        claimed_j |= tested | _j_cited(live, jids, part, problems)
    problems += [
        f"{j} belongs to no part in test.md section 2.1"
        for j in jids
        if j not in claimed_j and not j.startswith(_NO_PART)
    ]
    problems += [f"{p} belongs to no part in test.md section 2.1" for p in pids if p not in claimed_p]
    return problems


def check_docs(root: str = REPO) -> list[str]:
    reqs, jrows, module, prows = _docs(root)
    known = set(reqs)
    problems = _twice(reqs) + _twice([j for j, _ in jrows]) + _twice([p for p, _ in prows])
    proved = set(module)
    for jid, rest in jrows:
        for cited in _CITE.findall(rest):
            proved.add(cited)
            if cited not in known:
                problems.append(f"{jid} cites {cited}, which no spec holds")
    for pid, rest in prows:
        cites = _CITE.findall(rest)
        if not cites:
            problems.append(f"{pid} cites no requirement")
        problems += [f"{pid} cites {c}, which no spec holds" for c in cites if c not in known]
    test = _read(os.path.join(root, "coding-agent/docs/test.md"))
    problems += check_parts(test, [j for j, _ in jrows], [p for p, _ in prows])
    seen = set()
    for req in reqs:
        if req not in proved and req not in seen:
            problems.append(f"{req} has no J test and is not in test.md section 12")
        seen.add(req)
    return problems


def check_code(root: str, code_dir: str) -> list[str]:
    _, jrows, _, prows = _docs(root)
    documented = [j for j, _ in jrows] + [p for p, _ in prows]
    found = set()
    for folder, _, files in os.walk(code_dir):
        for name in files:
            with open(os.path.join(folder, name), encoding="utf-8", errors="replace") as handle:
                found.update(_CODE_ID.findall(handle.read()))
    problems = [f"{i} has no test code" for i in documented if i not in found]
    problems += [f"{i} is in test code but not in test.md or verify.md" for i in sorted(found - set(documented))]
    return problems


def main(argv: list[str]) -> int:
    problems = check_docs()
    if argv[:1] == ["--code"]:
        problems += check_code(REPO, argv[1])
    for problem in problems:
        print(problem)
    print(f"{len(problems)} test map problem(s).")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
