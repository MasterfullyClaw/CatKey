// What every Cat Key wallpaper scene shares: the renderer and its glow, a loop that keeps to
// 30 frames a second and stops when asked, soft-light textures, and our cat in 3D (sitting or
// curled up asleep), built from simple shapes and lit to read in the dark.

import * as THREE from '../vendor/three/three.module.min.js';
import { EffectComposer } from '../vendor/three/EffectComposer.js';
import { RenderPass } from '../vendor/three/RenderPass.js';
import { UnrealBloomPass } from '../vendor/three/UnrealBloomPass.js';
import { OutputPass } from '../vendor/three/OutputPass.js';

export { THREE };

/** Renderer, scene, camera and bloom, sized to the window. quality: "high" | "auto" | "low". */
export function stage(canvas, { quality = 'auto', fov = 35, bloom = [0.9, 0.55, 0.82], bg = 0x05070d } = {}) {
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: quality !== 'low', powerPreference: 'high-performance' });
  const ratio = quality === 'high' ? Math.min(devicePixelRatio, 1.5) : quality === 'low' ? 0.66 : 1;
  renderer.setPixelRatio(ratio);
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.05;
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  renderer.shadowMap.enabled = quality !== 'low';
  renderer.shadowMap.type = THREE.PCFSoftShadowMap;
  renderer.setClearColor(bg, 1);
  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(fov, 16 / 9, 0.1, 400);
  const composer = new EffectComposer(renderer);
  composer.addPass(new RenderPass(scene, camera));
  const glow = new UnrealBloomPass(new THREE.Vector2(256, 256), bloom[0], bloom[1], bloom[2]);
  composer.addPass(glow);
  composer.addPass(new OutputPass());
  const size = () => {
    const w = innerWidth, h = innerHeight;
    renderer.setSize(w, h, false);
    composer.setSize(w, h);
    camera.aspect = w / h;
    camera.updateProjectionMatrix();
  };
  size();
  addEventListener('resize', size);
  return { renderer, scene, camera, composer, glow, dispose() { removeEventListener('resize', size); composer.dispose?.(); renderer.dispose(); } };
}

/** Run `tick(t, dt)` at up to `fps` frames a second; pause()/resume()/stop(). */
export function loop(tick, fps = 30) {
  let raf = 0, last = 0, t = 0, paused = false, stopped = false;
  const frame = (now) => {
    raf = 0;
    if (paused || stopped) return;
    raf = requestAnimationFrame(frame);
    if (now - last < 1000 / fps - 2) return;
    const dt = Math.min(0.1, (now - (last || now)) / 1000);
    last = now;
    t += dt;
    tick(t, dt);
  };
  raf = requestAnimationFrame(frame);
  return {
    pause() { paused = true; if (raf) cancelAnimationFrame(raf); raf = 0; },
    resume() { if (stopped || !paused) return; paused = false; last = 0; raf = requestAnimationFrame(frame); },
    stop() { stopped = true; if (raf) cancelAnimationFrame(raf); },
  };
}

/** A soft round glow (for the moon, lamps, fireflies, bokeh). */
export function glowTexture(inner = 'rgba(255,255,255,1)', mid = 'rgba(255,255,255,.25)') {
  const c = document.createElement('canvas');
  c.width = c.height = 128;
  const g = c.getContext('2d');
  const r = g.createRadialGradient(64, 64, 0, 64, 64, 64);
  r.addColorStop(0, inner);
  r.addColorStop(0.25, mid);
  r.addColorStop(1, 'rgba(255,255,255,0)');
  g.fillStyle = r;
  g.fillRect(0, 0, 128, 128);
  const t = new THREE.CanvasTexture(c);
  t.colorSpace = THREE.SRGBColorSpace;
  return t;
}

export function glowSprite(color, scale, opacity = 1) {
  const m = new THREE.SpriteMaterial({ map: glowTexture(), color, transparent: true, opacity, blending: THREE.AdditiveBlending, depthWrite: false, toneMapped: false });
  const s = new THREE.Sprite(m);
  s.scale.setScalar(scale);
  return s;
}

