// The Cat Dock: your pinned apps and the open ones in a black-glass bar, with a cat's ears
// and tail. Slide the pointer along it and the icons rise in a wave; click one to open it or
// bring it to the front (it pounces); right-click for more. The song playing and a running
// focus timer sit at the end as little tiles. Rust lists the apps, opens and switches them,
// and clips the window to the bar; this page draws it all in the app's accent colour.

import { autoShape } from './shape.js';
import { sounds, setSoundsEnabled, setSoundParts, setSoundVolume } from './sound.js';

const T = window.__TAURI__;
const MOCK = !T;
const invoke = (cmd, args) => (T ? T.core.invoke(cmd, args) : Promise.resolve(window.__dockMock?.(cmd, args) ?? null));
const listen = (ev, fn) => (T ? T.event.listen(ev, fn) : null);
const $ = (s) => document.querySelector(s);
const dock = $('#dock');
const bar = $('#bar');
const appsEl = $('#apps');
const tilesEl = $('#tiles');
const tip = $('#tip');
const menu = $('#menu');

const S = { settings: { on: true, edge: 'bottom', magnify: true, hide: 'maximized', running: true, tiles: true, pinned: [] }, apps: [], tucked: false,
  hover: false, media: null, timer: null, calm: false, icons: new Map() };

const ICON = {
  play: '<svg viewBox="0 0 24 24"><path d="M8 5.5v13l10.5-6.5z"/></svg>',
  pause: '<svg viewBox="0 0 24 24"><path d="M7 5h3.5v14H7zM13.5 5H17v14h-3.5z"/></svg>',
  pin: '<svg viewBox="0 0 24 24"><path d="M9 4h6l-1 6 4 3v2H6v-2l4-3z"/><path d="M12 15v6"/></svg>',
  unpin: '<svg viewBox="0 0 24 24"><path d="M9 4h6l-1 6 4 3v2H6v-2l4-3z"/><path d="M12 15v6M4 4l16 16"/></svg>',
  plus: '<svg viewBox="0 0 24 24"><path d="M12 5v14M5 12h14"/></svg>',
  x: '<svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6 6 18"/></svg>',
  gear: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="3"/><path d="M12 2v3M12 19v3M4.2 4.2l2.1 2.1M17.7 17.7l2.1 2.1M2 12h3M19 12h3M4.2 19.8l2.1-2.1M17.7 6.3l2.1-2.1"/></svg>',
};

function h(tag, props, ...kids) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(props || {})) {
    if (v == null || v === false) continue;
    if (k === 'class') el.className = v;
    else if (k === 'text') el.textContent = v;
    else if (k === 'html') el.innerHTML = v;
    else if (k.startsWith('on') && typeof v === 'function') el.addEventListener(k.slice(2).toLowerCase(), v);
    else if (k === 'style' && typeof v === 'object') Object.assign(el.style, v);
    else el.setAttribute(k, v === true ? '' : String(v));
  }
  for (const kid of kids.flat(Infinity)) if (kid != null && kid !== false) el.append(kid instanceof Node ? kid : document.createTextNode(String(kid)));
  return el;
}

// ------------------------------------------------------------------ the app's colours and sounds

function dress() {
  let u = {};
  try { u = JSON.parse(localStorage.getItem('catkey.ui.now') || 'null') || {}; } catch { /* default colours */ }
  const v = u.vars || {};
  for (const k of ['--ac', '--act', '--acs', '--glow']) if (v[k]) document.documentElement.style.setProperty(k, v[k]);
  S.calm = !!u.calm;
  document.documentElement.classList.toggle('calm', S.calm);
  // The black look (the default) makes the dock solid black, like the island; other looks get glass.
  const black = (u.surface || 'black') === 'black';
  document.documentElement.classList.toggle('solid', black);
  setSoundsEnabled(u.sounds !== false);
  setSoundParts(u.soundParts || {});
  setSoundVolume(u.soundVolume ?? 25);
}
dress();
window.addEventListener('storage', (e) => { if (!e.key || e.key === 'catkey.ui.now') dress(); });

// The window is clipped to the bar (and its ears, tail, name bubble and menu).
const shape = autoShape([['#bar', 0], ['.app', 0], ['.ear', 0], ['.tail', 2], ['#tip.on', 2], ['#menu', 0], ['.tucked #catch', 0]]);

// ------------------------------------------------------------------ drawing the apps

const vertical = () => S.settings.edge === 'left' || S.settings.edge === 'right';

