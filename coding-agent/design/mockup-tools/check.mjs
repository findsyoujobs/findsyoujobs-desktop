// Check every artboard of the mockup: parse it, run its render function over each
// navigation state, and follow every click target.
import fs from 'node:fs';
import path from 'node:path';

const ROOT = process.argv[2];
const files = fs.readdirSync(ROOT).filter(f => f.endsWith('.dc.html'));
const src = Object.fromEntries(files.map(f => [f, fs.readFileSync(path.join(ROOT, f), 'utf8')]));
let fail = 0;
const bad = (f, m) => { fail++; console.log(`FAIL ${f}: ${m}`); };

class DCLogic {
  constructor(props) { this.props = props; this.state = undefined; }
  setState(o) { this.state = { ...(this.state || {}), ...o }; }
  forceUpdate() {}
}

function load(file) {
  const m = src[file].match(/<script type="text\/x-dc" data-dc-script data-props=(?:'([\s\S]*?)'|"([\s\S]*?)")>([\s\S]*?)<\/script>/);
  if (!m) { bad(file, 'no data-dc-script block'); return null; }
  const [, single, double, body] = m;
  let props;
  try { props = JSON.parse((single ?? double).replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&amp;/g, '&')); }
  catch (e) { bad(file, 'data-props is not JSON: ' + e.message); return null; }
  let Component;
  try { Component = new Function('DCLogic', `${body}\nreturn Component;`)(DCLogic); }
  catch (e) { bad(file, 'script will not parse: ' + e.message); return null; }
  const markup = src[file].slice(0, src[file].indexOf('<script type="text/x-dc"'));
  return { props, Component, markup };
}

// Every {{ hole }} the markup reads, minus the names <sc-for> brings into scope.
function holes(markup) {
  const scoped = new Set([...markup.matchAll(/\bas="([A-Za-z0-9_]+)"/g)].map(m => m[1]));
  const out = new Map();
  for (const m of markup.matchAll(/\{\{\s*([A-Za-z_$][\w.$]*)\s*\}\}/g)) {
    const root = m[1].split('.')[0];
    if (scoped.has(root) || root === '$index' || root === 'true' || root === 'false') continue;
    out.set(m[1], root);
  }
  return out;
}

function render(file, mod, props, state) {
  const c = new mod.Component({ ...props });
  if (state) c.state = state;
  try { return c.renderVals(); } catch (e) { bad(file, 'renderVals threw: ' + e.message); return null; }
}

// Every job the list holds: the open rows, then the ones folded away.
const allRows = v => v.rows.concat(v.oldRows);

function dig(vals, p) {
  return p.split('.').reduce((o, k) => (o === undefined || o === null ? undefined : o[k]), vals);
}

// 1. Every file parses, and every hole in its markup resolves.
const mods = {};
for (const f of files) {
  const mod = load(f);
  if (!mod) continue;
  mods[f] = mod;
  if (!src[f].includes('<script src="./support.js"></script>')) bad(f, 'no support.js head line');
  const defaults = Object.fromEntries(
    Object.entries(mod.props).filter(([k]) => k !== '$preview').map(([k, v]) => [k, v.default])
  );
  const vals = render(f, mod, defaults, null);
  if (!vals) continue;
  for (const [p, root] of holes(mod.markup)) {
    if (!(root in vals)) bad(f, `hole {{ ${p} }} has no ${root} in renderVals`);
    else if (dig(vals, p) === undefined && !p.includes('.')) bad(f, `hole {{ ${p} }} is undefined`);
  }
  // 2. Every onClick points at a function, and every href at a file that exists.
  for (const m of mod.markup.matchAll(/onClick="\{\{\s*([\w.$]+)\s*\}\}"/g)) {
    const root = m[1].split('.')[0];
    const scoped = new Set([...mod.markup.matchAll(/\bas="([A-Za-z0-9_]+)"/g)].map(x => x[1]));
    if (scoped.has(root)) continue;
    if (typeof dig(vals, m[1]) !== 'function') bad(f, `onClick ${m[1]} is not a function`);
  }
  for (const m of mod.markup.matchAll(/href="([A-Za-z0-9_.-]+\.dc\.html)"/g)) {
    if (!src[m[1]]) bad(f, `href ${m[1]} names no file`);
  }
  for (const m of mod.markup.matchAll(/href="\{\{\s*([\w.$]+)\s*\}\}"/g)) {
    const v = dig(vals, m[1]);
    if (typeof v === 'string' && v.endsWith('.dc.html') && !src[v]) bad(f, `href {{ ${m[1] }}} = ${v}, no such file`);
  }
  for (const m of mod.markup.matchAll(/<dc-import name="([A-Za-z0-9_]+)"/g)) {
    if (!src[m[1] + '.dc.html']) bad(f, `imports ${m[1]}, no such file`);
  }
}

// 2b. Every sidebar lists Usage above Settings, and its autopilot card is a
// button into the queue.
for (const f of ['Shell.dc.html', 'AppsScreen.dc.html', 'ApplyScreen.dc.html',
  'RefScreen.dc.html', 'SetScreen.dc.html', 'UsageScreen.dc.html']) {
  const u = src[f].indexOf('aria-label="Usage: $4.12 this week"');
  const g = src[f].indexOf('aria-label="Settings"');
  if (u < 0 || g < 0) bad(f, 'the sidebar has no Usage row or no Settings row');
  else if (u > g) bad(f, 'the sidebar lists Settings above Usage');
  const card = /(onClick="\{\{ (openQueue|goQueue) \}\}"[^>]*title="Queue")|(title="Queue"[^>]*onClick="\{\{ (openQueue|goQueue) \}\}")/;
  if (!card.test(src[f])) bad(f, 'the autopilot card does not open the queue');
}

// 3. Shell: every sidebar screen, every Casey face, both themes.
const shell = mods['Shell.dc.html'];
const SCREENS = ['discover', 'applications', 'live', 'sent', 'queue', 'accounts', 'reveal',
  'referrals', 'resume', 'master', 'activity', 'usage', 'risk', 'sends', 'settings', 'setref',
  'setprivacy', 'facts', 'factsNew'];
