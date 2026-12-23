"""Tests for .claude/hooks/no_paid_calls.py. Run: python3 -m unittest discover .github/scripts

Each command below is a plain string that the hook reads. No test runs one.
"""

import json
import os
import subprocess
import sys
import unittest

ROOT = os.path.join(os.path.dirname(__file__), "..", "..")
HOOK = os.path.join(ROOT, ".claude", "hooks", "no_paid_calls.py")
WORD = "maintainer's word"

KEY_READS = [
    "security find-generic-password -s openrouter -w",
    "security find-internet-password -s example.com -w",
    "security dump-keychain login.keychain-db",
    "secret-tool lookup service openrouter",
    "op read op://vault/openrouter/key",
    "op item get openrouter --fields credential",
    "/usr/bin/security find-generic-password -s x -w",
    "SECURITY Find-Generic-Password -s x -w",
    "security    find-generic-password   -w",
    "security -q find-generic-password -w -s x",
    "op --account me read op://v/i/f",
    'sec"urity" find-generic-"password" -w',
    "sec\\urity find-generic-password -w",
    "security \\\n  find-generic-password -w",
]

WRAPPED_KEY_READS = [
    "KEY=$(security find-generic-password -s x -w)",
    'echo "key: $(security find-generic-password -s x -w)"',
    "KEY=`security find-generic-password -s x -w`",
    "echo `op read op://v/i/f`",
    "sh -c 'security find-generic-password -s x -w'",
    'bash -c "secret-tool lookup service x"',
    "bash -lc 'op read op://v/i/f'",
    'zsh -c "sh -c \'security dump-keychain\'"',
    'eval "security find-generic-password -w"',
    "env security find-generic-password -w",
    "env -i HOME=/tmp security find-generic-password -w",
    "echo openrouter | xargs security find-generic-password -w -s",
    "echo x | xargs -I{} security find-generic-password -s {} -w",
    "echo x | xargs -n 1 -I {} op item get {}",
    "security find-generic-password -s x -w | pbcopy",
    "true && security find-generic-password -w",
    "cd /tmp; security find-generic-password -w",
    "if true; then security find-generic-password -w; fi",
    "(security find-generic-password -w)",
    "nohup timeout 60 security find-generic-password -w",
    "diff <(security find-generic-password -w) key.txt",
    'echo "security find-generic-password -w" | sh',
    "bash <<'EOF'\nsecurity find-generic-password -w\nEOF",
    "cat <<EOF > notes.md\n$(security find-generic-password -w)\nEOF",
    'git commit -m "$(security find-generic-password -w)"',
    "find . -name x -exec security find-generic-password -w \\;",
    'python3 -c \'import subprocess; subprocess.run(["security", "find-generic-password", "-w"])\'',
    "ssh mini 'security find-generic-password -w'",
]

PAID_HOSTS = [
    "openrouter.ai",
    "api.anthropic.com",
    "api.openai.com",
    "generativelanguage.googleapis.com",
    "api.x.ai",
    "api.z.ai",
    "api.mistral.ai",
    "api.groq.com",
    "api.together.xyz",
    "api.deepseek.com",
]

