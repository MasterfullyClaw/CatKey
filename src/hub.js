// The CatGPT app: your terminals (Claude Code and Codex too), the AI apps and their chats,
// and what you made for them (screenshots, drawings, recordings, files), in one window.

import { Terminal } from './vendor/xterm/xterm.js';
import { FitAddon } from './vendor/xterm/addon-fit.js';
import { WebLinksAddon } from './vendor/xterm/addon-web-links.js';
import { Unicode11Addon } from './vendor/xterm/addon-unicode11.js';

const T = window.__TAURI__;
const MOCK = !T;
const MAC = /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent) || new URLSearchParams(location.search).get('mac') === '1';
const invoke = (cmd, args) => (MOCK ? Promise.resolve(window.__hubMock?.(cmd, args)) : T.core.invoke(cmd, args));
const listen = (ev, fn) => (MOCK ? null : T.event.listen(ev, fn));
const $ = (s, el = document) => el.querySelector(s);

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
const svg = (d) => `<svg viewBox="0 0 24 24">${d}</svg>`;
const I = {
  shell: svg('<rect x="3.5" y="4.5" width="17" height="15" rx="3"/><path d="m7.5 9.5 3 2.5-3 2.5M12.5 15h4"/>'),
  claude: svg('<path d="M12 3.5v4M12 16.5v4M3.5 12h4M16.5 12h4M6 6l2.8 2.8M15.2 15.2 18 18M6 18l2.8-2.8M15.2 8.8 18 6"/>'),
  codex: svg('<path d="M8 7 3.5 12 8 17M16 7l4.5 5-4.5 5M13.5 5l-3 14"/>'),
  x: svg('<path d="M7 7l10 10M17 7L7 17"/>'),
  chev: svg('<path d="m6 9 6 6 6-6"/>'),
  folder: svg('<path d="M3.5 7a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/>'),
  clear: svg('<path d="M5 7h14M9 7V5h6v2M7 7l1 12h8l1-12"/>'),
  restart: svg('<path d="M4.5 12a7.5 7.5 0 1 0 2.2-5.3M4.5 4.5v3.5H8"/>'),
  close: svg('<path d="M7 7l10 10M17 7L7 17"/>'),
  send: svg('<path d="M4 12 20 4l-6 16-2.5-6.5z"/><path d="m11.5 13.5 3-3"/>'),
  eye: svg('<path d="M2.5 12s3.5-6.5 9.5-6.5 9.5 6.5 9.5 6.5-3.5 6.5-9.5 6.5S2.5 12 2.5 12z"/><circle cx="12" cy="12" r="3"/>'),
  check: svg('<path d="M5 12.5l4.5 4.5L19 7.5"/>'),
  plus: svg('<path d="M12 5v14M5 12h14"/>'),
  trash: svg('<path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3"/>'),
  copy: svg('<rect x="8.5" y="8.5" width="11" height="11" rx="2.5"/><path d="M15.5 8.5V6.5a2 2 0 0 0-2-2h-7a2 2 0 0 0-2 2v7a2 2 0 0 0 2 2h2"/>'),
  open: svg('<path d="M14 4.5h5.5V10M19.5 4.5 11 13M18 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4"/>'),
  file: svg('<path d="M7 3.5h6.5L18 8v11a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 6 19V5a1.5 1.5 0 0 1 1-1.5z"/><path d="M13 3.5V8h5"/>'),
  camera: svg('<path d="M4 8.5a2 2 0 0 1 2-2h2l1.5-2h5l1.5 2h2a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z"/><circle cx="12" cy="13" r="3.5"/>'),
  rec: svg('<circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="3.5" fill="currentColor"/>'),
  stop: svg('<rect x="7" y="7" width="10" height="10" rx="2" fill="currentColor"/>'),
  pen: svg('<path d="M4 20l4.2-1 10.4-10.4a2.1 2.1 0 0 0-3-3L5.2 16 4 20z"/><path d="M13.8 7.4l2.8 2.8"/>'),
  note: svg('<path d="M6 3.5h9l4 4v12a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 5 19.5V5a1.5 1.5 0 0 1 1-1.5z"/><path d="M9 11h6M9 14.5h6M9 8h3"/>'),
  refresh: svg('<path d="M19.5 12a7.5 7.5 0 1 1-2.2-5.3M19.5 4.5v3.5H16"/>'),
};
const MOD = MAC ? '⌘' : 'Ctrl+Shift+';

// ------------------------------------------------------------------ colours and settings

function dress() {
  let u = {};
  try { u = JSON.parse(localStorage.getItem('catkey.ui.now') || 'null') || {}; } catch { /* defaults */ }
  const v = u.vars || {};
  for (const k of ['--ac', '--act', '--acs', '--glow', '--aci']) if (v[k]) document.documentElement.style.setProperty(k, v[k]);
  for (const r of TERMS.values()) r.term.options.theme = themeFor(P.theme);
}
const PREFS_KEY = 'catkey.hub';
const P = (() => {
  const d = { theme: 'cat', font: 'geist', size: 13.5, line: 1.3, cursor: 'bar', blink: true, shell: '', folded: false, shut: {}, view: 'terminal', order: [] };
  try { return { ...d, ...JSON.parse(localStorage.getItem(PREFS_KEY) || '{}') }; } catch { return d; }
})();
const saveP = () => { try { localStorage.setItem(PREFS_KEY, JSON.stringify(P)); } catch { /* fine */ } };
const FONTS = {
  geist: { name: 'Geist Mono', css: "'Geist Mono', ui-monospace, monospace" },
  system: MAC ? { name: 'SF Mono', css: "'SF Mono', Menlo, Monaco, monospace" } : { name: 'Cascadia Mono', css: "'Cascadia Mono', 'Cascadia Code', Consolas, monospace" },
  jetbrains: { name: 'JetBrains Mono', css: "'JetBrains Mono', 'Geist Mono', ui-monospace, monospace" },
  menlo: MAC ? { name: 'Menlo', css: 'Menlo, monospace' } : { name: 'Consolas', css: 'Consolas, monospace' },
};
const css = (k) => getComputedStyle(document.documentElement).getPropertyValue(k).trim();
/** Colours picked to read well: soft, not neon, with your cat's colour for the cursor. */
function themeFor(name) {
  const ac = css('--ac') || '#FF8CC6';
  const base = {
    cat: { bg: '#08080A', fg: '#E9E9EE', dim: '#2A2A31' },
    midnight: { bg: '#0B0D18', fg: '#DCE2F5', dim: '#232843' },
    ember: { bg: '#110B08', fg: '#F2E6DA', dim: '#33231B' },
    paper: { bg: '#FBF8F3', fg: '#2A2630', dim: '#E7E1D8' },
  }[name] || { bg: '#08080A', fg: '#E9E9EE', dim: '#2A2A31' };
  const light = name === 'paper';
  document.documentElement.style.setProperty('--term', base.bg);
  return light ? {
    background: base.bg, foreground: base.fg, cursor: ac, cursorAccent: base.bg, selectionBackground: `${ac}55`,
    black: '#2A2630', red: '#C4314B', green: '#2E8B57', yellow: '#A66A00', blue: '#2F5FC4', magenta: '#A93C8F', cyan: '#1C7F8C', white: '#B9B2A8',
    brightBlack: '#6B6470', brightRed: '#D9475F', brightGreen: '#38A169', brightYellow: '#B7791F', brightBlue: '#3D72D9', brightMagenta: '#C153A6', brightCyan: '#2193A3', brightWhite: '#8A8278',
  } : {
    background: base.bg, foreground: base.fg, cursor: ac, cursorAccent: base.bg, selectionBackground: `${ac}55`, selectionForeground: undefined,
    black: base.dim, red: '#FF7A8A', green: '#8BE3A8', yellow: '#FFD580', blue: '#86B6FF', magenta: '#F3A2DF', cyan: '#7FE3EA', white: '#D9D9E0',
    brightBlack: '#6E6E7A', brightRed: '#FF98A5', brightGreen: '#A8F0C0', brightYellow: '#FFE3A3', brightBlue: '#A6C9FF', brightMagenta: '#F8BEE8', brightCyan: '#A3EEF2', brightWhite: '#FFFFFF',
  };
}
const termOpts = () => ({
  fontFamily: (FONTS[P.font] || FONTS.geist).css, fontSize: P.size, lineHeight: P.line, letterSpacing: 0,
  cursorStyle: P.cursor, cursorBlink: P.blink, cursorInactiveStyle: 'outline', theme: themeFor(P.theme),
  allowProposedApi: true, scrollback: 10000, minimumContrastRatio: 4.5, smoothScrollDuration: 90,
  macOptionIsMeta: true, rightClickSelectsWord: false, drawBoldTextInBrightColors: false, fontWeightBold: '600',
});