// The 5 screens ApplyScreen draws, and what the Shell's own state means to each.
const APPLY = { live: 'live', sent: 'live', queue: 'queue', accounts: 'accounts', reveal: 'accounts' };
const APPLY_ST = {
  live: { populated: 'watching', empty: 'empty', loading: 'loading', error: 'blocked' },
  sent: { populated: 'sent', empty: 'empty', loading: 'loading', error: 'blocked' },
  queue: { populated: 'watching', empty: 'empty', loading: 'loading', error: 'blocked' },
  accounts: { populated: 'watching', empty: 'accempty', loading: 'watching', error: 'accerror' },
  reveal: { populated: 'reveal', empty: 'accempty', loading: 'watching', error: 'accerror' }
};
const REF_ST = { populated: 'default', empty: 'empty', loading: 'loading', error: 'signedout' };
// The 4 screens UsageScreen draws, and what the Shell's own state means to each.
const USAGE_ST = {
  usage: { populated: 'usage', empty: 'usageEmpty', loading: 'usageLoading', error: 'usageError' },
  activity: { populated: 'runs', empty: 'runsEmpty', loading: 'runsLoading', error: 'runNoLog' },
  risk: { populated: 'risk', empty: 'riskEmpty', loading: 'riskLoading', error: 'riskError' },
  sends: { populated: 'sends', empty: 'sendsEmpty', loading: 'sendsLoading', error: 'sendsError' }
};
// The 3 screens SetScreen draws, and what the Shell's own state means to each.
const SET_ST = {
  settings: { populated: 'general', empty: 'general', loading: 'loading', error: 'modelsBad' },
  setref: { populated: 'referrals', empty: 'referrals', loading: 'loading', error: 'modelsBad' },
  setprivacy: { populated: 'privacy', empty: 'privacy', loading: 'loading', error: 'modelsBad' },
  resume: { populated: 'profile', empty: 'profileEmpty', loading: 'profileLoading', error: 'masterError' },
  master: { populated: 'master', empty: 'profileEmpty', loading: 'profileLoading', error: 'masterError' },
  facts: { populated: 'facts', empty: 'factsEmpty', loading: 'loading', error: 'factsError' },
  factsNew: { populated: 'factsNew', empty: 'factsEmpty', loading: 'loading', error: 'factsError' }
};
const NAVID = ['discover', 'applications', 'referrals', 'resume', 'activity'];
for (const theme of ['light', 'dark']) {
  const base = { theme, state: 'populated', job: 'northwind', casey: 'closed', chrome: 'true', search: 'false', narrow: 'false', screen: 'discover' };
  const v0 = render('Shell', shell, base, null);
  if (v0.nav.length !== 5) bad('Shell', `${v0.nav.length} sidebar rows, want 5`);
  // Click each sidebar row, then re-render from the state it set.
  for (const [i, row] of v0.nav.entries()) {
    const c = new shell.Component(base);
    c.renderVals().nav[i].go();
    const v = c.renderVals();
    const want = NAVID[i];
    if (v.screen !== want) bad('Shell', `${theme}: ${row.label} opened ${v.screen}, want ${want}`);
    const pane = i === 0 ? v.isDiscover : i === 1 ? v.isApps : i === 2 ? v.isRef
      : i === 4 ? v.isUsage : v.isSet;
    if (!pane) bad('Shell', `${theme}: ${row.label} shows the wrong pane`);
    if (i === 1 && (v.isDiscover || v.isSet || v.isRef))
      bad('Shell', `${theme}: Applications also shows another pane`);
    if (i === 3 && v.setView !== 'profile')
      bad('Shell', `${theme}: ${row.label} opened SetScreen at ${v.setView}`);
    if (!v.nav[i].bg || v.nav[i].bg === 'transparent') bad('Shell', `${theme}: ${row.label} is not marked open`);
  }
  for (const [key, want] of [['goSettings', 'settings'], ['goUsage', 'usage']]) {
    const c = new shell.Component(base);
    c.renderVals()[key]();
    if (c.renderVals().screen !== want) bad('Shell', `${theme}: ${key} opened the wrong screen`);
  }
  // Every screen the sidebar, a row or a button names is drawn by a component.
  // Nothing says "drawn in batch" any more, and no screen is left undrawn.
  for (const s of SCREENS) {
    const v = render('Shell', shell, { ...base, screen: s }, null);
    const drawn = [v.isDiscover, v.isApps, v.isApply, v.isRef, v.isUsage, v.isSet].filter(Boolean);
    if (drawn.length !== 1) bad('Shell', `${theme}: screen ${s} draws ${drawn.length} panes, want 1`);
  }
  if (/Drawn in batch|isPlaceholder|place\./.test(shell.markup))
    bad('Shell', 'a batch placeholder is still drawn');
  // The 4 screens of batch 4 cover the window with ApplyScreen, in the right view.
  for (const s of Object.keys(APPLY)) {
    const v = render('Shell', shell, { ...base, screen: s }, null);
    if (!v.isApply) bad('Shell', `${theme}: screen ${s} does not draw ApplyScreen`);
    if (v.isDiscover || v.isApps || v.isSet)
      bad('Shell', `${theme}: screen ${s} also draws another pane`);
    if (v.applyView !== APPLY[s]) bad('Shell', `${theme}: screen ${s} opens view ${v.applyView}`);
    for (const [st, want] of Object.entries(APPLY_ST[s])) {
      const sv = render('Shell', shell, { ...base, state: st, screen: s }, null);
      if (sv.applyState !== want)
        bad('Shell', `${theme}: ${s}/${st} reaches ApplyScreen as ${sv.applyState}, want ${want}`);
    }
    const c = new shell.Component({ ...base, screen: s });
    c.renderVals().appsGo('applications');
    if (!c.renderVals().isApps) bad('Shell', `${theme}: ${s} could not reach Applications`);
  }
  // The run that is typing a form opens the live view. The one tailoring a
  // resume has no form to show, so it still opens the job.
  {
    const c = new shell.Component(base);
    const work = c.renderVals().runGroups.find(g => g.label === 'Working');
    const typing = work && work.rows.find(r => r.t === 'Halcyon Labs');
    if (!typing) bad('Shell', `${theme}: the Working group has no form being typed`);
    else {
      typing.go();
      if (c.renderVals().screen !== 'live')
        bad('Shell', `${theme}: the Working row did not open the live view`);
    }
    const c2 = new shell.Component(base);
    c2.renderVals().runGroups.find(g => g.label === 'Working').rows.find(r => r.t === 'Northwind Robotics').go();
    const v2 = c2.renderVals();
    if (v2.screen !== 'discover' || !v2.d.t)
      bad('Shell', `${theme}: the row tailoring a resume did not open its job`);
  }
  // Referrals: RefScreen covers the window, and 2 clicks land on it.
  {
    const v = render('Shell', shell, { ...base, screen: 'referrals' }, null);
    if (!v.isRef) bad('Shell', `${theme}: Referrals does not draw RefScreen`);
    if (v.isDiscover || v.isApps || v.isApply || v.isSet)
      bad('Shell', `${theme}: Referrals also draws another pane`);
    if (v.refJob !== '') bad('Shell', `${theme}: the sidebar opened Referrals at a job`);
    for (const [st, want] of Object.entries(REF_ST)) {
      const sv = render('Shell', shell, { ...base, state: st, screen: 'referrals' }, null);
      if (sv.refState !== want)
        bad('Shell', `${theme}: referrals/${st} reaches RefScreen as ${sv.refState}, want ${want}`);
    }
    // Casey opens Referrals at the group for the job its chat is about.
    const c = new shell.Component({ ...base, casey: 'job' });
    if (c.renderVals().caseyView !== 'job') bad('Shell', `${theme}: the job chat did not open`);
    c.renderVals().caseyGo('referrals');
    const cv = c.renderVals();
    if (!cv.isRef || cv.refJob !== 'northwind')
      bad('Shell', `${theme}: Casey opened ${cv.screen} at ${cv.refJob}`);
    // The Referral step opens that job's group. A job with no group stays inert.
    for (const [company, want] of [['Northwind Robotics', 'northwind'], ['Lumen Health', 'lumen'],
      ['Oakridge Analytics', 'oakridge'], ['Marlow & Finch', null]]) {
      const c2 = new shell.Component(base);
      allRows(c2.renderVals()).find(r => r.c === company).pick();
      const st3 = c2.renderVals().d.steps[3];
      if (st3.l !== 'Referral') bad('Shell', `${theme}: step 4 of ${company} is ${st3.l}`);
      if ((st3.cur === 'pointer') !== (want !== null))
        bad('Shell', `${theme}: the Referral step of ${company} has cursor ${st3.cur}`);
      st3.go();
      const v3 = c2.renderVals();
      if (want === null) {
        if (v3.screen !== 'discover') bad('Shell', `${theme}: ${company} has no group but opened ${v3.screen}`);
      } else if (!v3.isRef || v3.refJob !== want) {
        bad('Shell', `${theme}: the Referral step of ${company} opened ${v3.screen} at ${v3.refJob}`);
      }
    }
    // Coming back by the sidebar drops the job, so the groups are in their own order.
    const c3 = new shell.Component(base);
    c3.renderVals().rows.find(r => r.c === 'Lumen Health').pick();
    c3.renderVals().d.steps[3].go();
    c3.renderVals().nav[2].go();
    if (c3.renderVals().refJob !== '') bad('Shell', `${theme}: the sidebar kept the old job`);
  }
  // Usage and Activity: UsageScreen covers the window, and 3 clicks land on it.
  {
    for (const s of Object.keys(USAGE_ST)) {
      const v = render('Shell', shell, { ...base, screen: s }, null);
      if (!v.isUsage) bad('Shell', `${theme}: screen ${s} does not draw UsageScreen`);
      if (v.isDiscover || v.isApps || v.isApply || v.isRef || v.isSet)
        bad('Shell', `${theme}: screen ${s} also draws another pane`);
      for (const [st, want] of Object.entries(USAGE_ST[s])) {
        const sv = render('Shell', shell, { ...base, state: st, screen: s }, null);
        if (sv.usageView !== want)
          bad('Shell', `${theme}: ${s}/${st} reaches UsageScreen as ${sv.usageView}, want ${want}`);
      }
      const c = new shell.Component({ ...base, screen: s });
      c.renderVals().appsGo('discover');
      if (!c.renderVals().isDiscover) bad('Shell', `${theme}: ${s} could not reach Discover`);
    }
    // A Done run has nothing live to watch, so its row opens Activity.
    const c = new shell.Component(base);
    const done = c.renderVals().runGroups.find(g => g.label === 'Done');
    if (!done || !done.rows.length) bad('Shell', `${theme}: there is no Done group`);
    else {
      done.rows[0].go();
      const dv = c.renderVals();
      if (dv.screen !== 'activity' || !dv.isUsage)
        bad('Shell', `${theme}: the Done row opened ${dv.screen}`);
      if (dv.usageView !== 'runs')
        bad('Shell', `${theme}: the Done row opened Activity at ${dv.usageView}`);
    }
    // Casey's question about the cost lands on Usage.
    const c2 = new shell.Component({ ...base, casey: 'open' });
    c2.renderVals().caseyGo('usage');
    const uv = c2.renderVals();
    if (uv.screen !== 'usage' || !uv.isUsage || uv.usageView !== 'usage')
      bad('Shell', `${theme}: Casey opened ${uv.screen} at ${uv.usageView}`);
    // Coming back to Activity after Usage asks for the runs again, not the tab
    // the reader left open.
    const c3 = new shell.Component({ ...base, screen: 'activity' });
    const seq0 = c3.renderVals().appsSeq;
    c3.renderVals().goUsage();
    c3.renderVals().nav[4].go();
    if (c3.renderVals().appsSeq === seq0)
      bad('Shell', `${theme}: Activity did not ask UsageScreen for its runs again`);
    for (const prop of ['view="{{ usageView }}"', 'seq="{{ appsSeq }}"',
      'narrow="{{ narrow }}"', 'go="{{ appsGo }}"']) {
      if (!new RegExp(`<dc-import name="UsageScreen"[^>]*${prop.replace(/[{}"]/g, ch => '\\' + ch)}`)
        .test(shell.markup)) bad('Shell', `UsageScreen is not handed ${prop}`);
    }
  }
  // Settings, My resume and Applicant details: SetScreen covers the window.
  {
    for (const s of Object.keys(SET_ST)) {
      const v = render('Shell', shell, { ...base, screen: s }, null);
      if (!v.isSet) bad('Shell', `${theme}: screen ${s} does not draw SetScreen`);
      if (v.isDiscover || v.isApps || v.isApply || v.isRef || v.isUsage)
        bad('Shell', `${theme}: screen ${s} also draws another pane`);
      for (const [st, want] of Object.entries(SET_ST[s])) {
        const sv = render('Shell', shell, { ...base, state: st, screen: s }, null);
        if (sv.setView !== want)
          bad('Shell', `${theme}: ${s}/${st} reaches SetScreen as ${sv.setView}, want ${want}`);
      }
      const c = new shell.Component({ ...base, screen: s });
      c.renderVals().appsGo('discover');
      if (!c.renderVals().isDiscover) bad('Shell', `${theme}: ${s} could not reach Discover`);
    }
    // Settings at the foot of the sidebar opens the first section.
    const c = new shell.Component(base);
    c.renderVals().goSettings();
    const sv = c.renderVals();
    if (!sv.isSet || sv.setView !== 'general')
      bad('Shell', `${theme}: Settings opened ${sv.screen} at ${sv.setView}`);
    // My resume in the sidebar opens the profile, the first of its 2 tabs.
    const c2 = new shell.Component(base);
    c2.renderVals().nav[3].go();
    const rv = c2.renderVals();
    if (!rv.isSet || rv.screen !== 'resume' || rv.setView !== 'profile')
      bad('Shell', `${theme}: My resume opened ${rv.screen} at ${rv.setView}`);
    // Coming back to Settings after My resume asks for General again, not the
    // section the reader left open.
    const c3 = new shell.Component({ ...base, screen: 'settings' });
    const seq1 = c3.renderVals().appsSeq;
    c3.renderVals().nav[3].go();
    c3.renderVals().goSettings();
    if (c3.renderVals().appsSeq === seq1)
      bad('Shell', `${theme}: Settings did not ask SetScreen for General again`);
    for (const prop of ['view="{{ setView }}"', 'seq="{{ appsSeq }}"',
      'narrow="{{ narrow }}"', 'go="{{ appsGo }}"']) {
      if (!new RegExp(`<dc-import name="SetScreen"[^>]*${prop.replace(/[{}"]/g, ch => '\\' + ch)}`)
        .test(shell.markup)) bad('Shell', `SetScreen is not handed ${prop}`);
    }
  }
  // Applications: the Shell hands AppsScreen the theme, the state and a way back.
  {
    const v = render('Shell', shell, { ...base, screen: 'applications' }, null);
    if (v.appsTheme !== theme) bad('Shell', `${theme}: AppsScreen is handed theme ${v.appsTheme}`);
    if (v.appsView !== 'board') bad('Shell', `${theme}: Applications does not open on the board`);
    if (typeof v.appsGo !== 'function') bad('Shell', `${theme}: AppsScreen has no way back`);
    const c = new shell.Component({ ...base, screen: 'applications' });
    c.renderVals().appsGo('discover');
    if (!c.renderVals().isDiscover) bad('Shell', `${theme}: the Applications sidebar did not reach Discover`);
    // Add a job opens the dialog, and opens it again after it was closed.
    const c2 = new shell.Component(base);
    c2.renderVals().goAddJob();
    const v2 = c2.renderVals();
    if (!v2.isApps || v2.appsView !== 'addjob') bad('Shell', `${theme}: Add a job did not open the dialog`);
    c2.renderVals().nav[1].go();
    const seq1 = c2.renderVals().appsSeq;
    c2.renderVals().goAddJob();
    if (c2.renderVals().appsSeq === seq1) bad('Shell', `${theme}: Add a job did not ask for the dialog again`);
  }
  for (const [st, want] of [['populated', 'default'], ['empty', 'empty'], ['loading', 'loading'], ['error', 'error']]) {
    const v = render('Shell', shell, { ...base, state: st, screen: 'applications' }, null);
    if (v.appsState !== want) bad('Shell', `${theme}: state ${st} reaches AppsScreen as ${v.appsState}`);
  }
  // Casey: 1 panel, drawn by CaseyScreen, on whichever chat the Shell hands it.
  for (const casey of ['open', 'closed', 'job']) {
    const v = render('Shell', shell, { ...base, casey }, null);
    if (v.caseyOpen === (casey === 'closed'))
      bad('Shell', `${theme}/${casey}: the panel is ${v.caseyOpen ? 'open' : 'closed'}`);
    if (v.caseyView !== (casey === 'job' ? 'job' : 'work'))
      bad('Shell', `${theme}/${casey}: the panel opens on ${v.caseyView}`);
    if (v.caseyPanel !== (casey === 'job' ? 'list' : 'rail'))
      bad('Shell', `${theme}/${casey}: the panel opens as ${v.caseyPanel}`);
    if (v.caseyToday !== undefined || v.threads !== undefined)
      bad('Shell', `${theme}/${casey}: the batch 1 chat is still in the Shell`);
  }
  if (/caseySoon|batch 6/.test(shell.markup)) bad('Shell', 'the batch 6 note is still drawn');
  if (/aria-label="Casey"/.test(shell.markup)) bad('Shell', 'the batch 1 panel is still drawn');
  for (const prop of ['view="{{ caseyView }}"', 'panel="{{ caseyPanel }}"',
    'seq="{{ caseySeq }}"', 'top="{{ caseyTop }}"', 'go="{{ caseyGo }}"',
    'close="{{ toggleCasey }}"']) {
    if (!new RegExp(`<dc-import name="CaseyScreen"[^>]*${prop.replace(/[{}"]/g, c => '\\' + c)}`)
      .test(shell.markup)) bad('Shell', `CaseyScreen is not handed ${prop}`);
  }
  // The bubble opens the panel, and Minimize closes it again.
  const c = new shell.Component({ ...base, casey: 'closed' });
  c.renderVals().toggleCasey();
  if (!c.renderVals().caseyOpen) bad('Shell', `${theme}: the bubble did not open Casey`);
  c.renderVals().toggleCasey();
  if (c.renderVals().caseyOpen) bad('Shell', `${theme}: Minimize did not close Casey`);
  // Ask Casey opens the chat about the job, and says so again on a second press.
  const c2 = new shell.Component({ ...base, casey: 'closed' });
  const seq0 = c2.renderVals().caseySeq;
  c2.renderVals().askCasey();
  const av = c2.renderVals();
  if (!av.caseyOpen || av.caseyView !== 'job')
    bad('Shell', `${theme}: Ask Casey did not open the job chat`);
  if (av.caseySeq === seq0) bad('Shell', `${theme}: Ask Casey did not ask for the job chat again`);
  // R13.16: the inbox has no Needs you group. The run stopped at a CAPTCHA leads
  // Working with its reason badge, opens the live view, and the Casey bubble
  // counts the unread chats.
  const cN = new shell.Component(base);
  const gN = cN.renderVals().runGroups;
  const work = gN.find(g => g.label === 'Working');
  if (gN.some(g => g.label === 'Needs you')) bad('Shell', `${theme}: the inbox still has a Needs you group`);
  if (!work || work.rows[0].t !== 'Brightwave' || work.rows[0].badge !== 'CAPTCHA')
    bad('Shell', `${theme}: Working does not start with Brightwave and its CAPTCHA badge`);
  else {
    work.rows[0].go();
    if (cN.renderVals().screen !== 'live')
      bad('Shell', `${theme}: the Brightwave row opened ${cN.renderVals().screen}`);
  }
  if (!(new shell.Component({ ...base, casey: 'closed' }).renderVals().caseyUnread > 0))
    bad('Shell', `${theme}: the Casey bubble shows no unread count`);
  // A job row opens the detail and the 2 tabs switch. The Fit tab is gone,
  // because the Fit card above them holds the same 7 factors.
  const c3 = new shell.Component(base);
  c3.renderVals().rows[3].pick();
  const v3 = c3.renderVals();
  if (!v3.d.t) bad('Shell', `${theme}: a job row opened no detail`);
  if (v3.tabs.map(t => t.l).join() !== 'Posting,History')
    bad('Shell', `${theme}: the job tabs are ${v3.tabs.map(t => t.l).join()}`);
  if (v3.d.factors.length !== 7)
    bad('Shell', `${theme}: the Fit card holds ${v3.d.factors.length} rows, want 7`);
  for (const [i, t] of v3.tabs.entries()) {
    const c4 = new shell.Component(base);
    c4.renderVals().tabs[i].pick();
    const v4 = c4.renderVals();
    if (![v4.tabPost, v4.tabHist][i]) bad('Shell', `${theme}: tab ${t.l} did not open`);
  }
  // The autopilot card in the sidebar opens the queue: ApplyScreen's queue view.
  {
    const cq = new shell.Component(base);
    cq.renderVals().openQueue();
    const vq = cq.renderVals();
    if (vq.screen !== 'queue' || !vq.isApply || vq.applyView !== 'queue')
      bad('Shell', `${theme}: the autopilot card opened ${vq.screen} as ${vq.applyView}`);
    if (!shell.markup.includes('onClick="{{ openQueue }}"'))
      bad('Shell', 'no button calls openQueue');
  }
  // Apply with referral and Apply now both move the job into the queue. Pebble
  // Path scores 58, so autopilot leaves it alone until one of them is pressed.
  for (const key of ['refGo', 'nowGo']) {
    const ca = new shell.Component(base);
    ca.renderVals().rows.find(r => r.c === 'Pebble Path').pick();
    if (ca.renderVals().d.inWork)
      bad('Shell', `${theme}: Pebble Path sits in the queue before ${key}`);
    ca.renderVals().d[key]();
    const va = ca.renderVals();
    if (!va.d.inWork || va.d.ref !== 'Queued for autopilot')
      bad('Shell', `${theme}: ${key} left the job reading ${va.d.ref}`);
  }
  for (const h of ['d.refGo', 'd.nowGo']) {
    if (!shell.markup.includes(`onClick="{{ ${h} }}"`)) bad('Shell', `no button calls ${h}`);
  }
  // Older jobs fold away under Show older jobs, and open again.
  {
    const co = new shell.Component(base);
    if (!co.renderVals().hasOld || !co.renderVals().oldRows.length)
      bad('Shell', `${theme}: nothing is folded under Show older jobs`);
    if (co.renderVals().oldOpen) bad('Shell', `${theme}: the older jobs do not start folded`);
    co.renderVals().toggleOldJobs();
    if (!co.renderVals().oldOpen) bad('Shell', `${theme}: Show older jobs did not open`);
    co.renderVals().toggleOldJobs();
    if (co.renderVals().oldOpen) bad('Shell', `${theme}: Show older jobs did not fold again`);
    if (!shell.markup.includes('onClick="{{ toggleOldJobs }}"'))
      bad('Shell', 'no button calls toggleOldJobs');
  }
  // The deep search fills the sidebar with results.
  const c5 = new shell.Component(base);
  c5.renderVals().onQ({ target: { value: 'north' } });
  const v5 = c5.renderVals();
  if (!v5.searching || v5.results.length !== 7) bad('Shell', `${theme}: search showed ${v5.results.length} groups, want 7`);
  // Every row the search found opens the screen its group names, and a Casey
  // chat opens the panel over whatever is behind it.
  if (!shell.markup.includes('onClick="{{ r.go }}" style="display: flex; align-items: center; gap: 8px; padding: 4px 6px;'))
    bad('Shell', 'no search row calls r.go');
  for (const [group, want] of [['Jobs', 'discover'], ['Companies', 'discover'],
    ['Applications', 'applications'], ['People', 'referrals'],
    ['Documents', 'applications'], ['Activity', 'activity']]) {
    const c = new shell.Component(base);
    c.renderVals().onQ({ target: { value: 'north' } });
    c.renderVals().results.find(g => g.l === group).rows[0].go();
    const v = c.renderVals();
    if (v.screen !== want) bad('Shell', `${theme}: a ${group} result opened ${v.screen}, want ${want}`);
  }
  {
    const c = new shell.Component({ ...base, casey: 'closed' });
    c.renderVals().onQ({ target: { value: 'north' } });
    c.renderVals().results.find(g => g.l === 'Casey chats').rows[0].go();
    if (!c.renderVals().caseyOpen) bad('Shell', `${theme}: a chat result did not open Casey`);
  }
  c5.renderVals().clearQ();
  if (c5.renderVals().searching) bad('Shell', `${theme}: Esc did not restore the screens`);
  // The held application opens the live view.
  const c6 = new shell.Component(base);
  c6.renderVals().rows.find(r => r.c === 'Brightwave').pick();
  c6.renderVals().d.actGo();
  if (c6.renderVals().screen !== 'live') bad('Shell', `${theme}: Open live view did not open the live view`);
}
for (const st of ['populated', 'empty', 'loading', 'error']) {
  const v = render('Shell', shell, { theme: 'light', state: st, job: 'halcyon', casey: 'closed', chrome: 'false', screen: 'discover' }, null);
  if (!v.updated) bad('Shell', `state ${st} has no header line`);
}

