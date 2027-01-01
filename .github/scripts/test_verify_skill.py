"""Tests for .claude/skills/verify-findsyoujobs/qa.py. Run: python3 -m unittest discover .github/scripts

Each test runs qa.py against a stand-in for the QA launcher: a script that opens the same door and answers
the driver's verbs from a table. crates/app/tests/qa.rs tests the real launcher and the real driver.
"""

from __future__ import annotations

import contextlib
import io
import json
import os
import stat
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

SKILL = Path(__file__).resolve().parents[2] / ".claude" / "skills" / "verify-findsyoujobs"
sys.path.insert(0, str(SKILL))
qa = __import__("qa")

STAND_IN = r'''
import json, os, re, socket, sys, time

mode = os.environ["STAND_IN"]
screen = "Settings"
stops = False
folder = os.environ["FINDSYOUJOBS_QA_FOLDER"]
with open(os.path.join(os.path.dirname(folder), "stand-in.pid"), "w") as told:
    told.write(str(os.getpid()))
if mode == "dies at once":
    sys.exit(4)
os.makedirs(folder, exist_ok=True)
open(os.path.join(folder, "findsyoujobs.sqlite"), "w").close()
print("the store opened", flush=True)
print(f"home {os.path.expanduser('~')}", flush=True)
if mode == "dies":
    print("the store did not open", file=sys.stderr)
    sys.exit(3)
if mode == "no door":
    time.sleep(600)
door = socket.socket()
door.bind(("127.0.0.1", 0))
door.listen()
print(f"door {door.getsockname()[1]}", flush=True)
while True:
    visitor, _ = door.accept()
    script = b""
    while True:
        part = visitor.recv(65536)
        if not part:
            break
        script += part
    verb, args = re.search(r'run\("(\w+)", (.*)\)\);\n\}\)\(\)$', script.decode()).groups()
    if mode == "no answer":
        time.sleep(600)
    answer = {"ok": True, "snapshot": f'- button "{screen}" [current=page]\n'}
    if verb == "state":
        answer["state"] = {
            "visibility": "hidden" if mode == "hidden" else "visible",
            "mounted": mode != "never mounts",
            "busy": mode == "stays busy",
            "alert": "The app could not start" if mode == "alert" else None,
            "moving": 1 if mode == "never settles" else 0,
            "title": "Finds you jobs",
        }
    if verb == "core":
        name, sent = json.loads(args)["name"], json.loads(args)["input"]
        where = "/another/instance" if mode == "stranger" else folder
        stops = sent.get("stops_before_submit", stops)
        answer["core"] = {"value": {"data_dir": where, "version": "0.1.0", "build": "debug", "stops_before_submit": stops and mode != "lost the setting"}}
        if name != "app.info":
            with open(os.path.join(os.path.dirname(folder), "core.log"), "a") as told:
                told.write(json.dumps([name, sent]) + "\n")
            if mode == "no setting" and name == "settings.update":
                answer["core"] = {"error": '{"code":"invalid_input","detail":"unknown field `stops_before_submit`"}'}
            if mode == "never answers":
                answer["core"] = {"pending": True}
    if verb == "upload":
        screen = f"{json.loads(args)['filename']} {json.loads(args)['bytes']}"
    if verb == "click" and json.loads(args)["name"] == "Missing":
        answer = {"ok": False, "error": 'no element is a button named "Missing"'}
    if verb == "click" and json.loads(args)["name"] == "Break":
        mode = "alert"
    if verb == "click" and json.loads(args)["name"] == "About":
        screen = "About"
    if verb == "click" and json.loads(args).get("first"):
        screen = "The first of them"
    visitor.sendall(json.dumps(json.dumps(answer)).encode())
    visitor.close()
'''


def alive(pid: int) -> bool:
    with contextlib.suppress(ChildProcessError):
        os.waitpid(pid, os.WNOHANG)
    return subprocess.run(["ps", "-p", str(pid)], capture_output=True, check=False).returncode == 0


def limit(name: str, seconds: float):
    return mock.patch.object(qa, name, seconds)


