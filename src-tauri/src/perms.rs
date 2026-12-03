//! The permissions Cat Key works with, each with a light: on, off, or "asks when needed".
//! The essential ones (a Mac's Accessibility and Input Monitoring: the keyboard) make Cat Key
//! work at all; the rest are for one part each (the screen for CatGPT, the microphone for
//! recordings, your folders for Cat Finder). When an essential one is off, the island says so
//! and the app shows it on every page. On a Mac, "Allow" opens the right page of System
//! Settings with a small guide beside it: drag Cat Key into the list.

use serde::Serialize;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

#[derive(Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Perm {
    pub id: &'static str,
    pub name: &'static str,
    /// What it's for, in a line.
    pub what: &'static str,
    /// Cat Key doesn't work without it.
    pub essential: bool,
    /// "on", "off" or "ask" (macOS asks the first time it's needed).
    pub state: &'static str,
    /// It can be taken back from here (macOS forgets Cat Key's switch).
    pub can_revoke: bool,
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::c_void;

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        pub fn CGPreflightListenEventAccess() -> bool;
        pub fn CGPreflightPostEventAccess() -> bool;
        pub fn CGRequestListenEventAccess() -> bool;
    }
    #[link(name = "AVFoundation", kind = "framework")]
    extern "C" {}

    /// The microphone's state for Cat Key: 0 not asked yet, 1 restricted, 2 denied, 3 allowed.
    pub fn mic_status() -> i64 {
        use objc2::runtime::AnyClass;
        use objc2::msg_send;
        use objc2_foundation::NSString;
        let Some(cls) = AnyClass::get(c"AVCaptureDevice") else { return 0 };
        let audio = NSString::from_str("soun");
        unsafe { msg_send![cls, authorizationStatusForMediaType: &*audio] }
    }

    #[allow(dead_code)]
    pub fn _keep(_: *const c_void) {}
}

/// Every permission, with its light.
pub fn list() -> Vec<Perm> {
    #[cfg(target_os = "macos")]
    {
        let ax = crate::win::keyboard_allowed();
        let listen = unsafe { mac::CGPreflightListenEventAccess() };
        let post = unsafe { mac::CGPreflightPostEventAccess() };
        let mic = mac::mic_status();
        vec![
            Perm { id: "accessibility", name: "Accessibility", what: "Your shortcuts and remapped keys work in every app, and Cat Key can move and switch windows.", essential: true, state: if ax && post { "on" } else { "off" }, can_revoke: true },
            Perm { id: "input", name: "Input Monitoring", what: "With Accessibility, some Macs want this too before Cat Key hears every key you press. Allow it if a shortcut doesn't fire.", essential: false, state: if listen { "on" } else { "off" }, can_revoke: true },
            Perm { id: "screen", name: "Screen & System Audio Recording", what: "CatGPT's screenshots and recordings, and window names in the app switcher.", essential: false, state: if crate::cg::can_record() { "on" } else { "off" }, can_revoke: true },
            Perm { id: "mic", name: "Microphone", what: "Your voice in a recording, only when you switch that on.", essential: false, state: match mic { 3 => "on", 0 => "ask", _ => "off" }, can_revoke: true },
            Perm { id: "files", name: "Files & Folders", what: "Cat Finder showing your Desktop, Documents and Downloads. macOS asks the first time you open each.", essential: false, state: "ask", can_revoke: true },
        ]
    }
    #[cfg(windows)]
    {
        vec![
            Perm { id: "admin", name: "Run as administrator", what: "Your shortcuts reach apps that run as administrator too (Task Manager, admin terminals, some games).", essential: false, state: if crate::win::is_elevated() { "on" } else { "off" }, can_revoke: false },
            Perm { id: "mic", name: "Microphone for desktop apps", what: "Your voice in a recording, only when you switch that on.", essential: false, state: if crate::cg::mic_privacy_blocked().is_some() { "off" } else { "on" }, can_revoke: false },
        ]
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    Vec::new()
}

#[tauri::command]
pub fn permissions_list() -> Vec<Perm> {
    list()
}

/// Let one in: macOS's own prompt where there is one, the right page of System Settings, and
/// (for the lists you add apps to) the guide that shows how to drag Cat Key in.
#[tauri::command]
pub fn permission_allow(app: AppHandle, id: String) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let pane = match id.as_str() {
            "accessibility" => {
                let _ = crate::commands::mac_allow("keyboard".into());
                Some(("Privacy_Accessibility", "Accessibility"))
            }
            "input" => {
                crate::win::reset_permissions(&["ListenEvent"]);
                unsafe { mac::CGRequestListenEventAccess() };
                Some(("Privacy_ListenEvent", "Input Monitoring"))
            }
            "screen" => {
                let _ = crate::commands::mac_allow("screen".into());
                Some(("Privacy_ScreenCapture", "Screen & System Audio Recording"))
            }
            "mic" => Some(("Privacy_Microphone", "")),
            "files" => Some(("Privacy_FilesAndFolders", "")),
            _ => return Err("unknown permission".into()),
        };
        if let Some((page, list)) = pane {
            let _ = crate::win::open_url(&format!("x-apple.systempreferences:com.apple.preference.security?{page}"));
            if !list.is_empty() {
                crate::permit::guide(&app, list);
            }
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        let _ = app;
        match id.as_str() {
            "mic" => crate::win::open_url("ms-settings:privacy-microphone"),
            _ => Err("That one is switched in Cat Key's General settings.".into()),
        }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (app, id);
        Ok(())
    }
}

/// Take one back: macOS forgets Cat Key's switch (it asks again next time).
#[tauri::command]
pub fn permission_revoke(id: String) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let service: &[&str] = match id.as_str() {
            "accessibility" => &["Accessibility", "PostEvent"],
            "input" => &["ListenEvent"],
            "screen" => &["ScreenCapture"],
            "mic" => &["Microphone"],
            "files" => &["SystemPolicyDesktopFolder", "SystemPolicyDocumentsFolder", "SystemPolicyDownloadsFolder"],
            _ => return Err("unknown permission".into()),
        };
        crate::win::reset_permissions(service);
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = id;
        Err("Windows keeps that one in its own settings.".into())
    }
}

/// Keep an eye on the essential ones: when one goes off, the island says so (and again every
/// half hour while it stays off), and the app's pages show it.
pub fn watch(app: AppHandle) {
    std::thread::Builder::new()
        .name("catkey-perms".into())
        .spawn(move || {
            std::thread::sleep(Duration::from_secs(8));
            let mut last: Vec<Perm> = Vec::new();
            let mut told = std::time::Instant::now() - Duration::from_secs(3600);
            loop {
                let now = list();
                let missing: Vec<&Perm> = now.iter().filter(|p| p.essential && p.state != "on").collect();
                if now != last {
                    let _ = app.emit("ck://perms", &now);
                    // One just came on: the guide beside System Settings has done its job.
                    if now.iter().any(|p| p.state == "on" && last.iter().any(|o| o.id == p.id && o.state != "on")) {
                        crate::permit::guide_close(app.clone());
                    }
                }
                if !missing.is_empty() && (now != last || told.elapsed() > Duration::from_secs(1800)) {
                    let names: Vec<&str> = missing.iter().map(|p| p.name).collect();
                    crate::island::notice("warn", &format!("Cat Key needs {}: open Cat Key → Permissions", names.join(" and ")));
                    told = std::time::Instant::now();
                }
                last = now;
                std::thread::sleep(Duration::from_secs(20));
            }
        })
        .ok();
}
