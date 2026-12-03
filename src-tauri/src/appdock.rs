//! The Cat Taskbar (the Cat Dock): a black bar of apps along the bottom (or a side) of the
//! screen, with a cat's ears on its ends and a tail hanging off it. By default it takes the
//! Windows taskbar's place (see taskbar.rs): Start on the left, your apps, then the network,
//! sound, battery and the clock on the right. Your pinned apps and the ones that
//! are open, a paw print under each open one, a wave of magnification as the pointer slides
//! along it, and the song playing and a running focus timer as little tiles. Click an app
//! to open it or bring it to the front.
//!
//! One see-through window along the edge, clipped to the bar itself, so clicks anywhere
//! else reach the apps underneath. It never takes the keyboard, it stays out of Alt+Tab,
//! and it tucks itself away while a window is maximized or a game fills the screen (point
//! at the edge and it comes back). Windows only: a Mac has its own Dock.

use crate::shape::SeeThrough;
use catkey_core::config::{AppDockSettings, DockPin};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// How deep the window is (CSS pixels), how far it reaches from its edge: the bar, the icons rising over it, and room
/// above for its menus (the window is clipped to what shows, so the rest takes no clicks).
const DEPTH: f64 = 420.0;
/// In the taskbar's place, how much of the edge Windows keeps free for it (CSS pixels): the
/// bar (46) and the air under it (5). Maximized windows stop at the top of the bar, and its
/// ears sit over them.
const ROOM: f64 = 51.0;

static APP: Mutex<Option<AppHandle>> = Mutex::new(None);
static NOW: Mutex<Option<AppDockSettings>> = Mutex::new(None);
static WATCHING: AtomicBool = AtomicBool::new(false);
/// What the page last got, so it's only told about changes.
static LAST: Mutex<Option<(Vec<DockApp>, bool)>> = Mutex::new(None);
static ICONS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
/// One of the bar's menus is open: it closes when you click somewhere else.
static MENU_OPEN: AtomicBool = AtomicBool::new(false);

/// One app on the dock: pinned, open, or both.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DockApp {
    /// The program's path (lower case), or a Store app's window title.
    pub key: String,
    pub name: String,
    pub path: String,
    pub pinned: bool,
    /// Its windows, newest first (empty: not open).
    pub windows: Vec<String>,
    pub front: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DockInfo {
    pub settings: AppDockSettings,
    pub apps: Vec<DockApp>,
    pub tucked: bool,
}

fn app_handle() -> Option<AppHandle> {
    APP.lock().ok()?.clone()
}

pub fn settings() -> AppDockSettings {
    NOW.lock().ok().and_then(|n| n.clone()).unwrap_or_default()
}

pub fn start(app: &AppHandle, s: &AppDockSettings) {
    *APP.lock().unwrap() = Some(app.clone());
    set_settings(s);
}

