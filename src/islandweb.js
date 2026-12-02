// The phone from the Cat Island: the address bar, back, forward, home and close around the
// web page (a separate window Rust lays over the screen area).
const T = window.__TAURI__;
const invoke = (cmd, args) => (T ? T.core.invoke(cmd, args) : Promise.resolve(null));
const listen = (ev, fn) => (T ? T.event.listen(ev, fn) : null);
const $ = (s) => document.querySelector(s);

function dress() {
  let u = {};
  try { u = JSON.parse(localStorage.getItem('catkey.ui.now') || 'null') || {}; } catch { /* defaults */ }
  for (const k of ['--ac', '--act', '--acs', '--glow']) if (u.vars?.[k]) document.documentElement.style.setProperty(k, u.vars[k]);
}
dress();
window.addEventListener('storage', (e) => { if (!e.key || e.key === 'catkey.ui.now') dress(); });
// The app also says so straight away when your cat or its colour changes (a window that's
// hidden can miss the storage event), and a window that comes up checks again.
window.__TAURI__?.event.listen('ck://look', () => dress());

const url = $('#url');
let now = '';
const pretty = (u) => { try { const x = new URL(u); return x.hostname.replace(/^www\./, '') + (x.pathname.length > 1 ? x.pathname : ''); } catch { return u; } };
listen('ck://islandweb', (e) => {
  const p = e.payload || {};
  now = p.url || now;
  if (document.activeElement !== url) url.value = pretty(now);
  $('#bar').classList.toggle('on', !!p.loading);
  if (p.title) document.title = p.title;
});
listen('ck://islandweb-open', () => { const ph = $('#phone'); ph.classList.remove('in'); void ph.offsetWidth; ph.classList.add('in'); });
url.addEventListener('focus', () => { url.value = now; url.select(); });
url.addEventListener('blur', () => { url.value = pretty(now); });
$('#addr').addEventListener('submit', (e) => { e.preventDefault(); if (url.value.trim()) { invoke('islandweb_go', { text: url.value.trim() }); url.blur(); } });
url.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); $('#addr').requestSubmit(); } });
$('#reload').addEventListener('click', () => invoke('islandweb_nav', { what: 'reload' }));
$('#back').addEventListener('click', () => invoke('islandweb_nav', { what: 'back' }));
$('#fwd').addEventListener('click', () => invoke('islandweb_nav', { what: 'forward' }));
$('#home').addEventListener('click', () => invoke('islandweb_nav', { what: 'home' }));
$('#browser').addEventListener('click', () => invoke('islandweb_nav', { what: 'browser' }));
$('#close').addEventListener('click', () => invoke('islandweb_close'));
$('#hide').addEventListener('click', () => invoke('islandweb_close'));
document.addEventListener('keydown', (e) => { if (e.key === 'Escape') invoke('islandweb_close'); });
