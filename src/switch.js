// The app switcher's panel. Rust watches the pointer, lists the windows and places this
// window at the corner; this page shows the list, dressed like the cat you picked, and
// jumps to the one you click (or pick with the keys, when a shortcut opened it).

import { Mascot } from './mascot.js';
import { applyVars } from './theme.js';
const T = window.__TAURI__;
const invoke = (cmd, args) => (T ? T.core.invoke(cmd, args) : (window.__swMock?.(cmd, args) ?? Promise.resolve(null)));
const listen = (ev, fn) => (T ? T.event.listen(ev, fn) : window.__swListen?.(ev, fn));
const $ = (s) => document.querySelector(s);
const root = $('#sw');
const list = $('#list');
const search = $('#search');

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

const PAW = '<svg class="sw-paw" viewBox="0 0 24 24" aria-hidden="true"><ellipse cx="12" cy="16" rx="5" ry="4"/><circle cx="6.5" cy="10.5" r="2.2"/><circle cx="10" cy="7" r="2.2"/><circle cx="14" cy="7" r="2.2"/><circle cx="17.5" cy="10.5" r="2.2"/></svg>';
const X = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18"/></svg>';
const MIN = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 16h12"/></svg>';
const PIN = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 4h6l-1 6 3 3v1H7v-1l3-3z"/><path d="M12 14v6"/></svg>';
const PALETTE = ['#4F6FE0', '#0F8A7A', '#C0500C', '#7C3AED', '#C0266D', '#0A6CA8', '#4D7C0F', '#A85B07'];
const colorFor = (s) => {
  let n = 0;
  for (const c of s) n = (n * 31 + c.charCodeAt(0)) >>> 0;
  return PALETTE[n % PALETTE.length];
};

const S = { gen: 0, how: 'spot', at: 'top-left', items: [], icons: {}, platform: 'windows', sel: -1, q: '', shown: [] };

// ------------------------------------------------------------------ the cat, dressed like the app

const cat = new Mascot($('#cat'), { size: 46, track: true });
function readUi() {
  try { return JSON.parse(localStorage.getItem('catkey.ui.now') || 'null') || {}; } catch { return {}; }
}
function applyUi() {
  const u = readUi();
  root.classList.toggle('dark', u.dark !== false);
  root.classList.toggle('light', u.dark === false);
  for (const s of ['mochi', 'kuro', 'tora', 'sora']) root.classList.toggle(s, (u.skin || 'mochi') === s);
  applyVars(root, u.vars);
  cat.setLook(u.look || { skin: 'mochi', gear: [] });
  cat.setName(u.name || 'Mochi');
}
window.addEventListener('storage', (e) => { if (e.key === 'catkey.ui.now') applyUi(); });
// The app also says so straight away when your cat or its colour changes (a window that's
// hidden can miss the storage event), and a window that comes up checks again.
window.__TAURI__?.event.listen('ck://look', () => applyUi());
applyUi();

// ------------------------------------------------------------------ what each row says

const plain = (s) => (s || '').replace(/[​-‏⁠﻿]/g, '').trim();
/** "Inbox - Outlook" next to the app's own name is just "Inbox". */
function shortTitle(title, app) {
  const t = plain(title);
  const a = plain(app);
  if (!a || t.toLowerCase() === a.toLowerCase()) return t;
  for (const sep of [' - ', ' — ', ' – ', ' | ']) {
    const tail = sep + a;
    if (t.toLowerCase().endsWith(tail.toLowerCase())) {
      const rest = t.slice(0, t.length - tail.length).trim();
      if (rest) return rest;
    }
  }
  return t;
}
const iconKey = (it) => (it.path ? it.path.toLowerCase() : `w:${it.id}`);
const isMac = () => S.platform === 'mac';

function lines(it) {
  const app = plain(it.app) || 'Window';
  if (it.closed) return { main: app, sub: 'Pinned · not open' };
  const title = shortTitle(it.title, app);
  const main = title && title.toLowerCase() !== app.toLowerCase() ? title : app;
  const bits = [];
  if (main !== app) bits.push(app);
  if (!it.front) bits.push(it.min ? (isMac() ? 'not on screen' : 'minimised') : 'open');
  if (it.pinned) bits.push('pinned');
  return { main, sub: bits.join(' · ') };
}