// 3b. AppsScreen: every view, every state, and every click between them.
const apps = mods['AppsScreen.dc.html'];
const APPSTATE = ['default', 'rejected', 'empty', 'loading', 'error', 'writing', 'failed',
  'nocover', 'qempty', 'qdisk', 'linkfail', 'noidentity'];
for (const theme of ['light', 'dark']) {
  const base = { theme, view: 'board', state: 'default', narrow: 'false', seq: '0' };
  for (const view of ['board', 'detail', 'manual', 'docs', 'questions', 'addjob', 'addapp']) {
    for (const state of APPSTATE) {
      const v = render('AppsScreen', apps, { ...base, view, state }, null);
      if (!v) continue;
      if (v.nav.length !== 5) bad('AppsScreen', `${view}/${state}: ${v.nav.length} sidebar rows, want 5`);
      const panes = [v.isBoard && !v.isQ, v.isQ].filter(Boolean).length;
      if (panes !== 1) bad('AppsScreen', `${view}/${state}: ${panes} panes behind the window`);
      if (v.modal !== (view !== 'board' && view !== 'questions'))
        bad('AppsScreen', `${view}/${state}: the dialog is on the wrong views`);
    }
  }
  // A card opens an application. Tideline was logged by hand, so it opens the
  // one the canvas drew for a hand-logged application; every other card opens
  // the one the canvas drew for an application autopilot sent.
  for (const [i, want] of [[0, 'Lumen Health'], [5, 'Tideline Systems']]) {
    const c = new apps.Component({ ...base, state: 'rejected' });
    const cards = c.renderVals().columns.flatMap(col => col.cards);
    cards[i].open();
    const v = c.renderVals();
    if (!v.modal || !v.isDetail) bad('AppsScreen', `${theme}: card ${i} opened no application`);
    if (!v.dt.sub.startsWith(want)) bad('AppsScreen', `${theme}: card ${i} opened ${v.dt.sub}, want ${want}`);
  }
  // From the application: both documents, then back to the board.
  const c = new apps.Component(base);
  c.renderVals().columns[0].cards[0].open();
  for (const doc of c.renderVals().dt.docs) {
    if (typeof doc.open !== 'function') bad('AppsScreen', `${theme}: a document does not open`);
  }
  c.renderVals().dt.docs[0].open();
  if (!c.renderVals().isDocs) bad('AppsScreen', `${theme}: the resume did not open`);
  c.renderVals().goBoard();
  if (!c.renderVals().isBoard || c.renderVals().modal) bad('AppsScreen', `${theme}: Close did not reach the board`);
  // The questions, and the dialog for an application you sent yourself.
  c.renderVals().goQ();
  if (!c.renderVals().isQ) bad('AppsScreen', `${theme}: the questions did not open`);
  c.renderVals().goBoard();
  c.renderVals().goAddApp();
  if (!c.renderVals().isAdd) bad('AppsScreen', `${theme}: Add application did not open`);
  // A bumped seq hands the view back to the Shell, so Add a job opens again.
  const c2 = new apps.Component({ ...base, view: 'addjob' });
  if (!c2.renderVals().isAdd) bad('AppsScreen', `${theme}: the Shell could not open Add a job`);
  c2.renderVals().goBoard();
  if (c2.renderVals().isAdd) bad('AppsScreen', `${theme}: Add a job would not close`);
  c2.props = { ...c2.props, seq: '1' };
  if (!c2.renderVals().isAdd) bad('AppsScreen', `${theme}: Add a job would not open a second time`);
  // The sidebar, Settings, Usage and the empty board all reach another screen.
  for (const [i, want] of [[0, 'discover'], [2, 'referrals'], [3, 'resume'], [4, 'activity']]) {
    let got = null;
    const v = render('AppsScreen', apps, { ...base, go: id => { got = id; } }, null);
    v.nav[i].go();
    if (got !== want) bad('AppsScreen', `${theme}: sidebar row ${i} opened ${got}, want ${want}`);
  }
  if (!apps.markup.includes('onClick="{{ goQueue }}"'))
    bad('AppsScreen', 'no button calls goQueue');
  for (const [key, want] of [['goSettings', 'settings'], ['goUsage', 'usage'],
    ['goDiscover', 'discover'], ['goFacts', 'factsNew'], ['goFacts2', 'facts'],
    ['goMaster', 'master'], ['goSent', 'sent'], ['goQueue', 'queue']]) {
    let got = null;
    render('AppsScreen', apps, { ...base, go: id => { got = id; } }, null)[key]();
    if (got !== want) bad('AppsScreen', `${theme}: ${key} opened ${got}, want ${want}`);
  }
  // Each of the 4 buttons that leaves this screen is wired to its own handler.
  for (const [label, h] of [['Save', 'goFacts'], ['Show all 24 answers', 'goFacts2'],
    ['Open your master resume', 'goMaster'], ['See the form it sent', 'goSent']]) {
    if (!apps.markup.includes(`onClick="{{ ${h} }}">${label}</button>`))
      bad('AppsScreen', `no ${label} button calls ${h}`);
  }
  // A card with a form open in Chrome opens the live view. Every other card
  // opens the application, as it did before batch 4.
  for (const [company, want] of [['Halcyon Labs', 'live'], ['Brightwave', 'live'], ['Lumen Health', null]]) {
    let got = null;
    const c = new apps.Component({ ...base, go: id => { got = id; } });
    const card = c.renderVals().columns.flatMap(col => col.cards).find(k => k.c === company);
    if (!card) { bad('AppsScreen', `${theme}: no card for ${company}`); continue; }
    card.open();
    if (got !== want) bad('AppsScreen', `${theme}: the ${company} card opened ${got}, want ${want}`);
    if (want === null && !c.renderVals().isDetail)
      bad('AppsScreen', `${theme}: the ${company} card opened no application`);
  }
  // The Shell draws Casey for every screen, so the embedded copy draws no bubble.
  if (!render('AppsScreen', apps, base, null).bubble)
    bad('AppsScreen', `${theme}: the canvas board lost its Casey bubble`);
  if (render('AppsScreen', apps, { ...base, go: () => {} }, null).bubble)
    bad('AppsScreen', `${theme}: the embedded screen draws a second Casey bubble`);
  if (render('AppsScreen', apps, { ...base, narrow: 'true' }, null).H !== '680px')
    bad('AppsScreen', `${theme}: the narrow window is not 680px tall`);
}
// The dummy data agrees with Discover: same company, role and score.
{
  const dv = render('Shell', shell, { theme: 'light', state: 'populated', job: 'northwind', casey: 'closed', chrome: 'true', search: 'false', narrow: 'false', screen: 'discover' }, null);
  const av = render('AppsScreen', apps, { theme: 'light', view: 'board', state: 'rejected', narrow: 'false' }, null);
  for (const card of av.columns.flatMap(c => c.cards)) {
    const row = allRows(dv).find(r => r.c === card.c);
    if (!row) {
      if (card.s !== '–') bad('AppsScreen', `${card.c} is not in Discover but carries a score`);
      continue;
    }
    if (row.t !== card.t) bad('AppsScreen', `${card.c}: Discover says ${row.t}, Applications says ${card.t}`);
    if (String(row.s) !== String(card.s)) bad('AppsScreen', `${card.c}: score ${row.s} in Discover, ${card.s} in Applications`);
  }
}

