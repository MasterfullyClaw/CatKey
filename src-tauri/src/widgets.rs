//! Desktop widgets: the date and time in big letters, a calendar, how hard the computer
//! works, the focus timer and a to-do list, sitting on the desktop like stickers.
//!
//! One see-through window over the main screen's desktop, clipped to the widgets, so the
//! icons and everything around them still take clicks. It lives at the very back, under
//! every app, and comes forward only while you look at the desktop (Show desktop) or type a
//! to-do. Windows only.

use crate::shape::SeeThrough;
use catkey_core::config::WidgetSettings;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

static APP: Mutex<Option<AppHandle>> = Mutex::new(None);
static NOW: Mutex<Option<WidgetSettings>> = Mutex::new(None);
static WATCHING: AtomicBool = AtomicBool::new(false);
/// A to-do is being typed: the window may stay in front and take the keyboard.
static TYPING: AtomicBool = AtomicBool::new(false);

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Todo {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub done: bool,
}

fn app_handle() -> Option<AppHandle> {
    APP.lock().ok()?.clone()
}

pub fn settings() -> WidgetSettings {
    NOW.lock().ok().and_then(|n| n.clone()).unwrap_or_default()
}

/// The computer widget is showing: the vitals are worth reading.
pub fn wants_vitals() -> bool {
    let s = settings();
    s.on && s.items.iter().any(|i| i.kind == "computer" && i.on)
}

pub fn start(app: &AppHandle, s: &WidgetSettings) {
    *APP.lock().unwrap() = Some(app.clone());
    set_settings(s);
}

pub fn set_settings(s: &WidgetSettings) {
    NOW.lock().unwrap().replace(s.clone());
    let Some(app) = app_handle() else { return };
    if !cfg!(windows) {
        return;
    }
    let _ = app.emit_to("widgets", "ck://widgets-settings", s);
    let any = s.on && s.items.iter().any(|i| i.on);
    if any {
        let app2 = app.clone();
        std::thread::spawn(move || {
            let w = match app2.get_webview_window("widgets") {
                Some(w) => w,
                None => match build(&app2) {
                    Some(w) => w,
                    None => return,
                },
            };
            place(&w);
            #[cfg(windows)]
            {
                crate::coach::show_quietly(&w);
                to_back(&w);
            }
        });
        watch();
    } else if let Some(w) = app.get_webview_window("widgets") {
        crate::shape::hide(&w);
    }
}

fn build(app: &AppHandle) -> Option<WebviewWindow> {
    let b = WebviewWindowBuilder::new(app, "widgets", WebviewUrl::App("widgets.html".into()))
        .title("Cat Key widgets")
        .inner_size(1200.0, 800.0)
        .decorations(false)
        .see_through()
        .shadow(false)
        .always_on_top(false)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .visible(false);
    let w = b.build().map_err(|e| crate::log(&format!("widgets window: {e}"))).ok()?;
    #[cfg(windows)]
    {
        crate::dock_drop::tool_window(&w);
        set_no_activate(&w, true);
    }
    std::thread::sleep(Duration::from_millis(300));
    crate::log("widgets: window ready");
    Some(w)
}

/// Over the main screen's work area (above the taskbar).
fn place(w: &WebviewWindow) {
    let Some(m) = w.primary_monitor().ok().flatten() else { return };
    #[cfg_attr(not(windows), allow(unused_mut))]
    let (mut x, mut y, mut ww, mut hh) = (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32);
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::POINT;
        use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
        let mon = MonitorFromPoint(POINT { x: x + 1, y: y + 1 }, MONITOR_DEFAULTTOPRIMARY);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut mi) != 0 {
            x = mi.rcWork.left;
            y = mi.rcWork.top;
            ww = mi.rcWork.right - mi.rcWork.left;
            hh = mi.rcWork.bottom - mi.rcWork.top;
        }
    }
    let _ = w.set_size(PhysicalSize::new(ww.max(200) as u32, hh.max(200) as u32));
    let _ = w.set_position(PhysicalPosition::new(x, y));
}

#[cfg(windows)]
fn hwnd_of(w: &WebviewWindow) -> Option<windows_sys::Win32::Foundation::HWND> {
    w.hwnd().ok().map(|h| h.0 as windows_sys::Win32::Foundation::HWND)
}

#[cfg(windows)]
fn set_no_activate(w: &WebviewWindow, on: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOACTIVATE};
    if let Some(h) = hwnd_of(w) {
        unsafe {
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
            let next = if on { ex | WS_EX_NOACTIVATE as isize } else { ex & !(WS_EX_NOACTIVATE as isize) };
            SetWindowLongPtrW(h, GWL_EXSTYLE, next);
        }
    }
}

