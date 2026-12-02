// "Firefly glade": your cat asleep on a mossy rock in a dark forest clearing. A beam of
// moonlight falls on it, fireflies drift about, and the grass sways.

import { THREE, stage, loop, glowSprite, sleepingCat, drifters } from './kit.js';

export const meta = { id: 'fireflies', name: 'Firefly glade', blurb: 'Your cat asleep on a mossy rock, fireflies drifting in the moonlight.' };

function grass(scene, count = 2600) {
  const blade = new THREE.BufferGeometry();
  blade.setAttribute('position', new THREE.Float32BufferAttribute([-0.025, 0, 0, 0.025, 0, 0, 0, 0.42, 0], 3));
  blade.setAttribute('normal', new THREE.Float32BufferAttribute([0, 0, 1, 0, 0, 1, 0, 0, 1], 3));
  const mat = new THREE.MeshStandardMaterial({ color: 0x2f5a3e, roughness: 0.85, side: THREE.DoubleSide });
  const time = { value: 0 };
  mat.onBeforeCompile = (sh) => {
    sh.uniforms.time = time;
    sh.vertexShader = sh.vertexShader.replace('#include <common>', '#include <common>\nuniform float time;')
      .replace('#include <begin_vertex>', `#include <begin_vertex>
        vec4 wp = instanceMatrix * vec4(0.0, 0.0, 0.0, 1.0);
        float sway = sin(time * 1.3 + wp.x * 0.7 + wp.z * 0.5) * 0.08 + sin(time * 2.7 + wp.x * 2.0) * 0.02;
        transformed.x += sway * transformed.y * 2.0;`);
  };
  const mesh = new THREE.InstancedMesh(blade, mat, count);
  const m = new THREE.Matrix4(), q = new THREE.Quaternion(), e = new THREE.Euler();
  for (let i = 0; i < count; i++) {
    const r = 1.1 + Math.pow(Math.random(), 0.7) * 9, a = Math.random() * Math.PI * 2;
    e.set((Math.random() - 0.5) * 0.3, Math.random() * Math.PI, (Math.random() - 0.5) * 0.3);
    q.setFromEuler(e);
    const sc = 0.6 + Math.random() * 0.9;
    m.compose(new THREE.Vector3(Math.cos(a) * r, 0, Math.sin(a) * r - 1), q, new THREE.Vector3(sc, sc * (0.7 + Math.random() * 0.8), sc));
    mesh.setMatrixAt(i, m);
  }
  scene.add(mesh);
  return (t) => { time.value = t; };
}

function trees(scene) {
  const bark = new THREE.MeshStandardMaterial({ color: 0x0b0f0e, roughness: 1 });
  const leaf = new THREE.MeshStandardMaterial({ color: 0x0c1a16, roughness: 1 });
  for (let i = 0; i < 34; i++) {
    const a = Math.random() * Math.PI * 2, r = 9 + Math.random() * 16;
    const x = Math.cos(a) * r, z = Math.sin(a) * r - 4;
    if (z > 3) continue;
    const h = 5 + Math.random() * 7;
    const trunk = new THREE.Mesh(new THREE.CylinderGeometry(0.18, 0.32, h, 8), bark);
    trunk.position.set(x, h / 2, z);
    scene.add(trunk);
    for (let k = 0; k < 3; k++) {
      const crown = new THREE.Mesh(new THREE.IcosahedronGeometry(1.4 + Math.random() * 1.4, 1), leaf);
      crown.position.set(x + (Math.random() - 0.5) * 1.5, h - 0.5 + k * 0.9, z + (Math.random() - 0.5) * 1.5);
      scene.add(crown);
    }
  }
}

function rock() {
  const geo = new THREE.IcosahedronGeometry(1, 5);
  const p = geo.attributes.position, v = new THREE.Vector3();
  for (let i = 0; i < p.count; i++) {
    v.fromBufferAttribute(p, i);
    const n = 1 + Math.sin(v.x * 3.1) * 0.06 + Math.sin(v.z * 4.3 + v.y) * 0.05;
    v.multiplyScalar(n);
    p.setXYZ(i, v.x * 1.25, Math.max(v.y * 0.42, -0.1), v.z * 0.95);
  }
  geo.computeVertexNormals();
  const m = new THREE.Mesh(geo, new THREE.MeshStandardMaterial({ color: 0x3a4d3c, roughness: 0.95 }));
  m.receiveShadow = true;
  m.castShadow = true;
  return m;
}

export function start(canvas, opts = {}) {
  const st = stage(canvas, { quality: opts.quality, fov: 32, bloom: [0.8, 0.5, 0.92], bg: 0x030807 });
  const { scene, camera, composer } = st;
  st.renderer.toneMappingExposure = 0.9;
  scene.fog = new THREE.FogExp2(0x06110f, 0.075);
  const ground = new THREE.Mesh(new THREE.CircleGeometry(40, 48), new THREE.MeshStandardMaterial({ color: 0x12241d, roughness: 1 }));
  ground.rotation.x = -Math.PI / 2;
  ground.receiveShadow = true;
  scene.add(ground);
  trees(scene);
  const tickGrass = grass(scene);
  const stone = rock();
  stone.position.set(0, 0.25, -1);
  scene.add(stone);

  // Moonlight from above and behind, a beam you can see, and a faint teal fill.
  const moon = new THREE.SpotLight(0xbfe6ff, 70, 30, 0.34, 0.55, 1.3);
  moon.position.set(-2.5, 12, -4);
  moon.target.position.set(0, 0.5, -1);
  moon.castShadow = true;
  moon.shadow.mapSize.set(1024, 1024);
  scene.add(moon, moon.target, new THREE.HemisphereLight(0x1d4a44, 0x030706, 0.7));
  const beam = new THREE.Mesh(new THREE.ConeGeometry(2.4, 12.5, 48, 1, true), new THREE.MeshBasicMaterial({ color: 0x9fd8ff, transparent: true, opacity: 0.045, depthWrite: false, blending: THREE.AdditiveBlending, side: THREE.DoubleSide }));
  beam.position.set(-1.25, 6.2, -2.5);
  beam.lookAt(-2.5, 12, -4);
  beam.rotateX(-Math.PI / 2);
  scene.add(beam);

  const cat = sleepingCat({ colours: opts.colours, rim: 0x9ff0d0, rimStrength: 0.55 });
  cat.group.position.set(0, 0.66, -1);
  cat.group.rotation.y = -0.5;
  cat.group.scale.setScalar(0.9);
  scene.add(cat.group);

  const flies = drifters(scene, { count: 70, area: [12, 2.6, 8], center: [0, 1.3, -1.5], color: 0xd8ff7a, size: 0.035 });
  const motes = drifters(scene, { count: 26, area: [2.4, 4, 2.4], center: [-0.8, 2.6, -1.6], color: 0xcfeaff, size: 0.012, glow: false });
  const moonDisc = glowSprite(0xdff4ff, 9, 0.35);
  moonDisc.position.set(-9, 13, -26);
  moonDisc.material.fog = false;
  scene.add(moonDisc);

  const L = loop((t) => {
    const a = t * 0.025;
    camera.position.set(Math.sin(a) * 4.2, 2.1 + Math.sin(t * 0.09) * 0.1, -1 + Math.cos(a) * 4.2);
    camera.lookAt(0, 0.7, -1);
    cat.update(t);
    tickGrass(t);
    flies.update(t);
    motes.update(t * 0.4);
    composer.render();
  });
  return { pause: L.pause, resume: L.resume, stop() { L.stop(); st.dispose(); } };
}
