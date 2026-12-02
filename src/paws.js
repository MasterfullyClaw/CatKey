// Paw prints: a little print just beside the pointer where you click, a trail when you drag,
// tiny steps when you scroll. Never under the pointer, gone in a second.

const T = window.__TAURI__;
const root = document.getElementById('paws');
const SKIN = { mochi: ['#FFF7F0', '#6B4A5E', '#FFB8D2'], kuro: ['#2D2638', '#0E0A14', '#FF8FBF'], tora: ['#FFB36B', '#7A3E12', '#FFC1B0'], sora: ['#CFDBF1', '#43506E', '#FFC0D9'] };
let svg = '';
let svgRight = '';
let bean = '#FF8CC6';
const rgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
const lum = (h) => { const c = rgb(h).map((v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }); return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]; };
const contrast = (a, b) => { const x = lum(a), y = lum(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
const mixc = (a, b, t) => `#${rgb(a).map((v, i) => Math.round(v + (rgb(b)[i] - v) * t).toString(16).padStart(2, '0')).join('')}`;
let side = 1;

// The prints wear the look: the cat's outline, and toe beans in the accent colour (switch
// cats, or pick an accent, and the next print follows). A left click leaves a print, a right
// click a print with three little claw marks, scrolling a trail of beans.
function paint() {
  let u = {};
  try { u = JSON.parse(localStorage.getItem('catkey.ui.now') || 'null') || {}; } catch { /* default cat */ }
  const look = u.look || {};
  const base = SKIN[look.skin] || SKIN[u.skin] || SKIN.mochi;
  const c = look.colors || {};
  const line = c.line || base[1];
  const fur = c.fur || base[0];
  const hex = /^#[0-9a-f]{6}$/i;
  const ac = u.vars?.['--ac'];
  bean = hex.test(ac || '') ? (hex.test(fur) && contrast(ac, fur) < 1.45 ? mixc(ac, hex.test(line) ? line : '#000000', 0.42) : ac) : (c.ear || base[2]);
  const toe = (x, y) => `<ellipse cx="${x}" cy="${y}" rx="2.3" ry="2.6" fill="${bean}" stroke="${line}" stroke-width="1.3"/>`;
  const print = `<ellipse cx="12" cy="15.6" rx="5.3" ry="4.4" fill="${bean}" stroke="${line}" stroke-width="1.4"/>${toe(6.4, 10.1)}${toe(9.8, 6.9)}${toe(14.2, 6.9)}${toe(17.6, 10.1)}`;
  svg = `<svg viewBox="0 0 24 24">${print}</svg>`;
  svgRight = `<svg viewBox="0 0 34 24"><g transform="translate(10 0)">${print}</g><path d="M3 6 Q6 10 5 15 M1 9.5 Q3.6 12.5 2.8 17 M6.2 3.6 Q9 7.5 8.4 12" fill="none" stroke="${bean}" stroke-width="1.9" stroke-linecap="round"/><path d="M3 6 Q6 10 5 15 M1 9.5 Q3.6 12.5 2.8 17 M6.2 3.6 Q9 7.5 8.4 12" fill="none" stroke="${line}" stroke-width=".7" stroke-linecap="round" opacity=".6"/></svg>`;
}
paint();
window.addEventListener('storage', (e) => { if (!e.key || e.key === 'catkey.ui.now') paint(); });
// The app also says so straight away when your cat or its colour changes (a window that's
// hidden can miss the storage event), and a window that comes up checks again.
window.__TAURI__?.event.listen('ck://look', () => paint());

function put(cls, x, y, rot, extra = {}, art = svg) {
  const el = document.createElement('span');
  el.className = `pp ${cls}`;
  el.innerHTML = art;
  el.style.left = `${x}px`;
  el.style.top = `${y}px`;
  el.style.setProperty('--r', `rotate(${rot}deg)`);
  for (const [k, v] of Object.entries(extra)) el.style.setProperty(k, v);
  el.addEventListener('animationend', () => el.remove());
  root.append(el);
  while (root.childElementCount > 40) root.firstElementChild.remove();
}

function paw(p) {
  if (!p) return;
  // Just beside the pointer, down and to the right, so it never covers what you clicked.
  const x = p.x + 16;
  const y = p.y + 14;
  if (p.kind === 'click') {
    put('ring', x, y, 0, { '--c': bean }, '');
    put('click', x, y, -12 + Math.random() * 10);
  } else if (p.kind === 'right') put('right', x + 4, y, 14, {}, svgRight);
  else if (p.kind === 'scroll') {
    // a little trail of toe beans, running the way the page moves
    for (const i of [0, 1, 2]) put('bean', x + (i % 2 ? 4 : -2), y + (p.a > 0 ? -i * 8 : i * 8), 0, { '--dy': `${p.a * 18}px`, '--c': bean, 'animation-delay': `${i * 70}ms` }, '');
  } else if (p.kind === 'trail') {
    side = -side;
    const rad = (p.a * Math.PI) / 180;
    // left and right steps, a little to the side of the path
    put('trail', p.x + Math.cos(rad + Math.PI / 2) * 7 * side, p.y + Math.sin(rad + Math.PI / 2) * 7 * side, p.a + 90);
  }
}

if (T) T.event.listen('ck://paw', (e) => paw(e.payload));
else window.__paw = paw;
