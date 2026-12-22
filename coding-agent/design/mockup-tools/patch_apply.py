"""Patch the mockup's copy of ApplyScreen.dc.html so it sits inside the Shell.

The Shell hands it 1 prop the canvas boards do not pass: `go`, which opens
another screen. Every board link the canvas drew becomes a call to `go`, so the
live view, Queue and Accounts move inside the window instead of loading a
board of their own. The canvas board draws Settings above Usage, so 1 hunk
swaps those 2 rows; every other hunk is additive.
Run: python3 -I patch_apply.py <path-to-ApplyScreen.dc.html>
"""
import sys

path = sys.argv[1]
src = open(path, encoding="utf-8").read()
n = 0


def sub(old, new, count=1):
    global src, n
    found = src.count(old)
    assert found == count, f"hunk {n + 1}: found {found} of {count} for {old[:70]!r}"
    src = src.replace(old, new)
    n += 1


def swap_lines(first, second):
    """Put the line that starts with `second` above the one that starts with `first`."""
    global src, n
    lines = src.split("\n")
    i = [k for k, line in enumerate(lines) if line.startswith(first)]
    j = [k for k, line in enumerate(lines) if line.startswith(second)]
    assert len(i) == 1 and len(j) == 1, f"hunk {n + 1}: {len(i)} and {len(j)} rows"
    assert j[0] == i[0] + 1, f"hunk {n + 1}: the 2 rows are not next to each other"
    lines[i[0]], lines[j[0]] = lines[j[0]], lines[i[0]]
    src = "\n".join(lines)
    n += 1


# 1. The 5 sidebar screens become clickable.
sub(
    '<button title="{{ n.label }}" aria-label="{{ n.label }}" aria-current="{{ n.cur }}"',
    '<button onClick="{{ n.go }}" title="{{ n.label }}" aria-label="{{ n.label }}"'
    ' aria-current="{{ n.cur }}"',
)

# 2. Settings and Usage, at the foot of the sidebar. Round 2 puts Usage first in
# every sidebar, and this canvas board is the only one that draws Settings
# first, so the 2 rows swap after they become clicks.
sub('<button title="Settings" aria-label="Settings"',
    '<button onClick="{{ goSettings }}" title="Settings" aria-label="Settings"')
sub('<button title="Usage" aria-label="Usage: $4.12 this week"',
    '<button onClick="{{ goUsage }}" title="Usage" aria-label="Usage: $4.12 this week"')
swap_lines('<button onClick="{{ goSettings }}" title="Settings"',
           '<button onClick="{{ goUsage }}" title="Usage"')

# 3. The autopilot card opens the queue, as it does in the Shell's own sidebar.
sub(
    '<a href="Queue.dc.html" title="Open the queue" style="flex: 1; min-width: 0;'
    ' display: flex; align-items: center; gap: 9px; color: inherit;'
    ' text-decoration: none">',
    '<button onClick="{{ goQueue }}" aria-label="Open the queue" title="Queue"'
    ' style="flex: 1; min-width: 0; display: flex; align-items: center; gap: 9px;'
    ' border: 0; padding: 0; background: transparent; font: inherit; color: inherit;'
    ' text-align: left; cursor: pointer">',
)
sub("\n</a>\n", "\n</button>\n")

# 4. A run in the inbox opens the live view. A scan and the mailbox have no
# form to show, so those rows stay inert.
sub('<button title="{{ r.tip }}" style="display: flex; align-items: center; gap: 8px;'
    ' padding: 6px;',
    '<button onClick="{{ r.go }}" title="{{ r.tip }}" style="display: flex;'
    ' align-items: center; gap: 8px; padding: 6px;')

# 5. The back link returns to Applications inside the same window.
sub(
    '<a href="Apps.dc.html" aria-label="Back to Applications" title="Back to Applications"'
    ' style="display: inline-flex; align-items: center; gap: 5px; height: 34px;'
    ' padding: 0 11px 0 8px; border-radius: 9px; background: {{ T.fill }};'
    ' color: {{ T.ink2 }}; font-size: 12.5px;',
    '<button onClick="{{ goApps }}" aria-label="Back to Applications"'
    ' title="Back to Applications" style="display: inline-flex; align-items: center;'
    ' gap: 5px; height: 34px; padding: 0 11px 0 8px; border: 0; border-radius: 9px;'
    ' background: {{ T.fill }}; color: {{ T.ink2 }}; font: inherit; cursor: pointer;'
    ' font-size: 12.5px;',
)
sub('hint-size="15px,15px"></dc-import>Applications</a>',
    'hint-size="15px,15px"></dc-import>Applications</button>')

# 6. The jobs Queue hold beyond the 3 tabs, from the tab strip, and the whole
# of the queue from the live view with no form open.
sub(
    '<a href="Queue.dc.html" style="display: inline-flex; align-items: center;'
    ' gap: 6px; height: 30px; padding: 0 11px; border-radius: 9px; font-size: 12.5px;'
    ' font-weight: 600; color: {{ T.ink3 }}; text-decoration: none;'
    ' flex: none">{{ moreTabs }}</a>',
    '<button onClick="{{ goQueue }}" style="display: inline-flex; align-items: center;'
    ' gap: 6px; height: 30px; padding: 0 11px; border: 0; border-radius: 9px;'
    ' background: transparent; font: inherit; font-size: 12.5px; font-weight: 600;'
    ' color: {{ T.ink3 }}; cursor: pointer; flex: none">{{ moreTabs }}</button>',
)
sub(
    '<a href="Queue.dc.html" style="display: inline-flex; align-items: center;'
    ' height: 36px; padding: 0 15px; border-radius: 9px; background: {{ T.acc }};'
    ' color: #FFFFFF; font-size: 13px; font-weight: 700;'
    ' text-decoration: none">Open the queue</a>',
    '<button onClick="{{ goQueue }}" style="display: inline-flex; align-items: center;'
    ' height: 36px; padding: 0 15px; border: 0; border-radius: 9px;'
    ' background: {{ T.acc }}; color: #FFFFFF; font: inherit; font-size: 13px;'
    ' font-weight: 700; cursor: pointer">Open the queue</button>',
)

