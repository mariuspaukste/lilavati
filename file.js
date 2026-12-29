// Files that come in and go out: choosing them, reading text in any writing,
// pictures of a sensible size, and saving.
import { $, el } from './dom.js';
import { toast } from './sheet.js';

let saver = null;
window.claude?.use?.('downloads').then(d => { saver = d; });

export function pick(accept, use, all) {
  const f = $('file');
  f.multiple = !!all;
  f.accept = accept;
  f.value = '';
  f.onchange = () => { if (f.files[0]) use(all ? [...f.files] : f.files[0]); };
  f.click();
}
/** Read a picture file, no larger than it needs to be. */
export async function picture(file) {
  try {
    const bmp = await createImageBitmap(file), k = Math.min(1, 2000 / Math.max(bmp.width, bmp.height));
    const c = el('canvas', { width: Math.max(1, bmp.width * k | 0), height: Math.max(1, bmp.height * k | 0) }), x = c.getContext('2d');
    x.drawImage(bmp, 0, 0, c.width, c.height);
    // Photos stay small as JPEG. Anything see-through has to be PNG.
    const px = file.type === 'image/png' ? x.getImageData(0, 0, c.width, c.height).data : [];
    let clear = false;
    for (let i = 3; i < px.length; i += 4) if (px[i] < 255) { clear = true; break; }
    const src = clear ? c.toDataURL('image/png') : c.toDataURL('image/jpeg', .88);
    return { src, w: c.width, h: c.height };
  } catch { toast(`${file.name} isn't a picture this browser can read.`); }
}
/** A name Lua can use: "Mūsų komanda" becomes musu_komanda. */
export const slug = s => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/[^A-Za-z0-9]+/g, '_').replace(/^_+|_+$/g, '').replace(/^\d/, 'n$&').toLowerCase();
export const tableName = s => slug(s.replace(/\.(csv|tsv|json|txt)$/i, '')) || 'data';
/** Text of a file, also from spreadsheets that don't write UTF-8. */
export async function textOf(f) {
  const b = new Uint8Array(await f.arrayBuffer());
  if (b[0] === 0xff && b[1] === 0xfe) return new TextDecoder('utf-16le').decode(b);
  try { return new TextDecoder('utf-8', { fatal: true }).decode(b); } catch {}
  const by = { lt: 1257, lv: 1257, et: 1257, pl: 1250, cs: 1250, sk: 1250, hu: 1250, sl: 1250, hr: 1250, ro: 1250, ru: 1251, uk: 1251, bg: 1251, el: 1253, tr: 1254 };
  return new TextDecoder('windows-' + ((navigator.languages ?? [navigator.language]).map(l => by[l.slice(0, 2)]).find(Boolean) ?? 1252)).decode(b);
}
export function download(data, name, type) {
  // Inside claude.ai, saving a file goes through the app.
  if (saver) return void saver.save({ filename: name, data: new Blob([data], { type }) }).catch(e => toast(e.message || 'The file was not saved.'));
  const url = URL.createObjectURL(new Blob([data], { type }));
  el('a', { href: url, download: name }).click();
  setTimeout(() => URL.revokeObjectURL(url), 60000);
}
