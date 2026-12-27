// The same documents over plain HTTP, for programs that aren't Claude: send a
// payload, get a PDF. MCP describes its own tools; this is described by OpenAPI.
import { serve } from './originals.js';
const FORMATS = { pdf: ['application/pdf', 'The document as a PDF (PDF/A-2a, PDF/UA-1)'], html: ['text/html', 'One web page that needs nothing else'], lua: ['text/x-lua', 'The script itself'] };
const text = (description, type = 'string') => ({ description, schema: { type } });
const problem = description => ({ description, content: { 'application/json': { schema: { $ref: '#/components/schemas/Problem' } } } });
const name = { name: 'name', in: 'path', required: true, ...text('Name of the document, such as "Motivation report"') };
const format = { name: 'format', in: 'path', required: true, description: 'What comes out', schema: { type: 'string', enum: Object.keys(FORMATS) } };
const made = { description: 'The finished document', content: Object.fromEntries(Object.values(FORMATS).map(([t, d]) => [t, { schema: t === 'application/pdf' ? { type: 'string', format: 'binary', description: d } : { type: 'string', description: d } }])) };
const json = schema => ({ 'application/json': { schema } });
const payload = { description: 'One JSON value of any shape. The script reads it as `payload`.', oneOf: [{ type: 'object' }, { type: 'array' }] };

