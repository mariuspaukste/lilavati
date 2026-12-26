// Draws the engine's display lists on a canvas. The codes match render.rs.
const css = new Map(), dec = new TextDecoder(), pics = new Map();
const color = c => {
  let s = css.get(c);
  if (!s) { if (css.size > 4000) css.clear(); css.set(c, s = '#' + c.toString(16).padStart(8, '0')); }
  return s;
};
export const FAMILY = ['sans-serif', 'sans-serif', 'serif', 'serif', 'monospace', 'monospace', 'serif'];
const ALIGN = ['left', 'center', 'right'];

export function forgetPictures() { pics.clear(); }

/** asset(i) gives a picture's data URL; loaded() is called when one is ready. */
export function draw(ctx, { u, f, b }, look, asset, loaded) {
  let i = 0, clipped = false;
  const ink = () => {
    const fill = u[i++], stroke = u[i++], w = f[i++], dash = f[i++];
    if (fill & 255) { ctx.fillStyle = color(fill); ctx.fill(); }
    if (w > 0) { ctx.strokeStyle = color(stroke); ctx.lineWidth = w; if (dash > 0) { ctx.setLineDash([dash, dash]); ctx.lineCap = 'butt'; } ctx.stroke(); if (dash > 0) { ctx.setLineDash([]); ctx.lineCap = 'round'; } }
  };
  ctx.lineJoin = ctx.lineCap = 'round';
  for (;;) switch (u[i++]) {
    case 0:
      if (clipped) ctx.restore();
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.globalAlpha = 1;
      return;
    case 1: {
      const x = f[i++], y = f[i++], w = f[i++], h = f[i++];
      ctx.save();
      clipped = true;
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.beginPath();
      ctx.rect(x, y, w, h);
      ctx.clip();
      ctx.clearRect(x, y, w, h);
      break;
    }
    case 2:
      ctx.setTransform(f[i], f[i + 1], f[i + 2], f[i + 3], f[i + 4], f[i + 5]);
      ctx.globalAlpha = f[i + 6];
      i += 7;
      break;
    case 3: {
      const x = f[i++], y = f[i++], w = f[i++], h = f[i++], r = f[i++];
      ctx.beginPath();
      if (r > 0) ctx.roundRect(x, y, w, h, r); else ctx.rect(x, y, w, h);
      ink();
      break;
    }
    case 4: {
      const x = f[i++], y = f[i++], w = f[i++], h = f[i++];
      ctx.beginPath();
      ctx.ellipse(x + w / 2, y + h / 2, w / 2, h / 2, 0, 0, 7);
      ink();
      break;
    }
    case 5: {
      const n = u[i++], closed = u[i++];
      ctx.beginPath();
      for (let k = 0; k < n; k++, i += 2) ctx.lineTo(f[i], f[i + 1]);
      if (closed) ctx.closePath();
      ink();
      break;
    }
    case 6: {
      const x = f[i++], y = f[i++], size = f[i++], face = u[i++], align = u[i++], c = u[i++], n = u[i++];
      const file = face & 255;
      ctx.font = `${face >> 8 & 1 ? 'italic ' : ''}${size}px lila${file}, ${FAMILY[file] ?? 'sans-serif'}`;
      ctx.fontKerning = face >> 9 & 1 ? 'normal' : 'none';
      ctx.textAlign = ALIGN[align];
      ctx.fillStyle = color(c);
      ctx.fillText(dec.decode(b.subarray(i * 4, i * 4 + n)), x, y);
      i += (n + 3) >> 2;
      break;
    }
    case 7: {
      const x = f[i++], y = f[i++], w = f[i++], h = f[i++], id = u[i++];
      let p = pics.get(id);
      if (!p) {
        p = new Image();
        p.onload = loaded;
        p.src = asset(id);
        pics.set(id, p);
      }
      if (p.complete && p.naturalWidth) ctx.drawImage(p, x, y, w, h);
      break;
    }
    case 14:
      ctx.save();
      ctx.transform(f[i], f[i + 1], f[i + 2], f[i + 3], f[i + 4], f[i + 5]);
      i += 6;
      break;
    case 15: ctx.restore(); break;
    case 16: {
      const x = f[i++], y = f[i++], to = f[i++], down = f[i++], round = u[i++], n = u[i++];
      const g = round ? ctx.createRadialGradient(x, y, 0, x, y, Math.hypot(to - x, down - y)) : ctx.createLinearGradient(x, y, to, down);
      for (let k = 0; k < n; k++, i += 2) g.addColorStop(f[i], color(u[i + 1]));
      ctx.beginPath();
      for (let k = u[i++]; k > 0; k--, i += 2) ctx.lineTo(f[i], f[i + 1]);
      ctx.fillStyle = g;
      ctx.fill();
      break;
    }
    case 8: {
      const x = f[i++], y = f[i++], w = f[i++], h = f[i++], c = u[i++];
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.globalAlpha = 1;
      if (look) {
        // A few soft outlines: much cheaper than a blurred shadow.
        ctx.fillStyle = look.shadow;
        for (const d of [1, 3, 6]) ctx.fillRect(x - d, y - d + 2, w + 2 * d, h + 2 * d);
        ctx.clearRect(x, y, w, h);
      }
      if (c & 255) { ctx.fillStyle = color(c); ctx.fillRect(x, y, w, h); }
      break;
    }
    case 9:
      ctx.beginPath();
      for (let k = 0; k < 4; k++, i += 2) ctx.lineTo(f[i], f[i + 1]);
      ctx.closePath();
      ctx.strokeStyle = look.accent;
      ctx.lineWidth = 1.5 * look.dpr;
      ctx.stroke();
      break;
    case 10: {
      const x = f[i++], y = f[i++], shape = u[i++], rot = f[i++], r = 5.5 * look.dpr;
      ctx.save();
      ctx.translate(x, y);
      ctx.rotate(rot * Math.PI / 180);
      ctx.beginPath();
      if (shape) ctx.arc(0, 0, r, 0, 7); else ctx.rect(-r * .85, -r * .85, r * 1.7, r * 1.7);
      ctx.fillStyle = shape === 2 ? look.accent : '#fff';
      ctx.fill();
      ctx.strokeStyle = shape === 2 ? '#fff' : look.accent;
      ctx.lineWidth = 1.5 * look.dpr;
      ctx.stroke();
      ctx.restore();
      break;
    }
    case 11:
      ctx.beginPath();
      ctx.moveTo(f[i], f[i + 1]);
      ctx.lineTo(f[i + 2], f[i + 3]);
      i += 4;
      ctx.strokeStyle = '#d6336c';
      ctx.lineWidth = look.dpr;
      ctx.stroke();
      break;
    case 12:
      ctx.beginPath();
      ctx.rect(f[i], f[i + 1], f[i + 2], f[i + 3]);
      i += 4;
      ctx.fillStyle = look.accent + '22';
      ctx.fill();
      ctx.strokeStyle = look.accent;
      ctx.lineWidth = look.dpr;
      ctx.stroke();
      break;
    case 13: {
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.beginPath();
      for (let n = u[i++]; n > 0; n--, i += 4) ctx.rect(f[i], f[i + 1], f[i + 2], f[i + 3]);
      ctx.clip();
      break;
    }
    default: throw new Error('bad display list');
  }
}
