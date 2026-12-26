// Writes the parts of the documentation that the code itself knows: what each
// module is for, the MCP tools, the words of a script, and openapi.json.
//   node docs/make.mjs lilavati.wasm [--check]
//   node docs/make.mjs http://127.0.0.1:8080/     with the devserver running
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { fromWasm } from '../web/engine.js';
import { openapi } from '../worker/api.js';
import { Space } from '../worker/space.js';

globalThis.Response ??= class {};
const [wasm, check] = process.argv.slice(2), root = new URL('..', import.meta.url), at = f => new URL(f, root);
const read = f => readFileSync(at(f), 'utf8');
const files = execFileSync('git', ['ls-files', '-co', '--exclude-standard'], { cwd: root, encoding: 'utf8' }).split('\n').filter(Boolean);
/** The comment at the top of a file, as one paragraph. */
const about = f => {
  const out = [];
  for (const l of read(f).split('\n')) { const m = /^(?:\/\/!|\/\/|--) ?(.*)$/.exec(l); if (!m || !m[1] && out.length || /^  |```/.test(m[1])) break; out.push(m[1]); }
  if (!out.length) throw new Error(`${f} doesn't say at its top what it is for`);
  return out.join(' ').trim();
};
const cell = s => s.replace(/\|/g, '\\|').replace(/\n+/g, ' ');
const modules = () => {
  const parts = [['crates/core/src', 'The engine: documents, layout, drawing, PDF. It has no script language of its own, reads no files and opens no network.'], ['crates/lua/src', 'A Lua interpreter with limits on time and memory. It can be used by itself.'], ['crates/script/src', 'Scripts that make documents, on top of the two above.'], ['crates/mcp/src', 'The Model Context Protocol.'], ['crates/cli/src', 'The program `lilavati`.'], ['crates/web/src', 'The engine for a browser or a server that runs WebAssembly.'], ['web', 'The page.'], ['worker', 'The server on Cloudflare.']];
  let s = '# Modules\n\nMade by `docs/make.mjs` from the first lines of each file. Change them there.\n\nArrows show who knows whom. Nothing below knows what stands above it.\n\n```text\nweb page   worker   cli   mcp (program)\n      \\      |      |     /\n     crates/web   crates/mcp\n            \\     /\n         crates/script\n          /         \\\n   crates/lua     crates/core\n```\n';
  for (const [dir, what] of parts) {
    const own = files.filter(f => f.startsWith(dir + '/') && /\.(rs|js|lua)$/.test(f) && !/examples|sample|lib_|\/lib\/|test/.test(f) || f.startsWith(dir + '/lib_')).sort();
    s += `\n## ${dir.replace('/src', '')}\n\n${what}\n\n| File | What it is for |\n|---|---|\n${own.map(f => `| [\`${f.slice(dir.length + 1)}\`](../${f}) | ${cell(about(f))} |`).join('\n')}\n`;
  }
  return s;
};
/** Without a WASM build: the address of `devserver`, asked with curl because the engine answers at once. */
const far = url => ({ text: (name, arg = '') => { const b = execFileSync('curl', ['-s', '--noproxy', '*', '--data-binary', '@-', `${url}engine/exec`], { input: Buffer.concat([Buffer.from([name.length]), Buffer.from(name + arg)]), maxBuffer: 1e8 }); if (b[0] !== 1) throw new Error(b.subarray(1)); return b.subarray(1).toString(); } });
const E = /^http/.test(wasm) ? far(wasm) : await fromWasm(readFileSync(wasm)), kept = new Map();
const space = new Space(E, { get: k => kept.get(k) ?? null, put: (k, v) => kept.set(k, v), delete: k => kept.delete(k), list: p => [...kept.keys()].filter(k => k.startsWith(p)) }, () => {}, async () => ({}));
const { tools } = (await space.mcp({ jsonrpc: '2.0', id: 1, method: 'tools/list' })).result;
const type = p => p.enum ? p.enum.map(e => `\`${e}\``).join(', ') : [p.type].flat().join(' or ') + (p.items?.type ? ` of ${p.items.type}s` : '');
const mcp = () => `# MCP tools\n\nMade by \`docs/make.mjs\` from what the server answers to \`tools/list\`. The protocol describes its tools itself, so there is no OpenAPI for them. For programs that aren't Claude there is [HTTP](HTTP.md).\n\nThe server speaks the versions 2024-11-05 to 2025-11-25, over HTTP at \`https://<your worker>/<KEY>/mcp\`. The program \`lilavati-mcp FOLDER\` offers the same tools over stdin and stdout, for files in a folder; there every tool takes \`file\`, and \`open\` and its neighbors that keep documents on a server are left out.\n\nA usual order: \`open\`, \`help\`, then \`import\` or \`write_script\`, \`picture\`, \`edit_script\`, \`check\`, \`links\`.\n${tools.map(t => `\n## ${t.name}\n\n${t.description}\n${Object.keys(t.inputSchema.properties ?? {}).length ? `\n| Argument | Type | |\n|---|---|---|\n${Object.entries(t.inputSchema.properties).map(([k, p]) => `| \`${k}\`${t.inputSchema.required?.includes(k) ? ' (needed)' : ''} | ${type(p)} | ${cell(p.description ?? '')} |`).join('\n')}\n` : ''}`).join('')}`;
/** The guide with its own marks taken out: `> snippet`, `+ part`, `{name}` after headings. */
const words = () => {
  const g = E.text('@guide');
  return '# Words of a script\n\nMade by `docs/make.mjs` from [`guide.md`](../crates/script/src/guide.md), which the guide beside the script and the MCP tool `help` read too. Every example in it is run by the tests.\n\n' + g.replace(/^\+ .*\n/gm, '').replace(/^> (.*)$/gm, (_, s) => '`' + s.replace(/\\n/g, ' ').replace(/\|/g, '…') + '`\n').replace(/^(#+ .*?) *\{[\w-]+\}$/gm, '$1').replace(/^(#+) /gm, '#$1 ');
};
const out = { 'docs/MODULES.md': modules(), 'docs/MCP.md': mcp(), 'docs/WORDS.md': words(), 'web/openapi.json': JSON.stringify(openapi, null, 1) + '\n' };
let old = 0;
for (const [f, s] of Object.entries(out)) {
  let was = '';
  try { was = read(f); } catch { /* new */ }
  if (was === s) continue;
  old++;
  if (check) console.log(`${f} is out of date. Run: node docs/make.mjs <lilavati.wasm>`); else { writeFileSync(at(f), s); console.log('wrote', f); }
}
process.exit(check && old ? 1 : 0);
