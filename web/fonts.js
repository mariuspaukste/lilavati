// Fonts that people bring in: kept in this browser and, for those who are
// signed in, in the database of the server. The engine measures with the same
// files that are drawn here and put into PDFs.
import { el } from './dom.js';
import { t } from './i18n.js';
import { FAMILY } from './draw.js';

const base64 = b => { let s = ''; for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192)); return btoa(s); };
const STYLES = ['', 'bold', 'italic', 'bold italic'], style = f => STYLES[+f.bold + 2 * f.italic];

/**
 * keep: { get(key), put(key, value), drop(key), keys() } of this browser. again(): everything was
 * laid out with other letters and has to be made anew. far(): the server's fonts, if signed in.
 */
export function fonts({ E, keep, sheet, done, toast, pick, again, far }) {
  const shown = new Set();
  /** Letters that the engine knows by now, for the page to draw. */
  async function show() {
    for (const f of E.call('@fonts')) for (const x of f.files) if (!shown.has(x.file)) {
      shown.add(x.file);
      FAMILY[x.file] = 'sans-serif';
      await new FontFace('lila' + x.file, E.bytes('@font', '' + x.file).slice().buffer).load().then(f => document.fonts.add(f)).catch(() => {});
    }
  }
  const learn = (bytes, name) => JSON.parse(E.text('@addfont', JSON.stringify({ data: base64(bytes), name })));
  /** One file, kept for the next time. */
  async function add(bytes, name) {
    const a = learn(bytes, name);
    await keep.put(`font:${a.name}|${style(a)}`, { ...a, bytes });
    await far()?.put(bytes, name);
    return a;
  }

  /** From the collection of Google, which is open to all: first single files, then one that holds all weights. */
  async function google(name) {
    const slug = name.toLowerCase().replace(/[^a-z0-9]/g, ''), file = name.trim().split(/\s+/).map(w => w[0].toUpperCase() + w.slice(1)).join(''), get = async p => { const r = await fetch(`https://raw.githubusercontent.com/google/fonts/main/${p}`); return r.ok ? new Uint8Array(await r.arrayBuffer()) : null; };
    for (const at of ['ofl', 'apache', 'ufl']) {
      let n = 0;
      for (const s of ['Regular', 'Bold', 'Italic', 'BoldItalic']) { const b = await get(`${at}/${slug}/${file}-${s}.ttf`); if (b) { await add(b, name); n++; } else if (s === 'Regular') break; }
      if (n) return n;
      for (const s of ['[wght]', '-Italic[wght]', '[opsz,wght]', '[wdth,wght]', '-Italic[wdth,wght]']) { const b = await get(`${at}/${slug}/${file}${encodeURIComponent(s)}.ttf`); if (b) { await add(b, name); n++; } }
      if (n) return n;
    }
    throw new Error(`${t('There is no font of this name in the collection')}: ${name}`);
  }

  const act = f => async (...a) => { try { await f(...a); await show(); again(); open(); } catch (e) { toast(e.message); } };
  function open() {
    const all = E.call('@fonts'), text = E.text('@save'), here = all.filter(f => f.files.length), gone = all.filter(f => !f.files.length && text.includes(f.name));
    const name = el('input', { placeholder: 'Lato', ariaLabel: 'Name of a font', onkeydown: e => { if (e.key === 'Enter') fetch_(); } });
    const fetch_ = act(async () => { if (!name.value.trim()) return name.focus(); toast('Getting the font…'); await google(name.value); });
    sheet('Fonts', 'Write the name in the script: page{ font = "Lato" } for all of it, or text("…", { font = "Lato" }). In HTML it is font-family.',
      ...gone.map(f => el('div', { className: 'row between' }, el('span', { className: 'bad' }, `${f.name}: ${t('used here, but nobody brought it yet')}`), el('button', { onclick: act(() => google(f.name)) }, 'Get it from Google Fonts'))),
      el('div', { className: 'faces' }, ...here.map(f => {
        const s = el('span', {}, f.name); s.style.font = `20px lila${f.files[0].file}`;
        return el('div', { className: 'row between' }, el('div', {}, s, el('small', {}, f.files.map(x => t(style(x) || 'regular')).join(', '))), el('button', { onclick: act(async () => { E.text('@dropfont', f.name); for (const k of await keep.keys()) if (k.startsWith(`font:${f.name}|`)) await keep.drop(k); await far()?.drop(f.name); }) }, 'Remove'));
      })),
      el('label', { className: 'full' }, 'From Google Fonts, by name', el('div', { className: 'row' }, name, el('button', { onclick: fetch_ }, 'Get it'))),
      el('div', { className: 'row' }, el('button', { onclick: done }, 'Close'), el('button', { className: 'main', onclick: () => pick('.ttf,.woff,.otf,.woff2', act(async files => { let a; for (const f of files) a = await add(new Uint8Array(await f.arrayBuffer())); toast(`${a.name} ${t(style(a))}`.trim() + ' ' + t('is here.')); }), true) }, 'Add font files')));
  }
  return {
    open, show, again,
    /** What this browser keeps, before anything is laid out. */
    async start() { for (const k of await keep.keys().catch(() => [])) if (k.startsWith('font:')) try { const f = await keep.get(k); learn(f.bytes, f.name); } catch { /* not a font any more */ } await show(); },
    /** Those that come with a shared document. */
    async take(list, get) { let n = 0; for (const f of list) try { learn(await get(f.id), f.name); n++; } catch { /* without it */ } if (n) await show(); return n; },
    names: () => ['sans', 'serif', 'mono', ...E.call('@fonts').map(f => f.name)],
  };
}
