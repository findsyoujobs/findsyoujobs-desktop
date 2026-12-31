"""Tests for the workflows' machines and check names. Run: python3 -m unittest discover .github/scripts

Each job runs on a machine of GitHub. The repo is public, so on a machine of
ours the code of any pull request could run there. Branch protection on
`main` requires the checks by name, so the names stay fixed.
"""

import glob
import json
import os
import re
import subprocess
import tempfile
import textwrap
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
REQUIRED = {
    "Code changes carry tests",
    "Every ban fires on its past mistake",
    "Doc lint",
    "Each assertion in a changed Rust test runs",
    "Developer Certificate of Origin",
    "No comments outside the keep list",
    "License record",
    "Proof in the pull request",
    "Rust (ubuntu-22.04)",
    "Rust (macos-15)",
    "Rust (windows-latest)",
    "UI (ubuntu-22.04)",
    "UI (macos-15)",
    "Kani",
}
GITHUBS_MACHINES = {"ubuntu-22.04", "ubuntu-latest", "macos-15", "macos-26", "windows-latest"}
PUSHES = {"ci.yml": '["*", "!main"]', "repo.yml": "[build]"}
EVENTS = ("pull_request", "merge_group", "push")
SYSTEMS = ("Linux", "macOS", "Windows")
BRANCH_PUSH = "a push to a builder's branch"
NEW_BRANCH = "the first push to a builder's branch"
NEW_BUILD = "a push that makes build again"
NO_COMMIT = "0" * 40
SIGNED_SINCE = "f063ace41e9e4714091fa88ef3fce031600af497"
SIZE_JOB = "The pull request is small enough to review"
PARTS_JOB = "Rust tests (${{ matrix.os }}, ${{ matrix.part }} of ${{ matrix.of }})"
RUST_JOB = "Rust (${{ matrix.os }})"
MATRIX_JOBS = (PARTS_JOB, "UI (${{ matrix.os }})")
IN_THE_LAST_PART = [
    "Python for the crate lints check",
    "Every crate takes the workspace lints",
    "cargo fmt",
    "cargo clippy",
    "cargo clippy on the app as it ships, so a type that forgets its cfg_attr fails",
    "The doc tests, which nextest does not run",
]
RUST_CACHE = "Swatinem/rust-cache@v2"
DEBIAN = "./.github/actions/debian-packages"
NEW_CHROME = "./.github/actions/newest-chrome"
OLDEST_CHROME = "159.0.8154.107"
REACH_JOB = "Each assertion in a changed Rust test runs"
APP_JOB = "The macOS app"
CACHE_JOB = "The dependencies that CI starts from (${{ matrix.os }})"
SCOPED_JOBS = {PARTS_JOB: "rust", REACH_JOB: "rust", MATRIX_JOBS[1]: "ui", "Kani": "kani"}
SLOW_STEPS = {
    PARTS_JOB: {"No mutant in the changed Rust survives"},
    MATRIX_JOBS[1]: {"No mutant in the changed UI code survives"},
    "Kani": {"The proofs hold", "Each seeded defect turns its proof red"},
}


def jobs() -> list[tuple[str, str]]:
    found = []
    for path in sorted(glob.glob(os.path.join(REPO, ".github", "workflows", "*.yml"))):
        with open(path, encoding="utf-8") as handle:
            body = handle.read().split("\njobs:\n", 1)[1]
        for block in re.split(r"^  (?=[\w-]+:\s*$)", body, flags=re.M):
            if block.strip():
                found.append((os.path.basename(path), block))
    return found


def field(block: str, name: str) -> str:
    return re.search(rf"^    {name}: (.+)$", block, re.M).group(1).strip()


def workflows() -> dict[str, str]:
    found = {}
    for path in glob.glob(os.path.join(REPO, ".github", "workflows", "*.yml")):
        with open(path, encoding="utf-8") as handle:
            found[os.path.basename(path)] = handle.read()
    return found


