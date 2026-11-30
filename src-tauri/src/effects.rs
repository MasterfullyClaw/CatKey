//! Screen effects (from Phosphor): a retro screen over the whole desktop.
//!
//! - The curved-glass edge, scan lines, the phosphor grille and still film grain are one
//!   see-through layer per screen that clicks go straight through. It's drawn once (it
//!   doesn't move), so it costs next to nothing while you work. On Windows it's a native
//!   layered window holding one still picture, the way Phosphor's capture-free glass does
//!   it (no web page, no copy of the screen, left out of screenshots and recordings).
//! - Press Esc three times quickly, or use the tray menu, to switch it all off at once.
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
#[cfg(windows)]
static GAME: AtomicBool = AtomicBool::new(false);
const PORTAL: f64 = 240.0;

/// What the overlay pages draw (0–1 values, already scaled by the master strength).
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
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
                        GAME.store(game, Ordering::SeqCst);
                        let s = NOW.lock().ok().and_then(|n| n.clone());
                        if let Some(s) = s {
                            glass::set(&look(&s), game);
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
    #[cfg(windows)]
    {
        glass::set(&l, GAME.load(Ordering::SeqCst));
        // An older Cat Key drew this with web pages: make sure none are left on the screen.
        for (label, w) in app.webview_windows() {
            if label.starts_with("fx-") {
                let _ = w.destroy();
            }
        }
    }
    #[cfg(not(windows))]
    web_layers(app, &l);
    color(if s.on { &s.color } else { "none" }, s.strength);
    if l.portal {
        start_portal(app.clone());
    }
    crate::log(&format!("effects: {}", if s.on { "on" } else { "off" }));
}

/// The Mac: one see-through page per screen.
#[cfg(not(windows))]
fn web_layers(app: &AppHandle, l: &Look) {
    let overlay = l.on && (l.curve > 0.0 || l.crt > 0.0 || l.grain > 0.0);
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
            let _ = w.emit("ck://fx", l);
            let _ = w.show();
        } else if let Some(w) = app.get_webview_window(&label) {
            crate::shape::hide(&w);
        }
    }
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

/// Quitting: the screen's own colours again, and no layer left behind.
pub fn stop() {
    set_color(None);
    #[cfg(windows)]
    glass::set(&Look::default(), false);
}

/// Are the effects (or the portal) on right now?
pub fn is_on() -> bool {
    NOW.lock().ok().and_then(|n| n.as_ref().map(|s| s.on)).unwrap_or(false)
}

