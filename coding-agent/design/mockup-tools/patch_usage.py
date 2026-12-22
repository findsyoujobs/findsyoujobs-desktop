"""Patch the mockup's copy of UsageScreen.dc.html so it sits inside the Shell.

The Shell hands it 2 props the canvas boards do not pass: `go`, which opens
another screen, and `seq`, which the Shell bumps when it asks for a view itself,
so a tab the reader left open does not outlive the trip out and back. The screen
draws its own sidebar, so every row in it, Settings, Usage and the run inbox
call `go`. Every hunk is additive: nothing the canvas drew is removed or
restyled.
Run: python3 -I patch_usage.py <path-to-UsageScreen.dc.html>
"""
import sys

# The line the autopilot card's second row carries, kept word for word.
SCAN = 'Applies at 75+ \u00b7 next scan 15:00'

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

# 2. Settings, at the foot of the sidebar. Usage is already a click: hunk 6
# sends it through the Shell, so the sidebar and the window agree.
sub('<button title="Settings" aria-label="Settings"',
    '<button onClick="{{ goSettings }}" title="Settings" aria-label="Settings"')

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

# 3. Both runs in the inbox have a form open in Chrome: one is stopped at a
# picture puzzle, one was submitted and is waiting for its proof. Both open the
# live view, which is where a form in Chrome is watched.
sub('<button title="{{ r.tip }}" style="display: flex; align-items: center; gap: 8px;'
    ' padding: 6px;',
    '<button onClick="{{ r.go }}" title="{{ r.tip }}" style="display: flex;'
    ' align-items: center; gap: 8px; padding: 6px;')

# 3b. Risk names the back-off rule it follows, and that rule is a row in
# Settings, Referrals, which batch 8 draws.
sub(
    'cursor: pointer; flex: none">Change it</button>',
    'cursor: pointer; flex: none" onClick="{{ goSetRef }}">Change it</button>',
)

# 3c. The 1 button on an empty list, and the second button on a failure. Both
# name a Settings section or a screen for 3 of the views and nothing for the
# rest, so hunk 7 hands each view its own.
sub('font-weight: 700; cursor: pointer">{{ noneB }}</button>',
    'font-weight: 700; cursor: pointer" onClick="{{ noneGo }}">{{ noneB }}</button>')
sub('font-weight: 600; cursor: pointer">{{ deadB2 }}</button>',
    'font-weight: 600; cursor: pointer" onClick="{{ deadGo2 }}">{{ deadB2 }}</button>')

# 4. Where the open view comes from. `seq` changes when the Shell asks for a
# view, so Activity opens on its runs again after a trip to Usage and back.
sub(
    "    const view = s.view || this.props.view || 'usage';",
    "    const go = typeof this.props.go === 'function' ? this.props.go : null;\n"
    "    const seq = this.props.seq === undefined || this.props.seq === null\n"
    "      ? '' : String(this.props.seq);\n"
    "    const view = s.view && s.seq === seq ? s.view : this.props.view || 'usage';",
)

# 5. Every move inside the screen keeps the seq it was made under: the 3 spend
# buckets, the 3 Activity tabs, a row that opens the pane, and the pane's X.
sub(
    "      pick: () => this.setState({ bucket: k, view: 'usage' })",
    "      pick: () => this.setState({ bucket: k, view: 'usage', seq })",
)
sub(
    "      pick: () => this.setState({ view: k === 'runs' ? 'runs' : k })",
    "      pick: () => this.setState({ view: k === 'runs' ? 'runs' : k, seq })",
)
sub(
    "open: () => this.setState({ view: isSends ? 'sendsOpen' : 'run' }) };",
    "open: () => this.setState({ view: isSends ? 'sendsOpen' : 'run', seq }) };",
)
sub(
    "closePane: () => this.setState({ view: isSends ? 'sends' : 'runs' }),",
    "closePane: () => this.setState({ view: isSends ? 'sends' : 'runs', seq }),",
)

# 6. Where every call out of the screen goes. Usage goes through the Shell, not
# through this screen's own state, so the Shell knows which screen is open.
sub(
    "      goUsage: () => this.setState({ view: 'usage' }),",
    "      view, goUsage: () => go && go('usage'),"
    " goSettings: () => go && go('settings'),\n"
    "      goSetRef: () => go && go('setref'), goQueue: () => go && go('queue'),\n"
    "      noneGo: NONEGO[view] ? () => go && go(NONEGO[view]) : () => {},\n"
    "      deadGo2: DEADGO[view] ? () => go && go(DEADGO[view]) : () => {},",
)
sub(
    "      return { label, icon, count: wide ? count : '', cur: on ? 'page' : 'false',"
    " bg: on ? T.navSel : 'transparent', sh: on ? T.navSh : 'none',"
    " fw: on ? 700 : 500, fg: on ? T.accText : T.ink2 };",
    "      return { label, icon, count: wide ? count : '', cur: on ? 'page' : 'false',"
    " bg: on ? T.navSel : 'transparent', sh: on ? T.navSh : 'none',"
    " fw: on ? 700 : 500, fg: on ? T.accText : T.ink2,\n"
    "        go: () => go && go(NAVID[i]) };",
)
sub(
    "    const run = (t, sub, icon, ic, badge) => ({ t, s: sub, icon, ic,"
    " badge: badge || '', hasBadge: !!badge, tip: t + ': ' + sub });",
    "    const run = (t, sub, icon, ic, badge) => ({ t, s: sub, icon, ic,"
    " badge: badge || '', hasBadge: !!badge, tip: t + ': ' + sub,\n"
    "      go: () => go && go('live') });",
)
sub(
    "class Component extends DCLogic {",
    "const NAVID = ['discover', 'applications', 'referrals', 'resume', 'activity'];\n"
    "// See the caps is the risk group in Settings, Referrals. Scan now starts a run\n"
    "// and opens nothing, so the 2 views that offer it are not here.\n"
    "const NONEGO = { riskEmpty: 'setref', sendsEmpty: 'applications' };\n"
    "// Change the data folder is a row in Settings, Privacy and data, and Open the\n"
    "// risk setting is one in Settings, Referrals. Show the waiting action points at\n"
    "// the row below the failure, which is already on screen.\n"
    "const DEADGO = { usageError: 'setprivacy', riskError: 'setref' };\n"
    "class Component extends DCLogic {",
)

open(path, "w", encoding="utf-8").write(src)
print(f"{n} hunks applied, {len(src)} bytes")
