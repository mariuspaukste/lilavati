// Signing in, and the documents that are kept in the database of a server, such
// as the one that Claude writes to: the list, who may open them, and the
// owner's tables.
import { el } from './dom.js';
import { t } from './i18n.js';
import { backups } from './backups.js';
import { versions, waiting } from './history.js';

const MAY = { view: 'Read', fill: 'Fill in the settings', edit: 'Change everything' };
const ENDS = [[0, 'Never'], [1, 'In a day'], [7, 'In a week'], [30, 'In 30 days'], [90, 'In 90 days'], [365, 'In a year']];
const day = s => new Date(s).toLocaleDateString([], { day: 'numeric', month: 'short', year: 'numeric' });

/**
 * site: the server of this page, or null. changed(): the list has to be made anew.
 * local: what this browser keeps, with read() and remove(id). readable(body): its text.
 */
export function server({ letters, site, give, find, tile, sheet, done, toast, pop, pick, file, download, get, put, drop, copy, changed, local, readable }) {
  /** Its address, the word that signs in, what is there, and whether it answers. */
  let at = null, word = null, all = [], locked = false, up = false, alone = false, later = false, nocopy = null, draw = () => {};
  const box = el('section', { hidden: true }), row = (...c) => el('div', { className: 'row' }, ...c), button = (label, onclick, className = '') => el('button', { onclick, className }, label);
  const tell = f => async (...a) => { try { return await f(...a); } catch (e) { if (!e.locked) toast(e.message); } };

  async function ask(part, { method = 'GET', body, query = '', first = false } = {}) {
    const r = await fetch(at.replace(/shelf$/, part) + query, { method, body: typeof body === 'string' || body instanceof Blob || !body ? body : JSON.stringify(body), headers: word ? { authorization: 'Bearer ' + word } : {} }), j = await r.json().catch(() => ({ error: t('it doesn’t answer as a Lilavati server') }));
    if (r.status === 401) { word = null; await drop('word'); locked = j.locked !== false; up = false; if (!first) await changed(); throw Object.assign(new Error(t('Sign in first.')), { locked: true }); }
    if (!r.ok || j.error && !j.name) throw new Error(j.error ?? r.status);
    return j;
  }
  const one = (part, name) => `${part}/${encodeURIComponent(name)}`;

  /** The fonts of the server, once somebody is signed in. */
  const raw = async (path, o = {}, part = 'fonts') => { const r = await fetch(at.replace(/shelf$/, part) + path, { ...o, headers: word ? { authorization: 'Bearer ' + word } : {} }); if (!r.ok) throw new Error((await r.json().catch(() => ({}))).error ?? r.status); return r; };
  const fonts = () => on() ? { put: (bytes, name) => raw(name ? '?name=' + encodeURIComponent(name) : '', { method: 'PUT', body: bytes }), drop: name => raw('/' + encodeURIComponent(name), { method: 'DELETE' }) } : null;
  let had = '';
  async function lettered() {
    const list = await (await raw('')).json(), now = JSON.stringify(list);
    if (now === had) return;
    had = now;
    await letters.take(list, async id => new Uint8Array(await (await raw('/' + id)).arrayBuffer()));
  }

  /** An address from a link. The person says whether this server belongs here. */
  function join(address) {
    const u = URL.canParse(address) && new URL(address);
    if (!u || u.protocol !== 'https:' && !['localhost', '127.0.0.1'].includes(u.hostname) || !/\/shelf$/.test(u.pathname)) return toast('This isn’t the address of a server.');
    if (address === at) return;
    sheet('Show the documents of a server here?', `${u.host} ${t('will be on this list. What you put there is kept there, and everyone who has this link can change it, unless it is protected with a passkey.')}`, row(button('Cancel', done), button('Show them', async () => { await put('server', address); await drop('word'); await drop('alone'); [at, word, alone, later] = [address, null, false, false]; done(); changed(); }, 'main')));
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
      // The passkey opens the list from now on, so the owner's link isn't kept here.
      [word, at, alone] = [e.data.word, from + '/me/shelf', false];
      await put('word', word); await put('server', at); await drop('alone');
      toast('You are signed in for 30 days.');
      await changed();
      if ((await local.read()).length) move();
    });
  }
  /** The first thing that is seen: who are you? Without a server, or for someone who works without one, there is no question. */
  const login = el('section', { id: 'login', hidden: true });
  function gate() {
    const own = at && !/\/me\/shelf$/.test(at), ask = !!at && !word && !alone && (locked || (own ? !later && up : true));
    login.hidden = !ask;
    if (!ask) return false;
    const without = button('Go on without signing in', async () => { alone = true; await put('alone', true); changed(); }, 'plain');
    login.replaceChildren(el('div', {}, el('img', { className: 'logo', src: 'logo.svg', alt: '' }), el('h1', {}, 'Lilavati'), ...(locked
      ? [el('p', {}, 'Your templates and data are in your database. Sign in with the fingerprint, face or code of your device.'), button('Sign in', () => sign(), 'main'), without]
      : own ? [el('p', {}, 'Create your passkey. From then on only you get to your templates and data, on any device, with a fingerprint, a face or a code.'), button('Create a passkey', () => sign(), 'main'), button('Later', () => { later = true; changed(); }, 'plain')]
        : up === null ? [el('p', {}, 'The server doesn’t answer. Look at your connection.'), button('Try again', () => changed(), 'main'), without]
          : [el('p', {}, 'This server has no passkey yet. Open its owner’s link once on this device, the one that Claude gives as templates_page.'), without])));
    return true;
  }
  const out = () => sheet('Sign out?', 'Your templates stay in the database.', row(button('Cancel', done), button('Everywhere', tell(async () => { done(); await ask('shelf', { method: 'DELETE', query: '?all' }); await gone(); })), button('Sign out', tell(async () => { done(); await ask('shelf', { method: 'DELETE' }).catch(() => {}); await gone(); }), 'main')));
  const gone = async () => { word = null; locked = true; await drop('word'); changed(); };
  /** The button at the top right of the list. */
  const badge = el('button', { hidden: true });
  badge.onclick = () => {
    if (!word && !on()) { alone = false; drop('alone').then(changed); return; }
    const r = badge.getBoundingClientRect();
    pop([r.right, r.bottom], [['Data tables', tell(data)], ['Backups', copies], '-', ...(locked ? [['Add another passkey', () => sign(true)], ['Sign out', out]] : [['Create a passkey', () => sign()], ['Take off this list', async () => { await drop('server'); at = null; changed(); }]])], true);
  };
  const on = () => up === true;

  const copies = backups({ sheet, done, toast, pick, ask, raw: path => raw('', {}, path), tell, button, row, download, changed });

  /** Asks the server for its list. True if the templates are kept there. */
  async function show() {
    if (!at) at = await get('server').catch(() => null) ?? (site ? site + '/me/shelf' : null);
    word ??= await get('word').catch(() => null) ?? null;
    alone = !word && !!await get('alone').catch(() => false);
    if (at && !alone) try {
      if (word || !/\/me\/shelf$/.test(at)) { ({ documents: all, locked, backup: nocopy = null } = await ask('shelf', { first: true })); up = true; look(); await lettered().catch(() => {}); }
      else { const r = await fetch(at); locked = (await r.json()).locked !== false; up = false; all = []; }
    } catch (e) { all = []; if (!e.locked) { up = null; locked = !!word && locked; } if (word && !e.locked) toast(`${t('The server doesn’t answer')}: ${e.message}`); }
    else { up = false; all = []; }
    badge.hidden = !at;
    badge.textContent = t(on() ? 'Server' : 'Sign in');
    box.hidden = !on();
    const list = el('div', { className: 'list' }), script = async d => { const r = await ask(one('shelf', d.name)); for (const l of r.libraries) give(l); return r.script; };
    box.replaceChildren(...nocopy ? [el('p', { className: 'bad' }, `${t('No backup could be made')}: ${nocopy} `, button('Backups', copies))] : [], ...all.length ? [list] : [el('p', { className: 'none' }, 'Nothing here yet. Make something new, bring in a file, or begin with an example.')]);
    draw = () => {
      const q = find.value.toLowerCase().trim();
      list.replaceChildren(...all.filter(d => d.name.toLowerCase().includes(q)).map(d => tile({ name: d.name, key: 'far:' + d.name + d.changed, changed: Date.parse(d.changed), note: d.stops ? `${t('It doesn’t work')}${d.stops.line ? `, ${t('line')} ${d.stops.line}` : ''}: ${d.stops.what}` : d.waiting ? 'Claude suggests changes' : '', bad: !!d.stops, body: () => script(d), open: () => location.assign(d.links.edit) }, [
        ['Open', () => location.assign(d.links.edit)],
        ['Rename', () => rename(d)],
        ['Make a copy', tell(async () => { await write(free(`${d.name} (${t('copy')})`), await script(d)); changed(); })],
        ...(d.waiting ? [['See what Claude suggests', tell(() => suggested(d))]] : []),
        ['History', tell(() => earlier(d))],
        ['Changes by Claude', tell(() => asks(d))],
        ['Links for others', tell(() => links(d.name))],
        ['Save to a file', tell(async () => file({ name: d.name, body: await script(d) }))],
        ['PDF', () => open(d.links.pdf, '_blank', 'noopener')],
        ['Copy to this browser', tell(async () => copy(d.name, await script(d)))], '-',
        ['Delete', () => sheet(`${t('Delete')} “${d.name}”?`, 'It is deleted for everyone who has a link to it.', row(button('Cancel', done), button('Save to a file', tell(async () => file({ name: d.name, body: await script(d) }))), button('Delete', tell(async () => { done(); await ask(one('shelf', d.name), { method: 'DELETE' }); changed(); }), 'bad')))],
      ])));
    };
    draw();
    return on();
  }

  /** Documents that nobody looked at since something changed: does each still work? The list says so once it is known. */
  let looking = false;
  async function look() {
    if (looking || !all.some(d => d.unknown)) return;
    looking = true;
    try { for (let i = 0, r; i < 50 && (r = await ask('health', { method: 'POST' })).left !== undefined; i++) { for (const d of all) { delete d.stops; const s = r.stopped.find(s => s.name === d.name); if (s) d.stops = s; } if (!r.left) { for (const d of all) delete d.unknown; draw(); break; } } } catch { /* The list is right without it. */ }
    looking = false;
  }

  // ---- changing what is there

  const has = name => all.some(d => d.name === name);
  /** This name, or with a number if it is taken. */
  const free = name => { const n = (name || t('Untitled')).trim().replace(/[\s/\\]+/g, ' ').slice(0, 74); let i = 1, x = n; while (has(x)) x = `${n} (${++i})`; return x; };
  async function write(name, body) {
    const r = await ask(one('shelf', name), { method: 'PUT', body });
    if (!has(r.name)) all.push({ name: r.name, changed: new Date().toISOString(), links: r.links });
    return r;
  }
  /** Something new in the database, opened. */
  /** Something new that isn't opened. Gives the name that it got: none that is there is written over. */
  const place = async (name, body) => { ({ documents: all } = await ask('shelf')); return (await write(free(name), body)).name; };
  const visit = async name => { if (!has(name)) ({ documents: all } = await ask('shelf')); const d = all.find(d => d.name === name); if (!d) throw new Error(`there is no document "${name}"`); location.assign(d.links.edit); };
  const make = tell(async (name, body) => { const r = await write(free(name), readable(body)); location.assign(r.links.edit); });
  /** Files that become documents. One that has the name of another is a new version of it if `replace` says so. */
  const take = tell(async (news, replace) => { let r; for (const n of news) r = await write(replace && has(n.name) ? n.name : free(n.name), readable(n.body)); if (news.length === 1) location.assign(r.links.edit); else { toast(`${news.length} ${t('imported')}.`); changed(); } });
  function rename(d) {
    const n = el('input', { value: d.name, maxLength: 80, onkeydown: e => { if (e.key === 'Enter') go(); } });
    const go = tell(async () => { if (!n.value.trim()) return n.focus(); await ask(one('shelf', d.name), { method: 'POST', body: { name: n.value } }); done(); changed(); });
    sheet('Rename', 'The links in “For anyone” change with the name. Those that you gave to somebody still work.', el('label', { className: 'full' }, 'Name', n), row(button('Cancel', done), button('Rename', go, 'main')));
    n.select();
  }
  const post = (part, name, body) => ask(one(part, name), { method: 'POST', body });
  const earlier = d => versions({ sheet, done, toast }, d.name, {
    versions: () => ask(one('shelf', d.name), { query: '?versions' }),
    compare: (from, to) => ask(one('shelf', d.name), { query: `?compare=${from}&to=${to}` }),
    mark: (rev, label) => post('mark', d.name, { rev, label }),
    restore: async rev => { const { script } = await ask(one('shelf', d.name), { query: '?rev=' + rev }); await write(d.name, script); changed(); },
  });
  async function suggested(d) {
    const { waiting: w } = await ask(one('shelf', d.name), { query: '?waiting' });
    if (!w) return changed();
    waiting({ sheet, done }, w, tell(async (keep, only) => { const r = await post('waiting', d.name, { keep, time: w.time, only }); toast(keep ? r.clashes ? `${t('Changed by both at once, and the other stayed')}: ${r.clashes[0]}` : 'The changes are in the document.' : 'The document stays as it was.'); changed(); }));
  }
  async function asks(d) {
    const { ask: now } = await ask(one('shelf', d.name), { query: '?waiting' });
    const pick = v => tell(async () => { await post('waiting', d.name, { ask: v }); done(); toast(v ? 'Claude asks before it changes this document.' : 'Claude changes this document at once.'); });
    sheet('Changes by Claude', d.name, el('div', { className: 'cards' }, ...[[true, 'Ask me first', 'You see what changes, and keep or discard it'], [false, 'Change at once', 'Each version is still in the history']].map(([v, l, h]) => { const b = el('button', { onclick: pick(v) }, el('b', {}, l), el('small', {}, h)); b.setAttribute('aria-pressed', v === now); return b; })));
  }

  /** All that this browser keeps goes into the database, with its earlier versions. Each is taken out here once it is read back the same. */
  async function move() {
    const items = await local.read();
    if (!items.length) return;
    const say = el('p', { role: 'status' }), go = button('Move all', async () => {
      go.disabled = no.disabled = true;
      let n = 0; const left = [];
      for (const i of items) {
        say.textContent = `${++n} / ${items.length}: ${i.name}`;
        try {
          const last = readable(i.body), name = free(i.name);
          for (const o of [...i.old ?? []].reverse()) { let s; try { s = readable(o.body); } catch { continue; } if (s !== last) await write(name, s).catch(() => {}); }
          const r = await write(name, last);
          if ((await ask(one('shelf', r.name))).script.trim() !== last.trim()) throw new Error(t('what came back isn’t the same'));
          await local.remove(i.id);
        } catch (e) { if (e.locked) return; left.push(`${i.name}: ${e.message}`); }
      }
      done();
      await changed();
      if (left.length) sheet('Some are still in this browser', '', el('pre', {}, left.join('\n'))); else toast('All of them are in your database now.');
    }, 'main'), no = button('Not now', done);
    sheet(`${t('Move templates to your database')}: ${items.length}`, 'They go there with their earlier versions, and are taken out of this browser once they are safely there. Then you have them on every device.', say, row(no, go));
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
      row(button('Cancel all links', () => sheet('Cancel all links?', `${t('Nobody gets to this document with a link they have, and whoever has it open is sent away. You get new links here.')}`, row(button('Back', again), button('Cancel all links', tell(async () => { await ask(one('links', name), { method: 'DELETE', query: '?all' }); await changed(); again(); }), 'bad'))), 'bad'),
        button('Make a link', tell(async () => { await ask(one('links', name), { method: 'POST', body: { may: may.value, label: who.value, days: +ends.value } }); again(); }), 'main')));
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
      row(button('New query', () => query({ name: '', sql: `SELECT *\nFROM ${tables[0]?.name ?? 'sales'}`, documents: [] }), 'main')));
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

  return { fonts, box, login, badge, show, gate, join, make, place, visit, take, move, has: n => has(n), draw: () => draw(), get on() { return on(); } };
}