// ------------------------------------------------------------------ terminals

const TERMS = new Map(); // id → { info, term, fit, el, title }
let CUR = null;
let VIEW = P.view || 'terminal';
const home = (p) => String(p || '').replace(/^(\/Users\/[^/]+|\/home\/[^/]+|[A-Za-z]:\\Users\\[^\\]+)/, '~');
const base = (p) => { const s = String(p || '').replace(/[\\/]+$/, ''); if (/^(\/Users\/[^/]+|[A-Za-z]:\\Users\\[^\\]+)$/.test(s)) return 'Home'; return s.split(/[\\/]/).pop() || s || 'Home'; };
const agentOf = (r) => (r.info.kind !== 'shell' ? r.info.kind : /claude/i.test(r.title || '') ? 'claude' : /codex/i.test(r.title || '') ? 'codex' : null);
const nameOf = (r) => (r.info.kind === 'shell' && r.title && !r.renamed ? r.title : r.info.name);

function toBytes(m) {
  if (m instanceof ArrayBuffer) return new Uint8Array(m);
  if (ArrayBuffer.isView(m)) return new Uint8Array(m.buffer, m.byteOffset, m.byteLength);
  if (Array.isArray(m)) return Uint8Array.from(m);
  return m;
}
function channel(r) {
  if (MOCK) return { mock: true, onmessage: (m) => r.term.write(toBytes(m)) };
  const ch = new T.core.Channel();
  ch.onmessage = (m) => r.term.write(toBytes(m));
  return ch;
}

function screen() {
  const el = h('div', { class: 'scr', hidden: true });
  $('#screens').append(el);
  const term = new Terminal(termOpts());
  const fit = new FitAddon();
  term.loadAddon(fit);
  term.loadAddon(new WebLinksAddon((e, uri) => { e.preventDefault?.(); invoke('open_link', { url: uri }).catch(() => toast('Only https links open from here.')); }));
  try { term.loadAddon(new Unicode11Addon()); term.unicode.activeVersion = '11'; } catch { /* fine */ }
  term.open(el);
  const r = { info: null, term, fit, el, title: '' };
  term.onData((d) => { if (r.info) invoke('term_write', { id: r.info.id, data: d }).catch(() => {}); });
  term.onTitleChange((t) => { r.title = t; renderList(); if (CUR === r) renderTitle(); });
  term.attachCustomKeyEventHandler((e) => keyInTerm(e, r));
  el.addEventListener('contextmenu', (e) => { e.preventDefault(); termMenu(e, r); });
  return r;
}

async function newTerm(kind = 'shell', opts = {}) {
  const r = screen();
  show('terminal');
  pick(r);
  try {
    r.fit.fit();
    const info = await invoke('term_open', { kind, shell: opts.shell || P.shell || null, cwd: opts.cwd || (CUR?.info?.cwd && opts.here ? CUR.info.cwd : null), cols: r.term.cols, rows: r.term.rows, name: opts.name || null, onData: channel(r) });
    r.info = info;
    TERMS.set(info.id, r);
    P.order = [...P.order.filter((x) => x !== info.id), info.id];
    saveP();
    renderList(); renderTitle();
    r.term.focus();
    return r;
  } catch (e) {
    r.el.remove();
    r.term.dispose();
    CUR = null;
    toast(String(e));
    renderAll();
    return null;
  }
}

async function attachAll() {
  const list = (await invoke('term_list').catch(() => [])) || [];
  for (const info of list) {
    const r = screen();
    r.info = info;
    TERMS.set(info.id, r);
    await invoke('term_attach', { id: info.id, onData: channel(r) }).catch(() => {});
  }
}

function pick(r) {
  CUR = r;
  for (const x of [...TERMS.values(), r]) x.el.hidden = x !== r;
  requestAnimationFrame(() => { fitNow(); r.term.focus(); });
  renderList(); renderTitle(); renderEnded();
}
let fitT = 0;
function fitNow() {
  const r = CUR;
  if (!r || VIEW !== 'terminal' || r.el.hidden) return;
  try { r.fit.fit(); } catch { return; }
  clearTimeout(fitT);
  fitT = setTimeout(() => { if (r.info) invoke('term_resize', { id: r.info.id, cols: r.term.cols, rows: r.term.rows }).catch(() => {}); }, 60);
}
new ResizeObserver(() => fitNow()).observe($('#screens'));

async function closeTerm(r, ask = true) {
  if (!r?.info) return;
  if (ask && r.info.alive && r.busyNow && !confirmTwice(`close-${r.info.id}`, `${nameOf(r)} is still working. Close it anyway? Press again.`)) return;
  await invoke('term_close', { id: r.info.id }).catch(() => {});
  TERMS.delete(r.info.id);
  r.term.dispose();
  r.el.remove();
  const next = [...TERMS.values()].pop() || null;
  if (CUR === r) { CUR = null; if (next) pick(next); }
  renderAll();
}
async function restart(r) {
  if (!r?.info) return;
  const { kind, cwd, shell, name } = r.info;
  await closeTerm(r, false);
  newTerm(kind, { cwd, shell, name: r.renamed ? name : null });
}
const confirmed = new Map();
function confirmTwice(key, msg) {
  const t = confirmed.get(key);
  if (t && performance.now() - t < 3500) { confirmed.delete(key); return true; }
  confirmed.set(key, performance.now());
  toast(msg);
  return false;
}

