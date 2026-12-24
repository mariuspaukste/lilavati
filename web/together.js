// A document that lives on a server, open in several places at once. Changes
// travel as whole documents and are joined element by element by the engine.
export function together({ E, address, start, update, busy, say, status }) {
  let ws, base = null, settled = null, may = 'view', wait = 1000, left = false, timer = 0, sent = null;
  const text = () => E.text('@save');
  const push = () => {
    clearTimeout(timer);
    if (left || !base || may !== 'edit' || ws?.readyState !== 1) return;
    if (busy()) { timer = setTimeout(push, 400); return; }
    const mine = text();
    // Until the last one is answered, another would start from the same version.
    if (mine === settled || sent) return;
    sent = { text: mine, id: Math.random().toString(36).slice(2) };
    ws.send(JSON.stringify({ type: 'edit', rev: base.rev, text: mine, id: sent.id }));
  };
  const take = m => {
    // Never under someone's finger.
    if (busy()) { setTimeout(() => take(m), 200); return; }
    if (m.rev < base.rev) return;
    const mine = text(), own = sent && m.for === sent.id;
    try {
      if (mine === settled) E.text('@adopt', m.text);
      // The answer to a change has it already, maybe under other numbers.
      else if (mine !== m.text) E.call('@join', { base: own ? sent.text : base.text, theirs: m.text });
    } catch (e) { say(`Can't take over a change: ${e.message}`); return; }
    const now = text();
    if (mine === settled || now === m.text) settled = now;
    else { settled = m.text; api.touch(); }
    base = { rev: m.rev, text: m.text };
    if (own || m.late) sent = null;
    update(m.by);
  };
  const connect = () => {
    status('connecting');
    ws = new WebSocket(address);
    ws.onmessage = e => {
      wait = 1000;
      const m = JSON.parse(e.data);
      if (m.type === 'doc') {
        if (m.may) may = m.may;
        status(may);
        if (base) take(m);
        else { base = { rev: m.rev, text: m.text }; start(m); settled = text(); }
      } else if (m.type === 'clashes') say(`Changed by both at once, and the other stayed: ${m.clashes[0]}${m.clashes.length > 1 ? `, and ${m.clashes.length - 1} more` : ''}`);
      else if (m.type === 'same') { settled = sent?.text ?? settled; sent = null; }
      else if (m.type === 'gone') { say('This document was deleted. What you see is still here; use Save to keep it.'); api.leave(); }
      else if (m.type === 'error') { sent = null; say(`The change was not taken: ${m.message}`); }
    };
    ws.onclose = () => {
      if (left) return;
      sent = null;
      status('offline');
      setTimeout(connect, wait);
      wait = Math.min(wait * 2, 30000);
    };
  };
  const api = {
    /** The document may have changed here. */
    touch() { clearTimeout(timer); timer = setTimeout(push, 500); },
    leave() { left = true; clearTimeout(timer); ws?.close(); status(null); },
  };
  connect();
  return api;
}
