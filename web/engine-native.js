// Talks to the native engine in `devserver`, for work without a WASM build.
import { wrap } from './engine.js';

function post(path, body) {
  const r = new XMLHttpRequest();
  r.open('POST', '/engine/' + path, false);
  r.overrideMimeType('text/plain; charset=x-user-defined');
  r.send(body);
  return Uint8Array.from(r.responseText, c => c.charCodeAt(0) & 255);
}
export function connect() {
  post('reset', '');
  const enc = new TextEncoder();
  return wrap({
    input: (...a) => +String.fromCharCode(...post('input', new Float32Array(a))),
    paint: (...a) => post('paint', new Float32Array(a)).buffer,
    exec(name, arg) {
      const n = enc.encode(name), a = typeof arg === 'string' ? enc.encode(arg) : arg, b = new Uint8Array(1 + n.length + a.length);
      b[0] = n.length;
      b.set(n, 1);
      b.set(a, 1 + n.length);
      return post('exec', b);
    },
  });
}
