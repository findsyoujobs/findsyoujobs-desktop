"""Tests for .claude/hooks/own_checkout_only.py. Run: python3 -m unittest discover .github/scripts

Each command below is a plain string that the hook reads. No test runs one. The repository around
it is a few files in a temporary folder: the agent's worktree `mine`, and 2 it does not own.
"""

import json
import os
import subprocess
import sys
import tempfile
import unittest

ROOT = os.path.join(os.path.dirname(__file__), "..", "..")
HOOK = os.path.join(ROOT, ".claude", "hooks", "own_checkout_only.py")
SESSION = "1111-2222"
SCRATCH = f"/private/tmp/claude-501/-project/{SESSION}/scratchpad"

NAME = "found by name or port"
GROUP = "process group"
OUTSIDE = "outside this agent's own places"
GIT = "git state that other worktrees share"
DOCKER = "docker"
MARK = "opens the app with T3 Code's mark"
WITHOUT_THE_MARK = 'env -u T3CODE_CLAUDE_CLI open -g "$HOME/Applications/Finds you jobs.app"'

BLOCKED = {
    NAME: [
        "pkill cargo",
        "PKILL -9 -f vite",
        "   pkill    -f   'pnpm dev'   ",
        "/usr/bin/pkill -u me node",
        "p\"ki\"ll node",
        "\\pkill node",
        "killall Electron",
        "Killall -KILL node",
        "kill $(pgrep -f cargo)",
        "kill -9 `pgrep node`",
        "KILL -TERM $(pidof vite)",
        'kill "$(lsof -t -i :1420)"',
        "lsof -ti:3000 | xargs kill -9",
        "pgrep -f 'cargo test' | xargs -r kill",
        "ps aux | grep cargo | awk '{print $2}' | xargs kill -9",
        "ps -ef | grep [v]ite | head -1 | xargs -I{} kill {}",
        "kill $(ps aux | grep tauri | cut -c10-15)",
        "pid=$(pgrep node); kill $pid",
        "for p in $(pgrep -f vite); do kill -9 $p; done",
        "ps aux | grep x | while read -r pid; do kill $pid; done",
        "while read p; do kill $p; done < <(pgrep node)",
        "pgrep node > pids.txt; kill $(cat pids.txt)",
        "sh -c 'pkill node'",
        'bash -lc "kill $(pgrep node)"',
        "echo x | xargs pkill",
        "env RUST_LOG=1 pkill node",
        "sudo -u me killall node",
        "nohup timeout 5 pkill node",
        "true && pkill node",
        "cargo build; pkill node",
        "false || (pkill node)",
        "eval 'pkill node'",
        "find . -name x -exec pkill node \\;",
        "echo 'pkill node' | sh",
        "bash <<'EOF'\npkill node\nEOF",
        "fuser -k 1420/tcp",
    ],
    GROUP: [
        "kill -1",
        "kill 0",
        "kill -9 0",
        "kill -9 -1",
        "kill -TERM -4321",
        "kill -- -1",
        "kill -s KILL 0",
    ],
    OUTSIDE: [
        "rm -rf /tmp/old",
        "RM -RF /private/tmp/x",
        "rm   -f    /tmp/x",
        'rm -rf "$TMPDIR/build"',
        "rm -rf ${TMPDIR:-/tmp}/build",
        "rm -rf ~/dev/project",
        'rm -rf "$HOME/.cache"',
        "rm ../other.txt",
        "rm -rf target/../../other",
        "rm -rf {other}/target",
        "rm -rf ../*",
        "rm -rf ../min*",
        "rm -rf .*",
        "rm -rf {target,/tmp/x}",
        'rm -rf "$unset/build"',
        'rm -rf "${d:?}/x"',
        "cd /tmp && rm -rf old",
        "cd .. && rm -rf other",
        "cd && rm notes.md",
        'cd "$SOMEWHERE"; rm x',
        "rm -rf $(cat list.txt)",
        "rmdir /tmp/x",
        "mv /tmp/theirs ./mine.txt",
        "mv notes.md /tmp/notes.md",
        "mv -t /tmp a.rs",
        "mv --target-directory=/tmp a.rs",
        "truncate -s 0 /tmp/log",
        "shred -u ~/key",
        "echo x > /tmp/log",
        "echo x >> ~/.zshrc",
        "cargo test > /private/tmp/test.log 2>&1",
        "cargo test &> /tmp/test.log",
        "cat > /tmp/x <<EOF\nhi\nEOF",
        "> {other}/notes.md",
        "{ echo a; } > /tmp/x",
        "find /tmp -name '*.log' -delete",
        "find .. -name target -exec rm -rf {} +",
        "find /tmp -name x | xargs rm -f",
        "echo /tmp/a | xargs rm",
        "ls | xargs -I{} mv {} /tmp",
        "for f in a /tmp/b; do rm $f; done",
        "d=$(mktemp -d); rm -rf $d/..",
        "d=$(mktemp -d); d=/tmp/shared; rm -rf $d",
        "sh -c 'rm -rf /tmp/x'",
        'bash -c "rm -rf /tmp/x"',
        "echo /tmp/x | xargs -n1 rm -rf",
        "env FOO=1 rm -rf /tmp/x",
        "sudo rm -rf /tmp/x",
        "ls | grep a && rm -rf /tmp/x",
        "cat a; mv /tmp/a .",
        "echo $(rm -rf /tmp/x)",
        "rm /private/tmp/claude-501/-project/9999/scratchpad/x",
    ],
    GIT: [
        "git worktree remove {other}",
        "git worktree remove --force ../other",
        "GIT WORKTREE REMOVE {other}",
        "git worktree prune",
        "git -C {main} worktree prune -v",
        "git branch -D theirs",
        "git branch -q -D main",
        "git branch --delete --force theirs",
        'git branch -D "$name"',
        "git stash drop",
        "git stash drop stash@{0}",
        "git   stash   clear",
        "git -c x=y stash clear",
        "git gc --prune=now",
        "git gc --aggressive --prune=all",
        "sh -c 'git stash clear'",
        "git status && git stash drop",
    ],
    DOCKER: [
        "docker rm -f $(docker ps -aq)",
        "docker stop $(docker ps -q)",
        "docker kill `docker ps -q`",
        "docker container rm -f $(docker container ls -aq)",
        "docker ps -aq | xargs docker rm -f",
        "for c in $(docker ps -q); do docker stop $c; done",
        "docker system prune -af",
        "DOCKER SYSTEM PRUNE",
        "docker container prune -f",
        "sudo docker volume prune -f",
        "docker --context remote system prune",
        "docker volume rm $(docker volume ls -q)",
    ],
    MARK: [
        'open "$HOME/Applications/Finds you jobs.app"',
        "open -g ~/Applications/Finds\\ you\\ jobs.app/",
        "/usr/bin/open -n '/Applications/Finds you jobs.app' --args x",
        'open -a "Finds you jobs"',
        "open -a 'finds you jobs.app'",
        "open -b com.findsyoujobs.app",
        'app="$HOME/Applications/Finds you jobs.app"; open "$app"',
        "tar -xzf app.tar.gz -C ~/Applications && open ~/Applications/'Finds you jobs.app'",
        "sh -c 'open -b com.findsyoujobs.app'",
        "nohup open -b com.findsyoujobs.app &",
        "env open -b com.findsyoujobs.app",
        "caffeinate -i open -b com.findsyoujobs.app",
        "env -u HOME open -b com.findsyoujobs.app",
        "env -u T3CODE_CLAUDE_CLI true; open -b com.findsyoujobs.app",
        'open "$HOME/Applications/Finds you jobs.app/."',
        "open -bcom.findsyoujobs.app",
        'open -a"Finds you jobs"',
        "open -gna 'Finds you jobs'",
        "open -a '/Applications/Finds you jobs.app' report.html",
        'args="-b com.findsyoujobs.app" && open $args',
        "env -u T3CODE_CLAUDE_CLI T3CODE_CLAUDE_CLI=1 open -b com.findsyoujobs.app",
        "env -i T3CODE_CLAUDE_CLI=1 open -b com.findsyoujobs.app",
        "env -uHOME open -b com.findsyoujobs.app",
        "env --unset=T3CODE_CLAUDE_CLI open -b com.findsyoujobs.app",
    ],
}

