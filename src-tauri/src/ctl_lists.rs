//! The island's control centre, the parts with a list behind them: where the sound plays
//! (and which microphone listens), the microphone's level, Wi-Fi networks to join, and
//! Bluetooth devices. Windows and Mac each in their own way; what one can't do, the page
//! sends to the system's own settings.

use serde::Serialize;

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct AudioDev {
    /// What the system calls it underneath (to switch to it).
    pub id: String,
    /// "HyperX Cloud III", "LG ULTRAGEAR"…
    pub name: String,
    /// What kind, or what it's on: "Headphones", "NVIDIA High Definition Audio", "USB"…
    pub sub: String,
    /// The one in use now.
    pub on: bool,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct WifiNet {
    pub ssid: String,
    /// 0–100.
    pub signal: u32,
    pub secure: bool,
    pub connected: bool,
    /// Joined before (Windows remembers it, so it joins in one click).
    pub known: bool,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct WifiList {
    pub nets: Vec<WifiNet>,
    /// Why there's no list, in a line, when there isn't one.
    pub problem: Option<String>,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct BtDev {
    pub name: String,
    pub connected: bool,
    /// "audio", "keyboard", "mouse", "phone", "computer" or "other".
    pub kind: String,
}

/// "Headphones (HyperX Cloud III)" → ("HyperX Cloud III", "Headphones");
/// "LG ULTRAGEAR (NVIDIA High Definition Audio)" → ("LG ULTRAGEAR", "NVIDIA High Definition Audio").
#[cfg_attr(not(windows), allow(dead_code))]
fn split_name(full: &str) -> (String, String) {
    let full = full.trim();
    if let Some(a) = full.find(" (") {
        if full.ends_with(')') {
            let head = full[..a].trim();
            let inner = full[a + 2..full.len() - 1].trim();
            const PLAIN: &[&str] = &[
                "speakers", "headphones", "headset", "headset earphone", "earphones", "microphone", "headset microphone", "microphone array",
                "line", "line in", "line out", "digital output", "realtek digital output", "stereo mix", "external microphone", "digital audio (s/pdif)",
            ];
            if PLAIN.contains(&head.to_lowercase().as_str()) {
                return (inner.to_string(), head.to_string());
            }
            return (head.to_string(), inner.to_string());
        }
    }
    (full.to_string(), String::new())
}

// ------------------------------------------------------------------ sound: outputs and microphones

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ffi::c_void;
    use windows::core::{Interface, IUnknown, GUID, HRESULT, PCWSTR, PWSTR};
    use windows::Win32::Media::Audio::{eCapture, eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ};

    unsafe fn take(p: PWSTR) -> String {
        let s = unsafe { p.to_string() }.unwrap_or_default();
        unsafe { CoTaskMemFree(Some(p.0 as *const c_void)) };
        s
    }

    unsafe fn friendly(store: &windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore) -> String {
        use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
        use windows::Win32::System::Com::StructuredStorage::PropVariantClear;
        use windows::Win32::System::Variant::VT_LPWSTR;
        let Ok(mut v) = (unsafe { store.GetValue(&PKEY_Device_FriendlyName) }) else { return String::new() };
        let mut out = String::new();
        {
            let raw = unsafe { &v.Anonymous.Anonymous };
            if raw.vt == VT_LPWSTR {
                let p = unsafe { raw.Anonymous.pwszVal.0 };
                if !p.is_null() {
                    let mut n = 0usize;
                    while unsafe { *p.add(n) } != 0 && n < 512 {
                        n += 1;
                    }
                    out = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n) });
                }
            }
        }
        let _ = unsafe { PropVariantClear(&mut v) };
        out
    }

    pub fn audio(input: bool) -> Vec<AudioDev> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return Vec::new() };
            let flow = if input { eCapture } else { eRender };
            let now = en.GetDefaultAudioEndpoint(flow, eConsole).ok().and_then(|d| d.GetId().ok()).map(|p| take(p)).unwrap_or_default();
            let Ok(all) = en.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) else { return Vec::new() };
            let mut out = Vec::new();
            for i in 0..all.GetCount().unwrap_or(0) {
                let Ok(d) = all.Item(i) else { continue };
                let Ok(id) = d.GetId() else { continue };
                let id = take(id);
                let full = d.OpenPropertyStore(STGM_READ).ok().map(|s| friendly(&s)).unwrap_or_default();
                let (name, sub) = split_name(&full);
                out.push(AudioDev { on: id == now, id, name, sub });
            }
            out
        }
    }

    /// Make it the one every app plays to (or records from): the same as picking it in
    /// Windows' own sound settings (for everything, calls included).
    pub fn audio_use(id: &str) -> Result<(), String> {
        // Windows' own sound settings do this through its policy config (not in the SDK).
        const CLSID_POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
        const IID_POLICY: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
        type SetDefault = unsafe extern "system" fn(*mut c_void, PCWSTR, i32) -> HRESULT;
        type Release = unsafe extern "system" fn(*mut c_void) -> u32;
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let unk: IUnknown = CoCreateInstance(&CLSID_POLICY, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
            let mut p: *mut c_void = std::ptr::null_mut();
            if unk.query(&IID_POLICY, &mut p).is_err() || p.is_null() {
                return Err("Windows wouldn't switch it.".into());
            }
            let vt = *(p as *const *const usize);
            let set: SetDefault = std::mem::transmute(*vt.add(13));
            let w: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
            let mut ok = true;
            for role in 0..3 {
                ok &= set(p, PCWSTR(w.as_ptr()), role).is_ok();
            }
            let release: Release = std::mem::transmute(*vt.add(2));
            release(p);
            let _ = unk.as_raw();
            if ok { Ok(()) } else { Err("Windows wouldn't switch it.".into()) }
        }
    }

    /// The microphone in use: its level and whether it's muted (after setting them).
    pub fn mic(set: Option<u32>, mute: Option<bool>) -> (Option<u32>, bool) {
        use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return (None, false) };
            let Ok(dev) = en.GetDefaultAudioEndpoint(eCapture, eConsole) else { return (None, false) };
            let Ok(ep) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) else { return (None, false) };
            if let Some(v) = set {
                let _ = ep.SetMasterVolumeLevelScalar((v.min(100) as f32) / 100.0, std::ptr::null());
            }
            if let Some(m) = mute {
                let _ = ep.SetMute(m, std::ptr::null());
            }
            let v = ep.GetMasterVolumeLevelScalar().ok().map(|f| (f * 100.0).round() as u32);
            let m = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            (v, m)
        }
    }

    // -------------------------------------------------------------- Wi-Fi

    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::NetworkManagement::WiFi::*;

    struct Wlan(HANDLE, GUID);
    impl Drop for Wlan {
        fn drop(&mut self) {
            unsafe { WlanCloseHandle(self.0, None) };
        }
    }
    fn wlan() -> Result<Wlan, String> {
        unsafe {
            let mut ver = 0u32;
            let mut h = HANDLE::default();
            if WlanOpenHandle(2, None, &mut ver, &mut h) != 0 {
                return Err("No Wi-Fi on this computer.".into());
            }
            let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
            let r = WlanEnumInterfaces(h, None, &mut list);
            if r != 0 || list.is_null() || (*list).dwNumberOfItems == 0 {
                if !list.is_null() {
                    WlanFreeMemory(list as *const c_void);
                }
                WlanCloseHandle(h, None);
                return Err("No Wi-Fi on this computer.".into());
            }
            let guid = (*list).InterfaceInfo[0].InterfaceGuid;
            WlanFreeMemory(list as *const c_void);
            Ok(Wlan(h, guid))
        }
    }

    pub fn wifi(scan: bool) -> WifiList {
        let w = match wlan() {
            Ok(w) => w,
            Err(e) => return WifiList { nets: Vec::new(), problem: Some(e) },
        };
        unsafe {
            if scan {
                WlanScan(w.0, &w.1, None, None, None);
            }
            let mut nl: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
            let r = WlanGetAvailableNetworkList(w.0, &w.1, 0, None, &mut nl);
            if r != 0 || nl.is_null() {
                let why = if r == 5 {
                    "Windows shows the networks to apps only while Location is on (Settings › Privacy & security › Location)."
                } else {
                    "Windows didn't give the list of networks."
                };
                return WifiList { nets: Vec::new(), problem: Some(why.into()) };
            }
            let n = (*nl).dwNumberOfItems as usize;
            let all = std::slice::from_raw_parts((*nl).Network.as_ptr(), n);
            let mut nets: Vec<WifiNet> = Vec::new();
            for a in all {
                let len = (a.dot11Ssid.uSSIDLength as usize).min(32);
                let ssid = String::from_utf8_lossy(&a.dot11Ssid.ucSSID[..len]).trim().to_string();
                if ssid.is_empty() {
                    continue;
                }
                let net = WifiNet {
                    ssid,
                    signal: a.wlanSignalQuality.min(100),
                    secure: a.bSecurityEnabled.as_bool(),
                    connected: a.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
                    known: a.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0,
                };
                if let Some(old) = nets.iter_mut().find(|x| x.ssid == net.ssid) {
                    old.connected |= net.connected;
                    old.known |= net.known;
                    old.signal = old.signal.max(net.signal);
                } else {
                    nets.push(net);
                }
            }
            WlanFreeMemory(nl as *const c_void);
            nets.sort_by(|a, b| b.connected.cmp(&a.connected).then(b.known.cmp(&a.known)).then(b.signal.cmp(&a.signal)));
            nets.truncate(14);
            WifiList { nets, problem: None }
        }
    }

    /// Join a network Windows knows (in one click), or leave the one you're on.
    pub fn wifi_join(ssid: &str, join: bool) -> Result<bool, String> {
        let w = wlan()?;
        unsafe {
            if !join {
                return if WlanDisconnect(w.0, &w.1, None) == 0 { Ok(true) } else { Err("Windows wouldn't disconnect.".into()) };
            }
            // The saved profile for that network (its name is usually the network's name).
            let mut nl: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
            let mut profile: Option<Vec<u16>> = None;
            if WlanGetAvailableNetworkList(w.0, &w.1, 0, None, &mut nl) == 0 && !nl.is_null() {
                let all = std::slice::from_raw_parts((*nl).Network.as_ptr(), (*nl).dwNumberOfItems as usize);
                for a in all {
                    let len = (a.dot11Ssid.uSSIDLength as usize).min(32);
                    if String::from_utf8_lossy(&a.dot11Ssid.ucSSID[..len]).trim() == ssid && a.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0 {
                        let end = a.strProfileName.iter().position(|&c| c == 0).unwrap_or(a.strProfileName.len());
                        profile = Some(a.strProfileName[..end].iter().copied().chain(Some(0)).collect());
                        break;
                    }
                }
                WlanFreeMemory(nl as *const c_void);
            }
            // New to Windows: it asks for the password itself, in its own network list.
            let Some(p) = profile else { return Ok(false) };
            let params = WLAN_CONNECTION_PARAMETERS {
                wlanConnectionMode: wlan_connection_mode_profile,
                strProfile: PCWSTR(p.as_ptr()),
                pDot11Ssid: std::ptr::null_mut(),
                pDesiredBssidList: std::ptr::null_mut(),
                dot11BssType: dot11_BSS_type_any,
                dwFlags: 0,
            };
            if WlanConnect(w.0, &w.1, &params, None) == 0 { Ok(true) } else { Err("Windows couldn't join it.".into()) }
        }
    }

    // -------------------------------------------------------------- Bluetooth

    pub fn bluetooth() -> Vec<BtDev> {
        use windows::Win32::Devices::Bluetooth::*;
        unsafe {
            let params = BLUETOOTH_DEVICE_SEARCH_PARAMS {
                dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
                fReturnAuthenticated: true.into(),
                fReturnRemembered: true.into(),
                fReturnUnknown: false.into(),
                fReturnConnected: true.into(),
                fIssueInquiry: false.into(),
                cTimeoutMultiplier: 0,
                hRadio: HANDLE::default(),
            };
            let fresh = || BLUETOOTH_DEVICE_INFO { dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32, ..Default::default() };
            let mut info = fresh();
            let Ok(find) = BluetoothFindFirstDevice(&params, &mut info) else { return Vec::new() };
            let mut out: Vec<BtDev> = Vec::new();
            loop {
                let end = info.szName.iter().position(|&c| c == 0).unwrap_or(info.szName.len());
                let name = String::from_utf16_lossy(&info.szName[..end]).trim().to_string();
                if !name.is_empty() && !out.iter().any(|d| d.name == name) {
                    let major = (info.ulClassofDevice >> 8) & 0x1F;
                    let minor = (info.ulClassofDevice >> 2) & 0x3F;
                    let kind = match major {
                        0x04 => "audio",
                        0x02 => "phone",
                        0x01 => "computer",
                        0x05 if minor & 0x10 != 0 => "keyboard",
                        0x05 if minor & 0x20 != 0 => "mouse",
                        0x05 => "keyboard",
                        _ => "other",
                    };
                    out.push(BtDev { name, connected: info.fConnected.as_bool(), kind: kind.into() });
                }
                info = fresh();
                if BluetoothFindNextDevice(find, &mut info).is_err() {
                    break;
                }
            }
            let _ = BluetoothFindDeviceClose(find);
            out.sort_by(|a, b| b.connected.cmp(&a.connected).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
            out
        }
    }
}

