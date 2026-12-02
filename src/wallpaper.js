// The live wallpaper: Cat Key's own scenes (with your cat in them) or a video or picture of
// yours. A picture comes to life (scenes/life.js): a slow drift, its lights breathing, rain
// over it and a little grain. Rust puts this window behind the desktop icons and says when
// to pause.

import { catColours } from './scenes/kit.js';

const T = window.__TAURI__;
const invoke = (cmd, args) => (T ? T.core.invoke(cmd, args) : Promise.resolve(window.__wallMock?.(cmd, args) ?? null));
const listen = (ev, fn) => (T ? T.event.listen(ev, fn) : null);
export const SCENES = ['moonroof', 'fireflies', 'alley'];

const S = { settings: null, live: null, video: null, paused: false, key: '' };

function look() {
  try { return JSON.parse(localStorage.getItem('catkey.ui.now') || 'null') || {}; } catch { return {}; }
}

function clear() {
  S.live?.stop();
  S.live = null;
  S.video = null;
  document.body.textContent = '';
}

async function show() {
  const s = S.settings;
  if (!s) return;
  const u = look();
  const key = `${s.source}|${s.quality}|${s.rain}|${s.life}|${s.grain}|${JSON.stringify(catColours(u))}`;
  if (key === S.key) return;
  S.key = key;
  clear();
  const [kind, name] = String(s.source || 'scene:moonroof').split(/:(.*)/s);
  if (kind === 'file' && name) {
    const url = `http://ckwall.localhost/${encodeURIComponent(name)}`;
    if (/\.(mp4|webm|mov)$/i.test(name)) {
      const v = document.createElement('video');
      Object.assign(v, { src: url, muted: true, loop: true, autoplay: true, playsInline: true });
      v.className = 'fade';
      document.body.append(v);
      S.video = v;
      if (S.paused) v.pause();
    } else if (s.life !== false) {
      const canvas = document.createElement('canvas');
      canvas.className = 'fade';
      document.body.append(canvas);
      try {
        const { start } = await import('./scenes/life.js');
        const live = await start(canvas, { src: url, quality: s.quality, rain: s.rain !== false, grain: s.grain !== false });
        if (S.key !== key) { live.stop(); return; }
        S.live = live;
        if (S.paused) S.live.pause();
      } catch (e) {
        console.error('living picture', e);
        canvas.remove();
        still(url);
      }
    } else {
      still(url);
    }
    return;
  }
  const id = SCENES.includes(name) ? name : 'moonroof';
  const canvas = document.createElement('canvas');
  canvas.className = 'fade';
  document.body.append(canvas);
  try {
    const mod = await import(`./scenes/${id}.js`);
    if (S.key !== key) return;
    S.live = mod.start(canvas, { quality: s.quality, rain: s.rain !== false, colours: catColours(u) });
    if (S.paused) S.live.pause();
  } catch (e) {
    console.error('wallpaper scene', e);
  }
}

function still(url) {
  const img = document.createElement('img');
  img.src = url;
  img.className = 'fade';
  document.body.append(img);
}

function pause(p) {
  S.paused = !!p;
  if (S.live) (p ? S.live.pause() : S.live.resume());
  if (S.video) (p ? S.video.pause() : S.video.play().catch(() => {}));
}

async function boot() {
  S.settings = await invoke('wallpaper_info').catch(() => null);
  S.paused = !!(await invoke('wallpaper_paused').catch(() => false));
  await show();
  listen('ck://wallpaper', (e) => { S.settings = e.payload; show(); });
  listen('ck://wallpaper-pause', (e) => pause(e.payload));
  window.addEventListener('storage', (e) => { if (!e.key || e.key === 'catkey.ui.now') show(); });
}
boot();
window.__wall = { S, show, pause };
