#!/usr/bin/env python3
"""PreToolUse hook: no paid model call and no key read without the maintainer's word.

On 2026-12-23 an agent read the maintainer's OpenRouter key and made paid calls
to prove an LLM client. The hook reads a shell command the way a shell does,
with its quotes, variables, substitutions, pipes and heredocs, and judges each
program that would run. It blocks a read from a key store or a secrets file, a
dump of the whole environment, and a provider's key in an environment variable.

A paid model API host anywhere in a command blocks it, unless every program in it
only handles text, such as `grep` or `git commit`, and every file it writes is a
text file under the repo or a scratch folder. A host written to any other file
could be read back by a later command.

No variable, flag or file turns the hook off. It cannot see inside a script file
or a compiled program that the command runs.
"""

from __future__ import annotations

import json
import os
import posixpath
import re
import sys
from dataclasses import dataclass, field

PROVIDERS = {
    "openrouter.ai": ("OPENROUTER",),
    "api.anthropic.com": ("ANTHROPIC",),
    "api.openai.com": ("OPENAI",),
    "generativelanguage.googleapis.com": ("GEMINI", "GOOGLE", "GOOGLE_GENERATIVE_AI"),
    "api.x.ai": ("XAI",),
    "api.z.ai": ("ZAI", "Z_AI"),
    "api.mistral.ai": ("MISTRAL",),
    "api.groq.com": ("GROQ",),
    "api.together.xyz": ("TOGETHER",),
    "api.deepseek.com": ("DEEPSEEK",),
}

TOOLS = {"Bash", "Monitor"}
TEXT_PROGRAMS = set(
    "[ [[ ag basename bat cat cd chmod cmp codegraph column comm cp cut df diff dirname du echo egrep false fgrep file fold gh git "
    "grep head jq less ls man mkdir more mv nl paste pwd realpath rg rm sed shasum sort stat tail tee test touch tr tree "
    "true type uniq unset wc which xxd yq printf".split()
)
GIT_TEXT = {"add", "commit", "diff", "grep", "log", "ls-files", "push", "show", "status", "tag"}
ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..")).replace(os.sep, "/")
FILE_READERS = set(". awk bat cat egrep fgrep grep head less more rg sed source tail".split())
PATTERN_FIRST = {"awk", "egrep", "fgrep", "grep", "rg", "sed"}
SHELLS = {"bash", "dash", "fish", "ksh", "sh", "zsh"}
WRAPPERS = {
    "builtin": set(),
    "caffeinate": {"-t", "-w"},
    "command": set(),
    "env": {"-u", "--unset", "-C", "--chdir", "-P"},
    "exec": {"-a"},
    "gtimeout": {"-s", "-k", "--signal", "--kill-after"},
    "nice": {"-n"},
    "noglob": set(),
    "nohup": set(),
    "stdbuf": {"-i", "-o", "-e"},
    "sudo": {"-u", "-g", "-p", "-C", "-h", "-r", "-t", "-U"},
    "time": set(),
    "timeout": {"-s", "-k", "--signal", "--kill-after"},
    "xargs": {"-a", "-d", "-E", "-I", "-J", "-L", "-n", "-P", "-R", "-s"},
}
KEYWORDS = {"!", "{", "}", "do", "done", "elif", "else", "esac", "fi", "if", "then", "until", "while"}
DECLARERS = {"declare", "export", "local", "readonly", "typeset"}