// ------------------------------------------------------------------ the Mac

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use std::ffi::c_void;
    use std::process::{Command, Stdio};

    #[repr(C)]
    struct Addr {
        selector: u32,
        scope: u32,
        element: u32,
    }
    #[link(name = "CoreAudio", kind = "framework")]
    unsafe extern "C" {
        fn AudioObjectGetPropertyDataSize(id: u32, addr: *const Addr, qsize: u32, qdata: *const c_void, size: *mut u32) -> i32;
        fn AudioObjectGetPropertyData(id: u32, addr: *const Addr, qsize: u32, qdata: *const c_void, size: *mut u32, data: *mut c_void) -> i32;
        fn AudioObjectSetPropertyData(id: u32, addr: *const Addr, qsize: u32, qdata: *const c_void, size: u32, data: *const c_void) -> i32;
    }
    const fn cc(s: &[u8; 4]) -> u32 {
        u32::from_be_bytes(*s)
    }
    const SYSTEM: u32 = 1;
    const GLOBAL: u32 = cc(b"glob");
    const OUTPUT: u32 = cc(b"outp");
    const INPUT: u32 = cc(b"inpt");

    fn get_u32(id: u32, sel: u32, scope: u32) -> Option<u32> {
        let a = Addr { selector: sel, scope, element: 0 };
        let mut v = 0u32;
        let mut size = 4u32;
        (unsafe { AudioObjectGetPropertyData(id, &a, 0, std::ptr::null(), &mut size, &mut v as *mut u32 as *mut c_void) } == 0).then_some(v)
    }
    fn devices() -> Vec<u32> {
        let a = Addr { selector: cc(b"dev#"), scope: GLOBAL, element: 0 };
        let mut size = 0u32;
        unsafe {
            if AudioObjectGetPropertyDataSize(SYSTEM, &a, 0, std::ptr::null(), &mut size) != 0 {
                return Vec::new();
            }
            let mut ids = vec![0u32; size as usize / 4];
            if AudioObjectGetPropertyData(SYSTEM, &a, 0, std::ptr::null(), &mut size, ids.as_mut_ptr() as *mut c_void) != 0 {
                return Vec::new();
            }
            ids.truncate(size as usize / 4);
            ids
        }
    }
    fn has_streams(id: u32, scope: u32) -> bool {
        let a = Addr { selector: cc(b"stm#"), scope, element: 0 };
        let mut size = 0u32;
        (unsafe { AudioObjectGetPropertyDataSize(id, &a, 0, std::ptr::null(), &mut size) } == 0) && size > 0
    }
    fn name(id: u32) -> String {
        use core_foundation::base::TCFType;
        use core_foundation::string::{CFString, CFStringRef};
        let a = Addr { selector: cc(b"lnam"), scope: GLOBAL, element: 0 };
        let mut s: CFStringRef = std::ptr::null();
        let mut size = std::mem::size_of::<CFStringRef>() as u32;
        unsafe {
            if AudioObjectGetPropertyData(id, &a, 0, std::ptr::null(), &mut size, &mut s as *mut CFStringRef as *mut c_void) != 0 || s.is_null() {
                return String::new();
            }
            CFString::wrap_under_create_rule(s).to_string()
        }
    }
    fn transport(id: u32) -> &'static str {
        match get_u32(id, cc(b"tran"), GLOBAL).unwrap_or(0).to_be_bytes().as_slice() {
            b"bltn" => "Built-in",
            b"usb " => "USB",
            b"blue" | b"blea" => "Bluetooth",
            b"hdmi" => "HDMI",
            b"dprt" => "DisplayPort",
            b"airp" => "AirPlay",
            b"thun" => "Thunderbolt",
            b"virt" => "Virtual",
            b"grup" => "Aggregate",
            _ => "",
        }
    }

    pub fn audio(input: bool) -> Vec<AudioDev> {
        let scope = if input { INPUT } else { OUTPUT };
        let now = get_u32(SYSTEM, if input { cc(b"dIn ") } else { cc(b"dOut") }, GLOBAL).unwrap_or(0);
        devices()
            .into_iter()
            .filter(|&d| has_streams(d, scope))
            .map(|d| AudioDev { id: d.to_string(), name: name(d), sub: transport(d).into(), on: d == now })
            .filter(|d| !d.name.is_empty())
            .collect()
    }

    pub fn audio_use(id: &str, input: bool) -> Result<(), String> {
        let d: u32 = id.parse().map_err(|_| "Unknown device.".to_string())?;
        let mut sels = vec![if input { cc(b"dIn ") } else { cc(b"dOut") }];
        if !input {
            sels.push(cc(b"sOut")); // alerts and sound effects follow it too
        }
        for sel in sels {
            let a = Addr { selector: sel, scope: GLOBAL, element: 0 };
            let r = unsafe { AudioObjectSetPropertyData(SYSTEM, &a, 0, std::ptr::null(), 4, &d as *const u32 as *const c_void) };
            if r != 0 && sel != cc(b"sOut") {
                return Err("macOS wouldn't switch it.".into());
            }
        }
        Ok(())
    }

    fn osa(script: &str) -> Option<String> {
        let o = Command::new("/usr/bin/osascript").arg("-e").arg(script).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
        Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
    }

    /// The microphone's level (macOS has no mute switch for it: muting sets it to 0 and
    /// unmuting puts the level back).
    pub fn mic(set: Option<u32>, mute: Option<bool>) -> (Option<u32>, bool) {
        use std::sync::atomic::{AtomicU32, Ordering};
        static BEFORE: AtomicU32 = AtomicU32::new(70);
        if let Some(v) = set {
            osa(&format!("set volume input volume {}", v.min(100)));
        }
        if let Some(m) = mute {
            if m {
                if let Some(v) = osa("input volume of (get volume settings)").and_then(|s| s.parse::<u32>().ok()) {
                    if v > 0 {
                        BEFORE.store(v, Ordering::SeqCst);
                    }
                }
                osa("set volume input volume 0");
            } else {
                osa(&format!("set volume input volume {}", BEFORE.load(Ordering::SeqCst).max(10)));
            }
        }
        let v = osa("input volume of (get volume settings)").and_then(|s| s.parse::<u32>().ok());
        (v, v == Some(0))
    }

    /// The Wi-Fi port ("en0" on most Macs).
    fn wifi_port() -> Option<String> {
        let o = Command::new("/usr/sbin/networksetup").arg("-listallhardwareports").stderr(Stdio::null()).output().ok()?;
        let text = String::from_utf8_lossy(&o.stdout).to_string();
        let mut lines = text.lines();
        while let Some(l) = lines.next() {
            if l.contains("Wi-Fi") || l.contains("AirPort") {
                return lines.next().and_then(|d| d.strip_prefix("Device: ")).map(|d| d.trim().to_string());
            }
        }
        None
    }

    pub fn wifi_power(set: Option<bool>) -> Option<bool> {
        let port = wifi_port()?;
        if let Some(on) = set {
            let _ = Command::new("/usr/sbin/networksetup").args(["-setairportpower", &port, if on { "on" } else { "off" }]).stderr(Stdio::null()).output();
        }
        let o = Command::new("/usr/sbin/networksetup").args(["-getairportpower", &port]).stderr(Stdio::null()).output().ok()?;
        Some(String::from_utf8_lossy(&o.stdout).trim().ends_with("On"))
    }

    /// The network the Mac is on (macOS keeps the full list to itself: choosing another one
    /// happens in its own Wi-Fi settings).
    pub fn wifi(_scan: bool) -> WifiList {
        let Some(port) = wifi_port() else { return WifiList { nets: Vec::new(), problem: Some("No Wi-Fi on this Mac.".into()) } };
        let o = Command::new("/usr/sbin/networksetup").args(["-getairportnetwork", &port]).stderr(Stdio::null()).output().ok();
        let line = o.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        let nets = line
            .split_once(": ")
            .filter(|_| line.starts_with("Current Wi-Fi Network"))
            .map(|(_, n)| vec![WifiNet { ssid: n.trim().to_string(), signal: 100, secure: true, connected: true, known: true }])
            .unwrap_or_default();
        WifiList { nets, problem: Some("macOS lists the other networks in its own Wi-Fi settings.".into()) }
    }
}

