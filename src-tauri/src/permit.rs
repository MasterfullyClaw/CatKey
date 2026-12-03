//! A small window that says when the system keeps something from Cat Key (the microphone),
//! with a button straight to the settings page where it's let in.

use crate::shape::SeeThrough;
use tauri::{AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};

const LABEL: &str = "permit";

/// Ask for `kind` ("mic"). From any thread: the window is made on one of its own.
pub fn show(app: &AppHandle, kind: &'static str) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Some(w) = app.get_webview_window(LABEL) {
            let _ = w.eval(&format!("window.__permit && window.__permit('{kind}')"));
            place(&app, &w);
            let _ = w.show();
            let _ = w.set_focus();
            return;
        }
        let b = WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::App(format!("permit.html?k={kind}").into()))
            .title("Cat Key")
            .inner_size(460.0, 280.0)
            .decorations(false)
            .see_through()
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .focused(true)
            .visible(false);
        #[cfg(windows)]
        let b = b.disable_drag_drop_handler();
        #[cfg(target_os = "macos")]
        let b = b.accept_first_mouse(true);
        let w = match b.build() {
            Ok(w) => w,
            Err(e) => {
                crate::log(&format!("permit window: {e}"));
                return;
            }
        };
        #[cfg(target_os = "macos")]
        let _ = w.set_visible_on_all_workspaces(true);
        place(&app, &w);
        // The page shows itself once it has drawn (no white flash).
    });
}

/// Under the top edge of the screen with the pointer, in the middle (below the island).
fn place(app: &AppHandle, w: &tauri::WebviewWindow) {
    let mon = app
        .cursor_position()
        .ok()
        .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    let (Some(m), Ok(size)) = (mon, w.outer_size()) else { return };
    let (mp, ms) = (m.position(), m.size());
    let x = mp.x + (ms.width as i32 - size.width as i32) / 2;
    let y = mp.y + (110.0 * m.scale_factor()).round() as i32;
    let _ = w.set_position(PhysicalPosition::new(x, y));
}

/// The page is drawn: show it.
#[tauri::command]
pub fn permit_ready(app: AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Done with it (a button, or Esc): close it, so it costs nothing while it isn't needed.
#[tauri::command(async)]
pub fn permit_close(app: AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.close();
    }
}