/**
 * A standard material with a rim of light on its edges (fresnel), so a cat in the dark keeps
 * its outline. rim: colour, power: how thin the rim is, strength: how bright.
 */
export function furMaterial(color, { rim = 0x8fb4ff, power = 2.6, strength = 0.9, rough = 0.82 } = {}) {
  const m = new THREE.MeshStandardMaterial({ color, roughness: rough, metalness: 0 });
  m.userData.rim = { value: new THREE.Color(rim).multiplyScalar(strength) };
  m.onBeforeCompile = (sh) => {
    sh.uniforms.rimColor = m.userData.rim;
    sh.fragmentShader = sh.fragmentShader
      .replace('#include <common>', '#include <common>\nuniform vec3 rimColor;')
      .replace('#include <emissivemap_fragment>', `#include <emissivemap_fragment>
        float rimF = pow(1.0 - saturate(dot(normalize(normal), normalize(vViewPosition))), ${power.toFixed(2)});
        totalEmissiveRadiance += rimColor * rimF;`);
  };
  return m;
}

/** The cat's colours from the look the main window shares (fur, line, beans, eyes). */
export function catColours(u = {}) {
  const skin = { mochi: ['#FFF4EA', '#6B4A5E'], kuro: ['#2A2433', '#0E0A14'], tora: ['#FFAA5E', '#7A3E12'], sora: ['#C9D6EE', '#43506E'] };
  const look = u.look || {};
  const base = skin[look.skin] || skin[u.skin] || skin.mochi;
  const c = look.colors || {};
  const hex = /^#[0-9a-f]{6}$/i;
  return {
    fur: hex.test(c.fur || '') ? c.fur : base[0],
    dark: hex.test(c.line || '') ? c.line : base[1],
    bean: (u.vars && u.vars['--ac']) || '#FF8CC6',
    stripes: look.skin === 'tora' || (look.patches || []).includes('stripes'),
  };
}

/** A tube along a curve that gets thinner toward its end (a tail). */
export function taperedTube(curve, segs = 40, radius = 0.07, radial = 12, end = 0.45) {
  const geo = new THREE.TubeGeometry(curve, segs, radius, radial, false);
  const pos = geo.attributes.position;
  const v = new THREE.Vector3(), c = new THREE.Vector3();
  for (let i = 0; i < pos.count; i++) {
    const ring = Math.floor(i / (radial + 1));
    const u = ring / segs;
    curve.getPointAt(u, c);
    v.fromBufferAttribute(pos, i).sub(c).multiplyScalar(1 - (1 - end) * Math.pow(u, 1.3)).add(c);
    pos.setXYZ(i, v.x, v.y, v.z);
  }
  geo.computeVertexNormals();
  return geo;
}

/** The sitting cat's body in one smooth piece: wide haunches up to narrow shoulders. */
function sittingBody() {
  const pts = [[0, 0], [0.4, 0.0], [0.49, 0.08], [0.53, 0.22], [0.5, 0.38], [0.43, 0.54], [0.36, 0.7], [0.3, 0.84], [0.25, 0.96], [0.17, 1.05], [0, 1.1]]
    .map(([r, y]) => new THREE.Vector2(r, y));
  const geo = new THREE.LatheGeometry(pts, 48);
  geo.scale(1, 1, 0.82);
  return geo;
}

function part(geo, mat, x, y, z, sx = 1, sy = 1, sz = 1) {
  const m = new THREE.Mesh(geo, mat);
  m.position.set(x, y, z);
  m.scale.set(sx, sy, sz);
  m.castShadow = true;
  m.receiveShadow = true;
  return m;
}

/**
 * Our cat, sitting up, facing +z. About 1.6 units tall. Returns { group, update(t) } where
 * update breathes, blinks, flicks the ears, turns the head now and then and swings the tail.
 * opts: colours (catColours), rim colour, eyes (glow colour), tailSide (1 or -1).
 */
