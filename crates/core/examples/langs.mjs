// cargo run -p lilavati-core --example langs -- WORDS | node langs.mjs
import { readFileSync } from 'node:fs';
import { local } from '../languages.mjs';
const HAND = 'en en-US lt lv et pl de fr es it pt pt-BR nl sv nb da fi cs uk ru'.split(' ');
let bad = 0;
const flat = s => s.replace(/[\u200e\u200f\u061c]/g, '').replace(/[\u202f\u00a0\u2009]/g, ' ').replace(/\u2212/g, '-').replace(/[\u2019']/g, 'ʼ');
for (const line of readFileSync(0, 'utf8').trim().split('\n')) {
  const j = JSON.parse(line), id = { en: 'en-GB', pt: 'pt-PT' }[j.code] ?? (HAND.includes(j.code) ? j.code : local(j.code));
  const say = (what, ours, theirs) => { if (flat(ours) !== flat(theirs)) { bad++; if (!HAND.includes(j.code)) process.exitCode = 1; console.log(j.code.padEnd(6), what.padEnd(8), flat(ours), ' <> ', flat(theirs)); } };
  const d = (o, y, m, t) => new Intl.DateTimeFormat(id, { ...o, timeZone: 'UTC' }).format(new Date(Date.UTC(y, m, t)));
  for (let m = 0; m < 12; m++) {
    say('alone', j.alone[m], d({ month: 'long' }, 2026, m, 24));
    say('long', j.long[m], d({ dateStyle: 'long' }, 2026, m, 24));
    if (m === 11 || m === 2) say('short', j.short[m], d({ year: 'numeric', month: '2-digit', day: '2-digit' }, 2026, m, 24));
    if (m === 11) say('month', j.month[m], d({ year: 'numeric', month: 'long' }, 2026, m, 24));
    say('abbr', j.abbr[m], new Intl.DateTimeFormat(id, { month: 'short', day: 'numeric', timeZone: 'UTC' }).formatToParts(new Date(Date.UTC(2026, m, 24))).find(p => p.type === 'month').value.replace(/^\d+$/, n => j.alone[n - 1]));
  }
  for (let k = 0; k < 7; k++) { say('days', j.days[k], d({ weekday: 'long' }, 2026, 11, 21 + k)); say('ddd', j.ddd[k], d({ weekday: 'short' }, 2026, 11, 21 + k)); }
  say('number', j.number, new Intl.NumberFormat(id, { maximumFractionDigits: 2 }).format(1234567.891));
  say('eur', j.eur, new Intl.NumberFormat(id, { style: 'currency', currency: 'EUR', currencyDisplay: 'narrowSymbol' }).format(-1234567.5));
  [25000, 1.2e6, 3.4e9].forEach((v, i) => say('compact', j.compact[i], new Intl.NumberFormat(id, { notation: 'compact', maximumFractionDigits: 1 }).format(v)));
  // Our forms are numbered; theirs are named. The same name must always get the same number.
  const rule = Function('n', `return ${j.plural.replaceAll('~=', '!=').replaceAll(' and ', ' && ').replaceAll(' or ', ' || ')}`);
  const pr = new Intl.PluralRules(id), seen = {};
  for (const n of [...Array(130).keys(), 0.5, 1.5, 2.5, 7.5]) { const f = rule(n),  k = pr.select(n); if (id === 'lv' && k === 'zero') continue; seen[k] ??= f; if (seen[k] !== f) say('plural', `${n}: ${f}`, `${k} ${seen[k]}`); }
  if (new Set(Object.values(seen)).size !== Object.keys(seen).length) say('plural', JSON.stringify(seen), 'one each');
  const theirs = [...j.sorted].sort(new Intl.Collator(id, { numeric: true, ignorePunctuation: false }).compare);
  say('sorted', j.sorted.join(' '), theirs.join(' '));
}
// In the first twenty some things are chosen by hand. The others are Unicode's.
console.log(bad ? `${bad} differ` : 'all the same');