// 3c. ApplyScreen: every view, every state, and every click out of it.
const apply = mods['ApplyScreen.dc.html'];
const APPLYSTATE = ['watching', 'control', 'code', 'captcha', 'blocked', 'sent', 'unconfirmed',
  'closed', 'loading', 'empty', 'reveal', 'accempty', 'accerror'];
for (const theme of ['light', 'dark']) {
  const base = { theme, view: 'live', state: 'watching', narrow: 'false' };
  for (const view of ['live', 'queue', 'accounts']) {
    for (const state of APPLYSTATE) {
      const v = render('ApplyScreen', apply, { ...base, view, state }, null);
      if (!v) continue;
      if (v.nav.length !== 5) bad('ApplyScreen', `${view}/${state}: ${v.nav.length} sidebar rows, want 5`);
      const panes = [v.isLive, v.isQueue, v.isAccounts].filter(Boolean).length;
      if (panes !== 1) bad('ApplyScreen', `${view}/${state}: ${panes} views drawn, want 1`);
      if (view !== 'live' && (v.showTabs || v.showAddr || v.showLog))
        bad('ApplyScreen', `${view}/${state}: the live view's own chrome leaked in`);
      if (!v.head || !v.head.t) bad('ApplyScreen', `${view}/${state}: no header`);
      for (const a of v.head.acts) {
        if (typeof a.go !== 'function') bad('ApplyScreen', `${view}/${state}: ${a.label} has no handler`);
      }
    }
  }
  // Watching and Take control swap, both ways, and nothing is sent either way.
  {
    const c = new apply.Component(base);
    const v0 = c.renderVals();
    if (v0.head.pill !== 'Watching') bad('ApplyScreen', `${theme}: the live view does not open on Watching`);
    const take = v0.head.acts.find(a => a.label === 'Take control');
    if (!take) { bad('ApplyScreen', `${theme}: no Take control`); } else {
      take.go();
      const v1 = c.renderVals();
      if (!v1.taken || v1.head.pill !== 'You have control')
        bad('ApplyScreen', `${theme}: Take control did not hand the page over`);
      if (v1.head.acts[0].label !== 'Hand back')
        bad('ApplyScreen', `${theme}: the button did not become Hand back`);
      if (v1.foot.t !== 'You have control.') bad('ApplyScreen', `${theme}: the strip still reads as watching`);
      v1.head.acts[0].go();
      const v2 = c.renderVals();
      if (v2.taken || v2.head.pill !== 'Watching') bad('ApplyScreen', `${theme}: Hand back did not return it`);
    }
  }
  // Every way out of the 3 views.
  for (const [view, key, want] of [
    ['live', 'goQueue', 'queue'], ['live', 'goApps', 'applications'],
    ['live', 'goAccounts', 'accounts'], ['live', 'goDiscover', 'discover'],
    ['queue', 'goSettings', 'settings'], ['accounts', 'goUsage', 'usage']
  ]) {
    let got = null;
    render('ApplyScreen', apply, { ...base, view, go: id => { got = id; } }, null)[key]();
    if (got !== want) bad('ApplyScreen', `${theme}: ${key} opened ${got}, want ${want}`);
  }
  for (const [i, want] of NAVID.entries()) {
    let got = null;
    render('ApplyScreen', apply, { ...base, go: id => { got = id; } }, null).nav[i].go();
    if (got !== want) bad('ApplyScreen', `${theme}: sidebar row ${i} opened ${got}, want ${want}`);
  }
  if (!apply.markup.includes('onClick="{{ goQueue }}"'))
    bad('ApplyScreen', 'no button calls goQueue');
  // Queue, and Accounts, which the live view's step log reaches.
  {
    let got = null;
    const qv = render('ApplyScreen', apply, { ...base, view: 'queue', go: id => { got = id; } }, null);
    if (qv.head.t !== 'Queue') bad('ApplyScreen', `${theme}: the queue header reads ${qv.head.t}`);
    if (qv.q.rows.length !== 5) bad('ApplyScreen', `${theme}: Queue holds ${qv.q.rows.length} jobs, want 5`);
    const av = render('ApplyScreen', apply, { ...base, view: 'accounts', go: id => { got = id; } }, null);
    av.head.acts[0].go();
    if (got !== 'settings') bad('ApplyScreen', `${theme}: Accounts does not go back to Settings`);
    // Watch, and Solve it, on a row of the queue open the live view.
    for (const r of qv.q.rows) {
      if (typeof r.go !== 'function') { bad('ApplyScreen', `${theme}: ${r.t} has no Watch handler`); continue; }
      got = null; r.go();
      if (got !== 'live') bad('ApplyScreen', `${theme}: Watch on ${r.t} opened ${got}`);
    }
    // Each row folds its own steps open, and folds them away again.
    const c = new apply.Component({ ...base, view: 'queue' });
    const shut = c.renderVals().q.rows.find(r => !r.open);
    shut.toggle();
    if (!c.renderVals().q.rows.find(r => r.t === shut.t).open)
      bad('ApplyScreen', `${theme}: the steps of ${shut.t} would not open`);
  }
  // A run in the inbox opens the live view. A scan has no form to show.
  {
    let got = null;
    const v = render('ApplyScreen', apply, { ...base, go: id => { got = id; } }, null);
    const work = v.runGroups.find(g => g.label === 'Working');
    work.rows[0].go();
    if (got !== 'live') bad('ApplyScreen', `${theme}: the Working row opened ${got}`);
    got = null;
    v.runGroups.find(g => g.label === 'Done').rows.find(r => r.t === 'Scan').go();
    if (got !== null) bad('ApplyScreen', `${theme}: a scan row opened ${got}`);
  }
  // Accounts: Reveal shows the password, and Hide puts it back.
  {
    const c = new apply.Component({ ...base, view: 'accounts' });
    const row = c.renderVals().acc.rows[1];
    if (row.shown || row.pw.indexOf('•') < 0) bad('ApplyScreen', `${theme}: a password starts revealed`);
    row.toggle();
    const r2 = c.renderVals().acc.rows[1];
    if (!r2.shown || r2.btn !== 'Hide') bad('ApplyScreen', `${theme}: Reveal showed nothing`);
    r2.toggle();
    if (c.renderVals().acc.rows[1].shown) bad('ApplyScreen', `${theme}: Hide left it revealed`);
    if (!render('ApplyScreen', apply, { ...base, view: 'accounts', state: 'accempty' }, null).acc.empty)
      bad('ApplyScreen', `${theme}: the empty Accounts state is not empty`);
  }
  // The Shell draws Casey for every screen, so the embedded copy draws no bubble.
  if (!render('ApplyScreen', apply, base, null).bubble)
    bad('ApplyScreen', `${theme}: the canvas board lost its Casey bubble`);
  if (render('ApplyScreen', apply, { ...base, go: () => {} }, null).bubble)
    bad('ApplyScreen', `${theme}: the embedded screen draws a second Casey bubble`);
  if (render('ApplyScreen', apply, { ...base, narrow: 'true' }, null).H !== '680px')
    bad('ApplyScreen', `${theme}: the narrow window is not 680px tall`);
}
// The job being typed, and every job in the queue, is a job from Discover with
// the same company and role. ApplyScreen shows no score, so the score is
// checked where it does show, on the Applications cards above.
{
  const dv = render('Shell', shell, { theme: 'light', state: 'populated', job: 'northwind', casey: 'closed', chrome: 'true', search: 'false', narrow: 'false', screen: 'discover' }, null);
  const roleOf = c => (allRows(dv).find(r => r.c === c) || {}).t;
  const qv = render('ApplyScreen', apply, { theme: 'light', view: 'queue', state: 'watching', narrow: 'false' }, null);
  for (const r of qv.q.rows) {
    const company = r.sub.split(' \u00b7 ')[0];
    const want = roleOf(company);
    if (!want) bad('ApplyScreen', `Queue holds ${company}, which is not in Discover`);
    else if (want !== r.t) bad('ApplyScreen', `${company}: Discover says ${want}, Queue says ${r.t}`);
  }
  for (const st of ['watching', 'code', 'blocked', 'closed']) {
    const lv = render('ApplyScreen', apply, { theme: 'light', view: 'live', state: st, narrow: 'false' }, null);
    // The header reads "<role>, <company>", and a role can hold a comma itself.
    const parts = lv.head.t.split(', ');
    const company = parts[parts.length - 1], role = parts.slice(0, -1).join(', ');
    const want = roleOf(company);
    if (!want) bad('ApplyScreen', `${st}: the live view fills a form at ${company}, not in Discover`);
    else if (want !== role) bad('ApplyScreen', `${st}: Discover says ${want}, the live view says ${role}`);
  }
}

// 3d. RefScreen: every view, every state, and every click out of it.
const ref = mods['RefScreen.dc.html'];
const REFSTATE = ['default', 'wait', 'quota', 'empty', 'loading', 'signedout', 'notconnected',
  'restricted', 'pending'];
