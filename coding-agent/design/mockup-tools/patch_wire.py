"""Give every button in the mockup a click.

The canvas boards draw buttons that do nothing on a still picture. In the
mockup each of them now does what the app does: it opens a screen, changes the
state on screen, or opens a sheet that says what the app does there when no
screen for it exists yet. The queue rows move up, down, to the top and out.
Run after the other patches: python3 -I patch_wire.py <mockup/project>
"""
import os
import re
import sys

ROOT = sys.argv[1]

# What each button does, by its label (aria-label first, else its text). A key
# ending in * matches every label that starts with it. G opens a Shell screen
# or Shell action, SH a sheet, SET and TOG change local state, VIEW switches
# the screen's own view, P overrides a prop, HIDE hides the button's row.
COMMON = r"""
    'Pause autopilot': G('pause'), 'Runs:*': G('queue'), 'Open Casey': G('casey'),
    'Sign in to Gmail': G('signin:gmail'), 'Sign in to LinkedIn': G('signin:linkedin'),
    'Connect LinkedIn': G('signin:linkedin'), 'Show details': G('activity'), 'Dismiss': HIDE,
    'Add a referrer': SH('Add a referrer', 'A name, an email or phone, and the box They said I may use their name. With the box ticked, a form that asks Were you referred gets Yes and this name. Without it, the form gets No.'),
    'Open posting': G('posting'), 'Open the posting in your browser': G('posting'),
    'Copy': COPY, 'Copy as text': COPY, 'Copy as text instead': COPY, 'Copy the step log': COPY,
    'Open the application': G('applications'), 'See the files that went out': G('applications'),
    'See what went out': G('applications'), 'Find jobs like this one': G('discover'),
"""

