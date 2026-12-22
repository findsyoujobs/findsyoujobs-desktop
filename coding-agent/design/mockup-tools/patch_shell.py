"""Patch the mockup's copy of Shell.dc.html so the sidebar navigates.

Every hunk is additive, with 1 exception: the chat batch 1 drew inside the panel
goes, and CaseyScreen, which batch 6 drew, takes its place. Keeping both would
leave 2 Caseys in 1 app with different looks.
Run: python3 -I patch_shell.py <path-to-Shell.dc.html>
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


def cut(start, end, new, must):
    """Replace everything from `start` to the end of `end`, once."""
    global src, n
    for text in (start, end):
        assert src.count(text) == 1, f"hunk {n + 1}: {src.count(text)} of {text[:50]!r}"
    i, j = src.index(start), src.index(end) + len(end)
    assert i < j, f"hunk {n + 1}: {end[:40]!r} comes before {start[:40]!r}"
    for text in must:
        assert text in src[i:j], f"hunk {n + 1}: the cut misses {text[:50]!r}"
    src = src[:i] + new + src[j:]
    n += 1


# 1. The 5 sidebar screens become clickable.
sub(
    '<button title="{{ n.label }}" aria-label="{{ n.label }}" style="display: flex;'
    ' align-items: center; justify-content: {{ navJc }}',
    '<button onClick="{{ n.go }}" title="{{ n.label }}" aria-label="{{ n.label }}"'
    ' style="display: flex; align-items: center; justify-content: {{ navJc }}',
)

# 2. Settings and Usage, at the foot of the sidebar.
sub('<button title="Settings" aria-label="Settings"',
    '<button onClick="{{ goSettings }}" title="Settings" aria-label="Settings"')
sub('<button title="Usage" aria-label="Usage: $4.12 this week"',
    '<button onClick="{{ goUsage }}" title="Usage" aria-label="Usage: $4.12 this week"')

# 3. The content column holds Discover on the Discover screen only.
sub(
    '<div style="display: flex; flex-direction: column; min-width: 0; min-height: 0">\n'
    '\n<sc-if value="{{ showBanner }}">',
    '<div style="display: flex; flex-direction: column; min-width: 0; min-height: 0">\n'
    '\n<sc-if value="{{ isDiscover }}" hint-placeholder-val="{{ true }}">\n'
    '\n<sc-if value="{{ showBanner }}">',
)

# 4. Every other screen covers the window with the screen that drew it:
# Applications from batch 3, the 4 screens of batch 4, Referrals from batch 5,
# Usage, Activity, Risk and Sends from batch 7, and Settings, My resume and
# Applicant details from batch 8. No screen is left undrawn.
PLACEHOLDER = """</section>
</div>
</sc-if>
</div>

<sc-if value="{{ isApps }}">
<div style="position: absolute; inset: 0; background: {{ T.bg }}">
<dc-import name="AppsScreen" theme="{{ appsTheme }}" view="{{ appsView }}" state="{{ appsState }}" seq="{{ appsSeq }}" narrow="{{ narrow }}" go="{{ appsGo }}" hint-size="100%,800px"></dc-import>
</div>
</sc-if>

<sc-if value="{{ isApply }}">
<div style="position: absolute; inset: 0; background: {{ T.bg }}">
<dc-import name="ApplyScreen" theme="{{ appsTheme }}" view="{{ applyView }}" state="{{ applyState }}" narrow="{{ narrow }}" go="{{ appsGo }}" hint-size="100%,800px"></dc-import>
</div>
</sc-if>

<sc-if value="{{ isRef }}">
<div style="position: absolute; inset: 0; background: {{ T.bg }}">
<dc-import name="RefScreen" theme="{{ appsTheme }}" state="{{ refState }}" job="{{ refJob }}" seq="{{ appsSeq }}" narrow="{{ narrow }}" go="{{ appsGo }}" hint-size="100%,800px"></dc-import>
</div>
</sc-if>

