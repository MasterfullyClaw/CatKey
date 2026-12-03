// Cat Finder: browse your files in black, with cat icons. Click through the path bar, pick
// a place on the left, open with a double-click, and copy, cut, paste, rename, make folders
// and delete (to the Recycle Bin) with the usual keys or a right-click. Rust lists the
// folders and does the work; this page draws everything.

const T = window.__TAURI__;
const MOCK = !T;
const invoke = (cmd, args) => (T ? T.core.invoke(cmd, args) : Promise.resolve().then(() => window.__finderMock?.(cmd, args) ?? null));
const listen = (ev, fn) => (T ? T.event.listen(ev, fn) : null);
const $ = (s, el = document) => el.querySelector(s);
const MAC = /Mac/.test(navigator.platform);

const S = {
  path: '', listing: null, entries: [], shown: [], sel: new Set(), anchor: null, back: [], fwd: [],
  view: localStorage.getItem('finder.view') || 'grid',
  // Newest first, the way you'd want to find what you just saved or recorded.
  sort: (() => { try { return JSON.parse(localStorage.getItem('finder.sort.v2')) || { by: 'modified', desc: true }; } catch { return { by: 'modified', desc: true }; } })(),
  // Folders on top, like File Explorer (the Mac's Finder mixes them in).
  foldersFirst: (localStorage.getItem('finder.foldersFirst') ?? (MAC ? '0' : '1')) === '1',
  pins: (() => { try { return JSON.parse(localStorage.getItem('finder.pins')) || []; } catch { return []; } })(),
  hidden: localStorage.getItem('finder.hidden') === '1', q: '', cut: new Set(), places: [], thumbs: new Map(), icons: new Map(), renaming: null,
  // Review: the pane on the right with what you pick, up close. Open unless you closed it.
  review: localStorage.getItem('finder.review') !== '0', big: new Map(), facts: new Map(), rvKey: '',
};
const NATIVE = MAC ? 'Mac Finder' : 'File Explorer';
const items = $('#items');
const pane = $('#pane');
const menu = $('#menu');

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

// ------------------------------------------------------------------ colours

function dress() {
  let u = {};
  try { u = JSON.parse(localStorage.getItem('catkey.ui.now') || 'null') || {}; } catch { /* defaults */ }
  const v = u.vars || {};
  for (const k of ['--ac', '--act', '--acs', '--glow']) if (v[k]) document.documentElement.style.setProperty(k, v[k]);
}
dress();
window.addEventListener('storage', (e) => { if (!e.key || e.key === 'catkey.ui.now') dress(); });
// The app also says so straight away when your cat or its colour changes (a window that's
// hidden can miss the storage event), and a window that comes up checks again.
window.__TAURI__?.event.listen('ck://look', () => dress());
window.addEventListener('focus', () => dress());
document.addEventListener('visibilitychange', () => { if (!document.hidden) dress(); });

// ------------------------------------------------------------------ cat icons

