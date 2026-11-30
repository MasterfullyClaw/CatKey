//! Windows: animated pointers (a cat paw, a cat's face, a tail, yarn, a fish and
//! Phosphor's characters). Each pose is an animated cursor (.ani) that Windows plays by
//! itself, so nothing runs while the pointer idles; a click swaps in the click pose and,
//! a moment after the button comes up, the idle one again.
//!
//! Your own pointers come back when it's turned off, when Cat Key quits, and on the next
//! start after a crash (the same marker the paw pointer uses).

use catkey_core::cursor_art::{ani, Phase};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, LoadImageW, SetSystemCursor, SystemParametersInfoW, IMAGE_CURSOR, LR_LOADFROMFILE, OCR_NORMAL, SM_CXCURSOR, SPI_SETCURSORS,
};

enum Ev {
    /// 0 = none of ours; 4…13 = an animated style. `paw` = the paw pointer is on instead.
    Style(u32, bool),
    Down,
    Up,
    RightDown,
    RightUp,
}

static STYLE: AtomicU32 = AtomicU32::new(0);
static TX: Mutex<Option<Sender<Ev>>> = Mutex::new(None);

fn send(e: Ev) {
    let mut g = match TX.lock() {
        Ok(g) => g,
        Err(_) => return,
    };
    if g.is_none() {
        let (tx, rx) = channel();
        *g = Some(tx);
        std::thread::Builder::new().name("catkey-cursors".into()).spawn(move || worker(rx)).ok();
    }
    if let Some(tx) = g.as_ref() {
        let _ = tx.send(e);
    }
}

/// Pick the pointer: 4…13 for an animated one, anything else for none of ours.
pub fn set_style(style: u32, paw_on: bool) {
    let style = if (4..=catkey_core::cursor_art::MAX_STYLE).contains(&style) { style } else { 0 };
    let before = STYLE.swap(style, Ordering::SeqCst);
    if before != style {
        send(Ev::Style(style, paw_on));
    }
}

/// From the mouse's raw input (button flags): cheap, never blocks.
pub fn button(flags: u16) {
    if STYLE.load(Ordering::Relaxed) == 0 {
        return;
    }
    if flags & 0x0001 != 0 {
        send(Ev::Down);
    }
    if flags & 0x0002 != 0 {
        send(Ev::Up);
    }
    if flags & 0x0004 != 0 {
        send(Ev::RightDown);
    }
    if flags & 0x0008 != 0 {
        send(Ev::RightUp);
    }
}

fn dir() -> PathBuf {
    let d = crate::app::config_dir().join("cursors");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn marker() -> PathBuf {
    crate::app::config_dir().join(".paw-cursor")
}

/// The pointer size: half as big again as the system's, so the little characters read.
fn size() -> usize {
    let sys = unsafe { GetSystemMetrics(SM_CXCURSOR) }.max(32) as usize;
    (sys * 3 / 2).clamp(48, 128)
}

fn pose_file(style: u32, phase: Phase, size: usize) -> Option<PathBuf> {
    let (name, jiffies) = match phase {
        Phase::Idle => ("idle", [10, 10, 10, 10]),
        Phase::Left => ("left", [5, 5, 5, 3600]),
        Phase::Release => ("release", [5, 5, 5, 5]),
        Phase::Right => ("right", [5, 5, 5, 5]),
        Phase::RightRelease => ("rightrelease", [5, 5, 5, 5]),
    };
    let path = dir().join(format!("cat-{style}-{name}-{size}.ani"));
    if !path.exists() {
        std::fs::write(&path, ani(style, phase, size, jiffies)).ok()?;
    }
    Some(path)
}

fn show(style: u32, phase: Phase, size: usize) -> bool {
    let Some(path) = pose_file(style, phase, size) else { return false };
    let wide: Vec<u16> = path.as_os_str().to_string_lossy().encode_utf16().chain(Some(0)).collect();
    unsafe {
        let h = LoadImageW(std::ptr::null_mut(), wide.as_ptr(), IMAGE_CURSOR, size as i32, size as i32, LR_LOADFROMFILE);
        if h.is_null() {
            return false;
        }
        SetSystemCursor(h, OCR_NORMAL) != 0
    }
}

fn worker(rx: std::sync::mpsc::Receiver<Ev>) {
    let mut style = 0u32;
    let mut applied = false;
    let mut back_to_idle: Option<Instant> = None;
    let size = size();
    loop {
        let wait = back_to_idle.map(|t| t.saturating_duration_since(Instant::now())).unwrap_or(Duration::from_secs(3600));
        let ev = match rx.recv_timeout(wait) {
            Ok(e) => Some(e),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let Some(ev) = ev else {
            back_to_idle = None;
            if style != 0 {
                show(style, Phase::Idle, size);
            }
            continue;
        };
        match ev {
            Ev::Style(s, paw_on) => {
                style = s;
                back_to_idle = None;
                if s != 0 {
                    if show(s, Phase::Idle, size) {
                        applied = true;
                        let _ = std::fs::write(marker(), b"1");
                        crate::log(&format!("cursor: style {s} at {size}px"));
                    }
                } else if applied {
                    applied = false;
                    if !paw_on {
                        unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, std::ptr::null_mut(), 0) };
                        let _ = std::fs::remove_file(marker());
                    }
                }
            }
            _ if style == 0 => {}
            Ev::Down => {
                back_to_idle = None;
                show(style, Phase::Left, size);
            }
            Ev::RightDown => {
                back_to_idle = None;
                show(style, Phase::Right, size);
            }
            Ev::Up => {
                show(style, Phase::Release, size);
                back_to_idle = Some(Instant::now() + Duration::from_millis(340));
            }
            Ev::RightUp => {
                show(style, Phase::RightRelease, size);
                back_to_idle = Some(Instant::now() + Duration::from_millis(340));
            }
        }
    }
}