for (const theme of ['light', 'dark']) {
  const base = { theme, view: 'people', state: 'default', narrow: 'false', job: '', seq: '0' };
  for (const view of ['people', 'asks', 'ask', 'casey']) {
    for (const state of REFSTATE) {
      const v = render('RefScreen', ref, { ...base, view, state }, null);
      if (!v) continue;
      if (v.nav.length !== 5) bad('RefScreen', `${view}/${state}: ${v.nav.length} sidebar rows, want 5`);
      const panes = [v.isPeople, v.isAsks, v.isEmpty, v.isLoading, v.isOff].filter(Boolean).length;
      if (panes !== 1) bad('RefScreen', `${view}/${state}: ${panes} panes drawn, want 1`);
      if (v.showTabs !== !(v.isEmpty || v.isLoading || v.isOff))
        bad('RefScreen', `${view}/${state}: the People and Asks switch is on the wrong view`);
      for (const g of v.groups) {
        for (const x of g.people) {
          if (x.hasRead && typeof x.open !== 'function')
            bad('RefScreen', `${view}/${state}: ${x.n} has no read handler`);
        }
      }
    }
  }
  // The People and Asks switch, both ways.
  {
    const c = new ref.Component(base);
    if (!c.renderVals().isPeople) bad('RefScreen', `${theme}: Referrals does not open on People`);
    c.renderVals().tabs[1].pick();
    const v1 = c.renderVals();
    if (!v1.isAsks || v1.isPeople) bad('RefScreen', `${theme}: Asks did not open`);
    if (v1.tabs[1].on !== 'true' || v1.tabs[0].on === 'true')
      bad('RefScreen', `${theme}: the switch does not mark Asks`);
    if (v1.asks.length !== 8) bad('RefScreen', `${theme}: ${v1.asks.length} asks, want 8`);
    c.renderVals().tabs[0].pick();
    if (!c.renderVals().isPeople) bad('RefScreen', `${theme}: People did not come back`);
  }
  // Read the note, Read the invite: the exact words, then Close.
  for (const [where, who, want] of [['people', 'Rhea N.', 'Mira K.'], ['people', 'Dev P.', 'Jonas B.'],
    ['asks', 'Neel T.', 'Jonas B.']]) {
    const c = new ref.Component(base);
    if (where === 'asks') c.renderVals().tabs[1].pick();
    const row = where === 'asks'
      ? c.renderVals().asks.find(a => a.n === who)
      : c.renderVals().groups.flatMap(g => g.people).find(x => x.n === who);
    if (!row.hasRead) { bad('RefScreen', `${theme}: ${who} has nothing to read`); continue; }
    row.open();
    const v = c.renderVals();
    if (!v.isAsk) bad('RefScreen', `${theme}: ${row.readLabel} on ${who} opened no dialog`);
    if (v.ask.n !== want) bad('RefScreen', `${theme}: it opened ${v.ask.n}, want ${want}`);
    if (!v.ask.msgs.length || !v.ask.hist.length)
      bad('RefScreen', `${theme}: the ${want} dialog shows no words and no history`);
    c.renderVals().closeAsk();
    const v2 = c.renderVals();
    if (v2.isAsk || !v2.isPeople) bad('RefScreen', `${theme}: Close did not reach People`);
  }
  // Apply now opens the wait panel, and Keep waiting closes it. Only the job that
  // is still waiting has the button.
  {
    const c = new ref.Component(base);
    const withApply = c.renderVals().groups.filter(g => g.hasApply);
    if (withApply.length !== 1) bad('RefScreen', `${theme}: ${withApply.length} groups offer Apply now, want 1`);
    if (c.renderVals().groups.some(g => g.waitOpen)) bad('RefScreen', `${theme}: a wait panel starts open`);
    c.renderVals().groups.find(g => g.hasApply).openWait();
    const v = c.renderVals();
    const open = v.groups.filter(g => g.waitOpen);
    if (open.length !== 1 || !open[0].hasApply)
      bad('RefScreen', `${theme}: Apply now opened ${open.length} wait panels`);
    open[0].closeWait();
    if (c.renderVals().groups.some(g => g.waitOpen)) bad('RefScreen', `${theme}: Keep waiting left it open`);
    if (!render('RefScreen', ref, { ...base, state: 'wait' }, null).groups.some(g => g.waitOpen))
      bad('RefScreen', `${theme}: the canvas board for the wait panel draws none`);
  }
  // The group of the job whose Referral step you pressed goes first.
  {
    const order = render('RefScreen', ref, base, null).groups.map(g => g.t);
    for (const [job, first] of [['lumen', 'Backend Engineer, Payments'], ['oakridge', 'Backend Engineer'],
      ['halcyon', 'AI Engineer'], ['northwind', 'Forward Deployed Engineer']]) {
      const g = render('RefScreen', ref, { ...base, job }, null).groups;
      if (g[0].t !== first) bad('RefScreen', `${theme}: job ${job} put ${g[0].t} first`);
      if (g.length !== order.length) bad('RefScreen', `${theme}: job ${job} lost a group`);
    }
    if (render('RefScreen', ref, { ...base, job: '' }, null).groups.map(g => g.t).join() !== order.join())
      bad('RefScreen', `${theme}: no job reorders the groups anyway`);
  }
  // A new landing bumps seq, so the ask dialog closes and People opens again.
  {
    const c = new ref.Component(base);
    c.renderVals().tabs[1].pick();
    c.renderVals().asks[0].open();
    if (!c.renderVals().isAsk) bad('RefScreen', `${theme}: the ask dialog did not open`);
    c.props = { ...c.props, seq: '1' };
    const v = c.renderVals();
    if (v.isAsk || !v.isPeople) bad('RefScreen', `${theme}: landing again did not reach People`);
  }
  // The sidebar, Settings, Usage and the empty state all reach another screen.
  for (const [i, want] of NAVID.entries()) {
    let got = null;
    render('RefScreen', ref, { ...base, go: id => { got = id; } }, null).nav[i].go();
    if (got !== want) bad('RefScreen', `${theme}: sidebar row ${i} opened ${got}, want ${want}`);
  }
  if (!ref.markup.includes('onClick="{{ goQueue }}"'))
    bad('RefScreen', 'no button calls goQueue');
  for (const [key, want] of [['goSettings', 'settings'], ['goUsage', 'usage'],
    ['goDiscover', 'discover'], ['goRefs', 'referrals'], ['goSetRef', 'setref'],
    ['goLiveNow', 'live'], ['goQueue', 'queue']]) {
    let got = null;
    render('RefScreen', ref, { ...base, go: id => { got = id; } }, null)[key]();
    if (got !== want) bad('RefScreen', `${theme}: ${key} opened ${got}, want ${want}`);
  }
  // The wait panel and the LinkedIn caps both name a row in Settings, Referrals,
  // and Apply now sends the form, so it opens the live view.
  for (const [label, h] of [['Change the wait in Settings, Referrals', 'goSetRef'],
    ['Where these limits come from', 'goSetRef'], ['Apply now', 'goLiveNow'],
    ['Open Discover', 'goDiscover']]) {
    if (!ref.markup.includes(`onClick="{{ ${h} }}">${label}</button>`))
      bad('RefScreen', `no ${label} button calls ${h}`);
  }
  // The run in the inbox that is typing a form opens the live view. A referral
  // ask has no form, so its row stays inert.
  {
    let got = null;
    const v = render('RefScreen', ref, { ...base, go: id => { got = id; } }, null);
    const work = v.runGroups.find(g => g.label === 'Working');
    work.rows.find(r => r.t === 'Halcyon Labs').go();
    if (got !== 'live') bad('RefScreen', `${theme}: the row typing a form opened ${got}`);
    got = null;
    work.rows.find(r => r.t === '3 referral asks').go();
    if (got !== null) bad('RefScreen', `${theme}: a referral ask row opened ${got}`);
  }
  // The Shell draws Casey for every screen, so the embedded copy draws no bubble.
  if (!render('RefScreen', ref, base, null).bubble)
    bad('RefScreen', `${theme}: the canvas board lost its Casey bubble`);
  if (render('RefScreen', ref, { ...base, go: () => {} }, null).bubble)
    bad('RefScreen', `${theme}: the embedded screen draws a second Casey bubble`);
  if (render('RefScreen', ref, { ...base, narrow: 'true' }, null).H !== '680px')
    bad('RefScreen', `${theme}: the narrow window is not 680px tall`);
}
// Every company and role on Referrals is a job from Discover, with the same
// score, and every ask names a job that has a group.
{
  const dv = render('Shell', shell, { theme: 'light', state: 'populated', job: 'northwind', casey: 'closed', chrome: 'true', search: 'false', narrow: 'false', screen: 'discover' }, null);
  const rv = render('RefScreen', ref, { theme: 'light', view: 'people', state: 'default', narrow: 'false' }, null);
  for (const g of rv.groups) {
    const company = g.sub.split(' · ')[0];
    const row = allRows(dv).find(r => r.c === company);
    if (!row) { bad('RefScreen', `the group for ${company} is not a job in Discover`); continue; }
    if (row.t !== g.t) bad('RefScreen', `${company}: Discover says ${row.t}, Referrals says ${g.t}`);
    if (String(row.s) !== g.s) bad('RefScreen', `${company}: score ${row.s} in Discover, ${g.s} in Referrals`);
  }
  const av = render('RefScreen', ref, { theme: 'light', view: 'asks', state: 'default', narrow: 'false' }, null);
  const people = new Set(rv.groups.flatMap(g => g.people).map(x => x.n));
  for (const a of av.asks) {
    const [role, company] = a.job.split(' · ');
    const g = rv.groups.find(x => x.sub.split(' · ')[0] === company);
    if (!g) { bad('RefScreen', `the ask for ${a.n} names ${company}, which has no group`); continue; }
    if (g.t !== role) bad('RefScreen', `${a.n}: the ask says ${role}, the group says ${g.t}`);
    if (!people.has(a.n)) bad('RefScreen', `${a.n} is on an ask but in nobody's group`);
  }
}

// 3e. CaseyScreen: every chat, both panel widths, and every click in the panel.
const casey = mods['CaseyScreen.dc.html'];
const CVIEW = ['work', 'job', 'new', 'rule', 'auto', 'model', 'working', 'needs',
  'failed', 'nomodel', 'loading'];
