//! The ambience player: the purr, plus rain, a storm, a fire, wind, waves and a summer
//! night (made on the fly by `catkey_core::ambience`), each fading in and out on its own
//! channel of one mixer. It has its own thread and its own audio output, so it plays
//! with every window closed, and it lets go of the speakers a few seconds after the last
//! sound stops. Nothing plays until you ask.

use catkey_core::ambience::{soft_clip, Gen};
use catkey_core::config::AmbienceSettings;
use serde::Serialize;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

/// Every sound, in the order the app shows them.
pub const IDS: [&str; 7] = ["purr", "rain", "storm", "fire", "wind", "waves", "night"];

static PURR_WAV: &[u8] = include_bytes!("../sounds/purr.wav");

struct Ctl {
    on: [bool; 7],
    level: [u32; 7],
    master: u32,
}
static CTL: Mutex<Ctl> = Mutex::new(Ctl { on: [false; 7], level: [45, 55, 50, 55, 40, 50, 50], master: 80 });
/// How loud each sound should be right now (f32 bits); the voices glide toward it.
static TARGET: [AtomicU32; 7] = [const { AtomicU32::new(0) }; 7];
/// Wakes the mixer thread (None while it isn't running).
static TX: Mutex<Option<Sender<()>>> = Mutex::new(None);
static APP: Mutex<Option<AppHandle>> = Mutex::new(None);

#[derive(Serialize, Clone)]
pub struct Layer {
    pub id: &'static str,
    pub on: bool,
    pub level: u32,
}

#[derive(Serialize, Clone)]
pub struct State {
    pub layers: Vec<Layer>,
    pub volume: u32,
}

fn index(id: &str) -> Option<usize> {
    IDS.iter().position(|x| *x == id)
}

pub fn start(app: &AppHandle) {
    *APP.lock().unwrap() = Some(app.clone());
}

/// The levels from the settings (the purr's from `purr_volume`). Playing sounds follow.
pub fn configure(a: &AmbienceSettings, purr_volume: u32) {
    if let Ok(mut c) = CTL.lock() {
        c.master = a.volume.min(100);
        c.level[0] = purr_volume.min(100);
        for (i, id) in IDS.iter().enumerate().skip(1) {
            c.level[i] = a.level(id);
        }
        retarget(&c);
    }
}

pub fn state() -> State {
    let c = CTL.lock().unwrap();
    State { layers: IDS.iter().enumerate().map(|(i, id)| Layer { id, on: c.on[i], level: c.level[i] }).collect(), volume: c.master }
}

pub fn is_on(id: &str) -> bool {
    index(id).map(|i| CTL.lock().map(|c| c.on[i]).unwrap_or(false)).unwrap_or(false)
}

/// Turn one sound on or off and/or set its level. Returns the new state (and tells every
/// window). Unknown ids change nothing.
pub fn set(id: &str, on: Option<bool>, level: Option<u32>) -> State {
    let mut purr_changed = false;
    let mut start = false;
    if let (Some(i), Ok(mut c)) = (index(id), CTL.lock()) {
        if let Some(on) = on {
            purr_changed = i == 0 && c.on[0] != on;
            start = on;
            c.on[i] = on;
        }
        if let Some(l) = level {
            c.level[i] = l.min(100);
        }
        retarget(&c);
    }
    if start {
        wake();
    }
    tell(purr_changed)
}

/// The mix as a whole (0–100).
pub fn set_master(volume: u32) -> State {
    if let Ok(mut c) = CTL.lock() {
        c.master = volume.min(100);
        retarget(&c);
    }
    tell(false)
}

/// Everything off (the purr too).
pub fn stop_all() -> State {
    let purr = is_on("purr");
    if let Ok(mut c) = CTL.lock() {
        c.on = [false; 7];
        retarget(&c);
    }
    tell(purr)
}

fn tell(purr_changed: bool) -> State {
    let s = state();
    if let Some(app) = APP.lock().ok().and_then(|a| a.clone()) {
        let _ = app.emit("ck://ambience", &s);
        if purr_changed {
            let _ = app.emit("ck://purr", s.layers[0].on);
            crate::tray::refresh(&app);
        }
    }
    s
}

/// Felt loudness: squared, so 50 is comfortably half and 100 is full.
fn retarget(c: &Ctl) {
    let m = (c.master as f32 / 100.0).powi(2);
    for i in 0..7 {
        let g = if c.on[i] { (c.level[i] as f32 / 100.0).powi(2) * m } else { 0.0 };
        TARGET[i].store(g.to_bits(), Ordering::Relaxed);
    }
}

fn wake() {
    let Ok(mut g) = TX.lock() else { return };
    if let Some(tx) = g.as_ref() {
        if tx.send(()).is_ok() {
            return;
        }
    }
    let (tx, rx) = channel();
    if std::thread::Builder::new().name("catkey-ambience".into()).spawn(move || mixer(rx)).is_ok() {
        *g = Some(tx);
    }
}

