// The website: slide through the cats and each one repaints the page, with a meow;
// buttons make a soft little tap. The cats are drawn by the app's own code.
import { Mascot, CATS, catGroup } from './js/mascot.js';
import { paletteVars, applyVars } from './js/theme.js';

const HOUSE = {
  mochi: { '--ac': '#FF8CC6', '--acs': 'rgba(255,140,198,.16)', '--act': '#FFC6E2', '--aci': '#3A0F25' },
  kuro: { '--ac': '#B79CFF', '--acs': 'rgba(183,156,255,.18)', '--act': '#DCCFFF', '--aci': '#1E1238' },
  tora: { '--ac': '#FFA963', '--acs': 'rgba(255,169,99,.18)', '--act': '#FFD2AE', '--aci': '#3A1D06' },
  sora: { '--ac': '#6EC3FF', '--acs': 'rgba(110,195,255,.18)', '--act': '#C4E6FF', '--aci': '#05263D' },
};
const BASE = { '--bg': '#16121D', '--s1': '#211B2A', '--s2': '#2A2235', '--s3': '#33293F', '--line': '#372D44', '--tx': '#F7F0FB', '--mu': '#B7AAC8', '--cap': '#2C2437', '--capb': '#120E18' };
const SAY = ['Mrrp!', 'Meow!', 'Nya~', 'Prrrt?', 'Mew!', 'Mrow.'];

// The video cats first, then the meme cats, then the house cats.
const ORDER = ['warrior', 'meme', 'house'];
const cats = CATS.filter((c) => ORDER.includes(catGroup(c))).sort((a, b) => ORDER.indexOf(catGroup(a)) - ORDER.indexOf(catGroup(b)));

let muted = false;
try { muted = localStorage.getItem('ck.site.mute') === '1'; } catch { /* private mode */ }
const muteBtn = document.getElementById('mute');
const showMute = () => { muteBtn.textContent = muted ? '🔇' : '🔊'; muteBtn.setAttribute('aria-label', muted ? 'Sounds off' : 'Sounds on'); };
showMute();
muteBtn.onclick = () => { muted = !muted; try { localStorage.setItem('ck.site.mute', muted ? '1' : '0'); } catch { /* fine */ } showMute(); if (!muted) tap(); };

let ctx = null;
function tap() {
  if (muted) return;
  try {
    ctx ||= new AudioContext();
    const o = ctx.createOscillator(), g = ctx.createGain();
    o.type = 'triangle';
    o.frequency.setValueAtTime(880, ctx.currentTime);
    o.frequency.exponentialRampToValueAtTime(420, ctx.currentTime + 0.07);
    g.gain.setValueAtTime(0.12, ctx.currentTime);
    g.gain.exponentialRampToValueAtTime(0.001, ctx.currentTime + 0.09);
    o.connect(g).connect(ctx.destination);
    o.start(); o.stop(ctx.currentTime + 0.1);
  } catch { /* no audio */ }
}
function meow() {
  if (muted) return;
  const a = new Audio(`sounds/meow${1 + Math.floor(Math.random() * 5)}.mp3`);
  a.volume = 0.5;
  a.play().catch(() => {});
}
document.addEventListener('click', (e) => { if (e.target.closest('[data-snd], .btn, nav a')) tap(); });

const look = (c) => ({ skin: c.skin, colors: c.colors, ears: c.ears, gear: c.gear || [], face: c.face, patches: c.patches, pose: c.pose });
const big = document.getElementById('bigcat');
let bigCat = null;
function paint(c) {
  const vars = (c.pal && paletteVars(c.pal, true)) || { ...BASE, ...(HOUSE[c.theme] || HOUSE[c.skin] || HOUSE.mochi) };
  applyVars(document.documentElement, vars);
  document.querySelector('.brand i').style.background = vars['--ac'];
}

function choose(c, sound = true) {
  bigCat?.destroy?.();
  big.textContent = '';
  bigCat = new Mascot(big, { size: 260, look: look(c) });
  paint(c);
  document.getElementById('bubble').textContent = `${SAY[Math.floor(Math.random() * SAY.length)]} I'm ${c.full || c.name}.`;
  for (const b of document.querySelectorAll('.pick')) b.setAttribute('aria-pressed', String(b.dataset.id === c.id));
  if (sound) meow();
}

const rail = document.getElementById('rail');
for (const c of cats) {
  const mini = document.createElement('span');
  mini.className = 'mini';
  const b = document.createElement('button');
  b.className = 'pick';
  b.type = 'button';
  b.dataset.id = c.id;
  b.title = c.full || c.name;
  b.append(mini);
  const nm = document.createElement('span');
  nm.className = 'nm';
  nm.textContent = c.full || c.name;
  b.append(nm);
  if (catGroup(c) === 'warrior') {
    const v = document.createElement('span');
    v.className = 'vid';
    v.textContent = 'from the video';
    b.append(v);
  }
  b.onclick = () => choose(c);
  rail.append(b);
  new Mascot(mini, { size: 64, look: look(c) });
}
big.onclick = () => { bigCat?.knead?.(1200); meow(); };
choose(cats[0], false);
