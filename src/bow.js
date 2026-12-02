// The app switcher's marker: where the switcher opens, a bit of cat peeks in from the screen's
// edge, either the paw (palm side, toe beans showing) or the curve of the cat's back with its
// tail. Hovering it is the same as resting the pointer at that spot (the switcher watches the
// pointer by itself), so this page only turns it to its edge and dresses it in the cat's
// fur, outline and toe beans.

import { furOf, beanFor } from './fur.js';

export { beanFor };
const T = window.__TAURI__;
const EDGES = ['top', 'bottom', 'left', 'right'];
let edge = 'top';

function face(e) {
  edge = EDGES.includes(e) ? e : 'top';
  dress();
  document.body.classList.add('peek');
  setTimeout(() => document.body.classList.remove('peek'), 1200);
}

function dress() {
  let u = {};
  try { u = JSON.parse(localStorage.getItem('catkey.ui.now') || 'null') || {}; } catch { /* default colours */ }
  const { fur, line, bean, stripes } = furOf(u);
  const set = (sel, attr, v) => document.querySelectorAll(sel).forEach((el) => el.setAttribute(attr, v));
  set('.fur-fill', 'fill', fur);
  set('.line-fill', 'fill', line);
  set('.line-fill', 'stroke', line);
  set('.line-fill ellipse, .line-fill circle', 'stroke', line);
  set('.fur-stroke', 'stroke', fur);
  set('.line-stroke', 'stroke', line);
  set('.bean', 'fill', bean);
  set('.tip', 'fill', bean);
  set('.stripes', 'stroke', line);
  set('.stripes', 'opacity', stripes ? '.5' : '0');
  const style = u.peek === 'tail' ? 'style-tail' : 'style-paw';
  document.body.className = `${edge} ${style}${u.calm ? ' calm' : ''}`;
}

dress();
window.addEventListener('storage', (e) => { if (!e.key || e.key === 'catkey.ui.now') dress(); });
// The app also says so straight away when your cat or its colour changes (a window that's
// hidden can miss the storage event), and a window that comes up checks again.
window.__TAURI__?.event.listen('ck://look', () => dress());
if (T) {
  T.core.invoke('bow_edge').then(face).catch(() => {});
  // Several bows can be out at once: each asks which edge is its own.
  T.event.listen('ck://bow', () => T.core.invoke('bow_edge').then(face).catch(() => {}));
}
