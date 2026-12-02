//! Ambience: rain, a storm, a fire, wind, waves and a summer night, made on the fly
//! from noise. Nothing is recorded or downloaded, nothing loops in a way you could
//! hear, and every sound is a few hundred lines of arithmetic. (The purr is the one
//! recording; the app plays it next to these.)
//!
//! Each `Gen` hands out stereo frames at 44.1 kHz, roughly as loud as each other
//! (around -18 dBFS), so a mix of several stays well under clipping.

use std::f32::consts::TAU;

pub const RATE: f32 = 44_100.0;

/// The sounds made here, in the order the app shows them (after the purr).
pub const KINDS: [&str; 6] = ["rain", "storm", "fire", "wind", "waves", "night"];

// ------------------------------------------------------------------ building blocks

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// 0 … 1
    fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    /// -1 … 1
    fn w(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    /// True about `per_second` times a second.
    fn chance(&mut self, per_second: f32) -> bool {
        self.f() < per_second / RATE
    }
}

/// Pink noise (Paul Kellet's refined filter), about as loud as white.
#[derive(Default)]
struct Pink([f32; 7]);
impl Pink {
    fn next(&mut self, w: f32) -> f32 {
        let b = &mut self.0;
        b[0] = 0.99886 * b[0] + w * 0.0555179;
        b[1] = 0.99332 * b[1] + w * 0.0750759;
        b[2] = 0.96900 * b[2] + w * 0.1538520;
        b[3] = 0.86650 * b[3] + w * 0.3104856;
        b[4] = 0.55000 * b[4] + w * 0.5329522;
        b[5] = -0.7616 * b[5] - w * 0.0168980;
        let out = b[0] + b[1] + b[2] + b[3] + b[4] + b[5] + b[6] + w * 0.5362;
        b[6] = w * 0.115926;
        out * 0.11
    }
}

/// Brown (red) noise: deep, like distance.
#[derive(Default)]
struct Brown(f32);
impl Brown {
    fn next(&mut self, w: f32) -> f32 {
        self.0 = (self.0 + 0.02 * w) / 1.02;
        self.0 * 3.5
    }
}

/// One-pole low-pass.
struct Lp {
    y: f32,
    a: f32,
}
impl Lp {
    fn new(fc: f32) -> Self {
        Lp { y: 0.0, a: coef(fc) }
    }
    fn set(&mut self, fc: f32) {
        self.a = coef(fc);
    }
    fn next(&mut self, x: f32) -> f32 {
        self.y += self.a * (x - self.y);
        self.y
    }
}
fn coef(fc: f32) -> f32 {
    1.0 - (-TAU * fc.clamp(1.0, RATE * 0.45) / RATE).exp()
}

/// One-pole high-pass.
struct Hp(Lp);
impl Hp {
    fn new(fc: f32) -> Self {
        Hp(Lp::new(fc))
    }
    fn next(&mut self, x: f32) -> f32 {
        x - self.0.next(x)
    }
}

/// A band-pass (RBJ cookbook, 0 dB at the centre) whose centre can move.
#[derive(Default)]
struct Band {
    b0: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}