pub fn set_settings(s: &AppDockSettings) {
    let before = NOW.lock().unwrap().replace(s.clone());
    let Some(app) = app_handle() else { return };
    if !cfg!(windows) {
        return;
    }
    let _ = app.emit_to("appdock", "ck://appdock-settings", s);
    let moved = before.as_ref().map(|b| b.edge != s.edge).unwrap_or(true);
    let replaced = before.as_ref().map(|b| (b.replace, b.autohide) != (s.replace, s.autohide)).unwrap_or(true);
    // The Windows key alone opens Cat Start while the Cat Taskbar has the taskbar's place.
    #[cfg(windows)]
    crate::hook::WIN_START.store(s.on && s.replace && s.win_key, std::sync::atomic::Ordering::SeqCst);
    #[cfg(windows)]
    crate::hook::WIN_NUMBERS.store(s.on && s.replace && s.win_numbers, std::sync::atomic::Ordering::SeqCst);
    if !s.on || !s.replace || !s.tray {
        crate::systray::stop();
    }
    // The first time it takes the taskbar's place, the apps pinned there come along.
    if s.on && s.replace && !s.windows_pins {
        let app3 = app.clone();
        std::thread::spawn(move || bring_windows_pins(&app3));
    }
    // Pins brought over before 2.11 that point at Update.exe (which opens nothing on its
    // own): switch them to the app itself, once.
    #[cfg(windows)]
    if s.on && s.pinned.iter().any(|p| crate::win::file_name_lower(&p.path) == "update.exe") {
        static FIXED: AtomicBool = AtomicBool::new(false);
        if !FIXED.swap(true, Ordering::SeqCst) {
            let app4 = app.clone();
            std::thread::spawn(move || fix_update_pins(&app4));
        }
    }
    if s.on {
        let app2 = app.clone();
        let s2 = s.clone();
        std::thread::spawn(move || {
            let w = match app2.get_webview_window("appdock") {
                Some(w) => w,
                None => match build(&app2) {
                    Some(w) => w,
                    None => return,
                },
            };
            // The taskbar's place first, so the bar lands at the very edge of the screen.
            let k = w.scale_factor().unwrap_or(1.0);
            let room = (!s2.autohide).then(|| (s2.edge.clone(), (ROOM * k).round() as i32));
            #[cfg(windows)]
            let bar = w.hwnd().map(|h| h.0 as isize).unwrap_or(0);
            #[cfg(not(windows))]
            let bar = 0;
            crate::taskbar::apply(s2.replace, room, bar);
            let hidden = !w.is_visible().unwrap_or(false);
            if moved || replaced || hidden {
                place(&w);
            }
            if hidden {
                reveal(&w);
            }
            push(true);
        });
        watch();
    } else {
        crate::taskbar::apply(false, None, 0);
        if let Some(w) = app.get_webview_window("appdock") {
            crate::shape::hide(&w);
        }
    }
}

/// Cat Key is quitting: the Windows taskbar back, as it was.
pub fn stop() {
    if crate::taskbar::replacing() {
        crate::taskbar::restore();
    }
}

fn reveal(w: &WebviewWindow) {
    #[cfg(windows)]
    crate::coach::show_quietly(w);
    #[cfg(not(windows))]
    let _ = w.show();
}

fn build(app: &AppHandle) -> Option<WebviewWindow> {
    let b = WebviewWindowBuilder::new(app, "appdock", WebviewUrl::App("appdock.html".into()))
        .title("Cat Dock")
        .inner_size(900.0, DEPTH)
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
    let w = b.build().map_err(|e| crate::log(&format!("cat dock window: {e}"))).ok()?;
    #[cfg(windows)]
    {
        crate::dock_drop::tool_window(&w);
        if let Ok(h) = w.hwnd() {
            use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOACTIVATE};
            unsafe {
                let hwnd = h.0 as windows_sys::Win32::Foundation::HWND;
                let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_NOACTIVATE as isize);
            }
        }
    }
    std::thread::sleep(Duration::from_millis(300));
    crate::log("cat dock: window ready");
    Some(w)
}

/// The main screen's work area (above the taskbar), in physical pixels: (x, y, w, h).
fn work_area(w: &WebviewWindow) -> Option<(f64, f64, f64, f64, f64)> {
    let m = w.primary_monitor().ok().flatten().or_else(|| w.current_monitor().ok().flatten())?;
    let k = m.scale_factor();
    #[cfg_attr(not(windows), allow(unused_mut))]
    let (mut x, mut y, mut ww, mut hh) = (m.position().x as f64, m.position().y as f64, m.size().width as f64, m.size().height as f64);
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::{POINT, RECT};
        use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
        let mon = MonitorFromPoint(POINT { x: (x + 1.0) as i32, y: (y + 1.0) as i32 }, MONITOR_DEFAULTTOPRIMARY);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut mi) != 0 {
            let r: RECT = mi.rcWork;
            x = r.left as f64;
            y = r.top as f64;
            ww = (r.right - r.left) as f64;
            hh = (r.bottom - r.top) as f64;
        }
    }
    Some((x, y, ww, hh, k))
}

