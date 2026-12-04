//! The Cat Taskbar's side of Windows' own taskbar. While the Cat Taskbar takes its place,
//! Windows' taskbar is set to hide itself and kept out of sight, and the Cat Taskbar is
//! registered with Windows as the bar along that edge (an "app bar"), so Windows itself
//! keeps that strip free: maximized windows line up with the top of the bar, and the cat's
//! ears sit over them. Cat Key never sets the work area itself, so nothing fights over it
//! (that was what made windows jump up and down).
//!
//! When the Cat Taskbar goes, or Cat Key quits (or crashes), the taskbar comes straight back
//! as it was, and a note in the data folder (with whether it hid itself before) makes sure
//! the next start puts it back if Cat Key was force-closed.

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Replacing Windows' taskbar right now.
static ON: AtomicBool = AtomicBool::new(false);
/// Room kept for the Cat Taskbar: its edge and how deep (physical pixels). None: none
/// (it hides itself, so windows get the whole screen).
#[cfg_attr(target_os = "macos", allow(dead_code))]
static ROOM: Mutex<Option<(String, i32)>> = Mutex::new(None);
/// The Cat Taskbar's window (the app bar Windows keeps room for).
#[cfg_attr(target_os = "macos", allow(dead_code))]
static BAR: AtomicIsize = AtomicIsize::new(0);
/// Windows' taskbar is being shown for its tray icons, until then (only when Cat Key's own
/// tray can't run).
static PEEK: Mutex<Option<Instant>> = Mutex::new(None);

fn note() -> std::path::PathBuf {
    crate::app::config_dir().join("taskbar-hidden")
}

/// Take Windows' taskbar's place (`room`: keep that much of the edge free for the Cat
/// Taskbar, whose window is `bar`), or give it back.
pub fn apply(replace: bool, room: Option<(String, i32)>, bar: isize) {
    #[cfg(target_os = "macos")]
    {
        // A Mac keeps no room for anyone's bar: the Cat Dock stays over the windows and tucks
        // itself away when one covers it. Here it's only Apple's Dock that hides, or comes back.
        let _ = (room, bar);
        if replace {
            if !ON.swap(true, Ordering::SeqCst) {
                let before = crate::mac_win::DockPrefs::now();
                let _ = std::fs::write(note(), format!("Cat Key hid Apple's Dock; it brings it back when it starts.\n{}", before.to_note()));
                crate::mac_win::hide_apple_dock();
                crate::log(&format!("cat dock: in the Dock's place; Apple's Dock hides itself (before: autohide {}, delay {})", before.autohide.as_deref().unwrap_or("not set"), before.delay.as_deref().unwrap_or("not set")));
            }
        } else if ON.load(Ordering::SeqCst) {
            restore();
        }
    }
    #[cfg(not(target_os = "macos"))]
    apply_windows(replace, room, bar);
}

#[cfg(not(target_os = "macos"))]
fn apply_windows(replace: bool, room: Option<(String, i32)>, bar: isize) {
    if !cfg!(windows) {
        return;
    }
    if !replace {
        if ON.load(Ordering::SeqCst) {
            restore();
        }
        return;
    }
    // Only a new room (or a new bar window) is worth telling Windows about: each time it's
    // told, every window on the screen hears the work area changed and redraws.
    let mut changed = {
        let mut r = ROOM.lock().unwrap();
        let c = *r != room;
        *r = room;
        c
    };
    if bar != 0 && BAR.swap(bar, Ordering::SeqCst) != bar {
        changed = true;
    }
    if !ON.swap(true, Ordering::SeqCst) {
        changed = true;
        #[cfg(windows)]
        let was = unsafe { imp::autohide_now() };
        #[cfg(not(windows))]
        let was = false;
        let _ = std::fs::write(note(), format!("Cat Key hid the Windows taskbar; it brings it back when it starts.\nautohide={}\n", was as u8));
        crate::log(&format!("cat taskbar: in the Windows taskbar's place (it hid itself before: {was})"));
    }
    #[cfg(windows)]
    unsafe {
        imp::ensure_autohide();
        imp::sync_bar(changed);
    }
    #[cfg(not(windows))]
    let _ = changed;
    crate::systray::start();
    tick();
}

