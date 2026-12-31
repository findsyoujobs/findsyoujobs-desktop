#!/usr/bin/env python3
"""PreToolUse hook: a command leaves other agents' processes, files and git state alone.

Many agents share 1 machine, each in its own git worktree. On 2026-12-23 a
`pkill -f` pattern matched every agent's test run. On 2026-12-24 an agent deleted
a folder in the shared temporary folder that another session owned. On 2026-12-31
T3 Code, the program that runs the agents, killed the installed app 3 times. It
kills every process with the variable T3CODE_CLAUDE_CLI of a session that it
closes, and a plain `open` hands that variable to the app.

The hook reads a shell command the way a shell does, with the splitting code of
no_paid_calls.py, and runs nothing. It blocks a kill by name, port or process
group. It blocks a delete or an overwrite outside 3 places: the worktree of the
command's working folder, this session's scratch folder, and a folder from
`mktemp -d`. It blocks a change to git state that worktrees share, and a docker
command that takes every container or volume. It blocks an `open` of the app that
keeps T3 Code's variable.

No variable, flag or file turns the hook off. It cannot see inside a script file
or a compiled program that the command runs, and it does not follow a symlink.
"""

from __future__ import annotations

import fnmatch
import glob
import json
import os
import posixpath
import re
import sys

from no_paid_calls import _ASSIGNMENT, DECLARERS, KEYWORDS, SHELLS, TOOLS, WRAPPERS, Judge, Lexer, Word

UNKNOWN = "\x00"
FOUND = "\x01"
OWN = "/\x02/mktemp"
NAME = "kills processes found by name or port"
GROUP = "kills a whole process group"
OUTSIDE = "outside this agent's own places"
SHARED = "changes git state that other worktrees share"
MARK = "T3CODE_CLAUDE_CLI"
APP = {"com.findsyoujobs.app", "finds you jobs", "finds you jobs.app"}
MARKED = (
    "opens the app with T3 Code's mark, and T3 Code kills the app when it closes this session. "
    f'Run `env -u {MARK} open -g "$HOME/Applications/Finds you jobs.app"`'
)
LOOKUPS = {"fuser", "lsof", "pgrep", "pidof", "ps"}
_BRACES = re.compile(r"\{([^{}]*,[^{}]*)\}")
_DEVICE = re.compile(r"-|\d+|/dev/(?:null|stdout|stderr|tty|fd/\d+)")
_FED_LATER = re.compile(rf"<\(\s*(?:{'|'.join(LOOKUPS)})\b")


class Blocked(Exception):
    pass


def plain(path: str) -> str:
    return re.sub(r"^/private(?=/(?:tmp|var)(?:/|$))", "", posixpath.normpath(path.replace(os.sep, "/")))


def checkout(folder: str) -> str | None:
    while not os.path.exists(os.path.join(folder, ".git")):
        parent = posixpath.dirname(folder)
        if parent == folder:
            return None
        folder = parent
    return folder


def read(path: str) -> str:
    with open(path, encoding="utf-8") as handle:
        return handle.read().strip()


def branches_elsewhere(root: str) -> set[str]:
    """The branches that the repository's other worktrees have checked out."""
    own = store = posixpath.join(root, ".git")
    if os.path.isfile(own):
        own = plain(posixpath.join(root, read(own).removeprefix("gitdir:").strip()))
        store = posixpath.dirname(posixpath.dirname(own))
    folders = [store, *glob.glob(store + "/worktrees/*")]
    heads = [read(folder + "/HEAD") for folder in map(plain, folders) if folder != plain(own)]
    return {head.removeprefix("ref: refs/heads/") for head in heads}


def starts_app(words: list[str]) -> bool:
    """Whether `open` with these arguments starts the app. With `-R` it only shows the app in Finder."""
    names = []
    for at, word in enumerate(words):
        if word == "--args":
            break
        if word == "--reveal" or re.fullmatch(r"-[A-Za-z]*R", word):
            return False
        if by_name := re.fullmatch(r"-[eFfgjntW]*[ab](.*)", word):
            names.append(by_name[1] or "".join(words[at + 1 : at + 2]))
        elif word.endswith((".app", ".app/", ".app/.")):
            names.append(word)
    return any(posixpath.basename(posixpath.normpath(name)).lower() in APP for name in names)


def split(word: Word, value: str) -> list[str]:
    expands = any(kind in ("var", "sub") for kind, _ in word.parts)
    return value.split() if expands and value.split() else [value]