function copySel(r) {
  const s = r.term.getSelection();
  if (!s) return false;
  invoke('widgets_copy', { text: s }).catch(() => navigator.clipboard?.writeText(s));
  r.term.clearSelection();
  toast('Copied');
  return true;
}
async function pasteInto(r) {
  const t = (await invoke('read_clipboard').catch(() => null)) ?? (await navigator.clipboard?.readText?.().catch(() => '')) ?? '';
  if (t) r.term.paste(t);
}

/** The window's own keys, before the terminal gets them (everything else goes to the shell). */
function keyInTerm(e, r) {
  if (e.type !== 'keydown') return true;
  const k = e.key.toLowerCase();
  if (MAC) {
    if (!e.metaKey || e.ctrlKey || e.altKey) return true;
    if (k === 't') { newTerm(e.shiftKey ? 'claude' : 'shell', { here: true }); return false; }
    if (k === 'w') { closeTerm(r); return false; }
    if (k === 'k') { r.term.clear(); return false; }
    if (/^[1-9]$/.test(k)) { selectNth(Number(k)); return false; }
    if (e.key === '[' || e.key === '{') { cycle(-1); return false; }
    if (e.key === ']' || e.key === '}') { cycle(1); return false; }
    if (k === 'b') { fold(); return false; }
    return true; // ⌘C and ⌘V do what they always do
  }
  // Windows: Ctrl+C copies when something is picked (otherwise it stops the program), Ctrl+V
  // pastes, and the window's own keys take Shift like Windows Terminal's.
  if (e.ctrlKey && !e.altKey && !e.shiftKey && k === 'c' && r.term.hasSelection()) { copySel(r); e.preventDefault(); return false; }
  if (e.ctrlKey && !e.altKey && k === 'v') { e.preventDefault(); pasteInto(r); return false; }
  if (e.ctrlKey && e.key === 'Tab') { cycle(e.shiftKey ? -1 : 1); e.preventDefault(); return false; }
  if (e.ctrlKey && e.shiftKey && !e.altKey) {
    if (k === 'c') { copySel(r); return false; }
    if (k === 't') { newTerm('shell', { here: true }); return false; }
    if (k === 'w') { closeTerm(r); return false; }
    if (k === 'k') { r.term.clear(); return false; }
    if (k === 'b') { fold(); return false; }
  }
  if (e.ctrlKey && e.altKey && /^[1-9]$/.test(k)) { selectNth(Number(k)); return false; }
  return true;
}
const ordered = () => {
  const all = [...TERMS.values()];
  const groups = new Map();
  for (const r of all) { const g = base(r.info.cwd); if (!groups.has(g)) groups.set(g, []); groups.get(g).push(r); }
  return [...groups.values()].flat();
};
function selectNth(n) { const r = ordered()[n - 1]; if (r) { show('terminal'); pick(r); } }
function cycle(d) { const all = ordered(); if (!all.length) return; const i = all.indexOf(CUR); show('terminal'); pick(all[(i + d + all.length) % all.length]); }

function termMenu(e, r) {
  menuAt(e.clientX, e.clientY, [
    ['Copy', I.copy, () => copySel(r), r.term.hasSelection() ? '' : null],
    ['Paste', I.copy, () => pasteInto(r)],
    ['Select all', null, () => r.term.selectAll()],
    ['Clear', I.clear, () => r.term.clear(), MAC ? '⌘K' : 'Ctrl+Shift+K'],
    '-',
    ['Show the folder in Cat Finder', I.folder, () => invoke('finder_open', { path: r.info?.cwd })],
    ['Restart', I.restart, () => restart(r)],
    ['Close', I.close, () => closeTerm(r), MAC ? '⌘W' : 'Ctrl+Shift+W'],
  ]);
}

// Files dropped on a terminal: their paths, ready to use.
if (!MOCK) {
  const wv = T.webviewWindow?.getCurrentWebviewWindow?.() || T.webview?.getCurrentWebview?.();
  wv?.onDragDropEvent?.((ev) => {
    const d = ev.payload || {};
    const box = $('#v-terminal');
    if (VIEW !== 'terminal' || !CUR) return;
    if (d.type === 'enter' || d.type === 'over') box.classList.add('drop');
    else if (d.type === 'leave') box.classList.remove('drop');
    else if (d.type === 'drop') {
      box.classList.remove('drop');
      const q = (p) => (MAC ? `'${p.replace(/'/g, "'\\''")}'` : `"${p}"`);
      if (d.paths?.length) { CUR.term.paste(`${d.paths.map(q).join(' ')} `); CUR.term.focus(); }
    }
  });
}

// ------------------------------------------------------------------ the side

function renderList() {
  const box = $('#terms');
  box.textContent = '';
  const all = [...TERMS.values()].filter((r) => r.info);
  if (!all.length) { box.append(h('div', { class: 'empty-t', text: 'No terminals yet. Start one below.' })); return; }
  const groups = new Map();
  for (const r of all) { const g = base(r.info.cwd); if (!groups.has(g)) groups.set(g, []); groups.get(g).push(r); }
  for (const [g, list] of groups) {
    const shut = !!P.shut[g];
    const grp = h('div', { class: `grp${shut ? ' shut' : ''}` },
      h('button', { class: 'gh', type: 'button', title: list[0].info.cwd, onclick: () => { P.shut[g] = !shut; saveP(); renderList(); } },
        h('span', { html: I.chev, style: { display: 'contents' } }), h('span', { text: g }), h('em', { text: String(list.length), style: { fontStyle: 'normal' } })),
      h('div', { class: 'tl' }, ...list.map((r) => {
        const ag = agentOf(r);
        const st = !r.info.alive ? 'Ended' : r.busyNow ? (ag ? `${ag === 'claude' ? 'Claude' : 'Codex'} is working…` : 'Working…') : home(r.info.cwd);
        return h('div', { class: `ti ${ag || 'shell'}${CUR === r && VIEW === 'terminal' ? ' on' : ''}`, role: 'listitem', tabindex: '0', title: `${nameOf(r)} · ${r.info.cwd}`,
          onclick: () => { show('terminal'); pick(r); }, oncontextmenu: (e) => { e.preventDefault(); termMenu(e, r); } },
          h('span', { class: 'k', html: I[ag || 'shell'] }),
          h('span', { class: 'nm' }, h('b', { text: nameOf(r) }), h('small', { text: st })),
          h('span', { class: `dot${!r.info.alive ? ' dead' : r.busyNow ? ' busy' : ''}` }),
          h('button', { class: 'x', type: 'button', title: 'Close', 'aria-label': 'Close', html: I.x, onclick: (e) => { e.stopPropagation(); closeTerm(r); } }));
      })));
    box.append(grp);
  }
}

