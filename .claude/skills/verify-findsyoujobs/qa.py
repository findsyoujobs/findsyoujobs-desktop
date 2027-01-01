#!/usr/bin/env python3
"""The helper of the skill verify-findsyoujobs: it launches the app for a QA run, drives its window and keeps the proof.

A run is 1 app on 1 data folder. `launch` makes the run's folder under the QA home, which is
FINDSYOUJOBS_QA_HOME or ~/.findsyoujobs-qa, and prints its path. Every other command takes that path as --run.
The run's folder holds `data` (the app's data folder), `home` (its home folder, with a keychain of its own),
`app.log`, `state.json` and `evidence`.

The app runs through the QA launcher, crates/app/tests/qa.rs. Each drive command sends driver.js through the
launcher's door, which runs it in the window's page. A wait here polls the page 10 times a second up to a
deadline, because the door answers 1 script at a time and has no way to call back.

Run: python3 .claude/skills/verify-findsyoujobs/qa.py <command> --help
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time
import uuid
from datetime import datetime, timezone
from pathlib import Path

SKILL = Path(__file__).resolve().parent
REPO = SKILL.parents[2]
FOLDER_VARIABLE = "FINDSYOUJOBS_QA_FOLDER"
DOOR = "door "
DOOR_WAIT = 60.0
READY_WAIT = 30.0
ANSWER_WAIT = 15.0
QUIT_WAIT = 10.0
SETTLE_WAIT = 5.0
POLL = 0.1
LOG_TAIL = 2000
HIDDEN = "the page is hidden, so its animations stand still. Something covers its strip at the right edge of the screen, or the screen is off"


class Failed(Exception):
    """A step that did not do what the run needs. Its text is the whole report."""


def _home() -> Path:
    return Path(os.environ.get("FINDSYOUJOBS_QA_HOME") or Path.home() / ".findsyoujobs-qa")


def _until(seconds: float, check, late):
    end = time.monotonic() + seconds
    while True:
        found = check()
        if found:
            return found
        if time.monotonic() >= end:
            raise Failed(late())
        time.sleep(POLL)


def _ran(command: list[str]) -> str:
    try:
        done = subprocess.run(command, cwd=REPO, stdout=subprocess.PIPE, text=True, check=False)
    except FileNotFoundError:
        raise Failed(f"`{command[0]}` is not installed") from None
    if done.returncode != 0:
        raise Failed(f"`{' '.join(command)}` ended with code {done.returncode}")
    return done.stdout


def build() -> str:
    """Builds the UI and the QA launcher from this checkout, and returns the launcher's path."""
    _ran(["pnpm", "install", "--frozen-lockfile"])
    _ran(["pnpm", "exec", "vite", "build", "ui"])
    built = _ran(
        ["cargo", "build", "-p", "findsyoujobs", "--test", "qa", "--features", "tauri/custom-protocol", "--message-format=json"]
    )
    for line in built.splitlines():
        message = json.loads(line)
        if message.get("reason") == "compiler-artifact" and message["target"]["name"] == "qa" and message.get("executable"):
            return message["executable"]
    raise Failed("cargo built no executable for the test target qa")


def _source() -> str:
    """Names the code the app is built from: the commit, and a mark of the edits on top of it."""
    head = _ran(["git", "rev-parse", "--short=8", "HEAD"]).strip()
    built = ["--", ".", ":!.claude", ":!.github", ":!coding-agent"]
    edits = _ran(["git", "diff", "HEAD", *built]).encode("utf-8")
    for name in _ran(["git", "ls-files", "-z", "--others", "--exclude-standard", *built]).split("\0")[:-1]:
        edits += name.encode("utf-8") + (REPO / name).read_bytes()
    return f"{head}-edited-{hashlib.sha256(edits).hexdigest()[:8]}" if edits else head