/// To the very back, under every app (where the desktop is).
#[cfg(windows)]
fn to_back(w: &WebviewWindow) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowPos, HWND_BOTTOM, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE};
    if let Some(h) = hwnd_of(w) {
        unsafe { SetWindowPos(h, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE) };
    }
}

/// In front of the desktop itself (Show desktop brings the desktop over every window).
#[cfg(windows)]
fn over_desktop(w: &WebviewWindow) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowPos, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE};
    if let Some(h) = hwnd_of(w) {
        unsafe { SetWindowPos(h, HWND_TOP, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE) };
    }
}

/// Is the desktop itself in front (Show desktop, or a click on the wallpaper)?
#[cfg(windows)]
fn desktop_in_front() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return true;
        }
        let mut buf = [0u16; 64];
        let n = GetClassNameW(fg, buf.as_mut_ptr(), buf.len() as i32);
        let class = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
        class == "Progman" || class == "WorkerW"
    }
}

/// Keeps the widgets at the back, or just over the desktop while you look at it.
fn watch() {
    if WATCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::Builder::new()
        .name("catkey-widgets".into())
        .spawn(|| {
            #[cfg_attr(not(windows), allow(unused_variables, unused_mut))]
            let mut on_desk = false;
            loop {
                std::thread::sleep(Duration::from_millis(600));
                let s = settings();
                if !s.on || TYPING.load(Ordering::SeqCst) {
                    continue;
                }
                let Some(w) = app_handle().and_then(|a| a.get_webview_window("widgets")) else { continue };
                #[cfg(windows)]
                {
                    let desk = desktop_in_front();
                    if desk != on_desk || !desk {
                        if desk {
                            over_desktop(&w);
                        } else {
                            to_back(&w);
                        }
                    }
                    on_desk = desk;
                }
                #[cfg(not(windows))]
                let _ = w;
            }
        })
        .ok();
}

fn todo_file() -> PathBuf {
    crate::app::config_dir().join("todo.json")
}

// ------------------------------------------------------------------ commands

#[tauri::command]
pub fn widgets_info() -> WidgetSettings {
    settings()
}

/// Your to-do list.
#[tauri::command]
pub fn widgets_todos() -> Vec<Todo> {
    std::fs::read_to_string(todo_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Save the to-do list (the widget sends all of it).
#[tauri::command]
pub fn widgets_todos_save(app: AppHandle, todos: Vec<Todo>) -> Result<(), String> {
    let list: Vec<Todo> = todos.into_iter().filter(|t| !t.text.trim().is_empty()).take(200).collect();
    let json = serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?;
    std::fs::write(todo_file(), json).map_err(|e| format!("Couldn't save the to-do list: {e}"))?;
    let _ = app.emit("ck://todos", &list);
    Ok(())
}

/// Typing a to-do: the widgets come forward and take the keyboard; done, they go back.
#[tauri::command]
pub fn widgets_typing(app: AppHandle, on: bool) {
    TYPING.store(on, Ordering::SeqCst);
    let Some(w) = app.get_webview_window("widgets") else { return };
    #[cfg(windows)]
    {
        set_no_activate(&w, !on);
        if on {
            let _ = w.set_focus();
        } else if !desktop_in_front() {
            to_back(&w);
        }
    }
    #[cfg(not(windows))]
    let _ = (w, on);
}

/// A widget was dragged somewhere: remember where (as a fraction of the screen).
#[tauri::command]
pub fn widgets_move(app: AppHandle, kind: String, x: f64, y: f64) {
    let state = app.state::<crate::app::AppState>();
    let mut cfg = state.config.lock().unwrap().clone();
    if let Some(i) = cfg.settings.widgets.items.iter_mut().find(|i| i.kind == kind) {
        i.x = x.clamp(0.0, 0.98);
        i.y = y.clamp(0.0, 0.98);
    } else {
        return;
    }
    if let Ok(cfg) = crate::app::apply_config(&app, cfg) {
        let _ = app.emit_to("main", "ck://settings", &cfg.settings);
    }
}

/// Where the pointer is, in the widgets window's own (CSS) pixels: the cat clock's eyes
/// follow it. None while it can't be told.
#[tauri::command]
pub fn widgets_cursor(app: AppHandle) -> Option<(f64, f64)> {
    let w = app.get_webview_window("widgets")?;
    let k = w.scale_factor().ok()?;
    let at = w.inner_position().ok()?;
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::POINT;
        use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
        let mut p = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut p) == 0 {
            return None;
        }
        Some(((p.x - at.x) as f64 / k, (p.y - at.y) as f64 / k))
    }
    #[cfg(not(windows))]
    {
        let _ = (k, at);
        None
    }
}

/// The widgets' settings button: Cat Key on the Widgets page.
#[tauri::command]
pub fn widgets_open_settings(app: AppHandle) {
    crate::app::show_main(&app);
    let _ = app.emit_to("main", "ck://goto", "widgets");
}