function renderTitle() {
  const t = $('#title'), tools = $('#tools');
  t.textContent = ''; tools.textContent = '';
  const tb = (label, ic, fn, cls = '', tip = '') => h('button', { class: `tb ${cls}`, type: 'button', title: tip || label, onclick: fn }, h('span', { html: ic, style: { display: 'contents' } }), h('span', { text: label }));
  if (VIEW === 'terminal' && CUR?.info) {
    const r = CUR;
    const b = h('b', { text: nameOf(r), title: 'Double-click to rename', ondblclick: () => rename(b, r) });
    t.append(b, h('small', { text: home(r.info.cwd) }));
    tools.append(tb('Clear', I.clear, () => r.term.clear(), '', MAC ? 'Clear (⌘K)' : 'Clear (Ctrl+Shift+K)'), tb('Restart', I.restart, () => restart(r)), tb('Close', I.close, () => closeTerm(r), 'warn', MAC ? 'Close (⌘W)' : 'Close (Ctrl+Shift+W)'));
  } else if (VIEW === 'terminal') {
    t.append(h('b', { text: 'Terminals' }));
  } else if (VIEW === 'captures') {
    t.append(h('b', { text: 'What you made' }), h('small', { text: `${CAP.items.length} things` }));
    const all = CAP.items.length && CAP.items.every((i) => CAP.pick.has(i.id));
    const area = areaOn();
    tools.append(
      tb('Screenshot', I.camera, () => capture('catgpt_shot', { area }), '', area ? 'A screenshot of the area you drag around' : 'A screenshot of the whole screen'),
      tb(CAP.recording ? 'Stop' : 'Record', CAP.recording ? I.stop : I.rec, () => capture('catgpt_record', { on: !CAP.recording, area }), CAP.recording ? 'warn' : '', area ? 'A light video of the area you drag around' : 'A light video of the screen'),
      // What the two take: the whole screen, or just the part you drag around.
      h('span', { class: 'tb-seg', role: 'radiogroup', 'aria-label': 'What screenshots and recordings take' },
        ...[[false, 'Screen', 'The whole screen'], [true, 'Area', 'Just the part of the screen you drag around']].map(([a, text, title]) =>
          h('button', { class: area === a ? 'on' : '', type: 'button', role: 'radio', 'aria-checked': String(area === a), title, text,
            onclick: () => { try { localStorage.setItem('catkey.catgpt.area', a ? '1' : '0'); } catch { /* fine */ } renderTitle(); } }))),
      tb('Note', I.note, (e) => peek(null, e.currentTarget), '', 'Words of your own: a note that goes with what you send'),
      tb('Files', I.plus, () => invoke('catgpt_pick_files').then(loadCaptures).catch((e) => toast(String(e))), '', 'Add files'),
      h('span', { class: 'tsep' }),
      tb(all ? 'None' : 'All', I.check, () => { CAP.pick = all ? new Set() : new Set(CAP.items.map((i) => i.id)); renderCaptures(); }),
      CAP.pick.size ? tb(`Copy ${CAP.pick.size}`, I.copy, copyPicked, '', 'Copy the picked ones, to paste anywhere: pictures and files as files, notes as words') : null,
      CAP.pick.size ? tb(`Delete ${CAP.pick.size}`, I.trash, delPicked, 'warn') : null,
      tb('Folder', I.folder, () => invoke('catgpt_open_folder').catch(() => {})));
  } else {
    t.append(h('b', { text: 'Chats & AI apps' }));
    tools.append(tb('Refresh', I.refresh, loadChats));
  }
}
function rename(b, r) {
  b.contentEditable = 'true';
  b.focus();
  document.getSelection().selectAllChildren(b);
  const done = (keep) => {
    b.contentEditable = 'false';
    const n = b.textContent.trim();
    if (keep && n) { r.info.name = n; r.renamed = true; invoke('term_rename', { id: r.info.id, name: n }).catch(() => {}); }
    renderTitle(); renderList(); r.term.focus();
  };
  b.onkeydown = (e) => { if (e.key === 'Enter') { e.preventDefault(); done(true); } if (e.key === 'Escape') done(false); e.stopPropagation(); };
  b.onblur = () => done(true);
}
function renderEnded() {
  const box = $('#ended');
  const r = CUR;
  box.textContent = '';
  box.hidden = !(VIEW === 'terminal' && r?.info && !r.info.alive);
  if (box.hidden) return;
  box.append(h('span', { text: `${nameOf(r)} ended${r.info.code != null ? ` (code ${r.info.code})` : ''}.` }),
    h('button', { class: 'tb', type: 'button', text: 'Start it again', onclick: () => restart(r) }),
    h('button', { class: 'tb', type: 'button', text: 'Close', onclick: () => closeTerm(r, false) }));
}
function hello() {
  const box = $('#screens');
  let el = $('.hello', box);
  if (TERMS.size) { el?.remove(); return; }
  if (el) return;
  el = h('div', { class: 'hello' }, h('div', { class: 'hello-in' },
    h('span', { class: 'logo', style: { width: '54px', height: '54px', borderRadius: '16px', display: 'inline-grid' }, html: $('.logo').innerHTML }),
    h('h2', { text: 'Your terminal, the cat way' }),
    h('p', { text: MAC ? 'Your own shell, with your PATH, your tools and your history. Start Claude Code or Codex in one click. Drop files to type their paths.' : 'PowerShell (or the one you pick), with your tools and history. Start Claude Code or Codex in one click. Drop files to type their paths.' }),
    h('div', { class: 'starts' }, ...['shell', 'claude', 'codex'].map((k) => h('button', { class: 'st', type: 'button', onclick: () => newTerm(k) }, h('span', { html: I[k], style: { display: 'contents' } }), h('span', { text: k === 'shell' ? 'Terminal' : k === 'claude' ? 'Claude Code' : 'Codex' }))))));
  box.append(el);
}

function show(v) {
  VIEW = v;
  P.view = v; saveP();
  for (const id of ['captures', 'chats', 'terminal']) $(`#v-${id}`).hidden = id !== v;
  // The look (colours, font, size) is the terminals': its button shows only with them.
  $('#prefs').hidden = v !== 'terminal';
  for (const b of document.querySelectorAll('.ni')) b.classList.toggle('on', b.dataset.view === v);
  if (v === 'captures') loadCaptures();
  if (v === 'chats') loadChats();
  if (v === 'terminal') { hello(); if (CUR) pick(CUR); }
  renderList(); renderTitle(); renderEnded();
}
function renderAll() { hello(); renderList(); renderTitle(); renderEnded(); }
function fold(on = !P.folded) { P.folded = on; saveP(); $('#app').classList.toggle('folded', on); $('#expand').hidden = !on; setTimeout(fitNow, 320); }

// ------------------------------------------------------------------ what you made