_SEP = r"""[\s"',\[\]()]+"""
_SECRET = re.compile(
    rf"(?<![\w-])(?:security(?:{_SEP}-[a-z]+)*{_SEP}(?:find-generic-password|find-internet-password|dump-keychain)"
    rf"|secret-tool{_SEP}lookup"
    rf"|op(?:{_SEP}--?[\w-]+(?:[= ](?!read\b|item\b)[\w.@-]+)?)*{_SEP}(?:read|item{_SEP}get))(?![\w-])",
    re.IGNORECASE,
)
_HOST = re.compile(
    rf"(?<![a-z0-9-])(?:{'|'.join(map(re.escape, PROVIDERS))})(?![a-z0-9-]|\.[a-z0-9])", re.IGNORECASE
)
_KEY = re.compile(
    rf"(?<!\w)(?:\w+_)?(?:{'|'.join(stem for stems in PROVIDERS.values() for stem in stems)})_API_KEY(?!\w)",
    re.IGNORECASE,
)
_ADJACENT_LITERALS = re.compile(r"""["'][ \t\r\n]*["']""")
_SCRATCH = re.compile(r"(?:/private)?/tmp/claude-\d+/.+/scratchpad/")
_TEXT_FILE = re.compile(r"\.(?:md|txt|json|py|rs|ts|tsx|toml|yml)$")
_SECRET_FILE = re.compile(
    r"(?:^|/)(?:\.env(?!\.(?:example|sample|template)$)(?:[.*][^/]*)?|\.netrc|\.aws/credentials|\.config/[^/]+/key[^/]*)$"
    r"|/Library/Keychains/"
)
_ENVIRONMENT = re.compile(
    r"(?<!env=)os\.environb?(?!\w)(?!\s*\[|\.(?:get|pop|setdefault|update)\b)"
    r"|process\.env(?!\w)(?!\s*\[|\??\.[\w\[])"
)
_ASSIGNMENT = re.compile(r"^([A-Za-z_]\w*)\+?=")
_ANSI_QUOTED = re.compile(r"((?:\\.|[^'\\])*)'", re.DOTALL)
_NAME = re.compile(r"[A-Za-z_]\w*")
_BRACED = re.compile(r"[#!]?([A-Za-z_]\w*)")
_WORD_END = " \t\r\n;&|<>()"


class Blocked(Exception):
    pass


def secret_read() -> Blocked:
    return Blocked("reads a secret from a key store")


def key_use(name: str) -> Blocked:
    return Blocked(f"uses the API key in {name.upper()}")


def environment_dump() -> Blocked:
    return Blocked("prints the whole environment, which holds any key in it")


def search(pattern: re.Pattern, text: str) -> re.Match | None:
    """Also matches across adjacent string literals, which Python joins into 1 string."""
    return pattern.search(text) or pattern.search(_ADJACENT_LITERALS.sub("", text))


def only_handles_text(program: str, arguments: list[str]) -> bool:
    if program == "git":
        while arguments[:1] == ["-C"]:
            arguments = arguments[2:]
        return bool(arguments) and arguments[0] in GIT_TEXT
    if program == "gh":
        return arguments[:1] in (["pr"], ["issue"])
    return program == "codegraph" or program in TEXT_PROGRAMS


@dataclass
class Word:
    parts: list = field(default_factory=list)


@dataclass
class Command:
    words: list = field(default_factory=list)
    stdin: list = field(default_factory=list)
    inputs: list = field(default_factory=list)
    targets: list = field(default_factory=list)