// What each face opens: 4 chats in the rail, 3 under Show older conversations.
const FACE = ['work', 'job', 'needs', 'rule'];
// The same 4 chats as rows in the 216 px list, in the order that list draws them.
const LISTCHAT = ['work', 'needs', 'job', 'rule'];
const OLDFACE = ['working', 'failed', 'nomodel'];
for (const theme of ['light', 'dark']) {
  const base = { theme, view: 'work', panel: 'rail', narrow: 'false', seq: '0' };
  if (/<dc-import name="Shell"/.test(casey.markup))
    bad('CaseyScreen', 'the panel draws a Shell, which draws the panel again');
  // Every handler below is wired to a button in the markup, not only computed.
  for (const h of ['th.pick', 'r.pick', 'o.pick', 'newChat', 'toggleBig', 'collapseList',
    'minimize', 'toggleOld', 'b.toggle', 'bt.go', 'a.go', 'ar.pick', 'md.pick',
    'openAuto', 'openModel']) {
    if (!casey.markup.includes(`onClick="{{ ${h} }}"`))
      bad('CaseyScreen', `no button calls ${h}`);
  }
  for (const view of CVIEW) {
    for (const panel of ['rail', 'list', 'big']) {
      const v = render('CaseyScreen', casey, { ...base, view, panel }, null);
      if (!v) continue;
      if (!v.head || !v.head.title) bad('CaseyScreen', `${view}/${panel}: no header`);
      if (!v.blocks.length) bad('CaseyScreen', `${view}/${panel}: the chat is empty`);
      if (v.railMode === v.listMode) bad('CaseyScreen', `${view}/${panel}: ${v.railMode ? 2 : 0} chat lists`);
      // Stop replaces Send only while a turn is running.
      if (v.working !== (view === 'working')) bad('CaseyScreen', `${view}/${panel}: Stop is wrong`);
      if (v.working === v.idle) bad('CaseyScreen', `${view}/${panel}: Stop and Send both show`);
      for (const b of v.blocks) {
        for (const bt of b.btns) {
          if (typeof bt.go !== 'function') bad('CaseyScreen', `${view}: ${bt.t} has no handler`);
        }
        for (const a of b.chips) {
          if (typeof a.go !== 'function') bad('CaseyScreen', `${view}: the chip ${a.t} has no handler`);
        }
      }
    }
  }
  // The 4 faces in the rail, and the same 4 chats as rows in the list.
  for (const [i, want] of FACE.entries()) {
    const c = new casey.Component(base);
    c.renderVals().threads[i].pick();
    if (c.renderVals().view !== want)
      bad('CaseyScreen', `${theme}: rail face ${i} opened ${c.renderVals().view}, want ${want}`);
    const c2 = new casey.Component({ ...base, panel: 'list' });
    c2.renderVals().rows[i].pick();
    if (c2.renderVals().view !== LISTCHAT[i])
      bad('CaseyScreen', `${theme}: chat row ${i} opened ${c2.renderVals().view}, want ${LISTCHAT[i]}`);
  }
  for (const [i, want] of OLDFACE.entries()) {
    for (const [key, panel] of [['older', 'rail'], ['oldRows', 'list']]) {
      const c = new casey.Component({ ...base, panel });
      c.renderVals()[key][i].pick();
      if (c.renderVals().view !== want)
        bad('CaseyScreen', `${theme}: ${key} ${i} opened ${c.renderVals().view}, want ${want}`);
    }
  }
  // The job chat puts its own face first, so the same 4 chats stay reachable.
  {
    const got = render('CaseyScreen', casey, { ...base, view: 'job' }, null).threads.map(t => t.to);
    if (got.join() !== 'job,work,needs,rule')
      bad('CaseyScreen', `${theme}: the job chat lists ${got.join()}`);
  }
  // New chat, from the rail and from the list.
  {
    const c = new casey.Component(base);
    c.renderVals().newChat();
    if (c.renderVals().view !== 'new') bad('CaseyScreen', `${theme}: New chat opened ${c.renderVals().view}`);
    if (!c.renderVals().blocks.some(b => b.isEmpty)) bad('CaseyScreen', `${theme}: the new chat is not empty`);
  }
  // Expand widens the panel, and shrinks it back to the rail.
  {
    const c = new casey.Component(base);
    if (c.renderVals().panelW !== '452px') bad('CaseyScreen', `${theme}: the rail panel is ${c.renderVals().panelW}`);
    c.renderVals().toggleBig();
    const v = c.renderVals();
    if (v.panel !== 'big' || v.panelW !== '916px') bad('CaseyScreen', `${theme}: Expand gave ${v.panelW}`);
    if (!v.listMode) bad('CaseyScreen', `${theme}: the expanded panel shows no chat list`);
    if (v.expandIcon !== 'minus') bad('CaseyScreen', `${theme}: the expanded panel still says Expand`);
    v.toggleBig();
    if (c.renderVals().panel !== 'rail') bad('CaseyScreen', `${theme}: Shrink left it at ${c.renderVals().panel}`);
    // The list collapses to the rail on its own.
    const c2 = new casey.Component({ ...base, panel: 'list' });
    c2.renderVals().collapseList();
    if (!c2.renderVals().railMode) bad('CaseyScreen', `${theme}: the list would not collapse`);
  }
  // Show older conversations starts folded, opens, and folds again. The Shell
  // used to draw this fold itself; the panel is the only copy now.
  {
    const c = new casey.Component({ ...base, panel: 'list' });
    if (c.renderVals().oldOpen) bad('CaseyScreen', `${theme}: the older chats start open`);
    c.renderVals().toggleOld();
    if (!c.renderVals().oldOpen)
      bad('CaseyScreen', `${theme}: Show older conversations did not open`);
    c.renderVals().toggleOld();
    if (c.renderVals().oldOpen) bad('CaseyScreen', `${theme}: it did not fold again`);
    const c2 = new casey.Component({ ...base, panel: 'rail' });
    c2.renderVals().toggleOld();
    if (!c2.renderVals().oldOpen) bad('CaseyScreen', `${theme}: the rail fold did not open`);
    if (!casey.markup.includes('title="Show older conversations"'))
      bad('CaseyScreen', 'the rail draws no Show older conversations fold');
  }
  // The Needs you card opens the live view: the same run the Shell's inbox opens.
  for (const [view, label, want] of [['needs', 'Open the live view', 'live'],
    ['failed', 'Paste a new key', 'settings'], ['nomodel', 'Open Settings, AI providers', 'settings']]) {
    let got = null;
    const v = render('CaseyScreen', casey, { ...base, view, go: id => { got = id; } }, null);
    const btn = v.blocks.flatMap(b => b.btns).find(b => b.t === label);
    if (!btn) { bad('CaseyScreen', `${theme}: ${view} has no ${label}`); continue; }
    btn.go();
    if (got !== want) bad('CaseyScreen', `${theme}: ${label} opened ${got}, want ${want}`);
  }
  // A chip that is a question another screen answers opens that screen.
  for (const [view, label, want] of [['job', 'Who can refer me?', 'referrals'],
    ['new', 'Find backend jobs in Bengaluru', 'discover'],
    ['new', 'What did this week cost?', 'usage']]) {
    let got = null;
    const v = render('CaseyScreen', casey, { ...base, view, go: id => { got = id; } }, null);
    const chip = v.blocks.flatMap(b => b.chips).find(a => a.t === label);
    if (!chip) { bad('CaseyScreen', `${theme}: ${view} has no chip ${label}`); continue; }
    chip.go();
    if (got !== want) bad('CaseyScreen', `${theme}: the chip ${label} opened ${got}, want ${want}`);
  }
  // The 2 chips on the composer open their menus, 1 at a time, and pick a value.
  {
    const c = new casey.Component(base);
    if (c.renderVals().autoOpen || c.renderVals().modelOpen)
      bad('CaseyScreen', `${theme}: a menu starts open`);
    c.renderVals().openAuto();
    if (!c.renderVals().autoOpen) bad('CaseyScreen', `${theme}: the autonomy chip opened no menu`);
    c.renderVals().openModel();
    const v = c.renderVals();
    if (!v.modelOpen || v.autoOpen) bad('CaseyScreen', `${theme}: both menus are open`);
    if (v.provRows.length !== 6) bad('CaseyScreen', `${theme}: ${v.provRows.length} providers, want 6`);
    const opus = v.provRows[0].models.find(m => m.t === 'Opus 5.5');
    opus.pick();
    const v2 = c.renderVals();
    if (v2.modelOpen) bad('CaseyScreen', `${theme}: the model menu stayed open`);
    if (!v2.provRows[0].models.find(m => m.t === 'Opus 5.5').on)
      bad('CaseyScreen', `${theme}: the model did not change`);
    if (c.renderVals().autoName !== 'Autopilot') bad('CaseyScreen', `${theme}: v0.1.0 does not start at Autopilot`);
    c.renderVals().openAuto();
    c.renderVals().autoRows.find(r => r.t === 'No sending').pick();
    const v3 = c.renderVals();
    if (v3.autoOpen) bad('CaseyScreen', `${theme}: the autonomy menu stayed open`);
    if (v3.autoName !== 'No sending') bad('CaseyScreen', `${theme}: the chip reads ${v3.autoName}`);
  }
  // Minimize hands the window back to the Shell.
  {
    let closed = false;
    render('CaseyScreen', casey, { ...base, close: () => { closed = true; } }, null).minimize();
    if (!closed) bad('CaseyScreen', `${theme}: Minimize did not close the panel`);
  }
  // The Shell bumps seq when it opens a chat itself, so Ask Casey always wins.
  {
    const c = new casey.Component(base);
    c.renderVals().threads[1].pick();
    if (c.renderVals().view !== 'job') bad('CaseyScreen', `${theme}: the job face did not open`);
    c.props = { ...c.props, view: 'work', seq: '1' };
    if (c.renderVals().view !== 'work') bad('CaseyScreen', `${theme}: the Shell could not open another chat`);
  }
  // At the narrowest window the panel stays by the side and Expand is hidden.
  {
    const v = render('CaseyScreen', casey, { ...base, narrow: 'true', panel: 'big' }, null);
    if (v.H !== '680px') bad('CaseyScreen', `${theme}: the narrow window is not 680px tall`);
    if (v.panel !== 'rail' || v.panelW !== '452px') bad('CaseyScreen', `${theme}: the narrow panel is ${v.panelW}`);
    if (v.showExpand) bad('CaseyScreen', `${theme}: Expand shows at 1024`);
  }
  // The banner on Discover pushes the panel down, as it did in batch 1.
  if (render('CaseyScreen', casey, { ...base, top: '58px' }, null).topPx !== '58px')
    bad('CaseyScreen', `${theme}: the panel ignores the banner`);
}

// 3f. UsageScreen: every view, both tab strips, and every click out of it.
const usage = mods['UsageScreen.dc.html'];
const UVIEW = ['usage', 'usageMonth', 'usageEmpty', 'usageLoading', 'usageError',
  'runs', 'runsFiltered', 'run', 'runNoLog', 'runsEmpty', 'runsLoading',
  'risk', 'riskPaused', 'riskEmpty', 'riskLoading', 'riskError',
  'sends', 'sendsOpen', 'sendsEmpty', 'sendsLoading', 'sendsError'];
