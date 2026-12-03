//! The Mac side of Cat Key's own windows: how high each one sits (over the menu bar with the
//! island, at the Dock's height with the Cat Dock, or down on the desktop with the widgets
//! and the wallpaper), which Spaces it shows on, where your notch is, and Apple's own Dock,
//! which hides itself while the Cat Dock takes its place.
//!
//! Positions here are in points from the top left of the main screen, like the rest of
//! the Mac code; AppKit's own counts up from the bottom, and that's turned around here.

use objc2::rc::autoreleasepool;
use objc2::runtime::{AnyClass, AnyObject, Sel};
use objc2::{msg_send, sel, MainThreadMarker};
use objc2_app_kit::NSScreen;
use objc2_foundation::{NSPoint, NSRect, NSSize};
use serde::Serialize;
use std::process::{Command, Stdio};
use std::sync::Once;
use tauri::WebviewWindow;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGWindowLevelForKey(key: i32) -> i32;
}

/// Window levels (AppKit's, bottom to top).
pub mod level {
    /// Where the desktop picture is drawn: under the icons. The live wallpaper.
    pub fn desktop() -> isize {
        unsafe { super::CGWindowLevelForKey(2) as isize }
    }
    /// Just over the desktop icons and under every app. The widgets.
    pub fn over_icons() -> isize {
        unsafe { super::CGWindowLevelForKey(18) as isize + 1 }
    }
    /// The Dock's own height: over apps and their floating panels, under the menu bar and menus.
    pub const DOCK: isize = 20;
    /// Over the menu bar (24), under its menus (101). The island, in the notch.
    pub const OVER_MENU_BAR: isize = 26;
}

/// Spaces and Mission Control (NSWindowCollectionBehavior).
pub mod behavior {
    pub const ALL_SPACES: usize = 1 << 0;
    pub const STATIONARY: usize = 1 << 4;
    pub const IGNORES_CYCLE: usize = 1 << 6;
    pub const FULL_SCREEN_AUX: usize = 1 << 8;
    /// On every Space, still in Mission Control, out of ⌘` (the desktop's windows).
    pub const DESKTOP: usize = ALL_SPACES | STATIONARY | IGNORES_CYCLE;
    /// The same, and over full-screen apps too (the island and the Cat Dock).
    pub const EVERYWHERE: usize = DESKTOP | FULL_SCREEN_AUX;
}

/// Run something on one of our windows on the main thread (where AppKit wants it), without
/// waiting for it.
fn on_window<F: FnOnce(&AnyObject) + Send + 'static>(w: &WebviewWindow, f: F) {
    let Ok(ns) = w.ns_window() else { return };
    let ns = ns as usize;
    let _ = w.run_on_main_thread(move || {
        let win = ns as *const AnyObject;
        if let Some(win) = unsafe { win.as_ref() } {
            autoreleasepool(|_| f(win));
        }
    });
}

/// Where a window sits among the others, and on which Spaces it shows.
pub fn set_layer(w: &WebviewWindow, level: isize, behavior: usize) {
    free_frames();
    on_window(w, move |win| unsafe {
        let _: () = msg_send![win, setLevel: level];
        let _: () = msg_send![win, setCollectionBehavior: behavior];
    });
}

/// Show a window without making it the one you type in, or bringing Cat Key forward.
pub fn show_quietly(w: &WebviewWindow) {
    on_window(w, |win| unsafe {
        let _: () = msg_send![win, orderFrontRegardless];
    });
}

/// Put a window at x, y (from the top left of the main screen), w × h, all in points.
pub fn set_frame(w: &WebviewWindow, x: f64, y: f64, width: f64, height: f64) {
    free_frames();
    on_window(w, move |win| unsafe {
        let mtm = MainThreadMarker::new_unchecked();
        let Some(main) = NSScreen::screens(mtm).firstObject() else { return };
        let f = main.frame();
        let top = f.origin.y + f.size.height;
        let rect = NSRect::new(NSPoint::new(x, top - y - height), NSSize::new(width, height));
        let _: () = msg_send![win, setFrame: rect, display: true];
    });
}

/// AppKit keeps windows from going under the menu bar, which would push the island below
/// your notch. Cat Key's windows that sit over the menu bar, or down on the desktop, go
/// exactly where they're put; every other window is kept on screen as usual.
fn free_frames() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        extern "C-unwind" fn constrain(this: *mut AnyObject, _cmd: Sel, frame: NSRect, screen: *mut AnyObject) -> NSRect {
            unsafe {
                let Some(me) = this.as_ref() else { return frame };
                let level: isize = msg_send![me, level];
                if !(0..=24).contains(&level) {
                    return frame;
                }
                match AnyClass::get(c"NSWindow") {
                    Some(sup) => msg_send![super(me, sup), constrainFrameRect: frame, toScreen: screen],
                    None => frame,
                }
            }
        }
        let Some(cls) = AnyClass::get(c"TaoWindow") else {
            crate::log("mac windows: no TaoWindow class to adjust");
            return;
        };
        let imp: objc2::runtime::Imp = std::mem::transmute(constrain as extern "C-unwind" fn(*mut AnyObject, Sel, NSRect, *mut AnyObject) -> NSRect);
        let types = c"{CGRect={CGPoint=dd}{CGSize=dd}}@:{CGRect={CGPoint=dd}{CGSize=dd}}@";
        let added = objc2::ffi::class_addMethod(cls as *const AnyClass as *mut AnyClass, sel!(constrainFrameRect:toScreen:), imp, types.as_ptr());
        crate::log(&format!("mac windows: menu bar and desktop windows go where they're put ({})", if added.as_bool() { "ok" } else { "already so" }));
    });
}

