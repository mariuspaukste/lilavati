// What happened to a document: who changed what and when, one version beside
// another, and changes by Claude that wait for a yes.
import { el } from './dom.js';
import { t } from './i18n.js';

const when = d => new Date(d).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' });
const row = (...c) => el('div', { className: 'row' }, ...c);
const button = (label, onclick, className = '') => el('button', { onclick, className }, label);
/** "+3 −1", for eyes and ears. */
const count = c => { const s = el('span', { className: 'count' }, el('b', { className: 'plus' }, `+${c.added}`), ' ', el('b', { className: 'minus' }, `−${c.removed}`)); s.setAttribute('aria-label', `${c.added} ${t('lines added')}, ${c.removed} ${t('removed')}`); return s; };

/** The lines that changed. Old ones are red with a minus, new ones green with a plus. */
export function lines({ places }) {
  if (!places?.length) return el('p', {}, 'Nothing is different.');
  return el('div', { className: 'diff', tabIndex: 0 }, ...places.map(p => el('div', {}, ...p.map(l => {
    const d = document.createElement('div'), s = document.createElement('code');
    d.className = { '+': 'plus', '-': 'minus', ' ': '' }[l.k];
    d.dataset.n = l.n; d.dataset.k = l.k;
    for (const [text, own] of l.pieces) if (own && l.k !== ' ' && l.pieces.length > 1) { const m = document.createElement('mark'); m.textContent = text; s.append(m); } else s.append(text);
    d.append(s);
    return d;
  }))));
}

/** Changes that wait. `decide(keep)` does what was chosen. */
export function waiting({ sheet, done }, w, decide) {
  const act = keep => async () => { done(); await decide(keep); };
  sheet.kind = 'wide';
  sheet('Claude suggests these changes', w.note ?? '', count(w), lines(w), row(button('Later', done), button('Discard', act(false)), button('Keep', act(true), 'main')));
}

/**
 * All versions. `api`: versions() newest first, compare(from, to), restore(rev),
 * and mark(rev, label) if some can be kept for good.
 */
export async function versions({ sheet, done, toast }, name, api) {
  const BY = { person: 'A person', Claude: 'Claude', 'Claude, agreed': 'Claude, and you agreed', program: 'A program', new: 'Made', '': 'Changed' };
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
  sheet('History', name, all.length ? list : el('p', {}, 'There are none yet.'), row(button('Close', done)));
}