/// Windows' taskbar back as it was.
pub fn restore() {
    let was = ON.swap(false, Ordering::SeqCst);
    *PEEK.lock().unwrap() = None;
    crate::systray::stop();
    let before = std::fs::read_to_string(note()).ok().map(|t| t.contains("autohide=1")).unwrap_or(false);
    #[cfg(windows)]
    unsafe {
        imp::remove_bar();
        imp::set_autohide(before);
        imp::show_trays();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = before;
        let prefs = std::fs::read_to_string(note()).map(|t| crate::mac_win::DockPrefs::from_note(&t)).unwrap_or_default();
        if was || note().exists() {
            crate::mac_win::restore_apple_dock(&prefs);
        }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    let _ = before;
    let _ = std::fs::remove_file(note());
    if was {
        crate::log(if cfg!(target_os = "macos") { "cat dock: Apple's Dock is back" } else { "cat taskbar: the Windows taskbar is back" });
    }
}

/// At start: if Cat Key was closed while the taskbar was hidden, bring it back.
pub fn recover() {
    if note().exists() {
        crate::log(if cfg!(target_os = "macos") { "cat dock: bringing back Apple's Dock, left hidden last time" } else { "cat taskbar: bringing back the taskbar left hidden last time" });
        ON.store(true, Ordering::SeqCst);
        restore();
    }
}

/// From the crash handler: the taskbar back, if it was hidden.
pub fn restore_if_replacing() {
    if replacing() {
        restore();
    }
}

pub fn replacing() -> bool {
    ON.load(Ordering::SeqCst)
}

/// Show Windows' taskbar for a moment, for its tray icons (only when Cat Key's own tray
/// isn't running).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn peek() {
    if !replacing() {
        return;
    }
    *PEEK.lock().unwrap() = Some(Instant::now() + Duration::from_secs(5));
    #[cfg(windows)]
    unsafe {
        imp::show_trays();
    }
}

/// A peek is on: leave Windows' taskbar be.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn peeking() -> bool {
    PEEK.lock().ok().and_then(|p| *p).map(|until| Instant::now() < until).unwrap_or(false)
}

/// Windows' taskbar just came up (seen by the shell thread): out of sight again at once.
#[cfg(windows)]
pub fn shown(hwnd: isize) {
    if replacing() && !peeking() {
        unsafe { imp::hide_one(hwnd as windows_sys::Win32::Foundation::HWND) };
    }
}

/// Keep it so (called a few times a second while replacing): the taskbar stays out of
/// sight (Explorer restarting, or Start opening, shows it again), it keeps hiding itself,
/// the Cat Taskbar's room is still kept, and a peek ends once the pointer has left it.
pub fn tick() {
    if !replacing() {
        return;
    }
    #[cfg(windows)]
    unsafe {
        let mut peeking = false;
        {
            let mut p = PEEK.lock().unwrap();
            if let Some(until) = *p {
                if imp::cursor_in_tray() {
                    let more = Instant::now() + Duration::from_millis(1500);
                    if more > until {
                        *p = Some(more);
                    }
                    peeking = true;
                } else if Instant::now() < until {
                    peeking = true;
                } else {
                    *p = None;
                }
            }
        }
        if imp::explorer_changed() {
            // Explorer started again: it forgot both.
            crate::log("cat taskbar: Explorer restarted, taking the taskbar's place again");
            imp::ensure_autohide();
            imp::sync_bar(true);
            crate::systray::explorer_restarted();
        } else {
            imp::sync_bar(false);
        }
        if !peeking {
            imp::hide_trays();
        }
    }
}

/// The primary screen's rectangle (physical pixels): left, top, right, bottom.
pub fn monitor_rect() -> Option<(i32, i32, i32, i32)> {
    #[cfg(windows)]
    unsafe {
        imp::primary_monitor().map(|r| (r.left, r.top, r.right, r.bottom))
    }
    #[cfg(not(windows))]
    None
}

/// The primary screen's work area right now (physical pixels), for the log and the tests.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn work_rect() -> Option<(i32, i32, i32, i32)> {
    #[cfg(windows)]
    unsafe {
        let r = imp::work_now();
        Some((r.left, r.top, r.right, r.bottom))
    }
    #[cfg(not(windows))]
    None
}

