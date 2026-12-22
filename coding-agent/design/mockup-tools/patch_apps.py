"""Patch the mockup's copy of AppsScreen.dc.html so it sits inside the Shell.

The Shell hands it 2 props the canvas boards do not pass: `go`, which opens
another screen, and `seq`, which the Shell bumps to reopen a dialog it asked
for. Every hunk is additive: nothing the canvas drew is removed or restyled.
Run: python3 -I patch_apps.py <path-to-AppsScreen.dc.html>
"""
import sys

# The line the autopilot card's second row carries, kept word for word.
SCAN = 'Applies at 75+ \u00b7 next scan 9:00'

path = sys.argv[1]
src = open(path, encoding="utf-8").read()
n = 0


def sub(old, new, count=1):
    global src, n
    found = src.count(old)
    assert found == count, f"hunk {n + 1}: found {found} of {count} for {old[:70]!r}"
    src = src.replace(old, new)
    n += 1


# 1. The 5 sidebar screens become clickable.
sub(
    '<button title="{{ n.label }}" aria-label="{{ n.label }}" aria-current="{{ n.cur }}"',
    '<button onClick="{{ n.go }}" title="{{ n.label }}" aria-label="{{ n.label }}"'
    ' aria-current="{{ n.cur }}"',
)

# 2. Settings and Usage, at the foot of the sidebar.
sub('<button title="Settings" aria-label="Settings"',
    '<button onClick="{{ goSettings }}" title="Settings" aria-label="Settings"')
sub('<button title="Usage" aria-label="Usage: $4.12 this week"',
    '<button onClick="{{ goUsage }}" title="Usage" aria-label="Usage: $4.12 this week"')

# 2b. The autopilot card opens the queue, as it does in the Shell's own sidebar.
# The canvas board draws the card as a plain panel, so the hunk wraps its dot
# and its 2 lines in a button, styled as the Shell and SetScreen draw theirs,
# and keeps the words the batch wrote.
sub(
    '<div style="display: flex; align-items: center; gap: 9px;'
    ' padding: 9px 8px 9px 11px; border-radius: 12px; background: {{ T.panel }};'
    ' box-shadow: {{ T.cardSh }}">\n'
    '<span style="width: 8px; height: 8px; border-radius: 50%;'
    ' background: {{ T.good }}; flex: none"></span>\n'
    '<div style="flex: 1; min-width: 0"><div style="font-size: 13px;'
    ' font-weight: 700">Autopilot on</div><div style="font-size: 11.5px;'
    ' color: {{ T.mute }}; white-space: nowrap; overflow: hidden;'
    ' text-overflow: ellipsis">' + SCAN + '</div></div>\n',
    '<div style="display: flex; align-items: center; gap: 4px;'
    ' padding: 4px 6px 4px 4px; border-radius: 12px; background: {{ T.panel }};'
    ' box-shadow: {{ T.cardSh }}">\n'
    '<button onClick="{{ goQueue }}" aria-label="Open the queue" title="Queue"'
    ' style="flex: 1; min-width: 0; display: flex; align-items: center; gap: 9px;'
    ' padding: 5px 2px 5px 7px; border: 0; border-radius: 9px;'
    ' background: transparent; font: inherit; color: inherit; text-align: left;'
    ' cursor: pointer">\n'
    '<span style="width: 8px; height: 8px; border-radius: 50%;'
    ' background: {{ T.good }}; flex: none"></span>\n'
    '<span style="flex: 1; min-width: 0"><span style="display: block;'
    ' font-size: 13px; font-weight: 700">Autopilot on</span><span'
    ' style="display: block; font-size: 11.5px; color: {{ T.mute }};'
    ' white-space: nowrap; overflow: hidden; text-overflow: ellipsis">'
    + SCAN + '</span></span>\n'
    '<span style="display: grid; color: {{ T.mute }}; flex: none">'
    '<dc-import name="Icon" n="right" size="14" hint-size="14px,14px"></dc-import>'
    '</span>\n</button>\n',
)

# 3. The empty board sends you to Discover, where a job is saved from.
sub('cursor: pointer">Open Discover</button>',
    'cursor: pointer" onClick="{{ goDiscover }}">Open Discover</button>')

