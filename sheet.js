// Dialogs, small menus, and a word at the bottom of the page. They know nothing
// of the document.
import { $, el, icon, ICONS } from './dom.js';
import { t } from './i18n.js';

export function toast(msg) {
  $('toast').textContent = msg = t(msg);
  $('toast').hidden = false;
  clearTimeout(toast.t);
  toast.t = setTimeout(() => { $('toast').hidden = true; }, 3000 + msg.length * 40);
}
/** Run something that may fail, and say so if it does. */
export function attempt(f) { try { return f(); } catch (e) { toast(e.message); } }
/** A small menu. Items are [label, action, checked, note], '-', or elements. */
export function pop([x, y], items, right) {
  const box = $('pop');
  box.replaceChildren(...items.filter(Boolean).map(i => {
    if (i === '-') return el('hr');
    if (i instanceof Node) return i;
    const b = el('button', { onclick: () => { closePop(); i[1](); } }, i[0], i[3] ? el('small', {}, i[3]) : null);
    b.setAttribute('role', i[2] == null ? 'menuitem' : 'menuitemradio');
    if (i[2] != null) b.setAttribute('aria-checked', i[2]);
    return b;
  }));
  box.setAttribute('role', 'menu');
  box.hidden = false;
  box.style.left = Math.max(8, Math.min(right ? x - box.offsetWidth : x, innerWidth - box.offsetWidth - 8)) + 'px';
  box.style.top = Math.max(8, Math.min(y + 4, innerHeight - box.offsetHeight - 8)) + 'px';
  box.querySelector('[aria-checked=true], button')?.focus();
}
export const closePop = () => { $('pop').hidden = true; };
addEventListener('pointerdown', e => { if (!$('pop').hidden && !$('pop').contains(e.target)) closePop(); }, true);

export function sheet(title, hint, ...body) {
  const d = $('sheet');
  d.dataset.kind = sheet.kind ?? '';
  sheet.kind = '';
  // Always in reach, however long it is: closing it, or one step back.
  const back = sheet.back, x = el('button', { type: 'button', className: 'icon', ariaLabel: back ? 'Back' : 'Close', onclick: () => back ? back() : done() }, icon(ICONS[back ? 'prev' : 'close']));
  sheet.back = null;
  d.oncancel = e => { if (back) { e.preventDefault(); back(); } };
  d.replaceChildren(el('header', {}, el('h2', {}, title), x), hint ? el('p', { className: 'hint' }, hint) : '', ...body);
  if (!d.open) d.showModal();
  // Ready to type with a keyboard. On a phone the keys would cover what there is to read.
  const first = matchMedia('(pointer: coarse)').matches ? null : d.querySelector(':scope > :not(header) :is(input, select, textarea, button), :scope > :is(input, button)'), name = d.querySelector('h2');
  name.tabIndex = -1;
  (first ?? name).focus({ preventScroll: true });
  d.scrollTop = 0;
  return d;
}
export const done = () => $('sheet').close();