/// Windows' own taskbar window (Explorer's, never Cat Key's tray), as a number; 0: none.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn explorer_tray() -> isize {
    #[cfg(windows)]
    unsafe {
        imp::tray() as isize
    }
    #[cfg(not(windows))]
    0
}

#[cfg(windows)]
mod imp {
    use super::{BAR, ROOM};
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::Mutex;
    use std::time::Instant;
    use windows_sys::core::BOOL;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
    use windows_sys::Win32::UI::Shell::{
        SHAppBarMessage, ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABM_GETSTATE, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, ABM_SETSTATE, ABS_ALWAYSONTOP,
        ABS_AUTOHIDE, APPBARDATA,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, FindWindowExW, GetCursorPos, GetForegroundWindow, GetShellWindow, GetWindowRect, GetWindowThreadProcessId, IsWindow, IsWindowVisible, IsZoomed,
        SetForegroundWindow, SetWindowPos, ShowWindow, ShowWindowAsync, SystemParametersInfoW, SPI_GETWORKAREA, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOOWNERZORDER,
        SWP_NOZORDER, SW_HIDE, SW_SHOWNA, WM_APP,
    };

    /// The app bar Windows keeps room for: our window, its edge and rectangle, and when it
    /// was last set (so a wrong work area is put right now and then, never in a tight loop).
    struct Reg {
        hwnd: isize,
        edge: u32,
        rc: (i32, i32, i32, i32),
        at: Instant,
        tries: u8,
    }
    static REG: Mutex<Option<Reg>> = Mutex::new(None);
    static LAST_TRAY: AtomicIsize = AtomicIsize::new(0);

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Windows' taskbars of `class`, Explorer's only (Cat Key's own tray window shares the
    /// main one's class name, so tray icons come to it).
    unsafe fn all_of(class: &str) -> Vec<HWND> {
        let me = std::process::id();
        let c = wide(class);
        let mut out = Vec::new();
        let mut after: HWND = std::ptr::null_mut();
        for _ in 0..16 {
            let h = FindWindowExW(std::ptr::null_mut(), after, c.as_ptr(), std::ptr::null());
            if h.is_null() {
                break;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, &mut pid);
            if pid != me {
                out.push(h);
            }
            after = h;
        }
        out
    }

    pub unsafe fn tray() -> HWND {
        all_of("Shell_TrayWnd").into_iter().next().unwrap_or(std::ptr::null_mut())
    }

    unsafe fn trays() -> Vec<HWND> {
        let mut v = all_of("Shell_TrayWnd");
        v.extend(all_of("Shell_SecondaryTrayWnd"));
        v
    }

    /// Explorer's taskbar is a new window since we last looked (Explorer restarted).
    pub unsafe fn explorer_changed() -> bool {
        let t = tray() as isize;
        let before = LAST_TRAY.swap(t, Ordering::SeqCst);
        before != 0 && t != 0 && before != t
    }

    unsafe fn abd(hwnd: HWND) -> APPBARDATA {
        let mut a: APPBARDATA = std::mem::zeroed();
        a.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
        a.hWnd = hwnd;
        a
    }

    pub unsafe fn autohide_now() -> bool {
        let t = tray();
        if t.is_null() {
            return false;
        }
        let mut a = abd(t);
        SHAppBarMessage(ABM_GETSTATE, &mut a) as u32 & ABS_AUTOHIDE != 0
    }

    /// Windows' taskbar hides itself (so it keeps no room): only sent when it has to change,
    /// as it makes Explorer show the taskbar for a moment.
    pub unsafe fn ensure_autohide() {
        let t = tray();
        LAST_TRAY.store(t as isize, Ordering::SeqCst);
        if t.is_null() || autohide_now() {
            return;
        }
        let mut a = abd(t);
        a.lParam = ABS_AUTOHIDE as isize;
        SHAppBarMessage(ABM_SETSTATE, &mut a);
    }

    pub unsafe fn set_autohide(on: bool) {
        let t = tray();
        if t.is_null() || autohide_now() == on {
            return;
        }
        let mut a = abd(t);
        a.lParam = if on { ABS_AUTOHIDE } else { ABS_ALWAYSONTOP } as isize;
        SHAppBarMessage(ABM_SETSTATE, &mut a);
    }

    pub unsafe fn hide_one(h: HWND) {
        if !h.is_null() && IsWindowVisible(h) != 0 {
            // Explorer keeps a focused taskbar up: give the focus to the desktop first.
            if GetForegroundWindow() == h {
                let desk = GetShellWindow();
                if !desk.is_null() {
                    SetForegroundWindow(desk);
                }
            }
            ShowWindowAsync(h, SW_HIDE);
        }
    }

    pub unsafe fn hide_trays() {
        for t in trays() {
            hide_one(t);
        }
    }

    pub unsafe fn show_trays() {
        for t in trays() {
            ShowWindow(t, SW_SHOWNA);
        }
    }

    pub unsafe fn cursor_in_tray() -> bool {
        let t = tray();
        if t.is_null() {
            return false;
        }
        let mut r: RECT = std::mem::zeroed();
        let mut p = POINT { x: 0, y: 0 };
        GetWindowRect(t, &mut r) != 0 && GetCursorPos(&mut p) != 0 && p.x >= r.left && p.x < r.right && p.y >= r.top - 8 && p.y < r.bottom
    }

    pub unsafe fn primary_monitor() -> Option<RECT> {
        let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        (GetMonitorInfoW(mon, &mut mi) != 0).then_some(mi.rcMonitor)
    }

    pub unsafe fn work_now() -> RECT {
        let mut r: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut RECT as *mut _, 0);
        r
    }

