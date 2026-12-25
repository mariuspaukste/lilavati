// The owner's own data, in a database apart from the documents. Reports never
// see it. They get the answers to queries that the owner has written, and each
// query says which documents may ask it.
const ROWS = 50_000, ANSWER = 20_000;

/** CSV as rows of texts. The sign between them is the one that the first line has most of. */
export function rowsOf(src) {
  const text = String(src).replace(/^\uFEFF/, ''), first = text.split('\n', 1)[0], sep = [',', ';', '\t', '|'].map(s => [first.split(s).length, s]).sort((a, b) => b[0] - a[0])[0][1];
  const rows = [[]];
  let cell = '', quoted = false, was = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (quoted) { if (c !== '"') cell += c; else if (text[i + 1] === '"') { cell += c; i++; } else quoted = false; }
    else if (c === '"' && !cell.trim()) { cell = ''; quoted = was = true; }
    else if (c === sep || c === '\n') { rows.at(-1).push(was ? cell : cell.trim()); cell = ''; was = false; if (c === '\n') rows.push([]); }
    else if (c !== '\r') cell += c;
  }
  rows.at(-1).push(was ? cell : cell.trim());
  return rows.filter(r => r.some(c => c !== ''));
}
/** Numbers are numbers, but 007 and long account numbers stay words. */
const value = s => s === '' ? null : /^-?(0|[1-9]\d{0,14})(\.\d+)?$/.test(s) ? +s : s;
const quoted = n => `"${n.replaceAll('"', '""')}"`;
const cell = v => { const s = v === null || v === undefined ? '' : v instanceof ArrayBuffer ? '' : String(v); return /[",\n\r;\t]|^\s|\s$/.test(s) ? `"${s.replaceAll('"', '""')}"` : s; };
export const csvOf = (cols, rows) => [cols, ...rows].map(r => r.map(cell).join(',')).join('\n') + '\n';

/** One question that only reads, or an error that says what it may not have. */
export function question(sql) {
  let s = String(sql ?? '').trim().replace(/;\s*$/, ''), bare = '', deep = 0;
  if (!s) throw new Error('the query is empty');
  if (s.length > 20_000) throw new Error('the query is too long');
  for (let i = 0; i < s.length; i++) {
    const c = s[i], end = { "'": "'", '"': '"', '`': '`', '[': ']' }[c];
    if (end) {
      let j = i + 1;
      for (; j < s.length; j++) if (s[j] === end) { if (end !== ']' && s[j + 1] === end) j++; else break; }
      if (j >= s.length) throw new Error(`${c} isn't closed`);
      i = j;
      bare += ' _ ';
      continue;
    }
    if (c === '-' && s[i + 1] === '-' || c === '/' && s[i + 1] === '*') throw new Error('leave out the comments');
    if (c === ';') throw new Error('one question at a time');
    if (c === '(') deep++;
    if (c === ')' && --deep < 0) throw new Error('there is a ) too many');
    bare += c;
  }
  if (deep) throw new Error('there is a ( too many');
  if (!/^(select|with)\b/i.test(bare)) throw new Error('a query begins with SELECT or WITH. It only reads');
  const no = bare.match(/\b(recursive|load_extension|pragma\w*|attach|randomblob|zeroblob|_cf\w*|sqlite_\w+)\b/i);
  if (no) throw new Error(`a query can't have ${no[1]}`);
  // Inside of another one nothing but a question is possible, so it can't write.
  return `SELECT * FROM (${s}\n) LIMIT ${ANSWER + 1}`;
}

/** The tables. sql: the database. whole: does all of a function or nothing. */
export class Tables {
  constructor(sql, whole) { this.sql = sql; this.whole = whole; }
  list() {
    return this.sql.exec("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\' AND name NOT LIKE '\\_%' ESCAPE '\\' ORDER BY name").toArray().map(({ name }) => ({
      name, rows: this.sql.exec(`SELECT count(*) AS n FROM ${quoted(name)}`).toArray()[0].n,
      columns: [...this.sql.exec(`SELECT * FROM ${quoted(name)} LIMIT 0`).columnNames],
    }));
  }
  put(name, csv) {
    if (!/^[\p{L}][\p{L}\p{N}_]{0,59}$/u.test(name ?? '') || /^sqlite/i.test(name)) throw new Error('a table is named with letters, digits and _, and begins with a letter');
    const [head, ...rows] = rowsOf(csv);
    if (!head) throw new Error('the table is empty');
    const cols = head.map((c, i) => c || `column${i + 1}`), same = cols.find((c, i) => cols.findIndex(d => d.toLowerCase() === c.toLowerCase()) !== i);
    if (same) throw new Error(`two columns are called ${same}`);
    if (cols.length > 90) throw new Error('90 columns at most');
    if (rows.length > ROWS) throw new Error(`${ROWS} rows at most`);
    const wide = rows.findIndex(r => r.length > cols.length);
    if (wide >= 0) throw new Error(`row ${wide + 2} has more cells than there are columns`);
    this.whole(() => {
      this.sql.exec(`DROP TABLE IF EXISTS ${quoted(name)}`);
      this.sql.exec(`CREATE TABLE ${quoted(name)} (${cols.map(quoted).join(', ')})`);
      const into = `INSERT INTO ${quoted(name)} VALUES (${cols.map(() => '?').join(', ')})`;
      for (const r of rows) this.sql.exec(into, ...cols.map((_, i) => value(r[i] ?? '')));
    });
    return { name, rows: rows.length, columns: cols };
  }
  remove(name) { if (!this.list().some(t => t.name === name)) throw new Error(`there is no table "${name}"`); this.sql.exec(`DROP TABLE ${quoted(name)}`); return 'removed'; }
  /** The answer as CSV. */
  ask(sql) {
    const c = this.sql.exec(question(sql)), rows = [...c.raw()];
    if (rows.length > ANSWER) throw new Error(`the answer has more than ${ANSWER} rows. Add things up, or choose fewer`);
    return { csv: csvOf(c.columnNames, rows), rows: rows.length };
  }
  /** One thing to do, as it comes from the documents' side. */
  serve({ does, name, csv, sql }) { return does === 'list' ? this.list() : does === 'put' ? this.put(name, csv) : does === 'remove' ? this.remove(name) : this.ask(sql); }
}
