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
  get state() { const s = JSON.parse(this.store.get('owner') ?? 'null'); return s?.mark === this.mark ? { used: {}, ...s } : { mark: this.mark, keys: [], open: {}, used: {} }; }
  set state(s) {
    const now = this.now();
    for (const k of ['open', 'used']) for (const [n, until] of Object.entries(s[k])) if (until < now) delete s[k][n];
    this.store.put('owner', JSON.stringify(s));
  }
  /** Something that only this server can have said. */
  async sign(b) { const k = await crypto.subtle.importKey('raw', enc.encode(this.mark), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']); return new Uint8Array(await crypto.subtle.sign('HMAC', k, b)).slice(0, 16); }
  get locked() { return this.state.keys.length > 0; }
  /** Whether a request comes from someone who is signed in, or needn't be. */
  async allowed(header) {
    const s = this.state;
    if (!s.keys.length) return true;
    const t = /^Bearer ([\w-]{43})$/.exec(header ?? '')?.[1];
    return !!t && s.open[b64(await hash(t))] > this.now();
  }
  async signedIn(header) { return this.locked && this.allowed(header); }

  /**
   * What the device is asked for: a new passkey, or one that is known. Anyone may
   * come to sign in, so nothing is written down here: the question itself says when
   * it was asked and what for, with the server's mark. mine: the owner's link was used.
   */
  async start(add, header, host, mine = true) {
    const s = this.state;
    if (!s.keys.length && !mine) throw new Error('this server has no passkey yet. Open the owner’s link first');
    if (add && s.keys.length && !await this.allowed(header)) throw new Error('sign in first, then add another passkey');
    const kind = !s.keys.length ? 1 : add ? 2 : 0, body = new Uint8Array(25);
    crypto.getRandomValues(body.subarray(0, 16));
    new DataView(body.buffer).setFloat64(16, this.now());
    body[24] = kind;
    const all = new Uint8Array(41);
    all.set(body); all.set(await this.sign(body), 25);
    return { challenge: b64(all), fresh: kind > 0, host, user: b64(await this.sign(enc.encode('user'))), known: kind === 2 ? s.keys.map(k => k.id) : [] };
  }
  /** What the device answered. Gives a word that opens the list for a month. */
  async finish(a, origin) {
    const s = this.state, client = unb64(a.client), said = JSON.parse(new TextDecoder().decode(client)), all0 = unb64(said.challenge ?? ''), body = all0.slice(0, 25);
    const at = all0.length === 41 && same(all0.slice(25), await this.sign(body)) ? new DataView(body.buffer).getFloat64(16) : 0;
    if (Math.abs(this.now() - at) > MINUTES * 60e3 || s.used[said.challenge]) throw new Error('this took too long. Try again');
    const asked = { fresh: body[24] > 0 };
    // Two people with the owner's link: the first one has it.
    if (body[24] === 1 && s.keys.length) throw new Error('this server got a passkey in the meantime');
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
    s.used[said.challenge] = this.now() + MINUTES * 120e3;
    this.state = s;
    return { word, until };
  }
  /** This one is signed out, or everyone. */
  async out(header) { const s = this.state; if (header) delete s.open[b64(await hash(header.replace(/^Bearer /, '')))]; else s.open = {}; this.state = s; return 'signed out'; }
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
      ? await navigator.credentials.create({ publicKey: { challenge, rp: { id: q.host, name: 'Lilavati' }, user: { id: un(q.user), name: 'Owner of ' + q.host, displayName: 'Owner' }, pubKeyCredParams: [{ type: 'public-key', alg: -7 }, { type: 'public-key', alg: -257 }], excludeCredentials: known, authenticatorSelection: { residentKey: 'required', userVerification: 'required' } } })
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
  return new Response(`<!DOCTYPE html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Lilavati</title><style nonce="${nonce}">body{font:17px/1.5 system-ui,sans-serif;max-width:22em;margin:12vh auto;padding:20px 24px;color:#1c2340;background:#fff;border:4px solid;box-shadow:8px 8px 0 #1c234040}html{background:#c5e4f1;padding:0 16px}h1{font-size:22px;margin:0}button{font:inherit;padding:12px 20px;border:2px solid #1c2340;background:#1f6b4a;color:#fff;min-height:48px;width:100%}button:disabled{opacity:.5}@media(prefers-color-scheme:dark){html{background:#12162a}body{color:#e8ebf0;background:#1c2340}}</style><body><h1>Lilavati</h1><p role="status"></p><button hidden></button><script nonce="${nonce}">${script}</script></html>`, { headers: { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store', 'referrer-policy': 'no-referrer', 'x-content-type-options': 'nosniff', 'content-security-policy': `default-src 'none'; script-src 'nonce-${nonce}'; style-src 'nonce-${nonce}'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'` } });
}
export const nonce = random;