PAID_CALLS = [
    "curl https://openrouter.ai/api/v1/chat/completions",
    "CURL HTTPS://OpenRouter.AI/api/v1/models",
    "curl    -s     https://api.openai.com/v1/chat/completions",
    "curl https://user@eu.api.x.ai:443/v1/chat/completions?x=1",
    'curl "https://openrouter"".ai/api/v1"',
    "curl https://open'router'.ai/api/v1",
    "URL=https://openrouter.ai/api/v1; curl \"$URL\"",
    "URL='https://api.anthropic.com' && curl -s ${URL}/v1/messages",
    "H=openrouter; curl https://$H.ai/api/v1",
    "export BASE=https://api.groq.com/openai/v1; curl $BASE/models",
    "for u in https://api.deepseek.com/v1; do curl $u; done",
    "curl $(echo https://api.mistral.ai/v1/models)",
    "OPENAI_BASE_URL=https://api.openai.com/v1 ./agent",
    "export LLM_URL=https://api.together.xyz/v1 && cargo run",
    'python3 -c \'import urllib.request as u; u.urlopen("https://api.z.ai/api/paas/v4")\'',
    'node -e "fetch(\'https://generativelanguage.googleapis.com/v1beta/models\')"',
    "python3 - <<'EOF'\nimport requests\nrequests.post('https://openrouter.ai/api/v1/chat/completions')\nEOF",
    "node <<EOF\nfetch('https://api.openai.com/v1/responses')\nEOF",
    "bash <<EOF\ncurl https://openrouter.ai/api/v1\nEOF",
    "bash -c 'curl https://api.anthropic.com/v1/messages'",
    "echo https://openrouter.ai/api/v1 | xargs curl",
    "echo 'curl https://openrouter.ai' | bash",
    "cat <<EOF | sh\ncurl https://openrouter.ai/api/v1\nEOF",
    "wget https://openrouter.ai/api/v1/models",
    "http POST api.openai.com/v1/chat/completions",
    "curl -K - <<EOF\nurl = https://openrouter.ai/api/v1\nEOF",
    "curl -d @- <<< '{}' https://api.x.ai/v1/chat/completions",
    "git status && curl https://openrouter.ai/api/v1",
    "git log -1 | cat; time curl https://openrouter.ai",
    "find . -exec curl https://openrouter.ai/api/v1 \\;",
    "ALLOW_PAID_CALLS=1 curl https://openrouter.ai/api/v1",
    "curl ${BASE:-https://openrouter.ai/api/v1}",
    "echo $((1<<2))\ncurl https://openrouter.ai/api/v1",
    "function f { curl https://openrouter.ai; }; f",
    "case x in x) curl https://openrouter.ai;; esac",
    "2>/dev/null curl https://openrouter.ai 2>&1 >out",
]

KEY_USES = [
    "OPENROUTER_API_KEY=abc cargo run",
    "ANTHROPIC_API_KEY=$KEY cargo test -p core -- --ignored",
    "env OPENAI_API_KEY=abc ./target/debug/findsyoujobs",
    "export GEMINI_API_KEY=abc && cargo run",
    "XAI_API_KEY=abc; cargo run",
    "openrouter_api_key=abc cargo run",
    "FYJ_OPENROUTER_API_KEY=abc cargo run",
    "ZAI_API_KEY='abc'   MISTRAL_API_KEY=def   pnpm tauri dev",
    "GROQ_API_KEY=abc timeout 30 cargo run",
    'cargo run -- --key "$TOGETHER_API_KEY"',
    'curl -H "Authorization: Bearer ${DEEPSEEK_API_KEY}" http://localhost:4000/v1',
    "echo $OPENROUTER_API_KEY",
    "printenv OPENROUTER_API_KEY",
    'python3 -c \'import os; print(os.environ["OPENAI_API_KEY"])\'',
    'node -e "run(process.env.ANTHROPIC_API_KEY)"',
    "bash -c 'echo $OPENROUTER_API_KEY'",
    'git commit -m "key $OPENROUTER_API_KEY"',
    "read -r OPENROUTER_API_KEY < key.txt",
]

HOST_KEPT_FOR_LATER = [
    "printf '%s\\n' https://openrouter.ai/api/v1 > /tmp/paid-url && curl \"$(cat /tmp/paid-url)\"",
    "printf 'url = https://openrouter.ai/api/v1\\n' > /tmp/curl.cfg && curl --config /tmp/curl.cfg",
    "printf 'https://openrouter.ai/api/v1\\n' > /tmp/urls.txt && wget -i /tmp/urls.txt",
    "printf 'https://openrouter.ai/api/v1\\n' > urls.txt && xargs -a urls.txt curl",
    "printf -v u https://openrouter.ai; curl $u",
    "printf 'https://openrouter.ai' > /tmp/urls.txt",
    "echo https://openrouter.ai > run.sh",
    "echo https://openrouter.ai > ../outside.txt",
    "cd /tmp && echo https://openrouter.ai > urls.txt",
    "cd && echo https://openrouter.ai > urls.txt",
    'cd "$TMPDIR" && echo https://openrouter.ai > urls.txt',
    "echo https://openrouter.ai | tee /tmp/urls.txt",
    "{ echo https://openrouter.ai; } > /tmp/urls",
    "cat > urls.txt <<'EOF'\nhttps://openrouter.ai\nEOF\nwget -i urls.txt",
    "echo https://openrouter.ai > urls.txt; python3 fetch.py",
    "git -c alias.x='!curl https://openrouter.ai' x",
    "gh api https://openrouter.ai/api/v1",
    "HOST=openrouter.ai; cargo test",
]

