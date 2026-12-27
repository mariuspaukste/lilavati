// The words of a script: their places, and their colors.
export const WORDS = new Set('and break do else elseif end false for function goto if in local nil not or repeat return then true until while'.split(' '));
/** Words that Lilavati adds to Lua. The guide and the document's components fill it. */
export const OURS = new Set();
const TOKEN = /(--\[(=*)\[[\s\S]*?(?:\]\2\]|$)|--[^\n]*)|("(?:\\[\s\S]|[^"\\\n])*"?|'(?:\\[\s\S]|[^'\\\n])*'?|`(?:\\[\s\S]|[^`\\])*`?|\[(=*)\[[\s\S]*?(?:\]\4\]|$))|(\b0x[\da-fA-F]+|\b\d+\.?\d*(?:[eE][-+]?\d+)?)|([A-Za-z_]\w*)|([^\w"'`[-]+|[[-])/g;
export const safe = s => s.replace(/[&<]/g, c => c === '&' ? '&amp;' : '&lt;');
/** The words with their places, and for each the call it stands in. */
export function parts(src, from = 0) {
  const out = [], open = [];
  for (const m of src.matchAll(TOKEN)) {
    const kind = m[1] ? 'note' : m[3] ? 'text' : m[5] ? 'number' : m[6] ? 'word' : 'sign';
    const add = (s, i, k) => out.push({ s, at: from + i, to: from + i + s.length, kind: k, fn: open.at(-1)?.fn, depth: open.length });
    if (kind !== 'sign') { if (kind !== 'note') add(m[0], m.index, kind); continue; }
    for (let i = 0; i < m[0].length; i++) {
      const c = m[0][i];
      if (/\s/.test(c)) continue;
      if ('({['.includes(c)) {
        const was = out.at(-1);
        add(c, m.index + i, 'sign');
        // text("a", { … }) and chart{ … }: the options belong to the word before.
        const named = was?.kind === 'word' && !WORDS.has(was.s) && was.to === from + m.index + i;
        open.push({ fn: named ? was.s : c === '{' && was && ',('.includes(was.s) && was.fn && src[was.at - from] !== '{' && open.at(-1)?.call ? open.at(-1).fn : null, call: named && c === '(' });
      } else { if (')}]'.includes(c)) open.pop(); add(c, m.index + i, 'sign'); }
    }
  }
  return { out, open };
}
/** How many blocks and brackets these words leave open, and how far below the first they go. An if that gives a value has no end. */
export function depth(out) {
  let n = 0, low = 0, value = 0;
  out.forEach(({ s, kind }, i) => {
    if (kind === 'text' || kind === 'note') return;
    if (s === 'if' && /^([=(,{[+*/<>-]|return|\.|and|or|not)$/.test(out[i - 1]?.s ?? '')) value++;
    else if (s === 'then' && value) { if (out[i - 1]) value--; }
    else n += /^([({[]|do|then|function|repeat)$/.test(s) ? 1 : /^([)}\]]|end|until)$/.test(s) ? -1 : s === 'elseif' && !value ? -1 : 0;
    low = Math.min(low, n);
  });
  return { n, low };
}
const color = (k, s) => k ? `<i class="${k}">${safe(s)}</i>` : safe(s);
const LUA = /(\{\{[\s\S]*?\}\}|\{%[\s\S]*?%\})/;
const lua = s => `<b class="t">${color('k', s.slice(0, 2))}${paint(s.slice(2, -2)).slice(0, -1)}${color('k', s.slice(-2))}</b>`;
// What each kind of text holds, besides the Lua in it.
const INSIDE = {
  html: [/(<!--[\s\S]*?(?:-->|$))|(<\/?[\w-]+|\/?>)|("[^"<>]*")|([\w:-]+(?==))/g, ['c', 'k', 's', 'o']],
  style: [/(\/\*[\s\S]*?(?:\*\/|$))|(@[\w-]+|[.#][A-Za-z][\w-]*)|("[^"\n]*")|((?:--)?[\w-]+(?=\s*:))|(#[\da-f]{3,8}\b|\b\d[\w.%]*)/gi, ['c', 'k', 's', 'o', 'n']],
  script: [/(\/\*[\s\S]*?(?:\*\/|$)|\/\/[^\n]*)|\b(const|let|var|function|return|if|else|for|of|in|while|new|class|async|await|true|false|null|undefined|this|typeof|import|export|from|try|catch|throw)\b|("(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|`(?:\\[\s\S]|[^`\\])*`)|(\b[\w$]+(?=\())|(\b\d[\d.]*)/g, ['c', 'k', 's', 'o', 'n']],
};
function tint(src, kind) {
  const [re, names] = INSIDE[kind];
  let out = '', at = 0;
  for (const m of src.matchAll(re)) { out += safe(src.slice(at, m.index)) + color(names[m.slice(1).findIndex(Boolean)], m[0]); at = m.index + m[0].length; }
  return out + safe(src.slice(at));
}
/** HTML with its styles, its scripts and the Lua between them. */
function markup(src) {
  let inside = 'html';
  return src.split(LUA).map((part, i) => i % 2 ? lua(part) : part.split(/((?<=<(?:style|script)\b[^>]*>)|(?=<\/(?:style|script)>))/i).filter(Boolean).map(s => {
    if (/^<\/(style|script)>/i.test(s)) inside = 'html';
    const out = tint(s, inside), m = inside === 'html' && /<(style|script)\b[^>]*>$/i.exec(s);
    if (m) inside = m[1].toLowerCase();
    return out;
  }).join('')).join('');
}
/** Colors for the words. */
export function paint(src) {
  let out = '';
  for (const [all, note, , str, , num, word] of src.matchAll(TOKEN)) {
    // `Hello {name}`
    if (str && all[0] === '`') { out += all.split(/(?<!\\)(\{[^{}]*\})/).map((p, i) => i % 2 ? `<b class="t">${color('k', '{')}${paint(p.slice(1, -1)).slice(0, -1)}${color('k', '}')}</b>` : p && color('s', p)).join(''); continue; }
    if (str && (all[0] === '[' && /<\/?[a-z]/i.test(all) || /\{\{|\{%/.test(all))) {
      const n = /^\[=*\[|^./.exec(all)[0].length, e = /\]=*\]$|["']$/.exec(all.slice(n))?.[0].length ?? 0, body = all.slice(n, all.length - e);
      out += color('s', all.slice(0, n)) + (all[0] === '[' && /<\/?[a-z]/i.test(all) ? markup(body) : body.split(LUA).map((p, i) => i % 2 ? lua(p) : p && color('s', p)).join('')) + (e ? color('s', all.slice(-e)) : '');
      continue;
    }
    const k = note ? 'c' : str ? 's' : num ? 'n' : word ? WORDS.has(word) ? 'k' : OURS.has(word) ? 'o' : '' : '';
    out += k ? `<i class="${k}">${safe(all)}</i>` : safe(all);
  }
  return out + '\n';
}
