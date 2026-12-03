//! What a Mac knows about files, from Spotlight: what kind of file it is, a picture's or a
//! video's size and length, when you last opened it (for Cat Start's recent files), and a
//! thumbnail from Quick Look (for Cat Finder).

use core_foundation::base::TCFType;
use core_foundation::string::CFString;
use std::ffi::c_void;
use std::process::{Command, Stdio};

type CFTypeRef = *const c_void;

#[link(name = "CoreServices", kind = "framework")]
extern "C" {
    fn MDItemCreate(allocator: CFTypeRef, path: CFTypeRef) -> CFTypeRef;
    fn MDItemCopyAttribute(item: CFTypeRef, name: CFTypeRef) -> CFTypeRef;
    static kMDItemLastUsedDate: CFTypeRef;
    static kMDItemContentType: CFTypeRef;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(cf: CFTypeRef);
    fn CFGetTypeID(cf: CFTypeRef) -> usize;
    fn CFStringGetTypeID() -> usize;
    fn CFNumberGetTypeID() -> usize;
    fn CFDateGetTypeID() -> usize;
    fn CFNumberGetValue(number: CFTypeRef, kind: isize, out: *mut c_void) -> bool;
    fn CFDateGetAbsoluteTime(date: CFTypeRef) -> f64;
    fn CFAbsoluteTimeGetCurrent() -> f64;
    fn CFURLCreateWithFileSystemPath(allocator: CFTypeRef, path: CFTypeRef, style: isize, is_dir: bool) -> CFTypeRef;
    fn CFDataCreateMutable(allocator: CFTypeRef, capacity: isize) -> CFTypeRef;
    fn CFDataGetLength(data: CFTypeRef) -> isize;
    fn CFDataGetBytePtr(data: CFTypeRef) -> *const u8;
}

#[link(name = "ImageIO", kind = "framework")]
extern "C" {
    fn CGImageDestinationCreateWithData(data: CFTypeRef, kind: CFTypeRef, count: usize, options: CFTypeRef) -> CFTypeRef;
    fn CGImageDestinationAddImage(dest: CFTypeRef, image: CFTypeRef, props: CFTypeRef);
    fn CGImageDestinationFinalize(dest: CFTypeRef) -> bool;
}

/// A picture (CGImage) as a PNG data URL.
fn png_of(image: CFTypeRef) -> Option<String> {
    unsafe {
        let data = CFDataCreateMutable(std::ptr::null(), 0);
        if data.is_null() {
            return None;
        }
        let kind = CFString::from_static_string("public.png");
        let dest = CGImageDestinationCreateWithData(data, kind.as_concrete_TypeRef() as CFTypeRef, 1, std::ptr::null());
        let mut out = None;
        if !dest.is_null() {
            CGImageDestinationAddImage(dest, image, std::ptr::null());
            if CGImageDestinationFinalize(dest) {
                let n = CFDataGetLength(data);
                let bytes = std::slice::from_raw_parts(CFDataGetBytePtr(data), n.max(0) as usize);
                out = Some(format!("data:image/png;base64,{}", crate::win::base64(bytes)));
            }
            CFRelease(dest);
        }
        CFRelease(data);
        out
    }
}

const CF_FLOAT64: isize = 6;

/// One file's Spotlight record (None when Spotlight has nothing for it).
struct Item(CFTypeRef);

impl Item {
    fn new(path: &str) -> Option<Item> {
        let p = CFString::new(path);
        let item = unsafe { MDItemCreate(std::ptr::null(), p.as_concrete_TypeRef() as CFTypeRef) };
        (!item.is_null()).then_some(Item(item))
    }
    fn get(&self, key: CFTypeRef) -> Option<Attr> {
        let v = unsafe { MDItemCopyAttribute(self.0, key) };
        (!v.is_null()).then_some(Attr(v))
    }
}

impl Drop for Item {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) };
    }
}

struct Attr(CFTypeRef);

impl Attr {
    #[allow(dead_code)]
    fn number(&self) -> Option<f64> {
        unsafe {
            if CFGetTypeID(self.0) != CFNumberGetTypeID() {
                return None;
            }
            let mut out = 0f64;
            CFNumberGetValue(self.0, CF_FLOAT64, &mut out as *mut f64 as *mut c_void).then_some(out)
        }
    }
    fn text(&self) -> Option<String> {
        unsafe { (CFGetTypeID(self.0) == CFStringGetTypeID()).then(|| CFString::wrap_under_get_rule(self.0 as _).to_string()) }
    }
    fn seconds_ago(&self) -> Option<f64> {
        unsafe { (CFGetTypeID(self.0) == CFDateGetTypeID()).then(|| (CFAbsoluteTimeGetCurrent() - CFDateGetAbsoluteTime(self.0)).max(0.0)) }
    }
}

impl Drop for Attr {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) };
    }
}