for (const theme of ['light', 'dark']) {
  const base = { theme, view: 'usage', narrow: 'false', seq: '0' };
  // Every handler below is wired to a button in the markup, not only computed.
  for (const h of ['n.go', 'goSettings', 'goUsage', 'goQueue', 'r.go', 'o.pick', 'r.open',
    'g.toggle', 'closePane', 'toggleWarn']) {
    if (!usage.markup.includes(`onClick="{{ ${h} }}"`))
      bad('UsageScreen', `no button calls ${h}`);
  }
  for (const view of UVIEW) {
    const v = render('UsageScreen', usage, { ...base, view }, null);
    if (!v) continue;
    if (!v.title) bad('UsageScreen', `${view}: no header`);
    const body = [v.showUsage, v.showList, v.showRisk, v.isSkeleton, v.isNone, v.isDead]
      .filter(Boolean).length;
    if (body !== 1) bad('UsageScreen', `${view}: ${body} bodies show, want 1`);
    if (v.isUsage === v.isAct) bad('UsageScreen', `${view}: Usage and Activity both show`);
    if (v.isDead && (!v.deadT || !v.deadS || !v.deadB1 || !v.deadCode))
      bad('UsageScreen', `${view}: the failure names no cause or no fix`);
    if (v.hasPane && !(v.pane.t && v.pane.facts.length)) bad('UsageScreen', `${view}: the pane is empty`);
  }
  // The 3 Activity tabs switch, and each one keeps the seq it was pressed under.
  for (const [i, want] of [[0, 'runs'], [1, 'sends'], [2, 'risk']]) {
    const c = new usage.Component({ ...base, view: 'runs' });
    c.renderVals().tabs[i].pick();
    const v = c.renderVals();
    if (v.view !== want) bad('UsageScreen', `${theme}: tab ${i} opened ${v.view}, want ${want}`);
    if (!v.tabs[i].on) bad('UsageScreen', `${theme}: tab ${i} is not marked open`);
  }
  // The 3 spend buckets switch the chart, the tiles and both tables together.
  for (const [i, want, bars] of [[0, 'By day', 14], [1, 'By week', 4], [2, 'By month', 2]]) {
    const c = new usage.Component(base);
    c.renderVals().buckets[i].pick();
    const v = c.renderVals();
    if (v.buckets[i].l !== want) bad('UsageScreen', `${theme}: bucket ${i} is ${v.buckets[i].l}`);
    if (!v.buckets[i].on) bad('UsageScreen', `${theme}: ${want} is not marked open`);
    if (v.chart.bars.length !== bars)
      bad('UsageScreen', `${theme}: ${want} drew ${v.chart.bars.length} columns, want ${bars}`);
    if (!v.chart.alt || !v.chart.axis) bad('UsageScreen', `${theme}: ${want} has no chart text`);
    if (!v.tiles[0].v || !v.op.all.runs) bad('UsageScreen', `${theme}: ${want} left a table empty`);
  }
  // A run opens its step log, and the X closes it again.
  {
    const c = new usage.Component({ ...base, view: 'runs' });
    const row = c.renderVals().rows.find(r => r.alt.includes('Halcyon Labs'));
    if (!row) bad('UsageScreen', `${theme}: the runs list has no Halcyon Labs run`);
    else {
      row.open();
      const v = c.renderVals();
      if (v.view !== 'run' || !v.hasPane) bad('UsageScreen', `${theme}: a run opened ${v.view}`);
      if (!v.pane.hasLog || v.pane.log.length < 8)
        bad('UsageScreen', `${theme}: the step log has ${v.pane.log.length} steps`);
      if (!v.pane.log.some(l => l.t === 'Pressed Submit'))
        bad('UsageScreen', `${theme}: the step log names no point of no return`);
      c.renderVals().closePane();
      if (c.renderVals().view !== 'runs') bad('UsageScreen', `${theme}: the X did not close the pane`);
    }
  }
  // A send that nothing has proved opens what the app has read since.
  {
    const c = new usage.Component({ ...base, view: 'sends' });
    c.renderVals().rows[0].open();
    const v = c.renderVals();
    if (v.view !== 'sendsOpen' || !v.hasPane) bad('UsageScreen', `${theme}: a send opened ${v.view}`);
    c.renderVals().closePane();
    if (c.renderVals().view !== 'sends') bad('UsageScreen', `${theme}: the X left Sends`);
  }
  // The sidebar, Settings and Usage all reach another screen.
  for (const [i, want] of NAVID.entries()) {
    let got = null;
    render('UsageScreen', usage, { ...base, go: id => { got = id; } }, null).nav[i].go();
    if (got !== want) bad('UsageScreen', `${theme}: sidebar row ${i} opened ${got}, want ${want}`);
  }
  for (const [key, want] of [['goSettings', 'settings'], ['goUsage', 'usage'],
    ['goSetRef', 'setref'], ['goQueue', 'queue']]) {
    let got = null;
    render('UsageScreen', usage, { ...base, go: id => { got = id; } }, null)[key]();
    if (got !== want) bad('UsageScreen', `${theme}: ${key} opened ${got}, want ${want}`);
  }
  // Risk names the back-off rule, and that rule is a row in Settings, Referrals.
  if (!usage.markup.includes('onClick="{{ goSetRef }}">Change it</button>'))
    bad('UsageScreen', 'no Change it button calls goSetRef');
  // The empty list and the failure both name a Settings section for 4 views.
  for (const h of ['noneGo', 'deadGo2']) {
    if (!usage.markup.includes(`onClick="{{ ${h} }}"`)) bad('UsageScreen', `no button calls ${h}`);
  }
  for (const [view, key, want] of [['riskEmpty', 'noneGo', 'setref'],
    ['sendsEmpty', 'noneGo', 'applications'], ['usageError', 'deadGo2', 'setprivacy'],
    ['riskError', 'deadGo2', 'setref'], ['runsEmpty', 'noneGo', null],
    ['sendsError', 'deadGo2', null]]) {
    let got = null;
    render('UsageScreen', usage, { ...base, view, go: id => { got = id; } }, null)[key]();
    if (got !== want) bad('UsageScreen', `${theme}: ${view} ${key} opened ${got}, want ${want}`);
  }
  // Both runs in the inbox have a form open in Chrome, so both open the live view.
  for (const g of render('UsageScreen', usage, base, null).runGroups) {
    for (const r of g.rows) {
      let got = null;
      render('UsageScreen', usage, { ...base, go: id => { got = id; } }, null)
        .runGroups.find(x => x.label === g.label).rows.find(x => x.t === r.t).go();
      if (got !== 'live') bad('UsageScreen', `${theme}: the ${r.t} row opened ${got}, want live`);
    }
  }
  // The Shell bumps seq when it asks for a view itself, so the sidebar always wins.
  {
    const c = new usage.Component({ ...base, view: 'runs' });
    c.renderVals().tabs[2].pick();
    if (c.renderVals().view !== 'risk') bad('UsageScreen', `${theme}: the Risk tab did not open`);
    c.props = { ...c.props, view: 'runs', seq: '1' };
    if (c.renderVals().view !== 'runs')
      bad('UsageScreen', `${theme}: the Shell could not ask for the runs again`);
  }
  // At 1024 the lists drop a column and the sidebar holds icons alone.
  {
    const v = render('UsageScreen', usage, { ...base, view: 'runs', narrow: 'true' }, null);
    if (v.H !== '680px') bad('UsageScreen', `${theme}: the narrow window is ${v.H}`);
    if (v.listHead.length !== 5) bad('UsageScreen', `${theme}: the narrow list has ${v.listHead.length} columns`);
    if (v.wide || v.nav[0].count !== '') bad('UsageScreen', `${theme}: the narrow sidebar still shows labels`);
  }
}
// Every company a run or a send names is a company the app already knows. A
// scan names its sources and a Casey turn names the question, so those 2 kinds
// name no company.
{
  const NOCO = ['Find jobs', 'Casey answered'];
  const known = new Set();
  for (const f of ['Shell.dc.html', 'AppsScreen.dc.html']) {
    for (const m of src[f].matchAll(/[ct]: '([A-Z][^']{2,30})'/g)) known.add(m[1]);
  }
  const v = render('UsageScreen', usage, { theme: 'light', view: 'runs', narrow: 'false' }, null);
  const seen = new Set();
  for (const view of ['runs', 'runsFiltered', 'sends']) {
    for (const r of render('UsageScreen', usage, { theme: 'light', view, narrow: 'false' }, null).rows) {
      if (NOCO.includes(r.cells[0].t)) continue;
      const line = r.cells[0].s;
      const hit = [...known].find(c => line.includes(c));
      if (!hit) bad('UsageScreen', `${view}: "${line}" names no company another screen knows`);
      else seen.add(hit);
    }
  }
  if (seen.size < 6) bad('UsageScreen', `only ${seen.size} companies in the lists`);
  if (!v.rows.length) bad('UsageScreen', 'the runs list is empty');
}

// 3g. SetScreen: every section, every tab, every table and every click out.
const set = mods['SetScreen.dc.html'];
const SVIEW = ['general', 'models', 'modelsBad', 'search', 'searchSave', 'applying', 'rules',
  'referrals', 'mailbox', 'browser', 'browserGone', 'accounts', 'limits', 'privacy', 'delete',
  'about', 'find', 'loading', 'profile', 'profileEdit', 'profileEmpty', 'profileLoading',
  'master', 'masterError', 'facts', 'factsNew', 'factsEmpty', 'factsError'];
const SECTIONS = ['general', 'models', 'search', 'applying', 'facts', 'referrals', 'mailbox',
  'browser', 'accounts', 'limits', 'privacy', 'about'];
