// A document that lives on a server, open in several places at once. Changes
// travel as whole documents and are joined element by element by the engine.
export function together({ E, address, start, update, busy, say, status, library = () => {}, waiting = () => {}, fonts = () => {} }) {
  // `met` says that this connection has told where the document is.
  let ws, met = false, base = null, settled = null, may = 'view', wait = 1000, left = false, timer = 0, sent = null;
  const text = () => E.text('@save');
  const push = () => {
    clearTimeout(timer);
    if (left || !met || may !== 'edit' || ws?.readyState !== 1) return;
    if (busy()) { timer = setTimeout(push, 400); return; }
    const mine = text();
    // Until the last one is answered, another would start from the same version.
    if (mine === settled || sent) return;
    sent = { text: mine, id: Math.random().toString(36).slice(2) };
    ws.send(JSON.stringify({ type: 'edit', rev: base.rev, text: mine, id: sent.id }));
  };
  // One after the other, and never under someone's finger.
  const queue = [];
  const next = () => {
    if (!queue.length) return;
    if (busy()) { clearTimeout(next.t); next.t = setTimeout(next, 200); return; }
    take(queue.shift());
    next();
  };
  const take = m => {
    // The change was no change, such as moving something back.
    if (m.type === 'same') { if (sent) { settled = sent.text; sent = null; api.touch(); } return; }
    if (m.rev < base.rev) return;
    // Whether this has my last change, also when the answer to it was lost.
    const mine = text(), own = sent && (m.for === sent.id || m.done?.includes(sent.id));
    try {
      if (mine === settled) E.text('@adopt', m.text);
      else if (mine !== m.text) E.call('@join', { base: own ? sent.text : base.text, theirs: m.text });
    } catch (e) { say(`Can't take over a change: ${e.message}`); return; }
    // My change is still on its way. The answer will hold it on top of this one.
    if (sent && !own && !m.done && !m.late) sent.text = E.text('@merge', JSON.stringify({ base: base.text, ours: sent.text, theirs: m.text }));
    const now = text();
    if (mine === settled || now === m.text) settled = now;
    else { settled = m.text; api.touch(); }
    base = { rev: m.rev, text: m.text };
    if (m.done) met = true;
    if (own || m.late || m.done) sent = null;
    update(m.by);
  };
  const connect = () => {
    status('connecting');
    const own = ws = new WebSocket(address);
    ws.onmessage = e => {
      if (own !== ws || own.readyState > 1) return;
      wait = 1000;
      const m = JSON.parse(e.data);
      if (m.type === 'library') library(m);
      else if (m.type === 'doc') {
        m.library?.forEach(library);
        if (m.fonts?.length) setTimeout(() => fonts(m.fonts));
        if (m.may) { may = m.may; waiting(m.waiting ?? null); }
        status(may);
        if (base) { queue.push(m); next(); }
        else { E.text('@block', '' + m.block); base = { rev: m.rev, text: m.text }; start(m); settled = text(); met = true; }
      } else if (m.type === 'clashes') say(`Changed by both at once, and the other stayed: ${m.clashes[0]}${m.clashes.length > 1 ? `, and ${m.clashes.length - 1} more` : ''}`);
      else if (m.type === 'same') { queue.push(m); next(); }
      else if (m.type === 'fonts') fonts(m.fonts);
      else if (m.type === 'waiting') { if (may === 'edit') waiting(m.waiting); }
      else if (m.type === 'decided') { if (m.error) say(m.error); else if (m.kept && m.some) say('What you chose is in the document.'); else if (m.clashes) say(`Changed by both at once, and the other stayed: ${m.clashes[0]}`); }
      else if (m.type === 'history') { const w = asked.get(m.id); asked.delete(m.id); if (w) m.error ? w[1](new Error(m.error)) : w[0](m.is); }
      else if (m.type === 'gone') { say('This document was deleted. What you see is still here; use Save to keep it.'); api.leave(); }
      else if (m.type === 'over') { say('This link was cancelled. What you see is still here, but changes stay with you.'); api.leave(); }
      else if (m.type === 'error') { sent = null; say(`The change was not taken: ${m.message}`); }
    };
    ws.onclose = () => {
      if (left || own !== ws) return;
      // The next connection starts with the whole document again.
      met = false;
      queue.length = 0;
      status('offline');
      setTimeout(connect, wait);
      wait = Math.min(wait * 2, 30000);
    };
  };
  const asked = new Map();
  const api = {
    address,
    /** Claude's changes that wait: keep them, or not. */
    decide(keep, time, only) { ws.send(JSON.stringify({ type: 'decide', keep, time, only })); },
    /** Something about earlier versions. */
    history(q) { return new Promise((ok, no) => { if (!met || ws?.readyState !== 1) return no(new Error('Not connected.')); const id = Math.random().toString(36).slice(2); asked.set(id, [ok, no]); ws.send(JSON.stringify({ type: 'history', id, ...q })); }); },
    get may() { return may; },
    /** A setting, from someone who may change nothing else. */
    customize(name, value) { if (met && ws?.readyState === 1) ws.send(JSON.stringify({ type: 'customize', name, value })); else say('Not connected. The change stays here only.'); },
    /** Another document on the same server, whose components this one uses. */
    ask(name) { if (met && ws?.readyState === 1) ws.send(JSON.stringify({ type: 'ask', name })); },
    /** The document may have changed here. */
    touch() { clearTimeout(timer); timer = setTimeout(push, 500); },
    leave() { left = true; clearTimeout(timer); ws?.close(); status(null); },
  };
  connect();
  return api;
}
