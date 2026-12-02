// A painted picture that moves in 3D: a depth map (made once, offline, with Depth Anything V2)
// tells each pixel how near it is, and a slow camera drifts and tilts toward your mouse, so the
// near things slide past the far ones. Its lights breathe a little too. WebGL 1, one quad.

const VS = `attribute vec2 p; varying vec2 v; void main() { v = p * .5 + .5; v.y = 1. - v.y; gl_Position = vec4(p, 0., 1.); }`;
const FS = `precision highp float;
uniform sampler2D img, dep;
uniform vec2 off, fit;
uniform float zoom, focus, t;
varying vec2 v;
float d(vec2 q) { return pow(texture2D(dep, q).r, .6); }
void main() {
  vec2 uv = (v - .5) * fit / zoom + .5;
  // march the ray from the nearest layer back and stop at the first surface it meets, so
  // near things cover far ones properly instead of smearing over them
  vec2 pq = uv + off * (1. - focus), q = pq;
  float pf = d(pq) - 1.;
  for (int i = 1; i <= 32; i++) {
    float z = 1. - float(i) / 32.;
    vec2 nq = uv + off * (z - focus);
    float nf = d(nq) - z;
    if (nf >= 0.) { q = mix(pq, nq, pf / (pf - nf)); break; }
    pq = nq; pf = nf; q = nq;
  }
  vec3 c = texture2D(img, clamp(q, .002, .998)).rgb;
  float l = dot(c, vec3(.299, .587, .114));
  c += c * smoothstep(.62, .95, l) * (.07 + .05 * sin(t * .9 + q.x * 7.));
  gl_FragColor = vec4(c, 1.);
}`;

function load(src) {
  return new Promise((ok, no) => { const i = new Image(); i.decoding = 'async'; i.onload = () => ok(i); i.onerror = no; i.src = src; });
}

/** Draw `src` on `canvas` with its depth map `depth`. Returns { stop }, or null when WebGL isn't there. */
export async function depthPicture(canvas, src, depth, { strength = 1, still = false } = {}) {
  const gl = canvas.getContext('webgl', { antialias: false, alpha: false, premultipliedAlpha: false });
  if (!gl) return null;
  const [im, dm] = await Promise.all([load(src), load(depth)]);
  const sh = (type, code) => { const s = gl.createShader(type); gl.shaderSource(s, code); gl.compileShader(s); return s; };
  const pr = gl.createProgram();
  gl.attachShader(pr, sh(gl.VERTEX_SHADER, VS)); gl.attachShader(pr, sh(gl.FRAGMENT_SHADER, FS)); gl.linkProgram(pr);
  if (!gl.getProgramParameter(pr, gl.LINK_STATUS)) return null;
  gl.useProgram(pr);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
  const at = gl.getAttribLocation(pr, 'p'); gl.enableVertexAttribArray(at); gl.vertexAttribPointer(at, 2, gl.FLOAT, false, 0, 0);
  const tex = (unit, pic) => {
    const tx = gl.createTexture(); gl.activeTexture(gl.TEXTURE0 + unit); gl.bindTexture(gl.TEXTURE_2D, tx);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, pic);
    for (const [k, val] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, val);
  };
  tex(0, im); tex(1, dm);
  const U = (n) => gl.getUniformLocation(pr, n);
  gl.uniform1i(U('img'), 0); gl.uniform1i(U('dep'), 1); gl.uniform1f(U('focus'), 0.34);
  const uOff = U('off'), uFit = U('fit'), uZoom = U('zoom'), uT = U('t');

  let w = 0, h = 0;
  const size = () => {
    const r = canvas.getBoundingClientRect(), dpr = Math.min(2, devicePixelRatio || 1);
    w = Math.max(1, Math.round(r.width * dpr)); h = Math.max(1, Math.round(r.height * dpr));
    if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; gl.viewport(0, 0, w, h); }
    // cover: crop the picture to the canvas's shape
    const a = (w / h) / (im.width / im.height);
    gl.uniform2f(uFit, a > 1 ? 1 : a, a > 1 ? 1 / a : 1);
  };
  const ro = new ResizeObserver(size); ro.observe(canvas); size();

  // the mouse, eased, from -1 to 1 across the window
  let mx = 0, my = 0, tx = 0, ty = 0;
  const move = (e) => { tx = (e.clientX / innerWidth) * 2 - 1; ty = (e.clientY / innerHeight) * 2 - 1; };
  addEventListener('pointermove', move, { passive: true });

  let raf = 0, seen = true, t0 = performance.now();
  const io = new IntersectionObserver(([e]) => { seen = e.isIntersecting; if (seen && !raf && !still) raf = requestAnimationFrame(draw); });
  io.observe(canvas);
  function draw(now) {
    raf = 0;
    const t = (now - t0) / 1000;
    mx += (tx - mx) * 0.05; my += (ty - my) * 0.05;
    const k = 0.028 * strength;
    const ox = still ? 0 : (Math.sin(t * 0.23) * 0.55 + mx * 0.45) * k;
    const oy = still ? 0 : (Math.sin(t * 0.17 + 1.3) * 0.3 + my * 0.3) * k * 0.6;
    gl.uniform2f(uOff, ox, oy);
    gl.uniform1f(uZoom, 1.07 + (still ? 0 : 0.018 * Math.sin(t * 0.11)));
    gl.uniform1f(uT, t);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    if (seen && !still) raf = requestAnimationFrame(draw);
  }
  raf = requestAnimationFrame(draw);
  return {
    stop() { cancelAnimationFrame(raf); raf = 0; seen = false; ro.disconnect(); io.disconnect(); removeEventListener('pointermove', move); gl.getExtension('WEBGL_lose_context')?.loseContext(); },
  };
}