MUST_PASS = [
    "cargo test --workspace",
    "rm -rf target/debug",
    "rm scratch.txt",
    'd=$(mktemp -d) && cargo build --target-dir "$d" && rm -rf "$d"',
    "cargo run & pid=$!; kill $pid",
    "kill 12345",
    "docker rm -f fyj-my-container",
    "git clean -fd",
    "git stash",
    "git checkout -B x origin/y",
    "mv a.rs b.rs",
    "echo x > notes.md",
    "python3 -m unittest",
    "pnpm install",
    "git worktree list",
]

ALLOWED = [
    'cargo run & kill "$!"',
    "sleep 100 & kill %1",
    "kill -9 4321 4322",
    "kill -s TERM 4321",
    "kill -0 4321",
    "kill -l",
    "kill $(cat server.pid)",
    "kill $(jobs -p)",
    "pgrep -fl cargo",
    "ps aux | grep cargo",
    "docker stop fyj-my-container && docker kill fyj-other",
    'name=fyj-a; docker rm -f "$name"',
    "rm -rf ./node_modules/.cache target",
    "rm -rf {mine}/target",
    "rm -rf target/* build/{a,b}",
    "rm -f .*.swp",
    'rm -rf "target/$name"',
    "cd crates && rm -rf ../target",
    'root=$(git rev-parse --show-toplevel); rm -rf "$root/target"',
    'rm -rf "$PWD/target"',
    'd="$(mktemp -d)"; cd "$d" && echo x > a && rm a',
    'd=$(mktemp -d); trap \'rm -rf "$d"\' EXIT; mv "$d/a" "$d/b"',
    f"rm {SCRATCH}/x && echo y > {SCRATCH}/y",
    f"S={SCRATCH}; cargo test > $S/log 2>&1; rm $S/log",
    "cargo test 2>/dev/null >/dev/stderr",
    "cargo test 2>&1 | tail -5 >&2",
    "cat /tmp/x",
    "echo 'rm -rf /tmp/x && pkill node'",
    "grep -rn pkill .github",
    'git commit -m "never pkill, never rm -rf /tmp"',
    "cat > notes.md <<'EOF'\npkill node\nrm -rf /tmp/x\nEOF",
    "find . -name '*.orig' -delete",
    "find . -name '*.orig' | xargs rm -f",
    "find /tmp -name x -exec cat {} +",
    "for f in *.log; do rm \"$f\"; done",
    "git worktree remove .",
    "git worktree prune --dry-run",
    "git branch -D mine-old",
    "git branch -d theirs",
    "git stash push -u -m tag",
    "git stash list",
    "git gc",
    "git clean -ndx /tmp",
    "git clean -fdx -e node_modules target",
    "docker ps -a",
    "docker stop $(docker compose ps -q)",
    "rm --help # pkill",
    WITHOUT_THE_MARK,
    "nohup env -u T3CODE_CLAUDE_CLI -u HOME open -b com.findsyoujobs.app",
    "env -u T3CODE_CLAUDE_CLI sh -c 'open -b com.findsyoujobs.app'",
    "open .",
    "open 'Finds you jobs.app.md' target/report.html",
    "ls ~/Applications/'Finds you jobs.app'",
    "echo 'open -b com.findsyoujobs.app'",
    "env -u",
    'open ~/Documents/"Finds you jobs"',
    "open -R '/Applications/Finds you jobs.app'",
    "open -gR '/Applications/Finds you jobs.app'",
    "open --reveal '/Applications/Finds you jobs.app'",
    "open -a Safari --args 'Finds you jobs.app'",
    "open -a",
    "env -i open -b com.findsyoujobs.app",
    "env - open -b com.findsyoujobs.app",
    "env -uT3CODE_CLAUDE_CLI open -b com.findsyoujobs.app",
]