function iconFor(a) {
  const key = a.path ? a.path.toLowerCase() : `w:${a.windows[0] || ''}`;
  if (S.icons.has(key)) return S.icons.get(key);
  S.icons.set(key, null);
  invoke('appdock_icon', { path: a.path || '', window: a.windows[0] || null }).then((url) => {
    if (!url) return;
    S.icons.set(key, url);
    const el = appsEl.querySelector(`[data-key="${CSS.escape(a.key)}"]`);
    if (el) { const img = el.querySelector('img, .ph'); img.replaceWith(h('img', { src: url, alt: '' })); }
  }).catch(() => {});
  return null;
}

/** The dock's edge, and whether it's tucked away or being pointed at. */
function paintState() {
  dock.className = `dock ${['left', 'right'].includes(S.settings.edge) ? S.settings.edge : 'bottom'}${S.tucked && !S.hover ? ' tucked' : ''}${S.hover ? ' hover' : ''}`;
  shape.now(900);
}

function render() {
  paintState();
  appsEl.textContent = '';
  let sepDone = false;
  for (const a of S.apps) {
    if (!a.pinned && !sepDone && S.apps.some((x) => x.pinned)) {
      appsEl.append(h('span', { class: 'sep', 'aria-hidden': 'true' }, h('i'), h('i'), h('i')));
      sepDone = true;
    }
    const url = iconFor(a);
    const el = h('button', { class: `app${a.windows.length ? ' open' : ''}${a.front ? ' front' : ''}`, type: 'button', 'data-key': a.key, 'aria-label': a.name,
      onclick: (e) => click(a, e.currentTarget), oncontextmenu: (e) => { e.preventDefault(); openMenu(a, e.currentTarget); },
      onpointerenter: (e) => showTip(a.name, e.currentTarget), onpointerleave: hideTip },
      url ? h('img', { src: url, alt: '' }) : h('span', { class: 'ph', text: (a.name || '?').trim().charAt(0).toUpperCase() }),
      a.windows.length ? h('span', { class: 'run' }) : null);
    if (a.pinned) dragToReorder(el, a);
    // Keep its place in the wave across redraws.
    const s0 = wave.cur.get(a.key);
    if (s0) el.style.setProperty('--s', s0.toFixed(3));
    appsEl.append(el);
  }
  renderTiles();
  kickWave();
}

// ------------------------------------------------------------------ the wave

const wave = { x: null, raf: 0, cur: new Map() };
const BASE = 48;
const MAX = 1.72;
const SPREAD = 92;
bar.addEventListener('pointermove', (e) => { wave.x = vertical() ? e.clientY : e.clientX; kickWave(); });
bar.addEventListener('pointerleave', () => { wave.x = null; kickWave(); });
function kickWave() { if (!wave.raf) wave.raf = requestAnimationFrame(stepWave); }
function stepWave() {
  wave.raf = 0;
  const els = [...appsEl.querySelectorAll('.app')];
  const magnify = S.settings.magnify !== false && !S.calm;
  let moving = false;
  for (const el of els) {
    const r = el.getBoundingClientRect();
    const c = vertical() ? r.top + r.height / 2 : r.left + r.width / 2;
    let goal = 1;
    if (magnify && wave.x != null) {
      const d = wave.x - c;
      goal = 1 + (MAX - 1) * Math.exp(-(d * d) / (2 * SPREAD * SPREAD / 2.2));
    }
    const key = el.dataset.key;
    const now = wave.cur.get(key) ?? 1;
    const next = now + (goal - now) * 0.28;
    const done = Math.abs(goal - next) < 0.004;
    const v = done ? goal : next;
    wave.cur.set(key, v);
    el.style.setProperty('--s', v.toFixed(3));
    if (!done) moving = true;
  }
  if (moving) wave.raf = requestAnimationFrame(stepWave);
  shape.now(250);
  if (tip.classList.contains('on') && tip._el) placeTip(tip._el);
}

// ------------------------------------------------------------------ names, clicks, the menu