ACT = {
    "ApplyScreen": r"""
    'Hand back': TOG('taken'), 'Take control': TOG('taken'), 'Solve it': SET({ taken: true }),
    'Try again now': SET({ st: 'watching', taken: false }), 'Watch': SET({ st: 'watching', taken: false }),
    'Start Chrome': SET({ st: 'watching', taken: false }), 'Read the page again': SET({ st: 'sent' }),
    'I know it went in': SET({ st: 'sent' }), 'Open the job': G('discover'), 'Add a solver key': G('settings'),
    'Stop this application': G('queue'),
    'Brightwave, Senior Backend Engineer': SET({ st: 'captcha', taken: false }),
    'Halcyon Labs, AI Engineer': SET({ st: 'watching', taken: false }),
""",
    "AppsScreen": r"""
    'Edit': G('facts'), 'Add job': VIEW('board'), 'Log it': VIEW('board'),
    'Resume: asha-raman-backend.pdf': VIEW('docs'), 'Add a cover letter': VIEW('docs'),
    'More: deleted applications, export': SH('More', 'A menu with 2 items. Deleted applications lists what you deleted in the last 30 days. Export saves every application as a CSV file.'),
    'More: move to Discover, archive, delete': SH('More', 'A menu with 3 items: Move to Discover, Archive and Delete.'),
    'Export PDF': SH('Export PDF', 'The app saves this document as a PDF in your Downloads folder.'),
    'Write it again': SH('Write it again', 'The app writes this document again from your master resume and the job text, then runs the same fact check.'),
    'Write one anyway': SH('Write a cover letter', 'The app writes a cover letter for this job and runs the fact check on it. It goes out only if the form has a cover letter field.'),
    'Stop': SH('Stop writing', 'The app stops writing. The document from before stays.'),
    'Newest first': e => { const el = e.currentTarget; el.firstChild.textContent = 'Oldest first'; },
    'Oldest first': e => { const el = e.currentTarget; el.firstChild.textContent = 'Newest first'; },
    'Open the mail': SH('Open the mail', 'The message opens in your mailbox in your browser.'),
    'Read it': SH('Read it', 'The message the app read opens in your mailbox in your browser.'),
""",
    "CaseyScreen": r"""
    'Apply anyway': G('live'), 'Autopilot': G('queue'), 'Set up': G('settings'), 'Choose': G('settings'),
    'Sign in': G('signin:linkedin'), 'Find backend jobs in Bengaluru': G('discover'), 'Edit': G('facts'),
    'Remove': HIDE,
    'Undo': SH('Undo', 'Casey puts back what it changed. The fact gets its old answer again.'),
    'Stop': SH('Stop Casey', 'Casey stops after the step it is on. What it already did stays.'),
    'Stop Casey': SH('Stop Casey', 'Casey stops after the step it is on. What it already did stays.'),
    'How to install': SH('How to install', 'Shows the 1 line to paste in Terminal. The app checks again by itself.'),
    'Send': SH('Send', 'Casey reads your message and answers in this chat. It can do anything the screens can.'),
    'More: rename, delete': SH('More', 'A menu with 2 items: Rename and Delete this chat.'),
""",
    "RefScreen": r"""
    'Autopilot': G('queue'), 'Sonnet 5.5': G('settings'), 'Expand Casey': G('casey'),
    'Minimize Casey': G('casey'), 'New chat': G('casey'), 'Send': G('casey'), 'Read replies': VIEW('asks'),
    'Never ask this person again': HIDE,
    'Open on LinkedIn': SH('Open on LinkedIn', 'Their profile opens in your browser.'),
    'Withdraw it in LinkedIn': SH('Withdraw it in LinkedIn', 'The invite opens in your browser. Only you can withdraw it there.'),
    'Stop this ask': SH('Stop this ask', 'The app sends no follow-up. The job applies after the wait, without a referral.'),
    'Stop': SH('Stop', 'Casey stops after the step it is on. What it already did stays.'),
    'Find 10 more people at*': SH('Find 10 more people', 'The app searches LinkedIn for 10 more people at this employer and lists them here. It asks nobody until you or autopilot do.'),
    'More: archived people, people you never want asked': SH('More', 'A menu with 2 items: Archived people, and People you never want asked.'),
    'Open the thread*': SH('The thread', 'The whole LinkedIn conversation with this person, oldest first.'),
""",
    "UsageScreen": r"""
    'Sign in': G('signin:linkedin'), 'Open Settings, Data': G('setprivacy'), 'See it': VIEW('run'),
    'Show them': VIEW('runsFiltered'), 'Clear filters': VIEW('runs'), 'Action': VIEW('runsFiltered'),
    'Who': VIEW('runsFiltered'), 'Cost': VIEW('runsFiltered'), 'How it ended': VIEW('runsFiltered'),
    'When': VIEW('runsFiltered'), 'Who started it': VIEW('runsFiltered'),
    'Read the page again': SH('Read the page again', 'The app opens the confirmation page again and reads it. The run settles as sent or not sent.'),
    'I know it went in': SH('I know it went in', 'The application moves to Applied, with you named as the proof.'),
    'Newer': SH('Newer', 'The next 50 runs, newer than these.'),
    'Older': SH('Older', 'The next 50 runs, older than these.'),
""",
    "SetScreen": r"""
    'Edit': VIEW('profileEdit'), 'Add a job': VIEW('profileEdit'), 'Add a bullet point': VIEW('profileEdit'),
    'Show them': G('facts'), 'Remove *': HIDE, 'Delete everything': VIEW('delete'),
    'Import a resume file': SH('Import a resume file', 'Pick a PDF, Word, Pages or text file. The app reads it and shows what changed before it keeps anything.'),
    'Download the PDF': SH('Download the PDF', 'The app saves the master resume as a PDF in your Downloads folder.'),
    'Suggest from my resume': SH('Suggest from my resume', 'The app reads your resume and adds the skills it names. You remove any you do not want.'),
""",
    "Onboarding": r"""
    'Check key': P({ v: 'keyok' }), 'Add key': P({ v: 'keybad' }), 'Sign in': P({ v: 'detected' }),
    'Paste the text': e => { P({ v: 'reading' })(); setTimeout(P({ v: 'read' }), 1500); },
    'Edit': P({ step: 'build', v: 'job' }), 'Add an older job': P({ step: 'build', v: 'job' }),
    'Add another degree': P({ step: 'build', v: 'edu' }),
    'Add a project': P({ step: 'build', v: 'edu' }),
    'Connect and check': P({ step: 'li', v: '' }), 'How to install': P({ v: p.step === 'chrome' ? 'found' : 'detected' }),
    'Ended, 28 November 2026': TOG('cal'), 'April 2022': TOG('cal'), 'February 2022': TOG('cal'),
    'Save as PDF': P({ step: 'ai', v: 'detected' }), 'More filters:*': TOG('mxMore'),
""",
}

