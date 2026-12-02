//! Cat keyboard sounds: every key mews in a voice of its own (one of 14 real, short
//! mews, at a pitch that belongs to that key), Enter gets a whole meow, and copy, paste,
//! cut, undo, redo, save, select all and new/close tab get a soft click of their own.
//!
//! The mews are public-domain (CC0) recordings from BigSoundBank; the clicks are from
//! Kenney's Interface Sounds (CC0). Sounds are mixed on one audio thread, so fast typing
//! overlaps them instead of cutting them off. The keyboard hook only drops a note in a
//! channel: it never waits for audio.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};

use catkey_core::config::KeySounds;
use catkey_core::keys::bit as mods;

static MEWS: [&[u8]; 14] = [
    include_bytes!("../sounds/keys/mew01.wav"),
    include_bytes!("../sounds/keys/mew02.wav"),
    include_bytes!("../sounds/keys/mew03.wav"),
    include_bytes!("../sounds/keys/mew04.wav"),
    include_bytes!("../sounds/keys/mew05.wav"),
    include_bytes!("../sounds/keys/mew06.wav"),
    include_bytes!("../sounds/keys/mew07.wav"),
    include_bytes!("../sounds/keys/mew08.wav"),
    include_bytes!("../sounds/keys/mew09.wav"),
    include_bytes!("../sounds/keys/mew10.wav"),
    include_bytes!("../sounds/keys/mew11.wav"),
    include_bytes!("../sounds/keys/mew12.wav"),
    include_bytes!("../sounds/keys/mew13.wav"),
    include_bytes!("../sounds/keys/mew14.wav"),
];
static ENTER: &[u8] = include_bytes!("../sounds/keys/meow_enter.wav");

/// The soft "system" sounds, by what they mean.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sys {
    Copy,
    Paste,
    Cut,
    Undo,
    Redo,
    Save,
    SelectAll,
    NewTab,
    CloseTab,
}

fn sys_wav(s: Sys) -> &'static [u8] {
    match s {
        Sys::Copy => include_bytes!("../sounds/keys/sys_copy.wav"),
        Sys::Paste => include_bytes!("../sounds/keys/sys_paste.wav"),
        Sys::Cut => include_bytes!("../sounds/keys/sys_cut.wav"),
        Sys::Undo => include_bytes!("../sounds/keys/sys_undo.wav"),
        Sys::Redo => include_bytes!("../sounds/keys/sys_redo.wav"),
        Sys::Save => include_bytes!("../sounds/keys/sys_save.wav"),
        Sys::SelectAll => include_bytes!("../sounds/keys/sys_selectall.wav"),
        Sys::NewTab => include_bytes!("../sounds/keys/sys_newtab.wav"),
        Sys::CloseTab => include_bytes!("../sounds/keys/sys_closetab.wav"),
    }
}

struct Note {
    wav: &'static [u8],
    /// 1.0 = as recorded; higher is higher and shorter.
    rate: f32,
    gain: f32,
}

