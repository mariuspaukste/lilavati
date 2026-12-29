// Where a server keeps things: strings and bytes by name, in a SQLite database.
// A row holds at most 2 MB, so larger ones take several.
const PART = 1_500_000;

/** sql: the database of a Durable Object. */
export function kept(sql) {
  sql.exec('CREATE TABLE IF NOT EXISTS kept (k TEXT, part INTEGER, text INTEGER, v BLOB, PRIMARY KEY (k, part))');
  const enc = new TextEncoder(), dec = new TextDecoder();
  return {
    get(k) {
      const rows = sql.exec('SELECT text, v FROM kept WHERE k = ? ORDER BY part', k).toArray();
      if (!rows.length) return null;
      const all = new Uint8Array(rows.reduce((n, r) => n + r.v.byteLength, 0));
      let at = 0;
      for (const r of rows) { all.set(new Uint8Array(r.v), at); at += r.v.byteLength; }
      return rows[0].text ? dec.decode(all) : all;
    },
    put(k, v) {
      const b = typeof v === 'string' ? enc.encode(v) : v;
      sql.exec('DELETE FROM kept WHERE k = ?', k);
      for (let i = 0; i === 0 || i * PART < b.length; i++) sql.exec('INSERT INTO kept VALUES (?, ?, ?, ?)', k, i, typeof v === 'string' ? 1 : 0, b.slice(i * PART, (i + 1) * PART));
    },
    delete(k) { sql.exec('DELETE FROM kept WHERE k = ?', k); },
    list(prefix) { return sql.exec('SELECT DISTINCT k FROM kept WHERE substr(k, 1, ?) = ?', prefix.length, prefix).toArray().map(r => r.k); },
  };
}