class QaTest(unittest.TestCase):
    def setUp(self) -> None:
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.home = Path(folder.name).resolve()
        stand_in = self.home / "stand-in"
        stand_in.write_text(f"#!{sys.executable}\n{STAND_IN}", encoding="utf-8")
        stand_in.chmod(stand_in.stat().st_mode | stat.S_IXUSR)
        self.addCleanup(self.stop_what_started)
        for patch in (
            mock.patch.dict(os.environ, {"FINDSYOUJOBS_QA_HOME": str(self.home)}),
            mock.patch.object(qa, "build", lambda: str(stand_in)),
            mock.patch.object(qa, "_own_keychain", lambda home: home.mkdir()),
            mock.patch.object(qa, "DOOR_WAIT", 300.0),
        ):
            patch.start()
            self.addCleanup(patch.stop)

    @property
    def started(self) -> list[int]:
        told = sorted((self.home / "runs").glob("*/stand-in.pid"), key=lambda path: path.stat().st_mtime)
        return [int(path.read_text(encoding="utf-8")) for path in told]

    def stop_what_started(self) -> None:
        for pid in self.started:
            if alive(pid):
                os.kill(pid, 9)

    def qa(self, *words: str, mode: str = "ready") -> tuple[int, str]:
        said = io.StringIO()
        with mock.patch.dict(os.environ, {"STAND_IN": mode}), contextlib.redirect_stdout(said), contextlib.redirect_stderr(said):
            code = qa.main(list(words))
        return code, said.getvalue()

    def launched(self, *flags: str, mode: str = "ready") -> str:
        code, said = self.qa("launch", *flags, mode=mode)
        self.assertEqual(code, 0, said)
        return next(line for line in said.splitlines() if line.startswith(str(self.home / "runs")))

    def test_a_launch_ends_with_the_run_folder_of_a_ready_app(self) -> None:
        run = Path(self.launched())
        self.assertEqual(run.parent, self.home / "runs")
        state = json.loads((run / "state.json").read_text(encoding="utf-8"))
        self.assertEqual(state["pid"], self.started[0])
        self.assertTrue(alive(state["pid"]))
        self.assertTrue((run / "data" / "findsyoujobs.sqlite").exists())

    def test_a_launch_fails_and_stops_an_app_that_opens_no_door(self) -> None:
        def past_the_wait_once_the_app_runs() -> float:
            logs = (self.home / "runs").glob("*/app.log")
            return qa.DOOR_WAIT if any("the store opened" in log.read_text(encoding="utf-8") for log in logs) else 0.0

        with mock.patch.object(qa, "time", mock.Mock(monotonic=past_the_wait_once_the_app_runs, sleep=time.sleep)):
            code, said = self.qa("launch", mode="no door")
        self.assertEqual(code, 1)
        self.assertIn("opened no door in 300.0 s", said)
        self.assertEqual(said.count("the store opened"), 1, said)
        self.assertFalse(alive(self.started[0]))

    @limit("READY_WAIT", 1.0)
    def test_a_launch_fails_and_stops_an_app_whose_first_screen_never_mounts(self) -> None:
        code, said = self.qa("launch", mode="never mounts")
        self.assertEqual(code, 1)
        self.assertIn("mounted no first screen in 1.0 s", said)
        self.assertFalse(alive(self.started[0]))

    @limit("READY_WAIT", 1.0)
    def test_a_launch_fails_and_stops_an_app_that_stays_busy(self) -> None:
        code, said = self.qa("launch", mode="stays busy")
        self.assertEqual(code, 1)
        self.assertIn("mounted no first screen in 1.0 s", said)
        self.assertFalse(alive(self.started[0]))

    def test_a_launch_fails_with_the_log_of_an_app_that_dies(self) -> None:
        code, said = self.qa("launch", mode="dies")
        self.assertEqual(code, 1)
        self.assertIn("ended with code 3", said)
        self.assertIn("the store did not open", said)

    @limit("ANSWER_WAIT", 1.0)
    def test_a_launch_fails_and_stops_an_app_whose_door_never_answers(self) -> None:
        code, said = self.qa("launch", mode="no answer")
        self.assertEqual(code, 1)
        self.assertIn("gave no answer in 1.0 s", said)
        self.assertEqual(said.count("the store opened"), 1, said)
        self.assertFalse(alive(self.started[0]))

    def test_a_launch_fails_and_stops_an_app_whose_first_screen_is_an_alert(self) -> None:
        code, said = self.qa("launch", mode="alert")
        self.assertEqual(code, 1)
        self.assertIn("the first screen shows an alert: The app could not start", said)
        self.assertFalse(alive(self.started[0]))

    def test_a_launch_that_expects_an_alert_leaves_that_screen_to_drive(self) -> None:
        run = self.launched("--expect-alert", mode="alert")
        code, said = self.qa("doctor", "--run", run)
        self.assertEqual(code, 0, said)
        self.assertIn("ok    the page shows an alert: The app could not start", said)

    @limit("READY_WAIT", 1.0)
    def test_a_launch_that_expects_an_alert_fails_when_none_shows(self) -> None:
        code, said = self.qa("launch", "--expect-alert")
        self.assertEqual(code, 1)
        self.assertIn("mounted no first screen with an alert in 1.0 s", said)
        self.assertFalse(alive(self.started[0]))

    def test_the_doctor_passes_a_ready_app_on_its_own_data_folder(self) -> None:
        run = self.launched()
        code, said = self.qa("doctor", "--run", run)
        self.assertEqual(code, 0, said)
        self.assertNotIn("FAIL", said)
        self.assertIn("ok    the page is visible\n", said)
        self.assertIn(f"ok    the app works on {run}/data", said)

    def test_the_doctor_fails_an_app_on_another_data_folder(self) -> None:
        run = self.launched(mode="stranger")
        code, said = self.qa("doctor", "--run", run)
        self.assertEqual(code, 1)
        self.assertIn("FAIL  the app works on /another/instance", said)

    def test_the_doctor_fails_a_hidden_page(self) -> None:
        run = self.launched(mode="hidden")
        code, said = self.qa("doctor", "--run", run)
        self.assertEqual(code, 1)
        self.assertIn("FAIL  the page is hidden, so its animations stand still", said)

    def test_the_doctor_fails_an_app_that_shows_an_alert(self) -> None:
        run = self.launched()
        self.qa("click", "--run", run, "--role", "button", "--name", "Break")
        code, said = self.qa("doctor", "--run", run)
        self.assertEqual(code, 1)
        self.assertIn("FAIL  the page shows an alert: The app could not start", said)

    def test_the_doctor_fails_an_app_whose_source_changed_since_its_launch(self) -> None:
        repo = self.home / "repo"
        repo.mkdir()
        for name in ("tracked.rs", "notes.md"):
            (repo / name).write_text("before\n", encoding="utf-8")
        for words in (["init", "-q"], ["add", "."], ["-c", "user.name=QA", "-c", "user.email=qa@example.com", "commit", "-qm", "first"]):
            subprocess.run(["git", "-C", str(repo), *words], check=True)
        with mock.patch.object(qa, "REPO", repo):
            run = self.launched()
            self.assertEqual(self.qa("doctor", "--run", run)[0], 0)
            for name in ("tracked.rs", "new.rs"):
                with self.subTest(name):
                    (repo / name).write_text("after\n", encoding="utf-8")
                    code, said = self.qa("doctor", "--run", run)
                    self.assertEqual(code, 1, said)
                    self.assertRegex(said, r"FAIL  the app is built from [0-9a-f]{8}, and this checkout is at [0-9a-f]{8}-edited-[0-9a-f]{8}\n")
                    subprocess.run(["git", "-C", str(repo), "checkout", "-q", "."], check=True)
            edited = self.launched()
            self.assertEqual(self.qa("doctor", "--run", edited)[0], 0)
            (repo / "new.rs").write_text("again\n", encoding="utf-8")
            self.assertEqual(self.qa("doctor", "--run", edited)[0], 1)

    def test_each_run_has_a_home_folder_of_its_own_that_a_restart_keeps(self) -> None:
        first, second = self.launched(), self.launched()
        self.qa("quit", "--run", first)
        self.launched("--run", first)
        for run, starts in ((first, 2), (second, 1)):
            log = (Path(run) / "app.log").read_text(encoding="utf-8")
            self.assertEqual([line for line in log.splitlines() if line.startswith("home ")], [f"home {run}/home"] * starts)

    def test_a_restart_builds_only_when_the_source_changed(self) -> None:
        repo = self.home / "repo"
        repo.mkdir()
        (repo / "tracked.rs").write_text("before\n", encoding="utf-8")
        for words in (["init", "-q"], ["add", "."], ["-c", "user.name=QA", "-c", "user.email=qa@example.com", "commit", "-qm", "first"]):
            subprocess.run(["git", "-C", str(repo), *words], check=True)
        with mock.patch.object(qa, "REPO", repo), mock.patch.object(qa, "build", side_effect=qa.build) as build:
            run = self.launched()
            for text, builds in (("before\n", 1), ("after\n", 2)):
                with self.subTest(text):
                    self.assertEqual(self.qa("quit", "--run", run)[0], 0)
                    (repo / "tracked.rs").write_text(text, encoding="utf-8")
                    self.launched("--run", run)
                    self.assertEqual(build.call_count, builds)

    def test_the_doctor_fails_an_app_that_ended(self) -> None:
        run = self.launched()
        os.kill(self.started[0], 9)
        os.waitpid(self.started[0], 0)
        code, said = self.qa("doctor", "--run", run)
        self.assertEqual(code, 1)
        self.assertIn(f"FAIL  process {self.started[0]} runs", said)

    def test_a_drive_step_prints_the_page_and_logs_the_step(self) -> None:
        run = self.launched()
        code, said = self.qa("click", "--run", run, "--role", "button", "--name", "Settings")
        self.assertEqual(code, 0, said)
        self.assertIn('- button "Settings" [current=page]', said)
        steps = (Path(run) / "evidence" / "steps.log").read_text(encoding="utf-8")
        self.assertRegex(steps, r'click \{"role": "button", "name": "Settings"\} ok\n$')

    def test_a_step_prints_the_page_as_it_is_once_the_step_has_run(self) -> None:
        run = self.launched()
        code, said = self.qa("click", "--run", run, "--role", "button", "--name", "About")
        self.assertEqual((code, said), (0, '- button "About" [current=page]\n'))

    def test_a_click_on_the_first_of_several_tells_the_driver_and_the_log(self) -> None:
        run = self.launched()
        code, said = self.qa("click", "--run", run, "--role", "button", "--name", "Try again", "--first")
        self.assertEqual((code, said), (0, '- button "The first of them" [current=page]\n'))
        steps = (Path(run) / "evidence" / "steps.log").read_text(encoding="utf-8")
        self.assertRegex(steps, r'click \{"role": "button", "name": "Try again", "first": true\} ok\n$')

    def test_a_refused_step_fails_and_logs_why(self) -> None:
        run = self.launched()
        code, said = self.qa("click", "--run", run, "--role", "button", "--name", "Missing")
        self.assertEqual(code, 1)
        self.assertIn('no element is a button named "Missing"', said)
        steps = (Path(run) / "evidence" / "steps.log").read_text(encoding="utf-8")
        self.assertIn('FAILED: no element is a button named "Missing"', steps)

    def asked_the_core(self, run: str) -> list[list[object]]:
        return [json.loads(line) for line in (Path(run) / "core.log").read_text(encoding="utf-8").splitlines()]

    def test_a_launch_ends_once_the_running_app_said_that_it_stops_before_submit(self) -> None:
        run = self.launched()
        asked = [["settings.update", {"stops_before_submit": True}], ["settings.get", {}]]
        self.assertEqual(self.asked_the_core(run), asked)

    def test_a_launch_fails_and_stops_an_app_that_does_not_stop_before_submit(self) -> None:
        for nth, (mode, why) in enumerate((("no setting", "unknown field"), ("lost the setting", "stops_before_submit is off"), ("never answers", "did not answer"))):
            with self.subTest(mode):
                code, said = self.qa("launch", mode=mode)
                self.assertEqual(code, 1, said)
                self.assertIn(why, said)
                self.assertFalse(alive(self.started[nth]))

    def test_a_form_starts_once_the_running_app_said_again_that_it_stops(self) -> None:
        run = self.launched()
        code, said = self.qa("apply", "--run", run, "--application", "an-application")
        self.assertEqual(code, 0, said)
        self.assertEqual(self.asked_the_core(run)[2:], [["settings.get", {}], ["apply.start", {"id": "an-application"}]])

    def test_a_launch_that_may_submit_turns_the_stop_off_and_starts_no_form(self) -> None:
        run = self.launched()
        self.assertEqual(self.qa("quit", "--run", run)[0], 0)
        self.launched("--run", run, "--submits")
        self.assertEqual(self.asked_the_core(run)[2:], [["settings.update", {"stops_before_submit": False}], ["settings.get", {}]])
        code, said = self.qa("apply", "--run", run, "--application", "an-application")
        self.assertEqual(code, 1, said)
        self.assertIn("stops_before_submit is off", said)
        self.assertNotIn("apply.start", [name for name, _ in self.asked_the_core(run)])

    def test_an_upload_sends_the_files_name_and_bytes_and_logs_only_its_path(self) -> None:
        run = self.launched()
        file = self.home / "asha.pdf"
        file.write_bytes(b"\x00\xff")
        code, said = self.qa("upload", "--run", run, "--role", "button", "--name", "Choose a file", "--file", str(file))
        self.assertEqual(code, 0, said)
        self.assertIn('button "asha.pdf AP8="', said)
        steps = (Path(run) / "evidence" / "steps.log").read_text(encoding="utf-8")
        self.assertIn(str(file), steps)
        self.assertNotIn("AP8=", steps)

    def test_an_upload_of_a_file_that_is_not_there_fails(self) -> None:
        run = self.launched()
        code, said = self.qa("upload", "--run", run, "--role", "button", "--name", "Choose a file", "--file", str(self.home / "gone.pdf"))
        self.assertEqual(code, 1)
        self.assertIn("the file did not open", said)

    def test_a_wait_ends_when_the_page_has_the_line(self) -> None:
        run = self.launched()
        code, said = self.qa("wait", "--run", run, "--line", 'button "Settings"')
        self.assertEqual(code, 0, said)

    def test_a_wait_fails_at_its_deadline_and_shows_the_page(self) -> None:
        run = self.launched()
        code, said = self.qa("wait", "--run", run, "--line", 'heading "General"', "--seconds", "0.3")
        self.assertEqual(code, 1)
        self.assertIn('no line starts with heading "General" after 0.3 s', said)
        self.assertIn('- button "Settings" [current=page]', said)

    def test_a_wait_for_a_line_to_go_fails_while_it_stays(self) -> None:
        run = self.launched()
        code, said = self.qa("wait", "--run", run, "--line", 'button "Settings"', "--gone", "--seconds", "0.3")
        self.assertEqual(code, 1)
        self.assertIn('a line still starts with button "Settings" after 0.3 s', said)

    def test_a_shot_of_an_app_with_no_window_fails_and_writes_no_picture(self) -> None:
        run = Path(self.launched())
        code, said = self.qa("shot", "--run", str(run), "first-screen")
        self.assertEqual(code, 1)
        why = f"process {self.started[0]} has no window on screen" if sys.platform == "darwin" else "a shot needs macOS"
        self.assertIn(f"FAILED: {why}", said)
        self.assertEqual(list((run / "evidence").glob("first-screen.*")), [])

    @limit("SETTLE_WAIT", 0.3)
    def test_a_shot_of_a_page_that_never_stops_moving_fails(self) -> None:
        run = Path(self.launched(mode="never settles"))
        code, said = self.qa("shot", "--run", str(run), "mid-slide")
        self.assertEqual(code, 1)
        self.assertIn("the page still moves after 0.3 s, running animations: 1", said)
        self.assertEqual(list((run / "evidence").glob("mid-slide.*")), [])

    def test_quit_stops_the_app_and_lists_what_it_left(self) -> None:
        run = self.launched()
        code, said = self.qa("quit", "--run", run)
        self.assertEqual(code, 0, said)
        self.assertFalse(alive(self.started[0]))
        self.assertIn("the data folder holds: findsyoujobs.sqlite", said)

    def test_quit_fails_with_the_log_of_an_app_that_ended_before_it(self) -> None:
        run = self.launched()
        os.kill(self.started[0], 9)
        os.waitid(os.P_PID, self.started[0], os.WEXITED | os.WNOWAIT)
        code, said = self.qa("quit", "--run", run)
        self.assertEqual(code, 1)
        self.assertIn("the app had already ended before this quit", said)
        self.assertIn("the store opened", said)

    def test_quit_fails_with_the_log_of_an_app_that_ends_while_quit_looks_at_it(self) -> None:
        run = self.launched()
        look = qa._command_of

        def last_look(pid: int) -> str | None:
            command = look(pid)
            if command is not None:
                os.kill(pid, 9)
                os.waitpid(pid, 0)
            return command

        with mock.patch.object(qa, "_command_of", last_look):
            code, said = self.qa("quit", "--run", run)
        self.assertEqual(code, 1)
        self.assertIn("the app had already ended before this quit", said)
        self.assertIn("the store opened", said)

    def test_quit_refuses_a_process_that_is_not_its_app(self) -> None:
        run = Path(self.launched())
        other = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(600)"])
        self.addCleanup(other.kill)
        state = json.loads((run / "state.json").read_text(encoding="utf-8"))
        (run / "state.json").write_text(json.dumps({**state, "pid": other.pid}), encoding="utf-8")
        code, said = self.qa("quit", "--run", str(run))
        self.assertEqual(code, 1)
        self.assertIn(f"process {other.pid} is not this run's app", said)
        self.assertTrue(alive(other.pid))

    def test_a_launch_on_an_ended_run_starts_the_app_again_on_the_same_data_folder(self) -> None:
        run = Path(self.launched())
        self.qa("quit", "--run", str(run))
        (run / "data" / "kept").write_text("a setting", encoding="utf-8")
        code, said = self.qa("launch", "--run", str(run))
        self.assertEqual(code, 0, said)
        self.assertEqual(len(self.started), 1)
        state = json.loads((run / "state.json").read_text(encoding="utf-8"))
        self.assertTrue(alive(state["pid"]))
        self.assertEqual((run / "data" / "kept").read_text(encoding="utf-8"), "a setting")
        self.assertEqual((run / "app.log").read_text(encoding="utf-8").count("door "), 2)

    def test_a_launch_on_a_run_whose_app_still_runs_fails(self) -> None:
        run = self.launched()
        code, said = self.qa("launch", "--run", run)
        self.assertEqual(code, 1)
        self.assertIn("still runs", said)

    def test_cleanup_stops_the_app_removes_its_data_and_keeps_the_evidence(self) -> None:
        run = Path(self.launched())
        self.qa("click", "--run", str(run), "--role", "button", "--name", "Settings")
        code, said = self.qa("cleanup", "--run", str(run))
        self.assertEqual(code, 0, said)
        self.assertFalse(alive(self.started[0]))
        self.assertFalse((run / "data").exists())
        self.assertFalse((run / "home").exists())
        self.assertFalse((run / "state.json").exists())
        self.assertTrue((run / "evidence" / "steps.log").exists())
        self.assertTrue((run / "app.log").exists())

    @limit("READY_WAIT", 1.0)
    def test_cleanup_clears_a_run_whose_launch_failed(self) -> None:
        code, said = self.qa("launch", mode="never mounts")
        self.assertEqual(code, 1)
        (run,) = (self.home / "runs").iterdir()
        self.assertIn(f"cleanup --run {run}", said)
        code, said = self.qa("cleanup", "--run", str(run))
        self.assertEqual(code, 0, said)
        self.assertFalse((run / "data").exists())
        self.assertTrue((run / "app.log").exists())

    def test_cleanup_clears_a_run_whose_app_died_before_it_made_its_data_folder(self) -> None:
        code, said = self.qa("launch", mode="dies at once")
        self.assertEqual(code, 1)
        self.assertIn("ended with code 4", said)
        (run,) = (self.home / "runs").iterdir()
        code, said = self.qa("cleanup", "--run", str(run))
        self.assertEqual(code, 0, said)
        self.assertFalse((run / "state.json").exists())

    def test_a_relative_run_path_names_the_same_run(self) -> None:
        run = self.launched()
        code, said = self.qa("doctor", "--run", os.path.relpath(run))
        self.assertEqual(code, 0, said)
        self.assertIn(f"ok    the app works on {run}/data", said)

    def test_cleanup_refuses_a_folder_that_is_no_run(self) -> None:
        stray = self.home / "runs" / "stray"
        (stray / "data").mkdir(parents=True)
        code, said = self.qa("cleanup", "--run", str(stray))
        self.assertEqual(code, 1)
        self.assertIn("is not a run this skill launched", said)
        self.assertTrue((stray / "data").exists())

    def test_2_launches_get_2_data_folders(self) -> None:
        first, second = self.launched(), self.launched()
        self.assertNotEqual(first, second)
        self.assertTrue((Path(first) / "data").is_dir())
        self.assertTrue((Path(second) / "data").is_dir())


if __name__ == "__main__":
    unittest.main()