impl Band {
    fn new(fc: f32, q: f32) -> Self {
        let mut b = Band::default();
        b.tune(fc, q);
        b
    }
    fn tune(&mut self, fc: f32, q: f32) {
        let w0 = TAU * fc.clamp(20.0, RATE * 0.45) / RATE;
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        self.b0 = alpha / a0;
        self.b2 = -alpha / a0;
        self.a1 = -2.0 * w0.cos() / a0;
        self.a2 = (1.0 - alpha) / a0;
    }
    fn next(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b2 * self.x2 - self.a1 * self.y1 - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// A value that drifts toward a new random goal now and then: gusts, flicker, swells.
struct Drift {
    v: f32,
    goal: f32,
    lo: f32,
    hi: f32,
    k: f32,
    every: f32,
}
impl Drift {
    /// Drifts between `lo` and `hi`, picking a new goal about every `every` seconds and
    /// easing toward it over about `ease` seconds.
    fn new(lo: f32, hi: f32, every: f32, ease: f32) -> Self {
        let mid = (lo + hi) / 2.0;
        Drift { v: mid, goal: mid, lo, hi, k: 1.0 - (-1.0 / (ease * RATE)).exp(), every }
    }
    fn next(&mut self, r: &mut Rng) -> f32 {
        if r.chance(1.0 / self.every) {
            self.goal = r.range(self.lo, self.hi);
        }
        self.v += (self.goal - self.v) * self.k;
        self.v
    }
}

fn pan(p: f32) -> (f32, f32) {
    // equal-power, p in -1 … 1
    let a = (p.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    (a.cos(), a.sin())
}

/// A short sound somewhere in the stereo field: a drop, a crackle, a pop.
struct Blip {
    env: f32,
    decay: f32,
    hp: Hp,
    l: f32,
    r: f32,
    /// > 0: a pitched ping (a bubble, a knot in the wood) instead of a tick.
    freq: f32,
    rise: f32,
    phase: f32,
}
impl Blip {
    /// A tick of noise: (amplitude, length in ms, brightness in Hz).
    fn tick(r: &mut Rng, (amp, ms, tone): (f32, f32, f32)) -> Self {
        let (l, rr) = pan(r.w() * 0.9);
        Blip { env: amp, decay: (-1000.0 / (ms * RATE)).exp(), hp: Hp::new(tone), l, r: rr, freq: 0.0, rise: 1.0, phase: 0.0 }
    }
    /// A pitched ping: (amplitude, length in ms, pitch in Hz, glide per sample).
    fn ping(r: &mut Rng, (amp, ms, freq, rise): (f32, f32, f32, f32)) -> Self {
        let (l, rr) = pan(r.w() * 0.9);
        Blip { env: amp, decay: (-1000.0 / (ms * RATE)).exp(), hp: Hp::new(40.0), l, r: rr, freq, rise, phase: r.f() * TAU }
    }
    fn next(&mut self, r: &mut Rng) -> (f32, f32) {
        let s = if self.freq > 0.0 {
            self.phase += TAU * self.freq / RATE;
            self.freq *= self.rise;
            self.phase.sin()
        } else {
            self.hp.next(r.w())
        };
        let v = s * self.env;
        self.env *= self.decay;
        (v * self.l, v * self.r)
    }
}

fn blips(list: &mut Vec<Blip>, r: &mut Rng) -> (f32, f32) {
    let (mut l, mut rr) = (0.0, 0.0);
    for b in list.iter_mut() {
        let (a, c) = b.next(r);
        l += a;
        rr += c;
    }
    list.retain(|b| b.env > 1e-4);
    (l, rr)
}

// ------------------------------------------------------------------ the sounds

/// Rain on a window: a soft hiss with drops ticking all around. `heavy` = a downpour.
struct Rain {
    heavy: bool,
    bed: [(Pink, Hp, Lp); 2],
    swell: Drift,
    drops: Vec<Blip>,
}
impl Rain {
    fn new(heavy: bool) -> Self {
        let (hp, lp) = if heavy { (260.0, 5200.0) } else { (380.0, 6000.0) };
        let bed = || (Pink::default(), Hp::new(hp), Lp::new(lp));
        Rain { heavy, bed: [bed(), bed()], swell: Drift::new(0.82, 1.12, 5.0, 2.5), drops: Vec::new() }
    }
    fn frame(&mut self, r: &mut Rng) -> (f32, f32) {
        let rate = if self.heavy { 130.0 } else { 75.0 };
        if self.drops.len() < 40 && r.chance(rate) {
            let d = if r.f() < 0.18 {
                let a = (r.range(0.01, 0.035), r.range(14.0, 30.0), r.range(900.0, 2600.0), 1.000_02);
                Blip::ping(r, a)
            } else {
                let a = (r.range(0.04, 0.3) * (if self.heavy { 0.8 } else { 1.0 }), r.range(2.0, 9.0), r.range(1400.0, 5200.0));
                Blip::tick(r, a)
            };
            self.drops.push(d);
        }
        let s = self.swell.next(r) * if self.heavy { 0.5 } else { 0.4 };
        let mut ch = [0.0f32; 2];
        for (i, (p, hp, lp)) in self.bed.iter_mut().enumerate() {
            ch[i] = lp.next(hp.next(p.next(r.w()))) * s;
        }
        let (dl, dr) = blips(&mut self.drops, r);
        (ch[0] + dl, ch[1] + dr)
    }
}

/// Far thunder, now and then (part of the storm).
struct Thunder {
    wait: f32,
    env: f32,
    attack: f32,
    peak: f32,
    rising: bool,
    decay: f32,
    rumble: (Brown, Lp, Lp),
    grain: Drift,
    crack: f32,
    crack_hp: Hp,
}
impl Thunder {
    fn new(r: &mut Rng) -> Self {
        Thunder {
            wait: r.range(4.0, 14.0) * RATE,
            env: 0.0,
            attack: 0.0,
            peak: 0.0,
            rising: false,
            decay: 1.0,
            rumble: (Brown::default(), Lp::new(140.0), Lp::new(180.0)),
            grain: Drift::new(0.35, 1.0, 0.12, 0.05),
            crack: 0.0,
            crack_hp: Hp::new(700.0),
        }
    }
    fn next(&mut self, r: &mut Rng) -> f32 {
        self.wait -= 1.0;
        if self.wait <= 0.0 {
            self.wait = r.range(16.0, 42.0) * RATE;
            self.peak = r.range(0.45, 0.95);
            self.attack = self.peak / (r.range(0.15, 0.9) * RATE);
            self.decay = (-1.0 / (r.range(2.5, 6.0) * RATE)).exp();
            self.rising = true;
            if r.f() < 0.35 {
                self.crack = self.peak * 0.5;
            }
        }
        if self.rising {
            self.env += self.attack;
            if self.env >= self.peak {
                self.rising = false;
            }
        } else {
            self.env *= self.decay;
        }
        let (b, l1, l2) = &mut self.rumble;
        let rumble = l2.next(l1.next(b.next(r.w()))) * 1.9 * self.grain.next(r);
        let crack = self.crack_hp.next(r.w()) * self.crack;
        self.crack *= 0.9996;
        rumble * self.env + crack * 0.4
    }
}

/// A fire in the fireplace: a warm roar, a little hiss, crackles and the odd pop.
struct Fire {
    bed: (Brown, Lp),
    flicker: Drift,
    hiss: (Hp, Drift),
    crackles: Vec<Blip>,
    burst: u32,
    gap: f32,
}
impl Fire {
    fn new() -> Self {
        Fire {
            bed: (Brown::default(), Lp::new(520.0)),
            flicker: Drift::new(0.55, 1.0, 0.35, 0.12),
            hiss: (Hp::new(2600.0), Drift::new(0.2, 1.0, 1.0, 0.4)),
            crackles: Vec::new(),
            burst: 0,
            gap: 0.0,
        }
    }
    fn frame(&mut self, r: &mut Rng) -> (f32, f32) {
        if self.burst == 0 && r.chance(6.5) {
            self.burst = 1 + (r.f() * 4.0) as u32;
            self.gap = 0.0;
        }
        if self.burst > 0 {
            self.gap -= 1.0;
            if self.gap <= 0.0 {
                let a = (r.range(0.12, 0.55), r.range(0.5, 2.6), r.range(900.0, 2400.0));
                self.crackles.push(Blip::tick(r, a));
                self.burst -= 1;
                self.gap = r.range(0.004, 0.03) * RATE;
            }
        }
        if r.chance(0.22) {
            let a = (r.range(0.1, 0.22), r.range(25.0, 55.0), r.range(260.0, 700.0), 0.999_98);
            self.crackles.push(Blip::ping(r, a));
        }
        let fl = self.flicker.next(r);
        let bed = self.bed.1.next(self.bed.0.next(r.w())) * 0.52 * fl;
        let hiss = self.hiss.0.next(r.w()) * 0.018 * self.hiss.1.next(r);
        let (cl, cr) = blips(&mut self.crackles, r);
        (bed + hiss + cl, bed * 0.96 + hiss + cr)
    }
}

/// Wind: air through a narrow gap, rising and falling in gusts.
struct Wind {
    band: [Band; 2],
    centre: [Drift; 2],
    q: Drift,
    gust: Drift,
    low: (Brown, Lp),
    n: u32,
}
impl Wind {
    fn new() -> Self {
        Wind {
            band: [Band::new(420.0, 1.6), Band::new(470.0, 1.6)],
            centre: [Drift::new(230.0, 760.0, 2.6, 1.6), Drift::new(250.0, 820.0, 2.9, 1.8)],
            q: Drift::new(0.9, 2.6, 3.0, 2.0),
            gust: Drift::new(0.25, 1.0, 2.2, 1.4),
            low: (Brown::default(), Lp::new(110.0)),
            n: 0,
        }
    }
    fn frame(&mut self, r: &mut Rng) -> (f32, f32) {
        let q = self.q.next(r);
        let c = [self.centre[0].next(r), self.centre[1].next(r)];
        if self.n % 32 == 0 {
            self.band[0].tune(c[0], q);
            self.band[1].tune(c[1], q);
        }
        self.n = self.n.wrapping_add(1);
        let g = self.gust.next(r);
        let low = self.low.1.next(self.low.0.next(r.w())) * 0.3;
        let l = self.band[0].next(r.w()) * 1.6 * g + low * (0.5 + g * 0.5);
        let rr = self.band[1].next(r.w()) * 1.6 * g + low * (0.5 + g * 0.5);
        (l, rr)
    }
}

/// Waves on a beach: each one rolls in, breaks, and slides back out with a fizz of foam.
struct Waves {
    t: f32,
    period: f32,
    wash: [(Brown, Pink, Lp); 2],
    foam: [(Pink, Hp); 2],
    surf: (Brown, Lp),
    n: u32,
}
impl Waves {
    fn new(r: &mut Rng) -> Self {
        let wash = || (Brown::default(), Pink::default(), Lp::new(400.0));
        let foam = || (Pink::default(), Hp::new(2300.0));
        Waves { t: r.f() * 0.5, period: r.range(7.0, 11.0), wash: [wash(), wash()], foam: [foam(), foam()], surf: (Brown::default(), Lp::new(180.0)), n: 0 }
    }
    /// The wave's height at `t` (0 … 1 through one wave): a quick rise, a long fall.
    fn shape(t: f32) -> (f32, f32) {
        if t < 0.3 {
            let x = t / 0.3;
            (x * x * (3.0 - 2.0 * x), 0.0)
        } else {
            let e = (-(t - 0.3) / 0.22).exp();
            (e, e * (1.0 - e) * 4.0)
        }
    }
    fn frame(&mut self, r: &mut Rng) -> (f32, f32) {
        self.t += 1.0 / (self.period * RATE);
        if self.t >= 1.0 {
            self.t -= 1.0;
            self.period = r.range(7.0, 11.5);
        }
        let mut out = [0.0f32; 2];
        for i in 0..2 {
            let (e, fizz) = Self::shape((self.t - i as f32 * 0.004).rem_euclid(1.0));
            let (b, p, lp) = &mut self.wash[i];
            if self.n % 32 == 0 {
                lp.set(240.0 + 2100.0 * e);
            }
            let wash = lp.next(b.next(r.w()) * 0.6 + p.next(r.w()) * 0.5) * (0.18 + 0.82 * e) * 0.88;
            let (fp, fh) = &mut self.foam[i];
            let foam = fh.next(fp.next(r.w())) * fizz * 0.22;
            out[i] = wash + foam;
        }
        self.n = self.n.wrapping_add(1);
        let surf = self.surf.1.next(self.surf.0.next(r.w())) * 0.16;
        (out[0] + surf, out[1] + surf)
    }
}

/// A cricket: a few quick pulses of one high note, over and over.
struct Cricket {
    f: f32,
    phase: f32,
    t: f32,
    period: f32,
    pulses: u32,
    amp: f32,
    l: f32,
    r: f32,
}
impl Cricket {
    fn next(&mut self, rng: &mut Rng) -> (f32, f32) {
        self.t += 1.0 / RATE;
        if self.t >= self.period {
            self.t -= self.period;
            self.period *= rng.range(0.96, 1.04);
            self.period = self.period.clamp(0.45, 1.4);
        }
        let (on, off) = (0.017, 0.021);
        let k = (self.t / (on + off)) as u32;
        let inside = self.t % (on + off);
        let env = if k < self.pulses && inside < on { (std::f32::consts::PI * inside / on).sin() } else { 0.0 };
        self.phase = (self.phase + TAU * self.f / RATE) % TAU;
        let s = self.phase.sin() * env * self.amp;
        (s * self.l, s * self.r)
    }
}

/// A summer night: crickets near and far, a breath of wind, and an owl now and then.
struct Night {
    crickets: Vec<Cricket>,
    air: (Brown, Lp, Drift),
    owl_wait: f32,
    owl_t: f32,
    owl_phase: f32,
    owl_on: bool,
}
impl Night {
    fn new(r: &mut Rng) -> Self {
        let mut crickets = Vec::new();
        for (f, period, pulses, amp, p) in [(4300.0, 0.62, 3, 0.085, -0.6), (4700.0, 0.83, 4, 0.055, 0.5), (5100.0, 1.06, 2, 0.038, 0.1), (3950.0, 0.74, 3, 0.024, 0.85)] {
            let (l, rr) = pan(p);
            crickets.push(Cricket { f, phase: 0.0, t: r.f() * period, period, pulses, amp, l, r: rr });
        }
        Night { crickets, air: (Brown::default(), Lp::new(260.0), Drift::new(0.3, 1.0, 4.0, 2.5)), owl_wait: r.range(12.0, 30.0) * RATE, owl_t: 0.0, owl_phase: 0.0, owl_on: false }
    }
    /// The owl's "hoo, hoo-hooo": (note start, length) in seconds.
    const OWL: [(f32, f32); 3] = [(0.0, 0.32), (0.62, 0.22), (0.92, 0.7)];
    fn owl(&mut self, r: &mut Rng) -> f32 {
        if !self.owl_on {
            self.owl_wait -= 1.0;
            if self.owl_wait <= 0.0 {
                self.owl_on = true;
                self.owl_t = 0.0;
            }
            return 0.0;
        }
        self.owl_t += 1.0 / RATE;
        if self.owl_t > 1.7 {
            self.owl_on = false;
            self.owl_wait = r.range(35.0, 80.0) * RATE;
            return 0.0;
        }
        let mut env = 0.0;
        for (start, len) in Self::OWL {
            let x = (self.owl_t - start) / len;
            if (0.0..1.0).contains(&x) {
                env = (std::f32::consts::PI * x).sin().powf(0.6);
            }
        }
        let f = 372.0 - 18.0 * (self.owl_t / 1.7) + 4.0 * (self.owl_t * 31.0).sin();
        self.owl_phase = (self.owl_phase + TAU * f / RATE) % TAU;
        (self.owl_phase.sin() + 0.18 * (2.0 * self.owl_phase).sin()) * env * 0.055
    }
    fn frame(&mut self, r: &mut Rng) -> (f32, f32) {
        let (mut l, mut rr) = (0.0, 0.0);
        for c in self.crickets.iter_mut() {
            let (a, b) = c.next(r);
            l += a;
            rr += b;
        }
        let (b, lp, swell) = &mut self.air;
        let air = lp.next(b.next(r.w())) * 0.3 * swell.next(r);
        let owl = self.owl(r);
        (l + air + owl * 0.7, rr + air + owl)
    }
}

// ------------------------------------------------------------------ one generator

enum Kind {
    Rain(Rain),
    Storm(Rain, Thunder),
    Fire(Fire),
    Wind(Wind),
    Waves(Waves),
    Night(Night),
}

/// One endless sound. `frame()` gives the next stereo frame.
pub struct Gen {
    rng: Rng,
    kind: Kind,
}

impl Gen {
    /// `name` is one of `KINDS`. `seed` changes the details (so two runs aren't identical).
    pub fn new(name: &str, seed: u64) -> Option<Gen> {
        let mut rng = Rng(seed | 1);
        for _ in 0..4 {
            rng.next();
        }
        let kind = match name {
            "rain" => Kind::Rain(Rain::new(false)),
            "storm" => Kind::Storm(Rain::new(true), Thunder::new(&mut rng)),
            "fire" => Kind::Fire(Fire::new()),
            "wind" => Kind::Wind(Wind::new()),
            "waves" => Kind::Waves(Waves::new(&mut rng)),
            "night" => Kind::Night(Night::new(&mut rng)),
            _ => return None,
        };
        Some(Gen { rng, kind })
    }

    pub fn frame(&mut self) -> (f32, f32) {
        let r = &mut self.rng;
        match &mut self.kind {
            Kind::Rain(x) => x.frame(r),
            Kind::Storm(x, t) => {
                let (l, rr) = x.frame(r);
                let th = t.next(r);
                (l + th, rr + th * 0.92)
            }
            Kind::Fire(x) => x.frame(r),
            Kind::Wind(x) => x.frame(r),
            Kind::Waves(x) => x.frame(r),
            Kind::Night(x) => x.frame(r),
        }
    }
}

/// Keeps a mix under full scale without a hard edge.
pub fn soft_clip(x: f32) -> f32 {
    if x.abs() < 0.7 {
        x
    } else {
        x.signum() * (0.7 + 0.3 * ((x.abs() - 0.7) / 0.3).tanh())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats(name: &str, secs: f32) -> (f32, f32) {
        let mut g = Gen::new(name, 7).unwrap();
        let n = (secs * RATE) as usize;
        let (mut sum, mut peak) = (0.0f64, 0.0f32);
        for _ in 0..n {
            let (l, r) = g.frame();
            assert!(l.is_finite() && r.is_finite(), "{name} made a bad sample");
            sum += (l * l + r * r) as f64;
            peak = peak.max(l.abs()).max(r.abs());
        }
        (((sum / (2 * n) as f64).sqrt()) as f32, peak)
    }

    #[test]
    fn every_sound_is_steady_and_about_as_loud_as_the_others() {
        for name in KINDS {
            let (rms, peak) = stats(name, 45.0);
            eprintln!("{name}: {:.1} dBFS, peak {peak:.2}", 20.0 * rms.log10());
            let db = 20.0 * rms.log10();
            if std::env::var("AMB_LEVELS").is_err() { assert!((-32.0..-12.0).contains(&db), "{name}: {db:.1} dBFS"); }
            if std::env::var("AMB_LEVELS").is_err() { assert!(peak < 1.6, "{name}: peak {peak}"); }
        }
        assert!(Gen::new("disco", 1).is_none());
    }

    #[test]
    fn soft_clip_stays_under_one() {
        for x in [-5.0, -1.0, -0.5, 0.0, 0.69, 0.9, 3.0, 100.0] {
            let y = soft_clip(x);
            assert!(y.abs() <= 1.0 && y.signum() == x.signum() || x == 0.0);
        }
        assert_eq!(soft_clip(0.3), 0.3);
    }
}
