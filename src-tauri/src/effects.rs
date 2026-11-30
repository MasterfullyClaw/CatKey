//! Screen effects (from Phosphor): a retro screen over the whole desktop.
//!
//! - The curved-glass edge, scan lines, the phosphor grille and still film grain are one
//!   see-through window per screen that clicks go straight through. It's drawn once (it
//!   doesn't move), so it costs next to nothing while you work.
//! - The colour presets change the screen's own colours: Windows' colour filter
//!   (Magnification API) on Windows, the display's colour table on a Mac. Nothing is
//!   captured or copied.
//! - The mouse portal is a small glowing lens window that follows the pointer, and only
//!   runs while it's on.
//!
//! Everything goes away while a game or film fills the screen (Windows), when it's
//! switched off, and when Cat Key quits.

use catkey_core::config::EffectsSettings;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use crate::shape::SeeThrough;

static APP: Mutex<Option<AppHandle>> = Mutex::new(None);
static NOW: Mutex<Option<EffectsSettings>> = Mutex::new(None);
static PORTAL_RUNNING: AtomicBool = AtomicBool::new(false);
static COLOR_SET: AtomicBool = AtomicBool::new(false);
const PORTAL: f64 = 240.0;

/// What the overlay pages draw (0–1 values, already scaled by the master strength).
#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Look {
    on: bool,
    curve: f64,
    crt: f64,
    grain: f64,
    portal: bool,
    color: String,
}

fn look(s: &EffectsSettings) -> Look {
    let k = s.strength.min(100) as f64 / 100.0;
    let part = |on: bool, v: u32| if on { (v.min(100) as f64 / 100.0) * k } else { 0.0 };
    Look {
        on: s.on,
        curve: part(s.curve_on, s.curve),
        crt: part(s.crt_on, s.crt),
        grain: part(s.grain_on, s.grain),
        portal: s.on && s.portal,
        color: s.color.clone(),
    }
}

pub fn start(app: &AppHandle, s: &EffectsSettings) {
    *APP.lock().unwrap() = Some(app.clone());
    set_settings(s);
    // Out of the way of games and films: hide while one fills the screen.
    #[cfg(windows)]
    {
        let app = app.clone();
        std::thread::Builder::new()
            .name("catkey-fx-watch".into())
            .spawn(move || {
                let mut hidden = false;
                loop {
                    std::thread::sleep(Duration::from_millis(1500));
                    let on = NOW.lock().ok().and_then(|n| n.as_ref().map(|s| s.on)).unwrap_or(false);
                    if !on {
                        hidden = false;
                        continue;
                    }
                    let game = unsafe { crate::coach::full_screen_app() };
                    if game != hidden {
                        hidden = game;
                        for (label, w) in app.webview_windows() {
                            if label.starts_with("fx-") {
                                if game {
                                    crate::shape::hide(&w);
                                } else {
                                    crate::coach::show_quietly(&w);
                                }
                            }
                        }
                        let s = NOW.lock().ok().and_then(|n| n.clone());
                        if let Some(s) = s {
                            color(if game { "none" } else { &s.color }, s.strength);
                        }
                    }
                }
            })
            .ok();
    }
}

/// Settings changed (or Cat Key fell asleep: `s.on` is false then).
pub fn set_settings(s: &EffectsSettings) {
    let changed = NOW.lock().map(|mut n| {
        let c = n.as_ref() != Some(s);
        *n = Some(s.clone());
        c
    });
    if !changed.unwrap_or(false) {
        return;
    }
    let Some(app) = APP.lock().ok().and_then(|a| a.clone()) else { return };
    let s = s.clone();
    std::thread::spawn(move || apply(&app, &s));
}