for (const theme of ['light', 'dark']) {
  const base = { theme, view: 'general', narrow: 'false', seq: '0' };
  // Every handler below is wired to a button in the markup, not only computed.
  for (const h of ['n.go', 'goSet', 'goUsage', 'goQueue', 'goFind', 'r.go', 'i.go', 'b.go',
    'f.go', 'o.pick', 'j.edit', 'r.toggle', 'c.remove', 'none.go', 'closeDelete']) {
    if (!set.markup.includes(`onClick="{{ ${h} }}"`))
      bad('SetScreen', `no button calls ${h}`);
  }
  for (const view of SVIEW) {
    const v = render('SetScreen', set, { ...base, view }, null);
    if (!v) continue;
    if (!v.title) bad('SetScreen', `${view}: no header`);
    const body = [v.isRows, v.isProfile, v.isMaster, v.isFacts, v.isFind, v.isSkel, v.isNone,
      v.isDelete].filter(Boolean).length;
    if (body !== 1) bad('SetScreen', `${view}: ${body} bodies show, want 1`);
    if (v.nav.length !== 5) bad('SetScreen', `${view}: ${v.nav.length} sidebar rows, want 5`);
    if (v.isDead && (!v.dead.t || !v.dead.s || !v.dead.btns.length || !v.dead.code))
      bad('SetScreen', `${view}: the failure names no cause, no fix or no code`);
    if (v.isNone && (!v.none.t || !v.none.b)) bad('SetScreen', `${view}: the empty state is bare`);
  }
  // The 11 sections plus Applicant details switch, 1 open at a time.
  {
    const groups = render('SetScreen', set, base, null).sideNav;
    const items = groups.flatMap(g => g.items);
    if (items.length !== 12) bad('SetScreen', `${theme}: ${items.length} sections, want 12`);
    if (groups.length !== 3) bad('SetScreen', `${theme}: ${groups.length} section groups, want 3`);
    for (const [i, want] of SECTIONS.entries()) {
      const c = new set.Component(base);
      c.renderVals().sideNav.flatMap(g => g.items)[i].go();
      const v = c.renderVals();
      const open = v.sideNav.flatMap(g => g.items).filter(x => x.cur === 'page');
      if (open.length !== 1) bad('SetScreen', `${theme}: ${open.length} sections marked open`);
      if (want === 'facts' ? !v.isFacts : !v.isRows)
        bad('SetScreen', `${theme}: section ${want} drew no pane`);
      if (!v.groups.length && want !== 'facts') bad('SetScreen', `${theme}: section ${want} is empty`);
    }
    // Applicant details is the only section with a dot, for the 3 guesses waiting.
    const dotted = items.filter(x => x.hasDot).map(x => x.l);
    if (dotted.length !== 1 || dotted[0] !== 'Applicant details')
      bad('SetScreen', `${theme}: ${dotted.length} sections carry a dot: ${dotted}`);
  }
  // Find a setting opens, lists 4, and each one opens the section it names.
  {
    const c = new set.Component(base);
    c.renderVals().goFind();
    const v = c.renderVals();
    if (!v.isFind) bad('SetScreen', `${theme}: / did not open Find a setting`);
    if (v.found.length !== 4) bad('SetScreen', `${theme}: Find lists ${v.found.length}, want 4`);
    for (const f of v.found) if (!f.t || !f.s || !f.where) bad('SetScreen', `${theme}: a found row is bare`);
    for (const i of [0, 1, 3]) {
      const c2 = new set.Component(base);
      c2.renderVals().goFind();
      c2.renderVals().found[i].go();
      const v2 = c2.renderVals();
      if (!v2.isRows || v2.title !== 'Applying')
        bad('SetScreen', `${theme}: the found setting ${i} opened ${v2.title}`);
    }
    // Sends is Activity's own tab, so that row leaves Settings.
    let got = null;
    const c3 = new set.Component({ ...base, go: id => { got = id; } });
    c3.renderVals().goFind();
    c3.renderVals().found[2].go();
    if (got !== 'sends') bad('SetScreen', `${theme}: the Sends row opened ${got}, want sends`);
  }
  // The 8 row buttons whose target the canvas draws.
  for (const [view, label, want, inside] of [
    ['applying', 'Open Applicant details', 'facts', true],
    ['applying', 'Edit', 'rules', true],
    ['privacy', 'Delete everything', 'delete', true],
    ['accounts', 'Open Accounts and codes', 'accounts', false],
    ['browser', 'Open Accounts and codes', 'accounts', false],
    ['accounts', 'Reveal a password', 'reveal', false],
    ['accounts', 'See the 16', 'accounts', false],
    ['referrals', 'Open Risk', 'risk', false],
    ['limits', 'Open Usage', 'usage', false]
  ]) {
    let got = null;
    const c = new set.Component({ ...base, view, go: id => { got = id; } });
    const b = c.renderVals().groups.flatMap(g => g.rows).flatMap(r => r.btns)
      .find(x => x.l === label);
    if (!b) { bad('SetScreen', `${theme}: ${view} has no ${label} button`); continue; }
    b.go();
    if (inside) {
      const v = c.renderVals();
      const now = v.isFacts ? 'facts' : v.isDelete ? 'delete'
        : v.groups.flatMap(g => g.rows).some(r => r.hasRule) ? 'rules' : '';
      if (now !== want) bad('SetScreen', `${theme}: ${label} opened ${now}, want ${want}`);
      if (got !== null) bad('SetScreen', `${theme}: ${label} also left the screen, for ${got}`);
    } else if (got !== want) {
      bad('SetScreen', `${theme}: ${label} opened ${got}, want ${want}`);
    }
  }
  // Every other row button names no screen, so it stays inert on purpose.
  {
    const named = new Set(['Open Applicant details', 'Edit', 'Delete everything',
      'Open Accounts and codes', 'Reveal a password', 'See the 16', 'Open Risk', 'Open Usage']);
    let live = 0;
    for (const view of SECTIONS.filter(s => s !== 'facts')) {
      for (const r of render('SetScreen', set, { ...base, view }, null).groups.flatMap(g => g.rows)) {
        for (const b of r.btns) if (typeof b.go !== 'function') bad('SetScreen', `${view}: ${b.l} has no go`);
          else if (named.has(b.l)) live++;
      }
    }
    if (live < 8) bad('SetScreen', `${theme}: only ${live} buttons reach a screen, want 8`);
  }
  // My resume: the 2 tabs switch, and Edit opens that job's bullet points.
  {
    const c = new set.Component({ ...base, view: 'profile' });
    const v = c.renderVals();
    if (v.tabs.length !== 2 || !v.hasTabs) bad('SetScreen', `${theme}: My resume has ${v.tabs.length} tabs`);
    if (v.hasNav) bad('SetScreen', `${theme}: My resume still draws the settings nav`);
    if (!v.nav[3].bg || v.nav[3].bg === 'transparent')
      bad('SetScreen', `${theme}: My resume is not marked open in the sidebar`);
    c.renderVals().tabs[1].pick();
    const m = c.renderVals();
    if (!m.isMaster || !m.tabs[1].on) bad('SetScreen', `${theme}: the Master resume tab did not open`);
    if (m.checks.length !== 3 || !m.checks.some(x => x.hasBtn))
      bad('SetScreen', `${theme}: the resume check is not 3 warnings with 1 to show`);
    if (!m.masterNote.includes('Version 7')) bad('SetScreen', `${theme}: the master resume names no version`);
    c.renderVals().tabs[0].pick();
    if (!c.renderVals().isProfile) bad('SetScreen', `${theme}: Your profile did not open again`);
    const c2 = new set.Component({ ...base, view: 'profile' });
    c2.renderVals().jobs[0].edit();
    const e = c2.renderVals();
    if (!e.jobs[0].open || e.jobs[1].open) bad('SetScreen', `${theme}: Edit opened the wrong job`);
    if (e.jobs[0].btn !== 'Done') bad('SetScreen', `${theme}: the open job's button reads ${e.jobs[0].btn}`);
    c2.renderVals().jobs[0].edit();
    if (c2.renderVals().jobs[0].open) bad('SetScreen', `${theme}: Done did not shut the job`);
  }
  // Applicant details: 2 tables, 13 answers, and Edit opens the box.
  {
    const v = render('SetScreen', set, { ...base, view: 'facts' }, null);
    if (v.factGroups.length !== 2) bad('SetScreen', `${theme}: ${v.factGroups.length} fact tables, want 2`);
    const rows = v.factGroups.flatMap(g => g.rows);
    if (rows.length !== 13) bad('SetScreen', `${theme}: ${rows.length} answers, want 13`);
    for (const r of rows) if (!r.q || !r.asked || !r.a || !r.from || !r.when)
      bad('SetScreen', `${theme}: the answer to "${r.q}" is missing a column`);
    const c = new set.Component({ ...base, view: 'facts' });
    const r0 = c.renderVals().factGroups[0].rows[0];
    if (r0.edit) bad('SetScreen', `${theme}: Applicant details opens with a box already open`);
    r0.toggle();
    const e = c.renderVals().factGroups[0].rows[0];
    if (!e.edit || e.btn !== 'Done') bad('SetScreen', `${theme}: Edit did not open the box`);
    // The answer corrected in Questions to answer arrives open, and says so.
    const nv = render('SetScreen', set, { ...base, view: 'factsNew' }, null);
    if (!nv.factGroups[0].rows[0].edit) bad('SetScreen', `${theme}: the corrected answer is not open`);
    if (!nv.factsLead.includes('Questions to answer'))
      bad('SetScreen', `${theme}: the corrected answer does not say where it came from`);
    // No form has asked anything yet, so the empty state opens Applications.
    let got = null;
    render('SetScreen', set, { ...base, view: 'factsEmpty', go: id => { got = id; } }, null).none.go();
    if (got !== 'applications') bad('SetScreen', `${theme}: the empty state opened ${got}`);
  }
  // The sidebar, Settings and Usage all reach another screen.
  for (const [i, want] of NAVID.entries()) {
    let got = null;
    render('SetScreen', set, { ...base, go: id => { got = id; } }, null).nav[i].go();
    if (got !== want) bad('SetScreen', `${theme}: sidebar row ${i} opened ${got}, want ${want}`);
  }
  for (const [key, want] of [['goSet', 'settings'], ['goUsage', 'usage'],
    ['goQueue', 'queue']]) {
    let got = null;
    render('SetScreen', set, { ...base, go: id => { got = id; } }, null)[key]();
    if (got !== want) bad('SetScreen', `${theme}: ${key} opened ${got}, want ${want}`);
  }
  // Off a canvas board there is no Shell, so My resume stays in this screen.
  {
    const c = new set.Component(base);
    c.renderVals().nav[3].go();
    if (!c.renderVals().isProfile) bad('SetScreen', `${theme}: the board did not open My resume`);
  }
  // Both runs in the inbox have a form open in Chrome, so both open the live view.
  for (const g of render('SetScreen', set, base, null).runGroups) {
    for (const r of g.rows) {
      let got = null;
      render('SetScreen', set, { ...base, go: id => { got = id; } }, null)
        .runGroups.find(x => x.label === g.label).rows.find(x => x.t === r.t).go();
      if (got !== 'live') bad('SetScreen', `${theme}: the ${r.t} row opened ${got}, want live`);
    }
  }
  // The Shell bumps seq when it asks for a view itself, so the sidebar always wins.
  {
    const c = new set.Component(base);
    c.renderVals().sideNav[2].items[4].go();
    if (c.renderVals().title !== 'About') bad('SetScreen', `${theme}: About did not open`);
    c.props = { ...c.props, view: 'general', seq: '1' };
    if (c.renderVals().title !== 'General')
      bad('SetScreen', `${theme}: the Shell could not ask for General again`);
  }
  // At 1024 the sidebar holds icons alone and the window is shorter.
  {
    const v = render('SetScreen', set, { ...base, narrow: 'true' }, null);
    if (v.H !== '680px') bad('SetScreen', `${theme}: the narrow window is ${v.H}`);
    if (v.wide || v.nav[0].count !== '') bad('SetScreen', `${theme}: the narrow sidebar still shows labels`);
  }
  // Every model named here is a 5.5 model: batch 8 renamed all 26.
  if (/Opus 4\.5|Sonnet 4\.5|Haiku 4\.5/.test(src['SetScreen.dc.html']))
    bad('SetScreen', 'a 4.5 model name is still on the screen');
}

// 4. Onboarding: every step the walk reaches, in both themes, with its next board.
const onb = mods['Onboarding.dc.html'];
const WALK = [['lang', ''], ['resume', 'drop'], ['resume', 'reading'], ['resume', 'read'],
  ['resume', 'error'], ['ai', 'detected'], ['ai', 'keybad'], ['ai', 'keyok'], ['prefs', 'places'],
  ['prefs', 'titles'], ['chrome', 'found'], ['chrome', 'missing'], ['mail', 'choose'],
  ['mail', 'imap'], ['li', ''], ['auto', ''], ['done', ''],
  ['build', 'start'], ['build', 'job'], ['build', 'edu'], ['build', 'review'], ['build', 'master']];
for (const theme of ['light', 'dark']) {
  for (const [step, v] of WALK) {
    const vals = render('Onboarding', onb, { theme, step, v }, null);
    if (!vals) continue;
    if (!vals.nextHref) bad('Onboarding', `${theme} ${step}/${v}: no next board`);
    else if (!src[vals.nextHref]) bad('Onboarding', `${theme} ${step}/${v}: next is ${vals.nextHref}, no such file`);
    for (const k of ['hrefBuild', 'hrefBuildJob', 'hrefBuildReview', 'backHref', 'hrefKeyBad', 'hrefKeyOk',
      'hrefReading', 'hrefResumeRead', 'hrefDrop', 'hrefChrome', 'hrefImap', 'hrefMail']) {
      if (!src[vals[k]]) bad('Onboarding', `${theme} ${step}/${v}: ${k} = ${vals[k]}, no such file`);
    }
    for (const pg of vals.pages || []) {
      if (pg.done && !src[pg.href]) bad('Onboarding', `${theme} ${step}/${v}: the ${pg.t} page links to ${pg.href}, no such file`);
    }
    for (const r of [...vals.before, ...vals.after]) {
      if (r.hasLink && !src[r.href]) bad('Onboarding', `${theme} ${step}/${v}: the ${r.name} row links to ${r.href}, no such file`);
    }
  }
}

// 5. The walk from step 1 to the app, following nextHref board by board.
for (const [first, label] of [['Main.dc.html', 'light'], ['OnbLanguageDark.dc.html', 'dark']]) {
  let at = first, hops = 0, seen = [];
  while (hops++ < 20) {
    seen.push(at);
    const m = src[at].match(/<dc-import name="Onboarding"[^>]*step="(\w+)" v="(\w*)"/);
    if (!m) break;
    const vals = render(at, mods[at] && onb, { theme: label, step: m[1], v: m[2] }, null);
    at = vals.nextHref;
    if (!src[at]) { bad('walk', `${label}: ${at} does not exist`); break; }
  }
  if (!seen.includes('OnbDone.dc.html') && !seen.includes('OnbDoneDark.dc.html'))
    bad('walk', `${label}: the walk never reaches Done. Visited ${seen.join(' -> ')}`);
  if (!at.startsWith('DiscoverEmpty')) bad('walk', `${label}: the walk ends at ${at}, want Discover's first scan`);
  console.log(`walk ${label}: ${seen.join(' -> ')} -> ${at}`);
}

// 6. The mockup bar: the theme switch, and every jump target.
const bar = mods['Bar.dc.html'];
let flipped = null;
const bv = render('Bar', bar, { where: 'x', theme: 'light', flip: t => { flipped = t; }, jumpHref: 'App.dc.html', jumpLabel: 'go' }, null);
bv.modes[1].pick();
if (flipped !== 'dark') bad('Bar', 'the Dark button does not flip the theme');
if (!bv.hasJump) bad('Bar', 'the jump link does not show when a target is given');
if (render('Bar', bar, { where: 'x', theme: 'light' }, null).hasJump) bad('Bar', 'the jump link shows with no target');

// 7. Each wrapper flips its own theme and hands it to the screen it holds.
for (const f of files) {
  if (!src[f].includes('flip="{{ flip }}"')) continue;
  const c = new mods[f].Component({});
  const start = c.renderVals().theme;
  c.renderVals().flip(start === 'light' ? 'dark' : 'light');
  if (c.renderVals().theme === start) bad(f, 'the theme switch does nothing');
  if (!/theme="\{\{ theme \}\}"/.test(mods[f].markup)) bad(f, 'the screen does not read the theme');
}

console.log(fail ? `\n${fail} failures` : `\n${files.length} artboards checked, no failures`);
process.exit(fail ? 1 : 0);
