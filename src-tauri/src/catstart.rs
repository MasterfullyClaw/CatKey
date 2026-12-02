//! Cat Start: the Cat Taskbar's own Start. A black window that rises above the taskbar with
//! a cat's eye that blinks, a search box, your pinned apps, recent files, every app A–Z and
//! the power buttons. The Start button opens it, and so does the Windows key pressed alone
//! (while the Cat Taskbar is in the taskbar's place); click away or press Esc and it goes.
//! Windows only.

use catkey_core::config::DockPin;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// The window, in CSS pixels.
const W: f64 = 660.0;
const H: f64 = 720.0;

static APP: Mutex<Option<AppHandle>> = Mutex::new(None);
static BUILDING: AtomicBool = AtomicBool::new(false);
/// When it was last hidden (ms since start): a click on the Start button that took the focus
/// away from it shouldn't open it again straight away.
static HIDDEN_AT: AtomicU64 = AtomicU64::new(0);
static APPS: Mutex<Option<Vec<StartApp>>> = Mutex::new(None);

fn now_ms() -> u64 {
    static T0: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    T0.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64
}

pub fn start(app: &AppHandle) {
    *APP.lock().unwrap() = Some(app.clone());
}

fn app_handle() -> Option<AppHandle> {
    APP.lock().ok()?.clone()
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StartApp {
    pub name: String,
    /// What opens it: a program's path, or a link like ms-settings:.
    pub path: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RecentFile {
    pub name: String,
    pub path: String,
    /// Seconds since it was opened.
    pub ago: u64,
    pub dir: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct StartInfo {
    pub pins: Vec<DockPin>,
    pub recent: Vec<RecentFile>,
}

fn build(app: &AppHandle) -> Option<WebviewWindow> {
    if BUILDING.swap(true, Ordering::SeqCst) {
        return None;
    }
    let b = WebviewWindowBuilder::new(app, "catstart", WebviewUrl::App("catstart.html".into()))
        .title("Cat Start")
        .inner_size(W, H)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(true)
        .visible(false);
    let w = b.build().map_err(|e| crate::log(&format!("cat start window: {e}"))).ok();
    BUILDING.store(false, Ordering::SeqCst);
    let w = w?;
    #[cfg(windows)]
    crate::dock_drop::tool_window(&w);
    std::thread::sleep(Duration::from_millis(350));
    Some(w)
}

/// Above the Cat Taskbar, in the middle of the main screen (or beside it, on a side edge).
fn place(w: &WebviewWindow) {
    let Some(m) = w.primary_monitor().ok().flatten() else { return };
    let k = m.scale_factor();
    let (mx, my, mw, mh) = (m.position().x as f64, m.position().y as f64, m.size().width as f64, m.size().height as f64);
    let (ww, hh) = (W * k, H * k);
    let s = crate::appdock::settings();
    let gap = (s.replace.then_some(62.0).unwrap_or(84.0)) * k;
    let (x, y) = match s.edge.as_str() {
        "left" => (mx + gap, my + mh - hh - 12.0 * k),
        "right" => (mx + mw - ww - gap, my + mh - hh - 12.0 * k),
        _ => (mx + (mw - ww) / 2.0, my + mh - hh - gap),
    };
    let _ = w.set_size(PhysicalSize::new(ww.round() as u32, hh.round() as u32));
    let _ = w.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
}

/// Open it (or close it, if it's open). Always from a thread of its own: the Start button
/// asks for this from its page, and on Windows a window made while the app is answering a
/// page never finishes being made, and nothing else reaches the app after that (no windows,
/// no pictures, no settings) until it's restarted.
pub fn toggle() {
    std::thread::spawn(toggle_now);
}

fn toggle_now() {
    let Some(app) = app_handle() else { return };
    if !cfg!(windows) {
        return;
    }
    let w = match app.get_webview_window("catstart") {
        Some(w) => w,
        None => match build(&app) {
            Some(w) => w,
            None => return,
        },
    };
    if w.is_visible().unwrap_or(false) {
        hide_window(&w);
        return;
    }
    // Clicking the Start button while it's open first takes the focus away (which hides it):
    // that click mustn't open it again.
    let hid = HIDDEN_AT.load(Ordering::SeqCst);
    if hid != 0 && now_ms().saturating_sub(hid) < 250 {
        return;
    }
    place(&w);
    let _ = w.show();
    let _ = w.set_focus();
    #[cfg(windows)]
    if let Ok(h) = w.hwnd() {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow(h.0 as windows_sys::Win32::Foundation::HWND);
        }
    }
    let _ = app.emit_to("catstart", "ck://catstart-open", ());
    let _ = app.emit_to("appdock", "ck://catstart", true);
}

fn hide_window(w: &WebviewWindow) {
    let _ = w.hide();
    HIDDEN_AT.store(now_ms().max(1), Ordering::SeqCst);
    if let Some(app) = app_handle() {
        let _ = app.emit_to("appdock", "ck://catstart", false);
    }
}

/// The Windows key, pressed and let go on its own (from the keyboard hook's thread).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn from_win_key() {
    toggle();
}

// ------------------------------------------------------------------ what it lists

/// Every app (from the Start menu's shortcuts), plus Windows' own that have no shortcut.
fn all_apps() -> Vec<StartApp> {
    if let Some(a) = APPS.lock().ok().and_then(|g| g.clone()) {
        return a;
    }
    #[cfg(windows)]
    let mut out: Vec<StartApp> = crate::win::installed_apps().into_iter().map(|a| StartApp { name: a.name, path: a.path }).collect();
    #[cfg(not(windows))]
    let mut out: Vec<StartApp> = Vec::new();
    let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    for (name, path) in [
        ("Cat Finder", "catkey:finder".to_string()),
        ("Settings", "ms-settings:".to_string()),
        ("File Explorer", format!("{win}\\explorer.exe")),
        ("Calculator", format!("{win}\\System32\\calc.exe")),
        ("Notepad", format!("{win}\\System32\\notepad.exe")),
        ("Task Manager", format!("{win}\\System32\\Taskmgr.exe")),
        ("Microsoft Store", "ms-windows-store:".to_string()),
    ] {
        if !out.iter().any(|a| a.name.eq_ignore_ascii_case(name)) {
            out.push(StartApp { name: name.into(), path });
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    if let Ok(mut g) = APPS.lock() {
        *g = Some(out.clone());
    }
    out
}

/// Recently opened files and folders (Windows keeps shortcuts to them), newest first.
fn recent(limit: usize) -> Vec<RecentFile> {
    #[cfg(windows)]
    {
        let Ok(appdata) = std::env::var("APPDATA") else { return Vec::new() };
        let dir = std::path::Path::new(&appdata).join("Microsoft\\Windows\\Recent");
        let Ok(rd) = std::fs::read_dir(&dir) else { return Vec::new() };
        let mut links: Vec<(std::time::SystemTime, std::path::PathBuf)> = rd
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")))
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
            .collect();
        links.sort_by(|a, b| b.0.cmp(&a.0));
        let mut out = Vec::new();
        for (when, lnk) in links.into_iter().take(limit * 3) {
            let Some(target) = crate::win::shortcut_target(&lnk) else { continue };
            let p = std::path::Path::new(&target);
            if !p.exists() || out.iter().any(|r: &RecentFile| r.path.eq_ignore_ascii_case(&target)) {
                continue;
            }
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| target.clone());
            let ago = when.elapsed().map(|d| d.as_secs()).unwrap_or(0);
            out.push(RecentFile { name, path: target.clone(), ago, dir: p.is_dir() });
            if out.len() >= limit {
                break;
            }
        }
        out
    }
    #[cfg(not(windows))]
    {
        let _ = limit;
        Vec::new()
    }
}

/// First open: a few pins everyone has.
fn seed_pins(app: &AppHandle) -> Vec<DockPin> {
    let state = app.state::<crate::app::AppState>();
    let mut cfg = state.config.lock().unwrap().clone();
    if cfg.settings.app_dock.start_seeded {
        return cfg.settings.app_dock.start_pins.clone();
    }
    let apps = all_apps();
    let mut pins: Vec<DockPin> = Vec::new();
    let mut add = |name: &str| {
        if let Some(a) = apps.iter().find(|a| a.name.eq_ignore_ascii_case(name)) {
            if !pins.iter().any(|p| p.path == a.path) {
                pins.push(DockPin { path: a.path.clone(), name: a.name.clone() });
            }
        }
    };
    for n in ["Cat Finder", "File Explorer", "Google Chrome", "Microsoft Edge", "Firefox", "Settings", "Calculator", "Notepad", "Spotify", "Discord", "Visual Studio Code", "Microsoft Store", "Task Manager"] {
        add(n);
    }
    for a in cfg.settings.app_dock.pinned.iter() {
        if pins.len() >= 12 {
            break;
        }
        if !pins.iter().any(|p| p.path.eq_ignore_ascii_case(&a.path)) {
            pins.push(a.clone());
        }
    }
    cfg.settings.app_dock.start_pins = pins.clone();
    cfg.settings.app_dock.start_seeded = true;
    if let Ok(cfg) = crate::app::apply_config(app, cfg) {
        let _ = app.emit("ck://settings", &cfg.settings);
    }
    pins
}

// ------------------------------------------------------------------ commands

#[tauri::command]
pub fn catstart_toggle() {
    toggle();
}

#[tauri::command]
pub fn catstart_hide(app: AppHandle) {
    if let Some(w) = app.get_webview_window("catstart") {
        if w.is_visible().unwrap_or(false) {
            hide_window(&w);
        }
    }
}

#[tauri::command]
pub async fn catstart_info(app: AppHandle) -> StartInfo {
    tauri::async_runtime::spawn_blocking(move || StartInfo { pins: seed_pins(&app), recent: recent(8) }).await.unwrap_or(StartInfo { pins: Vec::new(), recent: Vec::new() })
}

#[tauri::command]
pub async fn catstart_apps(fresh: Option<bool>) -> Vec<StartApp> {
    if fresh.unwrap_or(false) {
        if let Ok(mut g) = APPS.lock() {
            *g = None;
        }
    }
    tauri::async_runtime::spawn_blocking(all_apps).await.unwrap_or_default()
}

/// Open an app, a file or a link, and go away.
#[tauri::command]
pub fn catstart_open(app: AppHandle, path: String) -> Result<(), String> {
    catstart_hide(app.clone());
    if path == "catkey:finder" {
        crate::finder::open(&app, None);
        return Ok(());
    }
    #[cfg(windows)]
    {
        if path.contains(':') && !path.contains(":\\") {
            return crate::win::open_url(&path);
        }
        crate::win::launch(&path, "")
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("Cat Start is for Windows.".into())
    }
}

/// Look it up on the web (in your browser).
#[tauri::command]
pub fn catstart_web(app: AppHandle, q: String) -> Result<(), String> {
    catstart_hide(app);
    let enc: String = q.trim().bytes().map(|b| match b {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
        b' ' => "+".into(),
        _ => format!("%{b:02X}"),
    }).collect();
    crate::win::open_url(&format!("https://www.google.com/search?q={enc}"))
}

/// Pin an app in Cat Start (or unpin it; or move it to `at`).
#[tauri::command]
pub fn catstart_pin(app: AppHandle, path: String, name: String, pin: bool, at: Option<usize>) {
    if path.is_empty() {
        return;
    }
    let state = app.state::<crate::app::AppState>();
    let mut cfg = state.config.lock().unwrap().clone();
    let pins = &mut cfg.settings.app_dock.start_pins;
    let was = pins.iter().position(|p| p.path.eq_ignore_ascii_case(&path));
    let item = was.map(|i| pins.remove(i)).unwrap_or(DockPin { path, name });
    if pin {
        let i = at.unwrap_or(pins.len()).min(pins.len());
        pins.insert(i, item);
    }
    cfg.settings.app_dock.start_seeded = true;
    if let Ok(cfg) = crate::app::apply_config(&app, cfg) {
        let _ = app.emit("ck://settings", &cfg.settings);
        let _ = app.emit_to("catstart", "ck://catstart-pins", &cfg.settings.app_dock.start_pins);
    }
}

/// Lock, sleep, sign out, restart or shut down.
#[tauri::command]
pub fn catstart_power(app: AppHandle, what: String) -> Result<(), String> {
    catstart_hide(app);
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Shutdown::{ExitWindowsEx, LockWorkStation, EWX_LOGOFF, SHUTDOWN_REASON};
        let shutdown = |args: &str| {
            let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
            crate::win::launch(&format!("{win}\\System32\\shutdown.exe"), args)
        };
        match what.as_str() {
            "lock" => {
                LockWorkStation();
                Ok(())
            }
            "sleep" => {
                windows_sys::Win32::System::Power::SetSuspendState(false, false, false);
                Ok(())
            }
            "signout" => {
                ExitWindowsEx(EWX_LOGOFF, 0 as SHUTDOWN_REASON);
                Ok(())
            }
            "restart" => shutdown("/r /t 0"),
            "shutdown" => shutdown("/s /t 0"),
            _ => Err("Unknown.".into()),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = what;
        Err("Cat Start is for Windows.".into())
    }
}

/// Cat Key's own window, on the Cat Taskbar page.
#[tauri::command]
pub fn catstart_settings(app: AppHandle) {
    catstart_hide(app.clone());
    crate::app::show_main(&app);
    let _ = app.emit_to("main", "ck://goto", "appdock");
}
