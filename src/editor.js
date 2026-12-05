// The editor: draw on a screenshot, or trim a recording and draw on it over time (each
// drawing appears at the moment you made it, while the video plays). "Save a copy" puts
// the edited picture or video in the basket next to the original; the original stays.
import { applyVars } from './theme.js';

const T = window.__TAURI__;
const invoke = (cmd, args, opts) => (T ? T.core.invoke(cmd, args, opts) : Promise.reject(new Error('Not in Cat Key')));
const $ = (s) => document.getElementById(s);
const id = new URLSearchParams(location.search).get('id');

const COLORS = ['#FF3B5C', '#FFC233', '#2ECC71', '#3B82F6', '#FFFFFF', '#111111'];
const SIZES = [['S', 0.004], ['M', 0.008], ['L', 0.016]];
const ICON = {
  pen: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M4 20l4-1 11-11-3-3L5 16z"/></svg>',
  marker: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M9 15l-5 5h6l3-3M9 15l7-11 4 4-11 7z"/></svg>',
  arrow: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M5 19L19 5M10 5h9v9"/></svg>',
  box: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="4" y="6" width="16" height="12" rx="2"/></svg>',
  text: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M5 6h14M12 6v13"/></svg>',
  crop: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 2v14a2 2 0 0 0 2 2h14M2 6h14a2 2 0 0 1 2 2v14"/></svg>',
};
const TOOLS = [['pen', 'Pen'], ['marker', 'Highlighter'], ['arrow', 'Arrow'], ['box', 'Box'], ['text', 'Text'], ['crop', 'Crop']];

const S = { item: null, tool: 'pen', color: COLORS[0], size: 1, items: [], cur: null, media: null, video: false, tin: 0, tout: 1, dur: 0, url: '', sel: null, crops: [] };
const ink = $('ink');
const ctx = ink.getContext('2d');

function dress() {
  let u = {};
  try { u = JSON.parse(localStorage.getItem('catkey.ui.now') || 'null') || {}; } catch { /* default look */ }
  const root = $('ed');
  root.className = `ck ${u.dark === false ? 'light' : 'dark'} ${u.skin || 'mochi'}`;
  applyVars(root, u.vars);
}
dress();

