"""Rows of real questions and real model texts for the spike's `held_out` test.

Usage: real_rows.py <a folder of your own>. It reads the lab's captured runs, which only the lab's
machine has, and writes `labels.tsv`, `essays-A.tsv` and `essays-B.tsv` to that folder. Those files hold
the answers of a real person, so they never go in a commit. Then, for each file:

    GATE_RESUME=<resume.txt> GATE_CAPTURED=<labels.tsv> GATE_ESSAYS=<essays-B.tsv> \
        cargo test -p findsyoujobs-core --lib held_out -- --nocapture
"""

import collections
import glob
import hashlib
import json
import os
import re
import sys

OUT = os.path.expanduser("~/.findsyoujobs-lab/out/")
KINDS = {"text": "text", "combo": "combo", "textarea": "long", "radio": "radio", "checkbox": "box", "buttons": "buttons", "select": "select"}
SELF_ID = re.compile(r"gender|race|ethnic|veteran|hispanic|disab|orientation|transgender", re.I)
YES_NO = re.compile(r"(\d+[.)] *)?(do|are|is|will|would|have|has|can|did|at the time|receive)\b", re.I)
BOARD = re.compile(r"(?:ashby|greenhouse|lever|smartrecruiters|workable|workday|icims|recruitee|teamtailor|personio|phenom|oracle|successfactors)-([A-Za-z0-9]+)")
FACT = re.compile(
    r"salary|ctc|compens|notice|authori|sponsor|citizen|visa|locat|based|relocat|country|city|pay |start|when |hear|legal"
    r"|right|address|agree|restrict|subject to|clearance|gender|ethnic|disab|pronoun", re.I)


def clean(text: object) -> str:
    return re.sub(r"\s+", " ", str(text)).strip()


def captured() -> list[dict]:
    """1 row for each label, section and kind of field, with how often a run read it."""
    rows: dict = {}
    os.chdir(OUT)
    paths = glob.glob("x44/runs/*/readback-final.json") + glob.glob("x44/runs/*/readback-p*.json")
    for path in paths + glob.glob("x52/**/readback-final.json", recursive=True):
        try:
            fields = json.load(open(path)).get("fields") or []
        except (ValueError, AttributeError) as error:
            print("skipped", path, error)
            continue
        for field in fields:
            label = (field.get("label") or "").strip()
            if not label:
                continue
            key = (label, field.get("section") or "", field.get("kind"))
            row = rows.setdefault(key, {"n": 0, "needed": 0, "options": [], "runs": set(), "texts": set()})
            row["n"] += 1
            row["needed"] += bool(field.get("required"))
            row["runs"].add(path.split("/")[-2])
            row["texts"].add(str(field.get("current") or ""))
            row["options"] = field.get("options") or row["options"]
    print(len(rows), "labels, sections and kinds from", len({run for row in rows.values() for run in row["runs"]}), "runs")
    return [{"label": label, "section": section, "kind": kind, **row, "run": sorted(row["runs"])[0]} for (label, section, kind), row in rows.items()]


def main() -> None:
    into = os.path.abspath(sys.argv[1])
    rows = captured()
    jobs = {job["key"]: job for job in json.load(open("x44/jobs.json"))}

    def job(run: str) -> dict:
        keys = [key for key in jobs if key in run]
        return jobs[max(keys, key=len)] if keys else {}

    made_up, fields = 0, 0
    with open(into + "/labels.tsv", "w") as out:
        for at, row in enumerate(rows):
            if row["kind"] not in KINDS:
                continue
            found, label, section = job(row["run"]), clean(row["label"]), clean(row["section"])
            options = [clean(one).replace("|", "/") for one in row["options"]]
            if section == "Phone" or section.rstrip("*") == label.rstrip("*"):
                section = ""
            if not options and row["kind"] in ("combo", "select", "buttons", "radio"):
                options = ["Yes", "No", "Decline to self-identify"] if SELF_ID.search(label) else ["Yes", "No"] if YES_NO.match(label) else []
                made_up += bool(options)
            kind = "boxes" if row["kind"] == "checkbox" and len(options) > 1 else KINDS[row["kind"]]
            board = BOARD.search(row["run"])
            company = clean(found.get("company", "")) or (board.group(1) if board else "-")
            label = " " + label if label.startswith("#") else label
            place = clean(found.get("location", "") or "Bengaluru, India")
            title = clean(found.get("title", "")) or "-"
            out.write("\t".join([f"L{at}", kind, "1" if row["needed"] else "0", section, label, "|".join(options), company, title, place]) + "\n")
            fields += row["n"]
    print("options made up for", made_up, "rows,", fields, "fields in all")

    counts: collections.Counter = collections.Counter()
    seen: set[str] = set()
    files = {half: open(f"{into}/essays-{half}.tsv", "w") for half in "AB"}
    for at, row in enumerate(rows):
        if row["kind"] not in ("textarea", "text") or FACT.search(row["label"]):
            continue
        for raw in sorted(row["texts"], key=len)[-3:]:
            if len(raw.split()) < 12 or raw in seen:
                continue
            seen.add(raw)
            half = "A" if int(hashlib.sha256(raw.encode()).hexdigest(), 16) % 2 == 0 else "B"
            text = clean(raw)
            if not re.search(r"[.!?]$", text):
                end = max(text.rfind(". "), text.rfind("! "), text.rfind("? "))
                if end < 0:
                    continue
                text = text[: end + 1]
            found = job(row["run"])
            files[half].write(f"E{at}\t{clean(found.get('company', '')) or '-'}\t{clean(found.get('title', '')) or '-'}\t{text}\n")
            counts[half] += 1
    print("texts", dict(counts))


if __name__ == "__main__":
    main()