def job(name: str) -> str:
    return next(block for _, block in jobs() if field(block, "name") == name)


def steps(block: str) -> list[tuple[str, str]]:
    """Each step's name, or the action it uses, with its text."""
    found = re.split(r"^      - ", block, flags=re.M)[1:]
    return [(re.match(r"(?:name|uses): (.+)", step).group(1), step) for step in found]


def condition(text: str, indent: int) -> str:
    found = re.search(rf"^ {{{indent}}}if: (.+)$", text, re.M)
    return found.group(1) if found else "true"


def evaluate(
    expression: str, event: str, os_name: str = "Linux", labels: tuple[str, ...] = (), scope: str = "true", last_part: bool = True
):
    """The value of a GitHub expression that these workflows use, for 1 event."""
    fields = {
        "pull_request": {
            "github.event.pull_request.number": "7",
            "github.ref": "refs/pull/7/merge",
        },
        "merge_group": {"github.ref": "refs/heads/gh-readonly-queue/main/pr-7-base"},
        "push": {"github.event.before": "pushed-over", "github.ref": "refs/heads/build"},
        BRANCH_PUSH: {"github.event.before": "pushed-over", "github.ref": "refs/heads/boards-8"},
        NEW_BRANCH: {"github.event.before": NO_COMMIT, "github.event.created": True, "github.ref": "refs/heads/boards-8"},
        NEW_BUILD: {"github.event.before": NO_COMMIT, "github.event.created": True, "github.ref": "refs/heads/build"},
    }[event]
    fields |= {"github.event_name": event if event in EVENTS else "push", "github.workflow": "W", "github.sha": "head", "runner.os": os_name}
    text = re.sub(r"^\$\{\{ | \}\}$", "", expression)
    if "env.SLOW" in text:
        slow = re.search(r"^  SLOW: (.+)$", workflows()["ci.yml"], re.M).group(1)
        text = text.replace("env.SLOW", repr(str(evaluate(slow, event, os_name, labels)).lower()))
    text = re.sub(r"contains\(github\.event\.pull_request\.labels\.\*\.name, '([\w-]+)'\)", lambda m: str(m[1] in labels), text)
    text = re.sub(r"steps\.scope\.outputs\.\w+", repr(scope), text)
    text = re.sub(r"(?<!['\w])(github|runner)\.[\w.]+", lambda m: repr(fields.get(m[0], "")), text)
    text = text.replace("matrix.part == matrix.of", str(last_part))
    text = text.replace("!cancelled()", "true").replace("always()", "true").replace("&&", " and ").replace("||", " or ")
    return eval(text, {"__builtins__": {}}, {"true": True})


def running(name: str, event: str, **state) -> list[str]:
    """The steps of 1 job that run on `event`."""
    block = job(name)
    if not evaluate(condition(block, 4), event, **state):
        return []
    return [step for step, text in steps(block) if evaluate(condition(text, 8), event, **state)]


def matrix_os(block: str) -> list[str]:
    listed = re.search(r"^        os: \[(.+)\]$", block, re.M)
    return listed.group(1).split(", ") if listed else list(parts(block))


def parts(block: str) -> dict[str, list[str]]:
    """The parts of a job on each system, such as "1 of 2"."""
    found: dict[str, list[str]] = {}
    for os_name, part, of in re.findall(r"^          - \{ os: (\S+), part: (\d), of: (\d) \}$", block, re.M):
        found.setdefault(os_name, []).append(f"{part} of {of}")
    return found


def check_names(block: str) -> set[str]:
    name = field(block, "name")
    if "${{ matrix.os }}" not in name:
        return {name}
    return {name.replace("${{ matrix.os }}", os_name) for os_name in matrix_os(block)}


def triggers(workflow: str) -> str:
    return workflows()[workflow].split("\non:\n", 1)[1].split("\n\n", 1)[0]