/// Along the chosen edge of the main screen's work area, the full length of it.
pub fn place(w: &WebviewWindow) {
    let Some((mut x, mut y, mut ww, mut hh, k)) = work_area(w) else { return };
    // In the taskbar's place it sits right on the edge of the screen, in the room kept for it.
    if settings().replace {
        if let Some((l, t, r, b)) = crate::taskbar::monitor_rect() {
            (x, y, ww, hh) = (l as f64, t as f64, (r - l) as f64, (b - t) as f64);
        }
    }
    let d = DEPTH * k;
    let (px, py, pw, ph) = match settings().edge.as_str() {
        "left" => (x, y, d, hh),
        "right" => (x + ww - d, y, d, hh),
        _ => (x, y + hh - d, ww, d),
    };
    let _ = w.set_size(PhysicalSize::new(pw.round() as u32, ph.round() as u32));
    let _ = w.set_position(PhysicalPosition::new(px.round() as i32, py.round() as i32));
    // Apps asking where "the taskbar" is (Cat Key's tray window answers them) get the bar.
    let r = ROOM * k;
    let (l, t, rr, b) = match settings().edge.as_str() {
        "left" => (x, y, x + r, y + hh),
        "right" => (x + ww - r, y, x + ww, y + hh),
        _ => (x, y + hh - r, x + ww, y + hh),
    };
    crate::systray::set_rect(l.round() as i32, t.round() as i32, rr.round() as i32, b.round() as i32);
}

/// The dock's apps: pinned first (in your order), then the other open ones (oldest first, so
/// they don't jump around).
fn apps(s: &AppDockSettings) -> Vec<DockApp> {
    #[cfg(windows)]
    let wins = crate::win::switch_windows();
    #[cfg(not(windows))]
    let wins: Vec<crate::switcher::SwitchItem> = Vec::new();
    let key_of = |path: &str, title: &str| if path.is_empty() { title.to_string() } else { path.to_lowercase() };
    let mut out: Vec<DockApp> = s
        .pinned
        .iter()
        .map(|p| DockApp { key: p.path.to_lowercase(), name: p.name.clone(), path: p.path.clone(), pinned: true, windows: Vec::new(), front: false })
        .collect();
    let mut opened: Vec<DockApp> = Vec::new();
    for w in &wins {
        let key = key_of(&w.path, &w.app);
        // A pinned app that's open shows once: the same program, the same Windows app id
        // (Store apps, Claude, Discord…), or the shortcut's program.
        #[cfg(windows)]
        let aumid = window_aumid_cached(&w.id);
        #[cfg(windows)]
        let same = |a: &DockApp| a.key == key || (a.pinned && crate::win::pin_matches(&a.path, &a.name, &w.path, &w.app, &aumid));
        #[cfg(not(windows))]
        let same = |a: &DockApp| a.key == key;
        if let Some(a) = out.iter_mut().find(|a| same(a)) {
            a.windows.push(w.id.clone());
            a.front |= w.front;
        } else if s.running {
            if let Some(a) = opened.iter_mut().find(|a| a.key == key) {
                a.windows.push(w.id.clone());
                a.front |= w.front;
            } else {
                opened.push(DockApp { key, name: w.app.clone(), path: w.path.clone(), pinned: false, windows: vec![w.id.clone()], front: w.front });
            }
        }
    }
    // Switch order is newest first; the dock keeps open apps in a steady order by name.
    opened.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out.extend(opened);
    out
}

