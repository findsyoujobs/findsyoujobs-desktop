"""Patch the mockup's copy of SetScreen.dc.html so it sits inside the Shell.

The Shell hands it 2 props the canvas boards do not pass: `go`, which opens
another screen, and `seq`, which the Shell bumps when it asks for a view itself,
so a section the reader left open does not outlive the trip out and back. The
screen draws its own sidebar, so every row in it, Usage and the run inbox call
`go`, and every row button, found setting and empty-state button whose target
the canvas draws becomes a click. Every hunk is additive: nothing the canvas
drew is removed or restyled.
Run: python3 -I patch_set.py <path-to-SetScreen.dc.html>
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


# 1. Usage, at the foot of the window sidebar. The 5 screens above it and
# Settings are clicks the canvas already draws; hunks 9 to 11 send them out
# through the Shell instead of this screen's own state.
sub('<button title="Usage" aria-label="Usage: $4.12 this week"',
    '<button onClick="{{ goUsage }}" title="Usage" aria-label="Usage: $4.12 this week"')

# 1b. The autopilot card opens the queue. The canvas board draws it as a button
# already, so the hunk hands it the handler and nothing else.
sub('<button aria-label="Open the queue, 5 jobs" title="Queue"',
    '<button onClick="{{ goQueue }}" aria-label="Open the queue, 5 jobs"'
    ' title="Queue"')

# 2. Both runs in the inbox have a form open in Chrome: one is stopped at a
# picture puzzle, one was submitted and is waiting for its proof. Both open the
# live view, which is where a form in Chrome is watched.
sub('<button title="{{ r.tip }}" style="display: flex; align-items: center; gap: 8px;'
    ' padding: 6px;',
    '<button onClick="{{ r.go }}" title="{{ r.tip }}" style="display: flex;'
    ' align-items: center; gap: 8px; padding: 6px;')

# 3. The button on a settings row. Most of them have nothing drawn to open, so
# `b.go` is the do-nothing hunk 13 gives every button that names no screen.
sub(
    '<sc-if value="{{ r.hasBtns }}"><span style="display: inline-flex; gap: 7px;'
    ' flex: none"><sc-for list="{{ r.btns }}" as="b" hint-placeholder-count="2">'
    '<button style="height: 32px;',
    '<sc-if value="{{ r.hasBtns }}"><span style="display: inline-flex; gap: 7px;'
    ' flex: none"><sc-for list="{{ r.btns }}" as="b" hint-placeholder-count="2">'
    '<button onClick="{{ b.go }}" style="height: 32px;',
)

# 4. A setting Find a setting lists opens the section it is in.
sub(
    '<sc-for list="{{ found }}" as="f" hint-placeholder-count="4">\n'
    '<button style="display: flex; align-items: center; gap: 11px; padding: 11px 13px;',
    '<sc-for list="{{ found }}" as="f" hint-placeholder-count="4">\n'
    '<button onClick="{{ f.go }}" style="display: flex; align-items: center; gap: 11px;'
    ' padding: 11px 13px;',
)

# 5. The 1 button on an empty state.
sub(
    'cursor: pointer">{{ none.b }}</button>',
    'cursor: pointer" onClick="{{ none.go }}">{{ none.b }}</button>',
)

# 6. Where the open view comes from. `seq` changes when the Shell asks for a
# view, so Settings opens on General again after a trip to My resume and back.
sub(
    "    const view = s.view || p.view || 'general';",
    "    const go = typeof p.go === 'function' ? p.go : null;\n"
    "    const seq = p.seq === undefined || p.seq === null ? '' : String(p.seq);\n"
    "    const view = s.view && s.seq === seq ? s.view : p.view || 'general';\n"
    "    const setView = v => () => this.setState({ view: v, seq });\n"
    "    const out = id => () => go && go(id);",
)

# 7. Every move inside the screen keeps the seq it was made under: a section in
# the settings nav, the 2 My resume tabs, Edit on a job, Find a setting, and
# Keep my data on the delete dialog.
sub("hasDot: k === 'facts', dot: T.warnInk, go: () => this.setState({ view: k })",
    "hasDot: k === 'facts', dot: T.warnInk, go: () => this.setState({ view: k, seq })")
sub("pick: () => this.setState({ view: k }) };",
    "pick: () => this.setState({ view: k, seq }) };")
sub("edit: () => this.setState({ view: open ? 'profile' : 'profileEdit' }),",
    "edit: () => this.setState({ view: open ? 'profile' : 'profileEdit', seq }),")
sub("      goFind: () => this.setState({ view: 'find' }),",
    "      goFind: setView('find'),")
sub("      isDelete, closeDelete: () => this.setState({ view: 'privacy' }),",
    "      isDelete, closeDelete: setView('privacy'),")

# 8. The 5 sidebar screens. My resume is this screen too, so inside the Shell it
# goes through the Shell, which keeps the sidebar and the window in step.
sub(
    "fg: on ? T.accText : T.ink2, go: () => this.setState({ view: 'profile' }) };",
    "fg: on ? T.accText : T.ink2,\n"
    "        go: go ? () => go(NAVID[i]) : () => this.setState({ view: 'profile', seq }) };",
)
sub(
    "class Component extends DCLogic {",
    "const NAVID = ['discover', 'applications', 'referrals', 'resume', 'activity'];\n"
    "class Component extends DCLogic {",
)

# 9. Settings, at the foot of the sidebar, and Usage beside it.
sub(
    "      goSet: () => this.setState({ view: 'general' }),",
    "      goSet: go ? out('settings') : setView('general'),\n"
    "      goUsage: out('usage'), goQueue: out('queue'),",
)

# 10. A run in the inbox.
sub(
    "    const run = (t, sub, icon, ic, badge) => ({ t, s: sub, icon, ic,"
    " badge: badge || '', hasBadge: !!badge, tip: t + ': ' + sub });",
    "    const run = (t, sub, icon, ic, badge) => ({ t, s: sub, icon, ic,"
    " badge: badge || '', hasBadge: !!badge, tip: t + ': ' + sub,\n"
    "      go: out('live') });",
)

# 11. Every settings-row button carries where it goes, and nothing by default.
sub(
    "    const btn = (l, kind) => ({ l,",
    "    const btn = (l, kind, act) => ({ l, go: act || noop,",
)

# 12. The 8 row buttons whose target the canvas draws. Applicant details is a
# section of this screen, the rule opens in place, and Delete everything opens
# the dialog that asks you to type the word, so those 3 stay inside the screen.
# The other 5 are screens of their own.
sub("icon('doc', 'warn'), btns(btn('Open Applicant details', 'g')))",
    "icon('doc', 'warn'), btns(btn('Open Applicant details', 'g', setView('facts'))))")
sub(
    "            : row('Never apply to agencies', 'You told Casey today at 10:12."
    " It stopped the Kestrel Data application the same minute.',"
    " icon('db', 'acc'), btns(btn('Edit', 'g'), btn('Remove', 'g'))),",
    "            : row('Never apply to agencies', 'You told Casey today at 10:12."
    " It stopped the Kestrel Data application the same minute.',"
    " icon('db', 'acc'), btns(btn('Edit', 'g', setView('rules')), btn('Remove', 'g'))),",
)
sub("btns(btn('Open Accounts and codes', 'g'))",
    "btns(btn('Open Accounts and codes', 'g', out('accounts')))", 2)
sub("icon('lock'), btns(btn('Reveal a password', 'g')))",
    "icon('lock'), btns(btn('Reveal a password', 'g', out('reveal'))))")
sub("icon('mail'), btns(btn('See the 16', 'g')))",
    "icon('mail'), btns(btn('See the 16', 'g', out('accounts'))))")
sub("icon('activity'), btns(btn('Open Risk', 'g')))",
    "icon('activity'), btns(btn('Open Risk', 'g', out('risk'))))")
sub("icon('chart', 'acc'), btns(btn('Open Usage', 'g')))",
    "icon('chart', 'acc'), btns(btn('Open Usage', 'g', out('usage'))))")
sub("icon('trash', 'bad'), btns(btn('Delete everything', 'd')))",
    "icon('trash', 'bad'), btns(btn('Delete everything', 'd', setView('delete'))))")

# 13. Find a setting: 3 of the 4 are settings on this screen, and Sends is
# Activity's own tab.
sub(
    "      isFind, found: [\n"
    "        { t: 'Submit on autopilot', s: 'Applications go out under your name with"
    " no click', where: 'Applying', icon: 'briefcase' },\n"
    "        { t: 'Applications in 24 hours', s: 'At most 12', where: 'Applying',"
    " icon: 'briefcase' },\n"
    "        { t: 'Sends', s: 'Every action the app cannot take back, with the read that"
    " settled it', where: 'Activity', icon: 'upload' },\n"
    "        { t: 'The city on your documents', s: 'Your own city, Bengaluru',"
    " where: 'Applying', icon: 'pin' }\n"
    "      ],",
    "      isFind, found: [\n"
    "        { t: 'Submit on autopilot', s: 'Applications go out under your name with"
    " no click', where: 'Applying', icon: 'briefcase', go: setView('applying') },\n"
    "        { t: 'Applications in 24 hours', s: 'At most 12', where: 'Applying',"
    " icon: 'briefcase', go: setView('applying') },\n"
    "        { t: 'Sends', s: 'Every action the app cannot take back, with the read that"
    " settled it', where: 'Activity', icon: 'upload', go: out('sends') },\n"
    "        { t: 'The city on your documents', s: 'Your own city, Bengaluru',"
    " where: 'Applying', icon: 'pin', go: setView('applying') }\n"
    "      ],",
)

# 14. The empty states. No form has asked anything yet, so that one opens
# Applications, where a form is run from. The profile with no job is filled in
# place, and nothing is drawn to open for it.
sub(
    "      isNone, none: { t: NONE[0], b: NONE[1] },",
    "      isNone, none: { t: NONE[0], b: NONE[1],\n"
    "        go: NONE[1] === 'Open Applications' ? out('applications') : noop },",
)

open(path, "w", encoding="utf-8").write(src)
print(f"{n} hunks applied, {len(src)} bytes")