# 3b. Saving a corrected answer in Questions to answer opens Applicant details,
# where that answer now sits with the 25 others and says which form asked it.
sub(
    'font-weight: 700; cursor: pointer">Save</button>',
    'font-weight: 700; cursor: pointer" onClick="{{ goFacts }}">Save</button>',
)
# The 24 answers every later form reuses are the same table, so that button
# opens it too.
sub(
    'cursor: pointer">Show all 24 answers</button>',
    'cursor: pointer" onClick="{{ goFacts2 }}">Show all 24 answers</button>',
)

# 3c. The resume the app would not send names the master resume it checked
# against, and batch 8 draws that tab.
sub(
    'cursor: pointer">Open your master resume</button>',
    'cursor: pointer" onClick="{{ goMaster }}">Open your master resume</button>',
)

# 3d. The proof of a submit is the form the app sent, which is the live view
# after its submit.
sub(
    'cursor: pointer">See the form it sent</button>',
    'cursor: pointer" onClick="{{ goSent }}">See the form it sent</button>',
)

# 4. Where the open view comes from. `seq` changes when the Shell asks for a
# view, so a dialog the Shell opened once opens again after it was closed.
sub(
    "    const view = s.view || p.view || 'board';",
    "    const go = typeof p.go === 'function' ? p.go : null;\n"
    "    const seq = p.seq === undefined || p.seq === null ? '' : String(p.seq);\n"
    "    const view = s.view && s.seq === seq ? s.view : p.view || 'board';\n"
    "    const open = v => () => this.setState({ view: v, seq });",
)

# 5. Every move between views keeps the seq it was made under.
sub(
    "    const openCard = id => () => this.setState({ view: id === 'tideline' ? 'manual' : 'detail', card: id });",
    "    const openCard = id => () => this.setState({ view: id === 'tideline' ? 'manual' : 'detail', card: id, seq });",
)
sub("open: () => this.setState({ view: 'docs' }) },",
    "open: open('docs') },")
sub("open: () => this.setState({ view: 'docs' }) }",
    "open: open('docs') }")
sub(
    "      goQ: () => this.setState({ view: 'questions' }), goBoard: () => this.setState({ view: 'board' }),\n"
    "      goAddApp: () => this.setState({ view: 'addapp' }),",
    "      goQ: open('questions'), goBoard: open('board'), goAddApp: open('addapp'),",
)

# 6. The sidebar rows, and the Casey bubble the Shell draws for every screen.
sub(
    "      bg: i === 1 ? T.navSel : 'transparent', sh: i === 1 ? T.navSh : 'none',"
    " fw: i === 1 ? 700 : 500, fg: i === 1 ? T.accText : T.ink2\n    }));",
    "      bg: i === 1 ? T.navSel : 'transparent', sh: i === 1 ? T.navSh : 'none',"
    " fw: i === 1 ? 700 : 500, fg: i === 1 ? T.accText : T.ink2,\n"
    "      go: () => go && go(NAVID[i])\n    }));",
)
sub(
    "      bubble: !narrow,",
    "      bubble: !narrow && !go,\n"
    "      goSettings: () => go && go('settings'), goUsage: () => go && go('usage'),\n"
    "      goDiscover: () => go && go('discover'), goFacts: () => go && go('factsNew'),\n"
    "      goFacts2: () => go && go('facts'), goMaster: () => go && go('master'),\n"
    "      goSent: () => go && go('sent'), goQueue: () => go && go('queue'),",
)
# 7. A card with a form open in Chrome opens the live view, not the card. The
# card's own next line says which 2 those are: one is being typed, one stopped
# at a CAPTCHA.
sub(
    "        open: openCard(cd.id)",
    "        open: go && (cd.next.indexOf('live view') >= 0 || cd.next.indexOf('Applying') === 0)\n"
    "          ? () => go('live') : openCard(cd.id)",
)

sub(
    "const SEGW = {",
    "const NAVID = ['discover', 'applications', 'referrals', 'resume', 'activity'];\n"
    "const SEGW = {",
)

open(path, "w", encoding="utf-8").write(src)
print(f"{n} hunks applied, {len(src)} bytes")