class Guard:
    def __init__(self, cwd: str, session: str):
        self.cwd = plain(cwd)
        self.root = checkout(self.cwd)
        scratch = rf"/tmp/claude-\d+/[^/]+/{re.escape(session)}/scratchpad(?:/|$)"
        self.scratch = re.compile(scratch if session else r"(?!)")
        self.variables: dict[str, str] = {}
        self.looked_up = False
        self.is_marked = True

    def check(self, command: str) -> None:
        command = re.sub(r"\$\{(\w+):\?[^{}]*\}", r"${\1}", command)
        self.looked_up = bool(_FED_LATER.search(command))
        self.source(command)

    def resolve(self, name: str) -> str:
        return plain(posixpath.join(self.cwd, os.path.expanduser(name) if name.startswith("~") else name))

    def owns(self, name: str) -> bool:
        if not name or name.startswith(UNKNOWN) or FOUND in name:
            return False
        known, unknown, rest = name.partition(UNKNOWN)
        if unknown:
            if ".." in rest.split("/"):
                return False
            name = known[: known.rfind("/") + 1] or "."
        if braces := _BRACES.search(name):
            start, end = name[: braces.start()], name[braces.end() :]
            return all(self.owns(start + one + end) for one in braces[1].split(","))
        if any(part[:1] == "." and set("*?[") & set(part) and fnmatch.fnmatch("..", part) for part in name.split("/")):
            return False
        path = self.resolve(name)
        if UNKNOWN in path:
            return False
        places = [place for place in (OWN, self.root) if place]
        return bool(self.scratch.match(path)) or any(path == p or path.startswith(p + "/") for p in places)

    def writes(self, name: str) -> None:
        if not self.owns(name):
            shown = name.replace(OWN, "$(mktemp -d)").replace(UNKNOWN, "$?").replace(FOUND, "$?")
            raise Blocked(f"deletes or overwrites {shown or 'an unknown path'}, {OUTSIDE}")

    def source(self, text: str) -> str:
        return self.run(Lexer(text).script())

    def apart(self, run, argument) -> str:
        """A subshell's `cd` ends with it."""
        cwd = self.cwd
        printed = run(argument)
        self.cwd = cwd
        return printed

    def run(self, pipelines: list) -> str:
        """Returns what the commands print, as far as it tells where a later command acts."""
        printed = []
        for pipeline in pipelines:
            piped = ""
            for command in pipeline:
                words = [(word, self.expand(word)) for word in command.words]
                stdin = " ".join(self.expand(word) for word in command.stdin) or piped
                for word in command.inputs:
                    self.expand(word)
                for word in command.targets:
                    target = self.expand(word)
                    if word.parts and not _DEVICE.fullmatch(target):
                        self.writes(target)
                piped = self.command(words, stdin)
            printed.append(piped)
        return " ".join(dict.fromkeys(filter(None, printed)))

    def expand(self, word: Word) -> str:
        values = []
        for kind, value in word.parts:
            if kind == "var":
                known = {"PWD": self.cwd, "HOME": os.path.expanduser("~")}
                values.append(known.get(value, self.variables.get(value, UNKNOWN)))
            elif kind == "sub":
                values.append(self.apart(self.run, value))
            else:
                values.append(value)
        return "".join(values)

    def assign(self, word: Word, value: str) -> bool:
        kind, first = word.parts[0] if word.parts else ("", "")
        found = kind == "bare" and _ASSIGNMENT.match(first)
        if found:
            self.variables[found[1]] = value[found.end() :]
            self.is_marked |= found[1] == MARK
        return bool(found)

    def command(self, words: list, stdin: str) -> str:
        while words and words[0][1] in KEYWORDS:
            words = words[1:]
        while words and self.assign(*words[0]):
            words = words[1:]
        if not words:
            return ""
        words = [*((words[0][0], one) for one in split(*words[0])), *words[1:]]
        program = os.path.basename(words[0][1]).lower()
        if program in WRAPPERS or program == "setsid":
            is_marked = self.is_marked
            printed = self.wrapped(program, words[1:], stdin)
            self.is_marked = is_marked
            return printed
        if program in DECLARERS:
            for word, value in words[1:]:
                self.assign(word, value)
            return ""
        if program == "find":
            return self.find(words[1:])
        quoted = [value for _, value in words[1:]]
        arguments = [one for word, value in words[1:] for one in split(word, value)]
        if program in ("for", "select") and arguments:
            self.variables[arguments[0]] = " ".join(arguments[2:]) or UNKNOWN
        elif program in ("read", "mapfile", "readarray"):
            self.variables.update({name: stdin or UNKNOWN for name in arguments if not name.startswith("-")})
        elif program in ("cd", "pushd", "popd"):
            folders = [a for a in arguments if not a.startswith("-")]
            home = "~" if program == "cd" and "-" not in arguments else UNKNOWN
            self.cwd = self.resolve(folders[-1] if folders else home)
        elif program in ("eval", "trap"):
            return self.source(" ".join(quoted if program == "eval" else quoted[:1]))
        elif program in SHELLS and (script := Judge("").shell_script(quoted, stdin)) is not None:
            return self.apart(self.source, script)
        elif program in ("pkill", "killall") or (program == "fuser" and any(re.fullmatch(r"-\w*k\w*", a) for a in arguments)):
            raise Blocked(NAME)
        elif program in LOOKUPS:
            self.looked_up = True
            return FOUND
        elif program == "kill":
            self.kill(arguments)
        elif program == "open" and self.is_marked and (starts_app(quoted) or starts_app(arguments)):
            raise Blocked(MARKED)
        elif program == "git":
            return self.apart(self.git, arguments)
        elif program == "docker":
            return self.docker(arguments)
        elif program in ("rm", "rmdir", "mv", "shred", "truncate"):
            self.remove(program, arguments)
        elif program in ("echo", "printf"):
            return " ".join(arguments)
        elif program == "pwd":
            return self.cwd
        elif program == "mktemp" and any(re.fullmatch(r"--directory|-[a-z]*d[a-z]*", a) for a in arguments):
            return OWN
        elif program in ("cat", "grep", "head", "sort", "tail", "uniq"):
            return stdin or UNKNOWN
        elif program not in ("[", "[[", "test", "true", "false"):
            return FOUND if FOUND in stdin + "".join(arguments) else UNKNOWN
        return ""

    def wrapped(self, program: str, words: list, stdin: str) -> str:
        at, placeholder = 0, ""
        while at < len(words) and words[at][1].startswith("-"):
            option = words[at][1]
            if program == "command" and option in ("-v", "-V"):
                return ""
            step = 2 if option in WRAPPERS.get(program, ()) else 1
            unset = option[2:] or "".join(value for _, value in words[at + 1 : at + 2])
            if program == "env" and (option in ("-", "-i") or (option[:2] == "-u" and unset == MARK)):
                self.is_marked = False
            if program == "xargs" and option[:2] in ("-I", "-J", "-i"):
                placeholder = words[at + 1][1] if step == 2 else option[2:] or "{}"
            at += step
        if program in ("timeout", "gtimeout"):
            at += 1
        rest = words[at:]
        if program != "xargs":
            return self.command(rest, stdin)
        fed = stdin.split() or [UNKNOWN]
        if not placeholder:
            return self.command([*rest, *((Word(), one) for one in fed)], "")
        for one in fed:
            self.command([(word, value.replace(placeholder, one)) for word, value in rest], "")
        return UNKNOWN

    def kill(self, arguments: list[str]) -> None:
        if not arguments or arguments[0] in ("-l", "-L"):
            return
        signal = arguments[0] if arguments[0].startswith("-") and arguments[0] != "--" else ""
        targets = arguments[2 if signal in ("-s", "-n") else 1 if signal else 0 :]
        targets = targets[1:] if targets[:1] == ["--"] else targets
        if signal in ("-0", "-1") and not targets:
            raise Blocked(GROUP)
        for target in targets:
            if FOUND in target or (UNKNOWN in target and self.looked_up):
                raise Blocked(NAME)
            if target == "0" or target.startswith("-"):
                raise Blocked(GROUP)

    def remove(self, program: str, arguments: list[str]) -> None:
        names, options, skip = [], True, False
        for argument in arguments:
            if skip:
                skip = False
            elif options and argument == "--":
                options = False
            elif options and argument.startswith("-"):
                skip = program in ("shred", "truncate") and argument in ("-n", "-r", "-s")
                if argument.startswith("--target-directory="):
                    names.append(argument.partition("=")[2])
            else:
                names.append(argument)
        for name in names:
            self.writes(name)

    def find(self, words: list) -> str:
        values = [value for _, value in words]
        at = 0
        while at < len(values) and values[at] in ("-H", "-L", "-P"):
            at += 1
        end = at
        while end < len(values) and not values[end].startswith(("-", "(", "!")):
            end += 1
        starts = values[at:end] or ["."]
        if "-delete" in values:
            for start in starts:
                self.writes(start)
        nested = None
        for word, value in words[end:]:
            if value in ("-exec", "-execdir", "-ok", "-okdir"):
                nested = []
            elif nested is not None and value in (";", "+"):
                for start in starts:
                    self.command([(w, v.replace("{}", start)) for w, v in nested], "")
                nested = None
            elif nested is not None:
                nested.append((word, value))
        return " ".join(starts)

    def git(self, arguments: list[str]) -> str:
        while arguments and arguments[0].startswith("-"):
            if arguments[0] == "-C" and len(arguments) > 1:
                self.cwd = self.resolve(arguments[1])
            arguments = arguments[2 if arguments[0] in ("-C", "-c", "--git-dir", "--work-tree") else 1 :]
        if not arguments:
            return ""
        verb, rest = arguments[0].lower(), arguments[1:]
        names = [a for a in rest if not a.startswith("-")]
        short = "".join(a[1:] for a in rest if a.startswith("-") and not a.startswith("--"))
        action = rest[0].lower() if rest else ""
        dry = "n" in short or "--dry-run" in rest
        if verb == "rev-parse" and "--show-toplevel" in rest:
            return checkout(self.cwd) or UNKNOWN
        if verb == "stash" and action in ("drop", "clear"):
            raise Blocked(f"{SHARED} (git stash {action})")
        if verb == "gc" and {"--prune=now", "--prune=all", "now", "all"} & set(rest):
            raise Blocked(f"{SHARED} (git gc of unreachable commits)")
        if verb == "worktree" and action == "prune" and not dry:
            raise Blocked(f"{SHARED} (git worktree prune)")
        if verb == "worktree" and action == "remove" and any(self.resolve(n) != self.root for n in names[1:]):
            raise Blocked(f"{SHARED} (git worktree remove of a worktree that is not this one)")
        forced = "D" in short or (("d" in short or "--delete" in rest) and ("f" in short or "--force" in rest))
        if verb == "branch" and forced:
            taken = branches_elsewhere(self.root) if self.root else None
            if taken is None or any(n in taken or UNKNOWN in n or FOUND in n for n in names):
                raise Blocked(f"{SHARED} (git branch -D of a branch that may be another worktree's)")
        if verb == "clean" and not dry:
            paths = [a for before, a in zip(["", *rest], rest) if before != "-e" and not a.startswith("-")]
            for path in paths or ["."]:
                self.writes(path)
        return UNKNOWN

    def docker(self, arguments: list[str]) -> str:
        while arguments and arguments[0].startswith("-"):
            arguments = arguments[2 if arguments[0] in ("-c", "-H", "-l", "--config", "--context", "--host") else 1 :]
        verbs = [a.lower() for a in arguments[:2]]
        group = verbs[0] if len(verbs) > 1 and verbs[0] in ("compose", "container", "system", "volume") else ""
        verb = verbs[1] if group else "".join(verbs[:1])
        if verb == "prune" and group:
            raise Blocked(f"removes docker data that other agents own (docker {group} prune)")
        if (verb == "ps" and group != "compose") or (group in ("container", "volume") and verb in ("ls", "list")):
            return FOUND
        if verb in ("kill", "rm", "stop") and any(FOUND in a for a in arguments):
            raise Blocked(f"takes every container that docker lists (docker {verb})")
        return UNKNOWN


def main() -> int:
    try:
        event = json.load(sys.stdin)
        if event.get("tool_name") not in TOOLS:
            return 0
        guard = Guard(event.get("cwd") or os.getcwd(), event.get("session_id") or "")
        guard.check((event.get("tool_input") or {}).get("command") or "")
        return 0
    except Blocked as blocked:
        reason = f"this command {blocked}"
    except Exception as error:
        reason = f"the hook could not read this command ({type(error).__name__})"
    print(
        f"Blocked by .claude/hooks/own_checkout_only.py, because {reason}. "
        "Other agents share this machine: stop only a process id you started, and write temporary files "
        "under your worktree or in a folder from `mktemp -d`.",
        file=sys.stderr,
    )
    return 2


if __name__ == "__main__":
    sys.exit(main())
