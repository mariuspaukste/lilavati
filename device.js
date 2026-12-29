// How the result is looked at: as on this screen, on a phone, a tablet, a
// computer, or on paper. Paper shows the sheets of the PDF, one below another.
import { el } from './dom.js';
import { t } from './i18n.js';

/** Name, and size of the screen in the pixels that pages count with. */
export const DEVICES = { phone: ['Phone', 390, 844], tablet: ['Tablet', 820, 1180], computer: ['Computer', 1366, 768], paper: ['Paper'] };
const dots = () => Math.min(devicePixelRatio || 1, 3);

/** stage: where the document is. draw(canvas, list, loaded): puts what the engine paints on a canvas. shoot(): asks web content for its picture. */
export function devices({ stage, E, draw, shoot }) {
  let now = '', late = 0, turn = 0;
  const paper = el('div', { id: 'paper', hidden: true, tabIndex: 0 });
  paper.setAttribute('role', 'region');
  stage.append(paper);
  const seen = new IntersectionObserver(all => { for (const e of all) if (e.isIntersecting) ink(e.target); else e.target.width = e.target.height = 0; }, { root: paper, rootMargin: '100% 0px' });

  function ink(c) {
    const i = +c.dataset.page, [w, h] = c.size, k = Math.min(c.clientWidth / w * dots(), 8000 / h);
    if (!(k > 0)) return;
    c.width = Math.round(w * k); c.height = Math.round(h * k);
    draw(c, E.paint(3, i, k), () => { if (c.width) ink(c); });
  }
  /** Draw the sheets again. The place where someone reads stays. */
  async function sheets() {
    const mine = ++turn;
    await shoot().catch(() => {});
    if (mine !== turn || now !== 'paper') return;
    const all = E.call('@sheets'), old = [...paper.children];
    paper.setAttribute('aria-label', t('Paper'));
    old.slice(all.length).forEach(c => { seen.unobserve(c); c.remove(); });
    all.forEach(([w, h], i) => {
      const c = old[i] ?? el('canvas');
      Object.assign(c, { size: [w, h] });
      c.dataset.page = i;
      c.style.aspectRatio = `${w} / ${h}`;
      c.style.maxWidth = w + 'px';
      c.setAttribute('role', 'img');
      c.setAttribute('aria-label', `${t('Page')} ${i + 1} / ${all.length}`);
      if (!old[i]) { paper.append(c); seen.observe(c); } else if (c.width) ink(c);
    });
  }
  return {
    get now() { return now; },
    choose(d) { now = d; paper.hidden = d !== 'paper'; if (d === 'paper') { paper.scrollTop = 0; paper.focus({ preventScroll: true }); } },
    /** Make room on the stage, and say how many dots a pixel of the page has. */
    fit(on) {
      stage.style.cssText = '';
      stage.classList.remove('device');
      const [, w, h] = on && DEVICES[now] || [];
      if (!w) return dots();
      const room = [stage.clientWidth, stage.clientHeight], k = Math.min(1, room[0] / w);
      stage.classList.add('device');
      stage.style.cssText = `width:${Math.floor(w * k)}px;height:${k < 1 ? room[1] : Math.min(h, room[1])}px`;
      return dots() * k;
    },
    /** The document may have changed. */
    changed() { if (now !== 'paper') return; clearTimeout(late); late = setTimeout(sheets, paper.childElementCount ? 200 : 0); },
  };
}
