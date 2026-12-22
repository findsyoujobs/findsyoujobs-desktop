"""Set up and fill the task board: the GitHub Project "findsyoujobs build".

Needs the `project` token scope (`gh auth refresh -h github.com -s project`).
Safe to re-run: it creates what's missing, adds issues not yet on the board, and
gives a column only to items that have none, so a card someone moved stays put.

A task is Ready when it carries the `ready-for-agent` triage label, every issue
its body lists under "Depends on" is closed, and every earlier step's milestone
is closed. Everything else starts in Backlog.

Usage: python3 .github/scripts/board.py
"""

from __future__ import annotations

import json
import re
import subprocess

OWNER = "SrinivasRavi"
REPO = "findsyoujobs/findsyoujobs"
TITLE = "findsyoujobs build"
COLUMNS = [
    ("Backlog", "GRAY", "Not started; waits on something"),
    ("Ready", "BLUE", "Nothing it depends on is open"),
    ("In progress", "YELLOW", "An agent or the maintainer is on it"),
    ("In review", "PURPLE", "Done check passed; review or the maintainer's sign-off pending"),
    ("Done", "GREEN", "Closed with its evidence"),
]


def gh(*args: str) -> str:
    return subprocess.run(["gh", *args], capture_output=True, text=True, check=True).stdout


def ghj(*args: str):
    return json.loads(gh(*args))


def project_number() -> int:
    for p in ghj("project", "list", "--owner", OWNER, "--format", "json", "--limit", "100")["projects"]:
        if p["title"] == TITLE:
            return p["number"]
    created = ghj("project", "create", "--owner", OWNER, "--title", TITLE, "--format", "json")
    return created["number"]


def status_field(number: int) -> tuple[str, str, dict[str, str]]:
    project_id = ghj("project", "view", str(number), "--owner", OWNER, "--format", "json")["id"]
    for f in ghj("project", "field-list", str(number), "--owner", OWNER, "--format", "json")["fields"]:
        if f["name"] == "Status":
            return project_id, f["id"], {o["name"]: o["id"] for o in f.get("options", [])}
    raise SystemExit("the project has no Status field")


def set_columns(field_id: str, options: dict[str, str]) -> dict[str, str]:
    if [name for name, _, _ in COLUMNS] == list(options):
        return options
    opts = ",".join(
        '{name:%s,color:%s,description:%s}' % (json.dumps(n), c, json.dumps(d)) for n, c, d in COLUMNS
    )
    query = 'mutation{updateProjectV2Field(input:{fieldId:"%s",singleSelectOptions:[%s]}){projectV2Field{... on ProjectV2SingleSelectField{options{id name}}}}}' % (field_id, opts)
    out = ghj("api", "graphql", "-f", f"query={query}")
    new = out["data"]["updateProjectV2Field"]["projectV2Field"]["options"]
    return {o["name"]: o["id"] for o in new}


def main() -> None:
    number = project_number()
    subprocess.run(["gh", "project", "link", str(number), "--owner", OWNER, "--repo", REPO], capture_output=True)
    project_id, field_id, options = status_field(number)
    options = set_columns(field_id, options)

    issues = ghj("issue", "list", "--repo", REPO, "--state", "all", "--limit", "1000",
                 "--json", "number,url,state,body,labels,milestone")
    by_number = {i["number"]: i for i in issues}
    milestones = ghj("api", f"repos/{REPO}/milestones?state=all&per_page=100")
    open_steps = sorted(int(m["title"].split(":")[0].split()[1]) for m in milestones if m["state"] == "open")

    items = ghj("project", "item-list", str(number), "--owner", OWNER, "--format", "json", "--limit", "1000")["items"]
    on_board = {i["content"].get("number"): i for i in items if i.get("content")}

    for issue in sorted(issues, key=lambda i: i["number"]):
        item = on_board.get(issue["number"])
        if item is None:
            item = ghj("project", "item-add", str(number), "--owner", OWNER, "--url", issue["url"], "--format", "json")
        if item.get("status"):
            continue
        labels = {lab["name"] for lab in issue["labels"]}
        deps = [int(n) for n in re.findall(r"#(\d+) \(T", issue["body"] or "")]
        step = int(issue["milestone"]["title"].split(":")[0].split()[1]) if issue["milestone"] else None
        if issue["state"] == "CLOSED":
            column = "Done"
        elif "ready-for-agent" not in labels:
            column = "Backlog"
        elif any(by_number[d]["state"] != "CLOSED" for d in deps if d in by_number):
            column = "Backlog"
        elif step is not None and open_steps and step != open_steps[0]:
            column = "Backlog"
        else:
            column = "Ready"
        gh("project", "item-edit", "--id", item["id"], "--project-id", project_id,
           "--field-id", field_id, "--single-select-option-id", options[column])
        print(f"#{issue['number']} -> {column}")

    print(f"Board: https://github.com/users/{OWNER}/projects/{number} (project number {number})")


if __name__ == "__main__":
    main()
