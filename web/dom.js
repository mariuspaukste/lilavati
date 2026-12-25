// Small helpers for building the page, and its icons.
import { t } from './i18n.js';
import { dots } from './theme.js';
export const $ = id => document.getElementById(id);
export const el = (tag, props = {}, ...kids) => {
  const e = document.createElement(tag);
  for (let [k, v] of Object.entries(props)) {
    if (k === 'title' || k === 'placeholder' || k === 'ariaLabel') v = t(v);
    if (k in e && k !== 'list') e[k] = v; else e.setAttribute(k, v);
  }
  e.append(...kids.filter(k => k != null).map(t));
  // An option without a value of its own is known by its words.
  if (tag === 'option' && !('value' in props) && kids.length) e.value = kids[0];
  return e;
};
export const icon = d => { const s = el('span'); s.innerHTML = `<svg viewBox="0 0 16 16" aria-hidden="true"><path d="${dots(d)}"/></svg>`; return s.firstChild; };
export const ICONS = {
  home: 'M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z', undo: 'M9 14 4 9l5-5M4 9h10a6 6 0 0 1 0 12h-3', redo: 'm15 14 5-5-5-5M20 9H10a6 6 0 0 0 0 12h3', menu: 'M12 5v.01M12 12v.01M12 19v.01',
  ask: 'M4 5h16v11H9l-5 4zM8 10h.01M12 10h.01M16 10h.01', select: 'M5 3l14 8-6 2-3 6z', hand: 'M8 13V6a1.5 1.5 0 0 1 3 0v5V4.5a1.5 1.5 0 0 1 3 0V11 6a1.5 1.5 0 0 1 3 0v8c0 4-2 7-6 7-3 0-4-1-6-4l-2-3.500a1.500 1.500 0 0 1 2.500-1.500z',
  text: 'M5 6V4h14v2M12 4v16M9 20h6', rect: 'M4 6h16v12H4z', ellipse: 'M12 5a8 7 0 1 0 0 14 8 7 0 0 0 0-14z', line: 'M5 19 19 5', pen: 'M4 20c3-8 5-1 8-6s4-7 8-9',
  image: 'M4 5h16v14H4zM4 16l5-5 4 4 3-2 4 4M15.500 9.500v.01', chart: 'M4 20h16M7 20v-7M12 20V6M17 20v-10', table: 'M4 5h16v14H4zM4 10h16M4 14.500h16M10 5v14',
  html: 'M4 5h16v14H4zM4 9h16M10 12l-2 2 2 2M14 12l2 2-2 2', video: 'M4 6h16v12H4zM10 9.500l5 2.500-5 2.500z',
  input: 'M3 8h18v8H3zM15 11l2 2 2-2', custom: 'm8 8-4 4 4 4M16 8l4 4-4 4M13.500 6l-3 12',
  repeat: 'M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z', copy: 'M9 9h11v11H9zM5 15H4V4h11v1', up: 'M12 19V5M6 11l6-6 6 6', down: 'M12 5v14M6 13l6 6 6-6', trash: 'M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5', link: 'M10 14a4 4 0 0 0 6 .5l3-3a4 4 0 0 0-6-6l-1 1M14 10a4 4 0 0 0-6-.5l-3 3a4 4 0 0 0 6 6l1-1', lock: 'M6 11h12v9H6zM9 11V8a3 3 0 0 1 6 0v3', group: 'M4 4h10v10H4zM10 10h10v10H10z', block: 'M12 3l8 4.500v9L12 21l-8-4.500v-9zM12 12l8-4.500M12 12v9M12 12 4 7.500', component: 'M12 3l8 4.500v9L12 21l-8-4.500v-9zM12 12l8-4.500M12 12v9M12 12 4 7.500', close: 'M6 6l12 12M18 6 6 18', prev: 'm15 5-7 7 7 7', next: 'm9 5 7 7-7 7',
};