function iconEl(it) {
  const url = S.icons[iconKey(it)];
  if (url) return h('img', { class: 'sw-ico', src: url, alt: '' });
  const name = plain(it.app) || plain(it.title) || '?';
  return h('span', { class: 'sw-ico letter', 'data-key': iconKey(it), style: { background: colorFor(name.toLowerCase()) }, text: name[0].toUpperCase() });
}

function matches(it, q) {
  if (!q) return true;
  const hay = `${plain(it.title)} ${plain(it.app)}`.toLowerCase();
  return q.toLowerCase().split(/\s+/).filter(Boolean).every((w) => hay.includes(w));
}

function marked(text, q) {
  const words = q.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return [text];
  const low = text.toLowerCase();
  const out = [];
  let i = 0;
  while (i < text.length) {
    let hit = null;
    for (const w of words) if (low.startsWith(w, i) && (!hit || w.length > hit.length)) hit = w;
    if (hit) { out.push(h('mark', { text: text.slice(i, i + hit.length) })); i += hit.length; } else {
      let j = i + 1;
      while (j < text.length && !words.some((w) => low.startsWith(w, j))) j++;
      out.push(text.slice(i, j));
      i = j;
    }
  }
  return out;
}

// ------------------------------------------------------------------ numbers

// Every app gets a number the first time it shows up here (1, 2, 3… in the order you opened
// them, then the pinned ones), and keeps it while it's open or pinned, whatever comes to the
// front meanwhile. Press it while the switcher is open and you're there. A number frees up
// when its app is gone, and the next new app takes the lowest free one. 0 is 10.
const NUM_KEY = 'catkey.switch.numbers';
const appKey = (it) => String(it.path || it.app || it.title || '').toLowerCase();
function numbers(items) {
  let map = {};
  try { map = JSON.parse(localStorage.getItem(NUM_KEY) || '{}') || {}; } catch { map = {}; }
  const here = new Set(items.map(appKey));
  for (const k of Object.keys(map)) if (!here.has(k)) delete map[k];
  const used = new Set(Object.values(map));
  // The open ones first, the longest-open first (the list has the latest on top), then pinned.
  const order = [...items.filter((it) => !it.closed).reverse(), ...items.filter((it) => it.closed)];
  for (const it of order) {
    const k = appKey(it);
    if (!k || map[k]) continue;
    let n = 1;
    while (used.has(n)) n++;
    if (n > 10) break;
    map[k] = n;
    used.add(n);
  }
  try { localStorage.setItem(NUM_KEY, JSON.stringify(map)); } catch { /* fine */ }
  return map;
}
const numOf = (it) => S.nums?.[appKey(it)] || 0;
const numText = (n) => (n === 10 ? '0' : String(n));
function jumpNumber(n) {
  const it = S.items.find((x) => numOf(x) === n);
  if (it) jump(it);
}

// ------------------------------------------------------------------ drawing