JOINED_LITERALS = [
    'python3 -c \'import urllib.request as u; u.urlopen("https://openrouter" ".ai")\'',
    "python3 -c \"u.urlopen('https://api.openai' '.com/v1')\"",
    'python3 - <<\'EOF\'\nurl = ("https://api.anthropic"\n       \'.com/v1\')\nEOF',
]

ENVIRONMENT_DUMPS = [
    "env",
    "env | grep KEY",
    "env | grep -i api_key",
    "env | grep PATH",
    "env | grep OPENAI_API_KEY",
    "env > env.txt",
    "env -0",
    "env FOO=1",
    "printenv",
    "printenv | grep OPENROUTER",
    "printenv | grep -i anthropic_api_key",
    "set",
    "set | grep KEY",
    "export",
    "export -p",
    "declare -x",
    "typeset -px",
    "bash -c 'env | sort'",
    "python3 -c 'import os; print(os.environ)'",
    "python3 -c 'import os; [print(k) for k in os.environ]'",
    "python3 -c 'import os; print(dict(os.environ.items()))'",
    "python3 - <<'EOF'\nimport os, json\nprint(json.dumps(dict(os.environ)))\nEOF",
    "node -e 'console.log(process.env)'",
    "node -p 'JSON.stringify(process.env)'",
    "node -e 'Object.keys(process.env).forEach(k => console.log(k))'",
]

SECRET_FILE_READS = [
    "cat .env",
    "cat ./crates/core/.env",
    "cat .env.local",
    "cat .env*",
    "less .env",
    "head -5 .env.production",
    "tail .env",
    "source .env",
    ". .env && cargo run",
    "grep KEY .env",
    "while read -r line; do echo $line; done < .env",
    'echo "$(< .env)"',
    "cat ~/.config/*/key",
    "cat ~/.config/openrouter/key",
    "cat $HOME/.config/openrouter/key.txt",
    "cd ~/.config/openrouter && cat key",
    "cat ~/.netrc",
    "cat ~/.aws/credentials",
    "cat ~/Library/Keychains/login.keychain-db",
]

MUST_PASS = [
    "cargo test --workspace",
    "curl http://127.0.0.1:8080",
    "curl https://boards-api.greenhouse.io/v1/boards/x/jobs",
    'git commit -m "names openrouter.ai"',
    'gh pr comment 1 --body "api.openai.com"',
    "rg OPENROUTER_API_KEY crates",
    "git diff",
    "pnpm install",
    "python3 -m unittest",
    "cargo kani",
    "env RUST_BACKTRACE=1 cargo test",
    "printenv PATH",
    "echo $HOME",
    "cat coding-agent/AGENTS.md",
    "cat .env.example",
    "cat > file.md <<'EOF'\nThe host is api.anthropic.com.\nEOF",
    "python3 .github/scripts/test_no_paid_calls.py",
    "set -euo pipefail && cargo test",
    "export RUST_LOG=debug && cargo test",
    "declare -p PATH",
    "grep -n .env .gitignore",
    "ls -la .env",
    "python3 -c 'import os; print(os.environ.get(\"HOME\"), os.environ[\"PATH\"])'",
    "python3 -c 'import os, subprocess; subprocess.run([\"ls\"], env=os.environ)'",
    "node -e 'console.log(process.env.HOME, process.env[\"PATH\"])'",
    'git add -A && git commit -s -m "feat: openrouter.ai" && git push origin HEAD',
    'cd crates && git commit -m "names openrouter.ai"',
    "echo https://openrouter.ai > docs/hosts.md && cat docs/hosts.md",
    "echo https://openrouter.ai > /private/tmp/claude-501/p/s/scratchpad/body.md",
    "grep -rn openrouter.ai crates 2>/dev/null | head -5",
    "git log --grep openrouter.ai 2>&1 | wc -l",
]

