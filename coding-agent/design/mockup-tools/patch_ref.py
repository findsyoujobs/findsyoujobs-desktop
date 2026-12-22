"""Patch the mockup's copy of RefScreen.dc.html so it sits inside the Shell.

The Shell hands it 3 props the canvas boards do not pass: `go`, which opens
another screen, `seq`, which it bumps on every move so the screen opens on
People again, and `job`, the job whose referral step you pressed, whose group
goes first. Every board link the canvas drew becomes a call to `go`. Every hunk
is additive: nothing the canvas drew is removed or restyled.
Run: python3 -I patch_ref.py <path-to-RefScreen.dc.html>
"""
import sys

# The line the card's second row carries, which the patch keeps word for word.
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

# 3. The run in the inbox that is typing a form opens the live view. Every other
# row is a referral ask, a scan or the LinkedIn warning, which have no form.
sub('<button title="{{ r.tip }}" style="display: flex; align-items: center; gap: 8px;'
    ' padding: 6px;',
    '<button onClick="{{ r.go }}" title="{{ r.tip }}" style="display: flex;'
    ' align-items: center; gap: 8px; padding: 6px;')

# 4. Nobody found yet: Apply with referral on a job starts the first ask, so
# the 1 button opens Discover.
sub('cursor: pointer">Open Discover</button>',
    'cursor: pointer" onClick="{{ goDiscover }}">Open Discover</button>')

# 5. The wait panel reaches the setting that sets the wait, which batch 8 drew
# in Settings, Referrals.
sub('cursor: pointer">Change the wait in Settings, Referrals</button>',
    'cursor: pointer" onClick="{{ goSetRef }}">Change the wait in Settings,'
    ' Referrals</button>')

# 5b. Apply now sends the application at once, so the window it opens is the
# live view, where the form is watched.
sub('font-weight: 700; cursor: pointer">Apply now</button>',
    'font-weight: 700; cursor: pointer" onClick="{{ goLiveNow }}">Apply now</button>')

# 5c. The invite and message caps are LinkedIn's own, and the row that says so
# is in Settings, Referrals.
sub('white-space: nowrap; flex: none">Where these limits come from</button>',
    'white-space: nowrap; flex: none" onClick="{{ goSetRef }}">Where these limits'
    ' come from</button>')

# 6. Casey's own chat about the job opens Referrals in the same window. The Shell
# bumps `seq` on the way, so the chat closes and People is what you land on.
sub(
    '<a href="Ref.dc.html" style="align-self: flex-start; display: inline-flex;'
    ' align-items: center; gap: 7px; height: 32px; padding: 0 13px; border-radius: 9px;'
    ' background: {{ T.accSoft }}; color: {{ T.accText }}; font-size: 13px;'
    ' font-weight: 700; text-decoration: none">',
    '<button onClick="{{ goRefs }}" style="align-self: flex-start; display: inline-flex;'
    ' align-items: center; gap: 7px; height: 32px; padding: 0 13px; border: 0;'
    ' border-radius: 9px; background: {{ T.accSoft }}; color: {{ T.accText }};'
    ' font: inherit; font-size: 13px; font-weight: 700; cursor: pointer">',
)
sub('hint-size="15px,15px"></dc-import>Open Referrals</a>',
    'hint-size="15px,15px"></dc-import>Open Referrals</button>')

# 7. Where the open view comes from. `seq` changes when the Shell opens a screen,
# so a landing always starts on People, and the ask dialog closes with it.
sub(
    "    const view = s.view || p.view || 'people';",
    "    const go = typeof p.go === 'function' ? p.go : null;\n"
    "    const goLive = () => go && go('live');\n"
    "    const job = p.job || '';\n"
    "    const seq = p.seq === undefined || p.seq === null ? '' : String(p.seq);\n"
    "    const view = s.view && s.seq === seq ? s.view : p.view || 'people';\n"
    "    const open = v => () => this.setState({ view: v, seq });",
)

# 8. The sidebar rows, and the row in the inbox that has a form to show.
sub(
    "      bg: i === 2 ? T.navSel : 'transparent', sh: i === 2 ? T.navSh : 'none',"
    " fw: i === 2 ? 700 : 500, fg: i === 2 ? T.accText : T.ink2\n    }));",
    "      bg: i === 2 ? T.navSel : 'transparent', sh: i === 2 ? T.navSh : 'none',"
    " fw: i === 2 ? 700 : 500, fg: i === 2 ? T.accText : T.ink2,\n"
    "      go: () => go && go(NAVID[i])\n    }));",
)
sub(
    "    const run = (t, sub, icon, ic, badge) => ({ t, s: sub, icon, ic,"
    " badge: badge || '', hasBadge: !!badge, tip: t + ': ' + sub });",
    "    const run = (t, sub, icon, ic, badge) => ({ t, s: sub, icon, ic,"
    " badge: badge || '', hasBadge: !!badge, tip: t + ': ' + sub,\n"
    "      go: t === 'Halcyon Labs' ? goLive : () => {} });",
)

# 9. The group of the job whose referral step you pressed goes first. The sort is
# stable, so every other group keeps the order the canvas drew.
sub(
    "    const groups = JOBS.map(j => {",
    "    const groups = JOBS.slice()\n"
    "      .sort((a, b) => (b.id === job ? 1 : 0) - (a.id === job ? 1 : 0))\n"
    "      .map(j => {",
)

# 10. Every move between views keeps the seq it was made under.
sub(
    "          hasRead: !!x.read, readLabel: x.read || '',"
    " open: () => this.setState({ view: 'ask', askId: x.ask || 'mira' })",
    "          hasRead: !!x.read, readLabel: x.read || '',"
    " open: () => this.setState({ view: 'ask', askId: x.ask || 'mira', seq })",
)
sub(
    "      hasRead: !!a.read, readLabel: a.read || '',"
    " open: () => this.setState({ view: 'ask', askId: a.ask || 'mira' }),",
    "      hasRead: !!a.read, readLabel: a.read || '',"
    " open: () => this.setState({ view: 'ask', askId: a.ask || 'mira', seq }),",
)
sub("pick: () => this.setState({ view: k }) };", "pick: open(k) };")
sub("closeAsk: () => this.setState({ view: 'people' }),", "closeAsk: open('people'),")

# 11. The Shell draws Casey for every screen, so the embedded copy draws no bubble.
sub(
    "      bubble: !narrow && !isCasey && !isAsk,",
    "      bubble: !narrow && !isCasey && !isAsk && !go,\n"
    "      goSettings: () => go && go('settings'), goUsage: () => go && go('usage'),\n"
    "      goQueue: () => go && go('queue'), goRefs: () => go && go('referrals'),\n"
    "      goDiscover: () => go && go('discover'),\n"
    "      goSetRef: () => go && go('setref'), goLiveNow: goLive,",
)

sub(
    "class Component extends DCLogic {",
    "const NAVID = ['discover', 'applications', 'referrals', 'resume', 'activity'];\n"
    "class Component extends DCLogic {",
)

# 12. The screen is a tweak, so the maintainer can open any group first.
sub(
    '"narrow":{"editor":"boolean","default":false,"tsType":"boolean"}}\'>',
    '"narrow":{"editor":"boolean","default":false,"tsType":"boolean"},'
    '"job":{"editor":"enum","options":["","northwind","halcyon","lumen","oakridge"],'
    '"default":"","tsType":"string"}}\'>',
)

open(path, "w", encoding="utf-8").write(src)
print(f"{n} hunks applied, {len(src)} bytes")