HELPERS = r"""
// The mockup's clicks. Every button reaches fire, which looks up its label.
const mxLabel = el => ((el.getAttribute && el.getAttribute('aria-label')) || el.textContent || '').replace(/\s+/g, ' ').trim();
const mxMake = (c, v, table) => {
  const p = c.props, s = c.state || {};
  const seq = p.seq === undefined || p.seq === null ? '' : String(p.seq);
  const G = id => () => p.go && p.go(id);
  const SH = (t, b) => G('open:' + t + '|' + b);
  const SET = o => () => c.setState(o);
  const TOG = k => () => c.setState({ [k]: !(c.state || {})[k] });
  const VIEW = w => () => c.setState({ view: w, seq });
  const P = o => () => c.setState({ mxP: Object.assign({}, (c.state || {}).mxP, o) });
  const HIDE = e => { const el = e && e.currentTarget && e.currentTarget.parentElement; if (el && el.style) el.style.display = 'none'; };
  const COPY = e => {
    const el = e && e.currentTarget;
    const box = el && el.parentElement;
    if (box && typeof navigator !== 'undefined' && navigator.clipboard) navigator.clipboard.writeText(box.innerText || '');
    if (el) el.title = 'Copied';
  };
  const map = table({ G, SH, SET, TOG, VIEW, P, HIDE, COPY, s, p, v });
  const find = l => map[l] || map[Object.keys(map).find(k => k.endsWith('*') && l.startsWith(k.slice(0, -1)))];
  const fire = e => {
    const el = e && e.currentTarget;
    if (!el || (el.getAttribute && el.getAttribute('aria-selected') === 'true')) return;
    const l = mxLabel(el);
    return (find(l) || SH(l, 'The app does this here. The mockup draws no screen for it yet.'))(e);
  };
  return { fire, find, queue: G('queue') };
};
"""

# ApplyScreen's queue: the rows move and drop for real.
QUEUE = r"""
const mxQueue = (c, v) => {
  if (!v.q || !v.q.rows || !v.q.rows.length) return;
  const s = c.state || {}, rows = v.q.rows, set = o => c.setState(o);
  const grp = {}, headOf = {};
  let g = '';
  rows.forEach(r => { if (r.hasHead) { g = r.head; headOf[g] = { hasHead: true, head: r.head, headFg: r.headFg, padTop: r.padTop }; } grp[r.id] = g; });
  const byId = Object.fromEntries(rows.map(r => [r.id, r]));
  const drop = s.mxDrop || {};
  const order = (s.mxQ || rows.filter(r => grp[r.id] === 'Queue').map(r => r.id)).filter(id => !drop[id]);
  const out = [];
  [...new Set(rows.map(r => grp[r.id]))].forEach(gn => {
    const ids = gn === 'Queue' ? order : rows.filter(r => grp[r.id] === gn && !drop[r.id] && !order.includes(r.id)).map(r => r.id);
    ids.forEach((id, i) => {
      const r = Object.assign({}, byId[id], i === 0
        ? Object.assign({}, headOf[gn], { headN: gn === 'Now' ? '' : String(ids.length) })
        : { hasHead: false, head: '', headN: '', padTop: '7px' });
      if (gn === 'Queue') { r.canMove = true; r.hasTop = i > 0; }
      const move = d => () => { const o = order.slice(), k = o.indexOf(id); if (k < 0 || k + d < 0 || k + d >= o.length) return; [o[k], o[k + d]] = [o[k + d], o[k]]; set({ mxQ: o }); };
      r.mxUp = move(-1);
      r.mxDown = move(1);
      r.mxTop = () => set({ mxQ: [id].concat(order.filter(x => x !== id)) });
      r.mxDrop = () => set({ mxDrop: Object.assign({}, drop, { [id]: true }) });
      out.push(r);
    });
  });
  v.q.rows = out;
};
"""

# Buttons inside these loops get a hole of their row, not the label lookup.
ROW_HOLES = {
    ("ApplyScreen", "q.rows", "Move up"): "r.mxUp",
    ("ApplyScreen", "q.rows", "Move down"): "r.mxDown",
    ("ApplyScreen", "q.rows", "{{ r.dropTip }}"): "r.mxDrop",
    ("ApplyScreen", "q.rows", "Apply next"): "r.mxTop",
    ("AppsScreen", "g.rows", "*"): "mx.queue",
}

TOKEN = re.compile(r'<sc-for list="\{\{ ([^}]+?) \}\}" as="(\w+)"[^>]*>|</sc-for>|<button\b([^>]*)>')


def label_of(attrs, inner):
    m = re.search(r'aria-label="([^"]*)"', attrs)
    if m:
        return m.group(1)
    return re.sub(r"\s+", " ", re.sub(r"<[^>]+>", " ", inner)).strip()


def wire_markup(name, markup):
    out, pos, stack, n = [], 0, [], 0
    for m in TOKEN.finditer(markup):
        if m.group(1):
            stack.append(m.group(1))
            continue
        if m.group(0) == "</sc-for>":
            stack.pop()
            continue
        attrs = m.group(3)
        if "onClick=" in attrs:
            continue
        inner = markup[m.end():markup.index("</button>", m.end())]
        lab = label_of(attrs, inner)
        loop = stack[-1] if stack else ""
        hole = ROW_HOLES.get((name, loop, lab)) or ROW_HOLES.get((name, loop, "*")) or "mx.fire"
        out.append(markup[pos:m.start()] + f'<button onClick="{{{{ {hole} }}}}"')
        pos = m.start() + len("<button")
        n += 1
    out.append(markup[pos:])
    return "".join(out), n