/// The notch on the main screen (the one with the menu bar), in points: where it starts
/// from the screen's left edge, how wide and how tall it is. A screen without one gets a
/// notch-sized spot in the middle of its menu bar (`real` false).
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Notch {
    pub x: f64,
    pub w: f64,
    pub h: f64,
    pub real: bool,
    pub screen_w: f64,
    pub screen_h: f64,
}

pub fn notch() -> Option<Notch> {
    crate::win::on_main(|| {
        autoreleasepool(|_| unsafe {
            let mtm = MainThreadMarker::new_unchecked();
            let main = NSScreen::screens(mtm).firstObject()?;
            let f = main.frame();
            let v = main.visibleFrame();
            let bar = ((f.origin.y + f.size.height) - (v.origin.y + v.size.height)).round();
            let has_insets: bool = msg_send![&*main, respondsToSelector: sel!(safeAreaInsets)];
            if has_insets {
                let insets = main.safeAreaInsets();
                if insets.top > 0.0 {
                    let l = main.auxiliaryTopLeftArea();
                    let r = main.auxiliaryTopRightArea();
                    let x = l.origin.x + l.size.width - f.origin.x;
                    let w = r.origin.x - (l.origin.x + l.size.width);
                    if w > 40.0 && w < 600.0 {
                        return Some(Notch { x, w, h: insets.top, real: true, screen_w: f.size.width, screen_h: f.size.height });
                    }
                }
            }
            let h = if bar >= 18.0 && bar <= 60.0 { bar } else { 24.0 };
            let w = 180.0;
            Some(Notch { x: (f.size.width - w) / 2.0, w, h, real: false, screen_w: f.size.width, screen_h: f.size.height })
        })
    })
}

/// The main screen's free area (without the menu bar and Apple's Dock), in points from its
/// top left: x, y, w, h.
pub fn visible_area() -> Option<(f64, f64, f64, f64)> {
    crate::win::on_main(|| {
        autoreleasepool(|_| unsafe {
            let mtm = MainThreadMarker::new_unchecked();
            let main = NSScreen::screens(mtm).firstObject()?;
            let f = main.frame();
            let v = main.visibleFrame();
            let top = f.origin.y + f.size.height;
            Some((v.origin.x - f.origin.x, top - (v.origin.y + v.size.height), v.size.width, v.size.height))
        })
    })
}

// ------------------------------------------------------------------ Apple's Dock