class Lexer:
    """Shell source to a list of pipelines, each a list of commands."""

    def __init__(self, source: str):
        self.source, self.at = source, 0

    def peek(self, text: str) -> bool:
        return self.source.startswith(text, self.at)

    def take(self, text: str) -> bool:
        found = self.peek(text)
        self.at += len(text) if found else 0
        return found

    def take_while(self, chars: str) -> None:
        while self.at < len(self.source) and self.source[self.at] in chars:
            self.at += 1

    def script(self, closer: str | None = None) -> list[list[Command]]:
        pipelines, pipeline, command, heredocs, depth = [], [], Command(), [], 0

        def end_command():
            nonlocal command
            if command.words or command.stdin or command.inputs or command.targets:
                pipeline.append(command)
                command = Command()

        def end_pipeline():
            nonlocal pipeline
            end_command()
            if pipeline:
                pipelines.append(pipeline)
                pipeline = []

        while self.at < len(self.source):
            if self.take(" ") or self.take("\t") or self.take("\r") or self.take("\\\n"):
                continue
            if self.peek("#"):
                end = self.source.find("\n", self.at)
                self.at = len(self.source) if end < 0 else end
            elif self.take("\n"):
                waiting = bool(pipeline) and not command.words
                for delimiter, quoted, strip, owner in heredocs:
                    owner.stdin.append(self.heredoc(delimiter, quoted, strip))
                heredocs.clear()
                if not waiting:
                    end_pipeline()
            elif self.take("&&") or self.take("||") or self.take(";"):
                end_pipeline()
            elif self.take("|&") or self.take("|"):
                end_command()
            elif self.take("<<<"):
                self.take_while(" \t")
                command.stdin.append(self.word())
            elif self.take("<<"):
                strip = self.take("-")
                self.take_while(" \t")
                start = self.at
                delimiter = "".join(value for _, value in self.word().parts)
                quoted = any(mark in self.source[start : self.at] for mark in "\"'\\")
                heredocs.append((delimiter, quoted, strip, command))
            elif self.take("<(") or self.take(">("):
                command.words.append(Word([("sub", self.script(")"))]))
            elif self.peek("<") or self.peek(">") or self.peek("&>"):
                start = self.at
                self.take_while("<>&|")
                files = command.inputs if self.source[start : self.at] in ("<", "<&") else command.targets
                self.take_while(" \t")
                files.append(self.word())
            elif self.take("&"):
                end_pipeline()
            elif self.take("("):
                depth += 1
                end_pipeline()
            elif self.take(")"):
                if closer and depth == 0:
                    end_pipeline()
                    return pipelines
                depth -= 1
                end_pipeline()
            else:
                word = self.word()
                descriptor = len(word.parts) == 1 and word.parts[0][0] == "bare" and word.parts[0][1].isdigit()
                if not (descriptor and (self.peek("<") or self.peek(">"))):
                    command.words.append(word)
        if closer:
            raise ValueError("a substitution has no closing bracket")
        end_pipeline()
        return pipelines

    def word(self) -> Word:
        word = Word()
        while self.at < len(self.source) and self.source[self.at] not in _WORD_END:
            if self.take("\\\n"):
                continue
            if self.take("\\"):
                word.parts.append(("text", self.source[self.at : self.at + 1]))
                self.at += 1
            elif self.take("'"):
                word.parts.append(("text", self.until("'")))
            elif self.take('"'):
                word.parts += self.expanding('"')
            elif self.peek("`"):
                word.parts.append(("sub", self.backticks()))
            elif self.peek("$"):
                word.parts += self.dollar(quoted=False)
            else:
                char = self.source[self.at]
                self.at += 1
                if word.parts and word.parts[-1][0] == "bare":
                    word.parts[-1] = ("bare", word.parts[-1][1] + char)
                else:
                    word.parts.append(("bare", char))
        return word

    def until(self, mark: str) -> str:
        end = self.source.find(mark, self.at)
        if end < 0:
            raise ValueError("a quote has no end")
        text, self.at = self.source[self.at : end], end + 1
        return text

    def expanding(self, closer: str | None) -> list:
        """The parts of text in which `$` and backticks still expand: double quotes and unquoted heredocs."""
        parts = []
        while self.at < len(self.source):
            if closer and self.take(closer):
                return parts
            if self.take("\\"):
                escaped = self.source[self.at : self.at + 1]
                parts.append(("text", escaped if escaped in '$`"\\' else "" if escaped == "\n" else "\\" + escaped))
                self.at += 1
            elif self.peek("`"):
                parts.append(("sub", self.backticks()))
            elif self.peek("$"):
                parts += self.dollar(quoted=True)
            else:
                parts.append(("text", self.source[self.at]))
                self.at += 1
        if closer:
            raise ValueError("a quote has no end")
        return parts

    def dollar(self, quoted: bool) -> list:
        self.at += 1
        if self.take("("):
            return [("sub", self.script(")"))]
        if self.take("{"):
            start, depth = self.at, 1
            while depth:
                if self.at >= len(self.source):
                    raise ValueError("a `${` has no end")
                depth += {"{": 1, "}": -1}.get(self.source[self.at], 0)
                self.at += 1
            inner = self.source[start : self.at - 1]
            found = _BRACED.match(inner)
            if not found:
                return []
            return [("var", found.group(1)), *Lexer(inner[found.end() :]).expanding(None)]
        if not quoted and self.take("'"):
            escaped = _ANSI_QUOTED.match(self.source, self.at)
            if not escaped:
                raise ValueError("a quote has no end")
            self.at = escaped.end()
            return [("text", escaped.group(1))]
        found = _NAME.match(self.source, self.at)
        if found:
            self.at = found.end()
            return [("var", found.group(0))]
        if self.at < len(self.source) and self.source[self.at] in "0123456789?$#@*!-":
            self.at += 1
            return []
        return [("text", "$")]

    def backticks(self) -> list:
        self.at += 1
        start = self.at
        while self.at < len(self.source) and self.source[self.at] != "`":
            self.at += 2 if self.source[self.at] == "\\" else 1
        if self.at >= len(self.source):
            raise ValueError("a backtick has no end")
        inner = self.source[start : self.at].replace("\\`", "`")
        self.at += 1
        return Lexer(inner).script()

    def heredoc(self, delimiter: str, quoted: bool, strip: bool) -> Word:
        lines = []
        while self.at < len(self.source):
            end = self.source.find("\n", self.at)
            end = len(self.source) if end < 0 else end
            line, self.at = self.source[self.at : end], end + 1
            line = line.lstrip("\t") if strip else line
            if line == delimiter:
                break
            lines.append(line)
        body = "\n".join(lines)
        return Word([("text", body)] if quoted else Lexer(body).expanding(None))