    /// The strip along `edge` of the screen, `depth` deep.
    fn strip(mon: RECT, edge: u32, depth: i32) -> RECT {
        let mut r = mon;
        match edge {
            ABE_LEFT => r.right = r.left + depth,
            ABE_RIGHT => r.left = r.right - depth,
            _ => r.top = r.bottom - depth,
        }
        r
    }

    /// Tell Windows to keep the Cat Taskbar's strip free (or stop, when it hides itself).
    /// `force`: say it again even if nothing changed (Explorer restarted).
    pub unsafe fn sync_bar(force: bool) {
        let bar = BAR.load(Ordering::SeqCst) as HWND;
        let room = ROOM.lock().unwrap().clone();
        let Some((edge_name, depth)) = room.filter(|_| !bar.is_null() && IsWindow(bar) != 0) else {
            remove_bar();
            return;
        };
        let Some(mon) = primary_monitor() else { return };
        let edge = match edge_name.as_str() {
            "left" => ABE_LEFT,
            "right" => ABE_RIGHT,
            _ => ABE_BOTTOM,
        };
        let want = strip(mon, edge, depth);
        let key = (want.left, want.top, want.right, want.bottom);
        let mut reg = REG.lock().unwrap();
        // The room is there when the work area stops at the strip: then there's nothing to do.
        let work = work_now();
        let kept = match edge {
            ABE_LEFT => work.left == want.right,
            ABE_RIGHT => work.right == want.left,
            _ => work.bottom == want.top,
        };
        let mut tries = 0u8;
        if let Some(r) = reg.as_mut() {
            let same = r.hwnd == bar as isize && r.edge == edge && r.rc == key;
            if same && !force && kept {
                // Kept: now and then, make sure no maximized app is still under the bar.
                r.tries = 0;
                if r.at.elapsed().as_millis() >= 1500 {
                    r.at = Instant::now();
                    drop(reg);
                    fit_maximized(mon, edge, want);
                }
                return;
            }
            // Lost (something reset the work area): ask again, a few seconds apart, and every
            // fourth time start over (register again), for as long as it takes. Never give up:
            // a maximized app going under the bar is exactly what this is for.
            // Asking nudges Explorer, so when it keeps losing it (Explorer busy or starting
            // over), ask less often: every 4 s at first, then 15 s, then once a minute.
            let gap = match r.tries {
                0..=7 => 4,
                8..=15 => 15,
                _ => 60,
            };
            if same && !force && r.at.elapsed().as_secs() < gap {
                return;
            }
            if same && !force {
                tries = r.tries.saturating_add(1);
            }
            if r.hwnd != bar as isize || (tries > 0 && tries % 4 == 0) {
                let mut a = abd(r.hwnd as HWND);
                SHAppBarMessage(ABM_REMOVE, &mut a);
                *reg = None;
                if tries > 0 {
                    crate::log(&format!("cat taskbar: the room was lost ({tries} times now); registering again"));
                }
            }
        }
        let mut a = abd(bar);
        if reg.is_none() {
            a.uCallbackMessage = WM_APP + 0x3C1;
            if SHAppBarMessage(ABM_NEW, &mut a) == 0 {
                // Already one (Explorer kept it): carry on and set its place.
            }
        }
        a.uEdge = edge;
        a.rc = want;
        SHAppBarMessage(ABM_QUERYPOS, &mut a);
        // Whatever else sits on that edge, keep our depth from where we may go.
        match edge {
            ABE_LEFT => a.rc.right = a.rc.left + depth,
            ABE_RIGHT => a.rc.left = a.rc.right - depth,
            _ => a.rc.top = a.rc.bottom - depth,
        }
        SHAppBarMessage(ABM_SETPOS, &mut a);
        *reg = Some(Reg { hwnd: bar as isize, edge, rc: key, at: Instant::now(), tries });
        drop(reg);
        let w = work_now();
        crate::log(&format!(
            "cat taskbar: room kept on the {edge_name} ({depth}px); work area now {},{} to {},{} on a {}x{} screen",
            w.left,
            w.top,
            w.right,
            w.bottom,
            mon.right - mon.left,
            mon.bottom - mon.top
        ));
    }

