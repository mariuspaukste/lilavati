// The part of the listing page about a server of one's own, such as the one that
// Claude writes to: its documents, who may open them, the owner's tables, and
// signing in.
import { el, icon, ICONS } from './dom.js';
import { t } from './i18n.js';

const MAY = { view: 'Read', fill: 'Fill in the settings', edit: 'Change everything' };
const ENDS = [[0, 'Never'], [1, 'In a day'], [7, 'In a week'], [30, 'In 30 days'], [90, 'In 90 days'], [365, 'In a year']];
const day = s => new Date(s).toLocaleDateString([], { day: 'numeric', month: 'short', year: 'numeric' });

export function server({ E, give, find, tile, sheet, done, toast, pop, pick, file, get, put, drop, copy }) {
  /** Its address with the owner's key, the word that signs in, and what is there. */
  let at = null, word = null, all = [], locked = false, draw = () => {};
  const box = el('section', { hidden: true }), row = (...c) => el('div', { className: 'row' }, ...c), button = (label, onclick, className = '') => el('button', { onclick, className }, label);
  const tell = f => async (...a) => { try { return await f(...a); } catch (e) { if (!e.locked) toast(e.message); } };

  async function ask(part, { method = 'GET', body, query = '' } = {}) {
    const r = await fetch(at.replace(/shelf$/, part) + query, { method, body: typeof body === 'string' || !body ? body : JSON.stringify(body), headers: word ? { authorization: 'Bearer ' + word } : {} }), j = await r.json().catch(() => ({ error: t('it doesn’t answer as a Lilavati server') }));
    if (r.status === 401) { word = null; await drop('word'); shut(); throw Object.assign(new Error(t('Sign in first.')), { locked: true }); }
    if (!r.ok || j.error && !j.name) throw new Error(j.error ?? r.status);
    return j;
  }
  const one = (part, name) => `${part}/${encodeURIComponent(name)}`;

  /** An address from a link. The person says whether this server belongs here. */
  function join(address) {
    const u = URL.canParse(address) && new URL(address);
    if (!u || u.protocol !== 'https:' && !['localhost', '127.0.0.1'].includes(u.hostname) || !/\/shelf$/.test(u.pathname)) return toast('This isn’t the address of a server.');
    if (address === at) return;
    sheet('Show the documents of a server here?', `${u.host} ${t('will be on this list. What you put there is kept there, and everyone who has this link can change it, unless it is protected with a passkey.')}`, row(button('Cancel', done), button('Show them', async () => { await put('server', address); await drop('word'); [at, word] = [address, null]; done(); show(); }, 'main')));
  }

  /** The server's own page, where the device is asked who holds it. */
  function sign(add) {
    const u = at.replace(/shelf$/, 'owner'), from = new URL(u).origin, w = open(u + (add ? '#add' : ''), 'lilavati-owner', 'width=440,height=520');
    if (!w) return toast('The browser stopped the window. Allow it and try again.');
    removeEventListener('message', sign.hears);
    addEventListener('message', sign.hears = async e => {
      if (e.source !== w || e.origin !== from) return;
      if (e.data?.lilavati === 'ready' && word) w.postMessage({ word }, from);
      if (e.data?.lilavati !== 'in') return;
      removeEventListener('message', sign.hears);
      word = e.data.word;
      await put('word', word);
      toast('You are signed in for 30 days.');
      show();
    });
  }
  const off = () => sheet('Take the server off this list?', 'Its documents stay on it. The link brings them back.', row(button('Cancel', done), button('Take off', async () => { await drop('server'); await drop('word'); at = word = null; done(); show(); }, 'main')));
  function head(open) {
    const more = el('button', {}, 'Server');
    more.onclick = () => { const r = more.getBoundingClientRect(); pop([r.right, r.bottom], [
      ...(open ? [['Data tables', tell(data)], '-', ...(locked ? [['Add another passkey', () => sign(true)], ['Sign out everywhere', tell(async () => { await ask('shelf', { method: 'DELETE' }); await drop('word'); word = null; show(); })]] : [['Protect with a passkey', () => sign()]]), '-'] : []),
      ['Take off this list', off],
    ], true); };
    return el('div', { className: 'line' }, el('h2', {}, 'On your server'), more);
  }
  function shut() {
    all = []; locked = true; draw = () => {};
    box.replaceChildren(head(false), el('p', { className: 'none' }, 'Its documents are protected with a passkey.'), button('Sign in', () => sign(), 'main'));
  }

  async function show() {
    if (!at) [at, word] = [await get('server').catch(() => null) ?? null, await get('word').catch(() => null) ?? null];
    box.hidden = !at;
    if (!at) return;
    try { ({ documents: all, locked } = await ask('shelf')); } catch (e) { if (!e.locked) box.replaceChildren(head(false), el('p', { className: 'none' }, `${t('The server doesn’t answer')}: ${e.message}`)); return; }
    const list = el('div', { className: 'list' });
    const script = async d => { const r = await ask(one('shelf', d.name)); for (const l of r.libraries) give(l); return r.script; };
    box.replaceChildren(head(true), ...locked ? [] : [el('p', { className: 'none' }, 'Everyone who has the link to this list can change all of it.', ' ', button('Protect with a passkey', () => sign()))], all.length ? list : el('p', { className: 'none' }, 'Nothing there yet.'));
    draw = () => {
      const q = find.value.toLowerCase().trim();
      list.replaceChildren(...all.filter(d => d.name.toLowerCase().includes(q)).map(d => tile({ name: d.name, key: 'far:' + d.name + d.changed, changed: Date.parse(d.changed), body: () => script(d), open: () => location.assign(d.links.edit) }, [
        ['Open together', () => location.assign(d.links.edit)],
        ['Links for others', tell(() => links(d.name))],
        ['Copy to this browser', tell(async () => copy(d.name, await script(d)))],
        ['Save to a file', tell(async () => file({ name: d.name, body: await script(d) }))],
        ['PDF', () => open(d.links.pdf, '_blank', 'noopener')], '-',
        ['Delete', () => sheet(`${t('Delete')} “${d.name}”?`, 'It is deleted for everyone who has a link to it.', row(button('Cancel', done), button('Delete', tell(async () => { done(); await ask(one('shelf', d.name), { method: 'DELETE' }); show(); }), 'bad')))],
      ])));
    };
    draw();
  }

  /** Puts a template on the server. What is there under this name gets a new version. */
  async function send(i) {
    const go = tell(async () => { done(); await ask(one('shelf', i.name), { method: 'PUT', body: i.body }); toast('It is on your server now.'); show(); });
    if (!all.some(d => d.name === i.name)) return go();
    sheet(`“${i.name}” ${t('is there already')}`, 'An update changes it for everyone who has a link to it.', row(button('Cancel', done), button('Update', go, 'main')));
  }

  // ---- who may open a document

  const clip = async (text, b) => { try { await navigator.clipboard.writeText(text); b.textContent = t('Copied'); setTimeout(() => { b.textContent = t('Copy link'); }, 1500); } catch { prompt(t('Copy this link'), text); } };
  const copier = link => { const b = button('Copy link', () => clip(link, b)); return b; };
  async function links(name) {
    const now = await ask(one('links', name)), who = el('input', { placeholder: 'Jonas', maxLength: 80 });
    const may = el('select', {}, ...Object.entries(MAY).map(([k, l]) => el('option', { value: k }, l))), ends = el('select', {}, ...ENDS.map(([k, l]) => el('option', { value: k }, l)));
    ends.value = 30;
    const again = tell(() => links(name)), line = (what, about, ...b) => el('div', { className: 'link' }, el('div', {}, el('b', {}, what), el('small', {}, about)), ...b);
    sheet('Links for others', name,
      el('div', { className: 'links' }, ...now.given.map(l => line(l.for || t('Without a name'), `${t(MAY[l.may])} · ${l.over ? t('has ended') : l.until ? `${t('until')} ${day(l.until)}` : t('no end')}`, ...(l.over ? [] : [copier(l.link)]), button('End it', tell(async () => { await ask(one('links', name), { method: 'DELETE', query: '?id=' + l.id }); again(); }), 'bad'))),
        ...[['look', 'view'], ['customize', 'fill'], ['edit', 'edit']].map(([k, m]) => line('For anyone', `${t(MAY[m])} · ${t('no end')}`, copier(now.links[k])))),
      el('h3', {}, 'A new link'),
      el('label', {}, 'For', who), el('label', {}, 'They may', may), el('label', {}, 'Ends', ends),
      row(button('Cancel all links', () => sheet('Cancel all links?', `${t('Nobody gets to this document with a link they have, and whoever has it open is sent away. You get new links here.')}`, row(button('Back', again), button('Cancel all links', tell(async () => { await ask(one('links', name), { method: 'DELETE' }); await show(); again(); }), 'bad'))), 'bad'),
        button('Close', done), button('Make a link', tell(async () => { await ask(one('links', name), { method: 'POST', body: { may: may.value, label: who.value, days: +ends.value } }); again(); }), 'main')));
  }

  // ---- tables that only the owner sees, and what documents may ask of them

  async function data() {
    const [tables, queries] = await Promise.all([ask('tables'), ask('queries')]), line = (what, about, ...b) => el('div', { className: 'link' }, el('div', {}, el('b', {}, what), el('small', {}, about)), ...b);
    const bring = files => { const f = files[0], n = el('input', { value: f.name.replace(/\.\w+$/, '').normalize('NFD').replace(/\p{M}/gu, '').replace(/[^A-Za-z0-9]+/g, '_').replace(/^[_\d]+|_+$/g, '').toLowerCase() || 'data' }); sheet('Add a table', 'A table that has this name already is replaced, and all answers are asked for again.', el('label', { className: 'full' }, 'Name', n), row(button('Back', tell(data)), button('Add', tell(async () => { const r = await ask(one('tables', n.value.trim()), { method: 'PUT', body: await f.text() }); toast(`${r.name}: ${t('rows')} ${r.rows}`); data(); }), 'main'))); };
    sheet('Data tables', 'Private. Documents and links never get these tables, only the answers of the queries below.',
      el('h3', {}, 'Tables'),
      el('div', { className: 'links' }, ...tables.map(d => line(d.name, `${t('rows')}: ${d.rows} · ${d.columns.join(', ')}`, button('Delete', () => sheet(`${t('Delete')} “${d.name}”?`, 'Queries that need it will say that it is missing.', row(button('Back', tell(data)), button('Delete', tell(async () => { await ask(one('tables', d.name), { method: 'DELETE' }); data(); }), 'bad'))), 'bad'))), ...tables.length ? [] : [el('p', {}, 'None yet. Add a CSV file.')]),
      row(button('Add a CSV file', () => pick('.csv,.tsv,.txt', bring, true))),
      el('h3', {}, 'Queries'),
      el('div', { className: 'links' }, ...queries.map(q => line(q.name, q.error ? q.error : `${t('rows')}: ${q.rows} · ${t('for')} ${q.documents.includes('*') ? t('all documents') : q.documents.join(', ') || t('no document')}`, button('Change', () => query(q)))), ...queries.length ? [] : [el('p', {}, 'None yet. A document gets one with data("sales", { query = "Sales by month" }).')]),
      row(button('Close', done), button('New query', () => query({ name: '', sql: `SELECT *\nFROM ${tables[0]?.name ?? 'sales'}`, documents: [] }), 'main')));
  }
  function query(q) {
    const n = el('input', { value: q.name, placeholder: 'Sales by month', readOnly: !!q.name }), sql = el('textarea', { className: 'code', rows: 8, value: q.sql, spellcheck: false, autocapitalize: 'off' }), out = el('pre', { hidden: true });
    sql.setAttribute('aria-label', 'SQL');
    const docs = [['*', t('All documents')], ...all.map(d => [d.name, d.name])].map(([k, l]) => { const c = el('input', { type: 'checkbox', checked: q.documents.includes(k), value: k }); return [c, el('label', { className: 'check' }, c, l)]; });
    const say = (s, bad) => { out.hidden = false; out.className = bad ? 'bad' : ''; out.textContent = s; };
    const attempt = f => async () => { try { await f(); } catch (e) { say(e.message, true); } };
    sheet(q.name || 'New query', 'One SELECT, as SQLite has it. Everyone with a link to a document that may ask it can get at the whole answer, so add things up and leave out what isn’t for them.',
      ...q.name ? [] : [el('label', { className: 'full' }, 'Name', n)], sql, out, el('h3', {}, 'Documents that may ask it'), el('div', { className: 'checks' }, ...docs.map(d => d[1])),
      row(...q.name ? [button('Delete', tell(async () => { await ask(one('queries', q.name), { method: 'DELETE' }); data(); }), 'bad')] : [], button('Back', tell(data)),
        button('Try', attempt(async () => { const r = await ask('queries', { method: 'POST', body: { sql: sql.value } }); say(`${t('rows')}: ${r.rows}\n${r.begins}`); })),
        button('Save', attempt(async () => { if (!n.value.trim()) return n.focus(); const r = await ask(one('queries', n.value.trim()), { method: 'PUT', body: { sql: sql.value, documents: docs.filter(d => d[0].checked).map(d => d[0].value) } }); if (r.error) throw new Error(r.error); data(); }), 'main')));
  }

  return { box, show, send, join, draw: () => draw(), get on() { return !!at && (!locked || !!word); } };
}