const CAP = { items: [], apps: [], pick: new Set(), thumbs: new Map() };
async function loadCaptures() {
  const info = await invoke('catgpt_info').catch(() => null);
  if (!info) return;
  CAP.items = (info.items || []).slice();
  CAP.apps = info.apps || [];
  CAP.recording = !!info.recording;
  for (const id of [...CAP.pick]) if (!CAP.items.some((i) => i.id === id)) CAP.pick.delete(id);
  $('#n-captures').textContent = CAP.items.length ? String(CAP.items.length) : '';
  if (VIEW === 'captures') renderCaptures();
}
const ago = (s) => { const d = Date.now() / 1000 - s; return d < 60 ? 'just now' : d < 3600 ? `${Math.round(d / 60)} min ago` : d < 86400 ? `${Math.round(d / 3600)} h ago` : new Date(s * 1000).toLocaleDateString(); };
const KIND = { shot: 'Screenshot', canvas: 'Drawing', rec: 'Recording', note: 'Note', file: 'File' };
function cgPrefs() {
  const d = { app: 'claude', now: false, video: false, use: { claude: true, chatgpt: true, gemini: true }, open: { claude: 'app', chatgpt: 'app' } };
  try { const p = { ...d, ...JSON.parse(localStorage.getItem('catkey.catgpt') || '{}') }; p.open = { ...d.open, ...(p.open || {}) }; return p; } catch { return d; }
}
const AI = { claude: 'Claude', chatgpt: 'ChatGPT', gemini: 'Gemini' };
const webFor = (p, app) => app === 'gemini' || p.open?.[app] === 'web';
function renderCaptures() {
  const box = $('#v-captures');
  const keepText = $('#ask')?.value || '';
  box.textContent = '';
  renderTitle();
  const wrap = h('div', { class: 'caps' });
  if (!CAP.items.length) wrap.append(h('div', { class: 'nothing', text: 'Nothing yet. Take a screenshot, draw on the screen or record from the island (CatGPT), or add files here.' }));
  else {
    wrap.append(h('div', { class: 'caps-h' }, h('span', { text: CAP.pick.size ? `${CAP.pick.size} picked: they go with your message` : 'Click the ones to send. Nothing picked sends just your words.' })));
    const grid = h('div', { class: 'grid' });
    for (const it of CAP.items) {
      const on = CAP.pick.has(it.id);
      const isPic = ['shot', 'canvas', 'rec'].includes(it.kind) || /\.(png|jpe?g|gif|webp|bmp)$/i.test(it.name);
      const pic = h('div', { class: `pic${it.kind === 'note' ? ' note' : isPic ? '' : ' file'}`, text: it.kind === 'note' ? it.text : null, html: it.kind !== 'note' && !isPic ? I.file : null });
      if (isPic) {
        const u = CAP.thumbs.get(it.id);
        if (u) pic.style.backgroundImage = `url("${u}")`;
        else invoke('catgpt_image', { id: it.id, frame: it.kind === 'rec' ? 0 : null }).then((x) => { if (x) { CAP.thumbs.set(it.id, x); pic.style.backgroundImage = `url("${x}")`; } }).catch(() => {});
      }
      const note = it.kind === 'note';
      const editable = isPic || it.kind === 'rec' || /\.(mp4|webm|mov)$/i.test(it.name);
      const toggle = () => { if (CAP.pick.has(it.id)) CAP.pick.delete(it.id); else CAP.pick.add(it.id); renderCaptures(); };
      grid.append(h('div', { class: `cap${on ? ' on' : ''}${note ? ' is-note' : ''}`, role: note ? 'button' : 'checkbox', 'aria-checked': note ? null : String(on), tabindex: '0',
        title: note ? 'Click to read and edit it · the circle picks it' : null,
        onclick: (e) => (note ? peek(it, e.currentTarget) : toggle()),
        ondblclick: () => (note ? null : invoke('catgpt_open_item', { id: it.id, reveal: false }).catch((e) => toast(String(e)))) },
        pic, h('span', { class: 'ck', html: I.check, onclick: note ? (e) => { e.stopPropagation(); toggle(); } : null }), h('span', { class: 'tag', text: KIND[it.kind] || it.kind }),
        !note ? h('span', { class: 'tbtns' },
          editable ? h('button', { class: 'look', type: 'button', title: 'Edit: draw and write on it' + (it.kind === 'rec' || !isPic ? ', trim it' : ''), html: I.pen, onclick: (e) => { e.stopPropagation(); invoke('editor_open', { id: it.id }).catch((err) => toast(String(err))); } }) : null,
          h('button', { class: 'look', type: 'button', title: 'Look at it', html: I.eye, onclick: (e) => { e.stopPropagation(); invoke('catgpt_open_item', { id: it.id, reveal: false }).catch((err) => toast(String(err))); } })) : null,
        h('div', { class: 'meta' }, h('b', { text: it.kind === 'note' ? (it.text || '').split('\n')[0] : it.name }), h('small', { text: `${ago(it.added)}${it.sent ? ' · sent' : ''}${it.secs ? ` · ${Math.round(it.secs)} s` : ''}` }))));
    }
    wrap.append(grid);
  }
  // Ask, with what you picked.
  const p = cgPrefs();
  const known = CAP.apps.length ? CAP.apps : [{ id: 'claude', installed: true }, { id: 'chatgpt', installed: true }, { id: 'gemini', installed: true }];
  const choices = known.filter((a) => p.use?.[a.id] !== false);
  const def = choices.find((a) => a.id === (P.ai || p.app)) || choices[0] || { id: 'claude' };
  const ask = h('textarea', { id: 'ask', rows: '1', placeholder: CAP.pick.size ? 'Ask about them (or leave it blank)…' : `Ask ${AI[def.id] || def.id} anything…`,
    oninput: () => { ask.style.height = 'auto'; ask.style.height = `${Math.min(160, ask.scrollHeight)}px`; },
    onkeydown: (e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); sendNow(def.id); } } });
  ask.value = keepText;
  const split = h('div', { class: 'split' },
    h('button', { class: 'send', type: 'button', onclick: () => sendNow(def.id) }, h('span', { html: I.send, style: { display: 'contents' } }), h('span', { text: AI[def.id] || def.id })),
    h('button', { class: 'more', type: 'button', title: 'Another AI, or a chat that’s going', html: I.chev, onclick: (e) => {
      const r = e.currentTarget.getBoundingClientRect();
      menuAt(r.right - 240, r.top - 10, [
        { head: 'A new chat in' }, ...choices.map((a) => [AI[a.id] || a.id, null, () => { P.ai = a.id; saveP(); sendNow(a.id); }, !ready(a.id) ? 'connect it' : a.id === def.id ? 'default' : '']),
        ...(def.id !== 'gemini' ? [{ head: `In ${AI[def.id]}` }, ['The chat that’s open', null, () => sendNow(def.id, 'open')]] : []),
      ], true);
    } }));
  wrap.append(h('div', { class: 'compose' }, h('div', { class: 'compose-in' }, ask, split),
    h('div', { class: 'hint', text: `${CAP.pick.size ? `${CAP.pick.size} picked go with it` : 'Nothing picked: just your words'} · Enter sends, Shift+Enter for a new line${p.now ? '' : ` · it waits in ${AI[def.id] || 'the chat'} for you to press Enter`}` })));
  box.append(wrap);
}
const AI_GET = { claude: 'https://claude.ai/download', chatgpt: 'https://openai.com/chatgpt/download/' };
const AI_WEB = { claude: 'claude.ai', chatgpt: 'chatgpt.com', gemini: 'gemini.google.com' };
/** It can be reached: its app is on this computer, or it opens on the web. */
function ready(app) {
  if (webFor(cgPrefs(), app)) return true;
  if (!CAP.apps.length) return true;
  return !!CAP.apps.find((a) => a.id === app)?.installed;
}
async function sendNow(app, dest = 'new') {
  const p = cgPrefs();
  const text = $('#ask')?.value.trim() || '';
  if (!text && !CAP.pick.size) { toast('Pick something, or type a question.'); return; }
  if (!ready(app)) { connectBox(app, 'missing', () => sendNow(app, dest)); return; }
  toast(`Sending to ${AI[app] || app}…`);
  try {
    const msg = await invoke('catgpt_send', { req: { app, dest, ids: [...CAP.pick], exact: true, noShot: true, text, now: !!p.now, video: !!p.video, web: webFor(p, app) } });
    toast(msg || 'Sent');
    CAP.pick.clear();
    if ($('#ask')) $('#ask').value = '';
    loadCaptures();
  } catch (e) {
    const m = String(e);
    if (/didn.t (come to the front|open)|nothing was pasted|sign/i.test(m)) connectBox(app, 'signin', () => sendNow(app, dest));
    else toast(m);
  }
}
/** "Connect it first": its app isn't here, or it didn't take the message (not signed in). */
function connectBox(app, why, again) {
  document.querySelector('.connect')?.remove();
  const name = AI[app] || app;
  const missing = why === 'missing';
  const close = () => box.remove();
  const b = (label, fn, strong) => h('button', { class: `tb${strong ? ' strong' : ''}`, type: 'button', text: label, onclick: () => { close(); fn(); } });
  const box = h('div', { class: 'connect', role: 'dialog' },
    h('div', { class: 'cin' },
      h('b', { text: missing ? `Connect ${name} first` : `Is ${name} signed in?` }),
      h('p', { text: missing
        ? `${name}’s app isn’t on this computer${app === 'gemini' ? '' : ', and it isn’t set to open on the web'}. Get the app and sign in, or use ${AI_WEB[app]} in your browser (signed in there).`
        : `${name} didn’t take the message. Open it, sign in, and send again.` }),
      h('div', { class: 'cbs' },
        missing && AI_GET[app] ? b(`Get the ${name} app`, () => invoke('open_link', { url: AI_GET[app] }).catch(() => {}), true) : null,
        missing ? b(`Use ${AI_WEB[app]}`, () => {
          const q = cgPrefs(); q.open = { ...(q.open || {}), [app]: 'web' };
          try { localStorage.setItem('catkey.catgpt', JSON.stringify(q)); } catch { /* fine */ }
          again();
        }, !AI_GET[app]) : b(`Open ${name} to sign in`, () => invoke('hub_open_chat', { app, dest: 'new', web: webFor(cgPrefs(), app) }).catch(() => {}), true),
        !missing ? b('Send again', again) : null,
        b('Not now', () => {}))));
  box.addEventListener('click', (e) => { if (e.target === box) close(); });
  document.body.append(box);
}
const areaOn = () => { try { return localStorage.getItem('catkey.catgpt.area') === '1'; } catch { return false; } };
async function capture(cmd, args) {
  try {
    await invoke(cmd, args);
    if (cmd === 'catgpt_record') CAP.recording = !!args.on;
  } catch (e) { toast(String(e)); }
  loadCaptures(); renderTitle();
}
async function copyPicked() {
  try { toast(await invoke('catgpt_copy', { ids: [...CAP.pick] })); } catch (e) { toast(String(e)); }
}
// The peek editor: a note opens to read and edit, and goes away (keeping what you wrote) when
// the pointer leaves it. The first line is its headline.
let PEEK = null;
function peek(it, anchor) {
  peekClose(true);
  const r = anchor.getBoundingClientRect();
  const st = { id: it?.id || null, text: it?.text || '' };
  const ta = h('textarea', { spellcheck: 'true', placeholder: 'A headline on the first line…\nthen whatever you want to say.', onkeydown: (e) => { if (e.key === 'Escape') peekClose(); } });
  ta.value = st.text;
  const head = h('b', { text: ta.value.split('\n')[0] || (it ? 'Note' : 'New note') });
  ta.addEventListener('input', () => { st.text = ta.value; head.textContent = ta.value.split('\n')[0] || 'New note'; });
  let t = 0;
  const box = h('div', { class: 'peek', onpointerenter: () => clearTimeout(t), onpointerleave: () => { t = setTimeout(() => peekClose(), 420); } },
    h('div', { class: 'pk-top' }, head, h('small', { text: it ? 'Saved as you go' : 'Saved when you leave it' }), h('button', { class: 'tb', type: 'button', text: 'Done', onclick: () => peekClose() })), ta);
  document.body.append(box);
  const w = 380, hgt = 260;
  box.style.left = `${Math.max(10, Math.min(innerWidth - w - 10, r.left + r.width / 2 - w / 2))}px`;
  box.style.top = `${r.bottom + 8 + hgt > innerHeight ? Math.max(10, r.top - hgt - 8) : r.bottom + 8}px`;
  anchor.addEventListener('pointerleave', () => { t = setTimeout(() => { if (!box.matches(':hover')) peekClose(); }, 420); }, { once: true });
  PEEK = { box, st };
  setTimeout(() => { ta.focus(); ta.setSelectionRange(ta.value.length, ta.value.length); }, 30);
}
function peekClose(quiet) {
  if (!PEEK) return;
  const { box, st } = PEEK;
  PEEK = null;
  box.remove();
  const done = () => { if (!quiet) loadCaptures(); };
  if (st.id) invoke('catgpt_note_set', { id: st.id, text: st.text }).then(done).catch(done);
  else if (st.text.trim()) invoke('catgpt_note', { text: st.text }).then((n) => { if (n?.id) CAP.pick.add(n.id); done(); }).catch(done);
  else done();
}
async function delPicked() {
  const ids = [...CAP.pick];
  if (!ids.length || !confirmTwice('del', `Delete ${ids.length}? They go for good. Press again.`)) return;
  await invoke('catgpt_remove', { ids }).catch(() => {});
  CAP.pick.clear();
  loadCaptures();
}