/// The mixer: opens the speakers, keeps one voice per sound that's on, lets a voice fade
/// out before dropping it, and closes the speakers once all is quiet for a while.
fn mixer(rx: Receiver<()>) {
    let Ok((_stream, handle)) = rodio::OutputStream::try_default() else {
        crate::log("ambience: no sound output");
        let _ = TX.lock().map(|mut g| *g = None);
        stop_all();
        return;
    };
    let mut voices: [Option<(rodio::Sink, Option<Instant>)>; 7] = Default::default();
    let mut quiet_since: Option<Instant> = None;
    loop {
        match rx.recv_timeout(Duration::from_millis(250)) {
            Ok(()) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let on = CTL.lock().map(|c| c.on).unwrap_or([false; 7]);
        for i in 0..7 {
            if on[i] {
                match &mut voices[i] {
                    Some((_, off)) => *off = None,
                    None => {
                        if let Ok(sink) = rodio::Sink::try_new(&handle) {
                            sink.append(Voice::new(i));
                            voices[i] = Some((sink, None));
                        }
                    }
                }
            } else if let Some((sink, off)) = &mut voices[i] {
                // Give it time to fade, then let it go.
                if off.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(1600) {
                    sink.stop();
                    voices[i] = None;
                }
            }
        }
        if voices.iter().any(|v| v.is_some()) {
            quiet_since = None;
            continue;
        }
        if quiet_since.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(6) {
            // Close the speakers, unless something was just turned on.
            let Ok(mut g) = TX.lock() else { return };
            if CTL.lock().map(|c| c.on.iter().any(|x| *x)).unwrap_or(false) {
                quiet_since = None;
                continue;
            }
            *g = None;
            return;
        }
    }
}

/// The purr recording as samples (mono), read once.
fn purr_samples() -> &'static (Vec<f32>, u32) {
    static PURR: OnceLock<(Vec<f32>, u32)> = OnceLock::new();
    PURR.get_or_init(|| {
        let w = PURR_WAV;
        let mut rate = 16_000;
        let mut channels = 1usize;
        let mut out = Vec::new();
        let mut i = 12;
        while i + 8 <= w.len() {
            let size = u32::from_le_bytes([w[i + 4], w[i + 5], w[i + 6], w[i + 7]]) as usize;
            let body = &w[i + 8..(i + 8 + size).min(w.len())];
            match &w[i..i + 4] {
                b"fmt " if body.len() >= 8 => {
                    channels = u16::from_le_bytes([body[2], body[3]]).max(1) as usize;
                    rate = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
                }
                b"data" => {
                    out = body.chunks_exact(2 * channels).map(|f| i16::from_le_bytes([f[0], f[1]]) as f32 / 32768.0).collect();
                }
                _ => {}
            }
            i += 8 + size + (size & 1);
        }
        (out, rate)
    })
}

/// One sound, endless, gliding toward its target loudness.
struct Voice {
    i: usize,
    gen: Option<Gen>,
    pos: usize,
    gain: f32,
    target: f32,
    k: f32,
    n: u32,
    frame: [f32; 2],
    ch: usize,
    rate: u32,
    channels: u16,
}

impl Voice {
    fn new(i: usize) -> Self {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7) ^ (i as u64) << 40;
        let gen = if i == 0 { None } else { Gen::new(IDS[i], seed) };
        let (rate, channels) = if i == 0 { (purr_samples().1, 1) } else { (catkey_core::ambience::RATE as u32, 2) };
        // Fades take about a second either way.
        let k = 1.0 - (-1.0 / (0.22 * rate as f32)).exp();
        Voice { i, gen, pos: 0, gain: 0.0, target: 0.0, k, n: 0, frame: [0.0; 2], ch: 0, rate, channels }
    }
}

impl Iterator for Voice {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.ch == 0 {
            if self.n % 256 == 0 {
                self.target = f32::from_bits(TARGET[self.i].load(Ordering::Relaxed));
            }
            self.n = self.n.wrapping_add(1);
            self.gain += (self.target - self.gain) * self.k;
            self.frame = match &mut self.gen {
                Some(g) => {
                    let (l, r) = g.frame();
                    [soft_clip(l * self.gain), soft_clip(r * self.gain)]
                }
                None => {
                    let (s, _) = purr_samples();
                    let v = if s.is_empty() { 0.0 } else { s[self.pos % s.len()] };
                    self.pos = (self.pos + 1) % s.len().max(1);
                    [v * self.gain, 0.0]
                }
            };
        }
        let out = self.frame[self.ch];
        self.ch = (self.ch + 1) % self.channels as usize;
        Some(out)
    }
}

impl rodio::Source for Voice {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        self.channels
    }
    fn sample_rate(&self) -> u32 {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

// ------------------------------------------------------------------ commands

#[tauri::command]
pub fn ambience_state() -> State {
    state()
}

/// Turn a sound on or off, or set its level. With `save`, the level is kept in the
/// settings (the purr's in `purr_volume`, the same one Settings → Sounds shows).
#[tauri::command]
pub fn ambience_set(app: AppHandle, id: String, on: Option<bool>, level: Option<u32>, save: Option<bool>) -> State {
    let s = set(&id, on, level);
    if save.unwrap_or(false) && level.is_some() {
        keep(&app, |cfg| {
            let l = level.unwrap_or(50).min(100);
            if id == "purr" {
                cfg.settings.purr_volume = l;
            } else if index(&id).is_some() {
                cfg.settings.ambience.levels.insert(id.clone(), l);
            }
        });
    }
    s
}

#[tauri::command]
pub fn ambience_volume(app: AppHandle, volume: u32, save: Option<bool>) -> State {
    let s = set_master(volume);
    if save.unwrap_or(false) {
        keep(&app, |cfg| cfg.settings.ambience.volume = volume.min(100));
    }
    s
}

#[tauri::command]
pub fn ambience_stop() -> State {
    stop_all()
}

fn keep(app: &AppHandle, f: impl FnOnce(&mut catkey_core::config::Config)) {
    use tauri::Manager;
    let state = app.state::<crate::app::AppState>();
    let mut cfg = state.config.lock().unwrap().clone();
    f(&mut cfg);
    if let Ok(cfg) = crate::app::apply_config(app, cfg) {
        let _ = app.emit("ck://settings", &cfg.settings);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_purr_reads() {
        let (s, rate) = super::purr_samples();
        assert_eq!(*rate, 16_000);
        assert!(s.len() > 16_000 * 10);
        assert!(s.iter().all(|x| x.abs() <= 1.0));
    }
}
