//! See-through windows (the CatGPT wheel, the Dock, tips, the cat walk…) clip themselves
//! to what they show. On some Windows PCs the graphics driver draws a see-through window's
//! empty parts as a solid box; clipped, nothing around the cat or the wheel can show, and
//! clicks between the petals reach the app underneath. On a Mac there's nothing to do.

use serde::Deserialize;
use tauri::{Manager, Runtime, WebviewWindow, WebviewWindowBuilder};

/// A see-through window. On Windows it draws without a "redirection surface": the page is
/// composed straight onto the screen with its own see-through parts. The older way (the
/// window as a sheet of glass) shows as a solid dark or light box when Windows'
/// transparency effects are off, or on some graphics drivers.
pub trait SeeThrough {
    fn see_through(self) -> Self;
}

impl<'a, R: Runtime, M: Manager<R>> SeeThrough for WebviewWindowBuilder<'a, R, M> {
    fn see_through(self) -> Self {
        let b = self.transparent(true);
        #[cfg(windows)]
        let b = b.no_redirection_bitmap(true);
        b
    }
}

/// A shape in CSS pixels from the window's top-left: a rounded box, or an ellipse when the
/// corner radius is half the smaller side or more.
#[derive(Deserialize, Debug, Clone, Copy)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Shape {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    #[serde(default)]
    r: f64,
}

/// Hide a window, also one shown "quietly" (without taking the focus) straight through
/// Windows: the window library never heard it was shown, so its own hide did nothing.
/// That left the switcher as an invisible ghost over the screen and the recording pill
/// standing after Stop.
pub fn hide<R: Runtime>(w: &WebviewWindow<R>) {
    #[cfg(windows)]
    if let Ok(h) = w.hwnd() {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(h.0 as windows_sys::Win32::Foundation::HWND, windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE);
        }
    }
    let _ = w.hide();
}

/// Clip the calling window to these shapes; none: nothing shows (nothing to show). Off the
/// main thread: the window's own work (and every other window's) carries on meanwhile.
/// `seq` counts up with every shape a page sends: one that arrives after a newer one is
/// already in place is old news, and skipped (they're worked on side by side).
#[tauri::command(async)]
pub fn shape_window(window: WebviewWindow, shapes: Vec<Shape>, seq: Option<u64>) {
    static LAST: std::sync::Mutex<Vec<(String, u64)>> = std::sync::Mutex::new(Vec::new());
    // Held while the shape goes in: one at a time, in order.
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(n) = seq {
        let label = window.label().to_string();
        match last.iter_mut().find(|(l, _)| *l == label) {
            Some(e) if e.1 >= n && n != 0 => return,
            Some(e) => e.1 = n,
            None => last.push((label, n)),
        }
    }
    #[cfg(windows)]
    win::apply(&window, &shapes);
    #[cfg(not(windows))]
    let _ = (window, shapes);
    drop(last);
}

#[cfg(windows)]
mod win {
    use super::Shape;
    use std::sync::Mutex;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE};
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{
        CombineRgn, CreateEllipticRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, ExtCreateRegion, SetWindowRgn, HRGN, RDH_RECTANGLES,
        RGNDATA, RGNDATAHEADER, RGN_OR,
    };

    /// Windows we've already told not to round their corners or draw a border.
    static PLAIN: Mutex<Vec<isize>> = Mutex::new(Vec::new());

    pub fn apply(window: &tauri::WebviewWindow, shapes: &[Shape]) {
        let Ok(h) = window.hwnd() else { return };
        let hwnd = h.0 as HWND;
        let k = window.scale_factor().unwrap_or(1.0);
        unsafe {
            if plain(hwnd) {
                crate::log(&format!("shape: {} cut to {} parts", window.label(), shapes.len()));
            }
            // Square pieces (the rows of an outline: most of them) go in all at once; only the
            // round ones are added one by one. Hundreds of pieces, one at a time, took long
            // enough to hold up the window several times a second.
            let mut rects: Vec<RECT> = Vec::with_capacity(shapes.len());
            let mut round: Vec<(i32, i32, i32, i32, Option<i32>)> = Vec::new();
            for s in shapes {
                if !(s.w > 0.5 && s.h > 0.5) {
                    continue;
                }
                let l = (s.x * k).floor() as i32;
                let t = (s.y * k).floor() as i32;
                let r = ((s.x + s.w) * k).ceil() as i32 + 1;
                let b = ((s.y + s.h) * k).ceil() as i32 + 1;
                if s.r * 2.0 >= s.w.min(s.h) - 0.5 {
                    round.push((l, t, r, b, None));
                } else {
                    let d = (s.r * 2.0 * k).round().max(0.0) as i32;
                    if d < 2 {
                        rects.push(RECT { left: l, top: t, right: r, bottom: b });
                    } else {
                        round.push((l, t, r, b, Some(d)));
                    }
                }
            }
            let all: HRGN = squares(&rects);
            for (l, t, r, b, d) in round {
                let one = match d {
                    None => CreateEllipticRgn(l, t, r, b),
                    Some(d) => CreateRoundRectRgn(l, t, r, b, d, d),
                };
                CombineRgn(all, all, one, RGN_OR);
                DeleteObject(one);
            }
            // Windows owns the region from here on.
            SetWindowRgn(hwnd, all, 1);
        }
    }

    /// One region from many rectangles, made in one go.
    unsafe fn squares(rects: &[RECT]) -> HRGN {
        if rects.is_empty() {
            return CreateRectRgn(0, 0, 0, 0);
        }
        let head = std::mem::size_of::<RGNDATAHEADER>();
        let body = std::mem::size_of_val(rects);
        // RGNDATA is the header followed by the rectangles; u64s keep it aligned.
        let mut buf = vec![0u64; (head + body).div_ceil(8)];
        let bound = rects.iter().fold(rects[0], |a, r| RECT {
            left: a.left.min(r.left),
            top: a.top.min(r.top),
            right: a.right.max(r.right),
            bottom: a.bottom.max(r.bottom),
        });
        let hdr = RGNDATAHEADER { dwSize: head as u32, iType: RDH_RECTANGLES, nCount: rects.len() as u32, nRgnSize: body as u32, rcBound: bound };
        let base = buf.as_mut_ptr() as *mut u8;
        std::ptr::copy_nonoverlapping(&hdr as *const RGNDATAHEADER as *const u8, base, head);
        std::ptr::copy_nonoverlapping(rects.as_ptr() as *const u8, base.add(head), body);
        let r = ExtCreateRegion(std::ptr::null(), (head + body) as u32, base as *const RGNDATA);
        if r.is_null() {
            // Too many for one go on this PC: add them one by one after all.
            let all = CreateRectRgn(0, 0, 0, 0);
            for q in rects {
                let one = CreateRectRgn(q.left, q.top, q.right, q.bottom);
                CombineRgn(all, all, one, RGN_OR);
                DeleteObject(one);
            }
            return all;
        }
        r
    }

    /// Windows 11 rounds the corners of windows and may draw a thin border on them; a
    /// see-through window wants neither. True the first time for a window.
    unsafe fn plain(hwnd: HWND) -> bool {
        let key = hwnd as isize;
        let mut done = PLAIN.lock().unwrap_or_else(|e| e.into_inner());
        if done.contains(&key) {
            return false;
        }
        let corner: u32 = 1; // DWMWCP_DONOTROUND
        let none: u32 = 0xFFFF_FFFE; // DWMWA_COLOR_NONE
        DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE as u32, &corner as *const u32 as *const _, 4);
        DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR as u32, &none as *const u32 as *const _, 4);
        done.push(key);
        true
    }
}