/// The switcher's list with the Cat Taskbar's pins in it: each open window says whether its
/// app is pinned, and pinned apps that aren't open come last (closed).
pub fn with_pins(mut items: Vec<crate::switcher::SwitchItem>) -> Vec<crate::switcher::SwitchItem> {
    let s = settings();
    if !s.on {
        return items;
    }
    let mut open_pins = vec![false; s.pinned.len()];
    for it in items.iter_mut() {
        for (i, p) in s.pinned.iter().enumerate() {
            #[cfg(windows)]
            let same = p.path.eq_ignore_ascii_case(&it.path) || crate::win::pin_matches(&p.path, &p.name, &it.path, &it.app, &window_aumid_cached(&it.id));
            #[cfg(not(windows))]
            let same = p.path.eq_ignore_ascii_case(&it.path);
            if same {
                it.pinned = true;
                open_pins[i] = true;
            }
        }
    }
    for (i, p) in s.pinned.iter().enumerate() {
        if !open_pins[i] {
            items.push(crate::switcher::SwitchItem {
                id: format!("pin:{}", p.path),
                title: String::new(),
                app: p.name.clone(),
                exe: String::new(),
                path: p.path.clone(),
                front: false,
                min: false,
                can_close: false,
                pinned: true,
                closed: true,
            });
        }
    }
    items
}

/// Open a pinned app (a program, a shortcut or a Store app).
pub fn open_pinned(path: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        crate::win::launch(path, "")
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("Windows only.".into())
    }
}

/// A window's Windows app id, looked up once a while per window.
#[cfg(windows)]
fn window_aumid_cached(id: &str) -> String {
    use std::collections::HashMap;
    static CACHE: Mutex<Option<(std::time::Instant, HashMap<String, String>)>> = Mutex::new(None);
    let mut g = CACHE.lock().unwrap();
    let fresh = g.as_ref().map(|(at, _)| at.elapsed().as_secs() < 30).unwrap_or(false);
    if !fresh {
        *g = Some((std::time::Instant::now(), HashMap::new()));
    }
    let map = &mut g.as_mut().unwrap().1;
    if let Some(v) = map.get(id) {
        return v.clone();
    }
    let v = id.parse::<usize>().map(crate::win::window_aumid).unwrap_or_default();
    map.insert(id.to_string(), v.clone());
    v
}

/// Should the dock tuck itself away right now (a maximized window or a game in front)?
fn should_tuck(s: &AppDockSettings) -> bool {
    #[cfg(windows)]
    unsafe {
        if s.replace {
            return s.autohide || crate::coach::full_screen_app();
        }
        match s.hide.as_str() {
            "never" => false,
            "always" => true,
            _ => crate::island::maximized_in_front() || crate::coach::full_screen_app(),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = s;
        false
    }
}

/// Tell the page what's on the dock, if it changed (or `force`).
fn push(force: bool) {
    let s = settings();
    let list = apps(&s);
    let tuck = should_tuck(&s);
    let changed = {
        let mut last = LAST.lock().unwrap();
        let same = last.as_ref().map(|(l, t)| *l == list && *t == tuck).unwrap_or(false);
        *last = Some((list.clone(), tuck));
        !same
    };
    if changed || force {
        if let Some(app) = app_handle() {
            let _ = app.emit_to("appdock", "ck://appdock", DockInfo { settings: s, apps: list, tucked: tuck });
        }
    }
}

fn watch() {
    if WATCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::Builder::new()
        .name("catkey-appdock".into())
        .spawn(|| {
            let mut n = 0u32;
            loop {
                std::thread::sleep(Duration::from_millis(240));
                if !settings().on {
                    continue;
                }
                crate::taskbar::tick();
                if crate::systray::take_dirty() {
                    if let Some(app) = app_handle() {
                        let _ = app.emit_to("appdock", "ck://tray", TrayInfo { active: crate::systray::active(), icons: crate::systray::list() });
                    }
                }
                n += 1;
                if n % 3 == 0 {
                    push(false);
                }
            }
        })
        .ok();
}

// ------------------------------------------------------------------ commands

#[tauri::command]
pub fn appdock_info() -> DockInfo {
    let s = settings();
    let apps = apps(&s);
    let tucked = should_tuck(&s);
    DockInfo { settings: s, apps, tucked }
}

/// An app's icon (PNG data URL), from its program, or from its window for Store apps.
#[tauri::command]
pub async fn appdock_icon(path: String, window: Option<String>) -> Option<String> {
    let key = if path.is_empty() { format!("w:{}", window.clone().unwrap_or_default()) } else { path.to_lowercase() };
    if let Some(i) = ICONS.lock().ok().and_then(|m| m.as_ref().and_then(|m| m.get(&key).cloned())) {
        return Some(i);
    }
    let got = tauri::async_runtime::spawn_blocking(move || {
        #[cfg(windows)]
        {
            if path.starts_with("shell:") {
                crate::win::thumbnail(&path, 64)
            } else if !path.is_empty() {
                crate::win::icon_data_url(&path)
            } else {
                window.and_then(|w| crate::win::window_icon(&w))
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (path, window);
            None::<String>
        }
    })
    .await
    .ok()
    .flatten()?;
    if let Ok(mut m) = ICONS.lock() {
        m.get_or_insert_with(HashMap::new).insert(key, got.clone());
    }
    Some(got)
}

/// A click on an app: open it, bring it to the front, or (already in front) the next of its
/// windows, or tuck it away when it has only one. Returns what happened: "opened",
/// "front", "next", "min" or an error.
#[tauri::command]
pub async fn appdock_click(key: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || click_key(&key)).await.map_err(|e| e.to_string())?
}

/// Windows key + 1 … 9, 0: the app in that place on the Cat Taskbar (0-based), like
/// Windows' own taskbar does it.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn win_number(n: usize) {
    std::thread::spawn(move || {
        let list = apps(&settings());
        if let Some(a) = list.get(n) {
            if let Err(e) = click_key(&a.key) {
                crate::log(&format!("cat taskbar: Win+{} didn't open {}: {e}", (n + 1) % 10, a.name));
            }
        }
    });
}