def make_repository(folder: str) -> dict[str, str]:
    places = {name: os.path.join(folder, name) for name in ("main", "mine", "other")}
    store = os.path.join(places["main"], ".git")
    heads = {store: "main", os.path.join(store, "worktrees", "mine"): "mine",
             os.path.join(store, "worktrees", "other"): "theirs"}
    for git, branch in heads.items():
        os.makedirs(git)
        with open(os.path.join(git, "HEAD"), "w", encoding="utf-8") as handle:
            handle.write(f"ref: refs/heads/{branch}\n")
    for name in ("mine", "other"):
        os.makedirs(places[name])
        with open(os.path.join(places[name], ".git"), "w", encoding="utf-8") as handle:
            handle.write(f"gitdir: {os.path.join(store, 'worktrees', name)}\n")
    return places


class Case(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        temporary = tempfile.TemporaryDirectory()
        cls.addClassCleanup(temporary.cleanup)
        cls.places = make_repository(temporary.name)

    def hook(self, payload: str) -> subprocess.CompletedProcess:
        return subprocess.run([sys.executable, HOOK], input=payload, capture_output=True, text=True)

    def fill(self, command: str) -> str:
        for name, path in self.places.items():
            command = command.replace("{" + name + "}", path)
        return command

    def judge(self, command: str, tool: str = "Bash", **event) -> subprocess.CompletedProcess:
        payload = {"tool_name": tool, "tool_input": {"command": self.fill(command)},
                   "cwd": self.places["mine"], "session_id": SESSION, **event}
        return self.hook(json.dumps(payload))

    def assert_blocked(self, command: str, reason: str, **event) -> None:
        with self.subTest(command=command):
            result = self.judge(command, **event)
            self.assertEqual(result.returncode, 2, result.stderr)
            self.assertIn(reason, result.stderr)

    def assert_allowed(self, command: str, **event) -> None:
        with self.subTest(command=command):
            result = self.judge(command, **event)
            self.assertEqual((result.returncode, result.stderr), (0, ""))


class Mistakes(Case):
    def test_2026_12_23_a_pattern_that_matches_every_agents_test_run(self):
        self.assert_blocked('pkill -f "cargo test --workspace --no-fail-fast"', NAME)

    def test_2026_12_24_a_folder_named_old_in_the_shared_temporary_folder(self):
        for command in ("rm -rf /tmp/old", "rm -rf /private/tmp/old", 'rm -rf "$TMPDIR/old"', "cd /tmp && rm -rf old"):
            self.assert_blocked(command, OUTSIDE)

    def test_2026_12_31_an_open_that_let_t3_code_kill_the_app_3_times(self):
        self.assert_blocked('open ~/Applications/"Finds you jobs.app"; date;', MARK)


class Blocks(Case):
    def test_a_kill_by_name_or_pattern(self):
        for command in BLOCKED[NAME]:
            self.assert_blocked(command, NAME)

    def test_a_kill_of_a_process_group(self):
        for command in BLOCKED[GROUP]:
            self.assert_blocked(command, GROUP)

    def test_a_delete_or_overwrite_outside_the_agents_own_places(self):
        for command in BLOCKED[OUTSIDE]:
            self.assert_blocked(command, OUTSIDE)

    def test_a_rewrite_of_shared_git_state(self):
        for command in BLOCKED[GIT]:
            self.assert_blocked(command, GIT)

    def test_a_removal_of_every_docker_container_or_volume(self):
        for command in BLOCKED[DOCKER]:
            self.assert_blocked(command, DOCKER)

    def test_an_open_of_the_app_that_keeps_the_mark(self):
        for command in BLOCKED[MARK]:
            self.assert_blocked(command, MARK)

    def test_the_message_gives_the_command_that_opens_the_app_without_the_mark(self):
        self.assertIn(f"`{WITHOUT_THE_MARK}`", self.judge("open -b com.findsyoujobs.app").stderr)

    def test_git_clean_outside_the_worktree(self):
        for command in ("git clean -fdx {other}", "git -C {other} clean -fd", "cd /tmp/x && git clean -fd",
                        "git clean -fd -- ../other"):
            self.assert_blocked(command, OUTSIDE)

    def test_without_a_session_id_no_scratch_folder_is_own(self):
        self.assert_blocked(f"rm {SCRATCH}/x", OUTSIDE, session_id="")

    def test_a_monitor_command_is_judged_like_a_bash_command(self):
        self.assert_blocked("pkill node", NAME, tool="Monitor")

    def test_the_message_names_what_it_blocked_and_the_supported_way(self):
        self.assertEqual(
            self.judge("rm -rf /tmp/old").stderr.strip(),
            "Blocked by .claude/hooks/own_checkout_only.py, because this command deletes or overwrites /tmp/old, "
            "outside this agent's own places. Other agents share this machine: stop only a process id you started, "
            "and write temporary files under your worktree or in a folder from `mktemp -d`.",
        )

    def test_input_the_hook_cannot_read_is_blocked(self):
        unreadable = [
            "not json",
            "[]",
            json.dumps({"tool_name": "Bash", "tool_input": {"command": 7}}),
            json.dumps({"tool_name": "Bash", "tool_input": {"command": "echo 'open quote"}}),
            json.dumps({"tool_name": "Bash", "tool_input": {"command": "echo " + "$(" * 3000 + ")" * 3000}}),
        ]
        for payload in unreadable:
            with self.subTest(payload=payload[:80]):
                result = self.hook(payload)
                self.assertEqual(result.returncode, 2, result.stderr[-400:])
                self.assertIn("could not read", result.stderr)


class Allows(Case):
    def test_each_command_that_must_pass(self):
        for command in MUST_PASS:
            self.assert_allowed(command)

    def test_ordinary_work(self):
        for command in ALLOWED:
            self.assert_allowed(command)

    def test_other_tools_and_empty_commands_have_nothing_to_judge(self):
        self.assert_allowed("pkill node", tool="Read")
        self.assert_allowed("")


class Wired(unittest.TestCase):
    def test_settings_run_the_hook_before_each_shell_command(self):
        with open(os.path.join(ROOT, ".claude", "settings.json"), encoding="utf-8") as handle:
            entries = json.load(handle)["hooks"]["PreToolUse"]
        wired = [e["matcher"] for e in entries for h in e["hooks"] if "own_checkout_only.py" in h["command"]]
        self.assertEqual(wired, ["Bash|Monitor"])


if __name__ == "__main__":
    unittest.main()