def wire_script(name, script):
    table = f"const MX_ACT = ({{ G, SH, SET, TOG, VIEW, P, HIDE, COPY, s, p, v }}) => ({{{COMMON}{ACT[name]}}});\n"
    extra = QUEUE if name == "ApplyScreen" else ""
    script = script.replace("class Component extends DCLogic {", HELPERS + extra + table + "class Component extends DCLogic {", 1)
    after = "mxQueue(this, v); " if name == "ApplyScreen" else ""
    wrapper = (
        "  renderVals() {\n"
        "    const mp = (this.state || {}).mxP, keep = this.props;\n"
        "    if (mp) this.props = Object.assign({}, keep, mp);\n"
        "    try { const v = this._mx(); " + after + "v.mx = mxMake(this, v, MX_ACT); return v; }\n"
        "    finally { this.props = keep; }\n"
        "  }\n"
        "  _mx() {"
    )
    assert script.count("  renderVals() {") == 1, name
    return script.replace("  renderVals() {", wrapper, 1)


SHELL_HUNKS = [
    # Sub-screens reach the Shell's own actions through go.
    (
        "      appsGo: id => this.setState({ screen: id, appsView: 'board', appsSeq: appsSeq + 1 }),",
        "      appsGo: id => {\n"
        "        const k = String(id);\n"
        "        if (k === 'pause') return this.setState({ ap: !apOn });\n"
        "        if (k === 'casey') return openCasey();\n"
        "        if (k.startsWith('signin:')) return signIn(k.slice(7))();\n"
        "        if (k === 'posting') return this.setState({ sheet: { k: 'ext', t: 'Open posting', b: 'The posting opens in your browser, on the site the app found it.' } });\n"
        "        if (k.startsWith('open:')) { const [t, b] = k.slice(5).split('|'); return this.setState({ sheet: { k: 'ext', t, b } }); }\n"
        "        this.setState({ screen: k, appsView: 'board', appsSeq: appsSeq + 1 });\n"
        "      },",
    ),
    (
        "      : { open: true, title: 'Open posting',",
        "      : sh.k === 'ext' ? { open: true, title: sh.t, body: sh.b, link: '', hasLink: false, st: '', hasSt: false, stI: 'check', stFg: T.mute, hasCancel: false, hasDone: true, close: () => this.setState({ sheet: null }) }\n"
        "      : { open: true, title: 'Open posting',",
    ),
    (
        '<div style="display: flex; align-items: center; gap: 8px; color: {{ sheet.stFg }}; font-weight: 600"><dc-import name="Icon" n="{{ sheet.stI }}" size="16" hint-size="16px,16px"></dc-import>{{ sheet.st }}</div>',
        '<sc-if value="{{ sheet.hasSt }}"><div style="display: flex; align-items: center; gap: 8px; color: {{ sheet.stFg }}; font-weight: 600"><dc-import name="Icon" n="{{ sheet.stI }}" size="16" hint-size="16px,16px"></dc-import>{{ sheet.st }}</div></sc-if>',
    ),
    (
        '<button title="Runs: 3 working" aria-label="Runs: 3 working"',
        '<button onClick="{{ openQueue }}" title="Runs: 3 working" aria-label="Runs: 3 working"',
    ),
]


def patch_shell():
    path = os.path.join(ROOT, "Shell.dc.html")
    src = open(path, encoding="utf-8").read()
    for i, (old, new) in enumerate(SHELL_HUNKS, 1):
        assert src.count(old) == 1, f"Shell hunk {i}: found {src.count(old)}"
        src = src.replace(old, new)
    # Every other sheet kind draws its status line.
    src = src.replace("hasCancel: !sh.done,", "hasSt: true, hasCancel: !sh.done,", 1)
    src = src.replace("st: 'Opened in your browser',", "st: 'Opened in your browser', hasSt: true,", 1)
    src = src.replace("const sheet = !sh ? { open: false,", "const sheet = !sh ? { hasSt: false, open: false,", 1)
    open(path, "w", encoding="utf-8").write(src)
    print("Shell: 4 hunks applied")


patch_shell()
for name in ACT:
    path = os.path.join(ROOT, name + ".dc.html")
    src = open(path, encoding="utf-8").read()
    cut = src.index('<script type="text/x-dc"')
    markup, n = wire_markup(name, src[:cut])
    open(path, "w", encoding="utf-8").write(markup + wire_script(name, src[cut:]))
    print(f"{name}: {n} buttons wired")
