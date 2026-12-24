// The compiled editor. Numbers go in, bytes come out of one shared buffer.
const enc = new TextEncoder(), dec = new TextDecoder();

export function wrap(raw) {
  // raw: input(kind,a,b,c) -> flags, paint(which,page,scale) -> ArrayBuffer, exec(name, arg) -> Uint8Array
  const run = (name, arg = '') => {
    const out = raw.exec(name, typeof arg === 'string' || arg instanceof Uint8Array ? arg : JSON.stringify(arg));
    if (out[0] !== 1) throw new Error(dec.decode(out.subarray(1)));
    return out.subarray(1);
  };
  return {
    input: (kind, a = 0, b = 0, c = 0) => raw.input(kind, a, b, c),
    paint(which, page = 0, scale = 1) {
      const buf = raw.paint(which, page, scale);
      return { u: new Uint32Array(buf), f: new Float32Array(buf), b: new Uint8Array(buf) };
    },
    bytes: run,
    text: (name, arg) => dec.decode(run(name, arg)),
    call(name, arg) { const s = dec.decode(run(name, arg)); return s ? JSON.parse(s) : null; },
  };
}

export async function fromWasm(source) {
  // A module that is compiled already, as Cloudflare hands it over, gives the instance itself.
  const { instance } = source instanceof WebAssembly.Module ? { instance: await WebAssembly.instantiate(source, {}) } : source instanceof Response
    ? await WebAssembly.instantiateStreaming(source, {}).catch(async () => WebAssembly.instantiate(await (await fetch(source.url)).arrayBuffer(), {}))
    : await WebAssembly.instantiate(source, {});
  const x = instance.exports;
  // Memory can move when it grows, so look it up on every use, and copy out.
  const out = () => { const p = x.out() >>> 0; return x.memory.buffer.slice(p, p + (x.out_len() >>> 0)); };
  return wrap({
    input: (k, a, b, c) => x.input(k, a, b, c),
    paint(which, page, scale) { x.paint(which, page, scale); return out(); },
    exec(name, arg) {
      const n = enc.encode(name), a = typeof arg === 'string' ? enc.encode(arg) : arg;
      const p = x.arg(n.length + a.length) >>> 0;
      const m = new Uint8Array(x.memory.buffer);
      m.set(n, p);
      m.set(a, p + n.length);
      x.exec(n.length);
      return new Uint8Array(out());
    },
  });
}