def _ask(port: int, script: str) -> str:
    try:
        with socket.create_connection(("127.0.0.1", port), timeout=ANSWER_WAIT) as door:
            door.sendall(script.encode("utf-8"))
            door.shutdown(socket.SHUT_WR)
            parts = []
            while True:
                part = door.recv(65536)
                if not part:
                    return b"".join(parts).decode("utf-8")
                parts.append(part)
    except socket.timeout:
        raise Failed(f"the door on port {port} gave no answer in {ANSWER_WAIT} s") from None
    except OSError as error:
        raise Failed(f"the door on port {port} is shut: {error}") from None


def _drive(port: int, verb: str, args: dict) -> dict:
    driver = (SKILL / "driver.js").read_text(encoding="utf-8")
    answer = _ask(port, f"(() => {{\n{driver}\nreturn JSON.stringify(run({json.dumps(verb)}, {json.dumps(args)}));\n}})()")
    if answer == "":
        raise Failed("the page threw before the driver could answer")
    said = json.loads(json.loads(answer))
    if not said["ok"]:
        raise Failed(said["error"])
    return said


def _answer(port: int, name: str, sent: dict) -> dict:
    """What the core of the running app answers to 1 action: its `value` or its `error`."""
    call = {"id": uuid.uuid4().hex, "name": name, "input": sent}

    def told() -> dict | None:
        answer = _drive(port, "core", call)["core"]
        return None if answer.get("pending") else answer

    return _until(ANSWER_WAIT, told, lambda: f"the core did not answer {name} in {ANSWER_WAIT} s")


def _core(port: int, name: str, sent: dict) -> dict:
    answer = _answer(port, name, sent)
    if "error" in answer:
        raise Failed(f"the core refused {name}: {answer['error']}")
    return answer["value"]


def _stop_is(port: int, stops: bool) -> None:
    """Fails unless the running app itself says that its setting is so."""
    if (_core(port, "settings.get", {}).get("stops_before_submit") is True) != stops:
        raise Failed(f"stops_before_submit is {'off, so a form could go out' if stops else 'on'}")


def _command_of(pid: int) -> str | None:
    """The command line of a process, or None once it ends. `ps` still lists one that its parent has not read the end of, with state Z."""
    found = subprocess.run(["ps", "-p", str(pid), "-o", "stat=,command="], stdout=subprocess.PIPE, text=True, check=False)
    if found.returncode != 0:
        return None
    state, _, command = found.stdout.strip().partition(" ")
    return None if state.startswith("Z") else command.strip()


def _is_the_app(state: dict) -> bool:
    command = _command_of(state["pid"])
    return command is not None and state["binary"] in command


def _gone(pid: int) -> bool:
    return _command_of(pid) is None


def _stop(state: dict) -> bool:
    """Ends the run's app with the signal a quit sends, and tells if it still ran. Kills it only past the deadline."""
    pid = state["pid"]
    command = _command_of(pid)
    if command is None:
        return False
    if state["binary"] not in command:
        raise Failed(f"process {pid} is not this run's app, so nothing was stopped: {command}")
    try:
        os.kill(pid, signal.SIGTERM)
    except ProcessLookupError:
        return False
    try:
        _until(QUIT_WAIT, lambda: _gone(pid), lambda: "")
    except Failed:
        os.kill(pid, signal.SIGKILL)
        raise Failed(f"the app still ran {QUIT_WAIT} s after SIGTERM, so it was killed") from None
    return True


def _tail(log: Path) -> str:
    return f"Its log, {log}, ends:\n{log.read_text(encoding='utf-8')[-LOG_TAIL:]}"


def _door_of(app: subprocess.Popen, log: Path, logged: int) -> int | None:
    lines = log.read_text(encoding="utf-8")[logged:].splitlines(keepends=True)
    doors = [line for line in lines if line.startswith(DOOR) and line.endswith("\n")]
    if doors:
        return int(doors[0][len(DOOR) :])
    if app.poll() is not None:
        raise Failed(f"the app ended with code {app.returncode} before it opened a door")
    return None


def _ready(state: dict) -> bool:
    page = _drive(state["port"], "state", {})["state"]
    if not page["mounted"] or page["busy"]:
        return False
    if page["alert"] and not state["expects_alert"]:
        raise Failed(f"the first screen shows an alert: {page['alert']}")
    return bool(page["alert"]) == state["expects_alert"]


