// What happened to a document: who changed what and when, one version beside
// another, and changes by Claude that wait for a yes.
import { el } from './dom.js';
import { t } from './i18n.js';
import { called, only, rows } from './diff.js';

const when = d => new Date(d).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' });
const row = (...c) => el('div', { className: 'row' }, ...c);
const button = (label, onclick, className = '') => el('button', { onclick, className }, label);
/** "+3 −1", for eyes and ears. */
const count = c => { const s = el('span', { className: 'count' }, el('b', { className: 'plus' }, `+${c.added}`), ' ', el('b', { className: 'minus' }, `−${c.removed}`)); s.setAttribute('aria-label', `${c.added} ${t('lines added')}, ${c.removed} ${t('removed')}`); return s; };

/** What didn't change in a long line is cut to its ends. A tap shows it. */
const bit = ([s, k]) => {
  if (k !== ' ') return el(k === '+' ? 'ins' : 'del', {}, s);
  if (s.length < 90) return s;
  const more = el('button', { className: 'more', ariaLabel: t('Show all'), onclick: () => more.replaceWith(s.slice(36, -36)) }, '…');
  return [s.slice(0, 36), more, s.slice(-36)];
};
const place = p => el('div', { className: 'lines' }, ...rows(p).map(r => { const d = el('div', { className: { '+': 'plus', '-': 'minus', '~': 'mixed', ' ': '' }[r.k] }, el('code', {}, ...r.bits.flatMap(bit))); d.dataset.n = r.n; d.dataset.k = r.k === '~' ? ' ' : r.k; return d; }));
/** The lines that changed: what is gone is red and struck out, what is new is green. */
export function lines({ places }) {
  if (!places?.length) return el('p', {}, 'Nothing is different.');
  return el('div', { className: 'diff', tabIndex: 0 }, ...places.map(place));
}

/**
 * Changes that wait, one card for each place, to keep all or only some. `decide(keep, only)` does what was chosen.
 * `look(old, now)` gives pictures of the pages that look otherwise: [{ page, old, now }], if there is an engine for it.
 */
export function waiting({ sheet, done }, w, decide, look) {
  const picks = new Set(w.places.keys()), some = w.places.length > 1 && w.text != null, act = keep => async () => { done(); await decide(keep, keep && picks.size < w.places.length ? [...picks] : undefined); };
  const keep = button('Keep', act(true), 'main'), tell = () => { keep.textContent = picks.size < w.places.length ? t('Keep {0} of {1}').replace('{0}', picks.size).replace('{1}', w.places.length) : t('Keep'); keep.disabled = !picks.size; };
  const sight = el('div', { className: 'sight', hidden: true });
  let late = 0;
  const draw = () => {
    if (!look || w.text == null) return;
    clearTimeout(late);
    late = setTimeout(() => {
      let all = [];
      try { all = look(only(w.text, w.places, []), only(w.text, w.places, [...picks])); } catch { /* one of them doesn't work by itself */ }
      sight.hidden = !all.length;
      if (!all.length) return;
      let n = 0;
      const show = () => {
        const p = all[n], one = (src, label, why) => el('figure', {}, src ? el('img', { src, alt: `${t(label)}, ${t('Page')} ${p.page + 1}` }) : el('p', {}, why ? `${t('It didn’t work')}: ${why}` : 'This page isn’t there.'), el('figcaption', {}, label));
        const a = one(p.old, 'Before', p.why?.[0]), b = one(p.now, 'After', p.why?.[1]), both = el('div', { className: 'pair' }, a, b);
        const turn = v => { both.dataset.on = v; for (const x of tabs.children) x.setAttribute('aria-pressed', x.dataset.v === v); }, tabs = el('div', { className: 'turn' }, ...['Before', 'After'].map(v => { const x = button(v, () => turn(v)); x.dataset.v = v; return x; }));
        // Where there is room for one only, a tap on it changes over.
        both.onclick = () => turn(both.dataset.on === 'Before' ? 'After' : 'Before');
        sight.replaceChildren(tabs, both, ...all.length > 1 ? [el('div', { className: 'pages' }, ...all.map((q, i) => { const x = button(`${t('Page')} ${q.page + 1}`, () => { n = i; show(); }); x.setAttribute('aria-pressed', i === n); return x; }))] : []);
        turn('After');
      };
      show();
    }, 60);
  };
  const cards = w.places.map((p, i) => {
    const first = (p.find(l => l.k === '+') ?? p.find(l => l.k !== ' ') ?? p[0]).n, name = w.text != null ? called(w.text, p) : '', c = { added: p.filter(l => l.k === '+').length, removed: p.filter(l => l.k === '-').length };
    const tick = el('input', { type: 'checkbox', checked: true, onchange: () => { picks[tick.checked ? 'add' : 'delete'](i); card.classList.toggle('off', !tick.checked); tell(); draw(); } });
    const card = el('section', { className: 'change' }, el(some ? 'label' : 'div', { className: 'head' }, some ? tick : '', el('span', {}, el('b', {}, name || `${t('Line')} ${first}`), name ? el('small', {}, `${t('Line')} ${first}`) : ''), count(c)), el('div', { className: 'diff' }, place(p)));
    return card;
  });
  sheet.kind = 'wide';
  sheet('Claude suggests these changes', w.note ?? '', sight, ...(cards.length ? cards : [el('p', {}, 'Nothing is different.')]), el('div', { className: 'row stay' }, button('Later', done), button('Discard', act(false)), keep));
  tell(); draw();
}

