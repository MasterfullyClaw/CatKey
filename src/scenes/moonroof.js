// "Moon roof": your cat sits on a rooftop ledge at night, watching a big moon over the city.
// Fairy lights along the ledge, lit windows below, mist drifting, stars, and (if you like)
// rain. The moon lights the cat from behind, so its outline glows.

import { THREE, stage, loop, glowSprite, sittingCat, rain, drifters } from './kit.js';

export const meta = { id: 'moonroof', name: 'Moon roof', blurb: 'Your cat on a rooftop under a big moon, the city glowing below.' };

function starField(n) {
  const g = new THREE.BufferGeometry();
  const p = new Float32Array(n * 3), ph = new Float32Array(n), sz = new Float32Array(n);
  for (let i = 0; i < n; i++) {
    const a = Math.random() * Math.PI - Math.PI / 2, e = 0.08 + Math.random() * 0.9;
    p[i * 3] = Math.sin(a) * Math.cos(e) * 150;
    p[i * 3 + 1] = Math.sin(e) * 150 - 10;
    p[i * 3 + 2] = -Math.cos(a) * Math.cos(e) * 150;
    ph[i] = Math.random() * 6.28;
    sz[i] = 0.6 + Math.random() * 1.6;
  }
  g.setAttribute('position', new THREE.BufferAttribute(p, 3));
  g.setAttribute('ph', new THREE.BufferAttribute(ph, 1));
  g.setAttribute('sz', new THREE.BufferAttribute(sz, 1));
  const m = new THREE.ShaderMaterial({
    uniforms: { t: { value: 0 } },
    transparent: true, depthWrite: false, blending: THREE.AdditiveBlending,
    vertexShader: 'attribute float ph; attribute float sz; uniform float t; varying float a; void main(){ a = 0.45 + 0.55 * sin(t * 1.3 + ph * 3.0); gl_PointSize = sz * 1.6; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }',
    fragmentShader: 'varying float a; void main(){ float d = length(gl_PointCoord - 0.5); gl_FragColor = vec4(vec3(0.85, 0.9, 1.0), a * smoothstep(0.5, 0.0, d)); }',
  });
  return new THREE.Points(g, m);
}

function skySphere() {
  return new THREE.Mesh(new THREE.SphereGeometry(200, 32, 16), new THREE.ShaderMaterial({
    side: THREE.BackSide, depthWrite: false,
    vertexShader: 'varying vec3 p; void main(){ p = position; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }',
    fragmentShader: 'varying vec3 p; void main(){ float h = normalize(p).y; vec3 top = vec3(0.012, 0.02, 0.05); vec3 hor = vec3(0.06, 0.09, 0.17); vec3 c = mix(hor, top, smoothstep(-0.05, 0.55, h)); c += vec3(0.08, 0.05, 0.03) * exp(-abs(h) * 9.0); gl_FragColor = vec4(c, 1.0); }',
  }));
}

function city(scene) {
  const n = 260;
  const box = new THREE.BoxGeometry(1, 1, 1);
  const mat = new THREE.MeshStandardMaterial({ color: 0x05070d, roughness: 0.95 });
  const bld = new THREE.InstancedMesh(box, mat, n);
  const win = new THREE.InstancedMesh(new THREE.PlaneGeometry(0.22, 0.3), new THREE.MeshBasicMaterial({ toneMapped: false }), 2400);
  const m = new THREE.Matrix4(), q = new THREE.Quaternion(), c = new THREE.Color();
  let w = 0;
  const flick = [];
  for (let i = 0; i < n; i++) {
    const x = (Math.random() - 0.5) * 120, z = -18 - Math.random() * 70;
    const far = Math.min(1, (-z - 18) / 40);
    const wd = 2 + Math.random() * 4, dp = 2 + Math.random() * 4, ht = 3 + Math.random() * (6 + 12 * far) * (1 - Math.abs(x) / 90);
    const y = -12 + ht / 2;
    m.compose(new THREE.Vector3(x, y, z), q, new THREE.Vector3(wd, ht, dp));
    bld.setMatrixAt(i, m);
    for (let k = 0; k < 14 && w < 2400; k++) {
      if (Math.random() < 0.45) continue;
      const wx = x + (Math.random() - 0.5) * (wd - 0.6), wy = -12 + 1 + Math.random() * (ht - 2);
      m.makeTranslation(wx, wy, z + dp / 2 + 0.01);
      win.setMatrixAt(w, m);
      const warm = Math.random() < 0.72;
      c.set(warm ? 0xffc27a : 0x9fd0ff).multiplyScalar(0.25 + Math.random() * 0.6);
      win.setColorAt(w, c);
      if (Math.random() < 0.04) flick.push([w, c.clone()]);
      w++;
    }
  }
  win.count = w;
  scene.add(bld, win);
  return (t) => {
    for (const [i, col] of flick) {
      c.copy(col).multiplyScalar(Math.sin(t * 2 + i) > 0.7 ? 0.15 : 1);
      win.setColorAt(i, c);
    }
    if (flick.length) win.instanceColor.needsUpdate = true;
  };
}

