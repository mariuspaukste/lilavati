// Names that a program of the page or the server uses and nobody gives it. Such
// a line fails only when somebody gets to it, so it is looked for here.
//   node --expose-internals tests/names.cjs
// It reads the files with the parser that Node has in itself.
const { parse } = require('internal/deps/acorn/acorn/dist/acorn');
const { readFileSync, readdirSync } = require('node:fs');
const { join } = require('node:path');

const root = join(__dirname, '..');
/** What a browser, a Worker and the language itself give. */
const GIVEN = new Set([...Object.getOwnPropertyNames(globalThis), ...'window document location history localStorage self name parent opener top open close closed postMessage focus scrollTo innerWidth innerHeight visualViewport devicePixelRatio matchMedia getComputedStyle requestAnimationFrame cancelAnimationFrame addEventListener removeEventListener dispatchEvent createImageBitmap indexedDB caches screen speechSynthesis alert confirm prompt Node Element HTMLElement Image FontFace DataTransfer DragEvent PointerEvent KeyboardEvent InputEvent ClipboardEvent IntersectionObserver ResizeObserver MutationObserver OffscreenCanvas ImageData Path2D CSS CSSStyleSheet DOMParser XMLSerializer Option FileReader File WebSocket WebSocketPair EventSource XMLHttpRequest HTMLRewriter sessionStorage NodeFilter IDBKeyRange HTMLAnchorElement'.split(' ')]);
const wrong = [];

function look(file) {
  const src = readFileSync(join(root, file), 'utf8'), tree = parse(src, { ecmaVersion: 'latest', sourceType: 'module', locations: true, allowAwaitOutsideFunction: true });
  const scope = up => ({ up, has: new Set() }), top = scope(null), later = [];
  /** Names that a pattern binds. What it computes on the way is looked at too. */
  const bind = (p, s, at) => {
    if (!p) return;
    if (p.type === 'Identifier') s.has.add(p.name);
    else if (p.type === 'ObjectPattern') for (const q of p.properties) { if (q.computed) go(q.key, at); bind(q.value ?? q.argument, s, at); }
    else if (p.type === 'ArrayPattern') for (const q of p.elements) bind(q, s, at);
    else if (p.type === 'AssignmentPattern') { bind(p.left, s, at); go(p.right, at); }
    else if (p.type === 'RestElement') bind(p.argument, s, at);
    else go(p, at);
  };
  const outer = s => { while (s.up && !s.fn) s = s.up; return s; };
  const body = (n, s) => {
    const f = scope(s); f.fn = true; f.has.add('arguments');
    if (n.type === 'FunctionExpression' && n.id) f.has.add(n.id.name);
    for (const p of n.params) bind(p, f, f);
    go(n.body, f, true);
  };
  const go = (n, s, same) => {
    if (!n) return;
    if (Array.isArray(n)) { for (const x of n) go(x, s); return; }
    switch (n.type) {
      case 'Identifier': later.push([n, s]); return;
      case 'ImportDeclaration': for (const i of n.specifiers) s.has.add(i.local.name); return;
      case 'ExportNamedDeclaration': go(n.declaration, s); if (!n.source) for (const e of n.specifiers) later.push([e.local, s]); return;
      case 'ExportAllDeclaration': return;
      case 'VariableDeclaration': for (const d of n.declarations) { bind(d.id, n.kind === 'var' ? outer(s) : s, s); go(d.init, s); } return;
      case 'FunctionDeclaration': if (n.id) s.has.add(n.id.name); body(n, s); return;
      case 'FunctionExpression': case 'ArrowFunctionExpression': body(n, s); return;
      case 'ClassDeclaration': case 'ClassExpression': { if (n.id) s.has.add(n.id.name); go(n.superClass, s); for (const m of n.body.body) { if (m.computed) go(m.key, s); go(m.value ?? (m.type === 'StaticBlock' ? m.body : null), s); } return; }
      case 'BlockStatement': { const b = same ? s : scope(s); go(n.body, b); return; }
      case 'ForStatement': case 'ForInStatement': case 'ForOfStatement': { const b = scope(s); for (const k of ['init', 'left', 'right', 'test', 'update', 'body']) go(n[k], b); return; }
      case 'SwitchStatement': { go(n.discriminant, s); const b = scope(s); go(n.cases, b); return; }
      case 'CatchClause': { const b = scope(s); bind(n.param, b, b); go(n.body, b); return; }
      case 'MemberExpression': go(n.object, s); if (n.computed) go(n.property, s); return;
      case 'Property': if (n.computed) go(n.key, s); go(n.value, s); return;
      case 'LabeledStatement': go(n.body, s); return;
      case 'BreakStatement': case 'ContinueStatement': case 'MetaProperty': return;
      default: for (const k in n) if (n[k] && typeof n[k] === 'object' && k !== 'loc') go(Array.isArray(n[k]) ? n[k].filter(Boolean) : n[k].type ? n[k] : null, s);
    }
  };
  go(tree.body, top);
  for (const [n, s] of later) { let q = s; while (q && !q.has.has(n.name)) q = q.up; if (!q && !GIVEN.has(n.name)) wrong.push(`${file}:${n.loc.start.line} uses ${n.name}, which nobody gives it`); }
}
const files = ['web', 'worker'].flatMap(d => readdirSync(join(root, d)).filter(f => /\.m?js$/.test(f)).map(f => `${d}/${f}`));
for (const f of files) look(f);
console.log(wrong.length ? [...new Set(wrong)].join('\n') : `All names in ${files.length} programs are known`);
process.exit(wrong.length ? 1 : 0);