function render() {
  const keys = S.how === 'keys';
  root.dataset.how = keys ? 'keys' : 'spot';
  $('#search-wrap').hidden = !keys;
  $('#title').textContent = isMac() ? 'Your apps' : 'Your windows';
  $('#acts').hidden = isMac();
  S.nums = numbers(S.items);
  const shown = S.items.filter((it) => matches(it, S.q));
  S.shown = shown;
  $('#count').textContent = String(shown.filter((it) => !it.closed).length);
  $('#count').title = 'Open windows';
  $('#sub').textContent = keys
    ? (S.q ? `${shown.length} found` : 'Pick one, or type to find it')
    : (isMac() ? 'Click one to bring it to the front' : 'Click one to jump to it');
  if (S.sel >= shown.length) S.sel = shown.length - 1;
  list.textContent = '';
  if (!shown.length) {
    list.append(h('div', { class: 'sw-empty' },
      h('b', { text: S.q ? 'Nothing by that name' : (isMac() ? 'No other apps open' : 'No other windows open') }),
      h('span', { text: S.q ? 'Try another word.' : 'Everything is tidy. Purr.' })));
  }
  const tool = (cls, html, label, fn) => h('button', {
    class: `sw-x ${cls}`, type: 'button', html, 'aria-label': label, title: label,
    onclick: (e) => { e.stopPropagation(); fn(); },
  });
  let pinsHead = false;
  shown.forEach((it, i) => {
    const { main, sub } = lines(it);
    if (it.closed && !pinsHead) {
      pinsHead = true;
      list.append(h('div', { class: 'sw-sec', text: 'Pinned, not open' }));
    }
    const row = h('div', {
      class: `sw-row${i === S.sel ? ' sel' : ''}${it.min ? ' min' : ''}${it.closed ? ' closed' : ''}${it.front ? ' front' : ''}`, role: 'option', 'aria-selected': String(i === S.sel),
      'data-id': it.id, style: { '--i': Math.min(i, 10) }, title: plain(it.title) || plain(it.app),
      onclick: () => jump(it), onmouseenter: () => select(i, false),
      onauxclick: (e) => { if (e.button === 1 && it.canClose) { e.preventDefault(); closeIt(it, row); } },
    },
    iconEl(it),
    h('span', { class: 'sw-tx' }, h('b', {}, marked(main, S.q)), sub ? h('small', {}, marked(sub, S.q)) : null),
    it.front ? h('span', { class: 'sw-badge', text: 'In front' }) : null,
    numOf(it) ? h('span', { class: 'sw-key', title: `Press ${numText(numOf(it))} while this is open`, text: numText(numOf(it)) }) : null,
    h('span', { html: PAW, style: { display: 'contents' } }),
    !isMac() && !it.closed && !it.min ? tool('sw-min', MIN, `Minimise ${main}`, () => { row.classList.add('min'); invoke('switch_minimize', { id: it.id }); }) : null,
    !isMac() && it.path ? tool(`sw-pin${it.pinned ? ' on' : ''}`, PIN, it.pinned ? `Unpin ${plain(it.app)} from the taskbar` : `Pin ${plain(it.app)} to the taskbar`,
      () => invoke('switch_pin', { path: it.path, name: plain(it.app) || main, pin: !it.pinned })) : null,
    it.canClose ? tool('sw-close', X, isMac() ? `Quit ${plain(it.app)}` : `Close ${main}`, () => closeIt(it, row)) : null);
    list.append(row);
  });
  const foot = $('#foot');
  foot.textContent = '';
  if (keys) {
    foot.append(h('kbd', { text: '↑' }), h('kbd', { text: '↓' }), ' pick ·', h('kbd', { text: 'Enter' }), ' jump ·', h('kbd', { text: 'Esc' }), ' close');
  } else {
    foot.append(isMac() ? 'Click, or press its number · move away to close' : 'Click, or press its number · minimise, pin or close on the right · move away to close');
  }
}

function select(i, scroll = true) {
  if (i === S.sel) return;
  S.sel = i;
  list.querySelectorAll('.sw-row').forEach((r, n) => {
    r.classList.toggle('sel', n === i);
    r.setAttribute('aria-selected', String(n === i));
  });
  if (scroll) list.querySelectorAll('.sw-row')[i]?.scrollIntoView({ block: 'nearest' });
}

function origin(at) {
  const x = at.includes('left') ? '0%' : at.includes('right') ? '100%' : '50%';
  const y = at.startsWith('top') ? '0%' : at.startsWith('bottom') ? '100%' : at === 'center' ? '30%' : '50%';
  root.style.setProperty('--ox', x);
  root.style.setProperty('--oy', y);
  root.dataset.side = x === '0%' ? 'left' : x === '100%' ? 'right' : 'center';
}

// ------------------------------------------------------------------ open, update, close

