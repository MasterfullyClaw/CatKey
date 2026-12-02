//! Writes a few seconds of each ambience to WAV files, to listen to while tuning them:
//! `cargo run -p catkey-core --example ambience_wav -- <out-dir> [seconds]`
use catkey_core::ambience::{soft_clip, Gen, KINDS, RATE};
use std::io::Write;

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().unwrap_or_else(|| ".".into());
    let secs: f32 = args.next().and_then(|s| s.parse().ok()).unwrap_or(30.0);
    for name in KINDS {
        let mut g = Gen::new(name, 42).unwrap();
        let n = (secs * RATE) as usize;
        let mut data = Vec::with_capacity(n * 4);
        for _ in 0..n {
            let (l, r) = g.frame();
            for s in [l, r] {
                data.extend_from_slice(&((soft_clip(s) * 32767.0) as i16).to_le_bytes());
            }
        }
        let mut f = std::fs::File::create(format!("{dir}/{name}.wav")).unwrap();
        let rate = RATE as u32;
        let mut h = Vec::new();
        h.extend_from_slice(b"RIFF");
        h.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        h.extend_from_slice(b"WAVEfmt ");
        h.extend_from_slice(&16u32.to_le_bytes());
        h.extend_from_slice(&1u16.to_le_bytes());
        h.extend_from_slice(&2u16.to_le_bytes());
        h.extend_from_slice(&rate.to_le_bytes());
        h.extend_from_slice(&(rate * 4).to_le_bytes());
        h.extend_from_slice(&4u16.to_le_bytes());
        h.extend_from_slice(&16u16.to_le_bytes());
        h.extend_from_slice(b"data");
        h.extend_from_slice(&(data.len() as u32).to_le_bytes());
        f.write_all(&h).unwrap();
        f.write_all(&data).unwrap();
    }
}