struct State {
    keys_on: bool,
    volume: u32,
    per_key: BTreeMap<u8, u32>,
    sys_on: bool,
    sys_volume: u32,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
/// Off while the cat sleeps or every sound is switched off.
static AWAKE: AtomicBool = AtomicBool::new(true);
/// Settings → Sounds → Volume (0–100) for every Cat Key sound.
static MASTER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(25);
static TX: OnceLock<Mutex<Sender<Note>>> = OnceLock::new();

/// Apply the settings. `awake` = Cat Key isn't asleep and sounds are on; `master` = the
/// overall sound volume (0–100).
pub fn configure(k: &KeySounds, awake: bool, master: u32) {
    MASTER.store(master.min(100), Ordering::SeqCst);
    let per_key = k.per_key.iter().filter_map(|(code, v)| Some((code.parse::<u8>().ok()?, (*v).min(100)))).collect();
    if let Ok(mut g) = STATE.lock() {
        *g = Some(State { keys_on: k.on, volume: k.volume.min(100), per_key, sys_on: k.system, sys_volume: k.system_volume.min(100) });
    }
    AWAKE.store(awake, Ordering::SeqCst);
}

/// Felt loudness: 50 (medium) is a pleasant level, 100 is loud.
fn gain(volume: u32) -> f32 {
    let v = volume.min(100) as f32 / 100.0;
    // The overall volume: 50 is as loud as the sounds are made, 25 (the default) is subtle.
    let m = (MASTER.load(Ordering::Relaxed) as f32 / 50.0).powf(0.8);
    v * v * 1.6 * m
}

/// The pitch a key always mews at, from its code: neighbours sound different.
fn voice(vk: u8) -> (usize, f32) {
    let h = (vk as u32).wrapping_mul(2_654_435_761);
    let which = (h >> 7) as usize % MEWS.len();
    let rate = 0.86 + ((h >> 17) % 29) as f32 / 100.0; // 0.86 … 1.14
    (which, rate)
}

/// What a shortcut means, if it's one that gets a soft sound. `cmd` = Ctrl on Windows, ⌘ on a Mac.
fn system_sound(vk: u8, held: u8) -> Option<Sys> {
    let cmd_bits = if cfg!(target_os = "macos") { mods::LWIN | mods::RWIN } else { mods::LCTRL | mods::RCTRL };
    if held & cmd_bits == 0 || held & (mods::LALT | mods::RALT) != 0 {
        return None;
    }
    let shift = held & (mods::LSHIFT | mods::RSHIFT) != 0;
    Some(match (vk, shift) {
        (b'C', false) => Sys::Copy,
        (b'V', _) => Sys::Paste,
        (b'X', false) => Sys::Cut,
        (b'Z', false) => Sys::Undo,
        (b'Z', true) | (b'Y', false) => Sys::Redo,
        (b'S', _) => Sys::Save,
        (b'A', false) => Sys::SelectAll,
        (b'T', _) => Sys::NewTab,
        (b'W', false) => Sys::CloseTab,
        _ => return None,
    })
}

const VK_RETURN: u8 = 0x0D;
const VK_SPACE: u8 = 0x20;
const VK_BACK: u8 = 0x08;

/// A real key went down for the first time (not a repeat, not typed by a program).
/// `held` = the modifiers held at that moment. Cheap: never waits.
pub fn pressed(vk: u8, held: u8) {
    if !AWAKE.load(Ordering::Relaxed) || catkey_core::keys::is_modifier(vk) {
        return;
    }
    let note = {
        let Ok(g) = STATE.try_lock() else { return };
        let Some(s) = g.as_ref() else { return };
        if let Some(sys) = system_sound(vk, held) {
            if !s.sys_on || s.sys_volume == 0 {
                return;
            }
            Note { wav: sys_wav(sys), rate: 1.0, gain: gain(s.sys_volume) }
        } else {
            let other_mods = mods::LCTRL | mods::RCTRL | mods::LALT | mods::RALT | mods::LWIN | mods::RWIN;
            if !s.keys_on || held & other_mods != 0 {
                return; // shortcuts other than the ones above stay quiet
            }
            let volume = s.per_key.get(&vk).copied().unwrap_or(s.volume);
            if volume == 0 {
                return;
            }
            match vk {
                VK_RETURN => Note { wav: ENTER, rate: 1.0, gain: gain(volume) * 0.8 },
                VK_SPACE => Note { wav: MEWS[3], rate: 0.8, gain: gain(volume) * 0.7 },
                VK_BACK => Note { wav: MEWS[0], rate: 1.25, gain: gain(volume) * 0.6 },
                _ => {
                    let (which, rate) = voice(vk);
                    Note { wav: MEWS[which], rate, gain: gain(volume) }
                }
            }
        }
    };
    send(note);
}

/// Play one key's mew (for the volume sliders), even while the hook is off.
pub fn preview(vk: u8, volume: u32) {
    let (which, rate) = voice(vk);
    send(Note { wav: MEWS[which], rate, gain: gain(volume) });
}

pub fn preview_system(volume: u32) {
    send(Note { wav: sys_wav(Sys::Copy), rate: 1.0, gain: gain(volume) });
}

fn send(note: Note) {
    let tx = TX.get_or_init(|| Mutex::new(start()));
    if let Ok(t) = tx.try_lock() {
        let _ = t.send(note);
    }
}

/// The 16-bit mono samples and sample rate of one of our WAV files.
fn samples(wav: &[u8]) -> (Vec<i16>, u32) {
    let mut rate = 22_050;
    let mut i = 12;
    while i + 8 <= wav.len() {
        let id = &wav[i..i + 4];
        let size = u32::from_le_bytes([wav[i + 4], wav[i + 5], wav[i + 6], wav[i + 7]]) as usize;
        if id == b"fmt " && i + 16 <= wav.len() {
            rate = u32::from_le_bytes([wav[i + 12], wav[i + 13], wav[i + 14], wav[i + 15]]);
        }
        if id == b"data" {
            let end = (i + 8 + size).min(wav.len());
            let data = &wav[i + 8..end];
            return (data.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect(), rate);
        }
        i += 8 + size + (size & 1);
    }
    (Vec::new(), rate)
}

/// The audio thread: keeps the output open and mixes whatever arrives.
fn start() -> Sender<Note> {
    let (tx, rx) = channel::<Note>();
    let _ = std::thread::Builder::new().name("catkey-keysound".into()).spawn(move || {
        use rodio::Source;
        let Ok((_stream, handle)) = rodio::OutputStream::try_default() else {
            crate::log("key sounds: no sound output");
            return;
        };
        let mut playing = std::collections::VecDeque::<std::time::Instant>::new();
        while let Ok(note) = rx.recv() {
            // Never more than 10 at once: mashing the keyboard doesn't become a roar.
            let now = std::time::Instant::now();
            playing.retain(|t| now.duration_since(*t).as_millis() < 300);
            if playing.len() >= 10 {
                continue;
            }
            playing.push_back(now);
            let (data, rate) = samples(note.wav);
            let g = note.gain.clamp(0.0, 2.0);
            let data: Vec<f32> = data.iter().map(|s| (*s as f32 / 32768.0 * g).clamp(-1.0, 1.0)).collect();
            let rate = ((rate as f32) * note.rate.clamp(0.5, 2.0)) as u32;
            let src = rodio::buffer::SamplesBuffer::new(1, rate, data);
            let _ = handle.play_raw(src.convert_samples::<f32>());
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_reads() {
        for w in MEWS.iter().chain([&ENTER]) {
            let (d, r) = samples(w);
            assert!(d.len() > 1000 && r == 22_050);
        }
        let (d, _) = samples(sys_wav(Sys::Save));
        assert!(!d.is_empty());
    }

    #[test]
    fn shortcuts_get_their_sounds() {
        let cmd = if cfg!(target_os = "macos") { mods::LWIN } else { mods::LCTRL };
        assert_eq!(system_sound(b'C', cmd), Some(Sys::Copy));
        assert_eq!(system_sound(b'Z', cmd | mods::LSHIFT), Some(Sys::Redo));
        assert_eq!(system_sound(b'C', 0), None);
        assert_eq!(system_sound(b'Q', cmd), None);
    }

    #[test]
    fn each_key_keeps_its_voice() {
        assert_eq!(voice(b'A'), voice(b'A'));
        assert_ne!(voice(b'A'), voice(b'B'));
    }
}