// ------------------------------------------------------------------ chats and AI apps

const AV = { Claude: '#E7A27C', ChatGPT: '#7FE3B0', Gemini: '#8FB4FF', Perplexity: '#7FE3EA', Copilot: '#B9A6FF', Grok: '#E9E9EE', DeepSeek: '#86A8FF' };
async function loadChats() {
  const box = $('#v-chats');
  const [wins, info] = await Promise.all([invoke('hub_ai_windows').catch(() => []), invoke('catgpt_info').catch(() => null)]);
  if (VIEW !== 'chats') return;
  box.textContent = '';
  const wrap = h('div', { class: 'chats' });
  // The agents in your terminals.
  const agents = [...TERMS.values()].filter((r) => r.info && agentOf(r));
  wrap.append(h('section', {}, h('h3', { text: 'Agents in your terminals' }),
    agents.length ? h('div', { class: 'cards' }, ...agents.map((r) => {
      const ag = agentOf(r);
      return h('button', { class: 'cc', type: 'button', onclick: () => { show('terminal'); pick(r); } },
        h('span', { class: 'av', style: { background: ag === 'claude' ? AV.Claude : '#9FB6FF' }, html: I[ag] }),
        h('span', { class: 'tx' }, h('b', { text: nameOf(r) }), h('small', { text: home(r.info.cwd) })),
        h('span', { class: `st2${r.busyNow ? ' busy' : ''}`, text: !r.info.alive ? 'Ended' : r.busyNow ? 'Working' : 'Waiting' }));
    }))
      : h('div', { class: 'cards' }, h('button', { class: 'cc', type: 'button', onclick: () => newTerm('claude') }, h('span', { class: 'av', style: { background: AV.Claude }, html: I.claude }), h('span', { class: 'tx' }, h('b', { text: 'Start Claude Code' }), h('small', { text: 'In a new terminal' }))),
        h('button', { class: 'cc', type: 'button', onclick: () => newTerm('codex') }, h('span', { class: 'av', style: { background: '#9FB6FF' }, html: I.codex }), h('span', { class: 'tx' }, h('b', { text: 'Start Codex' }), h('small', { text: 'In a new terminal' }))))));
  // The AI apps open now (each window is usually a chat).
  wrap.append(h('section', {}, h('h3', { text: 'Open now' }),
    (wins || []).length ? h('div', { class: 'cards' }, ...wins.map((w) => h('button', { class: 'cc', type: 'button', onclick: () => invoke('hub_focus', { id: w.id }) },
      h('span', { class: 'av', style: { background: AV[w.app] || '#ccc' }, text: w.app[0] }),
      h('span', { class: 'tx' }, h('b', { text: w.title || w.app }), h('small', { text: w.app })), h('span', { class: 'st2', text: 'Open' }))))
      : h('p', { class: 'nothing', style: { padding: '6px 2px', textAlign: 'left' }, text: 'No AI app is open right now.' })));
  // Each AI: a new chat, the one that's open, the recent ones.
  const p = cgPrefs();
  const apps = (info?.apps || []).filter((a) => a.installed || webFor(p, a.id));
  const cols = h('div', { class: 'cards', style: { gridTemplateColumns: 'repeat(auto-fill, minmax(280px, 1fr))' } });
  for (const a of apps) {
    const name = AI[a.id] || a.name;
    const col = h('div', { class: 'ai-col' }, h('div', { class: 'hd' }, h('span', { class: 'av', style: { width: '28px', height: '28px', borderRadius: '8px', display: 'grid', placeItems: 'center', background: AV[name] || '#ccc', color: '#111', fontWeight: 700 }, text: name[0] }), h('b', { text: name }),
      h('button', { class: 'chip', type: 'button', text: 'New chat', onclick: () => invoke('hub_open_chat', { app: a.id, dest: 'new', web: webFor(p, a.id) }).catch((e) => toast(String(e))) })));
    if (a.id !== 'gemini') col.append(h('button', { class: 'row', type: 'button', onclick: () => invoke('hub_open_chat', { app: a.id, dest: 'open', web: webFor(p, a.id) }).catch((e) => toast(String(e))) }, h('span', { text: 'The chat that’s open' }), h('span', { html: I.open, style: { display: 'contents' } })));
    const rec = h('div', {});
    col.append(rec);
    invoke('catgpt_recent', { app: a.id }).then((list) => {
      for (const r of (list || []).slice(0, 8)) rec.append(h('button', { class: 'row', type: 'button', title: r.title, onclick: () => invoke('hub_open_chat', { app: a.id, dest: r.dest, web: webFor(p, a.id) }).catch((e) => toast(String(e))) }, h('span', { text: r.title }), h('span', { html: I.open, style: { display: 'contents' } })));
    }).catch(() => {});
    cols.append(col);
  }
  wrap.append(h('section', {}, h('h3', { text: 'Your AI apps' }), apps.length ? cols : h('p', { class: 'nothing', style: { padding: '6px 2px', textAlign: 'left' }, text: 'No AI app found. Claude, ChatGPT and Gemini open on the web if you set them to in Cat Key → CatGPT.' })));
  box.append(wrap);
  $('#n-chats').textContent = (wins || []).length ? String(wins.length) : '';
}

