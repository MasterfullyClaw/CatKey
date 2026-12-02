// The cat paw: a paw peeking in from the screen's edge where the app switcher opens.
// Hovering it is the same as resting the pointer at that spot (the switcher watches the
// pointer by itself), so this page only turns the paw to its edge and dresses it: the
// cat's fur and outline, toe beans in the accent colour.

const T = window.__TAURI__;
const EDGES = ['top', 'bottom', 'left', 'right'];
const SKIN = { mochi: ['#FFF7F0', '#6B4A5E'], kuro: ['#2D2638', '#0E0A14'], tora: ['#FFB36B', '#7A3E12'], sora: ['#CFDBF1', '#43506E'] };
const rgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
const lum = (h) => { const c = rgb(h).map((v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }); return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]; };
const contrast = (a, b) => { const x = lum(a), y = lum(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
const mix = (a, b, t) => `#${rgb(a).map((v, i) => Math.round(v + (rgb(b)[i] - v) * t).toString(16).padStart(2, '0')).join('')}`;
/** Toe beans in the accent, unless the accent melts into the fur: then a deeper shade of it. */
export function beanFor(ac, fur, line) {
  const hex = /^#[0-9a-f]{6}$/i;
  if (!hex.test(ac || '')) return '#FF8CC6';
  if (!hex.test(fur || '') || contrast(ac, fur) >= 1.45) return ac;
  return mix(ac, hex.test(line || '') ? line : '#000000', 0.42);
}
let edge = 'top';

function face(e) {
  edge = EDGES.includes(e) ? e : 'top';
  dress();
  document.body.classList.add('peek');
  setTimeout(() => document.body.classList.remove('peek'), 1200);
}

function dress() {
  let u = {};
  try { u = JSON.parse(localStorage.getItem('catkey.ui.now') || 'null') || {}; } catch { /* default colours */ }
  const look = u.look || {};
  const base = SKIN[look.skin] || SKIN[u.skin] || SKIN.mochi;
  const c = look.colors || {};
  const fur = c.fur || base[0];
  const line = c.line || base[1];
  const bean = beanFor(u.vars?.['--ac'], fur, line);
  for (const id of ['arm', 'mitt']) {
    const el = document.getElementById(id);
    el.setAttribute('fill', fur);
    el.setAttribute('stroke', line);
  }
  document.querySelectorAll('#paw path:not(#arm):not(#stripes)').forEach((p) => p.setAttribute('stroke', line));
  document.querySelectorAll('#paw .beans ellipse:not([fill="#fff"])').forEach((b) => b.setAttribute('fill', bean));
  const stripes = document.getElementById('stripes');
  stripes.setAttribute('stroke', line);
  stripes.setAttribute('opacity', look.skin === 'tora' || (look.patches || []).includes('stripes') ? '.55' : '0');
  document.body.className = `${edge}${u.calm ? ' calm' : ''}`;
}

dress();
if (T) {
  T.core.invoke('bow_edge').then(face).catch(() => {});
  T.event.listen('ck://bow', (e) => face(e.payload));
  window.addEventListener('storage', (e) => { if (!e.key || e.key === 'catkey.ui.now') dress(); });
}