function placeTip(el) {
  const r = el.getBoundingClientRect();
  const t = tip.getBoundingClientRect();
  if (S.settings.edge === 'left') { tip.style.left = `${r.right + 12}px`; tip.style.top = `${r.top + r.height / 2 - t.height / 2}px`; }
  else if (S.settings.edge === 'right') { tip.style.left = `${r.left - t.width - 12}px`; tip.style.top = `${r.top + r.height / 2 - t.height / 2}px`; }
  else { tip.style.left = `${Math.max(4, r.left + r.width / 2 - t.width / 2)}px`; tip.style.top = `${r.top - t.height - 12}px`; }
}
function showTip(text, el) {
  if (!menu.hidden || drag.on) return;
  tip.textContent = text;
  tip._el = el;
  tip.classList.add('on');
  placeTip(el);
  shape.now(400);
}
function hideTip() { tip.classList.remove('on'); tip._el = null; shape.now(300); }

async function click(a, el) {
  if (drag.moved) return;
  hideTip();
  if (!a.windows.length) {
    el.classList.remove('pounce'); void el.offsetWidth; el.classList.add('pounce');
    sounds.islandTab();
    setTimeout(() => el.classList.remove('pounce'), 2000);
  }
  try { await invoke('appdock_click', { key: a.key }); } catch (e) { showTip(String(e).slice(0, 60), el); setTimeout(hideTip, 2200); }
}

function openMenu(a, el) {
  hideTip();
  menu.textContent = '';
  const item = (ic, text, fn) => h('button', { type: 'button', role: 'menuitem', html: `${ICON[ic]}<span>${text}</span>`, onclick: () => { closeMenu(); fn(); } });
  menu.append(h('div', { class: 'hd', text: a.name }));
  if (a.path) {
    menu.append(a.pinned ? item('unpin', 'Remove from the Cat Dock', () => invoke('appdock_pin', { path: a.path, name: a.name, pin: false }))
      : item('pin', 'Keep in the Cat Dock', () => invoke('appdock_pin', { path: a.path, name: a.name, pin: true })));
    menu.append(item('plus', 'Open a new window', () => invoke('appdock_new', { path: a.path }).catch(() => {})));
  }
  if (a.windows.length) menu.append(item('x', a.windows.length > 1 ? `Close ${a.windows.length} windows` : 'Close', () => invoke('appdock_close', { key: a.key })));
  menu.append(h('hr'), item('gear', 'Cat Dock settings', () => invoke('appdock_open_settings')));
  menu.hidden = false;
  const r = el.getBoundingClientRect();
  const m = menu.getBoundingClientRect();
  if (S.settings.edge === 'left') { menu.style.left = `${r.right + 10}px`; menu.style.top = `${Math.max(6, Math.min(innerHeight - m.height - 6, r.top))}px`; }
  else if (S.settings.edge === 'right') { menu.style.left = `${r.left - m.width - 10}px`; menu.style.top = `${Math.max(6, Math.min(innerHeight - m.height - 6, r.top))}px`; }
  else { menu.style.left = `${Math.max(6, Math.min(innerWidth - m.width - 6, r.left + r.width / 2 - m.width / 2))}px`; menu.style.top = `${Math.max(4, r.top - m.height - 10)}px`; }
  shape.now(500);
}
function closeMenu() { menu.hidden = true; shape.now(400); }
document.addEventListener('pointerdown', (e) => { if (!menu.hidden && !menu.contains(e.target)) closeMenu(); });
bar.addEventListener('contextmenu', (e) => { if (e.target === bar || e.target === appsEl) { e.preventDefault(); openMenu({ name: 'Cat Dock', windows: [], path: '' }, bar); } });
document.addEventListener('keydown', (e) => { if (e.key === 'Escape') closeMenu(); });

// ------------------------------------------------------------------ dragging pinned apps into a new order

const drag = { on: false, moved: false };
function dragToReorder(el, a) {
  el.addEventListener('pointerdown', (e) => {
    if (e.button !== 0) return;
    const start = vertical() ? e.clientY : e.clientX;
    drag.moved = false;
    const move = (ev) => {
      const p = vertical() ? ev.clientY : ev.clientX;
      if (!drag.on && Math.abs(p - start) < 8) return;
      drag.on = true; drag.moved = true;
      el.classList.add('dragging');
      hideTip();
      const pins = [...appsEl.querySelectorAll('.app')].filter((x) => S.apps.find((y) => y.key === x.dataset.key)?.pinned);
      const at = pins.findIndex((x) => { const r = x.getBoundingClientRect(); return p < (vertical() ? r.top + r.height / 2 : r.left + r.width / 2); });
      const target = at === -1 ? pins[pins.length - 1] : pins[at];
      if (target && target !== el) (at === -1 ? target.after(el) : target.before(el));
    };
    const up = () => {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
      el.classList.remove('dragging');
      if (drag.on) {
        const order = [...appsEl.querySelectorAll('.app')].map((x) => x.dataset.key);
        const pinnedOrder = order.filter((k) => S.apps.find((y) => y.key === k)?.pinned);
        invoke('appdock_pin', { path: a.path, name: a.name, pin: true, at: pinnedOrder.indexOf(a.key) }).catch(() => {});
      }
      drag.on = false;
      setTimeout(() => { drag.moved = false; }, 50);
    };
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
  });
}