    /// Maximized apps on the main screen that still reach under the bar (they kept their old
    /// size when the room came back, or drew themselves full height): shrink them to the
    /// work area. Not full-screen ones (games, videos): those aren't maximized. An app that
    /// keeps growing back is left alone after a few tries.
    unsafe fn fit_maximized(mon: RECT, edge: u32, want: RECT) {
        use std::collections::HashMap;
        static TRIED: Mutex<Option<HashMap<isize, (u8, Instant)>>> = Mutex::new(None);
        unsafe extern "system" fn each(h: HWND, lp: LPARAM) -> BOOL {
            let list = &mut *(lp as *mut Vec<HWND>);
            if IsWindowVisible(h) != 0 && IsZoomed(h) != 0 {
                list.push(h);
            }
            1
        }
        let mut list: Vec<HWND> = Vec::new();
        EnumWindows(Some(each), &mut list as *mut _ as LPARAM);
        if list.is_empty() {
            return;
        }
        let own = GetCurrentProcessId();
        let work = work_now();
        let mut tried = TRIED.lock().unwrap();
        let tried = tried.get_or_insert_with(HashMap::new);
        tried.retain(|_, (_, at)| at.elapsed().as_secs() < 120);
        for h in list {
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, &mut pid);
            if pid == own {
                continue;
            }
            let mut r: RECT = std::mem::zeroed();
            if GetWindowRect(h, &mut r) == 0 {
                continue;
            }
            // On the main screen?
            let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
            if cx < mon.left || cx >= mon.right || cy < mon.top || cy >= mon.bottom {
                continue;
            }
            // How far its frame hangs over the screen's edges when maximized (0 for apps
            // that draw their own frame, a few pixels for normal ones).
            let hang = (work.left - r.left).max(work.top - r.top).max(0);
            let under = match edge {
                ABE_LEFT => r.left + hang < want.right - 2,
                ABE_RIGHT => r.right - hang > want.left + 2,
                _ => r.bottom - hang > want.top + 2,
            };
            if !under {
                continue;
            }
            let entry = tried.entry(h as isize).or_insert((0, Instant::now()));
            if entry.0 >= 3 {
                continue;
            }
            entry.0 += 1;
            entry.1 = Instant::now();
            let (x, y, x2, y2) = match edge {
                ABE_LEFT => (work.left - hang, r.top, r.right, r.bottom),
                ABE_RIGHT => (r.left, r.top, work.right + hang, r.bottom),
                _ => (r.left, r.top, r.right, work.bottom + hang),
            };
            SetWindowPos(h, std::ptr::null_mut(), x, y, x2 - x, y2 - y, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS);
            let exe = crate::win::process_path(pid).map(|p| crate::win::file_name_lower(&p)).unwrap_or_default();
            crate::log(&format!("cat taskbar: {exe} was maximized under the bar; fitted it to the room above"));
        }
    }

    pub unsafe fn remove_bar() {
        if let Some(r) = REG.lock().unwrap().take() {
            let mut a = abd(r.hwnd as HWND);
            SHAppBarMessage(ABM_REMOVE, &mut a);
        }
    }
}