fn defaults(args: &[&str]) -> Option<String> {
    let out = Command::new("/usr/bin/defaults").args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Apple's Dock settings as they were before Cat Key changed them: "autohide" and
/// "autohide-delay" (None: not set).
#[derive(Clone, Debug, Default)]
pub struct DockPrefs {
    pub autohide: Option<String>,
    pub delay: Option<String>,
}

impl DockPrefs {
    pub fn now() -> DockPrefs {
        DockPrefs { autohide: defaults(&["read", "com.apple.dock", "autohide"]), delay: defaults(&["read", "com.apple.dock", "autohide-delay"]) }
    }
    pub fn to_note(&self) -> String {
        format!("autohide={}\ndelay={}\n", self.autohide.clone().unwrap_or_else(|| "-".into()), self.delay.clone().unwrap_or_else(|| "-".into()))
    }
    pub fn from_note(text: &str) -> DockPrefs {
        let get = |k: &str| {
            text.lines()
                .find_map(|l| l.strip_prefix(&format!("{k}=")))
                .map(|v| v.trim().to_string())
                .filter(|v| v != "-" && !v.is_empty())
        };
        DockPrefs { autohide: get("autohide"), delay: get("delay") }
    }
}

fn restart_dock() {
    let _ = Command::new("/usr/bin/killall").arg("Dock").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

/// Hide Apple's Dock: it hides itself, and only comes up after a very long wait at the
/// edge (so pointing at the Cat Dock never brings it up). Its own setting, so it's easy to
/// undo by hand too: System Settings › Desktop & Dock › Automatically hide and show the Dock.
pub fn hide_apple_dock() {
    let _ = defaults(&["write", "com.apple.dock", "autohide", "-bool", "true"]);
    let _ = defaults(&["write", "com.apple.dock", "autohide-delay", "-float", "1000"]);
    restart_dock();
}

/// Apple's Dock back as it was.
pub fn restore_apple_dock(before: &DockPrefs) {
    match before.autohide.as_deref() {
        Some(v) => {
            let on = v == "1" || v.eq_ignore_ascii_case("true");
            let _ = defaults(&["write", "com.apple.dock", "autohide", "-bool", if on { "true" } else { "false" }]);
        }
        None => {
            let _ = defaults(&["delete", "com.apple.dock", "autohide"]);
        }
    }
    match before.delay.as_deref() {
        Some(v) if v.parse::<f64>().map(|d| d < 100.0).unwrap_or(false) => {
            let _ = defaults(&["write", "com.apple.dock", "autohide-delay", "-float", v]);
        }
        _ => {
            let _ = defaults(&["delete", "com.apple.dock", "autohide-delay"]);
        }
    }
    restart_dock();
}

/// The apps kept in Apple's Dock, in its order: (name, path of the .app).
pub fn apple_dock_apps() -> Vec<(String, String)> {
    let Some(xml) = defaults(&["export", "com.apple.dock", "-"]) else { return Vec::new() };
    parse_dock_apps(&xml)
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// The string right after `<key>name</key>` in a piece of a property list.
fn string_after(piece: &str, name: &str) -> Option<String> {
    let k = format!("<key>{name}</key>");
    let at = piece.find(&k)? + k.len();
    let rest = piece[at..].trim_start();
    let rest = rest.strip_prefix("<string>")?;
    let end = rest.find("</string>")?;
    Some(unescape(&rest[..end]))
}

pub(crate) fn parse_dock_apps(xml: &str) -> Vec<(String, String)> {
    let Some(start) = xml.find("<key>persistent-apps</key>") else { return Vec::new() };
    let rest = &xml[start..];
    let Some(open) = rest.find("<array>") else { return Vec::new() };
    // The array ends where its own </array> closes it (tiles hold no arrays of their own, but count anyway).
    let body = &rest[open + 7..];
    let mut depth = 1usize;
    let mut i = 0usize;
    let mut end = body.len();
    while i < body.len() {
        if body[i..].starts_with("<array>") {
            depth += 1;
            i += 7;
        } else if body[i..].starts_with("</array>") {
            depth -= 1;
            if depth == 0 {
                end = i;
                break;
            }
            i += 8;
        } else {
            i += body[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        }
    }
    let list = &body[..end];
    let mut out: Vec<(String, String)> = Vec::new();
    for piece in list.split("<key>tile-data</key>").skip(1) {
        let Some(url) = string_after(piece, "_CFURLString") else { continue };
        let path = percent_decode(url.strip_prefix("file://").unwrap_or(&url)).trim_end_matches('/').to_string();
        if !path.ends_with(".app") {
            continue;
        }
        let name = string_after(piece, "file-label").unwrap_or_else(|| std::path::Path::new(&path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
        if !out.iter().any(|(_, p)| p.eq_ignore_ascii_case(&path)) {
            out.push((name, path));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_the_docks_apps() {
        let xml = r#"<plist><dict>
<key>autohide</key><false/>
<key>persistent-apps</key>
<array>
  <dict><key>GUID</key><integer>1</integer><key>tile-data</key><dict>
    <key>book</key><data>AAAA</data>
    <key>file-data</key><dict><key>_CFURLString</key><string>file:///Applications/Safari.app/</string><key>_CFURLStringType</key><integer>15</integer></dict>
    <key>file-label</key><string>Safari</string>
  </dict><key>tile-type</key><string>file-tile</string></dict>
  <dict><key>tile-data</key><dict>
    <key>file-data</key><dict><key>_CFURLString</key><string>file:///Applications/Visual%20Studio%20Code.app/</string></dict>
    <key>file-label</key><string>Code &amp; more</string>
  </dict></dict>
  <dict><key>tile-data</key><dict><key>file-data</key><dict><key>_CFURLString</key><string>file:///Users/me/Downloads/</string></dict></dict></dict>
</array>
<key>persistent-others</key>
<array><dict><key>tile-data</key><dict><key>file-data</key><dict><key>_CFURLString</key><string>file:///Applications/Other.app/</string></dict></dict></dict></array>
</dict></plist>"#;
        let apps = super::parse_dock_apps(xml);
        assert_eq!(
            apps,
            vec![
                ("Safari".to_string(), "/Applications/Safari.app".to_string()),
                ("Code & more".to_string(), "/Applications/Visual Studio Code.app".to_string())
            ]
        );
    }

    #[test]
    fn dock_prefs_round_trip() {
        let p = super::DockPrefs { autohide: Some("1".into()), delay: None };
        let back = super::DockPrefs::from_note(&p.to_note());
        assert_eq!(back.autohide.as_deref(), Some("1"));
        assert_eq!(back.delay, None);
    }
}