/**
 * All versions. `api`: versions() newest first, compare(from, to), restore(rev),
 * and mark(rev, label) if some can be kept for good.
 */
export async function versions({ sheet, done, toast }, name, api) {
  const BY = { person: 'A person', Claude: 'Claude', 'Claude, agreed': 'Claude, and you agreed', program: 'A program', backup: 'From a backup', new: 'Made', '': 'Changed' };
  const all = await api.versions(), list = el('div', { className: 'versions' });
  const tell = f => async (...a) => { try { await f(...a); } catch (e) { toast(e.message); } };
  all.forEach((v, i) => {
    const more = el('div', { hidden: true }), before = all[i + 1], open = el('button', { className: 'version' }, el('span', {}, el('b', {}, v.label || when(v.time ?? 0)), el('small', {}, [v.label && when(v.time ?? 0), t(BY[v.by] ?? v.by), v.note, i ? '' : t('the present one')].filter(Boolean).join(' · '))), v.added || v.removed ? count(v) : null);
    open.setAttribute('aria-expanded', false);
    open.onclick = tell(async () => {
      more.hidden = !more.hidden;
      open.setAttribute('aria-expanded', !more.hidden);
      if (more.hidden || more.firstChild) return;
      if (!v.there) return more.append(el('p', {}, 'The text of this one isn’t kept any more.'));
      const shown = el('div', {}), show = tell(async (from, to) => shown.replaceChildren(lines(await api.compare(from, to))));
      const mark = () => { const n = el('input', { value: v.label ?? '', maxLength: 80, onkeydown: e => { if (e.key === 'Enter') save(); } }), save = tell(async () => { await api.mark(v.rev, n.value.trim()); versions({ sheet, done, toast }, name, api); }); tools.replaceWith(row(el('label', { className: 'full' }, 'A name, so that it is kept for good', n), button('Save', save, 'main'))); n.focus(); };
      const tools = row(...(i && all[0].there ? [button('Against the present one', () => show(v.rev, all[0].rev))] : []), ...(api.mark ? [button(v.label ? 'Rename' : 'Keep for good', mark)] : []), ...(i ? [button('Bring back', tell(async () => { await api.restore(v.rev); done(); toast('It is back as it was. The version before is kept too.'); }), 'main')] : []));
      // All at once, so that no button moves away from under a finger.
      if (before?.there) await show(before.rev, v.rev); else shown.append(el('p', {}, 'This is the first one that is kept.'));
      if (!more.firstChild) more.append(shown, tools);
    });
    list.append(el('div', {}, open, more));
  });
  sheet.kind = 'wide';
  sheet('History', name, all.length ? list : el('p', {}, 'There are none yet.'));
}
