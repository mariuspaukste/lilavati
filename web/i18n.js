// The language of the app itself. Each is one JSON file in i18n/, with the
// English phrase and what it is in that language; {0} stands for what is
// filled in. A phrase that is missing stays English. To add a language, add a
// file and a line in i18n/index.json.
const read = async f => { try { const r = await fetch(new URL(`i18n/${f}.json`, import.meta.url)); return r.ok ? await r.json() : null; } catch { return null; } };
let chosen = null;
try { chosen = localStorage.getItem('lilavati.ui'); } catch { /* storage is off */ }
/** Languages there are: code and name. */
export const LANGS = await read('index') ?? { en: 'English' };
const wanted = [chosen, ...navigator.languages ?? [navigator.language]].filter(Boolean);
const found = wanted.map(c => [c, c.split('-')[0]].find(x => LANGS[x])).find(Boolean) ?? 'en';
/** The language in use, and what the reader of a document prefers. */
export const ui = found, reader = chosen ?? navigator.language ?? 'en';
const words = found === 'en' ? {} : await read(found) ?? {};
const quote = s => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
// Phrases with something filled in.
const forms = Object.entries(words).filter(([k]) => /\{\d\}/.test(k)).map(([k, v]) => [new RegExp('^' + k.split(/\{\d\}/).map(quote).join('([\\s\\S]*?)') + '$'), v]);
export function t(s) {
  if (typeof s !== 'string' || found === 'en') return s;
  if (Object.hasOwn(words, s)) return words[s];
  for (const [re, v] of forms) { const m = re.exec(s); if (m) return v.replace(/\{(\d)\}/g, (_, i) => m[+i + 1]); }
  return s;
}
/** What a language is called by those who speak it, such as Deutsch for de. */
export function nameOf(code) { try { const n = new Intl.DisplayNames([code], { type: 'language' }).of(code); return n[0].toLocaleUpperCase(code) + n.slice(1); } catch { return code; } }
export function choose(code) { try { localStorage.setItem('lilavati.ui', code); } catch { /* storage is off */ } location.reload(); }
/** The parts of the page that stand in index.html. */
export function translate(root) {
  if (found === 'en') return;
  document.documentElement.lang = found;
  for (const e of root.querySelectorAll('[title], [aria-label], [placeholder]')) for (const a of ['title', 'aria-label', 'placeholder']) if (e.hasAttribute(a)) e.setAttribute(a, t(e.getAttribute(a)));
  const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  while (w.nextNode()) { const n = w.currentNode, s = n.data.trim(); if (s && !/^(SCRIPT|STYLE)$/.test(n.parentNode.nodeName)) n.data = n.data.replace(s, t(s)); }
}