fn apply(app: &AppHandle, s: &EffectsSettings) {
    let l = look(s);
    let overlay = s.on && (l.curve > 0.0 || l.crt > 0.0 || l.grain > 0.0);
    // One overlay per screen.
    let mons = app.available_monitors().unwrap_or_default();
    for (i, m) in mons.iter().enumerate() {
        let label = format!("fx-{i}");
        if overlay {
            let w = match app.get_webview_window(&label) {
                Some(w) => w,
                None => {
                    let b = WebviewWindowBuilder::new(app, &label, WebviewUrl::App("effects.html".into()))
                        .title("Screen effects")
                        .decorations(false)
                        .see_through()
                        .shadow(false)
                        .always_on_top(true)
                        .skip_taskbar(true)
                        .resizable(false)
                        .focused(false)
                        .visible(false);
                    #[cfg(windows)]
                    let b = b.disable_drag_drop_handler();
                    let Ok(w) = b.build().map_err(|e| crate::log(&format!("effects window: {e}"))) else { continue };
                    #[cfg(windows)]
                    crate::dock_drop::tool_window(&w);
                    #[cfg(target_os = "macos")]
                    let _ = w.set_visible_on_all_workspaces(true);
                    let _ = w.set_ignore_cursor_events(true);
                    std::thread::sleep(Duration::from_millis(350));
                    w
                }
            };
            let _ = w.set_position(*m.position());
            let _ = w.set_size(*m.size());
            let _ = w.set_ignore_cursor_events(true);
            let _ = w.emit("ck://fx", &l);
            #[cfg(windows)]
            crate::coach::show_quietly(&w);
            #[cfg(not(windows))]
            let _ = w.show();
        } else if let Some(w) = app.get_webview_window(&label) {
            crate::shape::hide(&w);
        }
    }
    color(if s.on { &s.color } else { "none" }, s.strength);
    if l.portal {
        start_portal(app.clone());
    }
    crate::log(&format!("effects: {}", if s.on { "on" } else { "off" }));
}

/// The overlay page asks what to draw.
#[tauri::command]
pub fn fx_state() -> Look {
    NOW.lock().ok().and_then(|n| n.as_ref().map(look)).unwrap_or_default()
}

// ------------------------------------------------------------------ the mouse portal