def _own_keychain(home: Path) -> None:
    """Makes `home` a home folder with its own keychain, so no run opens the keychain of the person at this computer."""
    keychain = home / "Library" / "Keychains" / "qa.keychain-db"
    keychain.parent.mkdir(parents=True)
    (home / "Library" / "Preferences").mkdir()
    security = ["env", f"HOME={home}", "security"]
    for words in (
        ["create-keychain", "-p", "qa"],
        ["default-keychain", "-s"],
        ["list-keychains", "-s"],
        ["set-keychain-settings"],
        ["unlock-keychain", "-p", "qa"],
    ):
        _ran([*security, *words, str(keychain)])
    default = _ran([*security, "default-keychain"]).strip().strip('"')
    if Path(default).resolve() != keychain.resolve():
        raise Failed(f"the run's keychain is {default}, not {keychain}")


def launch(args: argparse.Namespace) -> None:
    source = _source()
    if args.run:
        run, ended = _state(args)
        if not _gone(ended["pid"]):
            raise Failed(f"the app of {run} still runs as process {ended['pid']}. Quit it first")
        binary = ended["binary"] if ended["source"] == source else build()
    else:
        binary = build()
        stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
        (_home() / "runs").mkdir(parents=True, exist_ok=True)
        run = Path(tempfile.mkdtemp(prefix=f"{stamp}-{source}-", dir=_home() / "runs"))
        (run / "evidence").mkdir()
        _own_keychain(run / "home")
    log = run / "app.log"
    logged = len(log.read_text(encoding="utf-8")) if log.exists() else 0
    with log.open("a", encoding="utf-8") as out:
        app = subprocess.Popen(
            [binary],
            env={**os.environ, "HOME": str(run / "home"), FOLDER_VARIABLE: str(run / "data")},
            stdin=subprocess.DEVNULL,
            stdout=out,
            stderr=subprocess.STDOUT,
            start_new_session=True,
        )
    state = {"pid": app.pid, "binary": binary, "source": source, "expects_alert": args.expect_alert, "port": None}
    (run / "state.json").write_text(json.dumps(state), encoding="utf-8")
    screen = f"first screen{' with an alert' if args.expect_alert else ''}"
    try:
        state["port"] = _until(DOOR_WAIT, lambda: _door_of(app, log, logged), lambda: f"the app opened no door in {DOOR_WAIT} s")
        _until(READY_WAIT, lambda: _ready(state), lambda: f"the app mounted no {screen} in {READY_WAIT} s")
        if not args.expect_alert:
            _core(state["port"], "settings.update", {"stops_before_submit": not args.submits})
            _stop_is(state["port"], not args.submits)
    except Failed as failure:
        _stop(state)
        raise Failed(f"{failure}\n{_tail(log)}\nThe app is stopped. Its data stays until: qa.py cleanup --run {run}") from None
    (run / "state.json").write_text(json.dumps(state), encoding="utf-8")
    print(run)


def _state(args: argparse.Namespace) -> tuple[Path, dict]:
    run = Path(args.run).resolve()
    if not (run / "state.json").is_file():
        raise Failed(f"{run} is not a run this skill launched, or cleanup already ran on it")
    return run, json.loads((run / "state.json").read_text(encoding="utf-8"))


def doctor(args: argparse.Namespace) -> None:
    run, state = _state(args)
    checks = [(_is_the_app(state), f"process {state['pid']} runs {state['binary']}")]
    if checks[0][0]:
        page = _drive(state["port"], "state", {})["state"]
        told = _answer(state["port"], "app.info", {})
        info = told.get("value") or {}
        checks += [
            (page["visibility"] == "visible", "the page is visible" if page["visibility"] == "visible" else HIDDEN),
            (page["mounted"] and not page["busy"], f"the first screen is mounted: {page['mounted']}, busy: {page['busy']}"),
            (bool(page["alert"]) == state["expects_alert"], f"the page shows {'an alert: ' + page['alert'] if page['alert'] else 'no alert'}"),
            ("value" in told, f"the core answers app.info: {told.get('error', 'yes')}"),
            (info.get("data_dir") == str(run / "data"), f"the app works on {info.get('data_dir')}"),
            (info.get("build") == "debug", f"the build is {info.get('build')}, version {info.get('version')}"),
        ]
    now = _source()
    checks.append((now == state["source"], f"the app is built from {state['source']}, and this checkout is at {now}"))
    for passed, what in checks:
        print(f"{'ok  ' if passed else 'FAIL'}  {what}")
    if not all(passed for passed, _ in checks):
        raise Failed("the doctor failed this run. Do not drive it")


