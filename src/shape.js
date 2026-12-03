// See-through windows clip themselves to what they show (Windows only). On some PCs the
// graphics driver draws a see-through window's empty parts as a solid box; clipped to the
// cat, the wheel or the tip, nothing else can show, and clicks around them go through.
// parts: [[selector, padding px, how], …]. how: true for an ellipse around it (a cat that
// isn't box-shaped), or 'fine' to follow the SVG drawn inside it exactly (ears, a tail,
// paws: their box would show as a box). follow: keep tracking (things that move by themselves).

const T = window.__TAURI__;
const ON = !!T && /Windows/i.test(navigator.userAgent);

const radius = (raw, side) => {
  let v = parseFloat(raw || '0') || 0;
  if (String(raw || '').trim().endsWith('%')) v = (side * v) / 100;
  return Math.min(v, side / 2);
};

// The outline of a filled shape, as rows a pixel high.
function scan(pts, out) {
  let lo = Infinity, hi = -Infinity;
  for (const [, y] of pts) { lo = Math.min(lo, y); hi = Math.max(hi, y); }
  const STEP = 1;
  for (let y = Math.floor(lo); y < hi; y += STEP) {
    const yc = y + STEP / 2;
    const xs = [];
    for (let i = 0; i < pts.length; i++) {
      const [x1, y1] = pts[i], [x2, y2] = pts[(i + 1) % pts.length];
      if ((y1 <= yc && y2 > yc) || (y2 <= yc && y1 > yc)) xs.push(x1 + ((yc - y1) * (x2 - x1)) / (y2 - y1));
    }
    xs.sort((a, b) => a - b);
    for (let k = 0; k + 1 < xs.length; k += 2) if (xs[k + 1] - xs[k] > 0.3) out.push({ x: xs[k], y, w: xs[k + 1] - xs[k], h: STEP, r: 0 });
  }
}

// Where an SVG's own units land on the page, CSS turns and scales included (getScreenCTM
// leaves those out): three invisible dots in it, measured.
const probes = new WeakMap();
function userToPage(svg) {
  let p = probes.get(svg);
  if (!p || !p[0].isConnected) {
    p = [[0, 0], [100, 0], [0, 100]].map(([x, y]) => {
      const r = document.createElementNS('http://www.w3.org/2000/svg', 'rect');
      for (const [k, v] of Object.entries({ x, y, width: 0.01, height: 0.01, fill: 'none', 'data-probe': '' })) r.setAttribute(k, v);
      svg.append(r);
      return r;
    });
    probes.set(svg, p);
  }
  const [o, ax, ay] = p.map((r) => { const b = r.getBoundingClientRect(); return [b.left + b.width / 2, b.top + b.height / 2]; });
  return new DOMMatrix([(ax[0] - o[0]) / 100, (ax[1] - o[1]) / 100, (ay[0] - o[0]) / 100, (ay[1] - o[1]) / 100, o[0], o[1]]);
}

// Exactly what an SVG inside `el` paints: filled shapes row by row, thick lines as a string
// of circles along them.
function fineShapes(el) {
  const out = [];
  const maps = new Map();
  for (const g of el.querySelectorAll('path, polygon, polyline, rect:not([data-probe]), ellipse, circle, line')) {
    if (typeof g.getTotalLength !== 'function') continue;
    const cs = getComputedStyle(g);
    if (cs.display === 'none' || cs.visibility === 'hidden' || Number(cs.opacity) < 0.02) continue;
    const svg = g.ownerSVGElement;
    if (!svg) continue;
    if (!maps.has(svg)) maps.set(svg, userToPage(svg));
    let m = maps.get(svg);
    const own = g.transform?.baseVal?.consolidate?.();
    if (own) m = m.multiply(DOMMatrix.fromMatrix(own.matrix));
    let len = 0;
    try { len = g.getTotalLength(); } catch { continue; }
    if (!(len > 0)) continue;
    const k = Math.hypot(m.a, m.b) || 1;
    const at = (d) => { const p = g.getPointAtLength(d); const q = new DOMPoint(p.x, p.y).matrixTransform(m); return [q.x, q.y]; };
    const filled = cs.fill !== 'none' && Number(cs.fillOpacity) > 0.02;
    const sw = (parseFloat(cs.strokeWidth) || 0) * k;
    const stroked = cs.stroke !== 'none' && sw >= 2 && Number(cs.strokeOpacity) > 0.02;
    if (filled) {
      const n = Math.max(24, Math.min(180, Math.ceil((len * k) / 2)));
      const pts = [];
      for (let i = 0; i < n; i++) pts.push(at((len * i) / n));
      scan(pts, out);
    }
    if (stroked) {
      const half = sw / 2 + 0.5;
      const n = Math.max(2, Math.ceil((len * k) / Math.max(1.5, half * 0.8)));
      for (let i = 0; i <= n; i++) { const [x, y] = at(Math.min(len, (len * i) / n)); out.push({ x: x - half, y: y - half, w: half * 2, h: half * 2, r: half }); }
    }
  }
  return out;
}

