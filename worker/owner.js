// The owner signs in with a passkey: the fingerprint, face or code of a device.
// Until there is one, the owner's link alone opens the list, and whoever has it
// may add the first. After that only someone signed in can add another.
const enc = new TextEncoder(), DAYS = 30, MINUTES = 5;
const b64 = b => btoa(String.fromCharCode(...new Uint8Array(b))).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '');
const unb64 = s => Uint8Array.from(atob(String(s).replaceAll('-', '+').replaceAll('_', '/')), c => c.charCodeAt(0));
const hash = async b => new Uint8Array(await crypto.subtle.digest('SHA-256', typeof b === 'string' ? enc.encode(b) : b));
const same = (a, b) => a.length === b.length && a.every((x, i) => x === b[i]);
const random = () => b64(crypto.getRandomValues(new Uint8Array(32)));

/** An ECDSA signature the way passkeys give it (DER), as two numbers of 32 bytes. */
function numbers(der) {
  const out = new Uint8Array(64);
  let at = der[1] & 128 ? 2 + (der[1] & 127) : 2;
  for (const end of [32, 64]) {
    if (der[at] !== 2) throw new Error('this signature can’t be read');
    let n = der.slice(at + 2, at + 2 + der[at + 1]);
    at += 2 + der[at + 1];
    while (n.length > 32 && n[0] === 0) n = n.slice(1);
    if (n.length > 32) throw new Error('this signature can’t be read');
    out.set(n, end - n.length);
  }
  return out;
}

export class Owner {
  /** store: as for the documents. mark: changes with the KEY of the server, and passkeys of another KEY don't count. */
  constructor(store, mark, now = () => Date.now()) { this.store = store; this.mark = mark; this.now = now; }
  get state() { const s = JSON.parse(this.store.get('owner') ?? 'null'); return s?.mark === this.mark ? s : { mark: this.mark, id: random(), keys: [], open: {}, asked: {} }; }
  set state(s) {
    const now = this.now();
    for (const k of ['open', 'asked']) for (const [n, until] of Object.entries(s[k])) if ((until.until ?? until) < now) delete s[k][n];
    this.store.put('owner', JSON.stringify(s));
  }
  get locked() { return this.state.keys.length > 0; }
  /** Whether a request comes from someone who is signed in, or needn't be. */
  async allowed(header) {
    const s = this.state;
    if (!s.keys.length) return true;
    const t = /^Bearer ([\w-]{43})$/.exec(header ?? '')?.[1];
    return !!t && s.open[b64(await hash(t))] > this.now();
  }
  async signedIn(header) { return this.locked && this.allowed(header); }