function open(p) {
  if (!p) return;
  S.gen = p.gen;
  S.how = p.how;
  S.at = p.at || 'top-left';
  S.items = p.items || [];
  S.icons = { ...S.icons, ...(p.icons || {}) };
  S.platform = p.platform || 'windows';
  S.q = '';
  search.value = '';
  // With the keys, start on the window before this one (like Alt+Tab); with the mouse, on none.
  S.sel = S.how === 'keys' ? Math.max(0, S.items.findIndex((it) => !it.front && !it.closed)) : -1;
  if (S.how === 'keys' && !S.items.length) S.sel = -1;
  origin(S.at);
  root.classList.remove('on', 'off');
  render();
  void root.offsetWidth;
  root.classList.add('on');
  cat.setMood('happy');
  setTimeout(() => cat.setMood('awake'), 900);
  invoke('switch_ready', { gen: p.gen });
  if (S.how === 'keys') setTimeout(() => search.focus(), 30);
}

function update(p) {
  if (!p) return;
  S.items = p.items || [];
  S.icons = { ...S.icons, ...(p.icons || {}) };
  render();
}

function addIcons(map) {
  Object.assign(S.icons, map || {});
  for (const [key, url] of Object.entries(map || {})) {
    list.querySelectorAll(`.sw-ico.letter[data-key="${CSS.escape(key)}"]`).forEach((e) => e.replaceWith(h('img', { class: 'sw-ico', src: url, alt: '' })));
  }
}

function close() {
  root.classList.remove('on');
  root.classList.add('off');
}

function jump(it) {
  if (!it) return;
  close();
  if (it.closed) { invoke('switch_open_pin', { path: it.path }); return; }
  invoke('switch_to', { id: it.id, reopen: !!(isMac() && it.min) });
}

function closeIt(it, row) {
  row?.classList.add('closing');
  invoke('switch_close_window', { id: it.id });
}

// ------------------------------------------------------------------ the keys (opened with a shortcut)

search.addEventListener('input', () => {
  S.q = search.value.trim();
  S.sel = 0;
  render();
});

document.addEventListener('keydown', (e) => {
  if (S.how !== 'keys') return;
  const n = S.shown.length;
  if (e.key === 'Escape') {
    e.preventDefault();
    if (S.q) { search.value = ''; S.q = ''; S.sel = 0; render(); } else { close(); invoke('switch_hide'); }
  } else if (e.key === 'ArrowDown' || (e.key === 'Tab' && !e.shiftKey)) {
    e.preventDefault();
    if (n) select((S.sel + 1) % n);
  } else if (e.key === 'ArrowUp' || (e.key === 'Tab' && e.shiftKey)) {
    e.preventDefault();
    if (n) select((S.sel - 1 + n) % n);
  } else if (e.key === 'Enter') {
    e.preventDefault();
    jump(S.shown[Math.max(0, S.sel)]);
  } else if (/^[0-9]$/.test(e.key) && !S.q) {
    e.preventDefault();
    jumpNumber(e.key === '0' ? 10 : Number(e.key));
  } else if (e.key === 'Delete' && S.shown[S.sel]?.canClose && !S.q) {
    e.preventDefault();
    closeIt(S.shown[S.sel], list.querySelectorAll('.sw-row')[S.sel]);
  }
});

// ------------------------------------------------------------------ from Rust

listen('ck://switch-open', (e) => open(e.payload));
listen('ck://switch-items', (e) => update(e.payload));
listen('ck://switch-icons', (e) => addIcons(e.payload));
listen('ck://switch-close', () => close());
// A number key while the switcher is open under the pointer (Cat Key's keyboard hears it).
listen('ck://switch-number', (e) => jumpNumber(Number(e.payload)));
invoke('switch_state').then((p) => { if (p) { open(p); } });

// Show the desktop, or Cat Finder, from the panel's header (Windows).
for (const [id, what] of [['go-desk', 'desktop'], ['go-finder', 'finder']]) {
  document.getElementById(id)?.addEventListener('click', () => { if (window.__TAURI__) window.__TAURI__.core.invoke('switch_do', { what }).catch(() => {}); });
}
