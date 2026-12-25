// Checks a value against a JSON Schema: the words that MCP's schemas use, and
// those that descriptions of tools use. Gives what is wrong.
export function wrong(v, s, all = s, at = '') {
  if (s === true || s === undefined) return [];
  if (s === false) return [`${at || 'it'} may not be there`];
  if (s.$ref) return wrong(v, s.$ref.split('/').slice(1).reduce((o, k) => o[k], all), all, at);
  const out = [], type = v === null ? 'null' : Array.isArray(v) ? 'array' : typeof v, name = at || 'it';
  const is = t => t === type || t === 'integer' && Number.isInteger(v);
  if (s.type && ![s.type].flat().some(is)) return [`${name} is ${type}, not ${s.type}`];
  if ('const' in s && v !== s.const) out.push(`${name} is ${JSON.stringify(v)}, not ${JSON.stringify(s.const)}`);
  if (s.enum && !s.enum.includes(v)) out.push(`${name} is ${JSON.stringify(v)}, not one of ${s.enum}`);
  if (s.anyOf && !s.anyOf.some(o => !wrong(v, o, all, at).length)) out.push(`${name} fits none: ${s.anyOf.map(o => wrong(v, o, all, at)[0]).join('; ')}`);
  if (s.oneOf && s.oneOf.filter(o => !wrong(v, o, all, at).length).length !== 1) out.push(`${name} doesn't fit exactly one`);
  for (const o of s.allOf ?? []) out.push(...wrong(v, o, all, at));
  if (type === 'object') {
    for (const k of s.required ?? []) if (!(k in v)) out.push(`${name} has no ${k}`);
    for (const [k, x] of Object.entries(v)) {
      if (s.properties && k in s.properties) out.push(...wrong(x, s.properties[k], all, `${at}.${k}`));
      else if (s.additionalProperties !== undefined) out.push(...wrong(x, s.additionalProperties, all, `${at}.${k}`));
    }
  }
  if (type === 'array') {
    if (s.items) v.forEach((x, i) => out.push(...wrong(x, s.items, all, `${at}[${i}]`)));
    if (s.minItems > v.length) out.push(`${name} has only ${v.length}`);
  }
  if (type === 'string' && s.pattern && !new RegExp(s.pattern).test(v)) out.push(`${name} doesn't look like ${s.pattern}`);
  if (type === 'number' && (v < s.minimum || v > s.maximum)) out.push(`${name} is out of range`);
  return out;
}