function toast(text, ms = 2400) {
  const t = $('toast');
  t.textContent = text;
  t.classList.add('on');
  clearTimeout(toast.t);
  toast.t = setTimeout(() => t.classList.remove('on'), ms);
}
const fmt = (s) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`;

// ---- toolbar
function bar() {
  const tools = $('tools');
  tools.textContent = '';
  for (const [t, label] of TOOLS) {
    if (t === 'crop' && S.video) continue;
    const b = document.createElement('button');
    b.className = 'tool'; b.type = 'button'; b.innerHTML = ICON[t]; b.title = label; b.setAttribute('aria-label', label);
    b.setAttribute('aria-pressed', String(S.tool === t));
    b.onclick = () => { S.tool = t; if (t !== 'crop') cropCancel(); bar(); };
    tools.append(b);
  }
  const colors = $('colors');
  colors.textContent = '';
  for (const c of COLORS) {
    const b = document.createElement('button');
    b.className = 'sw'; b.type = 'button'; b.style.background = c; b.setAttribute('aria-label', `Colour ${c}`);
    b.setAttribute('aria-pressed', String(S.color === c));
    b.onclick = () => { S.color = c; bar(); };
    colors.append(b);
  }
  const sizes = $('sizes');
  sizes.textContent = '';
  SIZES.forEach(([l], i) => {
    const b = document.createElement('button');
    b.className = 'sz'; b.type = 'button'; b.textContent = l; b.setAttribute('aria-label', `Size ${l}`);
    b.setAttribute('aria-pressed', String(S.size === i));
    b.onclick = () => { S.size = i; bar(); };
    sizes.append(b);
  });
}

// ---- drawing (in 0–1 coordinates of the picture, so any size works)
const now = () => (S.video ? S.media.currentTime : 0);
const holdSecs = () => Number($('hold').value);
function visible(it, t) {
  if (!S.video) return true;
  return t >= it.t0 - 0.02 && (it.t1 === 0 || t <= it.t1);
}

function drawItem(g, it, w, h) {
  const lw = Math.max(1.5, it.size * Math.max(w, h));
  g.save();
  g.lineCap = 'round'; g.lineJoin = 'round';
  g.strokeStyle = it.color; g.fillStyle = it.color; g.lineWidth = lw;
  const P = it.pts.map(([x, y]) => [x * w, y * h]);
  if (it.tool === 'pen' || it.tool === 'marker') {
    if (it.tool === 'marker') { g.globalAlpha = 0.38; g.lineWidth = lw * 3; }
    g.beginPath();
    P.forEach(([x, y], i) => (i ? g.lineTo(x, y) : g.moveTo(x, y)));
    if (P.length === 1) g.lineTo(P[0][0] + 0.1, P[0][1]);
    g.stroke();
  } else if (it.tool === 'arrow' && P.length > 1) {
    const [a, b] = [P[0], P[P.length - 1]];
    const ang = Math.atan2(b[1] - a[1], b[0] - a[0]);
    const head = lw * 4;
    g.beginPath(); g.moveTo(a[0], a[1]); g.lineTo(b[0], b[1]); g.stroke();
    g.beginPath();
    g.moveTo(b[0], b[1]);
    g.lineTo(b[0] - head * Math.cos(ang - 0.45), b[1] - head * Math.sin(ang - 0.45));
    g.lineTo(b[0] - head * Math.cos(ang + 0.45), b[1] - head * Math.sin(ang + 0.45));
    g.closePath(); g.fill();
  } else if (it.tool === 'box' && P.length > 1) {
    const [a, b] = [P[0], P[P.length - 1]];
    g.beginPath(); g.roundRect(Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.abs(b[0] - a[0]), Math.abs(b[1] - a[1]), lw * 1.5); g.stroke();
  } else if (it.tool === 'text' && it.text) {
    const fs = Math.max(14, lw * 6);
    g.font = `800 ${fs}px Nunito, sans-serif`;
    g.lineWidth = fs / 6; g.strokeStyle = it.color === '#111111' ? '#ffffff' : '#111111';
    g.strokeText(it.text, P[0][0], P[0][1]);
    g.fillText(it.text, P[0][0], P[0][1]);
  }
  g.restore();
}

function paint() {
  const r = ink.getBoundingClientRect();
  const dpr = devicePixelRatio || 1;
  const w = Math.round(r.width * dpr), hh = Math.round(r.height * dpr);
  if (ink.width !== w || ink.height !== hh) { ink.width = w; ink.height = hh; }
  ctx.clearRect(0, 0, w, hh);
  const t = now();
  for (const it of S.items) if (visible(it, t)) drawItem(ctx, it, w, hh);
  if (S.cur) drawItem(ctx, S.cur, w, hh);
  if (S.sel) drawCrop(ctx, S.sel, w, hh);
}

// ---- crop: drag the part to keep, then Crop (or Enter); Esc or Cancel drops it
function norm(sel) {
  const x = Math.min(sel.a[0], sel.b[0]), y = Math.min(sel.a[1], sel.b[1]);
  return { x, y, w: Math.abs(sel.b[0] - sel.a[0]), h: Math.abs(sel.b[1] - sel.a[1]) };
}
function drawCrop(g, sel, w, h) {
  const r = norm(sel);
  const [x, y, cw, ch] = [r.x * w, r.y * h, r.w * w, r.h * h];
  g.save();
  g.fillStyle = 'rgba(0,0,0,.55)';
  g.beginPath(); g.rect(0, 0, w, h); g.rect(x, y, cw, ch); g.fill('evenodd');
  const ac = getComputedStyle($('ed')).getPropertyValue('--ac').trim() || '#ff8cc6';
  g.strokeStyle = ac; g.lineWidth = Math.max(2, (devicePixelRatio || 1) * 1.5); g.strokeRect(x, y, cw, ch);
  // thirds, to frame it
  g.globalAlpha = 0.35; g.lineWidth = 1; g.strokeStyle = '#fff';
  g.beginPath();
  for (const k of [1 / 3, 2 / 3]) { g.moveTo(x + cw * k, y); g.lineTo(x + cw * k, y + ch); g.moveTo(x, y + ch * k); g.lineTo(x + cw, y + ch * k); }
  g.stroke();
  // corners
  g.globalAlpha = 1; g.fillStyle = ac;
  const c = Math.max(8, 7 * (devicePixelRatio || 1));
  for (const [px, py] of [[x, y], [x + cw, y], [x, y + ch], [x + cw, y + ch]]) g.fillRect(px - c / 2, py - c / 2, c, c);
  g.restore();
}
function cropBar() {
  const b = $('cropbar');
  const on = !!(S.sel && !S.sel.drag && norm(S.sel).w > 0.01 && norm(S.sel).h > 0.01);
  b.hidden = !on;
  if (!on) return;
  const r = norm(S.sel);
  const m = $('media').getBoundingClientRect();
  const st = $('stage').getBoundingClientRect();
  const px = m.left - st.left + (r.x + r.w / 2) * m.width;
  let py = m.top - st.top + (r.y + r.h) * m.height + 10;
  if (py > st.height - 48) py = m.top - st.top + r.y * m.height - 46;
  b.style.left = `${Math.max(90, Math.min(st.width - 90, px))}px`;
  b.style.top = `${Math.max(8, py)}px`;
  $('cropsize').textContent = `${Math.round(r.w * S.media.naturalWidth)} × ${Math.round(r.h * S.media.naturalHeight)}`;
}
function cropCancel() { S.sel = null; cropBar(); }
async function cropApply() {
  if (!S.sel) return;
  const r = norm(S.sel);
  const img = S.media;
  const W = img.naturalWidth, H = img.naturalHeight;
  const sx = Math.round(r.x * W), sy = Math.round(r.y * H), sw = Math.max(1, Math.round(r.w * W)), sh = Math.max(1, Math.round(r.h * H));
  const c = document.createElement('canvas');
  c.width = sw; c.height = sh;
  c.getContext('2d').drawImage(img, sx, sy, sw, sh, 0, 0, sw, sh);
  const blob = await new Promise((ok) => c.toBlob(ok, 'image/png'));
  // Undo puts it back: the picture, its size and the drawings as they were.
  S.crops.push({ url: S.url, w: S.item.w, h: S.item.h, items: S.items.map((it) => ({ ...it, pts: it.pts.map((p) => [...p]) })), count: S.items.length });
  // The drawings move with the picture (their places are fractions of it).
  S.items = S.items.map((it) => ({ ...it, size: it.size * Math.max(W, H) / Math.max(sw, sh), pts: it.pts.map(([x, y]) => [(x - r.x) / r.w, (y - r.y) / r.h]) }));
  S.url = URL.createObjectURL(blob);
  S.item = { ...S.item, w: sw, h: sh };
  S.sel = null;
  await new Promise((ok) => { img.addEventListener('load', ok, { once: true }); img.src = S.url; });
  fit();
  cropBar();
  S.tool = 'pen';
  bar();
  toast(`Cropped to ${sw} × ${sh}. Undo puts it back.`);
}
async function cropUndo() {
  const last = S.crops.pop();
  if (!last) return false;
  S.url = last.url;
  S.item = { ...S.item, w: last.w, h: last.h };
  S.items = last.items;
  await new Promise((ok) => { S.media.addEventListener('load', ok, { once: true }); S.media.src = last.url; });
  fit();
  return true;
}
// Undo: the last drawing, or the last crop when nothing was drawn since.
async function undo() {
  const last = S.crops[S.crops.length - 1];
  if (last && S.items.length <= last.count) { await cropUndo(); return; }
  S.items.pop();
}
function loop() {
  paint();
  if (S.video) {
    const v = S.media;
    if (!v.paused && v.currentTime >= S.tout * S.dur) { v.pause(); v.currentTime = S.tin * S.dur; }
    $('time').textContent = `${fmt(v.currentTime)} / ${fmt(S.dur)}`;
    if (!seeking) $('seek').value = String(Math.round((v.currentTime / (S.dur || 1)) * 1000));
    $('play').textContent = v.paused ? 'Play' : 'Pause';
  }
  requestAnimationFrame(loop);
}

const pos = (e) => {
  const r = ink.getBoundingClientRect();
  return [Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)), Math.min(1, Math.max(0, (e.clientY - r.top) / r.height))];
};
ink.addEventListener('pointerdown', (e) => {
  ink.setPointerCapture(e.pointerId);
  if (S.tool === 'crop' && !S.video) { const p = pos(e); S.sel = { a: p, b: p, drag: true }; cropBar(); return; }
  const t = now();
  const hold = holdSecs();
  const base = { tool: S.tool, color: S.color, size: SIZES[S.size][1], pts: [pos(e)], t0: t, t1: S.video && hold ? t + hold : 0 };
  if (S.tool === 'text') {
    // A little box right where you clicked: Enter keeps the words, Esc drops them.
    const r = ink.getBoundingClientRect();
    const box = document.createElement('input');
    box.className = 'field';
    box.placeholder = 'Type, then Enter';
    Object.assign(box.style, { position: 'absolute', left: `${e.clientX - r.left}px`, top: `${e.clientY - r.top - 18}px`, width: '220px', zIndex: '2' });
    $('media').append(box);
    const paused = S.video && S.media.paused;
    if (S.video && !paused) S.media.pause();
    setTimeout(() => box.focus(), 0);
    let ended = false;
    const end = (keep) => {
      if (ended) return;
      ended = true;
      if (keep && box.value.trim()) S.items.push({ ...base, text: box.value.trim() });
      box.remove();
      if (S.video && !paused) S.media.play();
    };
    box.onkeydown = (k) => { if (k.key === 'Enter') end(true); if (k.key === 'Escape') end(false); k.stopPropagation(); };
    box.onblur = () => end(true);
    return;
  }
  S.cur = base;
});
ink.addEventListener('pointermove', (e) => { if (S.sel?.drag) { S.sel.b = pos(e); return; } if (S.cur) S.cur.pts.push(pos(e)); });
const finish = () => {
  if (S.sel?.drag) { S.sel.drag = false; const r = norm(S.sel); if (r.w < 0.01 || r.h < 0.01) S.sel = null; cropBar(); return; }
  if (S.cur) { S.items.push(S.cur); S.cur = null; }
};
ink.addEventListener('pointerup', finish);
ink.addEventListener('pointercancel', finish);
$('undo').onclick = () => { undo(); };
$('clear').onclick = () => { S.items = []; };
$('cropgo').onclick = () => cropApply();
$('cropno').onclick = () => cropCancel();
addEventListener('resize', () => cropBar());
addEventListener('keydown', (e) => {
  if (S.sel && e.key === 'Enter') { e.preventDefault(); cropApply(); return; }
  if (S.sel && e.key === 'Escape') { e.preventDefault(); cropCancel(); return; }
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z') { e.preventDefault(); undo(); }
  if (e.key === ' ' && S.video && document.activeElement?.tagName !== 'SELECT') { e.preventDefault(); togglePlay(); }
});

// ---- video controls
let seeking = false;
function togglePlay() {
  const v = S.media;
  if (v.paused) {
    if (v.currentTime < S.tin * S.dur || v.currentTime >= S.tout * S.dur - 0.05) v.currentTime = S.tin * S.dur;
    v.play();
  } else v.pause();
}
function trimUI() {
  $('keep').style.left = `${S.tin * 100}%`;
  $('keep').style.width = `${(S.tout - S.tin) * 100}%`;
  $('tinv').textContent = fmt(S.tin * S.dur);
  $('toutv').textContent = fmt(S.tout * S.dur);
}
function wireVideo() {
  const v = S.media;
  $('bar').hidden = false;
  $('play').onclick = togglePlay;
  const seek = $('seek');
  seek.oninput = () => { seeking = true; v.currentTime = (Number(seek.value) / 1000) * S.dur; };
  seek.onchange = () => { seeking = false; };
  $('tin').oninput = (e) => { S.tin = Math.min(Number(e.target.value) / 1000, S.tout - 0.01); e.target.value = String(Math.round(S.tin * 1000)); v.currentTime = S.tin * S.dur; trimUI(); };
  $('tout').oninput = (e) => { S.tout = Math.max(Number(e.target.value) / 1000, S.tin + 0.01); e.target.value = String(Math.round(S.tout * 1000)); v.currentTime = S.tout * S.dur; trimUI(); };
  trimUI();
}

// ---- size the picture to the window (keeping its shape)
function fit() {
  const st = $('stage').getBoundingClientRect();
  const w = S.item.w || S.media.videoWidth || S.media.naturalWidth || 1280;
  const h = S.item.h || S.media.videoHeight || S.media.naturalHeight || 720;
  const k = Math.min((st.width - 32) / w, (st.height - 32) / h, 1.5);
  const box = $('media');
  box.style.width = `${Math.floor(w * k)}px`;
  box.style.height = `${Math.floor(h * k)}px`;
  S.media.style.width = '100%';
  S.media.style.height = '100%';
}
addEventListener('resize', () => S.media && fit());

// ---- saving
async function saveBlob(blob, ext, w, h, secs) {
  const buf = new Uint8Array(await blob.arrayBuffer());
  return invoke('editor_save', buf, { headers: { 'x-ext': ext, 'x-w': String(w), 'x-h': String(h), 'x-secs': String(secs || 0) } });
}

async function saveImage() {
  const img = S.media;
  const w = img.naturalWidth, h = img.naturalHeight;
  const c = document.createElement('canvas');
  c.width = w; c.height = h;
  const g = c.getContext('2d');
  g.drawImage(img, 0, 0, w, h);
  for (const it of S.items) drawItem(g, it, w, h);
  const blob = await new Promise((r) => c.toBlob(r, 'image/jpeg', 0.92));
  await saveBlob(blob, 'jpg', w, h, 0);
}

async function saveVideo() {
  const v = S.media;
  const w = v.videoWidth, h = v.videoHeight;
  const c = document.createElement('canvas');
  c.width = w; c.height = h;
  const g = c.getContext('2d');
  const mime = ['video/mp4;codecs=avc1', 'video/webm;codecs=vp9', 'video/webm;codecs=vp8', 'video/webm', 'video/mp4'].find((m) => window.MediaRecorder?.isTypeSupported?.(m));
  if (!mime) throw new Error('This computer can’t make videos here.');
  const stream = c.captureStream(30);
  const rec = new MediaRecorder(stream, { mimeType: mime, videoBitsPerSecond: 4_000_000 });
  const chunks = [];
  rec.ondataavailable = (e) => e.data.size && chunks.push(e.data);
  const done = new Promise((r) => { rec.onstop = r; });
  const start = S.tin * S.dur, end = S.tout * S.dur;
  v.pause();
  v.currentTime = start;
  await new Promise((r) => v.addEventListener('seeked', r, { once: true }));
  const muted = v.muted;
  v.muted = true;
  rec.start(250);
  await v.play();
  await new Promise((resolve) => {
    const step = () => {
      g.drawImage(v, 0, 0, w, h);
      const t = v.currentTime;
      for (const it of S.items) if (visible(it, t)) drawItem(g, it, w, h);
      $('busy').textContent = `Saving… ${Math.min(100, Math.round(((t - start) / Math.max(0.1, end - start)) * 100))}%`;
      if (t >= end - 0.03 || v.ended) { v.pause(); resolve(); return; }
      requestAnimationFrame(step);
    };
    step();
  });
  rec.stop();
  await done;
  v.muted = muted;
  const blob = new Blob(chunks, { type: mime.split(';')[0] });
  await saveBlob(blob, mime.startsWith('video/mp4') ? 'mp4' : 'webm', w, h, end - start);
}

$('save').onclick = async () => {
  const busy = $('busy');
  busy.textContent = 'Saving…';
  busy.classList.add('on');
  try {
    if (S.video) await saveVideo(); else await saveImage();
    toast('Saved: the copy is in the basket.');
  } catch (e) {
    toast(`Couldn’t save: ${e?.message || e}`, 4000);
  } finally {
    busy.classList.remove('on');
  }
};
$('close').onclick = () => T?.window.getCurrentWindow().close();

// ---- start
async function start() {
  bar();
  if (!id) { toast('Nothing to edit.'); return; }
  try {
    S.item = await invoke('editor_item', { id });
    if (!S.item) throw new Error('This one can’t be edited.');
    $('title').textContent = S.item.name;
    document.title = `Cat Key · ${S.item.name}`;
    const bytes = await invoke('editor_bytes', { id });
    S.video = S.item.kind === 'video';
    const type = S.video ? (/\.webm$/i.test(S.item.name) ? 'video/webm' : 'video/mp4') : (/\.png$/i.test(S.item.name) ? 'image/png' : 'image/jpeg');
    S.url = URL.createObjectURL(new Blob([bytes], { type }));
    const el = document.createElement(S.video ? 'video' : 'img');
    el.src = S.url;
    if (S.video) { el.playsInline = true; el.preload = 'auto'; }
    $('media').prepend(el);
    S.media = el;
    await new Promise((r, j) => { el.addEventListener(S.video ? 'loadedmetadata' : 'load', r, { once: true }); el.addEventListener('error', () => j(new Error('It couldn’t be opened.')), { once: true }); });
    if (S.video) {
      S.dur = Number.isFinite(el.duration) && el.duration > 0 ? el.duration : (S.item.secs || 1);
      wireVideo();
    }
    fit();
    requestAnimationFrame(loop);
  } catch (e) {
    toast(String(e?.message || e), 5000);
  }
}
start();