# 7. Nothing is queued: the 1 button opens Discover, where a job is picked.
sub(
    '<a href="Discover.dc.html" style="display: inline-flex; align-items: center;'
    ' height: 36px; padding: 0 15px; border-radius: 9px; background: {{ T.acc }};'
    ' color: #FFFFFF; font-size: 13px; font-weight: 700;'
    ' text-decoration: none">Find jobs</a>',
    '<button onClick="{{ goDiscover }}" style="display: inline-flex; align-items: center;'
    ' height: 36px; padding: 0 15px; border: 0; border-radius: 9px;'
    ' background: {{ T.acc }}; color: #FFFFFF; font: inherit; font-size: 13px;'
    ' font-weight: 700; cursor: pointer">Find jobs</button>',
)

# 8. Accounts and codes, from the foot of the step log.
sub(
    '<a href="Accounts.dc.html" style="margin-left: auto; color: {{ T.accText }};'
    ' font-weight: 700; text-decoration: none; white-space: nowrap">Accounts and codes</a>',
    '<button onClick="{{ goAccounts }}" style="margin-left: auto; border: 0; padding: 0;'
    ' background: transparent; color: {{ T.accText }}; font: inherit; font-size: 11.5px;'
    ' font-weight: 700; cursor: pointer; white-space: nowrap">Accounts and codes</button>',
)

# 9. Watch, and Solve it, on a row of the queue open the live view.
sub(
    '<a href="{{ r.watchHref }}" style="display: inline-flex; align-items: center;'
    ' height: 28px; padding: 0 12px; border-radius: 8px; background: {{ r.watchBg }};'
    ' box-shadow: {{ r.watchSh }}; color: {{ r.watchFg }}; font-size: 12px;'
    ' font-weight: 700; text-decoration: none; white-space: nowrap;'
    ' flex: none">{{ r.watchLabel }}</a>',
    '<button onClick="{{ r.go }}" style="display: inline-flex; align-items: center;'
    ' height: 28px; padding: 0 12px; border: 0; border-radius: 8px;'
    ' background: {{ r.watchBg }}; box-shadow: {{ r.watchSh }}; color: {{ r.watchFg }};'
    ' font: inherit; font-size: 12px; font-weight: 700; cursor: pointer;'
    ' white-space: nowrap; flex: none">{{ r.watchLabel }}</button>',
)

# 10. Where every one of those calls goes.
sub(
    "    const view = p.view || 'live';",
    "    const go = typeof p.go === 'function' ? p.go : null;\n"
    "    const open = id => () => go && go(id);\n"
    "    const goLive = open('live');\n"
    "    const view = p.view || 'live';",
)
sub(
    "class Component extends DCLogic {",
    "const NAVID = ['discover', 'applications', 'referrals', 'resume', 'activity'];\n"
    "class Component extends DCLogic {",
)
sub(
    "      label, icon, count, cur: i === navOn ? 'page' : 'false',",
    "      label, icon, count, cur: i === navOn ? 'page' : 'false', go: () => go && go(NAVID[i]),",
)
sub(
    "    const run0 = (t, sub, icon, ic, badge, sel) => ({ t, s: sub, icon, ic,"
    " badge: badge || '', hasBadge: !!badge, tip: `${t}: ${sub}`,"
    " bg: sel ? T.navSel : 'transparent', sh: sel ? T.navSh : 'none', fg: sel ? T.accText : 'inherit', cur: sel ? 'page' : 'false' });",
    "    const run0 = (t, sub, icon, ic, badge, sel) => ({ t, s: sub, icon, ic,"
    " badge: badge || '', hasBadge: !!badge, tip: `${t}: ${sub}`,"
    " bg: sel ? T.navSel : 'transparent', sh: sel ? T.navSh : 'none', fg: sel ? T.accText : 'inherit', cur: sel ? 'page' : 'false',\n"
    "      go: t === 'Scan' || t === 'Mailbox' ? () => {} : goLive });",
)
# A row of the queue opens the form it names. `open` is the row's own fold inside
# qrow, so the live view comes from goLive, which is read from outside it.
sub(
    "        toggle: () => this.setState({ qOpen: open ? '' : o.id })",
    "        toggle: () => this.setState({ qOpen: open ? '' : o.id }), go: goLive",
)
# 11. The Shell draws Casey for every screen, so the embedded copy draws none.
sub(
    "      bubble: !narrow\n    };",
    "      bubble: !narrow && !go,\n"
    "      goQueue: open('queue'), goApps: open('applications'),\n"
    "      goDiscover: open('discover'), goSettings: open('settings'),\n"
    "      goUsage: open('usage'), goAccounts: open('accounts')\n    };",
)

# 12. Accounts reaches the Applying settings, where the mailbox is set up.
sub(
    "acts: [act('Settings, Applying', 'g')] }, noPill);",
    "acts: [act('Settings, Applying', 'g', '', open('settings'))] }, noPill);",
)

open(path, "w", encoding="utf-8").write(src)
print(f"{n} hunks applied, {len(src)} chars")