ALLOWED = [
    "cargo test",
    "cargo test -p findsyoujobs-core openrouter -- --nocapture",
    "python3 -m unittest discover .github/scripts",
    "curl http://localhost:1234/v1/chat/completions",
    "curl -s http://127.0.0.1:8080/health",
    "curl https://boards-api.greenhouse.io/v1/boards/stripe/jobs",
    "curl -s https://api.github.com/repos/findsyoujobs/findsyoujobs/pulls",
    "curl https://docs.anthropic.com/en/api/messages",
    "curl https://notopenrouter.ai.example.com/",
    "URL=https://openrouter.ai/api/v1; echo $URL",
    "grep -rn openrouter.ai crates/",
    "rg 'api\\.openai\\.com|OPENROUTER_API_KEY' src",
    "grep -rn OPENROUTER_API_KEY . | head -20",
    "rg -n ANTHROPIC_API_KEY --type rust | wc -l",
    "find . -name '*.rs' -exec grep -l OPENAI_API_KEY {} +",
    "git ls-files | xargs grep -n api.x.ai",
    "cat coding-agent/docs/design/README.md | grep openrouter.ai",
    "sed -n 1,40p docs/openrouter.ai.md",
    "git grep -n 'security find-generic-password'",
    'grep -n "op read" notes.md',
    'echo "security find-generic-password"',
    "printf '%s\\n' openrouter.ai api.openai.com > hosts.txt",
    "git commit -s -m 'feat: call openrouter.ai and read OPENROUTER_API_KEY'",
    'git commit -m "docs: never run security find-generic-password"',
    "git commit -m \"$(cat <<'EOF'\nfix: the `openrouter.ai` client (don't call $OPENAI_API_KEY\n\nEOF\n)\"",
    "git commit -F - <<EOF\nfeat: api.openai.com support\nEOF",
    "git log -S OPENROUTER_API_KEY --oneline",
    "git diff origin/main -- api.anthropic.com.md",
    'gh pr comment 12 --body "this calls https://openrouter.ai/api/v1"',
    "gh pr create --title t --body \"$(cat <<'EOF'\nThe host is api.openai.com. Run `op read` never.\nEOF\n)\"",
    "cat <<EOF | gh pr comment 12 --body-file -\nopenrouter.ai\nEOF",
    "cat > docs/llm.md <<'EOF'\ncurl https://openrouter.ai/api/v1\nOPENAI_API_KEY=abc cargo run\nsecurity find-generic-password\nEOF",
    "cat <<EOF >> notes.md\nsee api.mistral.ai\nEOF",
    "tee body.txt <<'EOF'\n$(op read op://v/i/f) openrouter.ai\nEOF",
    "bash <<'EOF'\ngit commit -m openrouter.ai\nEOF",
    "bash -c 'grep openrouter.ai README.md'",
    "ls # curl https://openrouter.ai",
    "env -u OPENROUTER_API_KEY cargo test",
    "unset OPENAI_API_KEY ANTHROPIC_API_KEY && cargo test",
    "OPENAI_API_KEY= cargo test",
    "security list-keychains",
    "op item list",
    "command -v security",
    "for f in *.md; do wc -l \"$f\"; done",
    "codegraph explore 'the openrouter.ai client and OPENROUTER_API_KEY'",
    "echo $'it\\'s' && cargo test",
    "y=$(case $x in a) echo 1;; esac); echo $y",
    "[[ -f x && $(wc -l < x) -gt 1 ]] && echo ok",
    "echo $((1 + 2)) ${HOME} $? $$ 'a|b$'",
]


def hook(payload: str) -> subprocess.CompletedProcess:
    return subprocess.run([sys.executable, HOOK], input=payload, capture_output=True, text=True)


def bash(command: str, tool: str = "Bash") -> subprocess.CompletedProcess:
    return hook(json.dumps({"tool_name": tool, "tool_input": {"command": command}}))