/** The description of it all. */
const table = { name: 'name', in: 'path', required: true, ...text('Its name') }, gone = { description: 'It is gone', content: json({ type: 'object', required: ['name'], properties: { name: { type: 'string' } } }) };
export const openapi = {
  openapi: '3.1.0',
  info: { title: 'Lilavati', version: '1', summary: 'Reports, dashboards and small websites from one Lua script and your data', description: 'Documents are made by a script, in the page or by Claude. Programs fill them with a payload and get PDFs and web pages. Claude itself uses the Model Context Protocol at `/{key}/mcp` instead, which describes its own tools.', license: { name: 'See the repository', url: 'https://github.com/mariuspaukste/lilavati' } },
  servers: [{ url: '/' }],
  security: [{ key: [] }],
  paths: {
    '/api/documents': { get: { operationId: 'listDocuments', summary: 'All documents, newest first', responses: { 200: { description: 'Names and times', content: json({ type: 'array', items: { $ref: '#/components/schemas/Document' } }) }, 401: problem('The key is missing or wrong') } } },
    '/api/backup': { get: { operationId: 'backup', summary: 'Everything on this server as one .zip, to keep somewhere else', description: 'Scripts as .lua, tables as .csv, and backup.json with the rest. Never has links, passkeys or the key. The page brings such a file back. spec/backup.md describes it.', responses: { 200: { description: 'The file', content: { 'application/zip': { schema: { type: 'string', format: 'binary' } } } } } } },
    '/api/documents/{name}': {
      parameters: [name],
      get: { operationId: 'describeDocument', summary: 'What a document asks for: its settings, and the sample payload it was made with', responses: { 200: { description: 'Settings and sample', content: json({ $ref: '#/components/schemas/Details' }) }, 404: problem('There is no such document') } },
      put: { operationId: 'saveDocument', summary: 'Make a document, or replace its script', requestBody: { required: true, content: { 'text/x-lua': { schema: { type: 'string' } } } }, responses: { 200: { description: 'Saved', content: json({ $ref: '#/components/schemas/Saved' }) }, 422: problem('The script has a mistake. Nothing was saved') } },
    },
    '/api/documents/{name}/{format}': {
      parameters: [name, format],
      get: { operationId: 'getDocument', summary: 'The document as it is', responses: { 200: made, 404: problem('There is no such document') } },
      post: { operationId: 'fillDocument', summary: 'The document filled with your data. The document itself stays as it is', requestBody: { required: true, content: json({ $ref: '#/components/schemas/Fill' }) }, responses: { 200: made, 404: problem('There is no such document'), 422: problem('The script can’t work with this payload, and why') } },
    },
    '/api/render/{format}': { parameters: [format], post: { operationId: 'render', summary: 'Make something from a script without keeping it', requestBody: { required: true, content: json({ allOf: [{ $ref: '#/components/schemas/Fill' }, { type: 'object', required: ['script'], properties: { script: { type: 'string', description: 'The Lua script' } } }] }) }, responses: { 200: made, 422: problem('The script has a mistake, and where') } } },
    '/api/documents/{name}/versions': { parameters: [name], get: { operationId: 'versions', summary: 'What happened to a document, the newest first', responses: { 200: { description: 'Its versions', content: json({ type: 'array', items: { $ref: '#/components/schemas/Version' } }) }, 404: problem('There is no such document') } } },
    '/api/documents/{name}/many': { parameters: [name], post: { operationId: 'fillMany', summary: 'PDFs for many people at once, as one .zip', description: 'A payload that the script can\'t work with doesn\'t stop the others. It stands in mistakes.json in the .zip.', requestBody: { required: true, content: json({ type: 'object', required: ['payloads'], properties: { payloads: { type: 'array', minItems: 1, maxItems: 200, items: payload }, name: { type: 'string', description: 'How the files are called: {n} counts, {customer.id} is a field of the payload', default: '{n}' }, settings: { type: 'object', additionalProperties: true }, language: { type: 'string' } } }) }, responses: { 200: { description: 'The PDFs', content: { 'application/zip': { schema: { type: 'string', format: 'binary' } } } }, 400: problem('The payloads are missing'), 404: problem('There is no such document') } } },
    '/api/documents/{name}/originals': {
      parameters: [name],
      get: { operationId: 'originals', summary: 'PDFs that another system made, and how the document stands against them', responses: { 200: { description: 'All of them, and what may differ', content: json({ $ref: '#/components/schemas/Originals' }) }, 404: problem('There is no such document') } },
      post: { operationId: 'compareAll', summary: 'Compare all that aren\'t compared since the last change, as many as fit in 15 seconds', responses: { 200: { description: 'How they stand. If left isn\'t 0, ask again', content: json({ $ref: '#/components/schemas/Originals' }) }, 404: problem('There is no such document') } },
      put: { operationId: 'mayDiffer', summary: 'What may differ in all of them', requestBody: { required: true, content: json({ $ref: '#/components/schemas/May' }) }, responses: { 200: { description: 'As it is kept', content: json({ $ref: '#/components/schemas/May' }) }, 404: problem('There is no such document') } },
    },
    '/api/documents/{name}/originals/{original}': {
      parameters: [name, { name: 'original', in: 'path', required: true, ...text('Whose it is, such as "asha"') }],
      post: { operationId: 'compareOne', summary: 'Everything that one of them differs in', responses: { 200: { description: 'docs/COMPARE.md tells what is measured', content: json({ $ref: '#/components/schemas/Compared' }) }, 404: problem('There is no such original'), 422: problem('There is only a payload') } },
      delete: { operationId: 'dropOriginal', summary: 'Take one away', responses: { 200: { ...gone }, 404: problem('There is no such original') } },
    },
    '/api/documents/{name}/originals/{original}/pdf': { parameters: [name, { name: 'original', in: 'path', required: true, ...text('Whose it is, such as "asha"') }], put: { operationId: 'putOriginal', summary: 'Add or replace the old PDF of a person', requestBody: { required: true, content: { 'application/pdf': { schema: { type: 'string', format: 'binary' } } } }, responses: { 200: { description: 'Kept', content: gone.content }, 404: problem('There is no such document'), 422: problem('It is no PDF') } } },
    '/api/documents/{name}/originals/{original}/payload': { parameters: [name, { name: 'original', in: 'path', required: true, ...text('Whose it is, such as "asha"') }], put: { operationId: 'putOriginalPayload', summary: 'Add or replace the data of a person', requestBody: { required: true, content: json(payload) }, responses: { 200: { description: 'Kept', content: gone.content }, 404: problem('There is no such document'), 422: problem('It is no JSON') } } },
    '/api/narrative': { post: { operationId: 'narrative', summary: 'Texts of another system as a library, by rules or by guessing', description: 'JSON, XML, CSV or Excel of any shape. Nothing is kept: put the csv into a script as texts("library", [==[ … ]==]). docs/MIGRATE.md tells of the rules.', requestBody: { required: true, content: json({ type: 'object', required: ['files'], properties: { files: { type: 'object', description: 'Content by file name', additionalProperties: true }, rules: { type: 'object', additionalProperties: true } } }) }, responses: { 200: { description: 'What was found', content: json({ type: 'object', required: ['csv', 'rows', 'languages', 'rules', 'ways', 'notes'], properties: { csv: { type: 'string' }, rows: { type: 'integer' }, languages: { type: 'array', items: { type: 'string' } }, rules: { type: 'object' }, ways: { type: 'array', items: { type: 'object' } }, notes: { type: 'array', items: { type: 'string' } } } }) }, 422: problem('They can’t be read, or the rules take nothing') } } },
    '/api/fonts': { get: { operationId: 'fonts', summary: 'The fonts beside sans, serif and mono', responses: { 200: { description: 'All of them, one for each style', content: json({ type: 'array', items: { $ref: '#/components/schemas/Font' } }) } } } },
    '/api/fonts/{name}': { parameters: [{ name: 'name', in: 'path', required: true, ...text('The family it will be known by, such as "Lato"') }], put: { operationId: 'putFont', summary: 'Add a font file, .ttf or .woff. Whether it is bold or italic is read from it', requestBody: { required: true, content: { 'font/ttf': { schema: { type: 'string', format: 'binary' } } } }, responses: { 200: { description: 'Added', content: json({ $ref: '#/components/schemas/Font' }) }, 422: problem('It is no font, or one that can’t be used') } }, delete: { operationId: 'deleteFont', summary: 'Take all styles of a font away', responses: { 200: gone, 422: problem('There is no such font') } } },
    '/api/tables': { get: { operationId: 'tables', summary: 'The private SQL tables', responses: { 200: { description: 'All of them', content: json({ type: 'array', items: { $ref: '#/components/schemas/Table' } }) } } } },
    '/api/tables/{name}': { parameters: [table], put: { operationId: 'putTable', summary: 'Add or replace a table', description: 'All queries are asked again, and open documents get the new answers.', requestBody: { required: true, content: { 'text/csv': { schema: { type: 'string', description: 'CSV with a heading' } } } }, responses: { 200: { description: 'It is there', content: json({ $ref: '#/components/schemas/Table' }) }, 422: problem('This can’t be a table') } }, post: { operationId: 'addRows', summary: 'Add rows to a table', description: 'Columns are found by name.', requestBody: { required: true, content: { 'text/csv': { schema: { type: 'string', description: 'CSV with a heading' } } } }, responses: { 200: { description: 'They are there', content: json({ $ref: '#/components/schemas/Table' }) }, 422: problem('They don’t fit') } }, delete: { operationId: 'removeTable', summary: 'Delete a table', responses: { 200: gone, 422: problem('There is none') } } },
    '/api/queries': { get: { operationId: 'queries', summary: 'The queries that documents may ask', responses: { 200: { description: 'All of them', content: json({ type: 'array', items: { $ref: '#/components/schemas/Query' } }) } } } },
    '/api/queries/{name}': { parameters: [table], put: { operationId: 'putQuery', summary: 'Add or change a query', requestBody: { required: true, content: json({ type: 'object', properties: { sql: { type: 'string', description: 'One SELECT, as SQLite has it' }, documents: { type: 'array', items: { type: 'string' }, description: 'Who may ask it, or "*" for all' } } }) }, responses: { 200: { description: 'It is there. If the SQL has a mistake, error says which', content: json({ $ref: '#/components/schemas/Query' }) }, 422: problem('This can’t be a query') } }, delete: { operationId: 'removeQuery', summary: 'Delete a query', responses: { 200: gone, 422: problem('There is none') } } },
  },
  components: {
    securitySchemes: { key: { type: 'http', scheme: 'bearer', description: 'The KEY of this server, as set in Cloudflare' } },
    schemas: {
      Original: { type: 'object', required: ['name', 'payload', 'original', 'is'], properties: { name: { type: 'string' }, payload: { type: 'boolean' }, original: { type: 'boolean', description: 'Whether its old PDF is there' }, pictures: { type: 'integer' }, is: { type: 'string', enum: ['same', 'close', 'different', 'failed', 'waiting', 'no original'] }, score: { type: 'number' }, pages: { type: 'array', items: { type: 'integer' } }, gone: { type: 'integer', description: 'words only in the original' }, added: { type: 'integer' }, moved: { type: 'integer' }, styles: { type: 'integer' }, things: { type: 'integer' }, error: { type: 'string' }, rev: { type: 'integer' } } },
      May: { type: 'object', properties: { tolerance: { type: 'number', description: 'points, 2 as usual' }, ignore: { type: 'array', items: { type: 'string' }, description: 'Words. * is anything, # a digit' }, areas: { type: 'array', items: { type: 'array', items: { type: 'number' } }, description: '[page or 0 for all, left, top, width, height] in points' } } },
      Originals: { type: 'object', required: ['originals'], properties: { originals: { type: 'array', items: { $ref: '#/components/schemas/Original' } }, may: { $ref: '#/components/schemas/May' }, left: { type: 'integer' } } },
      Compared: { type: 'object', required: ['is', 'score'], properties: { is: { type: 'string', enum: ['same', 'close', 'different', 'failed'] }, score: { type: 'number' }, error: { type: 'string' }, told: { type: 'string', description: 'The differences in words' }, text: { type: 'number', description: '% of words alike' }, placed: { type: 'number' }, styled: { type: 'number' }, drawn: { type: 'number' } }, additionalProperties: true },
      Problem: { type: 'object', required: ['error'], properties: { error: { type: 'string', description: 'What is wrong, in words' }, line: { type: 'integer', description: 'The line of the script, if it is there' } } },
      Document: { type: 'object', required: ['name', 'changed'], properties: { name: { type: 'string' }, changed: { type: 'string', format: 'date-time' }, rev: { type: 'integer' }, waiting: { type: 'boolean', description: 'Changes wait for a yes' }, stops: { type: 'object', description: 'Only if it doesn’t work any more', required: ['what'], properties: { line: { type: ['integer', 'null'] }, what: { type: 'string' } } }, unknown: { type: 'boolean', description: 'Nobody looked since something changed. Ask again' } } },
      Saved: { type: 'object', required: ['name', 'pages'], properties: { name: { type: 'string' }, pages: { type: 'integer' } } },
      Setting: { type: 'object', required: ['name', 'type'], properties: { name: { type: 'string' }, label: { type: 'string' }, type: { type: 'string', enum: ['text', 'color', 'number', 'toggle', 'choice', 'image', 'long', 'slot'] }, value: { type: ['string', 'number', 'boolean'] }, options: { type: 'array', items: { type: 'string' } } } },
      Details: { type: 'object', required: ['name', 'settings'], properties: { name: { type: 'string' }, pages: { type: 'integer' }, settings: { type: 'array', items: { $ref: '#/components/schemas/Setting' } }, payload: { description: 'The sample payload, whose shape yours should have' } } },
      Font: { type: 'object', required: ['name', 'bold', 'italic'], properties: { name: { type: 'string' }, bold: { type: 'boolean' }, italic: { type: 'boolean' }, id: { type: 'string' } } },
      Version: { type: 'object', required: ['rev', 'there'], properties: { rev: { type: 'integer' }, time: { type: ['integer', 'null'], description: 'milliseconds since 1970' }, by: { type: 'string', description: 'person, Claude, "Claude, agreed", program or new' }, note: { type: 'string' }, label: { type: 'string' }, added: { type: 'integer', description: 'lines' }, removed: { type: 'integer' }, there: { type: 'boolean', description: 'whether its text is still kept' } } },
      Table: { type: 'object', required: ['name', 'rows', 'columns'], properties: { name: { type: 'string' }, rows: { type: 'integer' }, columns: { type: 'array', items: { type: 'string' } } } },
      Query: { type: 'object', required: ['name', 'sql', 'documents'], properties: { name: { type: 'string' }, sql: { type: 'string' }, documents: { type: 'array', items: { type: 'string' } }, rows: { type: 'integer' }, error: { type: 'string' }, time: { type: 'integer', description: 'When it was asked, in milliseconds since 1970' } } },
      Fill: { type: 'object', properties: { payload, settings: { type: 'object', description: 'Values for settings, such as { "color": "#1d7a66" }', additionalProperties: true }, language: { type: 'string', description: 'Who reads it, such as "lt"' } } },
    },
  },
};

