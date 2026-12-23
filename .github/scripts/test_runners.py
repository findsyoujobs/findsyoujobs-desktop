"""Tests for the files in .github/runners. Run: python3 -m unittest discover .github/scripts"""

import glob
import os
import re
import stat
import subprocess
import tempfile
import unittest

RUNNERS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "runners")
RESET = os.path.join(RUNNERS, "reset-mac-runner.sh")
ENTRYPOINT = os.path.join(RUNNERS, "entrypoint.sh")
LINUX_RUNNER = os.path.join(RUNNERS, "linux-runner.sh")
AGENTS = os.path.join(RUNNERS, "agents.sh")
VM = os.path.join(RUNNERS, "vm.sh")
DOCKERFILE = os.path.join(RUNNERS, "Dockerfile")

FAKE_COLIMA = """#!/bin/sh
echo "colima $*" >> "$CALLS"
vm=$(cat "$VM_STATE")
case $1 in
  list)
    echo '{"name":"default","status":"Stopped"}'
    case $vm in
      missing) ;;
      stopped) echo '{"name":"fyj-runners","status":"Stopped"}' ;;
      *) echo '{"name":"fyj-runners","status":"Running","runtime":"docker"}' ;;
    esac ;;
  start)
    case $vm in
      missing|stopped) echo running > "$VM_STATE" ;;
      *) echo 'level=warning msg="already running, ignoring"' >&2 ;;
    esac ;;
  stop) echo stopped > "$VM_STATE" ;;
esac
"""

FAKE_DOCKER = """#!/bin/sh
echo "docker $*" >> "$CALLS"
if [ "$(cat "$VM_STATE")" != running ]; then
  echo "Cannot connect to the Docker daemon at unix:///fake/docker.sock. Is the docker daemon running?" >&2
  exit 1
fi
"""

FAKE_CURL = """#!/bin/sh
echo "curl $*" >> "$CALLS"
[ "$(cat "$VM_STATE")" = running ] && exit 0
case " $* " in
  *" --max-time "*) echo "curl: (28) Operation timed out" >&2; exit 28 ;;
  *) exec /bin/sleep 600 ;;
esac
"""

FAKE_SLEEP = """#!/bin/sh
echo "sleep" >> "$CALLS"
echo hung > "$VM_STATE"
"""


def run(script, *args, env=None, stdin=""):
    return subprocess.run(["bash", script, *args], capture_output=True, text=True, env=env, input=stdin, timeout=30)


def write(path, text, mode=0o644):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as handle:
        handle.write(text)
    os.chmod(path, mode)