fn click_key(key: &str) -> Result<String, String> {
    {
        let s = settings();
        let list = apps(&s);
        let a = list.into_iter().find(|a| a.key == key).ok_or("That app isn't on the dock any more.")?;
        #[cfg(windows)]
        {
            if a.windows.is_empty() {
                if a.path.is_empty() {
                    return Err("Can't open that one from here.".into());
                }
                crate::win::launch(&a.path, "")?;
                return Ok("opened".into());
            }
            if a.front {
                if a.windows.len() > 1 {
                    // The newest is in front: go to the one that's been waiting longest.
                    let next = a.windows.last().cloned().unwrap_or_default();
                    crate::win::switch_to(&next, false);
                    return Ok("next".into());
                }
                minimize(&a.windows[0]);
                return Ok("min".into());
            }
            crate::win::switch_to(&a.windows[0], false);
            Ok("front".into())
        }
        #[cfg(not(windows))]
        {
            let _ = a;
            Err("The Cat Dock is for Windows.".into())
        }
    }
}

#[cfg(windows)]
fn minimize(id: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_MINIMIZE};
    if let Ok(h) = id.parse::<usize>() {
        unsafe { ShowWindow(h as windows_sys::Win32::Foundation::HWND, SW_MINIMIZE) };
    }
}

/// Right-click → "Open a new window": start the program again.
#[tauri::command]
pub fn appdock_new(path: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        crate::win::launch(&path, "")
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("The Cat Dock is for Windows.".into())
    }
}

/// Right-click → "Close": ask each of the app's windows to close (they can still ask to save).
#[tauri::command]
pub fn appdock_close(key: String) {
    let s = settings();
    if let Some(a) = apps(&s).into_iter().find(|a| a.key == key) {
        #[cfg(windows)]
        for w in &a.windows {
            crate::win::switch_close(w);
        }
        #[cfg(not(windows))]
        let _ = a;
    }
}