  /** What the device is asked for: a new passkey, or one that is known. */
  async start(add, header, host) {
    const s = this.state, fresh = !s.keys.length || add;
    if (add && s.keys.length && !await this.allowed(header)) throw new Error('sign in first, then add another passkey');
    const challenge = random();
    if (Object.keys(s.asked).length > 200) throw new Error('too many tries. Wait some minutes');
    s.asked[challenge] = { until: this.now() + MINUTES * 60e3, fresh };
    this.state = s;
    return { challenge, fresh, host, user: s.id, known: s.keys.map(k => k.id) };
  }
  /** What the device answered. Gives a word that opens the list for a month. */
  async finish(a, origin) {
    const s = this.state, client = unb64(a.client), said = JSON.parse(new TextDecoder().decode(client)), asked = s.asked[said.challenge];
    if (asked) { delete s.asked[said.challenge]; this.state = s; }
    if (!asked || asked.until < this.now()) throw new Error('this took too long. Try again');
    if (said.type !== (asked.fresh ? 'webauthn.create' : 'webauthn.get') || said.origin !== origin || said.crossOrigin) throw new Error('this passkey answered to another page');
    const data = unb64(a.data);
    if (data.length < 37 || !same(data.slice(0, 32), await hash(new URL(origin).hostname))) throw new Error('this passkey belongs to another address');
    // Someone was there, and showed who they are.
    if ((data[32] & 5) !== 5) throw new Error('the device didn’t check who you are');
    if (asked.fresh) {
      const n = data[53] << 8 | data[54], id = b64(data.slice(55, 55 + n));
      if (!(data[32] & 64) || id !== a.id) throw new Error('this passkey can’t be read');
      if (![-7, -257].includes(a.kind)) throw new Error('this kind of passkey isn’t known here');
      await key(a);
      if (s.keys.length >= 20) throw new Error('20 passkeys at most');
      if (!s.keys.some(k => k.id === id)) s.keys.push({ id, kind: a.kind, open: a.open, name: String(a.name ?? '').slice(0, 60), made: this.now() });
    } else {
      const k = s.keys.find(k => k.id === a.id);
      if (!k) throw new Error('this passkey isn’t known here');
      const all = new Uint8Array(data.length + 32), sign = unb64(a.sign);
      all.set(data); all.set(await hash(client), data.length);
      if (!await crypto.subtle.verify(k.kind === -7 ? { name: 'ECDSA', hash: 'SHA-256' } : 'RSASSA-PKCS1-v1_5', await key(k), k.kind === -7 ? numbers(sign) : sign, all)) throw new Error('the signature is wrong');
    }
    const word = random(), until = this.now() + DAYS * 864e5;
    s.open[b64(await hash(word))] = until;
    this.state = s;
    return { word, until };
  }
  /** Everyone who is signed in has to do it again. */
  out() { const s = this.state; s.open = {}; this.state = s; return 'signed out'; }
}
const key = k => crypto.subtle.importKey('spki', unb64(k.open), k.kind === -7 ? { name: 'ECDSA', namedCurve: 'P-256' } : { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' }, false, ['verify']);

/** The page on the server's own address where the passkey is used. It tells only our page what came of it. */
export function page(home, nonce) {
  const script = `
const home = ${JSON.stringify(home)}, add = new URLSearchParams(location.hash.slice(1)).has('add'), say = t => { document.querySelector('p').textContent = t; }, go = document.querySelector('button');
const b64 = b => btoa(String.fromCharCode(...new Uint8Array(b))).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, ''), un = s => Uint8Array.from(atob(s.replaceAll('-', '+').replaceAll('_', '/')), c => c.charCodeAt(0));
let word = '';
const ask = async (what, body) => { const r = await fetch(location.pathname + '/' + what, { method: 'POST', body: JSON.stringify(body), headers: word ? { authorization: 'Bearer ' + word } : {} }), j = await r.json(); if (!r.ok) throw new Error(j.error); return j; };
addEventListener('message', e => { if (e.origin === home && typeof e.data?.word === 'string') word = e.data.word; });
opener?.postMessage({ lilavati: 'ready' }, home);
go.onclick = async () => {
  go.disabled = true;
  try {
    const q = await ask('start', { add }), challenge = un(q.challenge), known = q.known.map(id => ({ type: 'public-key', id: un(id) }));
    const c = q.fresh
      ? await navigator.credentials.create({ publicKey: { challenge, rp: { id: q.host, name: 'Lilavati' }, user: { id: un(q.user), name: 'Owner of ' + q.host, displayName: 'Owner' }, pubKeyCredParams: [{ type: 'public-key', alg: -7 }, { type: 'public-key', alg: -257 }], excludeCredentials: known, authenticatorSelection: { residentKey: 'preferred', userVerification: 'required' } } })
      : await navigator.credentials.get({ publicKey: { challenge, rpId: q.host, allowCredentials: known, userVerification: 'required' } });
    const r = c.response;
    const got = await ask('finish', { id: c.id, client: b64(r.clientDataJSON), ...q.fresh ? { data: b64(r.getAuthenticatorData()), open: b64(r.getPublicKey()), kind: r.getPublicKeyAlgorithm(), name: navigator.platform } : { data: b64(r.authenticatorData), sign: b64(r.signature) } });
    if (!opener) return say('It worked, but the page that opened this is gone. Open it again and sign in from there.');
    opener.postMessage({ lilavati: 'in', ...got }, home);
    say('Done. You can close this.');
    close();
  } catch (e) { say(e.name === 'NotAllowedError' ? 'That was stopped. Try again.' : e.message); go.disabled = false; }
};
ask('state', {}).then(s => { document.querySelector('h1').textContent = go.textContent = s.locked ? add ? 'Add a passkey' : 'Sign in' : 'Protect with a passkey'; say(s.locked ? add ? 'On this device, or on another one that you hold next to it.' : 'Use the passkey of this server.' : 'From then on, only you get to the list of documents and the data tables: with the fingerprint, face or code of your device. Links to single documents work as before.'); go.hidden = false; }, e => say(e.message));`;
  return new Response(`<!DOCTYPE html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Lilavati</title><style nonce="${nonce}">body{font:17px/1.5 system-ui,sans-serif;max-width:26em;margin:12vh auto;padding:0 20px;color:#1c2340;background:#f4f6f2}h1{font-size:22px}button{font:inherit;padding:12px 20px;border:0;background:#1f6b4a;color:#fff;min-height:48px}button:disabled{opacity:.5}@media(prefers-color-scheme:dark){body{color:#e8ebf0;background:#161b26}}</style><h1>Lilavati</h1><p role="status"></p><button hidden></button><script nonce="${nonce}">${script}</script></html>`, { headers: { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store', 'referrer-policy': 'no-referrer', 'x-content-type-options': 'nosniff', 'content-security-policy': `default-src 'none'; script-src 'nonce-${nonce}'; style-src 'nonce-${nonce}'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'` } });
}
export const nonce = random;