class ResetMacRunner(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.root = os.path.realpath(self.dir.name)
        self.home = os.path.join(self.root, "home")
        self.temp = os.path.join(self.root, "_work", "_temp")
        self.tools = os.path.join(self.root, "_work", "_tool")
        self.workspace = os.path.join(self.root, "_work", "findsyoujobs", "findsyoujobs")
        self.ran = os.path.join(self.root, "the fake rustup-init ran")
        os.makedirs(self.temp)
        write(os.path.join(self.home, ".cargo", "bin", "cargo-kani"), "#!/bin/sh\nexit 0\n", 0o755)
        write(os.path.join(self.home, ".rustup", "toolchains", "1.100.1-fake", "bin", "rustc"), "#!/bin/sh\n", 0o555)
        write(os.path.join(self.home, ".kani", "kani-0.69.0", "bin", "kani"), "#!/bin/sh\n", 0o755)
        write(os.path.join(self.tools, "node", "26.0.0", "arm64", "bin", "node"), "#!/bin/sh\n", 0o755)
        write(os.path.join(self.workspace, "target", "debug", "app"), "stale", 0o444)
        os.chmod(os.path.join(self.workspace, "target", "debug"), 0o555)
        write(os.path.join(self.root, "rustup-init"), f"#!/bin/sh\ntouch '{self.ran}'\n", 0o755)

    def env(self, **changes):
        env = {
            "PATH": os.environ["PATH"],
            "HOME": self.home,
            "RUNNER_TEMP": self.temp,
            "RUNNER_TOOL_CACHE": self.tools,
            "GITHUB_WORKSPACE": self.workspace,
        }
        env.update(changes)
        return {name: value for name, value in env.items() if value is not None}

    def test_it_deletes_every_leftover_and_refuses_a_rustup_init_that_is_not_the_pinned_one(self):
        result = run(RESET, env=self.env())
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(f"{self.root}/rustup-init is not rustup-init 1.29.4", result.stderr)
        self.assertEqual(os.listdir(self.home), [])
        self.assertEqual(os.listdir(self.tools), [])
        self.assertEqual(os.listdir(self.workspace), [])
        self.assertFalse(os.path.exists(self.ran))

    def test_it_deletes_nothing_when_home_is_not_the_runner_home(self):
        elsewhere = os.path.join(self.root, "maintainer")
        write(os.path.join(elsewhere, ".ssh", "id_ed25519"), "key")
        result = run(RESET, env=self.env(HOME=elsewhere))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(f"HOME is {elsewhere}, not the runner home {self.home}", result.stderr)
        self.assertTrue(os.path.exists(os.path.join(elsewhere, ".ssh", "id_ed25519")))
        self.assertTrue(os.path.exists(os.path.join(self.home, ".cargo", "bin", "cargo-kani")))
        self.assertFalse(os.path.exists(self.ran))

    def test_it_fails_when_the_runner_names_no_temp_folder(self):
        result = run(RESET, env=self.env(RUNNER_TEMP=None))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("RUNNER_TEMP", result.stderr)
        self.assertTrue(os.path.exists(os.path.join(self.home, ".cargo", "bin", "cargo-kani")))


class LinuxRunner(unittest.TestCase):
    def test_the_entrypoint_stops_when_no_token_comes_on_stdin(self):
        env = {"PATH": os.environ["PATH"], "RUNNER_REPO": "o/r", "RUNNER_NAME": "n", "RUNNER_LABELS": "l"}
        result = run(ENTRYPOINT, env=env, stdin="")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("no registration token on stdin", result.stderr)

    def test_the_slot_needs_a_version_and_a_slot_number_before_it_starts(self):
        for args in ((), ("22.04",)):
            result = run(LINUX_RUNNER, *args)
            self.assertNotEqual(result.returncode, 0, args)
            self.assertIn("usage: linux-runner.sh <Ubuntu version: 22.04 or 24.04> <slot number>", result.stderr)
            self.assertEqual(result.stdout, "")

    def test_the_agents_script_takes_only_start_or_stop(self):
        for args in ((), ("restart",)):
            result = run(AGENTS, *args, env={"PATH": os.environ["PATH"], "HOME": tempfile.gettempdir()})
            self.assertNotEqual(result.returncode, 0, args)
            self.assertIn("usage: agents.sh <start or stop>", result.stderr)
            self.assertEqual(result.stdout, "")


class RunnerVm(unittest.TestCase):
    def run_vm_until_it_hangs(self, vm):
        root = tempfile.TemporaryDirectory()
        self.addCleanup(root.cleanup)
        bin_dir = os.path.join(root.name, "bin")
        for name, text in (("colima", FAKE_COLIMA), ("docker", FAKE_DOCKER), ("curl", FAKE_CURL), ("sleep", FAKE_SLEEP)):
            write(os.path.join(bin_dir, name), text, 0o755)
        state = os.path.join(root.name, "vm")
        calls = os.path.join(root.name, "calls")
        write(state, vm)
        write(calls, "")
        env = {"PATH": f"{bin_dir}:{os.environ['PATH']}", "HOME": root.name, "VM_STATE": state, "CALLS": calls}
        result = run(VM, env=env)
        with open(calls, encoding="utf-8") as handle:
            sent = handle.read().splitlines()
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("vm.sh: Docker in fyj-runners stopped answering", result.stderr)
        self.assertIn("sleep", sent, "vm.sh never waited on a Docker that answered")
        return sent[: sent.index("sleep")]

    def commands(self, calls):
        return [" ".join(call.split()[:2]) for call in calls if call.startswith(("colima start", "colima stop"))]

    def test_a_hung_vm_is_force_stopped_before_it_is_started(self):
        calls = self.run_vm_until_it_hangs("hung")
        self.assertEqual(self.commands(calls), ["colima stop", "colima start"])
        self.assertIn("colima stop --force fyj-runners", calls)
        self.assertEqual(len([call for call in calls if " build " in call]), 2)

    def test_a_vm_that_is_healthy_stopped_or_never_created_is_not_stopped(self):
        for before in ("running", "stopped", "missing"):
            with self.subTest(before=before):
                calls = self.run_vm_until_it_hangs(before)
                self.assertEqual(self.commands(calls), ["colima start"])


class Downloads(unittest.TestCase):
    def sources(self):
        return [DOCKERFILE, *sorted(glob.glob(os.path.join(RUNNERS, "*.sh")))]

    def test_every_download_is_a_pinned_version_checked_by_its_sha256_before_use(self):
        downloads = 0
        for path in self.sources():
            with open(path, encoding="utf-8") as handle:
                text = handle.read()
            self.assertNotRegex(text, r"curl[^\n]*\|\s*(sh|bash)\b", path)
            for target, url in re.findall(r"curl [^\n]*-\w*o (\S+) \"(https://[^\"]+)\"", text):
                downloads += 1
                self.assertRegex(url, r"\$\{\w+_VERSION\}", f"{path}: {url} names no pinned version")
                self.assertRegex(text, r'echo "\$\{\w+_SHA256\}  ' + re.escape(target) + r'" \| sha256sum -c -', path)
        self.assertEqual(downloads, 3)

    def test_every_base_image_is_pinned_by_digest(self):
        with open(DOCKERFILE, encoding="utf-8") as handle:
            froms = re.findall(r"^FROM (\S+)(?: AS (\S+))?$", handle.read(), re.M)
        stages = {stage for _, stage in froms if stage}
        self.assertTrue(froms)
        for image, _ in froms:
            stage_pattern = re.sub(r"\\\$\\\{\w+\\\}", ".+", re.escape(image))
            if any(re.fullmatch(stage_pattern, stage) for stage in stages):
                continue
            self.assertRegex(image, r"^[\w./-]+:[\w.-]+@sha256:[0-9a-f]{64}$")

    def test_no_script_reads_a_registration_token_from_its_environment(self):
        for path in self.sources():
            with open(path, encoding="utf-8") as handle:
                self.assertNotIn("RUNNER_TOKEN", handle.read(), path)


class Scripts(unittest.TestCase):
    def test_every_script_is_executable(self):
        for path in glob.glob(os.path.join(RUNNERS, "*.sh")):
            self.assertTrue(os.stat(path).st_mode & stat.S_IXUSR, path)


if __name__ == "__main__":
    unittest.main()