// ------------------------------------------------------------------ the song and the timer

const fmt = (s) => { s = Math.max(0, Math.round(s || 0)); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`; };
function timerLeft(t = S.timer) {
  if (!t || t.state === 'idle') return 0;
  return t.state === 'running' ? Math.max(0, (t.endsAt - Date.now()) / 1000) : (t.leftMs || 0) / 1000;
}
function renderTiles() {
  tilesEl.textContent = '';
  if (S.settings.tiles === false) return;
  const m = S.media;
  if (m && m.title) {
    tilesEl.append(h('div', { class: 'tile music', title: `${m.title}${m.artist ? ` · ${m.artist}` : ''}` },
      h('span', { class: 'art', style: m.art ? { backgroundImage: `url("${m.art}")` } : {} }),
      h('span', { class: 'txt' }, h('b', { text: m.title }), h('span', { text: m.artist || '' })),
      h('button', { class: 'pp', type: 'button', 'aria-label': m.playing ? 'Pause' : 'Play', html: m.playing ? ICON.pause : ICON.play,
        onclick: () => { S.media = { ...m, playing: !m.playing }; renderTiles(); invoke('media_do', { action: 'toggle' }).catch(() => {}); } })));
  }
  const t = S.timer;
  if (t && t.state !== 'idle') {
    const c = 2 * Math.PI * 13;
    const frac = t.totalMs ? 1 - (timerLeft() * 1000) / t.totalMs : 0;
    tilesEl.append(h('div', { class: 'tile timer', title: t.label || 'Focus timer' },
      h('span', { html: `<svg class="ring" viewBox="0 0 34 34"><circle class="tr" cx="17" cy="17" r="13"/><circle class="dn" cx="17" cy="17" r="13" stroke-dasharray="${c.toFixed(1)}" stroke-dashoffset="${(c * (1 - frac)).toFixed(1)}"/></svg>` }),
      h('span', { class: 'time', text: fmt(timerLeft()) })));
  }
  shape.now(600);
}
setInterval(() => { if (S.timer && S.timer.state === 'running') renderTiles(); }, 1000);

// ------------------------------------------------------------------ tucking away

let tuckTimer = 0;
function setHover(on) {
  clearTimeout(tuckTimer);
  if (on) { S.hover = true; paintState(); return; }
  tuckTimer = setTimeout(() => { if (!menu.hidden) return; S.hover = false; paintState(); }, S.tucked ? 650 : 0);
}
dock.addEventListener('pointerenter', () => setHover(true));
dock.addEventListener('pointerleave', () => { setHover(false); hideTip(); });

// The ears flick now and then.
(function flicks() {
  setTimeout(() => {
    if (!document.hidden && !S.calm) {
      const e = document.querySelector(Math.random() < 0.5 ? '.ear.l' : '.ear.r');
      e.classList.remove('flick'); void e.offsetWidth; e.classList.add('flick');
    }
    flicks();
  }, 4500 + Math.random() * 7000);
})();

// ------------------------------------------------------------------ start

function take(info) {
  if (!info) return;
  if (info.settings) S.settings = { ...S.settings, ...info.settings };
  if (Array.isArray(info.apps)) S.apps = info.apps;
  if (typeof info.tucked === 'boolean') S.tucked = info.tucked;
  if (info.apps || info.settings) render(); else paintState();
}

async function boot() {
  take(await invoke('appdock_info').catch(() => null));
  S.media = await invoke('media_now').catch(() => null);
  const d = await invoke('dock_info').catch(() => null);
  if (d) S.timer = d.timer || null;
  renderTiles();
  listen('ck://appdock', (e) => take(e.payload));
  listen('ck://appdock-settings', (e) => take({ settings: e.payload }));
  listen('ck://media', (e) => { S.media = e.payload || null; renderTiles(); });
  listen('ck://timer', (e) => { S.timer = e.payload || null; renderTiles(); });
}
boot();

if (MOCK) window.__dock = { S, take, render, renderTiles, openMenu, wave, kickWave, setHover };