def _log_step(run: Path, verb: str, args: dict, outcome: str) -> None:
    now = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    with (run / "evidence" / "steps.log").open("a", encoding="utf-8") as steps:
        steps.write(f"{now} {verb} {json.dumps(args, ensure_ascii=False)} {outcome}\n")


def _picked(args: argparse.Namespace) -> dict:
    if args.verb != "upload":
        return {}
    try:
        return {"filename": args.file.name, "bytes": base64.b64encode(args.file.read_bytes()).decode("ascii")}
    except OSError as error:
        raise Failed(f"the file did not open: {error}") from None


def step(args: argparse.Namespace) -> None:
    run, state = _state(args)
    sent = {name: str(getattr(args, name)) for name in ("role", "name", "value", "option", "key", "file") if hasattr(args, name)}
    if getattr(args, "first", False):
        sent["first"] = True
    try:
        _drive(state["port"], args.verb, {**sent, **_picked(args)})
        page = _drive(state["port"], "snapshot", {})["snapshot"]
    except Failed as failure:
        _log_step(run, args.verb, sent, f"FAILED: {failure}")
        raise
    _log_step(run, args.verb, sent, "ok")
    print(page, end="")


def apply(args: argparse.Namespace) -> None:
    run, state = _state(args)
    sent = {"application": args.application}
    try:
        _stop_is(state["port"], True)
        _core(state["port"], "apply.start", {"id": args.application})
    except Failed as failure:
        _log_step(run, "apply", sent, f"FAILED: {failure}")
        raise
    _log_step(run, "apply", sent, "ok, and the app said that it stops before Submit")
    print("the form starts, and the app stops before Submit")


def _has(snapshot: str, start: str) -> bool:
    return any(line.strip().startswith(f"- {start}") for line in snapshot.splitlines())


def wait(args: argparse.Namespace) -> None:
    run, state = _state(args)
    sent = {"line": args.line, "gone": args.gone, "seconds": args.seconds}
    last = [""]

    def settled() -> bool:
        last[0] = _drive(state["port"], "snapshot", {})["snapshot"]
        return _has(last[0], args.line) != args.gone

    late = "a line still starts with" if args.gone else "no line starts with"
    try:
        _until(args.seconds, settled, lambda: f"{late} {args.line} after {args.seconds} s. The page has:\n{last[0]}")
    except Failed as failure:
        _log_step(run, "wait", sent, f"FAILED: {str(failure).splitlines()[0]}")
        raise
    _log_step(run, "wait", sent, "ok")
    print(last[0], end="")


def _window_of(pid: int) -> str:
    try:
        found = subprocess.run(["swift", str(SKILL / "window_id.swift"), str(pid)], capture_output=True, text=True, check=False)
    except FileNotFoundError:
        raise Failed("`swift` is not installed") from None
    if found.returncode != 0:
        raise Failed(found.stderr.strip())
    return found.stdout.strip()


def _settled(port: int) -> dict:
    """The page once each animation that has an end has ended, so no picture shows a half-finished slide."""
    last = [{}]

    def still() -> bool:
        last[0] = _drive(port, "state", {})
        return last[0]["state"]["moving"] == 0

    _until(SETTLE_WAIT, still, lambda: f"the page still moves after {SETTLE_WAIT} s, running animations: {last[0]['state']['moving']}")
    return last[0]