class Workflows(unittest.TestCase):
    def test_the_jobs_are_found(self):
        self.assertGreaterEqual(len(jobs()), 10)

    def test_every_job_runs_on_a_machine_of_github_and_none_on_a_machine_of_ours(self):
        for workflow, block in jobs():
            machine = field(block, "runs-on")
            machines = matrix_os(block) if machine == "${{ matrix.os }}" else [machine]
            self.assertTrue(machines, f"{workflow}: {machine} with no list of systems")
            self.assertLessEqual(set(machines), GITHUBS_MACHINES, workflow)

    def test_the_checks_that_branch_protection_requires_keep_their_names(self):
        names = set().union(*(check_names(block) for _, block in jobs()))
        self.assertEqual(sorted(REQUIRED - names), [])

    def test_only_4_jobs_keep_a_build_output_and_no_job_keeps_a_tool(self):
        for workflow, block in jobs():
            self.assertNotIn("actions/cache", block, workflow)
            self.assertEqual(set(re.findall(r"^\s+cache: (.+)$", block, re.M)) - {"pnpm"}, set(), workflow)
        keep = [field(block, "name") for _, block in jobs() if RUST_CACHE in block]
        self.assertEqual(sorted(keep), sorted([PARTS_JOB, REACH_JOB, APP_JOB, CACHE_JOB]))
        for name in keep:
            self.assertIn("          cache-bin: false\n", dict(steps(job(name)))[RUST_CACHE], name)

    def test_a_new_build_profile_or_a_new_build_command_starts_new_kept_dependencies(self):
        for name, key in (
            (CACHE_JOB, "rust-${{ hashFiles('Cargo.toml', '.github/workflows/cache.yml') }}"),
            (PARTS_JOB, "rust-${{ hashFiles('Cargo.toml', '.github/workflows/cache.yml') }}"),
            (REACH_JOB, "rust-${{ hashFiles('Cargo.toml', '.github/workflows/cache.yml') }}"),
            (APP_JOB, "app-${{ hashFiles('Cargo.toml', '.github/workflows/app.yml') }}"),
        ):
            self.assertIn(f"          shared-key: {key}\n", dict(steps(job(name)))[RUST_CACHE], name)

    def test_only_a_push_to_main_saves_the_rust_cache_so_copies_of_pull_requests_do_not_push_it_out(self):
        self.assertEqual(triggers("cache.yml"), "  push:\n    branches: [main]")
        self.assertEqual(matrix_os(job(CACHE_JOB)), matrix_os(job(PARTS_JOB)))
        for name in (CACHE_JOB, PARTS_JOB, REACH_JOB):
            step = dict(steps(job(name)))[RUST_CACHE]
            self.assertEqual("          save-if: false\n" in step, name != CACHE_JOB, name)

    def test_a_push_to_main_builds_only_when_the_dependencies_changed_since_the_merge_group_tested_it(self):
        for name, branches in PUSHES.items():
            self.assertIn(f"  push:\n    branches: {branches}", triggers(name), name)
        build = next(text for _, text in steps(job(CACHE_JOB)) if "cargo " in text)
        self.assertRegex(build, r"(?m)^        if: steps\.rust\.outputs\.cache-hit != 'true'$")

    def test_every_linux_job_installs_the_debian_packages_that_a_push_to_main_keeps(self):
        self.assertEqual([name for name, text in workflows().items() if "apt-get" in text], [])
        users = [field(block, "name") for _, block in jobs() if DEBIAN in block]
        self.assertEqual(sorted(users), sorted([CACHE_JOB, *SCOPED_JOBS]))
        self.assertEqual(condition(dict(steps(job(CACHE_JOB)))[DEBIAN], 8), "runner.os == 'Linux'")

    def test_a_job_that_runs_the_rust_tests_installs_the_newest_chrome_first(self):
        for name, tests in ((PARTS_JOB, "run: cargo nextest run"), (REACH_JOB, "reach_check.py rust")):
            order = [step for step, text in steps(job(name)) if step == NEW_CHROME or tests in text]
            self.assertEqual(order[:1], [NEW_CHROME], name)
            self.assertEqual(len(order), 2, name)

    def test_a_chrome_that_leaves_out_a_row_of_a_form_fails_the_job(self):
        with open(os.path.join(REPO, NEW_CHROME, "action.yml"), encoding="utf-8") as handle:
            action = handle.read()
        self.assertEqual(re.findall(r"\d+(?:\.\d+){3}", action), [OLDEST_CHROME])
        check = textwrap.dedent(re.search(r"\n      run: \|\n( +version=.+)\Z", action, re.S).group(1))
        answers = {
            "159.0.8154.58": 1,
            "159.0.8154.58 (64-bit)": 1,
            "159.0.8154.106": 1,
            "99.0.9999.999": 1,
            "": 1,
            OLDEST_CHROME: 0,
            "159.0.8154.1000": 0,
            "160.0.8210.3": 0,
            "160.0.0.0 (64-bit)": 0,
            "160.0.0.0-beta.1": 0,
        }
        with tempfile.TemporaryDirectory() as folder:
            chrome = os.path.join(folder, "chrome")
            for version, code in answers.items():
                with open(chrome, "w", encoding="utf-8") as handle:
                    handle.write(f"#!/bin/sh\necho 'Google Chrome {version} '\n")
                os.chmod(chrome, 0o755)
                ran = subprocess.run(
                    ["bash", "--noprofile", "--norc", "-eo", "pipefail", "-c", check],
                    env={"PATH": os.defpath, "CHROME": chrome, "OLDEST": OLDEST_CHROME},
                    capture_output=True,
                    text=True,
                )
                self.assertEqual(ran.returncode, code, f"{version}: {ran.stdout}{ran.stderr}")
                self.assertIn(f"{chrome} is Google Chrome {version}", ran.stdout)

    def test_the_chrome_whose_version_is_checked_is_the_one_that_the_tests_start(self):
        with open(os.path.join(REPO, "crates/cdp/tests/chrome/mod.rs"), encoding="utf-8") as handle:
            paths = re.search(r'pub const CHROME: &str = if cfg!\(target_os = "macos"\) \{\s+"(.+?)"\s+\} else \{\s+"(.+?)"', handle.read())
        with open(os.path.join(REPO, NEW_CHROME, "action.yml"), encoding="utf-8") as handle:
            self.assertIn(f"        CHROME: ${{{{ runner.os == 'macOS' && '{paths[1]}' || '{paths[2]}' }}}}\n", handle.read())

    def test_the_reach_check_runs_beside_the_rust_job(self):
        self.assertNotIn("reach_check.py", job(PARTS_JOB))
        self.assertNotIn("    needs:", job(REACH_JOB))
        for event in EVENTS:
            self.assertEqual(running(REACH_JOB, event), [step for step, _ in steps(job(REACH_JOB))], event)
        self.assertIn('        run: python3 .github/scripts/reach_check.py rust "$BASE"\n', job(REACH_JOB))

    def test_the_checks_that_need_python_run_on_linux_only(self):
        steps = [
            step
            for _, block in jobs()
            if matrix_os(block)
            for step in re.split(r"^      - ", block, flags=re.M)[1:]
            if "actions/setup-python" in step or "reach_check.py" in step
        ]
        self.assertEqual(len(steps), 3)
        for step in steps:
            self.assertRegex(step, r"(?m)^        if: (matrix\.part == matrix\.of && )?runner\.os == 'Linux' && ")

    def test_the_kani_job_reinstalls_kani_checks_its_version_and_checks_every_proof_ran(self):
        kani = next(block for _, block in jobs() if field(block, "name") == "Kani")
        self.assertIn('cargo install --locked --force kani-verifier --version "$KANI_VERSION"', kani)
        self.assertIn('"Kani Rust Verifier $KANI_VERSION (cargo plugin)"', kani)
        self.assertIn("cargo kani -p findsyoujobs-verify | tee kani.log", kani)
        self.assertIn("python3 .github/scripts/kani_proofs.py kani.log", kani)

    def test_every_workflow_with_a_required_check_runs_on_a_pull_request_and_in_the_merge_queue(self):
        required = {workflow for workflow, block in jobs() if check_names(block) & REQUIRED}
        self.assertEqual(sorted(required), ["ci.yml", "proof.yml", "repo.yml"])
        for name in required:
            self.assertRegex(triggers(name), r"(?m)^  pull_request:$", name)
            self.assertRegex(triggers(name), r"(?m)^  merge_group:$", name)

    def test_a_push_to_build_runs_the_checks_and_keeps_the_app_it_builds(self):
        for name, branches in PUSHES.items():
            self.assertIn(f"  push:\n    branches: {branches}", triggers(name), name)
        self.assertEqual(triggers("app.yml"), "  push:\n    branches: [build]")
        self.assertNotIn("cancel-in-progress", workflows()["app.yml"])
        app = dict(steps(job(APP_JOB)))
        self.assertIn("        run: pnpm tauri build --debug --bundles app\n", app["The bundle"])
        self.assertRegex(job(APP_JOB), r"(?m)^      FINDSYOUJOBS_GOOGLE_CLIENT_ID: \S+$")
        self.assertIn("          if-no-files-found: error\n", app["actions/upload-artifact@v7"])

    def test_a_job_with_a_matrix_has_no_condition_since_a_skipped_matrix_reports_no_name_per_os(self):
        for name in MATRIX_JOBS:
            self.assertEqual(condition(job(name), 4), "true", name)

    def test_the_parts_of_the_rust_job_run_every_test_on_each_system_and_every_lint_once(self):
        self.assertEqual(
            parts(job(PARTS_JOB)),
            {"ubuntu-22.04": ["1 of 2", "2 of 2"], "macos-15": ["1 of 3", "2 of 3", "3 of 3"], "windows-latest": ["1 of 2", "2 of 2"]},
        )
        for event in EVENTS:
            whole = running(PARTS_JOB, event)
            self.assertEqual(running(PARTS_JOB, event, last_part=False), [step for step in whole if step not in IN_THE_LAST_PART])
            self.assertLessEqual(set(IN_THE_LAST_PART), set(whole))

    def test_the_required_rust_checks_fail_and_name_the_part_unless_every_part_passed(self):
        block = job(RUST_JOB)
        self.assertEqual((field(block, "needs"), condition(block, 4)), ("rust_parts", "always()"))
        self.assertIn("          RESULT: ${{ needs.rust_parts.result }}\n", block)
        self.assertEqual(len(steps(block)), 1)
        script = textwrap.dedent(block.split("        run: |\n", 1)[1])
        ends = {"Rust tests (macos-15, 1 of 3)": "cancelled", "Rust tests (macos-15, 2 of 3)": "success", "UI (macos-15)": "failure"}
        listed = {"jobs": [{"name": name, "conclusion": end, "html_url": f"https://job/{end}"} for name, end in ends.items()]}
        with tempfile.TemporaryDirectory() as folder:
            with open(os.path.join(folder, "gh"), "w", encoding="utf-8") as handle:
                handle.write(f"#!/bin/sh\nfor filter; do :; done\necho '{json.dumps(listed)}' | jq -r \"$filter\"\n")
            os.chmod(os.path.join(folder, "gh"), 0o755)
            for result, code in {"success": 0, "failure": 1, "cancelled": 1, "skipped": 1, "": 1}.items():
                ran = subprocess.run(
                    ["bash", "--noprofile", "--norc", "-e", "-c", script],
                    env={"PATH": f"{folder}:{os.defpath}", "RESULT": result, "GITHUB_REPOSITORY": "a/b", "GITHUB_RUN_ID": "7"},
                    capture_output=True,
                    text=True,
                )
                self.assertEqual(ran.returncode, code, f"{result}: {ran.stdout}{ran.stderr}")
                named = [line for line in ran.stdout.splitlines() if "https://job" in line]
                self.assertEqual(named, ["Rust tests (macos-15, 1 of 3): cancelled https://job/cancelled"] * code, result)

    def test_a_push_to_a_builders_branch_runs_every_step_of_the_rust_and_ui_jobs_that_a_push_to_build_runs(self):
        for name in (*MATRIX_JOBS, REACH_JOB):
            self.assertEqual(running(name, BRANCH_PUSH), running(name, "push"), name)
        self.assertEqual(running("Kani", BRANCH_PUSH), [])

    def test_the_first_push_of_a_branch_compares_with_the_branch_it_left_since_it_has_no_commit_before_it(self):
        base = re.search(r"^  BASE: (.+)$", workflows()["ci.yml"], re.M).group(1)
        self.assertEqual([evaluate(base, event) for event in (BRANCH_PUSH, NEW_BRANCH, NEW_BUILD)], ["origin/build", "origin/build", "origin/main"])
        self.assertEqual(evaluate(re.search(r"^  BASE: (.+)$", workflows()["repo.yml"], re.M).group(1), NEW_BUILD), "origin/main")

    def test_a_check_on_a_push_reads_the_diff_since_the_branch_left_its_base(self):
        for name in ("No comments outside the keep list", "Code changes carry tests"):
            self.assertRegex(job(name), r'_check\.py "\$BASE\.\.\.HEAD"\n', name)

    def test_the_commit_that_the_sign_off_check_starts_after_is_the_same_in_the_workflow_the_rules_table_and_here(self):
        self.assertEqual(re.findall(r"SIGNED_SINCE: (.+)", workflows()["repo.yml"]), [SIGNED_SINCE])
        rows = []
        for path in glob.glob(os.path.join(REPO, "coding-agent", "**", "*.md"), recursive=True):
            with open(path, encoding="utf-8") as handle:
                rows += [line for line in handle if line.startswith("| Every commit carries a DCO sign-off")]
        self.assertEqual(len(rows), 1)
        self.assertEqual(re.findall(r"[0-9a-f]{40}", rows[0]), [SIGNED_SINCE])

    def test_every_commit_needs_a_sign_off_and_a_merge_commit_is_one(self):
        text = dict(steps(job("Developer Certificate of Origin")))["Every commit is signed off"]
        script = textwrap.dedent(text.split("        run: |\n", 1)[1])
        tip = re.search(r"^          TIP: (.+)$", text, re.M).group(1)
        with tempfile.TemporaryDirectory() as repo:
            def git(*args: str) -> str:
                done = subprocess.run(["git", "-c", "user.name=A", "-c", "user.email=a@example.com", *args], cwd=repo, check=True, capture_output=True, text=True)
                return done.stdout.strip()

            def commit(message: str, *parents: str) -> str:
                given = [word for parent in parents or (git("rev-parse", "HEAD"),) for word in ("-p", parent)]
                git("reset", "-q", "--hard", git("commit-tree", "HEAD^{tree}", *given, "-m", message))
                return git("rev-parse", "HEAD")

            def checked(base: str, event: str = "push") -> tuple[int, str]:
                env = {"PATH": os.environ["PATH"], "BASE": base, "TIP": evaluate(tip, event), "SIGNED_SINCE": old, "GITHUB_EVENT_NAME": event}
                done = subprocess.run(["bash", "-e", "-c", script], cwd=repo, env=env, capture_output=True, text=True, check=False)
                return done.returncode, done.stdout + done.stderr

            sign = "\n\nSigned-off-by: A <a@example.com>"
            git("init", "-q")
            git("commit", "--allow-empty", "-m", "first")
            first = git("rev-parse", "HEAD")
            side = commit("side" + sign, first)
            old = commit("an old merge with no sign-off", first, side)
            main = commit("main" + sign)
            work = commit("work" + sign, old)
            self.assertEqual(checked(first), (0, ""))
            code, said = checked(NO_COMMIT)
            self.assertNotEqual(code, 0, said)
            self.assertIn("Invalid revision range", said)
            self.assertEqual(checked(work)[0], 0)

            commit("GitHub's own merge of the pull request", main, work)
            self.assertEqual(checked("HEAD^1", "pull_request"), (0, ""))
            commit("GitHub's own merge of a pull request with no new commit", main, old)
            code, said = checked("HEAD^1", "pull_request")
            self.assertNotEqual(code, 0, said)
            self.assertIn("no commit", said)

            commit("a merge with a sign-off" + sign, work, main)
            self.assertEqual(checked(work), (0, ""))
            merge = commit("a merge with no sign-off", work, main)
            self.assertEqual(checked(work), (1, f"Missing DCO sign-off: {merge}\n"))
            commit("GitHub's own merge of the pull request", main, merge)
            self.assertEqual(checked("HEAD^1", "pull_request"), (1, f"Missing DCO sign-off: {merge}\n"))
            unsigned = commit("a commit with no sign-off", main)
            self.assertEqual(checked(main), (1, f"Missing DCO sign-off: {unsigned}\n"))

    def test_a_check_compares_with_the_main_that_the_change_was_merged_into(self):
        for name in ("ci.yml", "repo.yml"):
            base = re.search(r"^  BASE: (.+)$", workflows()[name], re.M).group(1)
            self.assertEqual([evaluate(base, event) for event in EVENTS], ["HEAD^1", "HEAD^1", "pushed-over"], name)
        self.assertIn('proof_check.py "HEAD^1..HEAD"', workflows()["proof.yml"])
        for name, text in workflows().items():
            self.assertNotRegex(text, r"base[._]sha", f"{name}: GitHub can name a main that is older than the merge")

    def test_a_job_that_compares_with_the_base_has_the_history_to_find_it(self):
        compares = [block for _, block in jobs() if "$BASE" in block or "HEAD^1" in block]
        self.assertGreaterEqual(len(compares), 9)
        for block in compares:
            checkout = next(text for step, text in steps(block) if step.startswith("actions/checkout@"))
            self.assertIn("          fetch-depth: 0\n", checkout, field(block, "name"))
            self.assertNotIn("git fetch", block, field(block, "name"))

    def test_no_run_waits_for_or_cancels_the_run_of_another_event(self):
        for name in ("ci.yml", "repo.yml", "proof.yml"):
            group = re.search(r"^  group: (.+)$", workflows()[name], re.M).group(1)
            keys = [re.sub(r"\$\{\{ .+? \}\}", lambda m: evaluate(m[0], event), group) for event in EVENTS]
            self.assertEqual(keys, ["W-pull_request-7", "W-merge_group-head", "W-push-head"], name)

    def test_a_push_cancels_the_older_run_of_its_pull_request_or_branch_and_no_run_of_build_or_the_queue(self):
        cancels = {
            name: re.search(r"^  cancel-in-progress: (.+)$", workflows()[name], re.M).group(1) for name in ("ci.yml", "repo.yml", "proof.yml")
        }
        for name, cancel in cancels.items():
            self.assertEqual([evaluate(cancel, event) for event in EVENTS], [True, False, False], name)
        self.assertTrue(evaluate(cancels["ci.yml"], BRANCH_PUSH))
        group = re.search(r"^  group: (.+)$", workflows()["ci.yml"], re.M).group(1)
        self.assertEqual(re.sub(r"\$\{\{ .+? \}\}", lambda m: evaluate(m[0], BRANCH_PUSH), group), "W-push-refs/heads/boards-8")

    def test_the_proofs_run_in_the_queue_and_the_mutants_run_only_on_a_labelled_pull_request(self):
        self.assertIn("types: [opened, synchronize, reopened, labeled]", workflows()["ci.yml"])
        for name, slow in SLOW_STEPS.items():
            self.assertEqual(slow & set(running(name, "pull_request")), set(), name)
            self.assertEqual(slow & set(running(name, "pull_request", labels=("bug",))), set(), name)
            self.assertLessEqual(slow, set(running(name, "pull_request", labels=("slow-checks",))), name)
        for event in ("merge_group", "push"):
            self.assertLessEqual(SLOW_STEPS["Kani"], set(running("Kani", event)), event)
            for name in MATRIX_JOBS:
                self.assertEqual(SLOW_STEPS[name] & set(running(name, event)), set(), f"{name} on {event}")

    def test_the_runner_that_ends_a_test_at_its_limit_runs_every_rust_test_but_the_doc_tests(self):
        with open(os.path.join(REPO, ".config", "nextest.toml"), encoding="utf-8") as handle:
            limits = re.findall(r"^slow-timeout = (.+)$", handle.read(), re.M)
        self.assertEqual(limits, ['{ period = "1m", terminate-after = 5 }'])
        runs = re.findall(r"^        run: (cargo (?:test|nextest) .+)$", job(PARTS_JOB), re.M)
        self.assertEqual(runs, ["cargo nextest run --workspace --partition count:${{ matrix.part }}/${{ matrix.of }}", "cargo test --workspace --doc"])

    def test_the_rust_tests_write_to_the_fast_disk_of_a_windows_machine(self):
        tests = next(text for _, text in steps(job(PARTS_JOB)) if "run: cargo nextest run" in text)
        self.assertIn("          TMP: ${{ runner.temp }}\n", tests)

    def test_every_other_step_of_the_builds_runs_on_every_event_on_the_systems_it_names(self):
        for name in MATRIX_JOBS:
            for os_name in SYSTEMS:
                named = {step: re.findall(r"runner\.os == '(\w+)'", condition(text, 8)) for step, text in steps(job(name))}
                every = [step for step, systems in named.items() if step not in SLOW_STEPS[name] and os_name in (systems or SYSTEMS)]
                for event in EVENTS:
                    ran = [step for step in running(name, event, os_name=os_name) if step not in SLOW_STEPS[name]]
                    self.assertEqual(ran, every, f"{name} on {event} on {os_name}")

    def test_a_job_that_the_change_cannot_affect_runs_no_step_after_it_reads_the_scope(self):
        for name, output in SCOPED_JOBS.items():
            block = job(name)
            self.assertEqual(running(name, "merge_group", scope="false"), ["actions/checkout@v7", "The jobs this change can affect"])
            self.assertIn('python3 .github/scripts/scope.py "$BASE" >> "$GITHUB_OUTPUT"', block)
            self.assertEqual(set(re.findall(r"steps\.scope\.outputs\.(\w+)", block)), {output}, name)
        for name in ("Doc lint", "License record", "Every ban fires on its past mistake", "Code changes carry tests"):
            self.assertNotIn("steps.scope", job(name))

    def test_a_check_of_1_pull_request_passes_in_the_queue_in_1_named_step(self):
        for name in ("Proof in the pull request", "Developer Certificate of Origin", SIZE_JOB):
            passes = [step for step, _ in steps(job(name)) if step.startswith("In the merge queue this passes")]
            self.assertEqual(len(passes), 1, name)
            self.assertEqual(running(name, "merge_group"), passes)
            self.assertEqual(running(name, "pull_request"), [step for step, _ in steps(job(name)) if step not in passes])

    def test_the_size_check_reads_the_diff_and_the_branches_and_not_on_a_push_to_main(self):
        self.assertEqual(running(SIZE_JOB, "push"), [])
        self.assertEqual(re.findall(r"github\.(?!event_name\b)[\w.]+", job(SIZE_JOB)), [])
        self.assertIn('        run: python3 .github/scripts/size_check.py "$BASE..HEAD" "$GITHUB_EVENT_PATH"\n', job(SIZE_JOB))

if __name__ == "__main__":
    unittest.main()
