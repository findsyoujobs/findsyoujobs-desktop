"""Patch the mockup's copy of CaseyScreen.dc.html so it sits inside the Shell.

The Shell hands it 5 props the canvas boards do not pass: `go`, which opens
another screen, `close`, which minimizes the panel, `seq`, which it bumps when
it opens a chat itself, `top`, which clears the Chrome banner, and the view the
chat opens on. Every face, chat row, chip and menu row becomes a click. The
canvas board drew a Shell behind the panel; in the mockup the Shell draws this
component, so that import goes, or the 2 would import each other for ever.
Run: python3 -I patch_casey.py <path-to-CaseyScreen.dc.html>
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


# 1. The Shell draws this panel in the mockup, so the panel draws no Shell.
sub(
    '\n<dc-import name="Shell" theme="{{ theme }}" state="populated" job="northwind"'
    ' casey="closed" chrome="false" search="false" narrow="{{ narrowStr }}"'
    ' hint-size="100%,800px"></dc-import>\n',
    "\n",
)

# 2. The Shell wraps the panel in a layer that lets clicks through, so the panel
# itself takes them back, and the banner pushes it down as it did in batch 1.
sub(
    '<div role="dialog" aria-label="Casey" style="position: absolute; top: 12px;'
    ' right: 12px; bottom: 12px; width: {{ panelW }}; display: flex;',
    '<div role="dialog" aria-label="Casey" style="position: absolute; top: {{ topPx }};'
    ' right: 12px; bottom: 12px; width: {{ panelW }}; display: flex;'
    ' pointer-events: auto;',
)

# 3. New chat, in the rail and in the list.
sub('<button aria-label="New chat" title="New chat" style="width: 40px;',
    '<button onClick="{{ newChat }}" aria-label="New chat" title="New chat"'
    ' style="width: 40px;')
sub('<button style="width: 100%; display: flex; align-items: center;'
    ' justify-content: center; gap: 6px; height: 34px;',
    '<button onClick="{{ newChat }}" style="width: 100%; display: flex;'
    ' align-items: center; justify-content: center; gap: 6px; height: 34px;')

# 4. Every face in the 68 px rail opens its chat.
sub(
    '<button title="{{ th.tip }}" aria-label="{{ th.tip }}" style="border: 0;'
    ' background: transparent; padding: 0; cursor: pointer; flex: none; display: grid;'
    ' place-items: center">',
    '<button onClick="{{ th.pick }}" title="{{ th.tip }}" aria-label="{{ th.tip }}"'
    ' style="border: 0; background: transparent; padding: 0; cursor: pointer;'
    ' flex: none; display: grid; place-items: center">',
)
sub(
    '<button title="{{ th.tip }}" aria-label="{{ th.tip }}" style="border: 0;'
    ' background: transparent; padding: 0; cursor: pointer; flex: none; display: grid;'
    ' place-items: center; opacity: .75">',
    '<button onClick="{{ th.pick }}" title="{{ th.tip }}" aria-label="{{ th.tip }}"'
    ' style="border: 0; background: transparent; padding: 0; cursor: pointer;'
    ' flex: none; display: grid; place-items: center; opacity: .75">',
)

# 5. Every row in the 216 px list opens its chat, older rows included.
sub(
    '<button title="{{ r.tip }}" aria-label="{{ r.tip }}" aria-current="{{ r.on }}"'
    ' style="display: flex; align-items: flex-start;',
    '<button onClick="{{ r.pick }}" title="{{ r.tip }}" aria-label="{{ r.tip }}"'
    ' aria-current="{{ r.on }}" style="display: flex; align-items: flex-start;',
)
sub(
    '<button title="{{ o.tip }}" aria-label="{{ o.tip }}" style="display: flex;'
    ' align-items: center; gap: 9px; padding: 7px 8px;',
    '<button onClick="{{ o.pick }}" title="{{ o.tip }}" aria-label="{{ o.tip }}"'
    ' style="display: flex; align-items: center; gap: 9px; padding: 7px 8px;',
)

# 6. Expand, Minimize, and the button that collapses the list back to the rail.
sub('<button aria-label="{{ expandLabel }}" title="{{ expandLabel }}"',
    '<button onClick="{{ toggleBig }}" aria-label="{{ expandLabel }}"'
    ' title="{{ expandLabel }}"')
sub('<button aria-label="Minimize Casey" title="Minimize"',
    '<button onClick="{{ minimize }}" aria-label="Minimize Casey" title="Minimize"')
sub('<button aria-label="Collapse the chat list" title="Collapse the list"',
    '<button onClick="{{ collapseList }}" aria-label="Collapse the chat list"'
    ' title="Collapse the list"')

# 7. The buttons on a Needs you card and on an error card.
sub(
    '<button style="display: flex; align-items: center; gap: 6px; height: 34px;'
    ' padding: 0 14px;',
    '<button onClick="{{ bt.go }}" style="display: flex; align-items: center;'
    ' gap: 6px; height: 34px; padding: 0 14px;',
)

# 8. The chips Casey offers, and the 2 menus on the composer.
sub('<button style="height: 28px; padding: 0 11px; border: 0; border-radius: 999px;',
    '<button onClick="{{ a.go }}" style="height: 28px; padding: 0 11px; border: 0;'
    ' border-radius: 999px;')
sub('<button role="menuitemradio" aria-checked="{{ ar.on }}"',
    '<button onClick="{{ ar.pick }}" role="menuitemradio" aria-checked="{{ ar.on }}"')
sub('<button role="menuitemradio" aria-checked="{{ md.on }}"',
    '<button onClick="{{ md.pick }}" role="menuitemradio" aria-checked="{{ md.on }}"')

# 9. Where the open chat comes from. `seq` changes when the Shell opens a chat
# itself, so Ask Casey on a job always lands on the chat about that job.
sub(
    "    const view = s.view || p.view || 'work';\n"
    "    const panel = narrow ? 'rail' : (p.panel || 'rail');",
    "    const go = typeof p.go === 'function' ? p.go : null;\n"
    "    const closePanel = typeof p.close === 'function' ? p.close : null;\n"
    "    const seq = p.seq === undefined || p.seq === null ? '' : String(p.seq);\n"
    "    const mine = s.seq === seq;\n"
    "    const view = mine && s.view ? s.view : p.view || 'work';\n"
    "    const basePanel = p.panel || 'rail';\n"
    "    const panel = narrow ? 'rail' : (mine && s.panel ? s.panel : basePanel);\n"
    "    const open = v => () => this.setState("
    "{ view: v, seq, autoOpen: false, modelOpen: false });\n"
    "    const goTo = id => () => go && go(id);\n"
    "    const openModelMenu = () => this.setState({ modelOpen: true, autoOpen: false });",
)

# 10. A card button that has somewhere to go, and a chip that is a question the
# app answers on a screen of its own. Every other one stays inert.
sub(
    "      const btns = (b.btns || []).map(([t, pri]) => ({\n"
    "        t, bg: pri ? T.acc : T.panel, fg: pri ? '#FFFFFF' : T.ink,"
    " fw: pri ? 700 : 600, sh: pri ? 'none' : '0 0 0 1px ' + T.line\n"
    "      }));",
    "      const btns = (b.btns || []).map(([t, pri]) => ({\n"
    "        t, bg: pri ? T.acc : T.panel, fg: pri ? '#FFFFFF' : T.ink,"
    " fw: pri ? 700 : 600, sh: pri ? 'none' : '0 0 0 1px ' + T.line,\n"
    "        go: BTN[t] === 'model' ? openModelMenu"
    " : BTN[t] ? goTo(BTN[t]) : () => {}\n"
    "      }));",
)
sub(
    "        chips: (b.chips || []).map(t => ({ t }))",
    "        chips: (b.chips || []).map(t => "
    "({ t, go: CHIP[t] ? goTo(CHIP[t]) : () => {} }))",
)

# 11. The 4 faces in the rail, and the 4 rows in the list, are the same 4 chats.
sub(
    "    const threads = view === 'job'\n"
    "      ? [{ i: 9, state: 'open', tip: 'Forward Deployed Engineer at Northwind"
    " Robotics, open' }, { i: 5, state: 'working', tip: 'Today, working' },"
    " { i: 0, state: 'unread', tip: 'Referral asks, 1 unread' },"
    " { i: 7, state: 'idle', tip: 'Resume edits' }]\n"
    "      : [{ i: HEAD[view].i, state: 'open', tip: HEAD[view].title + ', open' },"
    " { i: 9, state: 'idle', tip: 'Forward Deployed Engineer at Northwind Robotics' },"
    " { i: 0, state: 'unread', tip: 'Referral asks, 1 unread' },"
    " { i: 7, state: 'idle', tip: 'Resume edits' }];",
    "    const face = th => Object.assign({}, th, { pick: open(th.to) });\n"
    "    const threads = (view === 'job'\n"
    "      ? [{ i: 9, state: 'open', tip: 'Forward Deployed Engineer at Northwind"
    " Robotics, open', to: 'job' }, { i: 5, state: 'working', tip: 'Today, working',"
    " to: 'work' }, { i: 0, state: 'unread', tip: 'Referral asks, 1 unread',"
    " to: CHAT.ref }, { i: 7, state: 'idle', tip: 'Resume edits', to: CHAT.res }]\n"
    "      : [{ i: HEAD[view].i, state: 'open', tip: HEAD[view].title + ', open',"
    " to: view }, { i: 9, state: 'idle', tip: 'Forward Deployed Engineer at Northwind"
    " Robotics', to: 'job' }, { i: 0, state: 'unread',"
    " tip: 'Referral asks, 1 unread', to: CHAT.ref },"
    " { i: 7, state: 'idle', tip: 'Resume edits', to: CHAT.res }]).map(face);",
)
sub(
    "        i, t, time, sub, state: on ? 'open' : st, on: on ? 'true' : 'false',",
    "        i, t, time, sub, state: on ? 'open' : st, on: on ? 'true' : 'false',\n"
    "        pick: open(CHAT[id] || 'work'),",
)

# 12. The 3 chats older than 2 days, in the rail and in the list.
sub(
    "    const oldRows = [\n"
    "      { i: 3, t: 'Berlin search', time: 'Dec 11', tip: 'Berlin search, Dec 11' },\n"
    "      { i: 11, t: 'Pay in Sydney', time: 'Dec 10', tip: 'Pay in Sydney, Dec 10' },\n"
    "      { i: 2, t: 'Why did Marlow score 71', time: 'Dec 9',"
    " tip: 'Why did Marlow score 71, Dec 9' }\n"
    "    ];",
    "    const oldRows = [\n"
    "      { i: 3, t: 'Berlin search', time: 'Dec 11', tip: 'Berlin search, Dec 11',"
    " to: OLD[0] },\n"
    "      { i: 11, t: 'Pay in Sydney', time: 'Dec 10', tip: 'Pay in Sydney, Dec 10',"
    " to: OLD[1] },\n"
    "      { i: 2, t: 'Why did Marlow score 71', time: 'Dec 9',"
    " tip: 'Why did Marlow score 71, Dec 9', to: OLD[2] }\n"
    "    ].map(face);\n"
    "    const olderRail = [{ i: 3, state: 'idle', tip: 'Berlin search, Dec 11',"
    " to: OLD[0] }, { i: 11, state: 'idle', tip: 'Pay in Sydney, Dec 10', to: OLD[1] },"
    " { i: 2, state: 'idle', tip: 'Why did Marlow score 71, Dec 9', to: OLD[2] }]"
    ".map(face);",
)
sub(
    "      threads, older: [{ i: 3, state: 'idle', tip: 'Berlin search, Dec 11' },"
    " { i: 11, state: 'idle', tip: 'Pay in Sydney, Dec 10' },"
    " { i: 2, state: 'idle', tip: 'Why did Marlow score 71, Dec 9' }],",
    "      threads, older: olderRail,",
)

# 13. The 2 menus pick a value and close, so the chip always reads the new one.
sub(
    "      return { on, t, s: sub, bg: on ? T.accSoft : 'transparent',",
    "      return { on, t, s: sub, pick: () => this.setState("
    "{ autoLevel: k, autoOpen: false }), bg: on ? T.accSoft : 'transparent',",
)
sub(
    "models: (r.models || []).map(m => ({ t: m.t, s: m.s, on: m.on,",
    "models: (r.models || []).map(m => ({ t: m.t, s: m.s, on: m.on,"
    " pick: () => this.setState({ model: m.id, modelOpen: false }),",
)

# 14. Expand widens the panel over the same screen, the list collapses to the
# rail, Minimize hands the window back to the Shell, and the banner sets the top.
sub(
    "      showExpand: !narrow, expandIcon: big ? 'minus' : 'expand',",
    "      view, panel, topPx: p.top || '12px',\n"
    "      newChat: open('new'),\n"
    "      toggleBig: () => this.setState("
    "{ panel: big ? 'rail' : 'big', seq, autoOpen: false, modelOpen: false }),\n"
    "      collapseList: () => this.setState({ panel: 'rail', seq }),\n"
    "      minimize: () => closePanel && closePanel(),\n"
    "      showExpand: !narrow, expandIcon: big ? 'minus' : 'expand',",
)

# 15. The tables the hunks above read. CHAT and OLD say which chat each face
# opens: batch 6 drew 11 chats, and the rail has 7 faces.
sub(
    "const TONE = {",
    "const CHAT = { today: 'work', job: 'job', ref: 'needs', res: 'rule' };\n"
    "const OLD = ['working', 'failed', 'nomodel'];\n"
    "const BTN = { 'Open the live view': 'live', 'Paste a new key': 'settings',\n"
    "  'Open Settings, AI providers': 'settings', 'Pick a model': 'model',\n"
    "  'Use Claude Max instead': 'model' };\n"
    "const CHIP = { 'Who can refer me?': 'referrals',\n"
    "  'Find backend jobs in Bengaluru': 'discover',\n"
    "  'What did this week cost?': 'usage' };\n"
    "const TONE = {",
)

open(path, "w", encoding="utf-8").write(src)
print(f"{n} hunks applied, {len(src)} bytes")