def shot(args: argparse.Namespace) -> None:
    run, state = _state(args)
    said = _settled(state["port"])
    if sys.platform != "darwin":
        raise Failed("a shot needs macOS")
    picture = run / "evidence" / f"{args.name}.png"
    window = _window_of(state["pid"])
    _ran(["screencapture", "-x", "-o", "-l", window, str(picture)])
    if not picture.is_file() or picture.stat().st_size == 0:
        raise Failed(f"screencapture wrote no picture of window {window}")
    page = run / "evidence" / f"{args.name}.txt"
    page.write_text(f"{json.dumps(said['state'], indent=2)}\n{said['snapshot']}", encoding="utf-8")
    _log_step(run, "shot", {"name": args.name}, "ok")
    print(f"{picture}\n{page}")


def _left(run: Path) -> str:
    return ", ".join(sorted(entry.name for entry in (run / "data").glob("*"))) or "nothing"


def quit_app(args: argparse.Namespace) -> None:
    run, state = _state(args)
    if not _stop(state):
        _log_step(run, "quit", {}, "FAILED: the app had already ended")
        raise Failed(f"the app had already ended before this quit. {_tail(run / 'app.log')}")
    _log_step(run, "quit", {}, f"ok, the data folder holds: {_left(run)}")
    print(f"the app ended. the data folder holds: {_left(run)}")


def cleanup(args: argparse.Namespace) -> None:
    run, state = _state(args)
    _stop(state)
    for folder in ("data", "home"):
        if (run / folder).exists():
            shutil.rmtree(run / folder)
    (run / "state.json").unlink()
    print(f"the app ended, and its data folder and its keychain are gone. The proof stays in {run / 'evidence'} and {run / 'app.log'}")


def _parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    launches = commands.add_parser("launch", help="build the app, start it on a new data folder, wait for its first screen")
    launches.add_argument("--run", help="start the app again on the data folder of this run, after a quit")
    launches.add_argument("--expect-alert", action="store_true", help="the first screen must show an alert. Without it an alert fails the launch")
    launches.add_argument("--submits", action="store_true", help="let the app press Submit on every form it fills. Without it no form goes out")
    launches.set_defaults(run_it=launch)

    def on_a_run(name: str, action, text: str) -> argparse.ArgumentParser:
        command = commands.add_parser(name, help=text)
        command.add_argument("--run", required=True, help="the folder that launch printed")
        command.set_defaults(run_it=action, verb=name)
        return command

    on_a_run("doctor", doctor, "check that the run's app is worth driving. It changes nothing")
    on_a_run("snapshot", step, "print the page as roles and names")
    for name, text in (("click", "click a control"), ("fill", "type text into a field"), ("select", "pick an option of a select element"), ("upload", "hand a file to a file picker")):
        command = on_a_run(name, step, text)
        command.add_argument("--role", required=True)
        command.add_argument("--name", required=True)
        if name == "click":
            command.add_argument("--first", action="store_true", help="take the first of several controls that share the role and the name")
        if name == "fill":
            command.add_argument("--value", required=True)
        if name == "select":
            command.add_argument("--option", required=True)
        if name == "upload":
            command.add_argument("--file", required=True, type=Path)
    on_a_run("press", step, "send a key to the focused control").add_argument("--key", required=True)
    waits = on_a_run("wait", wait, "wait until a line of the snapshot starts with some text")
    waits.add_argument("--line", required=True, help='the start of a snapshot line, such as: heading "General"')
    waits.add_argument("--gone", action="store_true", help="wait until no line starts with it")
    waits.add_argument("--seconds", type=float, default=10.0)
    applies = on_a_run("apply", apply, "fill the form of an application, once the running app says that it stops before Submit")
    applies.add_argument("--application", required=True, help="the application's id")
    on_a_run("shot", shot, "save a picture of the window and the page's snapshot").add_argument("name")
    on_a_run("quit", quit_app, "end the app the way a quit does, and list what it left in its data folder")
    on_a_run("cleanup", cleanup, "end the app and delete its data folder. The proof stays")
    return parser


def main(argv: list[str]) -> int:
    args = _parser().parse_args(argv)
    try:
        args.run_it(args)
    except Failed as failure:
        print(f"FAILED: {failure}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