const KIND = {
  image: ['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'tif', 'tiff', 'heic', 'avif', 'svg', 'ico', 'psd', 'raw', 'cr2', 'nef'],
  video: ['mp4', 'mov', 'mkv', 'avi', 'webm', 'wmv', 'm4v', 'flv', 'mpg', 'mpeg'],
  audio: ['mp3', 'wav', 'flac', 'aac', 'ogg', 'm4a', 'wma', 'opus', 'aiff'],
  pdf: ['pdf'],
  doc: ['doc', 'docx', 'rtf', 'odt', 'pages'],
  sheet: ['xls', 'xlsx', 'csv', 'ods', 'numbers', 'tsv'],
  slides: ['ppt', 'pptx', 'odp', 'key'],
  code: ['js', 'ts', 'jsx', 'tsx', 'py', 'rs', 'go', 'java', 'c', 'cpp', 'h', 'cs', 'html', 'css', 'json', 'xml', 'yml', 'yaml', 'toml', 'sh', 'ps1', 'bat', 'php', 'rb', 'swift', 'kt', 'lua', 'sql', 'mjs'],
  archive: ['zip', 'rar', '7z', 'tar', 'gz', 'bz2', 'xz', 'iso', 'dmg', 'cab'],
  text: ['txt', 'md', 'log', 'ini', 'cfg', 'conf'],
  font: ['ttf', 'otf', 'woff', 'woff2'],
  app: ['exe', 'msi', 'lnk', 'url', 'app', 'appref-ms', 'com', 'scr'],
  model: ['blend', 'fbx', 'obj', 'glb', 'gltf', 'stl', 'c4d', 'max', 'ma', 'mb'],
};
const KIND_OF = Object.fromEntries(Object.entries(KIND).flatMap(([k, exts]) => exts.map((e) => [e, k])));
const TONE = { image: '#5EE3B0', video: '#FF6B8B', audio: '#B79CFF', pdf: '#FF5A5A', doc: '#6EC3FF', sheet: '#5ED27A', slides: '#FF9F5A', code: '#FFD166', archive: '#D2A679', text: '#B4B4BE', font: '#F2A6D6', model: '#7FE0FF', other: 'var(--ac)' };
const NAME = { image: 'Picture', video: 'Video', audio: 'Sound', pdf: 'PDF', doc: 'Document', sheet: 'Spreadsheet', slides: 'Slides', code: 'Code', archive: 'Archive', text: 'Text', font: 'Font', app: 'App', model: '3D model' };
const kindOf = (e) => (e.dir ? 'folder' : KIND_OF[e.ext] || 'other');
const typeName = (e) => (e.dir ? 'Folder' : `${NAME[kindOf(e)] || (e.ext ? `${e.ext.toUpperCase()} file` : 'File')}`);

const PAW = '<g transform="translate(32 41)"><ellipse cx="0" cy="3.2" rx="4.6" ry="3.8"/><circle cx="-5.6" cy="-2.2" r="2"/><circle cx="-2" cy="-6" r="2"/><circle cx="2" cy="-6" r="2"/><circle cx="5.6" cy="-2.2" r="2"/></g>';
const GLYPH = {
  image: '<path d="M21 44l8-9 6 6 4-4 6 7z" fill="#0b0b0e" opacity=".9"/><circle cx="38" cy="30" r="3.2" fill="#0b0b0e" opacity=".9"/>',
  video: '<path d="M28 29v15l12-7.5z" fill="#0b0b0e"/>',
  audio: '<path d="M30 44a3.6 3.6 0 1 1-3.6-3.6M30 44V29l10-2.5v13" fill="none" stroke="#0b0b0e" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/><circle cx="36.4" cy="39.5" r="3.6" fill="#0b0b0e"/>',
  pdf: '<path d="M23 31h18M23 36h18M23 41h11" stroke="#0b0b0e" stroke-width="2.6" stroke-linecap="round"/>',
  doc: '<path d="M23 30h18M23 35h18M23 40h18M23 45h10" stroke="#0b0b0e" stroke-width="2.4" stroke-linecap="round"/>',
  sheet: '<path d="M22 29h20v16H22zM22 34.5h20M22 40h20M29 29v16M35.5 29v16" fill="none" stroke="#0b0b0e" stroke-width="2"/>',
  slides: '<rect x="22" y="29" width="20" height="13" rx="2" fill="none" stroke="#0b0b0e" stroke-width="2.4"/><path d="M32 42v4M27 46h10" stroke="#0b0b0e" stroke-width="2.4" stroke-linecap="round"/>',
  code: '<path d="M27 31l-6 6 6 6M37 31l6 6-6 6M33.5 29l-3 16" fill="none" stroke="#0b0b0e" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/>',
  archive: '<path d="M32 22v4M32 28v4M32 34v4" stroke="#0b0b0e" stroke-width="3"/><rect x="28.5" y="38" width="7" height="8" rx="2" fill="#0b0b0e"/>',
  text: '<path d="M23 31h18M23 36h18M23 41h13" stroke="#0b0b0e" stroke-width="2.4" stroke-linecap="round"/>',
  font: '<text x="32" y="44" text-anchor="middle" font-family="Georgia, serif" font-size="16" font-weight="700" fill="#0b0b0e">Aa</text>',
  model: '<path d="M32 27l9 5v10l-9 5-9-5V32z M23 32l9 5 9-5M32 37v10" fill="none" stroke="#0b0b0e" stroke-width="2.2" stroke-linejoin="round"/>',
  other: `<g fill="#0b0b0e" opacity=".85">${PAW}</g>`,
};
function folderSvg(special) {
  const mark = special ? `<g fill="#0b0b0e" opacity=".28" transform="translate(0 0)">${PAW.replace('translate(32 41)', 'translate(32 40)')}</g>` : `<g fill="#0b0b0e" opacity=".16">${PAW.replace('translate(32 41)', 'translate(32 40)')}</g>`;
  return `<svg viewBox="0 0 64 64" aria-hidden="true"><defs><linearGradient id="fg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" style="stop-color: color-mix(in srgb, var(--ac) 70%, white)"/><stop offset="1" style="stop-color: var(--ac)"/></linearGradient></defs>
    <path d="M6 20a4 4 0 0 1 4-4h3.5l3.2-8.5 4.3 8.5h3l3.2-8.5 4.3 8.5H52a4 4 0 0 1 4 4v28a4 4 0 0 1-4 4H10a4 4 0 0 1-4-4z" style="fill: color-mix(in srgb, var(--ac) 55%, black)"/>
    <path d="M17 11.6l2.3 4.4h-4zM28 11.6l2.3 4.4h-4z" style="fill: color-mix(in srgb, var(--ac) 40%, white)" opacity=".55"/>
    <path d="M5 26a4 4 0 0 1 4-4h46a4 4 0 0 1 4 4v22a5 5 0 0 1-5 5H10a5 5 0 0 1-5-5z" fill="url(#fg)"/>
    <path d="M5 27a4 4 0 0 1 4-4h46a4 4 0 0 1 4 4" fill="none" stroke="#fff" stroke-opacity=".35" stroke-width="1.2"/>${mark}</svg>`;
}
function fileSvg(kind, ext) {
  const tone = TONE[kind] || TONE.other;
  const label = (ext || '').slice(0, 4).toUpperCase();
  return `<svg viewBox="0 0 64 64" aria-hidden="true">
    <path d="M15 5h22l14 14v36a4 4 0 0 1-4 4H15a4 4 0 0 1-4-4V9a4 4 0 0 1 4-4z" fill="#1d1d22" stroke="rgba(255,255,255,.12)" stroke-width="1"/>
    <path d="M37 5l14 14H41a4 4 0 0 1-4-4z" style="fill: ${tone}"/>
    <path d="M40 9.5l6.5 6.5H42a2 2 0 0 1-2-2z" fill="#fff" opacity=".35"/>
    <rect x="17" y="24" width="30" height="26" rx="6" style="fill: ${tone}" opacity=".95"/>
    ${GLYPH[kind] || GLYPH.other}
    ${label ? `<text x="32" y="57.2" text-anchor="middle" font-family="Geist Mono, monospace" font-size="6.4" font-weight="700" letter-spacing=".6" style="fill: ${tone}">${label.replace(/[<>&]/g, '')}</text>` : ''}</svg>`;
}
const PLACE_ICON = {
  home: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 11l8-6.5 8 6.5V20H4z"/><path d="M5.5 7.5L4.5 3.5l3 2M18.5 7.5l1-4-3 2"/><path d="M10 20v-5h4v5"/></svg>',
  desktop: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/></svg>',
  documents: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M7 3h7l5 5v12a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z"/><path d="M14 3v5h5M9 13h6M9 17h6"/></svg>',
  downloads: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v11M7 10l5 5 5-5M5 20h14"/></svg>',
  pictures: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="14" rx="2"/><path d="M3 16l5-5 4 4 3-3 6 6"/><circle cx="16" cy="9.5" r="1.6"/></svg>',
  music: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M9 18V5l11-2v13"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="17.5" cy="16" r="2.5"/></svg>',
  videos: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="6" width="13" height="12" rx="2"/><path d="M16 10l5-3v10l-5-3"/></svg>',
  drive: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="13" width="18" height="7" rx="2"/><path d="M5 13l2.5-8h9L19 13M7 16.5h.01M10.5 16.5h.01"/></svg>',
  usb: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="7" y="9" width="10" height="12" rx="2"/><path d="M9 9V3h6v6M10.5 5.5h.01M13.5 5.5h.01"/></svg>',
  net: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="8" rx="2"/><path d="M12 12v5M5 20h14M12 17v3M7 8h.01"/></svg>',
};
const SLEEPING_CAT = '<svg viewBox="0 0 140 90" aria-hidden="true"><ellipse cx="70" cy="78" rx="52" ry="7" fill="rgba(255,255,255,.05)"/><path d="M28 70c0-22 20-36 44-36 22 0 40 12 40 30 0 6-4 10-10 10H36c-5 0-8-2-8-4z" style="fill: color-mix(in srgb, var(--ac) 30%, #1a1a1f)"/><path d="M36 50l-4-16 13 9M58 41l3-15 8 13" style="fill: color-mix(in srgb, var(--ac) 30%, #1a1a1f)"/><path d="M40 57q4 3 8 0M52 57q4 3 8 0" stroke="var(--act)" stroke-width="2" fill="none" stroke-linecap="round"/><path d="M104 66c14-2 18 10 6 12" stroke="color-mix(in srgb, var(--ac) 30%, #1a1a1f)" stroke-width="7" fill="none" stroke-linecap="round"/><text x="96" y="30" font-family="Geist, sans-serif" font-size="12" font-weight="700" fill="var(--act)" opacity=".8">z</text><text x="106" y="20" font-family="Geist, sans-serif" font-size="9" font-weight="700" fill="var(--act)" opacity=".55">z</text></svg>';

function iconFor(e, big) {
  const box = h('span', { class: 'ico' });
  const k = kindOf(e);
  if (k === 'folder') { box.innerHTML = folderSvg(S.places.some((p) => samePath(p.path, e.path))); return box; }
  if (k === 'app' && !MAC) {
    const key = e.path.toLowerCase();
    const got = S.icons.get(key);
    if (got) { box.append(h('img', { class: 'appi', src: got, alt: '' })); return box; }
    box.innerHTML = fileSvg('other', e.ext);
    if (got === undefined) {
      S.icons.set(key, null);
      invoke('appdock_icon', { path: e.path, window: null }).then((url) => {
        if (!url) return;
        S.icons.set(key, url);
        for (const b of items.querySelectorAll(`[data-path="${CSS.escape(e.path)}"] .ico`)) { b.textContent = ''; b.append(h('img', { class: 'appi', src: url, alt: '' })); }
      }).catch(() => {});
    }
    return box;
  }
  box.innerHTML = fileSvg(k, e.ext);
  if (big && (k === 'image' || k === 'video' || k === 'pdf')) {
    const t = S.thumbs.get(e.path);
    if (t) { box.textContent = ''; box.append(h('img', { src: t, alt: '' })); } else if (t === undefined) { box.dataset.thumb = e.path; thumbs.observe(box); }
  }
  return box;
}
const thumbs = new IntersectionObserver((list) => {
  for (const it of list) {
    if (!it.isIntersecting) continue;
    const box = it.target;
    thumbs.unobserve(box);
    const path = box.dataset.thumb;
    if (!path || S.thumbs.has(path)) continue;
    S.thumbs.set(path, null);
    invoke('finder_thumb', { path, size: 128 }).then((url) => {
      if (!url) return;
      S.thumbs.set(path, url);
      for (const b of items.querySelectorAll(`[data-path="${CSS.escape(path)}"] .ico`)) { b.textContent = ''; b.append(h('img', { src: url, alt: '' })); }
    }).catch(() => {});
  }
}, { root: pane, rootMargin: '200px' });

// ------------------------------------------------------------------ helpers

const sepChar = () => (MAC ? '/' : '\\');
const samePath = (a, b) => (a || '').replace(/[\\/]+$/, '').toLowerCase() === (b || '').replace(/[\\/]+$/, '').toLowerCase();
function size(n) {
  if (n < 1024) return `${n} B`;
  const u = ['KB', 'MB', 'GB', 'TB'];
  let i = -1;
  do { n /= 1024; i++; } while (n >= 1024 && i < u.length - 1);
  return `${n >= 100 ? n.toFixed(0) : n.toFixed(1)} ${u[i]}`;
}
const when = (s) => (s ? new Date(s * 1000).toLocaleString([], { day: 'numeric', month: 'short', year: 'numeric', hour: 'numeric', minute: '2-digit' }) : '');
let toastT = 0;
function toast(text) {
  const t = $('#toast');
  t.textContent = text;
  t.hidden = false;
  t.style.animation = 'none'; void t.offsetWidth; t.style.animation = '';
  clearTimeout(toastT);
  toastT = setTimeout(() => { t.hidden = true; }, 2600);
}

// ------------------------------------------------------------------ going places

async function go(path, { push = true, keepSel = false } = {}) {
  let l;
  try { l = await invoke('finder_list', { path }); } catch (e) { toast(String(e)); return false; }
  if (!l) return false;
  if (push && S.path && !samePath(S.path, l.path)) { S.back.push(S.path); S.fwd = []; }
  const moved = !samePath(S.path, l.path);
  S.path = l.path;
  S.listing = l;
  S.entries = l.entries;
  if (moved) { S.sel.clear(); S.anchor = null; S.q = ''; $('#find').value = ''; pane.scrollTop = 0; }
  else if (!keepSel) { const have = new Set(l.entries.map((e) => e.path)); for (const p of [...S.sel]) if (!have.has(p)) S.sel.delete(p); }
  // Sent to a file (a recording, say): its folder, with the file picked and in view.
  if (l.select) { S.sel = new Set([l.select]); S.anchor = l.select; }
  render();
  if (l.select) items.querySelector(`.it[data-path="${CSS.escape(l.select)}"]`)?.scrollIntoView({ block: 'center' });
  return true;
}
const refresh = () => (S.path ? go(S.path, { push: false, keepSel: true }) : null);

const SORTS = [
  ['name', 'Name', 'A to Z', 'Z to A'],
  ['modified', 'Date modified', 'Oldest first', 'Newest first'],
  ['created', 'Date created', 'Oldest first', 'Newest first'],
  ['type', 'Type', 'A to Z', 'Z to A'],
  ['size', 'Size', 'Smallest first', 'Largest first'],
];
const sortInfo = (by) => SORTS.find((x) => x[0] === by) || SORTS[1];
// Dates and sizes start with the newest or biggest; names and types from A.
const startsDesc = (by) => by === 'modified' || by === 'created' || by === 'size';
function setSort(by, desc) {
  S.sort = { by, desc: desc ?? (S.sort.by === by ? !S.sort.desc : startsDesc(by)) };
  localStorage.setItem('finder.sort.v2', JSON.stringify(S.sort));
  render();
}

function sorted() {
  const { by, desc } = S.sort;
  const q = S.q.trim().toLowerCase();
  const list = S.entries.filter((e) => (S.hidden || !e.hidden) && (!q || e.name.toLowerCase().includes(q)));
  const key = (e) => (by === 'size' ? e.size : by === 'modified' ? e.modified : by === 'created' ? (e.created || e.modified) : by === 'type' ? typeName(e).toLowerCase() + e.name.toLowerCase() : e.name.toLowerCase());
  list.sort((a, b) => {
    if (S.foldersFirst && a.dir !== b.dir) return a.dir ? -1 : 1;
    const x = key(a), y = key(b);
    let c = typeof x === 'number' ? x - y : x.localeCompare(y, undefined, { numeric: true });
    if (!c) c = a.name.toLowerCase().localeCompare(b.name.toLowerCase(), undefined, { numeric: true });
    return desc ? -c : c;
  });
  return list;
}

// ------------------------------------------------------------------ drawing

function render() {
  renderCrumbs();
  renderSide();
  S.shown = sorted();
  items.className = `items ${S.view}`;
  $('#cols').hidden = S.view !== 'list';
  const dateCol = $('#col-date');
  dateCol.dataset.sort = S.sort.by === 'created' ? 'created' : 'modified';
  dateCol.textContent = S.sort.by === 'created' ? 'Date created' : 'Date modified';
  for (const b of document.querySelectorAll('#cols button')) { b.classList.toggle('on', b.dataset.sort === S.sort.by); b.classList.toggle('desc', S.sort.desc); }
  const [, byName, up, down] = sortInfo(S.sort.by);
  $('#c-sort-l').textContent = `${byName} · ${S.sort.desc ? down : up}`;
  $('#v-grid').classList.toggle('on', S.view === 'grid');
  $('#v-list').classList.toggle('on', S.view === 'list');
  items.textContent = '';
  if (!S.shown.length) {
    items.className = 'items';
    items.append(h('div', { class: 'empty', html: `${SLEEPING_CAT}<b>${S.q ? 'Nothing here by that name' : 'This folder is empty'}</b><span>${S.q ? 'Try another word.' : 'The cat is napping in it. Paste something, or make a new folder.'}</span>` }));
  }
  const frag = document.createDocumentFragment();
  for (const e of S.shown) frag.append(itemEl(e));
  items.append(frag);
  status();
  updateCmd();
  $('#back').disabled = !S.back.length;
  $('#fwd').disabled = !S.fwd.length;
  $('#up').disabled = !S.listing?.parent;
  document.title = `${S.path.split(/[\\/]/).filter(Boolean).pop() || S.path} · Cat Finder`;
}

function itemEl(e) {
  const big = S.view === 'grid';
  const el = h('div', { class: `it${S.sel.has(e.path) ? ' sel' : ''}${S.cut.has(e.path) ? ' cut' : ''}`, role: 'option', 'aria-selected': String(S.sel.has(e.path)), 'data-path': e.path, draggable: 'true', title: big ? `${e.name}\n${typeName(e)}${e.dir ? '' : ` · ${size(e.size)}`}\n${when(e.modified)}` : null });
  const name = h('span', { class: `nm${e.hidden ? ' hid' : ''}`, text: e.name });
  if (big) el.append(iconFor(e, true), name);
  else el.append(h('span', { class: 'nmc' }, iconFor(e, false), name), h('span', { class: 'c', text: when(S.sort.by === 'created' ? e.created || e.modified : e.modified) }), h('span', { class: 'c', text: typeName(e) }), h('span', { class: 'c r', text: e.dir ? '' : size(e.size) }));
  el._e = e;
  return el;
}

function renderCrumbs() {
  const c = $('#crumbs');
  if (c.classList.contains('editing')) return;
  c.textContent = '';
  c.append(h('span', { class: 'paw', 'aria-hidden': 'true' }));
  const parts = S.path.split(/[\\/]/).filter(Boolean);
  let acc = MAC ? '' : '';
  parts.forEach((p, i) => {
    acc = MAC ? `${acc}/${p}` : i === 0 ? `${p}\\` : `${acc.replace(/\\$/, '')}\\${p}`;
    const target = acc;
    if (i) c.append(h('span', { class: 'sep', html: '<svg class="i" viewBox="0 0 24 24"><path d="M9 6l6 6-6 6"/></svg>' }));
    c.append(h('button', { type: 'button', text: i === 0 && !MAC ? p : p, onclick: (ev) => { ev.stopPropagation(); go(target); } }));
  });
}
$('#crumbs').addEventListener('click', (e) => { if (e.target === e.currentTarget || e.target.classList.contains('paw')) editPath(); });
function editPath() {
  const c = $('#crumbs');
  c.classList.add('editing');
  c.textContent = '';
  const input = h('input', { value: S.path, 'aria-label': 'Folder path', spellcheck: 'false' });
  const done = (goTo) => { c.classList.remove('editing'); if (goTo && input.value.trim()) go(input.value.trim()); else renderCrumbs(); };
  input.addEventListener('keydown', (e) => { e.stopPropagation(); if (e.key === 'Enter') done(true); if (e.key === 'Escape') done(false); });
  input.addEventListener('blur', () => done(false));
  c.append(h('span', { class: 'paw', 'aria-hidden': 'true' }), input);
  input.focus(); input.select();
}

const PIN_ICON = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M9 4h6l-1 6 3 3v1H7v-1l3-3z"/><path d="M12 14v6"/></svg>';
const baseName = (p) => (p || '').replace(/[\\/]+$/, '').split(/[\\/]/).pop() || p;
const isPinned = (path) => S.pins.some((p) => samePath(p, path));
function setPin(path, on) {
  S.pins = S.pins.filter((p) => !samePath(p, path));
  if (on) S.pins.push(path);
  localStorage.setItem('finder.pins', JSON.stringify(S.pins));
  renderSide();
  updateCmd();
  toast(on ? `Pinned ${baseName(path)} to the side.` : `Unpinned ${baseName(path)}.`);
}

function renderSide() {
  const side = $('#side');
  side.textContent = '';
  const mk = (p) => {
    const used = p.total ? 1 - p.free / p.total : 0;
    const b = h('button', { class: `place${samePath(p.path, S.path) ? ' on' : ''}${p.pin ? ' pinned' : ''}`, type: 'button', title: p.path, 'data-path': p.path, onclick: () => go(p.path) },
      h('span', { class: 'pi', html: PLACE_ICON[p.id] || PLACE_ICON.drive }),
      h('span', { class: 'nm' }, p.label, p.total ? h('span', { class: `use${used > 0.9 ? ' full' : ''}` }, h('i', { style: { width: `${(used * 100).toFixed(1)}%` } })) : null,
        p.total ? h('span', { class: 'sub', text: `${size(p.free)} free of ${size(p.total)}` }) : null));
    dropTarget(b, p.path);
    return b;
  };
  const folders = S.places.filter((p) => !['drive', 'usb', 'net'].includes(p.id));
  const drives = S.places.filter((p) => ['drive', 'usb', 'net'].includes(p.id));
  // Pinned folders on top: right-click a folder, or drag it here.
  const head = h('h3', { text: 'Pinned' });
  const pins = S.pins.map((path) => mk({ id: 'pin', label: baseName(path), path, pin: true }));
  for (const b of pins) b.querySelector('.pi').innerHTML = PIN_ICON;
  const hint = pins.length ? null : h('div', { class: 'pinhint', text: 'Right-click a folder and pick “Pin to the side”, or drag it here.' });
  for (const zone of [head, hint].filter(Boolean)) {
    zone.addEventListener('dragover', (e) => { if (dragging.some((p) => S.shown.find((x) => x.path === p)?.dir)) { e.preventDefault(); zone.classList.add('drop'); } });
    zone.addEventListener('dragleave', () => zone.classList.remove('drop'));
    zone.addEventListener('drop', (e) => { e.preventDefault(); zone.classList.remove('drop'); for (const p of dragging) if (S.shown.find((x) => x.path === p)?.dir && !isPinned(p)) setPin(p, true); });
  }
  side.append(head, ...pins, hint || '', h('h3', { text: 'Places' }), ...folders.map(mk));
  if (drives.length) side.append(h('h3', { text: MAC ? 'Locations' : 'Drives' }), ...drives.map(mk));
}

function status() {
  renderReview();
  const n = S.shown.length;
  const sel = S.shown.filter((e) => S.sel.has(e.path));
  const bytes = sel.reduce((a, e) => a + (e.dir ? 0 : e.size), 0);
  $('#st-l').innerHTML = `<span class="pw"></span><b>${n}</b> ${n === 1 ? 'item' : 'items'}${sel.length ? ` · <b>${sel.length}</b> selected${bytes ? ` (${size(bytes)})` : ''}` : ''}`;
  const l = S.listing;
  $('#st-r').innerHTML = l && l.total ? `${size(l.free)} free of ${size(l.total)}<span class="meter"><i style="width:${(100 * (1 - l.free / l.total)).toFixed(1)}%"></i></span>` : '';
}

// ------------------------------------------------------------------ the command bar

// What the bar acts on: what's picked, or (nothing picked) this folder.
const targets = () => { const s = selected(); return s.length ? s : null; };
function pinTarget() {
  const s = selected();
  if (s.length === 1 && s[0].dir) return s[0].path;
  return s.length ? null : S.path;
}
function updateCmd() {
  const n = S.sel.size;
  for (const id of ['c-cut', 'c-copy', 'c-del']) $(`#${id}`).disabled = !n;
  $('#c-rename').disabled = n !== 1;
  const pt = pinTarget();
  const pinned = pt && isPinned(pt);
  const pin = $('#c-pin');
  pin.disabled = !pt;
  pin.classList.toggle('on', !!pinned);
  $('#c-pin-l').textContent = pinned ? 'Unpin' : 'Pin';
  pin.title = !pt ? 'Pick one folder to pin it' : `${pinned ? 'Unpin' : 'Pin'} “${baseName(pt)}” ${pinned ? 'from' : 'to'} the side`;
  const t = targets();
  $('#c-path').title = t ? (t.length > 1 ? `Copy the paths of the ${t.length} picked` : `Copy the path of “${t[0].name}”`) : 'Copy this folder’s path';
  $('#c-native-l').textContent = t ? `Show in ${NATIVE}` : `Open in ${NATIVE}`;
  $('#c-native').title = t ? `Show ${t.length > 1 ? 'them' : `“${t[0].name}”`} in ${NATIVE}, picked` : `Open this folder in ${NATIVE}`;
}
async function copyText(text) {
  try { await navigator.clipboard.writeText(text); return true; } catch { /* older ways below */ }
  const ta = h('textarea', { style: { position: 'fixed', opacity: '0' } });
  ta.value = text; document.body.append(ta); ta.select();
  const ok = document.execCommand('copy'); ta.remove(); return ok;
}
async function copyPath(paths) {
  const list = paths || (targets() || []).map((x) => x.path);
  const text = (list.length ? list : [S.path]).join('\n');
  toast((await copyText(text)) ? (list.length > 1 ? `${list.length} paths copied.` : 'Path copied.') : 'Couldn’t reach the clipboard.');
}
function openNative(path, select) {
  invoke('finder_native', { path, select }).catch((err) => toast(String(err)));
}
function nativeHere() {
  const t = targets();
  if (t) openNative(t[0].path, true); else openNative(S.path, false);
}
function sortMenu(x, y) {
  const rows = ['Sort by'];
  for (const [by, label] of SORTS) rows.push(['none', label, () => setSort(by, S.sort.by === by ? S.sort.desc : startsDesc(by)), null, { on: S.sort.by === by }]);
  const [, , up, down] = sortInfo(S.sort.by);
  rows.push(null, 'Order', ['none', up, () => setSort(S.sort.by, false), null, { on: !S.sort.desc }], ['none', down, () => setSort(S.sort.by, true), null, { on: S.sort.desc }]);
  rows.push(null, ['none', 'Folders first', () => { S.foldersFirst = !S.foldersFirst; localStorage.setItem('finder.foldersFirst', S.foldersFirst ? '1' : '0'); render(); }, null, { on: S.foldersFirst }],
    ['none', 'Hidden files', () => { S.hidden = !S.hidden; localStorage.setItem('finder.hidden', S.hidden ? '1' : '0'); render(); }, null, { on: S.hidden }]);
  openMenu(x, y, rows);
}
$('#c-new').addEventListener('click', () => newFolder());
$('#c-cut').addEventListener('click', () => copy(true));
$('#c-copy').addEventListener('click', () => copy(false));
$('#c-paste').addEventListener('click', () => paste());
$('#c-rename').addEventListener('click', () => { if (S.sel.size === 1) rename([...S.sel][0]); });
$('#c-del').addEventListener('click', () => del());
$('#c-sort').addEventListener('click', (e) => { const r = e.currentTarget.getBoundingClientRect(); sortMenu(r.left, r.bottom + 6); });
$('#c-pin').addEventListener('click', () => { const pt = pinTarget(); if (pt) setPin(pt, !isPinned(pt)); });
$('#c-path').addEventListener('click', () => copyPath());
$('#c-native').addEventListener('click', nativeHere);

// ------------------------------------------------------------------ Review

const SPOT = { image: 'Pictures', video: 'Videos', audio: 'Sounds', pdf: 'PDFs', doc: 'Documents', sheet: 'Spreadsheets', slides: 'Slides', code: 'Code', archive: 'Archives', text: 'Text', font: 'Fonts', app: 'Apps', model: '3D models', folder: 'Folders', other: 'Other files' };
const ONE = { image: 'picture', video: 'video', audio: 'sound', pdf: 'PDF', doc: 'document', sheet: 'spreadsheet', slides: 'slides', code: 'code file', archive: 'archive', text: 'text file', font: 'font', app: 'app', model: '3D model', folder: 'folder', other: 'file' };
const plural = (n, k) => `${n} ${n === 1 ? ONE[k] : (SPOT[k] || 'files').toLowerCase()}`;
const dur = (sec) => { const t = Math.round(sec); const hh = Math.floor(t / 3600), mm = Math.floor((t % 3600) / 60), ss = t % 60; return hh ? `${hh}:${String(mm).padStart(2, '0')}:${String(ss).padStart(2, '0')}` : `${mm}:${String(ss).padStart(2, '0')}`; };
const day = (s) => (s ? new Date(s * 1000).toLocaleDateString([], { day: 'numeric', month: 'short', year: 'numeric' }) : '');
const folderOf = (p) => p.replace(/[\\/][^\\/]*$/, '') || p;

function setReview(on) {
  S.review = !!on;
  localStorage.setItem('finder.review', S.review ? '1' : '0');
  $('#app').classList.toggle('no-review', !S.review);
  $('#c-review').setAttribute('aria-pressed', String(S.review));
  S.rvKey = '';
  renderReview();
}
$('#c-review').addEventListener('click', () => setReview(!S.review));
$('#rv-x').addEventListener('click', () => setReview(false));
$('#app').classList.toggle('no-review', !S.review);
$('#c-review').setAttribute('aria-pressed', String(S.review));

// The big preview: Windows' own thumbnail (pictures, videos, documents), else the cat icon.
function bigArt(e, box) {
  const k = kindOf(e);
  const icon = () => { const b = h('span', { class: 'big' }); b.append(iconFor(e, false)); return b; };
  if (e.dir || !['image', 'video', 'pdf', 'doc', 'slides', 'sheet', 'font', 'model'].includes(k)) { box.append(icon()); return; }
  const got = S.big.get(e.path);
  if (got) { box.classList.add('pic'); box.append(h('img', { class: 'pic', src: got, alt: '' })); return; }
  box.append(icon());
  if (got === null) return;
  S.big.set(e.path, null);
  invoke('finder_thumb', { path: e.path, size: 256 }).then((url) => {
    if (!url) return;
    S.big.set(e.path, url);
    if (S.rvKey.startsWith(`1|${e.path}|`)) { S.rvKey = ''; renderReview(); }
  }).catch(() => {});
}

// Details from the system (its kind of file, a picture's size, a video's length, what's in a
// folder): asked once per thing and remembered while it doesn't change.
function factsFor(e) {
  const key = `${e.path}|${e.modified}|${e.size}`;
  const got = S.facts.get(key);
  if (got !== undefined) return got;
  S.facts.set(key, null);
  invoke('finder_details', { path: e.path }).then((d) => {
    S.facts.set(key, d || false);
    if (S.rvKey.includes(`|${e.path}|`)) { S.rvKey = ''; renderReview(); }
  }).catch(() => S.facts.set(key, false));
  return null;
}

function renderReview() {
  if (!S.review) return;
  const body = $('#rv-body');
  const sel = selected();
  const here = { name: baseName(S.path) || S.path, path: S.path, dir: true, size: 0, modified: 0, created: 0, ext: '' };
  const subject = sel.length === 1 ? sel[0] : sel.length ? null : here;
  const key = subject ? `1|${subject.path}|${subject.modified}|${subject.size}|${sel.length}|${S.shown.length}` : `n|${sel.map((x) => x.path).join('|')}`;
  if (key === S.rvKey) return;
  S.rvKey = key;
  body.textContent = '';
  const fact = (dt, dd, cls) => (dd == null || dd === '' ? null : [h('dt', { text: dt }), h('dd', { class: cls || null }, dd)]);
  if (subject) {
    const e = subject;
    const k = kindOf(e);
    const d = e === here ? null : factsFor(e);
    const wait = h('span', { class: 'wait' });
    const art = h('div', { class: 'rv-art' });
    bigArt(e, art);
    if (d && d.secs) art.append(h('span', { class: 'badge', text: dur(d.secs) }));
    const kind = (d && d.kind) || typeName(e);
    const sub = e === here
      ? `Folder · ${S.entries.length} ${S.entries.length === 1 ? 'thing' : 'things'} in it`
      : e.dir ? `Folder${d && d.items != null ? ` · ${d.items}${d.more ? '+' : ''} ${d.items === 1 ? 'thing' : 'things'} inside` : ''}`
        : `${kind} · ${size(e.size)}`;
    const dims = d && d.width && d.height ? `${d.width} × ${d.height}` : null;
    const facts = h('dl', { class: 'rv-facts' },
      fact('Kind', e === here ? 'Folder' : d ? kind : wait),
      e.dir ? null : fact('Size', `${size(e.size)}${e.size >= 1024 ? ` (${e.size.toLocaleString()} bytes)` : ''}`),
      fact(k === 'video' ? 'Resolution' : 'Dimensions', dims),
      fact('Length', d && d.secs ? dur(d.secs) : null),
      e.dir && e !== here ? fact('Inside', d ? (d.items != null ? `${d.items}${d.more ? '+' : ''} ${d.items === 1 ? 'thing' : 'things'}` : '') : wait) : null,
      fact('Created', e === here ? null : (e.created || d?.created) ? when(e.created || d.created) : d ? '' : wait),
      fact('Modified', e === here ? null : when(e.modified)),
      fact('Opened', d && d.accessed ? when(d.accessed) : null),
      d && (d.hidden || d.readOnly) ? fact('Marked', [d.hidden ? 'Hidden' : '', d.readOnly ? 'Read-only' : ''].filter(Boolean).join(' · ')) : null,
      e === here && S.listing?.total ? fact('Free', `${size(S.listing.free)} of ${size(S.listing.total)}`) : null,
      fact('Where', e === here ? e.path : folderOf(e.path), 'path'));
    const acts = e === here
      ? h('div', { class: 'rv-acts' },
        h('button', { type: 'button', class: 'go', html: `${MI.out}<span>Open in ${NATIVE}</span>`, onclick: () => openNative(S.path, false) }),
        h('button', { type: 'button', html: `${MI.path}<span>Copy path</span>`, onclick: () => copyPath([S.path]) }))
      : h('div', { class: 'rv-acts' },
        h('button', { type: 'button', class: 'go', html: `${MI.open}<span>Open</span>`, onclick: () => openEntry(e) }),
        h('button', { type: 'button', html: `${MI.path}<span>Copy path</span>`, onclick: () => copyPath([e.path]) }),
        h('button', { type: 'button', html: `${MI.out}<span>Show in ${NATIVE}</span>`, onclick: () => openNative(e.path, true) }));
    body.append(art, h('div', { class: 'rv-name', text: e.name }), h('div', { class: 'rv-sub', text: sub }), facts, acts);
    return;
  }
  // Several picked: how many, what kinds, how big, and when.
  const art = h('div', { class: 'rv-art stack' });
  for (const e of sel.slice(0, 3)) {
    const card = h('span', { class: 'card' });
    const t = S.big.get(e.path) || S.thumbs.get(e.path);
    if (t) card.append(h('img', { src: t, alt: '' })); else card.append(iconFor(e, false));
    art.append(card);
  }
  const count = {};
  for (const e of sel) { const k = kindOf(e); count[k] = (count[k] || 0) + 1; }
  const kinds = Object.entries(count).sort((a, b) => b[1] - a[1]);
  const files = sel.filter((e) => !e.dir);
  const bytes = files.reduce((a, e) => a + e.size, 0);
  const times = sel.map((e) => e.modified).filter(Boolean).sort((a, b) => a - b);
  const span = times.length ? (day(times[0]) === day(times[times.length - 1]) ? day(times[0]) : `${day(times[0])} – ${day(times[times.length - 1])}`) : '';
  body.append(art,
    h('div', { class: 'rv-name', text: `${sel.length} things picked` }),
    h('div', { class: 'rv-sub', text: kinds.map(([k, n]) => plural(n, k)).join(' · ') }),
    h('div', { class: 'rv-kinds' }, ...kinds.map(([k, n]) => h('span', {}, h('i', { style: { background: k === 'folder' ? 'var(--ac)' : TONE[k] || TONE.other } }), `${SPOT[k] || 'Files'} ${n}`))),
    h('dl', { class: 'rv-facts' },
      fact('Size', files.length ? `${size(bytes)}${sel.length > files.length ? ' (folders not counted)' : ''}` : null),
      fact('Modified', span),
      fact('Where', folderOf(sel[0].path), 'path')),
    h('div', { class: 'rv-acts' },
      h('button', { type: 'button', html: `${MI.path}<span>Copy the paths</span>`, onclick: () => copyPath(sel.map((x) => x.path)) }),
      h('button', { type: 'button', html: `${MI.out}<span>Show in ${NATIVE}</span>`, onclick: () => openNative(sel[0].path, true) })));
}

// ------------------------------------------------------------------ choosing

function paintSel() {
  for (const el of items.querySelectorAll('.it')) {
    const on = S.sel.has(el.dataset.path);
    el.classList.toggle('sel', on);
    el.setAttribute('aria-selected', String(on));
  }
  status();
  updateCmd();
}
function selectOnly(path) { S.sel = new Set(path ? [path] : []); S.anchor = path; paintSel(); }
function selected() { return S.shown.filter((e) => S.sel.has(e.path)); }

items.addEventListener('click', (e) => {
  const it = e.target.closest('.it');
  if (!it || S.renaming) return;
  const p = it.dataset.path;
  if (e.shiftKey && S.anchor) {
    const a = S.shown.findIndex((x) => x.path === S.anchor), b = S.shown.findIndex((x) => x.path === p);
    if (!(e.ctrlKey || e.metaKey)) S.sel.clear();
    for (let i = Math.min(a, b); i <= Math.max(a, b); i++) S.sel.add(S.shown[i].path);
    paintSel();
  } else if (e.ctrlKey || e.metaKey) {
    if (S.sel.has(p)) S.sel.delete(p); else S.sel.add(p);
    S.anchor = p;
    paintSel();
  } else selectOnly(p);
});
items.addEventListener('dblclick', (e) => { const it = e.target.closest('.it'); if (it && !S.renaming) openEntry(it._e); });
function openEntry(e) {
  if (!e) return;
  if (e.dir) go(e.path);
  else invoke('finder_launch', { path: e.path }).catch((err) => toast(String(err)));
}

// A band to select by dragging over empty space.
pane.addEventListener('pointerdown', (e) => {
  if (e.button !== 0 || e.target.closest('.it, .cols, .empty button')) return;
  if (!(e.ctrlKey || e.metaKey || e.shiftKey)) selectOnly(null);
  const band = $('#band');
  const r0 = pane.getBoundingClientRect();
  const sx = e.clientX - r0.left + pane.scrollLeft, sy = e.clientY - r0.top + pane.scrollTop;
  const base = new Set(S.sel);
  let moved = false;
  const move = (ev) => {
    const x = ev.clientX - r0.left + pane.scrollLeft, y = ev.clientY - r0.top + pane.scrollTop;
    if (!moved && Math.hypot(x - sx, y - sy) < 5) return;
    moved = true;
    const L = Math.min(sx, x), T2 = Math.min(sy, y), W = Math.abs(x - sx), H = Math.abs(y - sy);
    Object.assign(band.style, { left: `${L}px`, top: `${T2}px`, width: `${W}px`, height: `${H}px` });
    band.hidden = false;
    S.sel = new Set(base);
    for (const el of items.querySelectorAll('.it')) {
      const r = el.getBoundingClientRect();
      const ex = r.left - r0.left + pane.scrollLeft, ey = r.top - r0.top + pane.scrollTop;
      if (ex < L + W && ex + r.width > L && ey < T2 + H && ey + r.height > T2) S.sel.add(el.dataset.path);
    }
    paintSel();
  };
  const up = () => { band.hidden = true; window.removeEventListener('pointermove', move); window.removeEventListener('pointerup', up); };
  window.addEventListener('pointermove', move);
  window.addEventListener('pointerup', up);
});

// ------------------------------------------------------------------ dragging files onto folders

let dragging = [];
items.addEventListener('dragstart', (e) => {
  const it = e.target.closest('.it');
  if (!it) return;
  if (!S.sel.has(it.dataset.path)) selectOnly(it.dataset.path);
  dragging = [...S.sel];
  e.dataTransfer.setData('text/x-catfinder', JSON.stringify(dragging));
  e.dataTransfer.effectAllowed = 'copyMove';
});
items.addEventListener('dragend', () => { dragging = []; for (const d of document.querySelectorAll('.drop')) d.classList.remove('drop'); });
function dropTarget(el, path) {
  el.addEventListener('dragover', (e) => {
    if (!dragging.length || dragging.includes(path)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = e.ctrlKey ? 'copy' : 'move';
    el.classList.add('drop');
  });
  el.addEventListener('dragleave', () => el.classList.remove('drop'));
  el.addEventListener('drop', (e) => {
    e.preventDefault();
    el.classList.remove('drop');
    const paths = dragging.filter((p) => !samePath(p, path));
    if (!paths.length) return;
    const copy = e.ctrlKey;
    invoke('finder_move', { paths, to: path, copy }).then(() => { toast(`${copy ? 'Copied' : 'Moved'} ${paths.length} ${paths.length === 1 ? 'item' : 'items'}.`); refresh(); }).catch((err) => toast(String(err)));
  });
}
items.addEventListener('dragover', (e) => { const it = e.target.closest('.it'); if (it && it._e?.dir && !it._drop) { it._drop = true; dropTarget(it, it._e.path); } });

// ------------------------------------------------------------------ the work: copy, cut, paste, rename, new folder, delete

async function copy(cut) {
  const sel = [...S.sel];
  if (!sel.length) return;
  try {
    await invoke('finder_copy', { paths: sel, cut });
    S.cut = cut ? new Set(sel) : new Set();
    for (const el of items.querySelectorAll('.it')) el.classList.toggle('cut', S.cut.has(el.dataset.path));
    toast(`${cut ? 'Cut' : 'Copied'} ${sel.length} ${sel.length === 1 ? 'item' : 'items'}. Paste them anywhere, here or in ${MAC ? 'Finder' : 'File Explorer'}.`);
  } catch (e) { toast(String(e)); }
}
async function paste() {
  try {
    const n = await invoke('finder_paste', { to: S.path });
    S.cut = new Set();
    toast(`Pasted ${n} ${n === 1 ? 'item' : 'items'}.`);
    refresh();
  } catch (e) { toast(String(e)); }
}
async function del() {
  const sel = [...S.sel];
  if (!sel.length) return;
  try {
    await invoke('finder_delete', { paths: sel });
    toast(`Moved ${sel.length} ${sel.length === 1 ? 'item' : 'items'} to the ${MAC ? 'Trash' : 'Recycle Bin'}.`);
    S.sel.clear();
    refresh();
  } catch (e) { toast(String(e)); }
}
async function newFolder() {
  try {
    const p = await invoke('finder_new_folder', { at: S.path });
    await refresh();
    selectOnly(p);
    rename(p);
  } catch (e) { toast(String(e)); }
}
function rename(path) {
  const el = items.querySelector(`.it[data-path="${CSS.escape(path)}"]`);
  if (!el) return;
  const nm = el.querySelector('.nm');
  const e = el._e;
  S.renaming = path;
  const input = h('input', { class: 'rn', value: e.name, spellcheck: 'false', 'aria-label': 'New name' });
  nm.replaceWith(input);
  input.focus();
  const dot = e.dir ? -1 : e.name.lastIndexOf('.');
  input.setSelectionRange(0, dot > 0 ? dot : e.name.length);
  let done = false;
  const finish = async (save) => {
    if (done) return;
    done = true;
    S.renaming = null;
    const v = input.value.trim();
    if (save && v && v !== e.name) {
      try { const np = await invoke('finder_rename', { path, name: v }); await refresh(); selectOnly(np); } catch (err) { toast(String(err)); render(); }
    } else render();
  };
  input.addEventListener('keydown', (ev) => { ev.stopPropagation(); if (ev.key === 'Enter') finish(true); if (ev.key === 'Escape') finish(false); });
  input.addEventListener('blur', () => finish(true));
  input.addEventListener('pointerdown', (ev) => ev.stopPropagation());
}

// ------------------------------------------------------------------ menus

const MI = {
  open: '<svg class="i" viewBox="0 0 24 24"><path d="M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5"/></svg>',
  cut: '<svg class="i" viewBox="0 0 24 24"><circle cx="6" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M8.1 7.9L20 20M8.1 16.1L20 4"/></svg>',
  copy: '<svg class="i" viewBox="0 0 24 24"><rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2"/></svg>',
  paste: '<svg class="i" viewBox="0 0 24 24"><rect x="5" y="4" width="14" height="17" rx="2"/><path d="M9 4V3h6v1M9 11h6M9 15h4"/></svg>',
  rename: '<svg class="i" viewBox="0 0 24 24"><path d="M4 20l4-1 10-10-3-3L5 16z"/></svg>',
  trash: '<svg class="i" viewBox="0 0 24 24"><path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3"/></svg>',
  path: '<svg class="i" viewBox="0 0 24 24"><path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/></svg>',
  reveal: '<svg class="i" viewBox="0 0 24 24"><path d="M3.5 7a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/></svg>',
  folder: '<svg class="i" viewBox="0 0 24 24"><path d="M3.5 7a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2zM12 10v6M9 13h6"/></svg>',
  pin: '<svg class="i" viewBox="0 0 24 24"><path d="M9 4h6l-1 6 3 3v1H7v-1l3-3z"/><path d="M12 14v6"/></svg>',
  out: '<svg class="i" viewBox="0 0 24 24"><path d="M14 4h6v6M20 4l-8 8M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5"/></svg>',
  none: '<svg class="i" viewBox="0 0 24 24"></svg>',
  eye: '<svg class="i" viewBox="0 0 24 24"><path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="3"/></svg>',
  refresh: '<svg class="i" viewBox="0 0 24 24"><path d="M20 12a8 8 0 1 1-2.4-5.7"/><path d="M20 4v4h-4"/></svg>',
};
const K = (s) => (MAC ? s.replace('Ctrl', '⌘') : s);
function openMenu(x, y, rows) {
  menu.textContent = '';
  for (const r of rows) {
    if (!r) { menu.append(h('hr')); continue; }
    if (typeof r === 'string') { menu.append(h('div', { class: 'mh', text: r })); continue; }
    const [ic, text, fn, key, opts = {}] = r;
    const check = opts.on ? '<svg class="i ck" viewBox="0 0 24 24"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>' : '';
    menu.append(h('button', { type: 'button', role: opts.on !== undefined ? 'menuitemcheckbox' : 'menuitem', 'aria-checked': opts.on !== undefined ? String(!!opts.on) : null, class: [opts.warn ? 'warn' : '', opts.on ? 'on' : ''].join(' ').trim() || null, disabled: opts.off || null, html: `${MI[ic]}<span>${text}</span>${key ? `<span class="k">${K(key)}</span>` : ''}${check}`, onclick: () => { closeMenu(); fn(); } }));
  }
  menu.hidden = false;
  const m = menu.getBoundingClientRect();
  menu.style.left = `${Math.min(x, innerWidth - m.width - 8)}px`;
  menu.style.top = `${Math.min(y, innerHeight - m.height - 8)}px`;
}
function closeMenu() { menu.hidden = true; }
document.addEventListener('pointerdown', (e) => { if (!menu.hidden && !menu.contains(e.target)) closeMenu(); }, true);
pane.addEventListener('contextmenu', (e) => {
  e.preventDefault();
  const it = e.target.closest('.it');
  if (it) {
    if (!S.sel.has(it.dataset.path)) selectOnly(it.dataset.path);
    const one = S.sel.size === 1 ? it._e : null;
    openMenu(e.clientX, e.clientY, [
      ['open', one?.dir ? 'Open' : 'Open', () => (S.sel.size === 1 ? openEntry(it._e) : selected().filter((x) => !x.dir).forEach(openEntry)), 'Enter'],
      null,
      ['cut', 'Cut', () => copy(true), 'Ctrl+X'],
      ['copy', 'Copy', () => copy(false), 'Ctrl+C'],
      one?.dir ? ['paste', 'Paste into this folder', () => invoke('finder_paste', { to: one.path }).then((n) => { toast(`Pasted ${n} into ${one.name}.`); refresh(); }).catch((err) => toast(String(err)))] : false,
      null,
      ['rename', 'Rename', () => rename(it.dataset.path), 'F2', { off: S.sel.size !== 1 }],
      one?.dir ? ['pin', isPinned(one.path) ? 'Unpin from the side' : 'Pin to the side', () => setPin(one.path, !isPinned(one.path))] : false,
      ['path', S.sel.size > 1 ? 'Copy the paths' : 'Copy the path', () => copyPath()],
      ['out', `Show in ${NATIVE}`, () => openNative(it.dataset.path, true)],
      null,
      ['trash', `Delete${S.sel.size > 1 ? ` ${S.sel.size} items` : ''}`, del, 'Del', { warn: true }],
    ].filter((r) => r !== false));
  } else {
    openMenu(e.clientX, e.clientY, [
      ['paste', 'Paste', paste, 'Ctrl+V'],
      ['folder', 'New folder', newFolder, 'Ctrl+Shift+N'],
      null,
      ['refresh', 'Refresh', refresh, 'F5'],
      ['eye', S.hidden ? 'Hide hidden files' : 'Show hidden files', () => { S.hidden = !S.hidden; localStorage.setItem('finder.hidden', S.hidden ? '1' : '0'); render(); }],
      null,
      ['pin', isPinned(S.path) ? 'Unpin this folder' : 'Pin this folder to the side', () => setPin(S.path, !isPinned(S.path))],
      ['path', 'Copy this folder’s path', () => copyPath([S.path])],
      ['out', `Open in ${NATIVE}`, () => openNative(S.path, false)],
    ]);
  }
});
// The places on the left: pin, unpin, copy the path, open in Explorer/Finder.
$('#side').addEventListener('contextmenu', (e) => {
  e.preventDefault();
  const b = e.target.closest('.place');
  if (!b) return;
  const path = b.dataset.path;
  openMenu(e.clientX, e.clientY, [
    ['open', 'Open', () => go(path)],
    null,
    ['pin', isPinned(path) ? 'Unpin from the side' : 'Pin to the side', () => setPin(path, !isPinned(path))],
    ['path', 'Copy the path', () => copyPath([path])],
    ['out', `Open in ${NATIVE}`, () => openNative(path, false)],
  ]);
});

// ------------------------------------------------------------------ keys

function moveSel(dx, extend) {
  if (!S.shown.length) return;
  const cur = S.shown.findIndex((e) => e.path === (S.anchorKey || S.anchor));
  let cols = 1;
  if (S.view === 'grid') {
    const first = items.querySelector('.it');
    if (first) cols = Math.max(1, Math.round(items.getBoundingClientRect().width / first.getBoundingClientRect().width));
  }
  const step = Math.abs(dx) === 2 ? cols * Math.sign(dx) : dx;
  const next = Math.max(0, Math.min(S.shown.length - 1, (cur === -1 ? -1 : cur) + step));
  const p = S.shown[cur === -1 ? 0 : next].path;
  if (extend) { S.sel.add(p); S.anchorKey = p; paintSel(); } else { selectOnly(p); S.anchorKey = null; }
  items.querySelector(`.it[data-path="${CSS.escape(p)}"]`)?.scrollIntoView({ block: 'nearest' });
}
// ------------------------------------------------------------------ a quick look

// Space with something picked: a quick look at it, growing out of where it sits, like the
// Mac's Finder: a picture (or a video's frame, a document's first page) big, anything else its
// icon and what it is. Space or Esc puts it away; the arrows look at the next one; Enter
// opens it. With nothing picked, Space scrolls.
const PEEK = { el: null, path: '' };
const PEEK_KINDS = ['image', 'video', 'pdf', 'doc', 'slides', 'sheet', 'font', 'model'];
function peekRect(path) {
  const el = items.querySelector(`.it[data-path="${CSS.escape(path)}"]`);
  return el ? el.getBoundingClientRect() : null;
}
function peekFill(e) {
  const card = PEEK.el.querySelector('.pk-card');
  const art = card.querySelector('.pk-art');
  const info = card.querySelector('.pk-info');
  card.querySelector('.pk-name').textContent = e.name;
  art.textContent = '';
  art.classList.remove('pic');
  const k = kindOf(e);
  const big = h('span', { class: 'pk-icon' });
  big.append(iconFor(e, true));
  art.append(big);
  if (!e.dir && PEEK_KINDS.includes(k)) {
    const want = e.path;
    invoke('finder_thumb', { path: e.path, size: 1024 }).then((url) => {
      if (!url || PEEK.path !== want) return;
      art.textContent = '';
      art.classList.add('pic');
      art.append(h('img', { src: url, alt: '' }));
    }).catch(() => {});
  }
  const d = factsFor(e);
  const line = (dt, dd) => (dd ? [h('dt', { text: dt }), h('dd', { text: dd })] : null);
  info.textContent = '';
  info.append(h('dl', {},
    line('Kind', (d && d.kind) || typeName(e)),
    e.dir ? line('Inside', d && d.items != null ? `${d.items}${d.more ? '+' : ''} ${d.items === 1 ? 'thing' : 'things'}` : '') : line('Size', size(e.size)),
    line(k === 'video' ? 'Resolution' : 'Dimensions', d && d.width && d.height ? `${d.width} × ${d.height}` : ''),
    line('Length', d && d.secs ? dur(d.secs) : ''),
    line('Modified', when(e.modified))));
  if (d === null) setTimeout(() => { if (PEEK.path === e.path) peekFill(e); }, 350);
}
function peekOpen(e) {
  if (!PEEK.el) {
    PEEK.el = h('div', { class: 'peek', onclick: (ev) => { if (ev.target === PEEK.el) peekClose(); } },
      h('div', { class: 'pk-card' },
        h('div', { class: 'pk-head' }, h('b', { class: 'pk-name' }),
          h('button', { type: 'button', class: 'pk-open', html: `${MI.open}<span>Open</span>`, onclick: () => { const x = S.shown.find((y) => y.path === PEEK.path); if (x) openEntry(x); peekClose(); } }),
          h('button', { type: 'button', class: 'pk-x', 'aria-label': 'Close', text: '✕', onclick: () => peekClose() })),
        h('div', { class: 'pk-art' }), h('div', { class: 'pk-info' })));
    document.body.append(PEEK.el);
  }
  const fresh = !PEEK.path;
  PEEK.path = e.path;
  peekFill(e);
  PEEK.el.classList.add('on');
  if (!fresh) return;
  // Grow out of the thing itself.
  const card = PEEK.el.querySelector('.pk-card');
  const from = peekRect(e.path);
  card.style.transition = 'none';
  if (from) {
    const to = card.getBoundingClientRect();
    const sx = Math.max(0.05, from.width / to.width), sy = Math.max(0.05, from.height / to.height);
    card.style.transform = `translate(${from.left + from.width / 2 - (to.left + to.width / 2)}px, ${from.top + from.height / 2 - (to.top + to.height / 2)}px) scale(${sx}, ${sy})`;
  } else card.style.transform = 'scale(.85)';
  card.style.opacity = '0';
  void card.offsetWidth;
  card.style.transition = '';
  card.style.transform = '';
  card.style.opacity = '';
}
function peekClose() {
  if (!PEEK.el || !PEEK.path) return;
  const card = PEEK.el.querySelector('.pk-card');
  const from = peekRect(PEEK.path);
  if (from) {
    const to = card.getBoundingClientRect();
    card.style.transform = `translate(${from.left + from.width / 2 - (to.left + to.width / 2)}px, ${from.top + from.height / 2 - (to.top + to.height / 2)}px) scale(${Math.max(0.05, from.width / to.width)}, ${Math.max(0.05, from.height / to.height)})`;
  }
  card.style.opacity = '0';
  PEEK.el.classList.remove('on');
  PEEK.path = '';
  setTimeout(() => { if (!PEEK.path) { card.style.transform = ''; card.style.opacity = ''; } }, 260);
}

document.addEventListener('keydown', (e) => {
  if (S.renaming) return;
  const typing = e.target.closest?.('input');
  const mod = e.ctrlKey || e.metaKey;
  // A quick look is open: Space or Esc puts it away, the arrows go to the next one, Enter opens.
  if (PEEK.path && !typing) {
    if (e.key === ' ' || e.key === 'Escape') { e.preventDefault(); peekClose(); return; }
    if (e.key === 'Enter') { e.preventDefault(); const x = S.shown.find((y) => y.path === PEEK.path); peekClose(); if (x) openEntry(x); return; }
    const step = { ArrowRight: S.view === 'grid' ? 1 : 0, ArrowLeft: S.view === 'grid' ? -1 : 0, ArrowDown: S.view === 'grid' ? 2 : 1, ArrowUp: S.view === 'grid' ? -2 : -1 }[e.key];
    if (step) { e.preventDefault(); moveSel(step, false); const s = selected(); if (s.length === 1) peekOpen(s[0]); return; }
  }
  if (e.key === ' ' && !typing && !mod && !(S.typed && performance.now() - (S.typedAt || 0) < 800)) {
    e.preventDefault();
    const s = selected();
    if (s.length) peekOpen(s.find((x) => x.path === (S.anchorKey || S.anchor)) || s[0]);
    else pane.scrollBy({ top: (e.shiftKey ? -1 : 1) * pane.clientHeight * 0.85, behavior: 'smooth' });
    return;
  }
  if (e.key === 'Escape') { closeMenu(); if (typing === $('#find')) { $('#find').value = ''; S.q = ''; render(); pane.focus(); } else selectOnly(null); return; }
  if (mod && e.key.toLowerCase() === 'f') { e.preventDefault(); $('#find').focus(); return; }
  if (mod && e.key.toLowerCase() === 'l') { e.preventDefault(); editPath(); return; }
  if (typing) return;
  if (e.altKey && !mod && e.key.toLowerCase() === 'p') { e.preventDefault(); setReview(!S.review); return; }
  if (e.altKey && e.key === 'ArrowLeft') { e.preventDefault(); backward(); return; }
  if (e.altKey && e.key === 'ArrowRight') { e.preventDefault(); forward(); return; }
  if (e.altKey && e.key === 'ArrowUp') { e.preventDefault(); upward(); return; }
  if (e.key === 'Backspace') { e.preventDefault(); upward(); return; }
  if (e.key === 'Enter') { const s = selected(); if (s.length === 1) openEntry(s[0]); else s.filter((x) => !x.dir).forEach(openEntry); return; }
  if (e.key === 'F2') { if (S.sel.size === 1) rename([...S.sel][0]); return; }
  if (e.key === 'F5') { e.preventDefault(); refresh(); return; }
  if (e.key === 'Delete' || (MAC && mod && e.key === 'Backspace')) { del(); return; }
  if (mod && e.key.toLowerCase() === 'a') { e.preventDefault(); S.sel = new Set(S.shown.map((x) => x.path)); paintSel(); return; }
  if (mod && e.key.toLowerCase() === 'c') { e.preventDefault(); copy(false); return; }
  if (mod && e.key.toLowerCase() === 'x') { e.preventDefault(); copy(true); return; }
  if (mod && e.key.toLowerCase() === 'v') { e.preventDefault(); paste(); return; }
  if (mod && e.shiftKey && e.key.toLowerCase() === 'n') { e.preventDefault(); newFolder(); return; }
  const arrows = { ArrowRight: S.view === 'grid' ? 1 : 0, ArrowLeft: S.view === 'grid' ? -1 : 0, ArrowDown: S.view === 'grid' ? 2 : 1, ArrowUp: S.view === 'grid' ? -2 : -1 };
  if (e.key in arrows && arrows[e.key]) { e.preventDefault(); moveSel(arrows[e.key], e.shiftKey); return; }
  // Type a letter: jump to the first thing starting with it.
  if (e.key.length === 1 && !mod && !e.altKey) {
    const t = performance.now();
    S.typed = (t - (S.typedAt || 0) < 800 ? S.typed || '' : '') + e.key.toLowerCase();
    S.typedAt = t;
    const hit = S.shown.find((x) => x.name.toLowerCase().startsWith(S.typed));
    if (hit) { selectOnly(hit.path); items.querySelector(`.it[data-path="${CSS.escape(hit.path)}"]`)?.scrollIntoView({ block: 'nearest' }); }
  }
});

function backward() { if (!S.back.length) return; const p = S.back.pop(); S.fwd.push(S.path); go(p, { push: false }); }
function forward() { if (!S.fwd.length) return; const p = S.fwd.pop(); S.back.push(S.path); go(p, { push: false }); }
function upward() { if (S.listing?.parent) { const from = S.path; go(S.listing.parent).then(() => selectOnly(S.shown.find((x) => samePath(x.path, from))?.path || null)); } }
$('#back').addEventListener('click', backward);
$('#fwd').addEventListener('click', forward);
$('#up').addEventListener('click', upward);
window.addEventListener('mouseup', (e) => { if (e.button === 3) backward(); if (e.button === 4) forward(); });
$('#find').addEventListener('input', (e) => { S.q = e.target.value; render(); });
$('#v-grid').addEventListener('click', () => { S.view = 'grid'; localStorage.setItem('finder.view', 'grid'); render(); });
$('#v-list').addEventListener('click', () => { S.view = 'list'; localStorage.setItem('finder.view', 'list'); render(); });
for (const b of document.querySelectorAll('#cols button')) b.addEventListener('click', () => setSort(b.dataset.sort));
$('#w-min').addEventListener('click', () => invoke('finder_window', { what: 'min' }));
$('#w-max').addEventListener('click', () => invoke('finder_window', { what: 'max' }));
$('#w-close').addEventListener('click', () => invoke('finder_window', { what: 'close' }));

// ------------------------------------------------------------------ start

window.addEventListener('focus', () => refresh());
setInterval(() => { if (!document.hidden && !S.renaming && document.hasFocus()) refresh(); }, 5000);
listen('ck://finder-go', (e) => go(e.payload));

(async function boot() {
  S.places = (await invoke('finder_places').catch(() => null)) || [];
  const at = new URLSearchParams(location.search).get('at');
  await go(at || S.places[0]?.path || '');
  pane.focus();
  window.__pageLog?.(`ready in ${Math.round(performance.now())} ms, ${S.entries?.length ?? 0} things in ${S.path || 'nowhere'}`);
})();
window.__pageReady = true;

if (MOCK) window.__finder = { S, go, render, rename, openMenu };