export function sittingCat({ colours, rim = 0x8fb4ff, eyes = 0xc9ff7a, rimStrength = 0.9, tailSide = 1 } = {}) {
  const fur = furMaterial(colours.fur, { rim, strength: rimStrength });
  const dark = furMaterial(colours.dark, { rim, strength: rimStrength * 0.6, rough: 0.9 });
  const pink = new THREE.MeshStandardMaterial({ color: colours.bean, roughness: 0.6, emissive: colours.bean, emissiveIntensity: 0.15 });
  const eyeMat = new THREE.MeshBasicMaterial({ color: eyes, toneMapped: false });
  const pupilMat = new THREE.MeshBasicMaterial({ color: 0x050505 });
  const s = (r, w = 32, h = 24) => new THREE.SphereGeometry(r, w, h);
  const g = new THREE.Group();
  const body = new THREE.Group();
  g.add(body);
  body.add(part(sittingBody(), fur, 0, 0.02, -0.04)); // body, haunches to shoulders
  body.add(part(s(0.28), fur, 0, 0.72, 0.17, 1.0, 1.25, 0.8)); // chest
  for (const x of [-1, 1]) {
    body.add(part(new THREE.CapsuleGeometry(0.075, 0.42, 6, 16), fur, x * 0.13, 0.28, 0.27)); // front legs
    body.add(part(s(0.1), fur, x * 0.13, 0.05, 0.33, 1.0, 0.55, 1.35)); // front paws
    body.add(part(s(0.26), fur, x * 0.36, 0.22, 0.02, 0.55, 0.72, 1.05)); // back legs
    body.add(part(s(0.1), fur, x * 0.33, 0.05, 0.2, 0.9, 0.5, 1.4)); // back paws
  }
  if (colours.stripes) {
    for (let i = 0; i < 4; i++) body.add(part(new THREE.TorusGeometry(0.4 - i * 0.02, 0.025, 8, 32, Math.PI * 0.9), dark, 0, 0.55 + i * 0.13, -0.02, 1.02, 1, 0.98));
  }
  const head = new THREE.Group();
  head.position.set(0, 1.2, 0.1);
  g.add(head);
  head.add(part(s(0.34, 48, 32), fur, 0, 0, 0, 1.1, 0.95, 1.0));
  head.add(part(s(0.14), fur, 0, -0.09, 0.27, 1.25, 0.8, 0.9)); // muzzle
  head.add(part(s(0.035), pink, 0, -0.04, 0.39)); // nose
  const ears = [];
  for (const x of [-1, 1]) {
    const ear = new THREE.Group();
    ear.position.set(x * 0.2, 0.25, -0.02);
    ear.rotation.z = -x * 0.32;
    ear.add(part(new THREE.ConeGeometry(0.13, 0.3, 24), fur, 0, 0.12, 0));
    ear.add(part(new THREE.ConeGeometry(0.08, 0.2, 24), pink, 0, 0.09, 0.05, 1, 1, 0.4));
    head.add(ear);
    ears.push(ear);
  }
  const eyeL = [];
  for (const x of [-1, 1]) {
    const e = new THREE.Group();
    e.position.set(x * 0.13, 0.04, 0.28);
    e.add(part(s(0.06), eyeMat, 0, 0, 0, 1, 1.1, 0.6));
    e.add(part(s(0.06), pupilMat, 0, 0, 0.025, 0.32, 0.95, 0.5));
    head.add(e);
    eyeL.push(e);
  }
  // The tail: a tube along a curve that sways.
  const tailMat = fur;
  let tail = null;
  const tailCurve = (t) => {
    const sw = Math.sin(t * 1.1) * 0.25 + Math.sin(t * 0.37) * 0.15;
    return new THREE.CatmullRomCurve3([
      new THREE.Vector3(0, 0.12, -0.48),
      new THREE.Vector3(tailSide * (0.25 + sw * 0.2), 0.05, -0.6),
      new THREE.Vector3(tailSide * (0.55 + sw * 0.3), 0.06, -0.35),
      new THREE.Vector3(tailSide * (0.7 + sw * 0.25), 0.1 + Math.max(0, sw) * 0.2, 0.0),
      new THREE.Vector3(tailSide * (0.62 + sw * 0.15), 0.22 + Math.max(0, sw) * 0.35, 0.2),
    ]);
  };
  const buildTail = (t) => {
    if (tail) { body.remove(tail); tail.geometry.dispose(); }
    tail = new THREE.Mesh(taperedTube(tailCurve(t), 40, 0.075, 12, 0.5), tailMat);
    tail.castShadow = true;
    body.add(tail);
  };
  buildTail(0);
  let nextBlink = 3, nextFlick = 5, nextLook = 8, lookGoal = 0;
  return {
    group: g,
    head,
    update(t) {
      body.scale.y = 1 + Math.sin(t * 1.6) * 0.012; // breathing
      if (Math.floor(t * 15) % 2 === 0) buildTail(t);
      // blink
      if (t > nextBlink) { nextBlink = t + 3 + Math.random() * 4; }
      const b = Math.max(0, 1 - Math.abs(t - (nextBlink - 0.08)) * 12);
      for (const e of eyeL) e.scale.y = 1 - (t > nextBlink - 0.2 ? b * 0.9 : 0);
      // ear flick
      if (t > nextFlick) nextFlick = t + 4 + Math.random() * 6;
      const f = Math.max(0, 1 - Math.abs(t - (nextFlick - 0.15)) * 8);
      ears[1].rotation.x = -f * 0.5;
      ears[1].rotation.z = 0.32 + f * 0.25;
      // look around now and then
      if (t > nextLook) { nextLook = t + 6 + Math.random() * 8; lookGoal = (Math.random() - 0.5) * 0.9; }
      head.rotation.y += (lookGoal - head.rotation.y) * 0.02;
      head.rotation.z = Math.sin(t * 0.5) * 0.03;
    },
  };
}