// ------------------------------------------------------------------ menus, settings, toast

const menu = $('#menu');
function menuAt(x, y, items, up = false) {
  menu.textContent = '';
  for (const it of items) {
    if (it === '-') { menu.append(h('div', { class: 'msep' })); continue; }
    if (it.head) { menu.append(h('div', { class: 'mh', text: it.head })); continue; }
    const [label, ic, fn, kb] = it;
    if (kb === null) continue;
    menu.append(h('button', { class: 'mi', type: 'button', onclick: () => { closeMenu(); fn(); } }, ic ? h('span', { html: ic, style: { display: 'contents' } }) : h('span', { style: { width: '15px' } }), h('span', { text: label }), kb ? h('small', { text: kb }) : null));
  }
  menu.hidden = false;
  const r = menu.getBoundingClientRect();
  menu.style.left = `${Math.max(8, Math.min(x, innerWidth - r.width - 8))}px`;
  menu.style.top = `${Math.max(8, Math.min(up ? y - r.height : y, innerHeight - r.height - 8))}px`;
  setTimeout(() => document.addEventListener('pointerdown', away, true), 0);
}
function away(e) { if (!menu.contains(e.target)) closeMenu(); }
function closeMenu() { menu.hidden = true; menu.classList.remove('prefs'); document.removeEventListener('pointerdown', away, true); }