function shapesOf(parts) {
  const out = [];
  for (const [sel, pad = 0, how = false] of parts) {
    for (const el of document.querySelectorAll(sel)) {
      if (el.hidden || el.closest('[hidden]')) continue;
      const cs = getComputedStyle(el);
      if (cs.display === 'none' || cs.visibility === 'hidden' || Number(cs.opacity) < 0.02) continue;
      const r = el.getBoundingClientRect();
      if (r.width < 1 || r.height < 1) continue;
      if (how === 'fine') { out.push(...fineShapes(el)); continue; }
      const side = Math.min(r.width, r.height);
      const box = { x: r.left - pad, y: r.top - pad, w: r.width + 2 * pad, h: r.height + 2 * pad };
      if (how === true) { out.push({ ...box, r: Math.max(r.width, r.height) }); continue; }
      const top = radius(cs.borderTopLeftRadius, side), bottom = radius(cs.borderBottomLeftRadius, side);
      if (Math.abs(top - bottom) > 0.5) {
        // Square at the top and round at the bottom (the notch), or the other way round: the
        // rounder corners all round, and the squarer half filled in.
        const big = Math.max(top, bottom), small = Math.min(top, bottom);
        out.push({ ...box, r: big + pad });
        out.push({ x: box.x, w: box.w, h: box.h / 2, y: top < bottom ? box.y : box.y + box.h / 2, r: small + pad });
      } else out.push({ ...box, r: top + pad });
    }
  }
  return out.map((s) => ({ x: Math.round(s.x * 10) / 10, y: Math.round(s.y * 10) / 10, w: Math.round(s.w * 10) / 10, h: Math.round(s.h * 10) / 10, r: Math.round(s.r * 10) / 10 }));
}

// For checking a page in a browser: what the window would be clipped to.
window.__shapesOf = shapesOf;

export function autoShape(parts, { follow = false, fps = 30 } = {}) {
  if (!ON) return { now() {} };
  let last = '';
  let until = 0;
  let raf = 0;
  let prev = 0;
  const send = (shapes) => {
    const key = JSON.stringify(shapes);
    if (key === last) return;
    last = key;
    window.__shapes = shapes;
    T.core.invoke('shape_window', { shapes }).catch(() => {});
  };
  const frame = (t) => {
    raf = 0;
    if (t - prev >= 1000 / fps) {
      prev = t;
      if (!document.hidden) send(shapesOf(parts));
    }
    if (follow || performance.now() < until) raf = requestAnimationFrame(frame);
  };
  // Track for a moment after anything changes (transitions and spins settle within it).
  const kick = (ms = 900) => {
    until = Math.max(until, performance.now() + ms);
    if (!raf) raf = requestAnimationFrame(frame);
  };
  new MutationObserver(() => kick()).observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ['class', 'hidden', 'style'] });
  for (const ev of ['transitionend', 'animationend', 'resize']) window.addEventListener(ev, () => kick(300), true);
  document.addEventListener('visibilitychange', () => { last = ''; kick(); });
  kick();
  return {
    // Shape right now (and keep following for a moment).
    now(ms) { last = ''; kick(ms); },
  };
}
