// Copies of the server on the page: what there is, making one, keeping it as a
// file, and bringing it back. The rules are in spec/backup.md.
import { el } from './dom.js';
import { t } from './i18n.js';

const size = n => n < 1e6 ? `${Math.max(1, Math.round(n / 1e3))} KB` : `${(n / 1e6).toFixed(1)} MB`;
const at = v => new Date(v).toLocaleString([], { weekday: 'short', day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });
const BY = { night: 'By itself', hand: 'By you', Claude: 'By Claude', file: 'From a file' }, KIND = { document: 'Document', table: 'Table', query: 'Query', font: 'Font' };

/** ask(path, o): the server. raw(path): bytes from it. tell(f): f, with mistakes said. */
export function backups({ sheet, done, toast, pick, ask, raw, tell, button, row, download, changed }) {
  const list = tell(async () => {
    const { copies, failed } = await ask('copies');
    sheet('Backups', 'Every night a copy of all documents, tables, queries and fonts is made. They are kept apart, and older ones get fewer: 7 days, 4 weeks, 6 months.',
      ...failed ? [el('p', { className: 'bad' }, `${t('No backup could be made')} (${at(failed.time)}): ${failed.why}`)] : [],
      el('div', { className: 'links' }, ...copies.map(c => el('div', { className: 'link' }, el('div', {}, el('b', {}, at(c.time)), el('small', {}, `${t(BY[c.by] ?? c.by)} · ${t('documents')}: ${c.documents} · ${size(c.size)}`), ...c.seen > c.time + 6e4 ? [el('small', {}, `${t('Nothing had changed until')} ${at(c.seen)}`)] : []), button('Open', () => one(c)))), ...copies.length ? [] : [el('p', {}, 'None yet. The first one is made tonight, or now.')]),
      row(button('Bring in a file', () => pick('.zip', tell(async files => { const c = await ask('copies', { method: 'PUT', body: files[0] }); toast(c.same ? 'This backup is here already.' : 'The backup is on the list. Nothing was changed yet.'); list(); }), true)),
        button('Make one now', tell(async () => { const c = await ask('copies', { method: 'POST', body: {} }); toast(c.same ? 'Nothing has changed since the newest one.' : 'The backup is made.'); list(); }), 'main')));
  });
  const one = tell(async c => {
    const names = (await ask(`copies/${c.id}`, { query: '?list' })).documents, find = el('input', { type: 'search', placeholder: 'Find', hidden: names.length < 8, oninput: () => draw() }), box = el('div', { className: 'links' });
    find.setAttribute('aria-label', t('Find'));
    const draw = () => { const q = find.value.toLowerCase().trim(); box.replaceChildren(...names.filter(n => n.toLowerCase().includes(q)).map(n => el('div', { className: 'link' }, el('div', {}, el('b', {}, n)), button('Bring back', () => sure(c, n))))); };
    draw();
    sheet(at(c.time), 'Bring back one document, or everything. What is there now stays in the history, and nothing is deleted.', find, box,
      row(button('Back', list), button('Save to a file', tell(async () => download(new Uint8Array(await (await raw(`copies/${c.id}`)).arrayBuffer()), `lilavati-${new Date(c.time).toISOString().slice(0, 10)}.zip`, 'application/zip'))), button('Bring back everything', () => sure(c), 'main')));
  });
  const sure = (c, name) => sheet(name === undefined ? 'Bring back everything?' : `${t('Bring back')} “${name}”?`, `${t('As it was on')} ${at(c.time)}. ${t(name === undefined ? 'Documents get a new version, so what they are now can be had back from their history. A table that differs is replaced.' : 'It gets a new version. What it is now can be had back from its history.')}`,
    row(button('Cancel', () => one(c)), button('Bring back', tell(async () => {
      const r = await ask(`copies/${c.id}`, { method: 'POST', body: name === undefined ? {} : { document: name } });
      await changed();
      if (!r.failed.length) { done(); return toast(r.back.length ? `${t('Brought back')}: ${r.back.length}. ${t('The same already')}: ${r.same.length}.` : 'Everything is as it was then already.'); }
      sheet('Not everything came back', `${t('Brought back')}: ${r.back.length}. ${t('The same already')}: ${r.same.length}.`, el('ul', {}, ...r.failed.map(f => el('li', {}, `${t(KIND[f.kind])} “${f.name}”: ${f.why}`))), row(button('Close', done, 'main')));
    }), 'main')));
  return list;
}