<sc-if value="{{ isUsage }}">
<div style="position: absolute; inset: 0; background: {{ T.bg }}">
<dc-import name="UsageScreen" theme="{{ appsTheme }}" view="{{ usageView }}" seq="{{ appsSeq }}" narrow="{{ narrow }}" go="{{ appsGo }}" hint-size="100%,800px"></dc-import>
</div>
</sc-if>

<sc-if value="{{ isSet }}">
<div style="position: absolute; inset: 0; background: {{ T.bg }}">
<dc-import name="SetScreen" theme="{{ appsTheme }}" view="{{ setView }}" seq="{{ appsSeq }}" narrow="{{ narrow }}" go="{{ appsGo }}" hint-size="100%,800px"></dc-import>
</div>
</sc-if>

<sc-if value="{{ caseyClosed }}">"""
sub('</section>\n</div>\n</div>\n\n<sc-if value="{{ caseyClosed }}">', PLACEHOLDER)

# 5. The screen is a tweak, so the maintainer can open any one from the panel.
sub(
    '"default":"none","tsType":"string"}}\'>',
    '"default":"none","tsType":"string"},'
    '"screen":{"editor":"enum","options":["discover","applications","live","sent",'
    '"queue","accounts","reveal","referrals","resume","master","activity","usage",'
    '"risk","sends","settings","setref","setprivacy","facts","factsNew"],'
    '"default":"discover","tsType":"string"}}\'>',
)

# 6. What the Shell's own state means to each screen it covers the window with.
# Activity has no error board of its own: the run whose step log has been pruned
# is the error a reader can reach, so the error state opens that run. REFJOB is
# the 4 jobs Referrals drew a group for: their referral step opens it. A screen
# in SET_ST is a section of SetScreen, so `facts` and `factsNew` are the same
# table read 2 ways: `factsNew` is the answer just corrected in Questions to
# answer, waiting to be saved.
sub(
    "const STEP = ['Found', 'Scored', 'Resume', 'Referral', 'Apply'];",
    """const STEP = ['Found', 'Scored', 'Resume', 'Referral', 'Apply'];
