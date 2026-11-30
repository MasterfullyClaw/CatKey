// The retro screen: scan lines, the phosphor grille, still film grain and the curved
// glass edge, drawn once over the whole screen (clicks go straight through). Every value
// arrives already scaled by the master strength (0–1).

const T = window.__TAURI__;
const $ = (id) => document.getElementById(id);

function grainTile() {
  const c = document.createElement('canvas');
  c.width = c.height = 256;
  const g = c.getContext('2d');
  const img = g.createImageData(256, 256);
  for (let i = 0; i < img.data.length; i += 4) {
    const v = Math.random() * 255;
    img.data[i] = img.data[i + 1] = img.data[i + 2] = v;
    img.data[i + 3] = 255;
  }
  g.putImageData(img, 0, 0);
  return c.toDataURL();
}
$('grain').style.backgroundImage = `url(${grainTile()})`;

function draw(l) {
  if (!l) return;
  const on = !!l.on;
  $('lines').style.opacity = on ? String(Math.min(1, l.crt * 0.45)) : '0';
  $('grille').style.opacity = on ? String(Math.min(1, l.crt * 0.35)) : '0';
  $('grain').style.opacity = on ? String(Math.min(1, l.grain * 0.16)) : '0';
  const k = on ? l.curve : 0;
  const m = Math.min(innerWidth, innerHeight);
  const curve = $('curve');
  curve.style.opacity = k > 0 ? '1' : '0';
  curve.style.setProperty('--r', `${Math.round(m * 0.06 * k)}px`);
  curve.style.setProperty('--edge', `${Math.round(m * 0.18 * k)}px`);
  curve.style.setProperty('--edge2', `${Math.round(m * 0.03 * k)}px`);
}

if (T) {
  T.core.invoke('fx_state').then(draw).catch(() => {});
  T.event.listen('ck://fx', (e) => draw(e.payload));
} else {
  draw({ on: true, curve: 0.5, crt: 0.5, grain: 0.3 });
}
addEventListener('resize', () => T?.core.invoke('fx_state').then(draw).catch(() => {}));