class Wrong extends Error { constructor(status, message, line) { super(message); this.status = status; this.line = line; } }
const answer = (body, status = 200) => Response.json(body, { status, headers: { 'cache-control': 'no-store' } });

/** One request below /api. `space` holds the engine and the documents. */
export async function api(space, request, path) {
  const E = space.E, [what, n, form, ...rest] = path.map(decodeURIComponent);
  const body = async () => { try { const j = JSON.parse(await request.text() || '{}'); if (!j || typeof j !== 'object' || Array.isArray(j)) throw 0; return j; } catch { throw new Wrong(400, 'the body has to be a JSON object'); } };
  const mistake = () => { const m = E.call('@state').mistake; if (m) throw new Wrong(422, m.what, m.line || undefined); };
  const load = () => { if (!space.info(n)) throw new Wrong(404, `there is no document "${n}"`); space.load(n); };
  /** Fill what is open, and take it out in a form. Then the engine lets go of it. */
  const fill = (a, form) => {
    if (!Object.hasOwn(FORMATS, form)) throw new Wrong(404, `there is ${Object.keys(FORMATS).join(', ')}, but no ${form}`);
    try {
      if (typeof a.language === 'string') E.text('@reader', a.language);
      for (const [name, value] of Object.entries(a.settings ?? {})) try { E.text('@customize', JSON.stringify({ name, value })); } catch (e) { throw new Wrong(422, e.message); }
      if (a.payload !== undefined) try { E.call('payload', { value: a.payload }); } catch (e) { throw new Wrong(422, e.message); }
      mistake();
      return new Response(space.made(form), { headers: { 'content-type': FORMATS[form][0] + (form === 'pdf' ? '' : '; charset=utf-8'), 'cache-control': 'no-store', 'x-content-type-options': 'nosniff', 'content-security-policy': 'sandbox allow-scripts allow-popups' } });
    } finally { space.open = null; E.text('@reader', ''); }
  };
  try {
    const m = request.method;
    if (what === 'documents' && n && form === 'versions' && m === 'GET') { if (!space.info(n)) throw new Wrong(404, `there is no document "${n}"`); return answer(space.versions(n)); }
    if (what === 'documents' && !n && m === 'GET') { space.look(); return answer(space.all()); }
    if (what === 'backup' && !n && m === 'GET') return new Response(await space.backup.file(), { headers: { 'content-type': 'application/zip', 'cache-control': 'no-store', 'content-disposition': `attachment; filename="lilavati-${new Date().toISOString().slice(0, 10)}.zip"` } });
    if (what === 'documents' && n && !form) {
      if (m === 'GET') { load(); const s = E.call('@state'); return answer({ name: n, pages: s.page.count, settings: s.settings.filter(s => s.type !== 'panel'), payload: E.call('payload', {}) ?? undefined }); }
      if (m === 'PUT') return answer({ name: n, pages: space.save(n, await request.text(), mistake) });
    }
    if (what === 'documents' && n && form === 'originals') {
      let r;
      try { r = await serve(space, request, n, rest[0], rest.slice(1).join('/')); } catch (e) { throw new Wrong(e.status ?? 422, e.message); }
      if (r) return r;
      throw new Wrong(404, 'there is nothing here. /openapi.json tells what there is');
    }
    if (what === 'documents' && n && form === 'many' && m === 'POST') {
      const a = await body();
      if (!space.info(n)) throw new Wrong(404, `there is no document "${n}"`);
      if (!Array.isArray(a.payloads) || !a.payloads.length || a.payloads.length > 200) throw new Wrong(400, 'payloads is a list of 1 to 200 payloads');
      const r = space.originals.many(n, a);
      return new Response(r.zip, { headers: { 'content-type': 'application/zip', 'cache-control': 'no-store', 'x-made': `${r.made}`, 'x-mistakes': `${r.bad.length}` } });
    }
    if (what === 'documents' && form && (m === 'GET' || m === 'POST')) { const a = m === 'POST' ? await body() : {}; load(); return fill(a, form); }
    if (what === 'fonts') {
      if (!n && m === 'GET') return answer(space.fonts());
      try {
        if (n && !form && m === 'PUT') { const b = new Uint8Array(await request.arrayBuffer()); let s = ''; for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192)); return answer(space.addFont(btoa(s), n)); }
        if (n && !form && m === 'DELETE') { space.dropFont(n); return answer({ name: n }); }
      } catch (e) { throw new Wrong(422, e.message); }
    }
    if (what === 'tables') {
      if (!n && m === 'GET') return answer(await space.table({ does: 'list' }));
      try {
        if (n && !form && m === 'PUT') return answer(await space.table({ does: 'put', name: n, csv: await request.text() }));
        if (n && !form && m === 'POST') return answer(await space.table({ does: 'add', name: n, csv: await request.text() }));
        if (n && !form && m === 'DELETE') { await space.table({ does: 'remove', name: n }); return answer({ name: n }); }
      } catch (e) { throw new Wrong(422, e.message); }
    }
    if (what === 'queries') {
      if (!n && m === 'GET') return answer(space.queries());
      try {
        if (n && !form && m === 'PUT') return answer(await space.ask_as(n, await body()));
        if (n && !form && m === 'DELETE') { space.forget(n); return answer({ name: n }); }
      } catch (e) { throw e instanceof Wrong ? e : new Wrong(422, e.message); }
    }
    if (what === 'narrative' && !n && m === 'POST') { const a = await body(); try { return answer(JSON.parse(E.text('@narrative', JSON.stringify({ ...a, do: 'look' })))); } catch (e) { throw new Wrong(422, e.message); } }
    if (what === 'render' && n && m === 'POST') {
      const a = await body();
      if (typeof a.script !== 'string') throw new Wrong(400, 'script is missing');
      space.open = null;
      space.feed(a.script, null);
      E.text('@load', 'return { nodes = {} }');
      E.text('@write', a.script);
      mistake();
      return fill(a, n);
    }
    throw new Wrong(404, 'there is nothing here. /openapi.json tells what there is');
  } catch (e) {
    space.open = null;
    return answer({ error: e.message, line: e.line }, e.status ?? 500);
  }
}
