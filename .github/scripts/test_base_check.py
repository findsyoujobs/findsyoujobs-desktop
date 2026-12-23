"""Tests for .github/scripts/base_check.py. Run: python3 -m unittest discover .github/scripts"""

import contextlib
import io
import json
import os
import subprocess
import sys
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer

sys.path.insert(0, os.path.dirname(__file__))
base_check = __import__("base_check")

SCRIPT = os.path.join(os.path.dirname(__file__), "base_check.py")
WORKFLOWS = os.path.join(os.path.dirname(__file__), "..", "workflows")
HEAD = "883af9c0a50ce54a2309865c187519103dbe5876"
CI_RAN, BASE_CHANGED, BODY_EDITED = "2026-12-23T10:26:33Z", "2026-12-23T10:40:34Z", "2026-12-23T10:41:00Z"
ADVICE = "Push a commit, or close and reopen the pull request, so every check runs on the new base"


def event(action: str, **changes: dict) -> dict:
    edit = {"changes": changes} if action == "edited" else {}
    return {"action": action, **edit, "pull_request": {"number": 17, "head": {"sha": HEAD}}}


def timeline(*events: tuple[str, str]) -> list[dict]:
    return [{"event": name, "created_at": at} for name, at in events]


def github(events: list[dict], ci: list[str], repo: list[str]) -> dict[str, object]:
    """What GitHub's API answers for pull request 17: each path with its JSON."""
    answers: dict[str, object] = {}
    for page in range(len(events) // 100 + 1):
        answers[f"issues/17/timeline?per_page=100&page={page + 1}"] = events[page * 100 : (page + 1) * 100]
    for workflow, times in (("ci.yml", ci), ("repo.yml", repo)):
        path = f"actions/workflows/{workflow}/runs?event=pull_request&head_sha={HEAD}&per_page=100"
        answers[path] = {"workflow_runs": [{"created_at": at} for at in times]}
    return answers


def older(workflow: str, ran: str = CI_RAN) -> str:
    return f"{workflow} last started at {ran}, and the base branch changed at {BASE_CHANGED}. {ADVICE}"


class ABaseChange(unittest.TestCase):
    """Grok's review of pull request 17, finding 4: after a base change, the old results stay on the same head commit."""

    def check(self, event: dict, answers: dict[str, object]) -> list[str]:
        return base_check.check(event, answers.__getitem__)

    def test_the_edit_that_changes_the_base_fails(self):
        self.assertEqual(
            self.check(event("edited", base={"ref": {"from": "main"}}), {}),
            [f"This edit changed the base branch, and the other checks ran on the old one. {ADVICE}"],
        )

    def test_a_later_body_edit_does_not_turn_it_green(self):
        answers = github(timeline(("renamed", CI_RAN), ("base_ref_changed", BASE_CHANGED)), [CI_RAN], [CI_RAN])
        self.assertEqual(self.check(event("edited", body={"from": "old"}), answers), [older("ci.yml"), older("repo.yml")])

    def test_a_base_that_github_changed_on_a_branch_delete_counts(self):
        answers = github(timeline(("automatic_base_change_succeeded", BASE_CHANGED)), [CI_RAN], [CI_RAN])
        self.assertEqual(len(self.check(event("edited", body={"from": "old"}), answers)), 2)

    def test_a_base_change_past_the_first_100_events_counts(self):
        events = timeline(*[("commented", CI_RAN)] * 100, ("base_ref_changed", BASE_CHANGED))
        self.assertEqual(len(self.check(event("edited", body={"from": "old"}), github(events, [CI_RAN], [CI_RAN]))), 2)

    def test_a_body_edit_passes_once_every_check_ran_on_the_new_base(self):
        answers = github(timeline(("base_ref_changed", BASE_CHANGED)), [BODY_EDITED, CI_RAN], [CI_RAN, BODY_EDITED])
        self.assertEqual(self.check(event("edited", body={"from": "old"}), answers), [])

    def test_1_workflow_that_did_not_run_again_fails(self):
        answers = github(timeline(("base_ref_changed", BASE_CHANGED)), [BODY_EDITED], [CI_RAN])
        self.assertEqual(self.check(event("edited", body={"from": "old"}), answers), [older("repo.yml")])

    def test_a_run_in_the_same_second_as_the_change_counts_as_old(self):
        answers = github(timeline(("base_ref_changed", BASE_CHANGED)), [BASE_CHANGED], [BODY_EDITED])
        self.assertEqual(self.check(event("edited", body={"from": "old"}), answers), [older("ci.yml", BASE_CHANGED)])

    def test_a_workflow_that_never_ran_on_this_head_fails(self):
        answers = github(timeline(("base_ref_changed", BASE_CHANGED)), [], [BODY_EDITED])
        self.assertEqual(
            self.check(event("edited", body={"from": "old"}), answers),
            [f"ci.yml never ran on this head commit, and the base branch changed at {BASE_CHANGED}. {ADVICE}"],
        )

    def test_a_body_edit_with_no_base_change_passes(self):
        answers = github(timeline(("renamed", BODY_EDITED)), [CI_RAN], [CI_RAN])
        self.assertEqual(self.check(event("edited", body={"from": "old"}), answers), [])

    def test_a_push_or_a_reopen_starts_every_check_so_nothing_is_read(self):
        for action in ("opened", "synchronize", "reopened"):
            with self.subTest(action=action):
                self.assertEqual(self.check(event(action), {}), [])


class WhatThePassingRunRead(unittest.TestCase):
    """A pass with no output can't be told from a check that read nothing, so the Proof job's log says what it read."""

    def said(self, event: dict, answers: dict[str, object]) -> str:
        with contextlib.redirect_stdout(io.StringIO()) as out:
            self.assertEqual(base_check.check(event, answers.__getitem__), [])
        return out.getvalue().strip()

    def test_each_pass_says_what_it_read(self):
        changed = github(timeline(("base_ref_changed", BASE_CHANGED)), [BODY_EDITED], [BODY_EDITED])
        unchanged = github(timeline(("renamed", BODY_EDITED)), [CI_RAN], [CI_RAN])
        edit = event("edited", body={"from": "old"})
        for given, answers, said in (
            (event("synchronize"), {}, "The action is synchronize, which starts every check, so there is nothing to read"),
            (edit, unchanged, "GitHub's timeline for pull request 17 shows no change of its base branch"),
            (edit, changed, f"The base branch changed at {BASE_CHANGED}, and ci.yml and repo.yml each started after that"),
        ):
            with self.subTest(said=said):
                self.assertEqual(self.said(given, answers), said)


class TheWorkflows(unittest.TestCase):
    def _read(self, name: str) -> str:
        with open(os.path.join(WORKFLOWS, name), encoding="utf-8") as handle:
            return handle.read()

    def test_a_push_and_a_reopen_start_each_workflow_the_check_reads(self):
        for workflow in base_check.WORKFLOWS:
            with self.subTest(workflow=workflow):
                self.assertRegex(
                    self._read(workflow),
                    r"\non:\n  pull_request:\n(    types: \[opened, synchronize, reopened, labeled\]\n)?"
                    r"  merge_group:\n  push:\n    branches: \[main\]\n",
                )

    def test_the_check_runs_when_the_proof_check_before_it_fails(self):
        self.assertIn(
            "      - name: Every other check ran on the base this pull request has now\n"
            "        if: ${{ !cancelled() && github.event_name != 'merge_group' }}\n",
            self._read("proof.yml"),
        )

    def test_an_edit_starts_the_job_that_runs_the_check(self):
        proof = self._read("proof.yml")
        self.assertIn("    types: [opened, synchronize, reopened, edited]\n", proof)
        self.assertIn('run: python3 .github/scripts/base_check.py "$GITHUB_EVENT_PATH"', proof)


class Cli(unittest.TestCase):
    def test_cli_reads_github_with_the_token_and_fails(self):
        answers = github(timeline(("base_ref_changed", BASE_CHANGED)), [CI_RAN], [BODY_EDITED])
        tokens = set()

        class GitHub(BaseHTTPRequestHandler):
            def do_GET(self):
                tokens.add(self.headers["Authorization"])
                body = json.dumps(answers[self.path.removeprefix("/repos/findsyoujobs/findsyoujobs/")]).encode()
                self.send_response(200)
                self.end_headers()
                self.wfile.write(body)

            def log_message(self, *args):
                pass

        with HTTPServer(("127.0.0.1", 0), GitHub) as server, tempfile.NamedTemporaryFile("w", suffix=".json") as handle:
            threading.Thread(target=server.serve_forever, kwargs={"poll_interval": 0.01}, daemon=True).start()
            json.dump(event("edited", body={"from": "old"}), handle)
            handle.flush()
            env = {
                **os.environ,
                "GITHUB_API_URL": f"http://127.0.0.1:{server.server_port}",
                "GITHUB_REPOSITORY": "findsyoujobs/findsyoujobs",
                "GITHUB_TOKEN": "a-token",
            }
            result = subprocess.run([sys.executable, SCRIPT, handle.name], capture_output=True, text=True, env=env)
            server.shutdown()
        self.assertEqual((result.returncode, result.stdout.strip()), (1, older("ci.yml")), result.stderr)
        self.assertEqual(tokens, {"Bearer a-token"})


if __name__ == "__main__":
    unittest.main()