/// Press keys together and let go (Windows: virtual-key codes), e.g. Win+A.
#[cfg(windows)]
pub fn chord(vks: &[u16]) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP};
    let key = |vk: u16, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: crate::hook::MARK } },
    };
    let mut seq: Vec<INPUT> = vks.iter().map(|&v| key(v, false)).collect();
    seq.extend(vks.iter().rev().map(|&v| key(v, true)));
    unsafe {
        SendInput(seq.len() as u32, seq.as_ptr(), std::mem::size_of::<INPUT>() as i32);
    }
}

/// What the Cat Taskbar shows on its right: the network ("wifi", "wired" or "none") and the
/// battery (percent, charging), when there is one.
#[derive(serde::Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct SysStatus {
    pub net: String,
    pub battery: Option<u8>,
    pub charging: bool,
}

pub fn status() -> SysStatus {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        let mut out = SysStatus { net: net_kind(), ..Default::default() };
        let mut p: SYSTEM_POWER_STATUS = std::mem::zeroed();
        if GetSystemPowerStatus(&mut p) != 0 && p.BatteryFlag & 128 == 0 && p.BatteryLifePercent <= 100 {
            out.battery = Some(p.BatteryLifePercent);
            out.charging = p.ACLineStatus == 1;
        }
        out
    }
    #[cfg(not(windows))]
    SysStatus { net: "wifi".into(), ..Default::default() }
}

/// Wi-Fi or a cable, from the adapter that's up and has a way out (a gateway); "none" when
/// Windows says there's no internet.
#[cfg(windows)]
unsafe fn net_kind() -> String {
    use windows_sys::Win32::NetworkManagement::IpHelper::{GetAdaptersAddresses, GetNetworkConnectivityHint, GAA_FLAG_INCLUDE_GATEWAYS, IP_ADAPTER_ADDRESSES_LH};
    use windows_sys::Win32::Networking::WinSock::{NetworkConnectivityLevelHintInternetAccess, NetworkConnectivityLevelHintConstrainedInternetAccess, AF_UNSPEC, NL_NETWORK_CONNECTIVITY_HINT};
    let mut hint: NL_NETWORK_CONNECTIVITY_HINT = std::mem::zeroed();
    if GetNetworkConnectivityHint(&mut hint) == 0 {
        let l = hint.ConnectivityLevel;
        if l != NetworkConnectivityLevelHintInternetAccess && l != NetworkConnectivityLevelHintConstrainedInternetAccess {
            return "none".into();
        }
    }
    let mut size: u32 = 16 * 1024;
    let mut buf: Vec<u64> = vec![0; size as usize / 8];
    let mut rc = GetAdaptersAddresses(AF_UNSPEC as u32, GAA_FLAG_INCLUDE_GATEWAYS, std::ptr::null(), buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH, &mut size);
    if rc == 111 {
        buf = vec![0; size as usize / 8 + 1];
        rc = GetAdaptersAddresses(AF_UNSPEC as u32, GAA_FLAG_INCLUDE_GATEWAYS, std::ptr::null(), buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH, &mut size);
    }
    if rc != 0 {
        return "wifi".into();
    }
    let mut a = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    let mut wired = false;
    while !a.is_null() {
        let ad = &*a;
        if ad.OperStatus == 1 && !ad.FirstGatewayAddress.is_null() {
            if ad.IfType == 71 {
                return "wifi".into();
            }
            wired = true;
        }
        a = ad.Next;
    }
    if wired { "wired" } else { "wifi" }.into()
}