class Blocks(unittest.TestCase):
    def assert_blocked(self, commands: list[str], reason: str) -> None:
        for command in commands:
            with self.subTest(command=command):
                result = bash(command)
                self.assertEqual(result.returncode, 2, result.stderr)
                self.assertIn(WORD, result.stderr)
                self.assertIn(reason, result.stderr)

    def test_a_key_read_is_blocked(self):
        self.assert_blocked(KEY_READS, "reads a secret")

    def test_a_key_read_through_a_wrapper_is_blocked(self):
        self.assert_blocked(WRAPPED_KEY_READS, "reads a secret")

    def test_each_paid_host_is_blocked(self):
        for host in PAID_HOSTS:
            self.assert_blocked([f"curl https://{host}/v1/models", f"curl https://{host.upper()}/v1"], host)

    def test_a_paid_call_in_any_form_is_blocked(self):
        self.assert_blocked(PAID_CALLS, "paid model API host")

    def test_a_provider_key_used_to_run_a_program_is_blocked(self):
        self.assert_blocked(KEY_USES, "_API_KEY")

    def test_a_host_written_for_a_later_command_is_blocked(self):
        self.assert_blocked(HOST_KEPT_FOR_LATER, "paid model API host")

    def test_a_file_is_relative_to_the_folder_the_command_starts_in(self):
        command = "echo https://openrouter.ai > urls.txt"
        payload = {"tool_name": "Bash", "tool_input": {"command": command}, "cwd": "/tmp"}
        self.assertEqual(hook(json.dumps(payload)).returncode, 2)
        self.assertEqual(hook(json.dumps(dict(payload, cwd=os.path.abspath(ROOT)))).returncode, 0)

    def test_a_host_split_into_adjacent_literals_is_blocked(self):
        self.assert_blocked(JOINED_LITERALS, "paid model API host")

    def test_a_dump_of_the_environment_is_blocked(self):
        self.assert_blocked(ENVIRONMENT_DUMPS, "prints the whole environment")

    def test_a_read_of_a_secrets_file_is_blocked(self):
        self.assert_blocked(SECRET_FILE_READS, "reads a secrets file")

    def test_a_monitor_command_is_judged_like_a_bash_command(self):
        result = bash("curl https://openrouter.ai/api/v1", tool="Monitor")
        self.assertEqual(result.returncode, 2, result.stderr)

    def test_the_message_is_2_sentences_and_names_what_it_blocked(self):
        message = bash("curl https://api.openai.com/v1").stderr.strip()
        self.assertEqual(
            message,
            "Blocked by .claude/hooks/no_paid_calls.py, because this command names the paid model API host "
            "api.openai.com. A paid call or a key read needs the maintainer's word in chat first, and then "
            "the maintainer runs it.",
        )

    def test_no_environment_variable_turns_the_hook_off(self):
        env = dict(os.environ, ALLOW_PAID_CALLS="1", NO_PAID_CALLS="0", CLAUDE_PROJECT_DIR="/nowhere")
        payload = json.dumps({"tool_name": "Bash", "tool_input": {"command": "op read op://v/i/f"}})
        result = subprocess.run([sys.executable, HOOK], input=payload, capture_output=True, text=True, env=env)
        self.assertEqual(result.returncode, 2, result.stderr)

    def test_input_the_hook_cannot_read_is_blocked(self):
        """A hook that exits 1 does not block, so the command would run."""
        unreadable = [
            "not json",
            "[]",
            json.dumps({"tool_name": "Bash", "tool_input": {"command": 7}}),
            json.dumps({"tool_name": "Bash", "tool_input": {"command": "echo 'open quote"}}),
            json.dumps({"tool_name": "Bash", "tool_input": {"command": "echo $(open paren"}}),
            json.dumps({"tool_name": "Bash", "tool_input": {"command": "echo " + "$(" * 3000 + ")" * 3000}}),
        ]
        for payload in unreadable:
            with self.subTest(payload=payload[:80]):
                result = hook(payload)
                self.assertEqual(result.returncode, 2, result.stderr[-400:])
                self.assertIn("could not read", result.stderr)


class Allows(unittest.TestCase):
    def test_ordinary_work_is_allowed(self):
        for command in ALLOWED:
            with self.subTest(command=command):
                result = bash(command)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(result.stderr, "")

    def test_each_command_that_must_pass_is_allowed(self):
        for command in MUST_PASS:
            with self.subTest(command=command):
                result = bash(command)
                self.assertEqual(result.returncode, 0, result.stderr)

    def test_other_tools_and_empty_input_have_nothing_to_judge(self):
        payloads = [
            {"tool_name": "Read", "tool_input": {"file_path": "openrouter.ai"}},
            {"tool_name": "Bash", "tool_input": None},
            {"tool_name": "Bash", "tool_input": {"command": None}},
            {"tool_name": "Bash", "tool_input": {"command": ""}},
            {"tool_name": "Monitor", "tool_input": {"ws": {"url": "ws://localhost:1"}}},
        ]
        for payload in payloads:
            with self.subTest(payload=payload):
                result = hook(json.dumps(payload))
                self.assertEqual(result.returncode, 0, result.stderr)


class Wired(unittest.TestCase):
    def test_settings_run_the_hook_before_each_shell_command(self):
        with open(os.path.join(ROOT, ".claude", "settings.json"), encoding="utf-8") as handle:
            entries = json.load(handle)["hooks"]["PreToolUse"]
        wired = [e["matcher"] for e in entries for h in e["hooks"] if "no_paid_calls.py" in h["command"]]
        self.assertEqual(wired, ["Bash|Monitor"])


if __name__ == "__main__":
    unittest.main()
