// Several files in one: a .zip without packing, since PDFs are packed already.
const TABLE = Uint32Array.from({ length: 256 }, (_, n) => { for (let k = 0; k < 8; k++) n = n & 1 ? 0xEDB88320 ^ n >>> 1 : n >>> 1; return n; });
const crc = b => { let c = -1; for (const x of b) c = TABLE[(c ^ x) & 255] ^ c >>> 8; return ~c >>> 0; };
/** files: [name, text or bytes][]. Gives the bytes of the archive. */
export function zip(files) {
  const parts = [], list = [], enc = new TextEncoder();
  let at = 0;
  const head = (sign, n, f) => { const v = new DataView(new ArrayBuffer(n)); v.setUint32(0, sign, true); f(v); return new Uint8Array(v.buffer); };
  for (const [name, what] of files) {
    const n = enc.encode(name), b = typeof what === 'string' ? enc.encode(what) : what, sum = crc(b), from = at;
    // 0x800: names are UTF-8. The date is the first that a .zip knows.
    const same = (v, o) => { v.setUint16(o, 20, true); v.setUint16(o + 2, 0x800, true); v.setUint16(o + 8, 0x21, true); v.setUint32(o + 10, sum, true); v.setUint32(o + 14, b.length, true); v.setUint32(o + 18, b.length, true); v.setUint16(o + 22, n.length, true); };
    parts.push(head(0x04034b50, 30, v => same(v, 4)), n, b);
    list.push(head(0x02014b50, 46, v => { v.setUint16(4, 20, true); same(v, 6); v.setUint32(42, from, true); }), n);
    at += 30 + n.length + b.length;
  }
  const size = list.reduce((s, p) => s + p.length, 0);
  const all = [...parts, ...list, head(0x06054b50, 22, v => { v.setUint16(8, files.length, true); v.setUint16(10, files.length, true); v.setUint32(12, size, true); v.setUint32(16, at, true); })];
  const out = new Uint8Array(at + size + 22);
  let o = 0;
  for (const p of all) { out.set(p, o); o += p.length; }
  return out;
}