/// Keep an app on the dock, or take it off; or move a pinned app to a new place.
#[tauri::command]
pub fn appdock_pin(app: AppHandle, path: String, name: String, pin: bool, at: Option<usize>) {
    if path.is_empty() {
        return;
    }
    let state = app.state::<crate::app::AppState>();
    let mut cfg = state.config.lock().unwrap().clone();
    let pins = &mut cfg.settings.app_dock.pinned;
    let key = path.to_lowercase();
    let was = pins.iter().position(|p| p.path.to_lowercase() == key);
    let item = was.map(|i| pins.remove(i)).unwrap_or(DockPin { path, name });
    if pin {
        let i = at.unwrap_or(pins.len()).min(pins.len());
        pins.insert(i, item);
    }
    if let Ok(cfg) = crate::app::apply_config(&app, cfg) {
        let _ = app.emit("ck://settings", &cfg.settings);
    }
}

/// The dock's own settings button: Cat Key on the Cat Dock page.
#[tauri::command]
pub fn appdock_open_settings(app: AppHandle) {
    crate::app::show_main(&app);
    let _ = app.emit_to("main", "ck://goto", "appdock");
}

/// The right end of the Cat Taskbar, and its Start button: "quick" (Wi-Fi, sound and
/// battery: Windows' quick settings), "notes" (the calendar and notifications), "start"
/// (Windows' own Start), "menu" (Start's right-click menu), "search", "desktop",
/// "taskmgr", "settings", "volup", "voldown", "mute", or "tray" (Windows' taskbar for a
/// moment, for its tray icons).
#[tauri::command]
pub fn appdock_system(what: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        const WIN: u16 = 0x5B;
        match what.as_str() {
            "quick" => {
                // Cat Key's own control centre on the island, when there is one.
                if crate::island::settings().on {
                    crate::island::open_from_shortcut("ctl");
                } else {
                    crate::taskbar::chord(&[WIN, 0x41]);
                }
            }
            "winquick" => crate::taskbar::chord(&[WIN, 0x41]),
            "notes" => crate::taskbar::chord(&[WIN, 0x4E]),
            "start" => crate::taskbar::chord(&[WIN]),
            "menu" => crate::taskbar::chord(&[WIN, 0x58]),
            "search" => crate::taskbar::chord(&[WIN, 0x53]),
            "desktop" => crate::taskbar::chord(&[WIN, 0x44]),
            "taskmgr" => {
                if crate::win::launch("taskmgr.exe", "").is_err() {
                    crate::taskbar::chord(&[0x11, 0x10, 0x1B]);
                }
            }
            "volup" => crate::taskbar::chord(&[0xAF]),
            "voldown" => crate::taskbar::chord(&[0xAE]),
            "mute" => crate::taskbar::chord(&[0xAD]),
            "tray" => crate::taskbar::peek(),
            "settings" => return crate::win::open_url("ms-settings:"),
            _ => return Err("Unknown.".into()),
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = what;
        Err("That's for Windows.".into())
    }
}

/// The CatGPT pill: the Cat Island opens on its CatGPT card (or Cat Key's CatGPT page,
/// when the island is off).
#[tauri::command]
pub fn appdock_catgpt(app: AppHandle) {
    if crate::island::settings().on {
        crate::island::open_from_shortcut("ai");
    } else {
        crate::island::island_open_catgpt(app);
    }
}

/// The network and the battery, for the right end of the Cat Taskbar.
#[tauri::command]
pub async fn appdock_status() -> crate::taskbar::SysStatus {
    tauri::async_runtime::spawn_blocking(crate::taskbar::status).await.unwrap_or_default()
}

/// "Hide the taskbar" lives in Windows' own settings: open that page.
#[tauri::command]
pub fn appdock_taskbar_settings() -> Result<(), String> {
    #[cfg(windows)]
    {
        crate::win::open_url("ms-settings:taskbar")
    }
    #[cfg(not(windows))]
    {
        Err("That's a Windows setting.".into())
    }
}

/// The tray icons, for the Cat Taskbar's right end and its ^.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TrayInfo {
    /// Cat Key's own tray is running (otherwise the ^ shows Windows' taskbar for a moment).
    pub active: bool,
    pub icons: Vec<crate::systray::TrayIcon>,
}

