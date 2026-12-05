// The flight between a window and its bubble: its picture (or, where there's none, a dark
// card with its icon) shrinks into the bubble, or grows back out of it.
const T = window.__TAURI__;
try {
  const u = JSON.parse(localStorage.getItem('catkey.ui.now') || 'null') || {};
  if (u.vars?.['--ac']) document.documentElement.style.setProperty('--ac', u.vars['--ac']);
} catch { /* default */ }
let run = 0;
T.event.listen('ck://drift-fly', ({ payload: p }) => {
  const me = ++run;
  document.body.textContent = '';
  const el = document.createElement('div');
  el.className = 'fly';
  if (p.snap) { const i = new Image(); i.className = 'snap'; i.src = p.snap; el.append(i); }
  else { el.append(Object.assign(document.createElement('div'), { className: 'tint' })); }
  if (p.icon && !p.snap) { const c = document.createElement('div'); c.className = 'ic'; const i = new Image(); i.src = p.icon; c.append(i); el.append(c); }
  const w = p.win, b = p.bubble;
  el.style.width = `${w.w}px`;
  el.style.height = `${w.h}px`;
  document.body.append(el);
  // The window's box, and the bubble's: a scale and a move between them.
  const at = (r) => `translate(${r.x}px, ${r.y}px) scale(${r.w / w.w}, ${r.h / w.h})`;
  const big = { transform: at(w), borderRadius: '10px', opacity: 1 };
  const small = { transform: at(b), borderRadius: `${Math.max(w.w, w.h)}px`, opacity: 0.0 };
  const inn = p.dir === 'in';
  // Each step eases on its own: in, it accelerates into the bubble and melts into it; out,
  // it springs open to the window's size, stays while the window comes back, then fades.
  const frames = inn
    ? [{ ...big, easing: 'cubic-bezier(.55, 0, .25, 1)' }, { ...small, opacity: 0.9, offset: 0.84, easing: 'ease-out' }, small]
    : [{ ...small, opacity: 0.9, easing: 'cubic-bezier(.2, .9, .3, 1.04)' }, { ...big, opacity: 1, offset: 0.7, easing: 'linear' }, { ...big, opacity: 1, offset: 0.85, easing: 'ease-out' }, { ...big, opacity: 0 }];
  const anim = el.animate(frames, { duration: inn ? 430 : 460, fill: 'forwards' });
  anim.onfinish = () => { if (me === run) { el.remove(); T.core.invoke('drift_fx_done'); } };
});
T.core.invoke('drift_fx_ready');