/**
 * Our cat curled up asleep: a round loaf with its head on its paws and the tail wrapped
 * round. Breathes slowly; an ear twitches in its sleep.
 */
export function sleepingCat({ colours, rim = 0x8fe0c0, rimStrength = 0.8 } = {}) {
  const fur = furMaterial(colours.fur, { rim, strength: rimStrength });
  const dark = furMaterial(colours.dark, { rim, strength: rimStrength * 0.5 });
  const pink = new THREE.MeshStandardMaterial({ color: colours.bean, roughness: 0.6 });
  const s = (r) => new THREE.SphereGeometry(r, 40, 28);
  const g = new THREE.Group();
  const body = new THREE.Group();
  g.add(body);
  body.add(part(s(0.5), fur, 0, 0.27, 0, 1.08, 0.58, 0.96));
  body.add(part(s(0.3), fur, -0.3, 0.26, -0.14, 1.0, 0.78, 1.1)); // haunch
  void dark;
  const head = new THREE.Group();
  head.position.set(0.34, 0.33, 0.3);
  head.rotation.set(0.2, -0.45, -0.3);
  g.add(head);
  head.add(part(s(0.28), fur, 0, 0, 0, 1.1, 0.9, 1));
  head.add(part(s(0.11), fur, 0, -0.06, 0.22, 1.2, 0.8, 0.9));
  head.add(part(s(0.03), pink, 0, -0.03, 0.31));
  const ears = [];
  for (const x of [-1, 1]) {
    const ear = new THREE.Group();
    ear.position.set(x * 0.16, 0.2, -0.02);
    ear.rotation.z = -x * 0.35;
    ear.add(part(new THREE.ConeGeometry(0.11, 0.24, 24), fur, 0, 0.1, 0));
    ear.add(part(new THREE.ConeGeometry(0.065, 0.16, 24), pink, 0, 0.07, 0.04, 1, 1, 0.4));
    head.add(ear);
    ears.push(ear);
  }
  // closed eyes: two little arcs
  for (const x of [-1, 1]) {
    const arc = new THREE.Mesh(new THREE.TorusGeometry(0.05, 0.009, 6, 16, Math.PI), new THREE.MeshBasicMaterial({ color: colours.dark }));
    arc.position.set(x * 0.1, 0.02, 0.245);
    arc.rotation.z = Math.PI;
    head.add(arc);
  }
  for (const z of [0.12, 0.3]) body.add(part(s(0.1), fur, 0.38, 0.1, z + 0.1, 1.3, 0.6, 1)); // paws under the chin
  const curve = new THREE.CatmullRomCurve3([
    new THREE.Vector3(-0.6, 0.18, -0.05), new THREE.Vector3(-0.55, 0.1, 0.35), new THREE.Vector3(-0.1, 0.08, 0.55), new THREE.Vector3(0.3, 0.08, 0.55), new THREE.Vector3(0.55, 0.1, 0.42),
  ]);
  const tail = part(taperedTube(curve, 48, 0.08, 12, 0.55), fur, 0, 0, 0);
  body.add(tail);
  let nextTwitch = 6;
  return {
    group: g,
    update(t) {
      const br = Math.sin(t * 1.15);
      body.scale.set(1 + br * 0.012, 1 + br * 0.03, 1 + br * 0.012);
      head.position.y = 0.3 + br * 0.01;
      if (t > nextTwitch) nextTwitch = t + 5 + Math.random() * 8;
      const f = Math.max(0, 1 - Math.abs(t - (nextTwitch - 0.12)) * 9);
      ears[0].rotation.x = -f * 0.6;
      tail.rotation.y = Math.sin(t * 0.4) * 0.03;
    },
  };
}