#[tauri::command]
pub fn appdock_tray() -> TrayInfo {
    TrayInfo { active: crate::systray::active(), icons: crate::systray::list() }
}

/// A click on a tray icon: "left", "right" or "double".
#[tauri::command]
pub fn appdock_tray_click(key: String, what: String) -> Result<(), String> {
    crate::systray::click(&key, &what)
}

/// The Cat Finder button.
#[tauri::command]
pub fn appdock_finder(app: AppHandle) {
    crate::finder::open(&app, None);
}

/// One of the bar's menus opened (or closed): while it's open, a click anywhere else, or
/// another window coming to the front, closes it (the bar never takes the focus, so the
/// page can't tell by itself).
#[tauri::command]
pub fn appdock_menu(open: bool) {
    let was = MENU_OPEN.swap(open, Ordering::SeqCst);
    #[cfg(windows)]
    if open && !was {
        std::thread::spawn(|| unsafe {
            use windows_sys::Win32::Foundation::POINT;
            use windows_sys::Win32::UI::WindowsAndMessaging::{GetAncestor, GetCursorPos, GetForegroundWindow, WindowFromPoint, GA_ROOT};
            let ours = app_handle().and_then(|a| a.get_webview_window("appdock")).and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize).unwrap_or(0);
            let fg0 = GetForegroundWindow() as isize;
            let mut was_down = crate::win::mouse_down();
            let t0 = std::time::Instant::now();
            while MENU_OPEN.load(Ordering::SeqCst) && t0.elapsed().as_secs() < 600 {
                std::thread::sleep(Duration::from_millis(40));
                let down = crate::win::mouse_down() || (windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x02) as u16 & 0x8000) != 0;
                let mut away = GetForegroundWindow() as isize != fg0;
                if down && !was_down {
                    let mut p = POINT { x: 0, y: 0 };
                    GetCursorPos(&mut p);
                    let under = GetAncestor(WindowFromPoint(p), GA_ROOT) as isize;
                    away |= under != ours;
                }
                was_down = down;
                if away {
                    MENU_OPEN.store(false, Ordering::SeqCst);
                    if let Some(app) = app_handle() {
                        let _ = app.emit_to("appdock", "ck://appdock-away", ());
                    }
                    break;
                }
            }
        });
    }
    #[cfg(not(windows))]
    let _ = was;
}

/// The apps pinned to Windows' own taskbar, in its order: its pinned shortcuts, and the
/// Store apps it keeps by their app ID. Read from where Windows keeps them; nothing is
/// changed there.
#[cfg(windows)]
pub fn windows_taskbar_pins() -> Vec<DockPin> {
    let appdata = std::env::var("APPDATA").unwrap_or_default();
    let dir = std::path::Path::new(&appdata).join("Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar");
    let blob = crate::win::reg_binary("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Taskband", "Favorites").unwrap_or_default();
    let hay: Vec<u16> = blob.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let find = |needle: &str| -> Option<usize> {
        let n: Vec<u16> = needle.encode_utf16().collect();
        if n.is_empty() || n.len() > hay.len() {
            return None;
        }
        hay.windows(n.len()).position(|w| w.iter().zip(&n).all(|(a, b)| char::from_u32(*a as u32).map(|c| c.to_ascii_lowercase()) == char::from_u32(*b as u32).map(|c| c.to_ascii_lowercase())))
    };
    let mut found: Vec<(usize, DockPin)> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for (i, e) in rd.flatten().enumerate() {
            let p = e.path();
            if !p.extension().map(|x| x.eq_ignore_ascii_case("lnk")).unwrap_or(false) {
                continue;
            }
            let Some(mut target) = crate::win::shortcut_target(&p).filter(|t| !t.is_empty()) else { continue };
            // Update.exe (Claude, Discord, Slack…) only starts the app with the shortcut's own
            // arguments: keep the app by its Windows app id (or the shortcut) instead.
            if crate::win::file_name_lower(&target) == "update.exe" {
                let id = crate::win::shortcut_ident(&p).unwrap_or_default();
                target = if id.aumid.is_empty() { p.to_string_lossy().to_string() } else { format!("shell:AppsFolder\\{}", id.aumid) };
            }
            let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let file = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let at = find(&file).unwrap_or(usize::MAX / 2 + i);
            found.push((at, DockPin { path: target, name }));
        }
    }
    if !hay.is_empty() {
        for (name, id) in crate::win::start_apps() {
            if id.contains('!') && !id.contains('\\') {
                if let Some(at) = find(&id) {
                    found.push((at, DockPin { path: format!("shell:AppsFolder\\{id}"), name }));
                }
            }
        }
    }
    found.sort_by_key(|(at, _)| *at);
    let mut out: Vec<DockPin> = Vec::new();
    for (_, p) in found {
        if !out.iter().any(|o| o.path.eq_ignore_ascii_case(&p.path)) {
            out.push(p);
        }
    }
    out
}