const APPS_ST = { populated: 'default', empty: 'empty', loading: 'loading', error: 'error' };
const APPLY_VIEW = { live: 'live', sent: 'live', queue: 'queue', accounts: 'accounts', reveal: 'accounts' };
const APPLY_ST = {
  live: { populated: 'watching', empty: 'empty', loading: 'loading', error: 'blocked' },
  sent: { populated: 'sent', empty: 'empty', loading: 'loading', error: 'blocked' },
  queue: { populated: 'watching', empty: 'empty', loading: 'loading', error: 'blocked' },
  accounts: { populated: 'watching', empty: 'accempty', loading: 'watching', error: 'accerror' },
  reveal: { populated: 'reveal', empty: 'accempty', loading: 'watching', error: 'accerror' }
};
const REF_ST = { populated: 'default', empty: 'empty', loading: 'loading', error: 'signedout' };
const USAGE_ST = {
  usage: { populated: 'usage', empty: 'usageEmpty', loading: 'usageLoading', error: 'usageError' },
  activity: { populated: 'runs', empty: 'runsEmpty', loading: 'runsLoading', error: 'runNoLog' },
  risk: { populated: 'risk', empty: 'riskEmpty', loading: 'riskLoading', error: 'riskError' },
  sends: { populated: 'sends', empty: 'sendsEmpty', loading: 'sendsLoading', error: 'sendsError' }
};
const SET_ST = {
  settings: { populated: 'general', empty: 'general', loading: 'loading', error: 'modelsBad' },
  setref: { populated: 'referrals', empty: 'referrals', loading: 'loading', error: 'modelsBad' },
  setprivacy: { populated: 'privacy', empty: 'privacy', loading: 'loading', error: 'modelsBad' },
  resume: { populated: 'profile', empty: 'profileEmpty', loading: 'profileLoading', error: 'masterError' },
  master: { populated: 'master', empty: 'profileEmpty', loading: 'profileLoading', error: 'masterError' },
  facts: { populated: 'facts', empty: 'factsEmpty', loading: 'loading', error: 'factsError' },
  factsNew: { populated: 'factsNew', empty: 'factsEmpty', loading: 'loading', error: 'factsError' }
};
const REFJOB = { northwind: 1, halcyon: 1, lumen: 1, oakridge: 1 };""",
)

# 7. The sidebar keeps the open screen, and each row opens its own.
sub(
    """    const nav = [['Discover', 'search', String(JOBS.filter(j => j.st !== 'trashed').length)], ['Applications', 'briefcase', '5'], ['Referrals', 'people', '3'], ['My resume', 'doc', ''], ['Activity', 'activity', '']].map(([label, icon, count], i) => ({
      label, icon, count: pop ? count : '', bg: i === 0 ? T.navSel : 'transparent', sh: i === 0 ? T.navSh : 'none', fw: i === 0 ? 700 : 500, fg: i === 0 ? T.accText : T.ink2
    }));""",
    """    const nav = [['Discover', 'search', String(JOBS.filter(j => j.st !== 'trashed').length), 'discover'], ['Applications', 'briefcase', '5', 'applications'], ['Referrals', 'people', '3', 'referrals'], ['My resume', 'doc', '', 'resume'], ['Activity', 'activity', '', 'activity']].map(([label, icon, count, id]) => {
      const on = id === screen;
      return { label, icon, count: pop ? count : '', bg: on ? T.navSel : 'transparent', sh: on ? T.navSh : 'none', fw: on ? 700 : 500, fg: on ? T.accText : T.ink2, go: goTo(id) };
    });""",
)

# 8. The open screen lives in state, so a click changes it and nothing else.
sub(
    "    const apOn = s.ap !== undefined ? s.ap : true;",
    """    const apOn = s.ap !== undefined ? s.ap : true;
    const screen = s.screen || p.screen || 'discover';
    const appsSeq = s.appsSeq || 0;
    const goTo = id => () => this.setState({ screen: id, appsView: 'board', appsSeq: appsSeq + 1, refJob: '' });
    const goRef = id => () => this.setState({ screen: 'referrals', appsView: 'board', appsSeq: appsSeq + 1, refJob: id });""",
)

# 9. Batch 6 draws the panel now. The chat batch 1 drew, its faces, its work log
# and its composer all go, and CaseyScreen covers the window instead. The layer
# it sits in lets clicks through, so the screen behind it still works.
PANEL = """<sc-if value="{{ caseyOpen }}" hint-placeholder-val="{{ true }}">
<div style="position: absolute; inset: 0; pointer-events: none; z-index: 6">
<dc-import name="CaseyScreen" theme="{{ appsTheme }}" view="{{ caseyView }}" panel="{{ caseyPanel }}" narrow="{{ narrow }}" top="{{ caseyTop }}" seq="{{ caseySeq }}" go="{{ caseyGo }}" close="{{ toggleCasey }}" hint-size="100%,800px"></dc-import>
</div>
</sc-if>
"""
cut(
    '<sc-if value="{{ caseyOpen }}" hint-placeholder-val="{{ true }}">\n'
    '<div role="dialog" aria-label="Casey"',
    "</sc-if>\n\n</div>\n</div>\n</x-dc>",
    PANEL + "\n</div>\n</div>\n</x-dc>",
    [
        "Why is the Halcyon application stuck?",
        "{{ jobAsks }}",
        "{{ caseySees }}",
        'aria-label="Send"',
    ],
)

# 10. The Needs you action on a held application opens the live view. The
# canvas Shell does this itself now, through its own `screen` state.

# 11. The values the new markup reads.
sub(
    "      nav, apDot: apOn ? T.good : T.mute,",
    "      screen, isDiscover: screen === 'discover', isApps: screen === 'applications',\n"
    "      isApply: !!APPLY_VIEW[screen], isRef: screen === 'referrals',\n"
    "      refState: REF_ST[st] || 'default', refJob: s.refJob || '',\n"
    "      isUsage: !!USAGE_ST[screen],\n"
    "      usageView: (USAGE_ST[screen] || USAGE_ST.usage)[st] || 'usage',\n"
    "      isSet: !!SET_ST[screen],\n"
    "      setView: (SET_ST[screen] || SET_ST.settings)[st] || 'general',\n"
    "      applyView: APPLY_VIEW[screen] || 'live',\n"
    "      applyState: (APPLY_ST[screen] || APPLY_ST.live)[st] || 'watching',\n"
    "      goSettings: goTo('settings'), goUsage: goTo('usage'),\n"
    "      appsTheme: theme, appsState: APPS_ST[st] || 'default',\n"
    "      appsView: s.appsView || 'board', appsSeq: String(appsSeq),\n"
    "      appsGo: id => this.setState({ screen: id, appsView: 'board', appsSeq: appsSeq + 1 }),\n"
    "      goAddJob: () => this.setState({ screen: 'applications', appsView: 'addjob', appsSeq: appsSeq + 1 }),\n"
    "      nav, apDot: apOn ? T.good : T.mute,",
)

# 11b. The chat, the faces and the work log batch 1 drew lived in these values.
# CaseyScreen holds all 3 now, so the Shell hands it the chat to open and a way
# out, and the batch 1 data goes with the markup that read it.
CASEY = """      caseyView: caseyJob ? 'job' : 'work',
      caseyPanel: caseyJob ? 'list' : 'rail',
      caseySeq: String(caseySeq),
      caseyGo: id => this.setState({ screen: id, appsView: 'board', appsSeq: appsSeq + 1, refJob: id === 'referrals' ? 'northwind' : s.refJob || '' })
    };"""
cut(
    "      caseyToday: !caseyJob, caseyJob,",
    "log2Steps: [{ i: 'db', t: 'Added a fact: notice period' },"
    " { i: 'refresh', t: 'Resumed the run: Apply to Halcyon Labs' }]\n"
    "    };",
    CASEY,
    ["jobAsks", "log1Steps", "threads:", "caseySees"],
)
sub(
    "    const caseyJob = caseyMode === 'job';",
    "    const caseyJob = caseyMode === 'job';\n"
    "    const caseySeq = s.caseySeq || 0;\n"
    "    const openCasey = () => this.setState({ casey: true, caseySeq: caseySeq + 1 });",
)
# The 2 work logs batch 1 drew went with the chat, and so did the fold over its
# older faces, which CaseyScreen draws itself. Their state goes with them.
sub(
    "    const log1 = s.log1 !== undefined ? s.log1 : true;\n"
    "    const log2 = s.log2 !== undefined ? s.log2 : false;\n"
    "    const olderOpen = s.olderOpen !== undefined ? s.olderOpen"
    " : flag(p.older, false);\n",
    "",
)
sub(
    "askCasey: () => this.setState({ casey: true, caseyMode: 'job' }),",
    "askCasey: () => this.setState"
    "({ casey: true, caseyMode: 'job', caseySeq: caseySeq + 1 }),",
)

# 12. The 2 runs in the inbox with a form open in Chrome open the live view: the
# one being typed, and the one stopped at a CAPTCHA, which is the same run the
# Needs you card in Casey's chat opens. The other Working row is tailoring a
# resume, so it has no form to show and keeps opening the job.
sub(
    "working = [run('Halcyon Labs', 'Apply · page 4 of 5', 'refresh', T.accText, '',"
    " pickJob('halcyon')),",
    "working = [run('Halcyon Labs', 'Apply · page 4 of 5', 'refresh', T.accText, '',"
    " goTo('live')),",
)
sub(
    "needs = [run('Brightwave', 'Apply · image CAPTCHA', 'alert', T.warnInk, 'CAPTCHA',"
    " pickJob('brightwave'))];",
    "needs = [run('Brightwave', 'Apply · image CAPTCHA', 'alert', T.warnInk, 'CAPTCHA',"
    " goTo('live'))];",
)

# 13. A Done run has finished, so there is nothing live to watch. Every row in
# the Done group opens Activity, where each run is listed with who started it,
# how long it took, what it cost and how it ended.
sub(
    "    const grp = (label, rows, open, key, color) => ({ label, count: rows.length,"
    " rows, open, color,",
    "    const grp = (label, rows, open, key, color) => ({ label, count: rows.length,\n"
    "      rows: label === 'Done'"
    " ? rows.map(r => Object.assign({}, r, { go: goTo('activity') })) : rows,\n"
    "      open, color,",
)

# 14. The Referral step in the job detail opens that job's group in Referrals.
# The 8 jobs with no group drew no ask, so their step stays inert.
sub(
    '<li style="display: flex; flex-direction: column; gap: 6px; min-width: 0">'
    '<span style="height: 4px; border-radius: 2px; background: {{ st.bar }}"></span>'
    '<span style="font-size: 12.5px; font-weight: 700; color: {{ st.fg }}">{{ st.l }}</span>'
    '<span style="font-size: 11.5px; color: {{ T.mute }}; line-height: 1.4">{{ st.s }}</span>'
    '<sc-if value="{{ st.add }}"><button style="align-self: flex-start; padding: 0; border: 0; background: none; font: inherit; font-size: 11.5px; font-weight: 600; color: {{ T.accText }}; cursor: pointer">Add a referrer</button></sc-if></li>',
    '<li style="display: flex; flex-direction: column; min-width: 0">'
    '<button onClick="{{ st.go }}" title="{{ st.tip }}" style="display: flex;'
    ' flex-direction: column; gap: 6px; min-width: 0; border: 0; padding: 0;'
    ' background: transparent; font: inherit; color: inherit; text-align: left;'
    ' cursor: {{ st.cur }}">'
    '<span style="height: 4px; border-radius: 2px; background: {{ st.bar }}"></span>'
    '<span style="font-size: 12.5px; font-weight: 700; color: {{ st.fg }}">{{ st.l }}</span>'
    '<span style="font-size: 11.5px; color: {{ T.mute }}; line-height: 1.4">{{ st.s }}</span>'
    '</button><sc-if value="{{ st.add }}"><button onClick="{{ st.addRef }}" style="align-self: flex-start; padding: 0; border: 0; background: none; font: inherit; font-size: 11.5px; font-weight: 600; color: {{ T.accText }}; cursor: pointer">Add a referrer</button></sc-if></li>',
)
sub(
    "    const steps = j.steps.map(([state, sub], i) => ({ l: STEP[i], s: sub,"
    " bar: barOf[state], fg: fgOf[state], add: i === 3 && !['applied', 'closed', 'trashed'].includes(j.st) }));",
    "    const toRef = i => i === 3 && !!REFJOB[j.id];\n"
    "    const steps = j.steps.map(([state, sub], i) => ({ l: STEP[i], s: sub,"
    " bar: barOf[state], fg: fgOf[state], addRef: () => this.setState({ sheet: { k: 'ext', t: 'Add a referrer', b: 'A name, an email or phone, and the box They said I may use their name. With the box ticked, a form that asks Were you referred gets Yes and this name. Without it, the form gets No.' } }), add: i === 3 && !['applied', 'closed', 'trashed'].includes(j.st),\n"
    "      go: toRef(i) ? goRef(j.id) : () => {}, cur: toRef(i) ? 'pointer' : 'default',\n"
    "      tip: toRef(i) ? 'Open the referral asks for this job' : '' }));",
)

# 15. Every row the deep search finds opens the screen its group names. A chat
# is Casey's own, so that row opens the panel over whatever is behind it.
sub(
    '<sc-for list="{{ g.rows }}" as="r" hint-placeholder-count="2">\n'
    '<button style="display: flex; align-items: center; gap: 8px; padding: 4px 6px;',
    '<sc-for list="{{ g.rows }}" as="r" hint-placeholder-count="2">\n'
    '<button onClick="{{ r.go }}" style="display: flex; align-items: center; gap: 8px;'
    ' padding: 4px 6px;',
)
sub(
    "    ].map(([l, icon, n, rows]) => ({ l, icon, n, rows: rows.map(([t, sub], i) =>"
    " ({ t, s: sub, bg: l === 'Jobs' && i === 0 ? T.rowSel : 'transparent' })) }));",
    "    ].map(([l, icon, n, rows]) => ({ l, icon, n, rows: rows.map(([t, sub], i) =>"
    " ({ t, s: sub, bg: l === 'Jobs' && i === 0 ? T.rowSel : 'transparent',\n"
    "      go: l === 'Casey chats' ? openCasey : goTo(FINDTO[l]) })) }));",
)
sub(
    "const REFJOB = { northwind: 1, halcyon: 1, lumen: 1, oakridge: 1 };",
    "const REFJOB = { northwind: 1, halcyon: 1, lumen: 1, oakridge: 1 };\n"
    "const FINDTO = { Jobs: 'discover', Companies: 'discover', Applications:"
    " 'applications',\n"
    "  People: 'referrals', Documents: 'applications', Activity: 'activity' };",
)

# 16. Add a job, from the Discover header and from the first-scan screen.
sub(
    '<button aria-label="Add a job by link" title="Add a job by link"',
    '<button onClick="{{ goAddJob }}" aria-label="Add a job by link"'
    ' title="Add a job by link"',
)

# 17. The autopilot card opens the queue: the queue of every job autopilot will
# work. The pause button beside it keeps its own click.
sub("      openQueue: () => {},", "      openQueue: goTo('queue'),")

# 18. Apply with referral and Apply now both put the job in the queue, so the
# button they sit in reads "Queued for autopilot" from then on. Apply with referral waits
# up to 2 days for a referral reply and Apply now skips the wait, which is the
# same row in the queue either way.
sub(
    '<button title="{{ d.refTip }}" style="display: flex; align-items: center;'
    ' gap: 7px; height: 40px; padding: 0 18px;',
    '<button onClick="{{ d.refGo }}" title="{{ d.refTip }}" style="display: flex;'
    ' align-items: center; gap: 7px; height: 40px; padding: 0 18px;',
)
sub(
    '<button title="{{ d.nowTip }}" style="display: flex; align-items: center;'
    ' gap: 7px; height: 40px; padding: 0 16px;',
    '<button onClick="{{ d.nowGo }}" title="{{ d.nowTip }}" style="display: flex;'
    ' align-items: center; gap: 7px; height: 40px; padding: 0 16px;',
)
sub(
    "    const inWork = j.st === 'saved' || applied || (j.st === 'new' && j.s >= 75);",
    "    const queued = s.queued || {};\n"
    "    const queueJob = id => () => this.setState("
    "{ queued: Object.assign({}, queued, { [id]: 1 }) });\n"
    "    const inWork = j.st === 'saved' || applied || (j.st === 'new' && j.s >= 75)\n"
    "      || !!queued[j.id];",
)
sub(
    "      inWork, prog: `Autopilot \u00b7 ${prog[1]} \u00b7 step ${prog[0]} of 5`,",
    "      inWork, prog: `Autopilot \u00b7 ${prog[1]} \u00b7 step ${prog[0]} of 5`,\n"
    "      refGo: queueJob(j.id), nowGo: queueJob(j.id),",
)

open(path, "w", encoding="utf-8").write(src)
print(f"{n} hunks applied, {len(src)} bytes")
