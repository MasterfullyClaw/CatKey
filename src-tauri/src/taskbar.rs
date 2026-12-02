//! The Cat Taskbar's side of Windows' own taskbar. While the Cat Taskbar takes its place,
//! Windows' taskbar is hidden and the screen's work area is set so windows maximize above
//! the Cat Taskbar (or use the whole screen, when it hides itself). Nothing is changed for
//! good: no Windows setting is touched, so a restart always puts things back. When the Cat
//! Taskbar goes, or Cat Key quits (or crashes), the taskbar comes straight back, and a note
//! in the data folder makes sure the next start brings it back if Cat Key was force-closed.
//!
//! The tray icons live on Windows' taskbar, so the Cat Taskbar's ^ button shows it for a
//! moment: point at it as long as you like, and it goes again once the pointer leaves.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Replacing Windows' taskbar right now.
static ON: AtomicBool = AtomicBool::new(false);
/// Room kept for the Cat Taskbar: its edge and how deep (physical pixels). None: none
/// (it hides itself, so windows get the whole screen).
static ROOM: Mutex<Option<(String, i32)>> = Mutex::new(None);
/// Windows' taskbar is being shown for its tray icons, until then.
static PEEK: Mutex<Option<Instant>> = Mutex::new(None);

fn note() -> std::path::PathBuf {
    crate::app::config_dir().join("taskbar-hidden")
}

/// Take Windows' taskbar's place (`room`: keep that much of the edge free for the Cat
/// Taskbar), or give it back.
pub fn apply(replace: bool, room: Option<(String, i32)>) {
    if !cfg!(windows) {
        return;
    }
    if !replace {
        if ON.load(Ordering::SeqCst) {
            restore();
        }
        return;
    }
    *ROOM.lock().unwrap() = room;
    if !ON.swap(true, Ordering::SeqCst) {
        let _ = std::fs::write(note(), b"Cat Key hid the Windows taskbar; it brings it back when it starts.");
        crate::log("cat taskbar: in the Windows taskbar's place");
    }
    tick();
}

/// Windows' taskbar back, and the work area it wants.
pub fn restore() {
    let was = ON.swap(false, Ordering::SeqCst);
    *PEEK.lock().unwrap() = None;
    #[cfg(windows)]
    unsafe {
        imp::show_tray(true);
        if let Some(mon) = imp::primary_monitor() {
            imp::set_work(imp::windows_work(mon));
        }
    }
    let _ = std::fs::remove_file(note());
    if was {
        crate::log("cat taskbar: the Windows taskbar is back");
    }
}

/// At start: if Cat Key was closed while the taskbar was hidden, bring it back.
pub fn recover() {
    if note().exists() {
        crate::log("cat taskbar: bringing back the taskbar left hidden last time");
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

/// Show Windows' taskbar for a moment, for its tray icons.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn peek() {
    if !replacing() {
        return;
    }
    *PEEK.lock().unwrap() = Some(Instant::now() + Duration::from_secs(5));
    #[cfg(windows)]
    unsafe {
        imp::show_tray(false);
    }
}

/// Keep it so (called a few times a second while replacing): the taskbar stays hidden
/// (Explorer restarting, or Start opening, shows it again), the work area stays right, and
/// a peek ends once the pointer has left the taskbar.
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
        if !peeking && imp::tray_visible() {
            imp::hide_tray();
        }
        if let Some(mon) = imp::primary_monitor() {
            let room = ROOM.lock().unwrap().clone();
            let want = imp::cat_work(mon, room.as_ref().map(|(e, d)| (e.as_str(), *d)));
            if !imp::same(&imp::work_now(), &want) {
                imp::set_work(want);
            }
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

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
    use windows_sys::Win32::UI::Shell::{SHAppBarMessage, ABM_GETSTATE, ABS_AUTOHIDE, APPBARDATA};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetCursorPos, GetWindowRect, IsWindowVisible, ShowWindow, SystemParametersInfoW, SPIF_SENDCHANGE, SPI_GETWORKAREA,
        SPI_SETWORKAREA, SW_HIDE, SW_SHOWNA,
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub unsafe fn tray() -> HWND {
        FindWindowW(wide("Shell_TrayWnd").as_ptr(), std::ptr::null())
    }

    pub unsafe fn tray_visible() -> bool {
        let t = tray();
        !t.is_null() && IsWindowVisible(t) != 0
    }

    pub unsafe fn hide_tray() {
        let t = tray();
        if !t.is_null() {
            ShowWindow(t, SW_HIDE);
        }
    }

    /// `all`: also the taskbars on other screens (they're never hidden, but just in case).
    pub unsafe fn show_tray(_all: bool) {
        let t = tray();
        if !t.is_null() {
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

    pub unsafe fn set_work(r: RECT) {
        let mut r = r;
        SystemParametersInfoW(SPI_SETWORKAREA, 0, &mut r as *mut RECT as *mut _, SPIF_SENDCHANGE);
    }

    /// The work area with room kept for the Cat Taskbar along `room`'s edge (or none).
    pub fn cat_work(mon: RECT, room: Option<(&str, i32)>) -> RECT {
        let mut r = mon;
        match room {
            Some(("left", d)) => r.left += d,
            Some(("right", d)) => r.right -= d,
            Some((_, d)) => r.bottom -= d,
            None => {}
        }
        r
    }

    /// The work area Windows' own taskbar keeps: the screen less the taskbar, on whichever
    /// edge it sits (or the whole screen, when it hides itself).
    pub unsafe fn windows_work(mon: RECT) -> RECT {
        let t = tray();
        let mut ab: APPBARDATA = std::mem::zeroed();
        ab.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
        ab.hWnd = t;
        let state = SHAppBarMessage(ABM_GETSTATE, &mut ab) as u32;
        if t.is_null() || state & ABS_AUTOHIDE != 0 {
            return mon;
        }
        let mut tr: RECT = std::mem::zeroed();
        if GetWindowRect(t, &mut tr) == 0 {
            return mon;
        }
        let mut r = mon;
        let (w, h) = (tr.right - tr.left, tr.bottom - tr.top);
        if w >= h {
            if tr.top <= mon.top + 2 {
                r.top = tr.bottom.max(mon.top);
            } else {
                r.bottom = tr.top.min(mon.bottom);
            }
        } else if tr.left <= mon.left + 2 {
            r.left = tr.right.max(mon.left);
        } else {
            r.right = tr.left.min(mon.right);
        }
        r
    }

    pub fn same(a: &RECT, b: &RECT) -> bool {
        (a.left, a.top, a.right, a.bottom) == (b.left, b.top, b.right, b.bottom)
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