function mist(scene) {
  const c = document.createElement('canvas');
  c.width = c.height = 256;
  const g = c.getContext('2d');
  for (let i = 0; i < 40; i++) {
    const x = Math.random() * 256, y = Math.random() * 256, r = 30 + Math.random() * 70;
    const rg = g.createRadialGradient(x, y, 0, x, y, r);
    rg.addColorStop(0, 'rgba(120,140,200,.06)');
    rg.addColorStop(1, 'rgba(150,170,220,0)');
    g.fillStyle = rg;
    g.fillRect(0, 0, 256, 256);
  }
  const tex = new THREE.CanvasTexture(c);
  tex.wrapS = tex.wrapT = THREE.RepeatWrapping;
  const planes = [];
  for (let i = 0; i < 3; i++) {
    const p = new THREE.Mesh(new THREE.PlaneGeometry(90, 14), new THREE.MeshBasicMaterial({ map: tex, transparent: true, opacity: 0.3, depthWrite: false }));
    p.position.set(0, -6 + i * 2.5, -16 - i * 10);
    scene.add(p);
    planes.push(p);
  }
  return (t) => planes.forEach((p, i) => { p.material.map.offset.x = t * 0.004 * (i + 1); });
}

export function start(canvas, opts = {}) {
  const st = stage(canvas, { quality: opts.quality, fov: 34, bloom: [0.62, 0.45, 0.9] });
  const { scene, camera, composer } = st;
  scene.fog = new THREE.FogExp2(0x070b16, 0.02);
  st.renderer.toneMappingExposure = 0.85;
  scene.add(skySphere(), starField(1400));

  // The moon, low and big, with its halo.
  const moonPos = new THREE.Vector3(-14, 9, -60);
  const moon = new THREE.Mesh(new THREE.CircleGeometry(3.0, 64), new THREE.MeshBasicMaterial({ color: 0xfff1d6, toneMapped: false, fog: false }));
  moon.position.copy(moonPos);
  const halo = glowSprite(0xffe2b0, 26, 0.28);
  halo.material.fog = false;
  halo.position.copy(moonPos).add(new THREE.Vector3(0, 0, -1));
  scene.add(moon, halo);

  const tickCity = city(scene);

  // The rooftop: a ledge and the roof behind it, wet from the rain.
  const concrete = new THREE.MeshStandardMaterial({ color: 0x1a1d26, roughness: opts.rain === false ? 0.9 : 0.55, metalness: 0.05 });
  const ledge = new THREE.Mesh(new THREE.BoxGeometry(9, 0.36, 0.8), concrete);
  ledge.position.set(0, -0.18, 0);
  ledge.receiveShadow = true;
  const roof = new THREE.Mesh(new THREE.BoxGeometry(9, 0.2, 7), concrete);
  roof.position.set(0, -0.7, 3.6);
  roof.receiveShadow = true;
  const wall = new THREE.Mesh(new THREE.BoxGeometry(9, 4, 0.5), new THREE.MeshStandardMaterial({ color: 0x0d0f15, roughness: 0.9 }));
  wall.position.set(0, -2.3, -0.1);
  scene.add(ledge, roof, wall);
  // An antenna and a chimney, for the skyline of our own roof.
  const pole = new THREE.Mesh(new THREE.CylinderGeometry(0.03, 0.03, 3.2), concrete);
  pole.position.set(-3.4, 1.4, 0.8);
  const chimney = new THREE.Mesh(new THREE.BoxGeometry(0.7, 1.4, 0.7), new THREE.MeshStandardMaterial({ color: 0x14161d, roughness: 0.9 }));
  chimney.position.set(3.6, 0.5, 1.6);
  scene.add(pole, chimney);
  const tip = glowSprite(0xff4d4d, 0.5, 0.9);
  tip.position.set(-3.4, 3.05, 0.8);
  scene.add(tip);

  // Fairy lights strung along the ledge.
  const bulbs = [];
  // Draped along the far side of the ledge, below the cat.
  const curve = new THREE.CatmullRomCurve3([...Array(9)].map((_, i) => new THREE.Vector3(-4.4 + i * 1.1, -0.06 - Math.sin((i / 8) * Math.PI * 4) ** 2 * 0.22, -0.44)));
  const wire = new THREE.Mesh(new THREE.TubeGeometry(curve, 80, 0.006, 4), new THREE.MeshBasicMaterial({ color: 0x111111 }));
  scene.add(wire);
  for (let i = 0; i <= 26; i++) {
    const p = curve.getPoint(i / 26);
    const b = glowSprite(i % 3 ? 0xffc078 : 0xff9ccc, 0.26, 0.85);
    b.position.copy(p).add(new THREE.Vector3(0, -0.05, 0));
    scene.add(b);
    bulbs.push(b);
  }
  const warm = new THREE.PointLight(0xffb070, 0.8, 3.2, 1.8);
  warm.position.set(0.4, 0.75, 0.9);
  scene.add(warm);

  // Light: the moon from behind (the rim on the cat), a cool sky fill, the warm bulbs in front.
  const moonLight = new THREE.DirectionalLight(0xb9ccff, 1.3);
  moonLight.position.set(-6, 6, -10);
  moonLight.castShadow = true;
  moonLight.shadow.mapSize.set(1024, 1024);
  moonLight.shadow.camera.left = -4; moonLight.shadow.camera.right = 4; moonLight.shadow.camera.top = 4; moonLight.shadow.camera.bottom = -4;
  scene.add(moonLight, new THREE.HemisphereLight(0x1c2844, 0x050608, 0.22));

  // The cat, on the ledge, looking at the moon.
  const cat = sittingCat({ colours: opts.colours, rim: 0x8fa8e8, rimStrength: 0.55, eyes: 0xd7ff8a });
  cat.group.position.set(0.7, 0.0, 0.05);
  cat.group.rotation.y = Math.PI + 0.55;
  cat.group.scale.setScalar(0.95);
  scene.add(cat.group);

  const drops = opts.rain === false ? null : rain(scene, { count: 1300, area: [26, 16, 14], center: [0, 4, -5.5], opacity: 0.14 });
  const dust = drifters(scene, { count: 18, area: [7, 1.6, 2], center: [0, 0.9, 0.6], color: 0xffd9a0, size: 0.03 });

  const L = loop((t, dt) => {
    camera.position.set(2.6 + Math.sin(t * 0.07) * 0.35, 1.55 + Math.sin(t * 0.11) * 0.08, 5.2 + Math.cos(t * 0.05) * 0.2);
    camera.lookAt(-0.9, 1.25, -3);
    cat.update(t);
    tickCity(t);
    dust.update(t);
    drops?.update(dt);
    bulbs.forEach((b, i) => { b.material.opacity = 0.6 + 0.25 * Math.sin(t * 2.2 + i * 1.7); });
    tip.material.opacity = Math.sin(t * 2) > 0.2 ? 0.95 : 0.15;
    composer.render();
  });
  return { pause: L.pause, resume: L.resume, stop() { L.stop(); st.dispose(); } };
}