class Judge:
    """Runs no command. Follows what a shell would run and raises `Blocked` at the first one that may not."""

    def __init__(self, cwd: str):
        self.cwd = cwd.replace(os.sep, "/")
        self.variables: dict[str, str] = {}
        self.exported: dict[str, str] = {}
        self.texts: list[str] = []
        self.only_text = True

    def check(self, command: str) -> None:
        self.source(command)
        host = search(_HOST, "\n".join([command, *self.texts]))
        if host and not self.only_text:
            raise Blocked(f"names the paid model API host {host.group(0).lower()}")

    def path(self, name: str) -> str:
        return posixpath.normpath(posixpath.join(self.cwd, posixpath.expanduser(name)))

    def keeps_text(self, target: str) -> bool:
        """Whether a host written to this file stays out of reach of an ordinary later command."""
        if target == "/dev/null" or target == "-" or target.isdigit():
            return True
        path = self.path(target)
        return bool((path.startswith(ROOT + "/") or _SCRATCH.match(path)) and _TEXT_FILE.search(path))

    def read_file(self, name: str) -> None:
        if _SECRET_FILE.search(self.path(name)):
            raise Blocked(f"reads a secrets file ({name})")

    def source(self, text: str) -> str:
        return self.run(Lexer(text).script())

    def run(self, pipelines: list[list[Command]]) -> str:
        """Returns the text the commands print, as far as `echo`, `printf` and heredocs tell."""
        printed = []
        for pipeline in pipelines:
            piped = ""
            for command in pipeline:
                words = [(word, self.expand(word)) for word in command.words]
                stdin = "\n".join(self.expand(word) for word in command.stdin) or piped
                for file in command.inputs:
                    self.read_file(self.expand(file))
                for target in command.targets:
                    self.only_text &= self.keeps_text(self.expand(target))
                piped = self.command(words, stdin, [])
            printed.append(piped)
        return " ".join(filter(None, printed))

    def expand(self, word: Word) -> str:
        values = []
        for kind, value in word.parts:
            if kind == "var":
                if _KEY.fullmatch(value):
                    raise key_use(value)
                values.append(self.variables.get(value, ""))
            elif kind == "sub":
                values.append(self.run(value))
            else:
                values.append(value)
        self.texts.append("".join(values))
        return self.texts[-1]

    def assign(self, word: Word, value: str) -> tuple[str, str] | None:
        kind, first = word.parts[0] if word.parts else ("", "")
        found = kind == "bare" and _ASSIGNMENT.match(first)
        if not found:
            return None
        name, assigned = found.group(1), value[found.end() :]
        computed = any(kind in ("var", "sub") for kind, _ in word.parts)
        if _KEY.fullmatch(name) and (assigned or computed):
            raise key_use(name)
        self.variables[name] = assigned
        return name, assigned

    def command(self, words: list, stdin: str, environment: list[str]) -> str:
        while words and words[0][1] in KEYWORDS:
            words = words[1:]
        while words and (assigned := self.assign(*words[0])):
            environment = [*environment, assigned[1]]
            words = words[1:]
        if not words:
            return ""
        values = [value for _, value in words]
        program, arguments = os.path.basename(values[0]).lower(), values[1:]
        if program == "for" and len(arguments) > 1:
            self.variables[arguments[0]] = " ".join(arguments[2:])
            return ""
        if program == "cd":
            folder = arguments[-1] if arguments else ""
            self.cwd = self.path(folder) if folder else "/"
        if program in FILE_READERS:
            operands = [a for a in arguments if not a.startswith("-")]
            for name in operands[1 if program in PATTERN_FIRST else 0 :]:
                self.read_file(name)
        if (program == "printenv" and all(a.startswith("-") for a in arguments)) or (program == "set" and not arguments):
            raise environment_dump()
        if program in DECLARERS:
            if program in ("declare", "export", "typeset") and all(re.fullmatch("-[px]+", a) for a in arguments):
                raise environment_dump()
            return self.declare(words[1:])
        if program in WRAPPERS:
            return self.wrapped(program, words[1:], stdin, environment)
        if program == "eval":
            return self.source(" ".join(arguments))
        if program in SHELLS:
            script = self.shell_script(arguments, stdin)
            if script is not None:
                return self.source(script)
        if program == "find":
            return self.find(words[1:])
        self.only_text &= only_handles_text(program, arguments)
        if program == "tee":
            self.only_text &= all(self.keeps_text(a) for a in arguments if not a.startswith("-"))
        if program in TEXT_PROGRAMS:
            if program in ("echo", "printf"):
                return " ".join(arguments)
            reads_stdin = program == "tee" or (program == "cat" and all(a.startswith("-") for a in arguments))
            return stdin if reads_stdin else ""
        self.judge(" ".join([*values, *environment, *self.exported.values(), stdin]))
        return ""

    def declare(self, words: list) -> str:
        for word, value in words:
            assigned = self.assign(word, value)
            if assigned:
                self.exported[assigned[0]] = assigned[1]
            elif _KEY.fullmatch(value):
                raise key_use(value)
            elif value in self.variables:
                self.exported[value] = self.variables[value]
        return ""

    def wrapped(self, program: str, words: list, stdin: str, environment: list[str]) -> str:
        at = 0
        while at < len(words) and words[at][1].startswith("-"):
            if program == "command" and words[at][1] in ("-v", "-V"):
                return ""
            at += 2 if words[at][1] in WRAPPERS[program] else 1
        if program in ("timeout", "gtimeout"):
            at += 1
        rest = words[at:]
        if program == "env" and all(_ASSIGNMENT.match(value) for _, value in rest):
            raise environment_dump()
        if program == "xargs" and stdin:
            rest, stdin = [*rest, (Word(), stdin)], ""
        return self.command(rest, stdin, environment)

    def shell_script(self, arguments: list[str], stdin: str) -> str | None:
        """The source a shell would run from `-c` or from stdin, or None when it runs a file."""
        for at, argument in enumerate(arguments):
            if re.fullmatch(r"-[a-z]*c[a-z]*", argument):
                return next((a for a in arguments[at + 1 :] if not a.startswith("-")), "")
        return stdin if all(a.startswith("-") for a in arguments) else None

    def find(self, words: list) -> str:
        nested = None
        for word, value in words:
            if nested is None:
                nested = [] if value in ("-exec", "-execdir", "-ok", "-okdir") else None
            elif value in (";", "+"):
                self.command(nested, "", [])
                nested = None
            else:
                nested.append((word, value))
        return ""

    def judge(self, text: str) -> None:
        if _SECRET.search(text):
            raise secret_read()
        key = search(_KEY, text)
        if key:
            raise key_use(key.group(0))
        if _ENVIRONMENT.search(text):
            raise environment_dump()


def main() -> int:
    try:
        event = json.load(sys.stdin)
        if event.get("tool_name") not in TOOLS:
            return 0
        Judge(event.get("cwd") or ROOT).check((event.get("tool_input") or {}).get("command") or "")
        return 0
    except Blocked as blocked:
        reason = f"this command {blocked}"
    except Exception as error:
        reason = f"the hook could not read this command ({type(error).__name__})"
    print(
        f"Blocked by .claude/hooks/no_paid_calls.py, because {reason}. "
        "A paid call or a key read needs the maintainer's word in chat first, and then the maintainer runs it.",
        file=sys.stderr,
    )
    return 2


if __name__ == "__main__":
    sys.exit(main())