/// Esc pressed (a real key press). Three times within a second and a half switches the
/// screen effects off, so a screen you can't read is never more than three taps away.
pub fn esc_tap() {
    static TAPS: Mutex<[u64; 3]> = Mutex::new([0; 3]);
    if !is_on() {
        return;
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    let three = {
        let Ok(mut t) = TAPS.lock() else { return };
        t.rotate_left(1);
        t[2] = now;
        t[0] != 0 && now - t[0] <= 1500
    };
    if three {
        if let Ok(mut t) = TAPS.lock() {
            *t = [0; 3];
        }
        std::thread::spawn(switch_off);
    }
}

/// Switch the screen effects off now and save it (Esc ×3, the tray menu).
pub fn switch_off() {
    let Some(app) = APP.lock().ok().and_then(|a| a.clone()) else { return };
    let mut cfg = app.state::<crate::app::AppState>().config.lock().unwrap().clone();
    if !cfg.settings.effects.on && !cfg.settings.effects.portal {
        return;
    }
    cfg.settings.effects.on = false;
    cfg.settings.effects.portal = false;
    if crate::app::apply_config(&app, cfg).is_ok() {
        crate::log("effects: switched off (quick off)");
        let _ = app.emit("ck://fx-off", ());
    }
}

/// How many screen-effect layers are on the screen (the self-test).
pub fn layers() -> u32 {
    #[cfg(windows)]
    return glass::count();
    #[cfg(not(windows))]
    0
}

/// The retro screen as one still picture, premultiplied BGRA (Phosphor's glass recipe:
/// scan lines, a faint phosphor triad, a vignette with rounded glass corners) plus
/// still film grain. A look with nothing on is fully see-through.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn paint(px: &mut [u8], width: usize, height: usize, l: &Look) {
    fn smooth(lo: f32, hi: f32, v: f32) -> f32 {
        let t = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
    let on = l.on;
    let scan = if on { (l.crt as f32).clamp(0.0, 1.0) } else { 0.0 };
    let mask = scan * 0.065;
    let vignette = if on { (l.curve as f32).clamp(0.0, 1.0) } else { 0.0 };
    let grain = if on { (l.grain as f32).clamp(0.0, 1.0) * 0.14 } else { 0.0 };
    let spacing = 3.0f32;
    let hw = width as f32 * 0.5;
    let hh = height as f32 * 0.5;
    let radius = (width.min(height) as f32 * 0.035).clamp(12.0, 80.0) * (vignette * 2.0).min(1.0);
    let cols: Vec<(f32, f32)> = (0..width)
        .map(|x| {
            let nx = (x as f32 + 0.5 - hw) / hw.max(1.0);
            (nx * nx, (x as f32 + 0.5 - hw).abs() - (hw - radius))
        })
        .collect();
    let triad = [[0.12f32, 0.15, 0.65], [0.14, 0.58, 0.17], [0.63, 0.16, 0.12]]; // B, G, R
    for y in 0..height {
        let ny = (y as f32 + 0.5 - hh) / hh.max(1.0);
        let ny2 = ny * ny;
        let line = (0.5 + 0.5 * (std::f32::consts::TAU * (y as f32 + 0.5) / spacing).cos()).powi(6) * scan * 0.5;
        let cy = (y as f32 + 0.5 - hh).abs() - (hh - radius);
        let row = &mut px[y * width * 4..(y + 1) * width * 4];
        for (x, out) in row.chunks_exact_mut(4).enumerate() {
            let (nx2, cx) = cols[x];
            let shade = smooth(0.25, 1.85, nx2 + ny2) * vignette * 0.52;
            let corner = if radius > 0.0 && cx > 0.0 && cy > 0.0 { smooth(-1.0, 1.0, (cx * cx + cy * cy).sqrt() - radius) * 0.94 } else { 0.0 };
            let base = 1.0 - (1.0 - line) * (1.0 - shade) * (1.0 - corner);
            let mut a = mask + (1.0 - mask) * base;
            let t = triad[x % 3];
            let mut c = [t[0] * mask, t[1] * mask, t[2] * mask];
            if grain > 0.0 {
                // A fixed speckle per pixel (still, so it costs nothing after the first draw).
                let mut hsh = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
                hsh ^= hsh >> 15;
                hsh = hsh.wrapping_mul(0x2C1B_3C6D);
                hsh ^= hsh >> 12;
                let g = ((hsh & 0xFFFF) as f32 / 65535.0 - 0.5) * 2.0 * grain;
                let ag = g.abs();
                let lit = if g > 0.0 { ag } else { 0.0 };
                for ch in &mut c {
                    *ch = lit + *ch * (1.0 - ag);
                }
                a = ag + a * (1.0 - ag);
            }
            for ch in 0..3 {
                out[ch] = (c[ch].min(a) * 255.0).round().clamp(0.0, 255.0) as u8;
            }
            out[3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Windows: the native glass, one layered window per screen on its own thread.
#[cfg(windows)]
mod glass {
    use super::{paint, Look};
    use std::mem::{size_of, zeroed};
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::{Mutex, Once};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EnumDisplayMonitors, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HDC, HGDIOBJ, HMONITOR,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, PeekMessageW, PostThreadMessageW, RegisterClassW,
        SetWindowDisplayAffinity, SetWindowPos, ShowWindow, UpdateLayeredWindow, HTTRANSPARENT, HWND_TOPMOST, MA_NOACTIVATE, MSG, PM_NOREMOVE,
        PM_REMOVE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WDA_EXCLUDEFROMCAPTURE, WM_APP, WM_CLOSE,
        WM_DISPLAYCHANGE, WM_MOUSEACTIVATE, WM_NCHITTEST, WM_USER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        WS_EX_TRANSPARENT, WS_POPUP,
    };

    const WM_GLASS: u32 = WM_APP + 41;
    static TID: AtomicU32 = AtomicU32::new(0);
    static COUNT: AtomicU32 = AtomicU32::new(0);
    static WANT: Mutex<Option<(Look, bool)>> = Mutex::new(None);
    static START: Once = Once::new();

    struct Layer {
        hwnd: HWND,
        dc: HDC,
        bmp: HGDIOBJ,
        old: HGDIOBJ,
        rect: RECT,
    }

    /// Show this look (or nothing), or hide it while a game fills the screen.
    pub fn set(l: &Look, hidden: bool) {
        if let Ok(mut w) = WANT.lock() {
            *w = Some((l.clone(), hidden));
        }
        START.call_once(|| {
            let _ = std::thread::Builder::new().name("catkey-fx-glass".into()).spawn(|| unsafe { run() });
        });
        wake();
    }

    pub fn count() -> u32 {
        COUNT.load(Ordering::SeqCst)
    }

    fn wake() {
        let tid = TID.load(Ordering::SeqCst);
        if tid != 0 {
            unsafe { PostThreadMessageW(tid, WM_GLASS, 0, 0) };
        }
    }

    unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_NCHITTEST => HTTRANSPARENT as LRESULT,
            WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
            // Screens changed: draw again for the new layout.
            WM_DISPLAYCHANGE => {
                wake();
                0
            }
            WM_CLOSE => 0,
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }

    unsafe fn run() {
        let mut msg: MSG = zeroed();
        PeekMessageW(&mut msg, null_mut(), WM_USER, WM_USER, PM_NOREMOVE);
        TID.store(GetCurrentThreadId(), Ordering::SeqCst);
        let hinst = GetModuleHandleW(null());
        let class = crate::win::wide("CatKeyGlass");
        let mut wc: WNDCLASSW = zeroed();
        wc.lpfnWndProc = Some(proc_);
        wc.hInstance = hinst;
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        let mut layers: Vec<Layer> = Vec::new();
        let mut drawn: Option<(Look, Vec<(i32, i32, i32, i32)>)> = None;
        refresh(&mut layers, &mut drawn, hinst, &class);
        loop {
            let r = GetMessageW(&mut msg, null_mut(), 0, 0);
            if r == 0 || r == -1 {
                break;
            }
            if msg.hwnd.is_null() && msg.message == WM_GLASS {
                // Only the newest wish counts (a dragged slider sends many).
                while PeekMessageW(&mut msg, null_mut(), WM_GLASS, WM_GLASS, PM_REMOVE) != 0 {}
                refresh(&mut layers, &mut drawn, hinst, &class);
                continue;
            }
            DispatchMessageW(&msg);
        }
    }

    unsafe extern "system" fn visit(_m: HMONITOR, _dc: HDC, r: *mut RECT, data: LPARAM) -> i32 {
        let list = &mut *(data as *mut Vec<(i32, i32, i32, i32)>);
        if !r.is_null() {
            let r = &*r;
            list.push((r.left, r.top, r.right, r.bottom));
        }
        1
    }

    fn screens() -> Vec<(i32, i32, i32, i32)> {
        let mut list: Vec<(i32, i32, i32, i32)> = Vec::new();
        unsafe { EnumDisplayMonitors(null_mut(), null(), Some(visit), &mut list as *mut _ as LPARAM) };
        list
    }

    unsafe fn clear(layers: &mut Vec<Layer>) {
        for l in layers.drain(..) {
            ShowWindow(l.hwnd, SW_HIDE);
            DestroyWindow(l.hwnd);
            SelectObject(l.dc, l.old);
            DeleteObject(l.bmp);
            DeleteDC(l.dc);
        }
        COUNT.store(0, Ordering::SeqCst);
    }

    unsafe fn refresh(layers: &mut Vec<Layer>, drawn: &mut Option<(Look, Vec<(i32, i32, i32, i32)>)>, hinst: *mut core::ffi::c_void, class: &[u16]) {
        let Some((look, hidden)) = WANT.lock().ok().and_then(|w| w.clone()) else { return };
        let wanted = look.on && (look.curve > 0.0 || look.crt > 0.0 || look.grain > 0.0);
        if !wanted {
            clear(layers);
            *drawn = None;
            return;
        }
        let mons = screens();
        let same = drawn.as_ref().is_some_and(|(l, m)| *l == look && *m == mons) && !layers.is_empty();
        if !same {
            clear(layers);
            for &(l, t, r, b) in &mons {
                if let Some(layer) = make(RECT { left: l, top: t, right: r, bottom: b }, hinst, class, &look) {
                    layers.push(layer);
                }
            }
            COUNT.store(layers.len() as u32, Ordering::SeqCst);
            *drawn = Some((look, mons));
        }
        for l in layers.iter() {
            if hidden {
                ShowWindow(l.hwnd, SW_HIDE);
            } else {
                let r = l.rect;
                ShowWindow(l.hwnd, SW_SHOWNOACTIVATE);
                SetWindowPos(l.hwnd, HWND_TOPMOST, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
        }
    }

    unsafe fn make(rect: RECT, hinst: *mut core::ffi::c_void, class: &[u16], look: &Look) -> Option<Layer> {
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        if w <= 0 || h <= 0 || (w as u64 * h as u64) > 40_000_000 {
            return None;
        }
        let title = crate::win::wide("Cat Key screen effects");
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            rect.left,
            rect.top,
            w,
            h,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );
        if hwnd.is_null() {
            crate::log("effects: couldn't make the screen layer");
            return None;
        }
        let dc = CreateCompatibleDC(null_mut());
        let mut bmi: BITMAPINFO = zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h; // top-down
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB as u32;
        let mut bits: *mut core::ffi::c_void = null_mut();
        let bmp = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bmp.is_null() || bits.is_null() || dc.is_null() {
            if !bmp.is_null() {
                DeleteObject(bmp);
            }
            if !dc.is_null() {
                DeleteDC(dc);
            }
            DestroyWindow(hwnd);
            crate::log("effects: no memory for the screen layer");
            return None;
        }
        let old = SelectObject(dc, bmp);
        let px = std::slice::from_raw_parts_mut(bits as *mut u8, w as usize * h as usize * 4);
        paint(px, w as usize, h as usize, look);
        let dst = POINT { x: rect.left, y: rect.top };
        let src = POINT { x: 0, y: 0 };
        let size = SIZE { cx: w, cy: h };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        if UpdateLayeredWindow(hwnd, null_mut(), &dst, &size, dc, &src, 0, &blend, ULW_ALPHA) == 0 {
            crate::log("effects: Windows wouldn't show the screen layer");
        }
        // Screenshots, recordings and screen sharing see your screen, not the effect.
        SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
        Some(Layer { hwnd, dc, bmp, old, rect })
    }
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

    #[test]
    fn nothing_on_is_fully_see_through() {
        let mut px = vec![255u8; 64 * 32 * 4];
        paint(&mut px, 64, 32, &Look::default());
        assert!(px.iter().all(|&v| v == 0));
        let mut px = vec![255u8; 64 * 32 * 4];
        paint(&mut px, 64, 32, &Look { on: true, ..Default::default() });
        assert!(px.iter().all(|&v| v == 0));
    }

    #[test]
    fn full_look_is_premultiplied_and_mostly_clear() {
        let l = Look { on: true, curve: 1.0, crt: 1.0, grain: 1.0, ..Default::default() };
        let (w, h) = (160, 90);
        let mut px = vec![0u8; w * h * 4];
        paint(&mut px, w, h, &l);
        let mut alpha = 0u64;
        for p in px.chunks_exact(4) {
            assert!(p[..3].iter().all(|&c| c <= p[3]));
            alpha += p[3] as u64;
        }
        // The screen stays readable: on average well under half covered.
        assert!(alpha / ((w * h) as u64) < 110, "average alpha {}", alpha / ((w * h) as u64));
    }
}