// ------------------------------------------------------------------ what the rest of the app calls

pub fn audio(input: bool) -> Vec<AudioDev> {
    #[cfg(any(windows, target_os = "macos"))]
    {
        imp::audio(input)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = input;
        Vec::new()
    }
}

pub fn mic(set: Option<u32>, mute: Option<bool>) -> (Option<u32>, bool) {
    #[cfg(any(windows, target_os = "macos"))]
    {
        imp::mic(set, mute)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (set, mute);
        (None, false)
    }
}

/// On a Mac, Wi-Fi on or off (Windows does it through its radios, in control.rs).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn mac_wifi(set: Option<bool>) -> Option<bool> {
    #[cfg(target_os = "macos")]
    {
        imp::wifi_power(set)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = set;
        None
    }
}

/// The name of the Wi-Fi network you're on, when the system says.
pub fn wifi_name() -> Option<String> {
    #[cfg(any(windows, target_os = "macos"))]
    {
        imp::wifi(false).nets.into_iter().find(|n| n.connected).map(|n| n.ssid)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        None
    }
}

#[tauri::command]
pub async fn control_audio(input: bool) -> Vec<AudioDev> {
    tauri::async_runtime::spawn_blocking(move || audio(input)).await.unwrap_or_default()
}

/// Play the sound on this device (or listen with this microphone).
#[tauri::command]
pub async fn control_audio_use(id: String, input: bool) -> Result<Vec<AudioDev>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(windows)]
        {
            let _ = input;
            imp::audio_use(&id)?;
        }
        #[cfg(target_os = "macos")]
        imp::audio_use(&id, input)?;
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            let _ = id;
            return Err("Not here.".into());
        }
        #[allow(unreachable_code)]
        Ok(audio(input))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn control_wifi_list(scan: bool) -> WifiList {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(any(windows, target_os = "macos"))]
        {
            imp::wifi(scan)
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            let _ = scan;
            WifiList::default()
        }
    })
    .await
    .unwrap_or_default()
}

/// Join a network (true: joining; false: it's new to the system, whose own list opens to
/// ask for its password), or leave the one you're on (`join` false).
#[tauri::command]
pub async fn control_wifi_join(ssid: String, join: bool) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(windows)]
        {
            let joined = imp::wifi_join(&ssid, join)?;
            if join && !joined {
                // Windows' own list of networks, where it asks for the password.
                let _ = crate::win::open_url("ms-availablenetworks:");
            }
            Ok(joined)
        }
        #[cfg(not(windows))]
        {
            let _ = (ssid, join);
            Ok(false)
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn control_bt_list() -> Vec<BtDev> {
    tauri::async_runtime::spawn_blocking(|| {
        #[cfg(windows)]
        {
            imp::bluetooth()
        }
        #[cfg(not(windows))]
        {
            Vec::new()
        }
    })
    .await
    .unwrap_or_default()
}
