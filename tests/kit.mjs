// What tests of the server's modules share: a server's documents in memory,
// tables in a real SQLite, copies beside them, and ways to make things fail.
import { DatabaseSync } from 'node:sqlite';
import { Copies } from '../worker/copies.js';
import { Space } from '../worker/space.js';
import { Tables } from '../worker/tables.js';

export const memory = () => { const m = new Map(); return { m, get: k => m.get(k) ?? null, put: (k, v) => m.set(k, v), delete: k => m.delete(k), list: p => [...m.keys()].filter(k => k.startsWith(p)) }; };
export function database() {
  const db = new DatabaseSync(':memory:');
  const exec = (q, ...a) => { const s = db.prepare(q), names = s.columns().map(c => c.name), rows = names.length ? s.all(...a) : (s.run(...a), []); return { toArray: () => rows, columnNames: names, raw: () => rows.map(r => names.map(n => r[n]))[Symbol.iterator]() }; };
  return [{ exec }, f => { db.exec('BEGIN'); try { const r = f(); db.exec('COMMIT'); return r; } catch (e) { db.exec('ROLLBACK'); throw e; } }];
}
let engine;
/** The engine of a build for the web, or of this computer. One is enough for all servers of a test. */
export const start = async where => engine ??= where === 'native' ? await (await import('./native.mjs')).fromWasm() : await (await import('../web/engine.js')).fromWasm(await (await import('node:fs/promises')).readFile(where));
/** A server without a network. `fault(does)` is asked before each step towards the copies and may throw. */
export function server({ store = memory(), copies = new Copies(memory()), fault = () => {}, build = 'one' } = {}) {
  const sent = [], tables = new Tables(...database());
  const wall = { ask: async (does, o) => { fault(does); return structuredClone(await copies.serve(does, structuredClone(o ?? {})) ?? null); }, put: async (s, b) => { fault('put'); return copies.put(s, b); }, part: async s => { fault('part'); return copies.part(s); } };
  const space = new Space(engine, store, (n, m) => sent.push([n, m]), async () => ({}), { tables: async o => tables.serve(o), copies: wall, engine: build, links: { cancel() {}, move() {} } });
  return { space, store, copies, sent, tables };
}
export const write = (space, name, script) => { space.save(name, script, () => {}); return space.info(name).rev; };
export const script = (space, name) => space.store.get(`version:${name}:${space.info(name).rev}`);
