#!/usr/bin/env python3
"""CI check: every check on a pull request's head ran on the base branch it has now.

Each job in WORKFLOWS checks out the head merged into the base, and the checks
of a diff read it from the base. Changing the base starts neither workflow, so
the old results stay on the same head commit. A pull request could turn green
on a branch that hides its untested code, and then change its base to `main`.

An edit starts only the Proof workflow, so this check runs there. It fails
when the edit changes the base, and on each later edit until both workflows
have started again after the change. A push starts them, and so does closing
and reopening the pull request. A rerun of an old run does not: it keeps the
old base and its first start time.

It is a check, and not an `if` that skips the jobs on an edit of the body,
because GitHub counts a skipped required check as passed.

What it cannot see: 2 open pull requests with the same head commit and
different bases. GitHub shows the results of both on that commit.

Run in CI: python3 .github/scripts/base_check.py <event json path>
"""

from __future__ import annotations

import json
import os
import sys
import urllib.request
from collections.abc import Callable
from typing import Any

WORKFLOWS = ("ci.yml", "repo.yml")
BASE_EVENTS = {"base_ref_changed", "automatic_base_change_succeeded"}
PAGE = 100
ADVICE = "Push a commit, or close and reopen the pull request, so every check runs on the new base"

Get = Callable[[str], Any]


def _base_changed_at(number: int, get: Get) -> str | None:
    times: list[str] = []
    page = 1
    while True:
        events = get(f"issues/{number}/timeline?per_page={PAGE}&page={page}")
        times += [event["created_at"] for event in events if event["event"] in BASE_EVENTS]
        if len(events) < PAGE:
            return max(times, default=None)
        page += 1


def _last_started_at(workflow: str, head: str, get: Get) -> str | None:
    runs = get(f"actions/workflows/{workflow}/runs?event=pull_request&head_sha={head}&per_page={PAGE}")["workflow_runs"]
    return max((run["created_at"] for run in runs), default=None)


def check(event: dict[str, Any], get: Get) -> list[str]:
    if event["action"] != "edited":
        print(f"The action is {event['action']}, which starts every check, so there is nothing to read")
        return []
    if "base" in event["changes"]:
        return [f"This edit changed the base branch, and the other checks ran on the old one. {ADVICE}"]
    pull_request = event["pull_request"]
    changed_at = _base_changed_at(pull_request["number"], get)
    if changed_at is None:
        print(f"GitHub's timeline for pull request {pull_request['number']} shows no change of its base branch")
        return []
    problems = []
    for workflow in WORKFLOWS:
        started_at = _last_started_at(workflow, pull_request["head"]["sha"], get)
        if started_at is None:
            problems.append(f"{workflow} never ran on this head commit, and the base branch changed at {changed_at}. {ADVICE}")
        elif started_at <= changed_at:
            problems.append(f"{workflow} last started at {started_at}, and the base branch changed at {changed_at}. {ADVICE}")
    if not problems:
        print(f"The base branch changed at {changed_at}, and {' and '.join(WORKFLOWS)} each started after that")
    return problems


def _get(path: str) -> Any:
    request = urllib.request.Request(
        f"{os.environ['GITHUB_API_URL']}/repos/{os.environ['GITHUB_REPOSITORY']}/{path}",
        headers={"Authorization": f"Bearer {os.environ['GITHUB_TOKEN']}", "Accept": "application/vnd.github+json"},
    )
    with urllib.request.urlopen(request, timeout=30) as response:
        return json.load(response)


def main() -> int:
    with open(sys.argv[1], encoding="utf-8") as handle:
        problems = check(json.load(handle), _get)
    print("\n".join(problems))
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
