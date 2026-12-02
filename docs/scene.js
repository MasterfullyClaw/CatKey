// The website's desktop: as you scroll, the Cat Taskbar slides up, Cat Start opens, the Cat
// Island springs open, then Cat Finder. Rain falls over the alley. Below, a keyboard that
// mews when you type.

const $ = (s) => document.querySelector(s);
const screen = $('#screen');
const track = $('#track');
const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;

const STAGES = [
  ['The Cat Taskbar', 'In the Windows taskbar’s place. Start is a cat’s eye that blinks, CatGPT sits beside it, and your apps rise in a wave as you slide along.'],
  ['Cat Start', 'Click the eye, or press the Windows key on its own: search, your pinned apps, recent files, every app, and the power buttons.'],
  ['The Cat Island', 'Hanging from the top of your screen. Rest the pointer on it: CatGPT, music, a control centre, a little web browser that drops down like a phone, ambience, a shelf, a timer.'],
  ['Cat Finder', 'Your files, in black, with cat-eared folders and colour-coded icons. Copy and paste with File Explorer too.'],
  ['Live wallpapers and the cat clock', 'A rainy anime alley with your cat in it, and a clock whose eyes follow your mouse.'],
];
const dots = [...document.querySelectorAll('#dots i')];
const ease = (a, b, p) => { const t = Math.min(1, Math.max(0, (p - a) / (b - a))); return t * t * (3 - 2 * t); };
let stage = -1;

function frame() {
  if (!track || !screen) return;
  const r = track.getBoundingClientRect();
  const total = r.height - innerHeight;
  const p = Math.min(1, Math.max(0, -r.top / Math.max(1, total)));
  const to = ease(-0.02, 0.08, p);
  const so = ease(0.16, 0.27, p) * (1 - ease(0.4, 0.46, p));
  const io = ease(0.48, 0.58, p) * (1 - ease(0.66, 0.7, p));
  const fo = ease(0.72, 0.8, p) * (1 - ease(0.92, 0.97, p));
  const st = screen.style;
  st.setProperty('--p', p.toFixed(4));
  st.setProperty('--to', to.toFixed(4));
  st.setProperty('--so', so.toFixed(4));
  st.setProperty('--io', io.toFixed(4));
  st.setProperty('--fo', fo.toFixed(4));
  const s = p < 0.14 ? 0 : p < 0.46 ? 1 : p < 0.7 ? 2 : p < 0.92 ? 3 : 4;
  if (s !== stage) {
    stage = s;
    $('#cap-t').textContent = STAGES[s][0];
    $('#cap-s').textContent = STAGES[s][1];
    dots.forEach((d, i) => d.classList.toggle('on', i === s));
  }
}
addEventListener('scroll', () => requestAnimationFrame(frame), { passive: true });
addEventListener('resize', frame);
frame();

// Rain over the alley.
(function rain() {
  const c = $('#rain');
  if (!c || calm) return;
  const g = c.getContext('2d');
  let drops = [];
  const size = () => {
    const b = screen.getBoundingClientRect();
    c.width = Math.round(b.width); c.height = Math.round(b.height);
    drops = Array.from({ length: Math.round(c.width * c.height / 2600) }, () => ({ x: Math.random() * c.width * 1.2, y: Math.random() * c.height, z: Math.random() }));
  };
  size();
  addEventListener('resize', size);
  let last = performance.now();
  const tick = (now) => {
    const dt = Math.min(0.05, (now - last) / 1000); last = now;
    const b = screen.getBoundingClientRect();
    if (b.bottom > 0 && b.top < innerHeight) {
      g.clearRect(0, 0, c.width, c.height);
      g.strokeStyle = 'rgba(190,210,250,.32)';
      g.lineWidth = 1;
      g.beginPath();
      for (const d of drops) {
        const sp = 500 + d.z * 700;
        d.y += sp * dt; d.x += sp * dt * 0.12;
        if (d.y > c.height) { d.y -= c.height + 30; d.x = Math.random() * c.width * 1.2 - c.width * 0.1; }
        const len = 8 + d.z * 18;
        g.moveTo(d.x, d.y); g.lineTo(d.x - len * 0.12, d.y - len);
      }
      g.stroke();
    }
    requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
})();

// ------------------------------------------------------------------ the keyboard that mews

const kb = $('#kb');
const ROWS = ['QWERTYUIOP', 'ASDFGHJKL', 'ZXCVBNM'];
const MEWS = ['01', '04', '07', '12'];
const keyEls = new Map();
if (kb) {
  ROWS.forEach((row, ri) => {
    const r = document.createElement('div');
    r.className = 'row';
    for (const ch of row) {
      const b = document.createElement('button');
      b.type = 'button';
      b.textContent = ch;
      b.addEventListener('pointerdown', () => press(ch));
      r.append(b);
      keyEls.set(ch, { el: b, ri, ci: row.indexOf(ch) });
    }
    kb.append(r);
  });
  const sp = document.createElement('div');
  sp.className = 'row';
  const space = document.createElement('button');
  space.type = 'button'; space.className = 'wide'; space.textContent = 'space';
  space.addEventListener('pointerdown', () => press(' '));
  sp.append(space);
  keyEls.set(' ', { el: space, ri: 3, ci: 4 });
  kb.append(sp);
  const note = document.createElement('div');
  note.className = 'note';
  note.textContent = 'Each key keeps its own voice, a little higher or lower. In the app, the cat keyboard is in Settings → Sounds.';
  kb.append(note);
  kb.style.position = 'relative';
}
const muted = () => { try { return localStorage.getItem('ck.site.mute') === '1'; } catch { return false; } };
function press(ch) {
  const k = keyEls.get(ch);
  if (!k) return;
  k.el.classList.add('on');
  setTimeout(() => k.el.classList.remove('on'), 120);
  if (!muted()) {
    const a = new Audio(`sounds/mew${MEWS[(k.ri + k.ci) % MEWS.length]}.mp3`);
    a.volume = 0.32;
    a.preservesPitch = false;
    a.playbackRate = 0.8 + (k.ci / 10) * 0.45 + (2 - Math.min(k.ri, 2)) * 0.06;
    a.play().catch(() => {});
  }
  const kr = k.el.getBoundingClientRect(), br = kb.getBoundingClientRect();
  const paw = document.createElement('span');
  paw.className = 'paw-print';
  paw.style.left = `${kr.left - br.left + kr.width / 2 - 9}px`;
  paw.style.top = `${kr.top - br.top - 6}px`;
  kb.append(paw);
  setTimeout(() => paw.remove(), 950);
}
document.addEventListener('keydown', (e) => {
  if (e.ctrlKey || e.metaKey || e.altKey || e.repeat || e.target.closest?.('input, textarea')) return;
  const ch = e.key === ' ' ? ' ' : e.key.toUpperCase();
  if (!keyEls.has(ch)) return;
  const b = kb.getBoundingClientRect();
  if (b.bottom < 0 || b.top > innerHeight) return;
  if (ch === ' ') e.preventDefault();
  press(ch);
});