/// Spotlight's record of a file, by asking macOS's own `mdls` (a process of its own: whatever
/// trips up the Metadata framework on a file can't take Cat Key down with it, which calling it
/// in here did, on the first file Cat Finder looked at). One value per name, None when empty.
fn mdls(path: &str, names: &[&str]) -> Vec<Option<String>> {
    let mut cmd = Command::new("/usr/bin/mdls");
    cmd.arg("-raw").arg("-nullMarker").arg("");
    for n in names {
        cmd.arg("-name").arg(n);
    }
    let out = cmd.arg(path).stdin(Stdio::null()).stderr(Stdio::null()).output();
    let Ok(out) = out else { return vec![None; names.len()] };
    if !out.status.success() {
        return vec![None; names.len()];
    }
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let mut vals: Vec<Option<String>> = text.split('\0').map(|v| Some(v.trim().to_string()).filter(|v| !v.is_empty())).collect();
    vals.resize(names.len(), None);
    vals
}

/// What the Mac calls this kind of file ("PNG image", "Folder").
pub fn kind(path: &str) -> Option<String> {
    mdls(path, &["kMDItemKind"]).into_iter().next().flatten()
}

/// A picture's or a video's size in pixels, and a video's or a sound's length in seconds.
pub fn media(path: &str) -> (Option<u32>, Option<u32>, Option<f64>) {
    let v = mdls(path, &["kMDItemPixelWidth", "kMDItemPixelHeight", "kMDItemDurationSeconds"]);
    let num = |i: usize| v.get(i).cloned().flatten().and_then(|t| t.parse::<f64>().ok()).filter(|n| *n > 0.0);
    (num(0).map(|n| n.round() as u32), num(1).map(|n| n.round() as u32), num(2))
}

/// Files you opened lately (in your home folder), newest first: (path, seconds ago, a folder).
/// All from Spotlight's own records: the files themselves aren't touched (so macOS has no
/// reason to ask about your Documents or Desktop folders).
pub fn recent(limit: usize) -> Vec<(String, f64, bool)> {
    let home = std::env::var("HOME").unwrap_or_default();
    if home.is_empty() {
        return Vec::new();
    }
    let out = Command::new("/usr/bin/mdfind")
        .args(["-onlyin", &home, "kMDItemLastUsedDate >= $time.today(-30)"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    let Ok(out) = out else { return Vec::new() };
    let text = String::from_utf8_lossy(&out.stdout);
    let lib = format!("{home}/Library/");
    let mut found: Vec<(String, f64, bool)> = Vec::new();
    for line in text.lines().take(600) {
        let p = line.trim();
        if p.is_empty() || p.starts_with(&lib) || p.contains("/.") || p.ends_with(".app") || p.contains(".app/") {
            continue;
        }
        let Some(item) = Item::new(p) else { continue };
        let Some(ago) = item.get(unsafe { kMDItemLastUsedDate }).and_then(|a| a.seconds_ago()) else { continue };
        let dir = item.get(unsafe { kMDItemContentType }).and_then(|a| a.text()).map(|t| t == "public.folder").unwrap_or(false);
        found.push((p.to_string(), ago, dir));
    }
    found.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    found.truncate(limit);
    found
}

/// A thumbnail of a file from Quick Look (a picture, a video's frame, a document's first
/// page), `px` pixels across at most, as a PNG data URL. Falls back to the file's icon.
pub fn thumbnail(path: &str, px: u32) -> Option<String> {
    quick_look(path, px).or_else(|| crate::win::icon_data_url_sized(path, px as f64))
}

/// Quick Look's own picture of a file, or None.
pub fn quick_look(path: &str, px: u32) -> Option<String> {
    type Make = unsafe extern "C" fn(CFTypeRef, CFTypeRef, Size, CFTypeRef) -> CFTypeRef;
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Size {
        w: f64,
        h: f64,
    }
    static MAKE: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    let make = *MAKE.get_or_init(|| unsafe {
        let lib = libc::dlopen(c"/System/Library/Frameworks/QuickLook.framework/QuickLook".as_ptr(), libc::RTLD_LAZY);
        if lib.is_null() {
            return None;
        }
        let f = libc::dlsym(lib, c"QLThumbnailImageCreate".as_ptr());
        (!f.is_null()).then_some(f as usize)
    });
    let png = make.and_then(|f| unsafe {
        let make: Make = std::mem::transmute(f);
        let p = CFString::new(path);
        let url = CFURLCreateWithFileSystemPath(std::ptr::null(), p.as_concrete_TypeRef() as CFTypeRef, 0, false);
        if url.is_null() {
            return None;
        }
        let img = make(std::ptr::null(), url, Size { w: px as f64, h: px as f64 }, std::ptr::null());
        CFRelease(url);
        if img.is_null() {
            return None;
        }
        let out = png_of(img);
        CFRelease(img);
        out
    });
    png
}