fn start_portal(app: AppHandle) {
    if PORTAL_RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::Builder::new()
        .name("catkey-portal".into())
        .spawn(move || {
            let w = app.get_webview_window("portal").or_else(|| {
                let b = WebviewWindowBuilder::new(&app, "portal", WebviewUrl::App("portal.html".into()))
                    .title("Mouse portal")
                    .inner_size(PORTAL, PORTAL)
                    .decorations(false)
                    .see_through()
                    .shadow(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .resizable(false)
                    .focused(false)
                    .visible(false);
                #[cfg(windows)]
                let b = b.disable_drag_drop_handler();
                let w = b.build().ok()?;
                #[cfg(windows)]
                crate::dock_drop::tool_window(&w);
                #[cfg(target_os = "macos")]
                let _ = w.set_visible_on_all_workspaces(true);
                let _ = w.set_ignore_cursor_events(true);
                std::thread::sleep(Duration::from_millis(300));
                Some(w)
            });
            let Some(w) = w else {
                PORTAL_RUNNING.store(false, Ordering::SeqCst);
                return;
            };
            let mut shown = false;
            let mut last = (f64::NAN, f64::NAN);
            loop {
                let on = NOW.lock().ok().and_then(|n| n.as_ref().map(|s| s.on && s.portal)).unwrap_or(false);
                #[cfg(windows)]
                let game = unsafe { crate::coach::full_screen_app() };
                #[cfg(not(windows))]
                let game = false;
                if !on {
                    crate::shape::hide(&w);
                    PORTAL_RUNNING.store(false, Ordering::SeqCst);
                    return;
                }
                if game {
                    if shown {
                        crate::shape::hide(&w);
                        shown = false;
                    }
                    std::thread::sleep(Duration::from_millis(500));
                    continue;
                }
                if let Some((px, py)) = crate::win::pointer() {
                    if (px, py) != last {
                        last = (px, py);
                        #[cfg(windows)]
                        {
                            let k = crate::win::screen_at(px, py).map(|s| s.scale).unwrap_or(1.0).max(1.0);
                            let half = PORTAL * k / 2.0;
                            let _ = w.set_position(tauri::PhysicalPosition::new((px - half) as i32, (py - half) as i32));
                            if !shown {
                                let _ = w.set_size(tauri::PhysicalSize::new((PORTAL * k) as u32, (PORTAL * k) as u32));
                            }
                        }
                        #[cfg(not(windows))]
                        let _ = w.set_position(tauri::LogicalPosition::new(px - PORTAL / 2.0, py - PORTAL / 2.0));
                    }
                }
                if !shown {
                    #[cfg(windows)]
                    crate::coach::show_quietly(&w);
                    #[cfg(not(windows))]
                    let _ = w.show();
                    shown = true;
                }
                std::thread::sleep(Duration::from_millis(16));
            }
        })
        .ok();
}

// ------------------------------------------------------------------ colour presets

/// A colour matrix (rows = red, green, blue in; columns = red, green, blue out).
fn preset(name: &str) -> Option<[[f32; 3]; 3]> {
    let lum = |r: f32, g: f32, b: f32| [[0.299 * r, 0.299 * g, 0.299 * b], [0.587 * r, 0.587 * g, 0.587 * b], [0.114 * r, 0.114 * g, 0.114 * b]];
    Some(match name {
        "amber" => lum(1.0, 0.72, 0.22),
        "green" => lum(0.32, 1.0, 0.42),
        "mono" => lum(1.0, 1.0, 1.0),
        "sepia" => [[0.393, 0.349, 0.272], [0.769, 0.686, 0.534], [0.189, 0.168, 0.131]],
        "cool" => [[0.86, 0.0, 0.05], [0.0, 0.95, 0.06], [0.0, 0.03, 1.1]],
        "warm" => [[1.08, 0.04, 0.0], [0.02, 0.98, 0.0], [0.0, 0.0, 0.78]],
        _ => return None,
    })
}

/// Apply a preset at `strength` (0–100), or put the screen's colours back.
fn color(name: &str, strength: u32) {
    let k = (strength.min(100) as f32 / 100.0).max(0.25);
    match preset(name) {
        Some(m) => {
            // Blend from "as it is" to the preset.
            let mut mix = [[0f32; 3]; 3];
            for (i, row) in mix.iter_mut().enumerate() {
                for (j, v) in row.iter_mut().enumerate() {
                    let id = if i == j { 1.0 } else { 0.0 };
                    *v = id + (m[i][j] - id) * k;
                }
            }
            set_color(Some(mix));
        }
        None => set_color(None),
    }
}

#[cfg(windows)]
fn set_color(m: Option<[[f32; 3]; 3]>) {
    use windows_sys::Win32::UI::Magnification::{MagInitialize, MagSetFullscreenColorEffect, MAGCOLOREFFECT};
    static INIT: AtomicBool = AtomicBool::new(false);
    if m.is_none() && !COLOR_SET.load(Ordering::SeqCst) {
        return;
    }
    unsafe {
        if !INIT.swap(true, Ordering::SeqCst) && MagInitialize() == 0 {
            crate::log("effects: colour filter unavailable");
            return;
        }
        let mut t = [0f32; 25];
        for i in 0..5 {
            t[i * 5 + i] = 1.0;
        }
        if let Some(m) = m {
            for i in 0..3 {
                for j in 0..3 {
                    t[i * 5 + j] = m[i][j];
                }
            }
        }
        let ok = MagSetFullscreenColorEffect(&MAGCOLOREFFECT { transform: t }) != 0;
        COLOR_SET.store(ok && m.is_some(), Ordering::SeqCst);
    }
}

#[cfg(target_os = "macos")]
fn set_color(m: Option<[[f32; 3]; 3]>) {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGGetActiveDisplayList(max: u32, displays: *mut u32, count: *mut u32) -> i32;
        fn CGSetDisplayTransferByFormula(d: u32, rmin: f32, rmax: f32, rg: f32, gmin: f32, gmax: f32, gg: f32, bmin: f32, bmax: f32, bg: f32) -> i32;
        fn CGDisplayRestoreColorSyncSettings();
    }
    match m {
        None => {
            if COLOR_SET.swap(false, Ordering::SeqCst) {
                unsafe { CGDisplayRestoreColorSyncSettings() };
            }
        }
        Some(m) => {
            // A display's colour table can tint but not mix channels: use each output's total.
            let out = |j: usize| (m[0][j] + m[1][j] + m[2][j]).clamp(0.05, 1.0);
            let mut ids = [0u32; 16];
            let mut n = 0u32;
            unsafe {
                if CGGetActiveDisplayList(16, ids.as_mut_ptr(), &mut n) == 0 {
                    for d in &ids[..n as usize] {
                        CGSetDisplayTransferByFormula(*d, 0.0, out(0), 1.0, 0.0, out(1), 1.0, 0.0, out(2), 1.0);
                    }
                }
            }
            COLOR_SET.store(true, Ordering::SeqCst);
        }
    }
}

/// Quitting: the screen's own colours again.
pub fn stop() {
    set_color(None);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presets_exist_and_none_is_none() {
        for p in ["amber", "green", "mono", "sepia", "cool", "warm"] {
            assert!(preset(p).is_some());
        }
        assert!(preset("none").is_none());
    }
}
