// The cat bow: a little bow peeking from the screen's edge where the app switcher opens.
// Hovering it is the same as resting the pointer at that spot (the switcher watches the
// pointer by itself), so this page only turns the bow to its edge and takes the cat's colour.

const T = window.__TAURI__;
const EDGES = ['top', 'bottom', 'left', 'right'];

function face(edge) {
  document.body.className = EDGES.includes(edge) ? edge : 'top';
  document.body.classList.add('peek');
  setTimeout(() => document.body.classList.remove('peek'), 1200);
}

function paint() {
  let u = {};
  try { u = JSON.parse(localStorage.getItem('catkey.ui.now') || 'null') || {}; } catch { /* default colours */ }
  const ac = u.vars?.['--ac'];
  const act = u.vars?.['--act'];
  if (ac) for (const id of ['l', 'r']) document.getElementById(id).setAttribute('fill', ac);
  if (act) document.getElementById('k').setAttribute('fill', act);
}

paint();
if (T) {
  T.core.invoke('bow_edge').then(face).catch(() => {});
  T.event.listen('ck://bow', (e) => face(e.payload));
  window.addEventListener('storage', paint);
}