/// Update.exe pins → the app by its Windows app id (from the Start menu, by name).
#[cfg(windows)]
fn fix_update_pins(app: &AppHandle) {
    let starts = crate::win::start_apps();
    let state = app.state::<crate::app::AppState>();
    let mut cfg = state.config.lock().unwrap().clone();
    let mut changed = Vec::new();
    for p in cfg.settings.app_dock.pinned.iter_mut() {
        if crate::win::file_name_lower(&p.path) != "update.exe" {
            continue;
        }
        let want = p.name.trim().to_lowercase();
        if let Some((_, id)) = starts.iter().find(|(n, _)| n.trim().to_lowercase() == want) {
            p.path = format!("shell:AppsFolder\\{id}");
            changed.push(p.name.clone());
        }
    }
    if changed.is_empty() {
        return;
    }
    crate::log(&format!("cat taskbar: pins that pointed at Update.exe now open the app itself: {}", changed.join(", ")));
    if let Ok(cfg) = crate::app::apply_config(app, cfg) {
        let _ = app.emit("ck://settings", &cfg.settings);
    }
}

/// Once: the apps pinned to Windows' taskbar join the Cat Taskbar, in Windows' order, ahead
/// of the ones already there.
fn bring_windows_pins(app: &AppHandle) {
    #[cfg(windows)]
    let pins = windows_taskbar_pins();
    #[cfg(not(windows))]
    let pins: Vec<DockPin> = Vec::new();
    let state = app.state::<crate::app::AppState>();
    let mut cfg = state.config.lock().unwrap().clone();
    if cfg.settings.app_dock.windows_pins {
        return;
    }
    let mut merged = pins.clone();
    for p in &cfg.settings.app_dock.pinned {
        if !merged.iter().any(|m| m.path.eq_ignore_ascii_case(&p.path)) {
            merged.push(p.clone());
        }
    }
    crate::log(&format!("cat taskbar: brought over {} apps pinned to the Windows taskbar ({})", pins.len(), pins.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ")));
    cfg.settings.app_dock.pinned = merged;
    cfg.settings.app_dock.windows_pins = true;
    if let Ok(cfg) = crate::app::apply_config(app, cfg) {
        let _ = app.emit("ck://settings", &cfg.settings);
    }
}

/// First start: a few apps everyone has, so the dock isn't empty.
pub fn starter_pins() -> Vec<DockPin> {
    #[cfg(windows)]
    {
        let mut out = Vec::new();
        let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        out.push(DockPin { path: format!("{win}\\explorer.exe"), name: "File Explorer".into() });
        let apps = crate::win::installed_apps();
        for want in ["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "arc.exe"] {
            if let Some(a) = apps.iter().find(|a| a.exe.eq_ignore_ascii_case(want)) {
                out.push(DockPin { path: a.path.clone(), name: a.name.clone() });
                break;
            }
        }
        out
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}