/** Rain: thin streaks falling through a box around the camera. */
export function rain(scene, { count = 1400, area = [30, 18, 30], center = [0, 6, -6], color = 0x9fb8ff, opacity = 0.32, speed = 16 } = {}) {
  const geo = new THREE.PlaneGeometry(0.012, 0.5);
  const mat = new THREE.MeshBasicMaterial({ color, transparent: true, opacity, depthWrite: false, blending: THREE.AdditiveBlending, side: THREE.DoubleSide });
  const mesh = new THREE.InstancedMesh(geo, mat, count);
  const pos = [];
  const m = new THREE.Matrix4();
  const tilt = new THREE.Matrix4().makeRotationZ(0.12);
  for (let i = 0; i < count; i++) pos.push([center[0] + (Math.random() - 0.5) * area[0], center[1] + (Math.random() - 0.5) * area[1], center[2] + (Math.random() - 0.5) * area[2], 0.7 + Math.random() * 0.6]);
  scene.add(mesh);
  return {
    mesh,
    update(dt) {
      for (let i = 0; i < count; i++) {
        const p = pos[i];
        p[1] -= speed * p[3] * dt;
        if (p[1] < center[1] - area[1] / 2) p[1] += area[1];
        m.makeTranslation(p[0], p[1], p[2]).multiply(tilt);
        mesh.setMatrixAt(i, m);
      }
      mesh.instanceMatrix.needsUpdate = true;
    },
  };
}

/** Little lights drifting about (fireflies, dust in a lamp's light). */
export function drifters(scene, { count = 60, area = [8, 3, 6], center = [0, 1.5, 0], color = 0xd8ff8a, size = 0.06, glow = true } = {}) {
  const items = [];
  const tex = glowTexture();
  for (let i = 0; i < count; i++) {
    const sp = new THREE.Sprite(new THREE.SpriteMaterial({ map: tex, color, transparent: true, blending: THREE.AdditiveBlending, depthWrite: false, toneMapped: false }));
    sp.scale.setScalar(size * (glow ? 6 : 2));
    const base = [center[0] + (Math.random() - 0.5) * area[0], center[1] + (Math.random() - 0.5) * area[1], center[2] + (Math.random() - 0.5) * area[2]];
    items.push({ sp, base, ph: Math.random() * 10, sp2: 0.2 + Math.random() * 0.5 });
    scene.add(sp);
  }
  return {
    update(t) {
      for (const it of items) {
        it.sp.position.set(it.base[0] + Math.sin(t * it.sp2 + it.ph) * 0.6, it.base[1] + Math.sin(t * it.sp2 * 1.3 + it.ph * 2) * 0.35, it.base[2] + Math.cos(t * it.sp2 * 0.8 + it.ph) * 0.5);
        it.sp.material.opacity = 0.35 + 0.65 * Math.max(0, Math.sin(t * 1.3 + it.ph * 3));
      }
    },
  };
}
