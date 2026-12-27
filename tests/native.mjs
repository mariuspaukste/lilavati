// The engine as it runs without a browser, for the server on this computer:
//   node worker/local.mjs native
import { execFileSync, spawn } from 'node:child_process';
import { mkdtempSync, openSync, readSync, rmSync, writeSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { wrap } from '../web/engine.js';

export async function fromWasm() {
  const dir = mkdtempSync(tmpdir() + '/lilavati-'), enc = new TextEncoder();
  execFileSync('mkfifo', [dir + '/in', dir + '/out']);
  const child = spawn(new URL('../target/release/examples/pipe', import.meta.url).pathname, [dir + '/in', dir + '/out'], { stdio: ['ignore', 'ignore', 'inherit'] });
  child.unref();
  const to = openSync(dir + '/in', 'w'), from = openSync(dir + '/out', 'r');
  rmSync(dir, { recursive: true });
  const read = n => { const b = Buffer.alloc(n); for (let at = 0; at < n;) { const k = readSync(from, b, at, n - at); if (!k) throw new Error('the engine has ended'); at += k; } return b; };
  return wrap({
    input: () => 0, paint: () => new ArrayBuffer(0),
    exec(name, arg) {
      const n = enc.encode(name), a = typeof arg === 'string' ? enc.encode(arg) : arg, b = Buffer.alloc(9 + n.length + a.length);
      b.writeUInt32LE(n.length, 1); b.writeUInt32LE(a.length, 5); b.set(n, 9); b.set(a, 9 + n.length);
      for (let at = 0; at < b.length;) at += writeSync(to, b, at);
      return new Uint8Array(read(read(4).readUInt32LE(0)));
    },
  });
}
