//! Windows: a hidden window's page naps. WebView2 goes on drawing a page (its animations, its
//! timers) after Windows hides or minimizes the window it sits in, unless it's told. Cat Key
//! keeps a dozen windows ready and out of sight (Cat Start, Cat Finder, the switcher, the
//! recording controls…), and the main window while it's in the tray: told, they cost next to
//! nothing until they show again.
//!
//! Every window gets this when its page first loads: it watches the window being shown,
//! hidden, minimized and restored, and tells WebView2 (IsVisible) each time.

use std::cell::RefCell;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, Runtime, Webview};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    IsIconic, IsWindowVisible, SIZE_MINIMIZED, SWP_HIDEWINDOW, SWP_SHOWWINDOW, WINDOWPOS, WM_NCDESTROY, WM_SIZE,
    WM_WINDOWPOSCHANGED,
};

const ID: usize = 0x0CA7_5EEB;

/// Since when each watched window (its handle) has been out of sight.
static HIDDEN_SINCE: Mutex<Vec<(isize, Instant)>> = Mutex::new(Vec::new());

/// Windows made only when they're used, that cost a whole page each while they wait: closed
/// after a few minutes out of sight (they're made again, in a moment, the next time). The
/// ones that must pop up at once (Cat Start, the switcher) stay ready.
const SPARE: [&str; 7] = ["finder", "catgpt", "rec", "canvas", "editor", "coach", "walk"];
const SPARE_AFTER: Duration = Duration::from_secs(180);

/// Look every minute for spare windows that have been out of sight a while.
pub fn start_reaper(app: &AppHandle) {
    let app = app.clone();
    std::thread::Builder::new()
        .name("catkey-nap".into())
        .spawn(move || loop {
            std::thread::sleep(Duration::from_secs(60));
            for label in SPARE {
                let Some(w) = app.get_webview_window(label) else { continue };
                if w.is_visible().unwrap_or(true) {
                    continue;
                }
                let Ok(h) = w.hwnd() else { continue };
                let key = h.0 as isize;
                let long = HIDDEN_SINCE.lock().map(|v| v.iter().any(|(k, t)| *k == key && t.elapsed() >= SPARE_AFTER)).unwrap_or(false);
                // The recording's controls and the canvas only while nothing records.
                let busy = matches!(label, "rec" | "canvas") && crate::catgpt::recording_now();
                if long && !busy {
                    crate::log(&format!("nap: closed the {label} window (unused for a while; it opens again when needed)"));
                    let _ = w.destroy();
                }
            }
            // The island's little browser: its frame and its page go together.
            let web = app.get_webview_window("islandweb");
            let page = app.get_webview_window("islandpage");
            let unused = |w: &Option<tauri::WebviewWindow>| {
                w.as_ref().map(|w| {
                    !w.is_visible().unwrap_or(true)
                        && w.hwnd().ok().map(|h| HIDDEN_SINCE.lock().map(|v| v.iter().any(|(k, t)| *k == h.0 as isize && t.elapsed() >= SPARE_AFTER)).unwrap_or(false)).unwrap_or(false)
                })
                .unwrap_or(true)
            };
            if (web.is_some() || page.is_some()) && unused(&web) && unused(&page) {
                crate::log("nap: closed the island's browser (unused for a while)");
                if let Some(w) = page {
                    let _ = w.destroy();
                }
                if let Some(w) = web {
                    let _ = w.destroy();
                }
            }
        })
        .ok();
}

thread_local! {
    /// Each watched window (its handle) with its page's controller and what it was last told.
    static VIEWS: RefCell<Vec<(isize, ICoreWebView2Controller, bool)>> = const { RefCell::new(Vec::new()) };
}

/// Start watching this page's window (once; from the page-load hook).
pub fn watch<R: Runtime>(webview: &Webview<R>) {
    let Ok(win) = webview.window().hwnd() else { return };
    let hwnd = win.0 as isize;
    if VIEWS.with(|v| v.try_borrow().map(|v| v.iter().any(|(h, _, _)| *h == hwnd)).unwrap_or(false)) {
        return;
    }
    let _ = webview.with_webview(move |pw| unsafe {
        // On the main thread, where the window lives (subclassing must happen there).
        let ctrl = pw.controller();
        let known = VIEWS.with(|v| {
            let Ok(mut v) = v.try_borrow_mut() else { return true };
            if v.iter().any(|(h, _, _)| *h == hwnd) {
                return true;
            }
            // Not told anything yet: the first look below decides.
            v.push((hwnd, ctrl, !IsWindowVisible(HWND(hwnd as _)).as_bool()));
            false
        });
        if known {
            return;
        }
        let h = HWND(hwnd as _);
        let _ = SetWindowSubclass(h, Some(proc_), ID, 0);
        tell(h);
    });
}

/// Tell the page whether its window shows (visible and not minimized). WebView2 moves its own
/// windows when told, which comes straight back here: the list is let go of first, and a
/// call that arrives while it's still held is simply skipped (the outer one says it).
unsafe fn tell(h: HWND) {
    let shows = unsafe { IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() };
    let key = h.0 as isize;
    let ctrl = VIEWS.with(|v| {
        let Ok(mut v) = v.try_borrow_mut() else { return None };
        let e = v.iter_mut().find(|(k, _, _)| *k == key)?;
        if e.2 == shows {
            return None;
        }
        e.2 = shows;
        Some(e.1.clone())
    });
    let Some(ctrl) = ctrl else { return };
    if let Ok(mut hs) = HIDDEN_SINCE.lock() {
        hs.retain(|(k, _)| *k != key);
        if !shows {
            hs.push((key, Instant::now()));
        }
    }
    let _ = unsafe { ctrl.SetIsVisible(shows) };
}

unsafe extern "system" fn proc_(h: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
    let r = unsafe { DefSubclassProc(h, msg, wparam, lparam) };
    match msg {
        WM_WINDOWPOSCHANGED => {
            let pos = unsafe { &*(lparam.0 as *const WINDOWPOS) };
            if pos.flags.0 & (SWP_SHOWWINDOW.0 | SWP_HIDEWINDOW.0) != 0 {
                unsafe { tell(h) };
            }
        }
        WM_SIZE => {
            if wparam.0 == SIZE_MINIMIZED as usize || unsafe { !IsIconic(h).as_bool() } {
                unsafe { tell(h) };
            }
        }
        WM_NCDESTROY => {
            let key = h.0 as isize;
            // Taken out first, let go of after (never while the list is held).
            let gone: Vec<(isize, ICoreWebView2Controller, bool)> = VIEWS.with(|v| match v.try_borrow_mut() {
                Ok(mut v) => {
                    let (out, keep): (Vec<_>, Vec<_>) = v.drain(..).partition(|(k, _, _)| *k == key);
                    *v = keep;
                    out
                }
                Err(_) => Vec::new(),
            });
            drop(gone);
            if let Ok(mut v) = HIDDEN_SINCE.lock() {
                v.retain(|(k, _)| *k != key);
            }
            let _ = unsafe { RemoveWindowSubclass(h, Some(proc_), ID) };
        }
        _ => {}
    }
    r
}