let SHELLS = [];
$('#t-add').addEventListener('click', async (e) => {
  const r = e.currentTarget.getBoundingClientRect();
  if (!SHELLS.length) SHELLS = (await invoke('term_shells').catch(() => [])) || [];
  menuAt(r.left, r.bottom + 6, [
    { head: 'New' },
    ['Terminal', I.shell, () => newTerm('shell'), MAC ? '⌘T' : 'Ctrl+Shift+T'],
    ['Claude Code', I.claude, () => newTerm('claude'), MAC ? '⇧⌘T' : ''],
    ['Codex', I.codex, () => newTerm('codex')],
    ...(SHELLS.length > 1 ? [{ head: 'With' }, ...SHELLS.map((s) => [s.name, I.shell, () => newTerm('shell', { shell: s.id })])] : []),
    '-',
    ['In a folder…', I.folder, async () => { const f = await invoke('term_pick_folder').catch(() => null); if (f) newTerm('shell', { cwd: f }); }],
    ...(CUR?.info ? [['Here, next to this one', I.plus, () => newTerm('shell', { here: true })]] : []),
  ]);
});
for (const b of document.querySelectorAll('.st[data-kind]')) b.addEventListener('click', () => newTerm(b.dataset.kind));
for (const b of document.querySelectorAll('.ni')) b.addEventListener('click', () => show(b.dataset.view));

$('#prefs').title = 'The terminals’ look: colours, font, size, spacing, cursor';
$('#prefs').addEventListener('click', async (e) => {
  if (!SHELLS.length) SHELLS = (await invoke('term_shells').catch(() => [])) || [];
  const r = e.currentTarget.getBoundingClientRect();
  menu.textContent = '';
  menu.classList.add('prefs');
  const apply = () => { saveP(); for (const x of TERMS.values()) { Object.assign(x.term.options, { fontFamily: (FONTS[P.font] || FONTS.geist).css, fontSize: P.size, lineHeight: P.line, cursorStyle: P.cursor, cursorBlink: P.blink, theme: themeFor(P.theme) }); } fitNow(); };
  const sel = (opts, val, fn) => { const s = h('select', { onchange: () => fn(s.value) }); for (const [v, l] of opts) s.append(h('option', { value: v, text: l, selected: v === val })); return s; };
  const range = (min, max, step, val, fn) => h('input', { type: 'range', min, max, step, value: val, oninput: (ev) => fn(Number(ev.target.value)) });
  const sw = h('div', { class: 'swatches' }, ...[['cat', '#08080A'], ['midnight', '#0B0D18'], ['ember', '#110B08'], ['paper', '#FBF8F3']].map(([k, c]) => h('button', { class: `sw${P.theme === k ? ' on' : ''}`, type: 'button', title: k, style: { background: c }, onclick: (ev) => { P.theme = k; apply(); for (const s of sw.children) s.classList.toggle('on', s === ev.currentTarget); } })));
  menu.append(
    h('div', { class: 'mh', text: 'Look' }),
    h('label', {}, h('span', { text: 'Colours' }), sw),
    h('label', {}, h('span', { text: 'Font' }), sel(Object.entries(FONTS).map(([k, f]) => [k, f.name]), P.font, (v) => { P.font = v; apply(); })),
    h('label', {}, h('span', { text: 'Size' }), range(11, 20, 0.5, P.size, (v) => { P.size = v; apply(); })),
    h('label', {}, h('span', { text: 'Line spacing' }), range(1, 1.7, 0.05, P.line, (v) => { P.line = v; apply(); })),
    h('label', {}, h('span', { text: 'Cursor' }), sel([['bar', 'Bar'], ['block', 'Block'], ['underline', 'Underline']], P.cursor, (v) => { P.cursor = v; apply(); })),
    h('label', {}, h('span', { text: 'Cursor blinks' }), h('input', { type: 'checkbox', checked: P.blink, onchange: (ev) => { P.blink = ev.target.checked; apply(); } })),
    h('div', { class: 'mh', text: 'New terminals' }),
    h('label', {}, h('span', { text: 'Shell' }), sel([['', `${SHELLS[0]?.name || 'The usual'} (usual)`], ...SHELLS.slice(1).map((s) => [s.id, s.name])], P.shell, (v) => { P.shell = v; saveP(); })));
  menu.hidden = false;
  const mr = menu.getBoundingClientRect();
  menu.style.left = `${Math.max(8, r.right - mr.width)}px`;
  menu.style.top = `${r.bottom + 6}px`;
  setTimeout(() => document.addEventListener('pointerdown', away, true), 0);
});

let toastT = 0;
function toast(msg) {
  const t = $('#toast');
  t.textContent = msg;
  t.hidden = false;
  t.style.animation = 'none'; void t.offsetWidth; t.style.animation = '';
  clearTimeout(toastT);
  toastT = setTimeout(() => { t.hidden = true; }, 3200);
}

// The window's own buttons and keys.
$('#w-min').addEventListener('click', () => invoke('hub_window', { what: 'min' }));
$('#w-max').addEventListener('click', () => invoke('hub_window', { what: 'max' }));
$('#w-close').addEventListener('click', () => invoke('hub_window', { what: 'close' }));
$('#collapse').addEventListener('click', () => fold(true));
$('#expand').addEventListener('click', () => fold(false));
document.addEventListener('keydown', (e) => {
  if (e.target.closest?.('.xterm')) return;
  if (e.key === 'Escape' && !menu.hidden) { closeMenu(); return; }
  const mod = MAC ? e.metaKey : e.ctrlKey && e.shiftKey;
  if (mod && e.key.toLowerCase() === 't') { e.preventDefault(); newTerm('shell'); }
  if (mod && e.key.toLowerCase() === 'b') { e.preventDefault(); fold(); }
});

// ------------------------------------------------------------------ start

// Who's working: the list follows (and an agent that finishes shows it).
async function poll() {
  const list = (await invoke('term_list').catch(() => null)) || null;
  if (!list) return;
  let changed = false;
  for (const i of list) {
    const r = TERMS.get(i.id);
    if (!r) continue;
    if (r.busyNow !== i.busy || r.info.alive !== i.alive) changed = true;
    r.busyNow = i.busy;
    r.info = { ...r.info, alive: i.alive, code: i.code };
  }
  if (changed) { renderList(); renderEnded(); if (VIEW === 'chats') loadChats(); }
}
listen('ck://term-exit', (e) => { const r = TERMS.get(e.payload?.id); if (r) { r.info.alive = false; r.info.code = e.payload.code; renderList(); renderEnded(); } });
listen('ck://catgpt', () => loadCaptures());
listen('ck://hub-view', (e) => show(String(e.payload || 'terminal')));
listen('ck://hub-term', (e) => { if (e.payload) newTerm('shell', { cwd: String(e.payload) }); });
listen('ck://look', () => dress());
window.addEventListener('storage', (e) => { if (!e.key || e.key === 'catkey.ui.now') dress(); });
window.addEventListener('focus', () => { dress(); loadCaptures(); });

(async function start() {
  dress();
  if (P.folded) fold(true);
  await attachAll();
  const first = ordered()[0];
  const want = new URLSearchParams(location.search).get('view');
  show(want || VIEW || 'terminal');
  if (first) pick(first);
  renderAll();
  const at = await invoke('hub_take_cwd').catch(() => null);
  if (at) newTerm('shell', { cwd: at });
  loadCaptures();
  setInterval(poll, 1500);
  window.__hub = { TERMS, newTerm, show, P };
  invoke('page_log', { msg: 'catgpt app: page ready' }).catch(() => {});
})();
