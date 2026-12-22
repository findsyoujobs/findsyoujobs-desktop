// Every button in the mockup has a click, and every label fire meets does
// something without throwing. Prints the labels that fall to the plain sheet.
import fs from 'node:fs';
import path from 'node:path';
const ROOT = process.argv[2];
let fail = 0;
const bad = m => { fail++; console.log('FAIL ' + m); };
class DCLogic { constructor(p) { this.props = p; } setState(o) { this.state = { ...(this.state || {}), ...o }; } }
const SCREENS = ['ApplyScreen', 'AppsScreen', 'CaseyScreen', 'RefScreen', 'UsageScreen', 'SetScreen', 'Onboarding', 'Shell'];
const plain = new Set();
for (const f of fs.readdirSync(ROOT).filter(f => f.endsWith('.dc.html'))) {
  const src = fs.readFileSync(path.join(ROOT, f), 'utf8');
  const markup = src.slice(0, src.indexOf('<script type="text/x-dc"'));
  for (const m of markup.matchAll(/<button\b[^>]*>/g)) if (!m[0].includes('onClick=')) bad(`${f}: a button with no click: ${m[0].slice(0, 90)}`);
  const name = f.replace('.dc.html', '');
  if (!SCREENS.includes(name) || name === 'Shell') continue;
  const body = src.match(/<script type="text\/x-dc" data-dc-script data-props=(?:'[\s\S]*?'|"[\s\S]*?")>([\s\S]*?)<\/script>/)[1];
  const C = new Function('DCLogic', body + '\nreturn Component;')(DCLogic);
  const calls = [];
  const c = new C({ go: id => calls.push(id), theme: 'light', state: 'populated', seq: '1' });
  const v = c.renderVals();
  const labels = new Set();
  for (const m of markup.matchAll(/<button onClick="\{\{ mx\.fire \}\}"([^>]*)>([\s\S]*?)<\/button>/g)) {
    const a = m[1].match(/aria-label="([^"]*)"/);
    labels.add((a ? a[1] : m[2].replace(/<[^>]+>/g, ' ')).replace(/\s+/g, ' ').trim());
  }
  for (const l of labels) {
    if (l.includes('{{')) continue;
    const el = { getAttribute: k => (k === 'aria-label' ? l : null), textContent: l, title: '', parentElement: { style: {}, innerText: '' }, firstChild: { textContent: l } };
    calls.length = 0;
    try { v.mx.fire({ currentTarget: el }); } catch (e) { bad(`${name} "${l}" threw: ${e.message}`); continue; }
    if (!v.mx.find(l)) plain.add(`${name}: ${l}`);
  }
}
console.log(`plain sheet only (${plain.size}):\n  ` + [...plain].join('\n  '));
console.log(fail ? `${fail} failures` : 'every button has a click');
process.exit(fail ? 1 : 0);
