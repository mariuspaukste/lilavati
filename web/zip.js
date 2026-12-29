// Several files in one, and out again: a .zip (APPNOTE 6.3), written without packing, since PDFs are packed already.
const TABLE = Uint32Array.from({ length: 256 }, (_, n) => { for (let k = 0; k < 8; k++) n = n & 1 ? 0xEDB88320 ^ n >>> 1 : n >>> 1; return n; });
const crc = b => { let c = -1; for (const x of b) c = TABLE[(c ^ x) & 255] ^ c >>> 8; return ~c >>> 0; };
/** What is in an archive: [name, bytes][]. Packed ones are unpacked, and each is held against its checksum. */
export async function unzip(b) {
  const v = new DataView(b.buffer, b.byteOffset, b.length), dec = new TextDecoder(), out = [];
  let end = b.length - 22;
  while (end >= 0 && end > b.length - 66000 && v.getUint32(end, true) !== 0x06054b50) end--;
  if (end < 0 || v.getUint32(end, true) !== 0x06054b50) throw new Error('this is no .zip');
  let at = v.getUint32(end + 16, true), all = 0;
  for (let n = v.getUint16(end + 10, true); n > 0; n--) {
    if (at + 46 > b.length || v.getUint32(at, true) !== 0x02014b50) throw new Error('its list is damaged');
    const how = v.getUint16(at + 10, true), sum = v.getUint32(at + 16, true), size = v.getUint32(at + 20, true), big = v.getUint32(at + 24, true), long = v.getUint16(at + 28, true), from = v.getUint32(at + 42, true), name = dec.decode(b.subarray(at + 46, at + 46 + long));
    at += 46 + long + v.getUint16(at + 30, true) + v.getUint16(at + 32, true);
    if (name.endsWith('/')) continue;
    if ((all += big) > 400e6) throw new Error('it is too large');
    if (from + 30 > b.length) throw new Error(`${name} is cut off`);
    const st = from + 30 + v.getUint16(from + 26, true) + v.getUint16(from + 28, true), raw = b.subarray(st, st + size);
    if (raw.length !== size || how !== 0 && how !== 8) throw new Error(`${name} can’t be read`);
    const is = how ? new Uint8Array(await new Response(new Blob([raw]).stream().pipeThrough(new DecompressionStream('deflate-raw'))).arrayBuffer().catch(() => new ArrayBuffer(0))) : raw;
    if (is.length !== big || crc(is) !== sum) throw new Error(`${name} is damaged`);
    out.push([name, is]);
  }
  return out;
}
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
