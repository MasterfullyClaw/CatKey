// "Rainy alley": a hand-drawn, anime-style night. Your cat sits on a step under a shop's
// awning, watching the rain fall down a narrow alley: lit windows, a glowing drinks
// machine, a red paper lantern swaying, a neon paw sign, wires overhead and the street's
// light at the far end, all mirrored in the wet ground. Flat shapes, soft glows and a
// little film grain; nothing 3D. Everything still is painted once; each frame adds the
// rain, the ripples, the drips, the lantern and the cat's tail.

const TAU = Math.PI * 2;

function rng(seed) {
  let s = seed >>> 0;
  return () => { s = (s * 1664525 + 1013904223) >>> 0; return s / 4294967296; };
}

const mix = (a, b, t) => {
  const p = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
  const x = p(a), y = p(b);
  return `rgb(${x.map((v, i) => Math.round(v + (y[i] - v) * t)).join(',')})`;
};

/** start(canvas, { quality, rain, colours: { fur, dark, bean } }) → { pause, resume, stop } */
export function start(canvas, { quality = 'auto', rain = true, grain = true, colours = {} } = {}) {
  const ctx = canvas.getContext('2d', { alpha: false });
  const fur = colours.fur || '#FFF4EA';
  const dark = colours.dark || '#6B4A5E';
  const bean = colours.bean || '#FF8CC6';
  let W = 0, H = 0, still = null, cam = null, cat = null, drops = [], ripples = [], drips = [], noise = [];

  // ---------------------------------------------------------------- the camera and the alley

  function project(X, Y, Z) {
    return [cam.vx + (X - cam.x) * cam.f / Z, cam.vy - (Y - cam.y) * cam.f / Z];
  }
  function quad(c, pts, fill) {
    c.beginPath();
    pts.forEach(([X, Y, Z], i) => { const [x, y] = project(X, Y, Z); i ? c.lineTo(x, y) : c.moveTo(x, y); });
    c.closePath();
    c.fillStyle = fill;
    c.fill();
  }
  function glow(c, x, y, r, color, a = 1) {
    const g = c.createRadialGradient(x, y, 0, x, y, r);
    g.addColorStop(0, color);
    g.addColorStop(1, 'rgba(0,0,0,0)');
    c.globalAlpha = a;
    c.fillStyle = g;
    c.fillRect(x - r, y - r, r * 2, r * 2);
    c.globalAlpha = 1;
  }
  /** A light's long reflection down the wet ground, from where it meets the ground. */
  function reflect(c, x, gy, w, len, color, a) {
    const g = c.createLinearGradient(0, gy, 0, gy + len);
    g.addColorStop(0, color);
    g.addColorStop(1, 'rgba(0,0,0,0)');
    c.save();
    c.globalCompositeOperation = 'lighter';
    c.globalAlpha = a;
    c.fillStyle = g;
    const n = 26;
    for (let i = 0; i < n; i++) {
      const y = gy + (len * i) / n;
      const ww = w * (0.5 + 0.5 * Math.abs(Math.sin(i * 1.7 + x * 0.01)));
      c.fillRect(x - ww / 2 + Math.sin(i * 2.9) * w * 0.08, y, ww, (len / n) * 0.72);
    }
    c.restore();
  }

  // Lit things, for their glow and their reflection: [x, y, groundY, size, colour].
  let lights = [];

  function paintStill() {
    still = document.createElement('canvas');
    still.width = W; still.height = H;
    const c = still.getContext('2d');
    const r = rng(7);
    const u = H / 1080;
    lights = [];

    // The sky between the roofs: deep navy, the moon behind thin cloud.
    const sky = c.createLinearGradient(0, 0, 0, cam.vy);
    sky.addColorStop(0, '#060a1a');
    sky.addColorStop(0.7, '#141f3d');
    sky.addColorStop(1, '#22305a');
    c.fillStyle = sky;
    c.fillRect(0, 0, W, H);
    const [mx, my] = [cam.vx + W * 0.06, H * 0.1];
    glow(c, mx, my, 260 * u, 'rgba(170,190,255,.35)');
    c.fillStyle = '#e9efff';
    c.beginPath(); c.arc(mx, my, 34 * u, 0, TAU); c.fill();
    glow(c, mx, my, 70 * u, 'rgba(235,240,255,.55)');
    c.fillStyle = 'rgba(26,36,70,.85)';
    for (let i = 0; i < 7; i++) {
      c.beginPath();
      const cx = mx - 200 * u + i * 70 * u, cy = my + 26 * u + (i % 2) * 12 * u;
      c.ellipse(cx, cy, 90 * u, 16 * u, 0, 0, TAU);
      c.fill();
    }

    // The street light at the far end of the alley, through the rain mist.
    glow(c, cam.vx, cam.vy + 10 * u, 520 * u, 'rgba(120,170,255,.38)');
    glow(c, cam.vx, cam.vy + 18 * u, 160 * u, 'rgba(210,230,255,.55)');

    // The ground: wet, nearly black, catching the far light.
    const [, gy] = project(0, 0, 60);
    const ground = c.createLinearGradient(0, gy, 0, H);
    ground.addColorStop(0, '#2a3a63');
    ground.addColorStop(0.12, '#111a30');
    ground.addColorStop(1, '#05070e');
    c.fillStyle = ground;
    c.fillRect(0, gy, W, H - gy);

    // The two walls, building by building, further ones lost in the mist.
    const wall = (X, segs, side) => {
      for (const [z0, z1, h, tone] of segs) {
        const fog = Math.min(1, (z0 + z1) / 2 / 26);
        quad(c, [[X, 0, z0], [X, 0, z1], [X, h, z1], [X, h, z0]], mix(tone, '#3a4a78', fog * 0.85));
        // a roof edge
        quad(c, [[X, h, z0], [X, h, z1], [X, h + 0.18, z1], [X, h + 0.18, z0]], mix('#05070c', '#2c3a66', fog));
        // windows: a grid, some lit warm, a few cool, most dark
        for (let y = 1.4; y < h - 0.6; y += 1.25) {
          for (let z = z0 + 0.35; z < z1 - 0.7; z += 1.15) {
            const lit = r();
            const col = lit < 0.3 ? '#ffc97a' : lit < 0.38 ? '#9fd8ff' : mix('#0b1022', '#33406b', fog);
            const pts = [[X, y, z], [X, y, z + 0.6], [X, y + 0.75, z + 0.6], [X, y + 0.75, z]];
            quad(c, pts, col);
            if (lit < 0.38) {
              // a frame cross and a darker top, like a curtain half drawn
              quad(c, [[X, y + 0.36, z], [X, y + 0.36, z + 0.6], [X, y + 0.4, z + 0.6], [X, y + 0.4, z]], 'rgba(10,12,24,.75)');
              quad(c, [[X, y, z + 0.28], [X, y, z + 0.32], [X, y + 0.75, z + 0.32], [X, y + 0.75, z + 0.28]], 'rgba(10,12,24,.75)');
              quad(c, [[X, y + 0.55, z], [X, y + 0.55, z + 0.6], [X, y + 0.75, z + 0.6], [X, y + 0.75, z]], 'rgba(40,20,30,.45)');
            }
            if (lit < 0.38) {
              const [wx, wy] = project(X, y + 0.4, z + 0.3);
              glow(c, wx, wy, (90 * u) / Math.max(1, (z + 0.3) / 3), lit < 0.3 ? 'rgba(255,190,110,.32)' : 'rgba(140,200,255,.28)');
              if (y < 3) { const [, g0] = project(X, 0, z + 0.3); lights.push([wx, wy, g0, 26 * u / Math.max(1, z / 3), lit < 0.3 ? 'rgba(255,190,110,.55)' : 'rgba(140,200,255,.5)']); }
            }
          }
        }
        // a drainpipe at the building's start
        quad(c, [[X + side * 0.06, 0, z0 + 0.05], [X + side * 0.06, 0, z0 + 0.14], [X + side * 0.06, h, z0 + 0.14], [X + side * 0.06, h, z0 + 0.05]], mix('#0c0f1a', '#2c3a66', fog));
      }
    };
    wall(-1.4, [[0.3, 4.2, 3.7, '#121828'], [4.2, 7.6, 5.2, '#161d31'], [7.6, 12, 7.4, '#10172a'], [12, 16.5, 6, '#151c30'], [16.5, 34, 7.5, '#121a2e']], 1);
    wall(1.4, [[0.3, 3.1, 4.4, '#141a2c'], [3.1, 8.2, 5.4, '#111727'], [8.2, 11.5, 7.2, '#161e33'], [11.5, 18, 8.4, '#121a2d'], [18, 34, 6.6, '#141c31']], -1);

    // The drinks machine against the right wall: a bright panel, rows of little bottles.
    quad(c, [[1.4, 0, 3.4], [0.95, 0, 3.4], [0.95, 1.95, 3.4], [1.4, 1.95, 3.4]], '#0d1426');
    quad(c, [[0.95, 0, 3.4], [0.95, 0, 4.5], [0.95, 1.95, 4.5], [0.95, 1.95, 3.4]], '#cfe6ff');
    quad(c, [[0.95, 0.75, 3.48], [0.95, 0.75, 4.42], [0.95, 1.85, 4.42], [0.95, 1.85, 3.48]], '#f4fbff');
    const bottles = ['#ff6b8b', '#ffd166', '#5ee3b0', '#6ec3ff', '#ff9f5a', '#b79cff'];
    for (let row = 0; row < 3; row++) {
      for (let k = 0; k < 6; k++) {
        const z = 3.56 + k * 0.14, y = 1.0 + row * 0.3;
        quad(c, [[0.95, y, z], [0.95, y, z + 0.08], [0.95, y + 0.17, z + 0.08], [0.95, y + 0.17, z]], bottles[(row * 2 + k) % 6]);
      }
    }
    quad(c, [[0.95, 0.12, 3.6], [0.95, 0.12, 4.3], [0.95, 0.42, 4.3], [0.95, 0.42, 3.6]], '#0b1222');
    {
      const [vx, vy] = project(0.95, 1.0, 3.95);
      const [, vg] = project(0.95, 0, 3.95);
      glow(c, vx, vy, 520 * u, 'rgba(150,205,255,.34)');
      glow(c, vx, vy, 200 * u, 'rgba(220,240,255,.4)');
      lights.push([vx - 30 * u, vy, vg, 150 * u, 'rgba(190,225,255,.7)']);
    }

    // A neon paw sign sticking out from the left wall.
    {
      const z = 6.4;
      quad(c, [[-1.4, 2.6, z], [-0.75, 2.6, z], [-0.75, 4.6, z], [-1.4, 4.6, z]], '#0a0d18');
      const [ax, ay] = project(-1.075, 3.6, z);
      const k = cam.f / z / 1.0;
      c.save();
      c.translate(ax, ay);
      c.shadowColor = '#ff5fa8';
      c.shadowBlur = 24 * u;
      c.strokeStyle = '#ff7fbf';
      c.lineWidth = 0.045 * k;
      c.strokeRect(-0.28 * k, -0.9 * k, 0.56 * k, 1.8 * k);
      c.fillStyle = '#ffb3d9';
      c.beginPath(); c.ellipse(0, 0.2 * k, 0.14 * k, 0.12 * k, 0, 0, TAU); c.fill();
      for (const [px, py] of [[-0.15, 0.02], [-0.06, -0.08], [0.06, -0.08], [0.15, 0.02]]) { c.beginPath(); c.arc(px * k, py * k, 0.055 * k, 0, TAU); c.fill(); }
      c.strokeStyle = '#7ff3ff';
      c.shadowColor = '#4fe8ff';
      c.lineWidth = 0.035 * k;
      c.beginPath(); c.moveTo(-0.16 * k, -0.55 * k); c.lineTo(0.16 * k, -0.55 * k); c.moveTo(-0.16 * k, 0.6 * k); c.lineTo(0.16 * k, 0.6 * k); c.stroke();
      c.restore();
      glow(c, ax, ay, 300 * u, 'rgba(255,95,168,.26)');
      const [, sg] = project(-1.075, 0, z);
      lights.push([ax, ay, sg, 50 * u, 'rgba(255,110,180,.6)']);
    }

    // Wires sagging across the alley, high up.
    c.strokeStyle = 'rgba(4,6,12,.9)';
    c.lineWidth = 2.2 * u;
    for (const [z, y, s] of [[2.2, 7.2, 0.9], [3.4, 6.6, 0.6], [5.8, 5.9, 0.5], [9, 7.6, 0.6], [9.6, 7.1, 0.4]]) {
      const [x0, y0] = project(-1.4, y, z), [x1, y1] = project(1.4, y + 0.3, z * 1.15), [xm, ym] = project(0, y - s, z * 1.07);
      c.beginPath(); c.moveTo(x0, y0); c.quadraticCurveTo(xm, ym + (ym - (y0 + y1) / 2), x1, y1); c.stroke();
    }

    // Reflections of everything lit, down the wet ground, softened.
    const ref = document.createElement('canvas');
    ref.width = W; ref.height = H;
    const rc = ref.getContext('2d');
    for (const [x, , g0, w, col] of lights) reflect(rc, x, g0, w, Math.min(H - g0, (H - g0) * 0.9 + 40 * u), col, 0.6);
    reflect(rc, cam.vx, gy, 80 * u, H - gy, 'rgba(160,200,255,.5)', 0.45);
    c.save();
    c.filter = `blur(${Math.max(1, 3 * u)}px)`;
    c.globalCompositeOperation = 'lighter';
    c.drawImage(ref, 0, 0);
    c.restore();

    // The awning over the cat (front-left) and the step it sits on.
    const aw = c.createLinearGradient(0, H * 0.3, 0, H * 0.45);
    aw.addColorStop(0, '#3b0d1c');
    aw.addColorStop(1, '#6b1a32');
    c.fillStyle = aw;
    c.beginPath();
    c.moveTo(-10, H * 0.27);
    c.lineTo(W * 0.43, H * 0.355);
    c.lineTo(W * 0.43, H * 0.405);
    for (let i = 0; i <= 8; i++) { const x = W * 0.43 - (i * W * 0.44) / 8; c.quadraticCurveTo(x + W * 0.0275, H * 0.43 - i * H * 0.004, x, H * 0.405 - i * H * 0.0085); }
    c.lineTo(-10, H * 0.34);
    c.closePath();
    c.fill();
    c.fillStyle = 'rgba(255,255,255,.07)';
    for (let i = 0; i < 8; i += 2) { c.beginPath(); const x0 = (i * W * 0.44) / 8 - 10, x1 = ((i + 1) * W * 0.44) / 8 - 10; c.moveTo(x0, H * (0.27 + 0.085 * x0 / W / 0.44)); c.lineTo(x1, H * (0.27 + 0.085 * x1 / W / 0.44)); c.lineTo(x1, H * (0.34 + 0.065 * x1 / W / 0.44)); c.lineTo(x0, H * (0.34 + 0.065 * x0 / W / 0.44)); c.fill(); }
    const step = c.createLinearGradient(0, H * 0.83, 0, H);
    step.addColorStop(0, '#2a3148');
    step.addColorStop(0.08, '#141a2b');
    step.addColorStop(1, '#090c16');
    c.fillStyle = step;
    c.beginPath(); c.moveTo(-10, H * 0.83); c.lineTo(W * 0.38, H * 0.85); c.lineTo(W * 0.4, H + 10); c.lineTo(-10, H + 10); c.fill();

    // Mist over the distance.
    const mist = c.createRadialGradient(cam.vx, cam.vy, 0, cam.vx, cam.vy, W * 0.5);
    mist.addColorStop(0, 'rgba(120,150,210,.22)');
    mist.addColorStop(1, 'rgba(0,0,0,0)');
    c.fillStyle = mist;
    c.fillRect(0, 0, W, H);
    // A soft vignette.
    const vig = c.createRadialGradient(W / 2, H / 2, H * 0.4, W / 2, H / 2, W * 0.75);
    vig.addColorStop(0, 'rgba(0,0,0,0)');
    vig.addColorStop(1, 'rgba(0,0,10,.55)');
    c.fillStyle = vig;
    c.fillRect(0, 0, W, H);
  }

  // ---------------------------------------------------------------- the cat, from behind

  function catPath(c, cx, by, s, turn = 0) {
    c.beginPath();
    // body: wide haunches up to narrow shoulders
    c.moveTo(cx - 0.33 * s, by);
    c.bezierCurveTo(cx - 0.4 * s, by - 0.2 * s, cx - 0.3 * s, by - 0.4 * s, cx - 0.17 * s, by - 0.55 * s);
    c.bezierCurveTo(cx - 0.12 * s, by - 0.61 * s, cx + 0.12 * s, by - 0.61 * s, cx + 0.17 * s, by - 0.55 * s);
    c.bezierCurveTo(cx + 0.3 * s, by - 0.4 * s, cx + 0.4 * s, by - 0.2 * s, cx + 0.33 * s, by);
    c.closePath();
    // head, a little wider at the cheeks
    const hx = cx + turn * 0.03 * s, hy = by - 0.75 * s;
    c.moveTo(hx + 0.2 * s, hy);
    c.ellipse(hx, hy, 0.2 * s, 0.158 * s, 0, 0, TAU);
    // ears
    c.moveTo(hx - 0.17 * s, hy - 0.05 * s); c.lineTo(hx - 0.15 * s, hy - 0.26 * s); c.lineTo(hx - 0.03 * s, hy - 0.13 * s); c.closePath();
    c.moveTo(hx + 0.17 * s, hy - 0.05 * s); c.lineTo(hx + 0.15 * s, hy - 0.26 * s); c.lineTo(hx + 0.03 * s, hy - 0.13 * s); c.closePath();
  }
  function tailPath(c, cx, by, s, t) {
    const w = Math.sin(t * 0.9) * 0.06 + Math.sin(t * 2.3) * 0.02;
    c.beginPath();
    c.moveTo(cx + 0.3 * s, by - 0.06 * s);
    c.bezierCurveTo(cx + 0.56 * s, by - 0.02 * s, cx + 0.52 * s, by + 0.09 * s, cx + 0.22 * s, by + 0.085 * s);
    c.bezierCurveTo(cx + 0.02 * s, by + 0.08 * s, cx - 0.2 * s, by + (0.06 + w) * s, cx - (0.3 + w * 0.6) * s, by + (0.0 + w * 1.4) * s);
  }

  /** The cat painted once (in your fur, darkened by the night, with a cool rim light from
   *  the drinks machine and a warm one from the lantern). */
  function paintCat() {
    const s = H * 0.3;
    const pad = s * 0.7;
    const cw = Math.ceil(s * 1.2 + pad * 2), ch = Math.ceil(s * 1.2 + pad);
    const cx = cw / 2, by = ch - pad * 0.25;
    const make = () => { const k = document.createElement('canvas'); k.width = cw; k.height = ch; return k; };
    const body = make(), c = body.getContext('2d');
    catPath(c, cx, by, s);
    const base = mix(fur, '#0a1024', 0.72);
    const g = c.createLinearGradient(0, by - s, 0, by);
    g.addColorStop(0, mix(fur, '#0a1024', 0.66));
    g.addColorStop(1, mix(fur, '#04060d', 0.86));
    c.fillStyle = g;
    c.fill();
    // the side away from the light falls into shadow
    c.save();
    c.globalCompositeOperation = 'source-atop';
    const sh = c.createLinearGradient(cx - 0.4 * s, 0, cx + 0.3 * s, 0);
    sh.addColorStop(0, 'rgba(2,3,10,.65)');
    sh.addColorStop(1, 'rgba(2,3,10,0)');
    c.fillStyle = sh;
    c.fillRect(0, 0, cw, ch);
    // the line where the head meets the shoulders
    c.strokeStyle = 'rgba(2,3,10,.32)';
    c.lineWidth = s * 0.014;
    c.beginPath(); c.moveTo(cx - 0.15 * s, by - 0.62 * s); c.quadraticCurveTo(cx, by - 0.56 * s, cx + 0.15 * s, by - 0.62 * s); c.stroke();
    c.restore();
    // inner ears, in the toe-bean colour, dim
    c.fillStyle = mix(bean, '#0a1024', 0.6);
    const hx = cx, hy = by - 0.75 * s;
    c.beginPath(); c.moveTo(hx - 0.148 * s, hy - 0.07 * s); c.lineTo(hx - 0.14 * s, hy - 0.21 * s); c.lineTo(hx - 0.06 * s, hy - 0.12 * s); c.fill();
    c.beginPath(); c.moveTo(hx + 0.148 * s, hy - 0.07 * s); c.lineTo(hx + 0.14 * s, hy - 0.21 * s); c.lineTo(hx + 0.06 * s, hy - 0.12 * s); c.fill();
    // rim lights: the shape filled with light, minus itself nudged away from the light
    const rim = (dx, color) => {
      const k = make(), r = k.getContext('2d');
      catPath(r, cx, by, s); r.fillStyle = color; r.fill();
      r.globalCompositeOperation = 'destination-out';
      r.fillStyle = '#000';
      catPath(r, cx - dx, by + Math.abs(dx) * 0.4, s); r.fill();
      c.save(); c.globalCompositeOperation = 'source-atop'; c.drawImage(k, 0, 0); c.restore();
    };
    rim(s * 0.013, 'rgba(205,232,255,.95)');
    rim(-s * 0.007, 'rgba(255,150,110,.4)');
    // a soft shadow on the step under it
    cat = { img: body, cx, by, s, base, x: W * 0.2, y: H * 0.875, ox: cx, oy: by };
  }

  // ---------------------------------------------------------------- weather

  function makeRain() {
    const r = rng(11);
    const n = Math.round((W * H) / 3600);
    drops = Array.from({ length: n }, () => ({ x: r() * W * 1.2 - W * 0.1, y: r() * H, z: r() }));
    noise = Array.from({ length: 4 }, (_, i) => {
      const k = document.createElement('canvas');
      k.width = k.height = 256;
      const c = k.getContext('2d');
      const img = c.createImageData(256, 256);
      const rr = rng(100 + i);
      for (let p = 0; p < img.data.length; p += 4) { const v = rr() * 255; img.data[p] = img.data[p + 1] = img.data[p + 2] = v; img.data[p + 3] = 255; }
      c.putImageData(img, 0, 0);
      return ctx.createPattern(k, 'repeat');
    });
  }

  function size() {
    const max = quality === 'high' ? 2560 : quality === 'low' ? 1280 : 1920;
    const k = Math.min(1, max / Math.max(1, innerWidth)) * (quality === 'high' ? Math.min(devicePixelRatio, 1.5) : 1);
    W = canvas.width = Math.round(innerWidth * k);
    H = canvas.height = Math.round(innerHeight * k);
    cam = { x: 0.1, y: 1.15, f: H * 0.95, vx: W * 0.56, vy: H * 0.47 };
    paintStill();
    paintCat();
    makeRain();
    drips = Array.from({ length: 7 }, (_, i) => ({ x: (W * 0.43 * (i + 0.5)) / 7, y: 0, v: 0, wait: Math.random() * 3 }));
  }

  // ---------------------------------------------------------------- each frame

  let lantern = 0;
  function frame(t, dt) {
    const u = H / 1080;
    ctx.globalCompositeOperation = 'source-over';
    ctx.globalAlpha = 1;
    ctx.drawImage(still, 0, 0);

    // The lantern, swaying on its cord, its glow and its reflection breathing.
    lantern = Math.sin(t * 0.8) * 0.07 + Math.sin(t * 1.9) * 0.02;
    const [lx, ly] = project(-1.05, 3.0, 4.6);
    const [, lg] = project(-1.05, 0, 4.6);
    const ls = cam.f / 4.6;
    const flick = 0.9 + Math.sin(t * 7.1) * 0.04 + Math.sin(t * 13.3) * 0.03;
    glow(ctx, lx, ly + 0.25 * ls, 340 * u, 'rgba(255,80,60,.3)', flick);
    reflect(ctx, lx + Math.sin(lantern) * 0.3 * ls, lg, 60 * u, (H - lg) * 0.8, 'rgba(255,90,70,.6)', 0.45 * flick);
    ctx.save();
    ctx.translate(lx, ly - 0.35 * ls);
    ctx.rotate(lantern);
    ctx.strokeStyle = '#05060a';
    ctx.lineWidth = 2 * u;
    ctx.beginPath(); ctx.moveTo(0, -0.6 * ls); ctx.lineTo(0, 0.25 * ls); ctx.stroke();
    const lgx = ctx.createRadialGradient(0, 0.55 * ls, 0, 0, 0.55 * ls, 0.3 * ls);
    lgx.addColorStop(0, '#ffd2a0'); lgx.addColorStop(0.5, '#ff5a3c'); lgx.addColorStop(1, '#9e1a24');
    ctx.fillStyle = lgx;
    ctx.beginPath(); ctx.ellipse(0, 0.55 * ls, 0.22 * ls, 0.3 * ls, 0, 0, TAU); ctx.fill();
    ctx.strokeStyle = 'rgba(80,10,15,.6)';
    ctx.lineWidth = 1.4 * u;
    for (const k of [-0.6, -0.2, 0.2, 0.6]) { ctx.beginPath(); ctx.ellipse(0, 0.55 * ls, 0.22 * ls * Math.abs(k), 0.3 * ls, 0, -Math.PI / 2, Math.PI / 2, k < 0); ctx.stroke(); }
    ctx.fillStyle = '#1a0a0c';
    ctx.fillRect(-0.1 * ls, 0.23 * ls, 0.2 * ls, 0.05 * ls);
    ctx.fillRect(-0.1 * ls, 0.82 * ls, 0.2 * ls, 0.05 * ls);
    ctx.restore();

    // Ripples where the rain lands on the ground.
    if (rain) {
      while (ripples.length < 34) {
        const z = 0.8 + Math.random() * 14, X = -1.3 + Math.random() * 2.6;
        const [x, y] = project(X, 0, z);
        if (y > H) continue;
        ripples.push({ x, y, r: 0, max: (55 * u) / z + 6 * u, k: 1 / z });
      }
      ctx.strokeStyle = 'rgba(170,200,255,.5)';
      for (const p of ripples) {
        p.r += dt * (40 * u * (0.4 + p.k));
        const a = 1 - p.r / p.max;
        if (a <= 0) continue;
        ctx.globalAlpha = a * 0.55;
        ctx.lineWidth = Math.max(0.6, 1.4 * u * Math.min(1, p.k * 2));
        ctx.beginPath(); ctx.ellipse(p.x, p.y, p.r, p.r * 0.28, 0, 0, TAU); ctx.stroke();
      }
      ctx.globalAlpha = 1;
      ripples = ripples.filter((p) => p.r < p.max);
    }

    // The cat: still, but for its tail and an ear now and then.
    const cs = cat.s;
    ctx.save();
    ctx.globalAlpha = 0.5;
    ctx.fillStyle = '#020309';
    ctx.beginPath(); ctx.ellipse(cat.x + 0.05 * cs, cat.y + 0.03 * cs, 0.5 * cs, 0.07 * cs, 0, 0, TAU); ctx.fill();
    ctx.restore();
    ctx.lineCap = 'round';
    ctx.strokeStyle = mix(fur, '#04060d', 0.84);
    ctx.lineWidth = 0.075 * cs;
    tailPath(ctx, cat.x, cat.y, cs, t);
    ctx.stroke();
    ctx.strokeStyle = 'rgba(200,230,255,.35)';
    ctx.lineWidth = 0.012 * cs;
    ctx.save(); ctx.translate(0, -0.03 * cs); tailPath(ctx, cat.x, cat.y, cs, t); ctx.stroke(); ctx.restore();
    // breathing: the body rises and falls a little
    const breath = 1 + Math.sin(t * 1.5) * 0.011;
    ctx.drawImage(cat.img, cat.x - cat.ox, cat.y - cat.oy * breath, cat.img.width, cat.img.height * breath);

    // Drips from the awning's edge.
    ctx.fillStyle = 'rgba(190,215,255,.75)';
    for (const d of drips) {
      if (d.wait > 0) { d.wait -= dt; continue; }
      d.v += 2200 * u * dt;
      d.y += d.v * dt;
      const top = H * (0.405 - ((W * 0.43 - d.x) / (W * 0.44)) * 0.068);
      const yy = top + d.y;
      if (yy > H * 0.86) {
        ripples.push({ x: d.x, y: H * 0.865, r: 0, max: 14 * u, k: 1 });
        d.y = 0; d.v = 0; d.wait = 0.6 + Math.random() * 2.4;
        continue;
      }
      ctx.beginPath(); ctx.ellipse(d.x, yy, 1.6 * u, 4 * u, 0, 0, TAU); ctx.fill();
    }

    // Rain: three depths of streaks, slanted, the near ones long and faint.
    if (rain) {
      const layers = [[0, 0.33, 0.18, 1.6], [0.33, 0.7, 0.28, 1.1], [0.7, 1, 0.42, 0.8]];
      for (const [a, b, alpha, wid] of layers) {
        ctx.beginPath();
        for (const d of drops) {
          if (d.z < a || d.z >= b) continue;
          const sp = (900 + d.z * 1500) * u;
          d.y += sp * dt;
          d.x += sp * dt * 0.12;
          if (d.y > H) { d.y -= H + 60 * u; d.x = Math.random() * W * 1.2 - W * 0.1; }
          const len = (18 + d.z * 44) * u;
          ctx.moveTo(d.x, d.y);
          ctx.lineTo(d.x - len * 0.12, d.y - len);
        }
        ctx.strokeStyle = `rgba(185,205,245,${alpha})`;
        ctx.lineWidth = wid * u;
        ctx.stroke();
      }
    }

    // Film grain.
    if (grain) {
      ctx.globalCompositeOperation = 'overlay';
      ctx.globalAlpha = 0.11;
      ctx.fillStyle = noise[Math.floor(t * 24) % noise.length];
      const ox = Math.floor(Math.random() * 256), oy = Math.floor(Math.random() * 256);
      ctx.translate(-ox, -oy);
      ctx.fillRect(ox, oy, W, H);
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.globalAlpha = 1;
      ctx.globalCompositeOperation = 'source-over';
    }
  }

  size();
  const onResize = () => size();
  addEventListener('resize', onResize);

  let raf = 0, last = 0, time = 0, paused = false, stopped = false;
  const tick = (now) => {
    raf = 0;
    if (paused || stopped) return;
    raf = requestAnimationFrame(tick);
    if (now - last < 1000 / 30 - 2) return;
    const dt = Math.min(0.1, (now - (last || now)) / 1000);
    last = now;
    time += dt;
    frame(time, dt);
  };
  frame(0, 0);
  raf = requestAnimationFrame(tick);
  return {
    pause() { paused = true; if (raf) cancelAnimationFrame(raf); raf = 0; },
    resume() { if (stopped || !paused) return; paused = false; last = 0; raf = requestAnimationFrame(tick); },
    stop() { stopped = true; if (raf) cancelAnimationFrame(raf); removeEventListener('resize', onResize); },
    /** For pictures of it: jump the rain and the lantern to time `t`. */
    at(t) { for (let i = 0; i < 20; i++) frame(t + i / 30, 1 / 30); },
  };
}
