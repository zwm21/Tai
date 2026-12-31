//! macOS 平台底层探针与系统能力封装（AppKit / CoreGraphics / CoreAudio / IOKit / ApplicationServices / SystemConfiguration）。
//! 所有调用均做无 panic 防御处理：权限未授予或系统查询失败时返回安全的默认值，绝不中断计时线程。

#![allow(clippy::upper_case_acronyms)]

use std::collections::HashSet;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

use crate::filter::Filter;

// ------------------------------------------------------------------ 系统框架链接与基础类型

type CFTypeRef = *const c_void;
type CFStringRef = *const c_void;
type CFDictionaryRef = *const c_void;
type CFArrayRef = *const c_void;
type CFNumberRef = *const c_void;
type CFBooleanRef = *const c_void;
type CFURLRef = *const c_void;

const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
const K_CF_NUMBER_SINT64_TYPE: i32 = 4;
const K_CF_NUMBER_FLOAT64_TYPE: i32 = 6;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
struct CGSize {
    width: f64,
    height: f64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
struct CGRect {
    origin: CGPoint,
    size: CGSize,
}

#[repr(C)]
struct AudioObjectPropertyAddress {
    selector: u32,
    scope: u32,
    element: u32,
}

#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const c_char) -> *mut c_void;
    fn sel_registerName(name: *const c_char) -> *mut c_void;
    fn objc_msgSend();
    fn objc_autoreleasePoolPush() -> *mut c_void;
    fn objc_autoreleasePoolPop(pool: *mut c_void);
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(cf: CFTypeRef);
    fn CFGetTypeID(cf: CFTypeRef) -> usize;
    fn CFStringGetTypeID() -> usize;
    fn CFDictionaryGetTypeID() -> usize;
    fn CFArrayGetTypeID() -> usize;
    fn CFNumberGetTypeID() -> usize;
    fn CFBooleanGetTypeID() -> usize;
    fn CFStringCreateWithBytes(
        alloc: CFTypeRef,
        bytes: *const u8,
        num_bytes: isize,
        encoding: u32,
        is_external: u8,
    ) -> CFStringRef;
    fn CFStringGetLength(the_string: CFStringRef) -> isize;
    fn CFStringGetMaximumSizeForEncoding(length: isize, encoding: u32) -> isize;
    fn CFStringGetCString(the_string: CFStringRef, buffer: *mut c_char, buffer_size: isize, encoding: u32) -> u8;
    fn CFDictionaryGetValue(the_dict: CFDictionaryRef, key: CFTypeRef) -> CFTypeRef;
    fn CFArrayGetCount(the_array: CFArrayRef) -> isize;
    fn CFArrayGetValueAtIndex(the_array: CFArrayRef, idx: isize) -> CFTypeRef;
    fn CFNumberGetValue(number: CFNumberRef, the_type: i32, value_ptr: *mut c_void) -> u8;
    fn CFBooleanGetValue(boolean: CFBooleanRef) -> u8;
    fn CFLocaleCopyPreferredLanguages() -> CFArrayRef;
    fn CFURLCreateWithBytes(
        allocator: CFTypeRef,
        url_bytes: *const u8,
        length: isize,
        encoding: u32,
        base_url: CFURLRef,
    ) -> CFURLRef;
    fn CFURLCopyFileSystemPath(an_url: CFURLRef, path_style: isize) -> CFStringRef;
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventSourceSecondsSinceLastEventType(state_id: i32, event_type: u32) -> f64;
    fn CGSessionCopyCurrentDictionary() -> CFDictionaryRef;
    fn CGWindowListCopyWindowInfo(option: u32, relative_to_window: u32) -> CFArrayRef;
    fn CGMainDisplayID() -> u32;
    fn CGDisplayBounds(display: u32) -> CGRect;
    fn CGColorSpaceCreateDeviceRGB() -> *mut c_void;
    fn CGColorSpaceRelease(space: *mut c_void);
    fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits_per_component: usize,
        bytes_per_row: usize,
        space: *mut c_void,
        bitmap_info: u32,
    ) -> *mut c_void;
    fn CGContextDrawImage(c: *mut c_void, rect: CGRect, image: *mut c_void);
    fn CGContextRelease(c: *mut c_void);
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> u8;
    fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
    fn AXUIElementCopyAttributeValue(element: CFTypeRef, attribute: CFStringRef, value: *mut CFTypeRef) -> i32;
    fn LSCopyApplicationURLsForURL(in_url: CFURLRef, in_role_mask: u32) -> CFArrayRef;
}

#[link(name = "CoreAudio", kind = "framework")]
extern "C" {
    fn AudioObjectGetPropertyDataSize(
        object_id: u32,
        address: *const AudioObjectPropertyAddress,
        qualifier_data_size: u32,
        qualifier_data: *const c_void,
        out_data_size: *mut u32,
    ) -> i32;
    fn AudioObjectGetPropertyData(
        object_id: u32,
        address: *const AudioObjectPropertyAddress,
        qualifier_data_size: u32,
        qualifier_data: *const c_void,
        io_data_size: *mut u32,
        out_data: *mut c_void,
    ) -> i32;
}

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOServiceMatching(name: *const c_char) -> CFDictionaryRef;
    fn IOServiceGetMatchingService(main_port: u32, matching: CFDictionaryRef) -> u32;
    fn IORegistryEntryCreateCFProperty(entry: u32, key: CFStringRef, allocator: CFTypeRef, options: u32) -> CFTypeRef;
    fn IOObjectRelease(object: u32) -> i32;
}

#[link(name = "SystemConfiguration", kind = "framework")]
extern "C" {
    fn SCDynamicStoreCopyComputerName(store: CFTypeRef, name_encoding: *mut u32) -> CFStringRef;
    fn SCDynamicStoreCopyProxies(store: CFTypeRef) -> CFDictionaryRef;
}

#[link(name = "CoreText", kind = "framework")]
extern "C" {
    fn CTFontManagerCopyAvailableFontFamilyNames() -> CFArrayRef;
    fn CTFontCreateWithName(name: CFStringRef, size: f64, matrix: *const c_void) -> CFTypeRef;
    fn CTFontCopyLocalizedName(font: CFTypeRef, name_key: CFStringRef, actual_language: *mut CFStringRef) -> CFStringRef;
}

#[link(name = "AppKit", kind = "framework")]
extern "C" {}

#[link(name = "Foundation", kind = "framework")]
extern "C" {}

extern "C" {
    fn proc_listallpids(buffer: *mut c_void, buffersize: c_int) -> c_int;
    fn proc_pidpath(pid: c_int, buffer: *mut c_void, buffersize: u32) -> c_int;
    fn proc_pidinfo(pid: c_int, flavor: c_int, arg: u64, buffer: *mut c_void, buffersize: c_int) -> c_int;
    fn proc_pidfdinfo(pid: c_int, fd: c_int, flavor: c_int, buffer: *mut c_void, buffersize: c_int) -> c_int;
}

/// Objective-C 自动释放池守卫：保证后台计时线程每秒轮询不会累积泄漏临时对象。
struct Pool(*mut c_void);

impl Pool {
    fn new() -> Self {
        Self(unsafe { objc_autoreleasePoolPush() })
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { objc_autoreleasePoolPop(self.0) };
        }
    }
}

/// CoreFoundation 引用守卫：离开作用域时自动释放。
struct CfGuard(CFTypeRef);

impl Drop for CfGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CFRelease(self.0) };
        }
    }
}

fn cf_str(s: &str) -> Option<CfGuard> {
    let p = unsafe { CFStringCreateWithBytes(std::ptr::null(), s.as_ptr(), s.len() as isize, K_CF_STRING_ENCODING_UTF8, 0) };
    (!p.is_null()).then_some(CfGuard(p))
}

unsafe fn cf_to_string(cf: CFTypeRef) -> Option<String> {
    if cf.is_null() || CFGetTypeID(cf) != CFStringGetTypeID() {
        return None;
    }
    let len = CFStringGetLength(cf);
    let cap = CFStringGetMaximumSizeForEncoding(len, K_CF_STRING_ENCODING_UTF8) + 1;
    if cap <= 0 || cap > 1_048_576 {
        return None;
    }
    let mut buf = vec![0u8; cap as usize];
    if CFStringGetCString(cf, buf.as_mut_ptr().cast(), cap, K_CF_STRING_ENCODING_UTF8) == 0 {
        return None;
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    Some(String::from_utf8_lossy(&buf[..end]).into_owned())
}

unsafe fn dict_str(dict: CFDictionaryRef, key: &str) -> Option<String> {
    let k = cf_str(key)?;
    cf_to_string(CFDictionaryGetValue(dict, k.0))
}

unsafe fn dict_i64(dict: CFDictionaryRef, key: &str) -> Option<i64> {
    let k = cf_str(key)?;
    let v = CFDictionaryGetValue(dict, k.0);
    if v.is_null() || CFGetTypeID(v) != CFNumberGetTypeID() {
        return None;
    }
    let mut out = 0i64;
    (CFNumberGetValue(v, K_CF_NUMBER_SINT64_TYPE, (&mut out as *mut i64).cast()) != 0).then_some(out)
}

unsafe fn dict_f64(dict: CFDictionaryRef, key: &str) -> Option<f64> {
    let k = cf_str(key)?;
    let v = CFDictionaryGetValue(dict, k.0);
    if v.is_null() || CFGetTypeID(v) != CFNumberGetTypeID() {
        return None;
    }
    let mut out = 0.0f64;
    (CFNumberGetValue(v, K_CF_NUMBER_FLOAT64_TYPE, (&mut out as *mut f64).cast()) != 0).then_some(out)
}

unsafe fn dict_bool(dict: CFDictionaryRef, key: &str) -> Option<bool> {
    let k = cf_str(key)?;
    let v = CFDictionaryGetValue(dict, k.0);
    if v.is_null() {
        return None;
    }
    if CFGetTypeID(v) == CFBooleanGetTypeID() {
        return Some(CFBooleanGetValue(v) != 0);
    }
    if CFGetTypeID(v) == CFNumberGetTypeID() {
        let mut n = 0i64;
        if CFNumberGetValue(v, K_CF_NUMBER_SINT64_TYPE, (&mut n as *mut i64).cast()) != 0 {
            return Some(n != 0);
        }
    }
    None
}

unsafe fn cls(name: &[u8]) -> *mut c_void {
    objc_getClass(name.as_ptr().cast())
}

unsafe fn sel(name: &[u8]) -> *mut c_void {
    sel_registerName(name.as_ptr().cast())
}

unsafe fn msg0(obj: *mut c_void, s: &[u8]) -> *mut c_void {
    if obj.is_null() {
        return std::ptr::null_mut();
    }
    let f: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(s))
}

unsafe fn msg1_ptr(obj: *mut c_void, s: &[u8], a: *mut c_void) -> *mut c_void {
    if obj.is_null() {
        return std::ptr::null_mut();
    }
    let f: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> *mut c_void =
        std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(s), a)
}

unsafe fn msg_i32(obj: *mut c_void, s: &[u8]) -> i32 {
    if obj.is_null() {
        return 0;
    }
    let f: unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32 = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(s))
}

unsafe fn msg_bool(obj: *mut c_void, s: &[u8]) -> bool {
    if obj.is_null() {
        return false;
    }
    let f: unsafe extern "C" fn(*mut c_void, *mut c_void) -> i8 = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(s)) != 0
}

unsafe fn msg_usize(obj: *mut c_void, s: &[u8]) -> usize {
    if obj.is_null() {
        return 0;
    }
    let f: unsafe extern "C" fn(*mut c_void, *mut c_void) -> usize = std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(s))
}

unsafe fn msg1_usize(obj: *mut c_void, s: &[u8], idx: usize) -> *mut c_void {
    if obj.is_null() {
        return std::ptr::null_mut();
    }
    let f: unsafe extern "C" fn(*mut c_void, *mut c_void, usize) -> *mut c_void =
        std::mem::transmute(objc_msgSend as *const ());
    f(obj, sel(s), idx)
}

unsafe fn nsstring_to_rust(ns: *mut c_void) -> Option<String> {
    if ns.is_null() {
        return None;
    }
    let f: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *const c_char =
        std::mem::transmute(objc_msgSend as *const ());
    let ptr = f(ns, sel(b"UTF8String\0"));
    if ptr.is_null() {
        return None;
    }
    Some(CStr::from_ptr(ptr).to_string_lossy().into_owned())
}

unsafe fn rust_to_nsstring(s: &str) -> Option<*mut c_void> {
    let c = CString::new(s).ok()?;
    let f: unsafe extern "C" fn(*mut c_void, *mut c_void, *const c_char) -> *mut c_void =
        std::mem::transmute(objc_msgSend as *const ());
    let ns = f(cls(b"NSString\0"), sel(b"stringWithUTF8String:\0"), c.as_ptr());
    (!ns.is_null()).then_some(ns)
}

// ------------------------------------------------------------------ 前台应用与屏幕窗口探针

/// 前台应用信息（与 `win::ForegroundApp` 对齐）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForegroundApp {
    pub pid: u32,
    /// 应用标识名（优先取最外层 `.app` 包名，如 `Google Chrome`、`Visual Studio Code`）。
    pub process: String,
    /// 应用路径（优先取最外层 `.app` 包路径，否则取可执行文件路径）。
    pub exe_path: String,
    /// 系统桌面组件及 Tai 自身窗口不计入统计。
    pub is_system: bool,
}

/// 应用元数据（对应 `Info.plist` 中的本地化显示名、产品名与开发商）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileAbout {
    pub description: String,
    pub product: String,
    pub company: String,
}

const SYS_BUNDLE_IDS: &[&str] = &[
    "com.apple.loginwindow",
    "com.apple.dock",
    "com.apple.WindowManager",
    "com.apple.SystemUIServer",
    "com.apple.controlcenter",
    "com.apple.notificationcenterui",
    "com.apple.UserNotificationCenter",
    "com.apple.Wallpaper",
    "com.apple.ScreenSaver.Engine",
    "com.apple.SecurityAgent",
    "com.apple.CoreServicesUIAgent",
    "com.apple.OSDUIHelper",
];

const SYS_PROCESSES: &[&str] = &[
    "Dock",
    "WindowServer",
    "loginwindow",
    "SystemUIServer",
    "ControlCenter",
    "NotificationCenter",
    "UserNotificationCenter",
    "ScreenSaverEngine",
    "WallpaperAgent",
    "OSDUIHelper",
];

/// 用户活跃交互期内鼠标悬停在无焦点浮动面板上（如 Raycast / Alfred / PopClip / Bob）的判定上限。
pub const FLOATING_PANEL_ACTIVE_MS: u64 = 15_000;

#[derive(Debug, Clone)]
struct ScreenWindow {
    pid: u32,
    layer: i64,
    bounds: CGRect,
    alpha: f64,
    title: String,
}

const K_CG_WINDOW_LIST_OPTION_ON_SCREEN_ONLY: u32 = 1 << 0;
const K_CG_WINDOW_LIST_EXCLUDE_DESKTOP_ELEMENTS: u32 = 1 << 4;

fn on_screen_windows() -> Vec<ScreenWindow> {
    let mut out = Vec::new();
    unsafe {
        let arr = CGWindowListCopyWindowInfo(
            K_CG_WINDOW_LIST_OPTION_ON_SCREEN_ONLY | K_CG_WINDOW_LIST_EXCLUDE_DESKTOP_ELEMENTS,
            0,
        );
        if arr.is_null() {
            return out;
        }
        let _g = CfGuard(arr);
        if CFGetTypeID(arr) != CFArrayGetTypeID() {
            return out;
        }
        let n = CFArrayGetCount(arr);
        for i in 0..n {
            let item = CFArrayGetValueAtIndex(arr, i);
            if item.is_null() || CFGetTypeID(item) != CFDictionaryGetTypeID() {
                continue;
            }
            let Some(pid) = dict_i64(item, "kCGWindowOwnerPID").filter(|&p| p > 0) else { continue };
            let layer = dict_i64(item, "kCGWindowLayer").unwrap_or(0);
            let alpha = dict_f64(item, "kCGWindowAlpha").unwrap_or(1.0);
            let bounds = match cf_str("kCGWindowBounds").map(|k| CFDictionaryGetValue(item, k.0)) {
                Some(b) if !b.is_null() && CFGetTypeID(b) == CFDictionaryGetTypeID() => CGRect {
                    origin: CGPoint {
                        x: dict_f64(b, "X").unwrap_or(0.0),
                        y: dict_f64(b, "Y").unwrap_or(0.0),
                    },
                    size: CGSize {
                        width: dict_f64(b, "Width").unwrap_or(0.0),
                        height: dict_f64(b, "Height").unwrap_or(0.0),
                    },
                },
                _ => CGRect::default(),
            };
            let title = dict_str(item, "kCGWindowName").unwrap_or_default();
            out.push(ScreenWindow { pid: pid as u32, layer, bounds, alpha, title });
        }
    }
    out
}

/// 从路径提取最外层 `.app` 包路径（例如 `.../Google Chrome.app/Contents/...` -> `.../Google Chrome.app`）。
pub fn outermost_app_bundle(path: &str) -> Option<&str> {
    let mut start = 0;
    while let Some(pos) = path[start..].find(".app") {
        let end = start + pos + 4;
        let next = path.as_bytes().get(end).copied();
        if next.is_none() || next == Some(b'/') {
            return Some(&path[..end]);
        }
        start = end;
    }
    None
}

/// 从进程或应用路径推导 `(应用标识名, 规范路径)`。
pub fn app_identity_from_path(raw_path: &str) -> Option<(String, String)> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(bundle) = outermost_app_bundle(trimmed) {
        let stem = Path::new(bundle).file_stem()?.to_str()?.trim();
        if !stem.is_empty() {
            return Some((stem.to_string(), bundle.to_string()));
        }
    }
    let name = Path::new(trimmed).file_stem()?.to_str()?.trim();
    (!name.is_empty()).then(|| (name.to_string(), trimmed.to_string()))
}

/// 获取当前鼠标在 CoreGraphics 顶左坐标系中的位置（无需任何隐私权限）。
fn mouse_location_cg() -> Option<CGPoint> {
    let _pool = Pool::new();
    unsafe {
        let ev_cls = cls(b"NSEvent\0");
        if ev_cls.is_null() {
            return None;
        }
        let f: unsafe extern "C" fn(*mut c_void, *mut c_void) -> CGPoint =
            std::mem::transmute(objc_msgSend as *const ());
        let pt = f(ev_cls, sel(b"mouseLocation\0"));
        let main_bounds = CGDisplayBounds(CGMainDisplayID());
        if main_bounds.size.height <= 0.0 {
            return None;
        }
        Some(CGPoint { x: pt.x, y: main_bounds.size.height - pt.y })
    }
}

fn rect_contains(r: &CGRect, pt: CGPoint) -> bool {
    r.size.width > 0.0
        && r.size.height > 0.0
        && pt.x >= r.origin.x
        && pt.x < r.origin.x + r.size.width
        && pt.y >= r.origin.y
        && pt.y < r.origin.y + r.size.height
}

unsafe fn running_app_info(app: *mut c_void) -> Option<(u32, String, String, String)> {
    if app.is_null() || msg_bool(app, b"isTerminated\0") {
        return None;
    }
    let pid = msg_i32(app, b"processIdentifier\0");
    if pid <= 0 {
        return None;
    }
    let bundle_id = nsstring_to_rust(msg0(app, b"bundleIdentifier\0")).unwrap_or_default();
    let bundle_path = nsstring_to_rust(msg0(msg0(app, b"bundleURL\0"), b"path\0")).unwrap_or_default();
    let exe_url_path = nsstring_to_rust(msg0(msg0(app, b"executableURL\0"), b"path\0")).unwrap_or_default();
    let chosen = if !bundle_path.is_empty() { &bundle_path } else { &exe_url_path };
    if let Some((proc_name, norm_path)) = app_identity_from_path(chosen) {
        return Some((pid as u32, proc_name, norm_path, bundle_id));
    }
    let (proc_name, norm_path) = process_identity(pid as u32)?;
    Some((pid as u32, proc_name, norm_path, bundle_id))
}

fn build_foreground(pid: u32, process: String, exe_path: String, bundle_id: &str, windows: &[ScreenWindow]) -> ForegroundApp {
    let me = std::process::id();
    let is_finder = bundle_id.eq_ignore_ascii_case("com.apple.finder") || process.eq_ignore_ascii_case("Finder");
    let finder_desktop_only = is_finder
        && !windows.iter().any(|w| {
            w.pid == pid && w.layer == 0 && w.alpha > 0.01 && w.bounds.size.width > 50.0 && w.bounds.size.height > 50.0
        });
    let is_system = pid == me
        || finder_desktop_only
        || SYS_BUNDLE_IDS.iter().any(|b| b.eq_ignore_ascii_case(bundle_id))
        || SYS_PROCESSES.iter().any(|p| p.eq_ignore_ascii_case(&process));
    ForegroundApp { pid, process, exe_path, is_system }
}

/// 获取当前应计入前台时长的应用。
/// - 支持检测用户活跃交互中的无焦点浮动面板（如 Raycast、Alfred、PopClip 等，层级 > 0 且鼠标位于面板内）。
/// - 支持跳过覆盖层进程（`Filter::is_overlay_process`）并向下回退到第一个普通可见窗口。
/// - 点击空桌面（Finder 无打开窗口）视为系统桌面，不误计入 Finder 时长。
pub fn foreground_app(filter: &Filter) -> Option<ForegroundApp> {
    let _pool = Pool::new();
    let windows = on_screen_windows();
    unsafe {
        let ws = msg0(cls(b"NSWorkspace\0"), b"sharedWorkspace\0");
        let front_obj = msg0(ws, b"frontmostApplication\0");
        let front_info = running_app_info(front_obj);
        let front_pid = front_info.as_ref().map(|x| x.0).unwrap_or(0);

        // 检查鼠标悬停的无焦点浮动工具面板（如 Raycast / Alfred / Bob / PopClip）
        if idle_millis() < FLOATING_PANEL_ACTIVE_MS {
            if let Some(pt) = mouse_location_cg() {
                for w in &windows {
                    if w.alpha <= 0.05 || w.bounds.size.width < 32.0 || w.bounds.size.height < 24.0 {
                        continue;
                    }
                    if !rect_contains(&w.bounds, pt) {
                        continue;
                    }
                    // 鼠标命中的最顶层窗口若就是当前前台应用或普通层级窗口，则无需覆盖
                    if w.pid == front_pid || w.layer <= 0 || w.layer > 105 {
                        break;
                    }
                    if let Some((proc_name, exe_path)) = process_identity(w.pid) {
                        let bundle_id = app_bundle_id(&exe_path).unwrap_or_default();
                        let cand = build_foreground(w.pid, proc_name, exe_path, &bundle_id, &windows);
                        if !cand.is_system && !filter.is_overlay_process(&cand.process) {
                            return Some(cand);
                        }
                    }
                    break;
                }
            }
        }

        if let Some((pid, proc_name, exe_path, bundle_id)) = front_info {
            let fg = build_foreground(pid, proc_name, exe_path, &bundle_id, &windows);
            if !filter.is_overlay_process(&fg.process) {
                return Some(fg);
            }
        }

        // 前台为覆盖层时向下寻找第一个普通层级可见窗口
        for w in &windows {
            if w.layer != 0 || w.alpha <= 0.05 || w.bounds.size.width <= 1.0 || w.bounds.size.height <= 1.0 {
                continue;
            }
            let Some((proc_name, exe_path)) = process_identity(w.pid) else { continue };
            if filter.is_overlay_process(&proc_name) {
                continue;
            }
            let bundle_id = app_bundle_id(&exe_path).unwrap_or_default();
            return Some(build_foreground(w.pid, proc_name, exe_path, &bundle_id, &windows));
        }
        None
    }
}

// ------------------------------------------------------------------ 辅助功能权限与窗口标题

/// 当前进程是否已获得 macOS「辅助功能 (Accessibility)」权限（读取其他应用窗口标题所需）。
pub fn accessibility_trusted() -> bool {
    unsafe { AXIsProcessTrusted() != 0 }
}

/// 触发系统辅助功能授权引导提示框并返回当前授权状态。
pub fn prompt_accessibility() -> bool {
    let _pool = Pool::new();
    unsafe {
        let Some(k) = rust_to_nsstring("AXTrustedCheckOptionPrompt") else {
            return accessibility_trusted();
        };
        let yes: *mut c_void = {
            let f: unsafe extern "C" fn(*mut c_void, *mut c_void, i8) -> *mut c_void =
                std::mem::transmute(objc_msgSend as *const ());
            f(cls(b"NSNumber\0"), sel(b"numberWithBool:\0"), 1)
        };
        let dict: *mut c_void = {
            let f: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> *mut c_void =
                std::mem::transmute(objc_msgSend as *const ());
            f(cls(b"NSDictionary\0"), sel(b"dictionaryWithObject:forKey:\0"), yes, k)
        };
        if dict.is_null() {
            return accessibility_trusted();
        }
        AXIsProcessTrustedWithOptions(dict.cast()) != 0
    }
}

/// 读取指定进程当前焦点窗口标题。
/// 优先使用 Accessibility (`AXUIElement`)，不可用时回退至 `CGWindowListCopyWindowInfo` 的 `kCGWindowName`。
pub fn window_title(pid: u32) -> String {
    if pid == 0 || pid == std::process::id() {
        return String::new();
    }
    unsafe {
        if AXIsProcessTrusted() != 0 {
            let app = AXUIElementCreateApplication(pid as i32);
            if !app.is_null() {
                let _app_g = CfGuard(app);
                for win_attr in ["AXFocusedWindow", "AXMainWindow"] {
                    let Some(attr) = cf_str(win_attr) else { continue };
                    let mut win: CFTypeRef = std::ptr::null();
                    if AXUIElementCopyAttributeValue(app, attr.0, &mut win) == 0 && !win.is_null() {
                        let _win_g = CfGuard(win);
                        if let Some(title_attr) = cf_str("AXTitle") {
                            let mut val: CFTypeRef = std::ptr::null();
                            if AXUIElementCopyAttributeValue(win, title_attr.0, &mut val) == 0 && !val.is_null() {
                                let _val_g = CfGuard(val);
                                if let Some(s) = cf_to_string(val).filter(|s| !s.trim().is_empty()) {
                                    return s;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    on_screen_windows()
        .into_iter()
        .find(|w| w.pid == pid && w.layer >= 0 && !w.title.trim().is_empty())
        .map(|w| w.title)
        .unwrap_or_default()
}

// ------------------------------------------------------------------ 进程、套接字归属与默认浏览器

const PROC_PIDPATHINFO_MAXSIZE: u32 = 4096;

pub fn process_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    let mut buf = [0u8; PROC_PIDPATHINFO_MAXSIZE as usize];
    let n = unsafe { proc_pidpath(pid as c_int, buf.as_mut_ptr().cast(), PROC_PIDPATHINFO_MAXSIZE) };
    if n <= 0 {
        return None;
    }
    let s = String::from_utf8_lossy(&buf[..n as usize]).into_owned();
    (!s.is_empty()).then_some(s)
}

pub fn process_identity(pid: u32) -> Option<(String, String)> {
    let raw = process_path(pid)?;
    app_identity_from_path(&raw)
}

pub fn process_name_by_pid(pid: u32) -> Option<String> {
    process_identity(pid).map(|(n, _)| n)
}

fn all_pids() -> Vec<u32> {
    let count = unsafe { proc_listallpids(std::ptr::null_mut(), 0) };
    if count <= 0 {
        return Vec::new();
    }
    let cap = (count as usize + 64).min(65_536);
    let mut pids = vec![0i32; cap];
    let bytes = (cap * std::mem::size_of::<i32>()) as c_int;
    let got = unsafe { proc_listallpids(pids.as_mut_ptr().cast(), bytes) };
    if got <= 0 {
        return Vec::new();
    }
    pids.truncate((got as usize).min(cap));
    pids.into_iter().filter(|&p| p > 0).map(|p| p as u32).collect()
}

/// 当前正在运行的所有应用/进程名称（去重）。
pub fn running_process_names() -> Vec<String> {
    let _pool = Pool::new();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    unsafe {
        let ws = msg0(cls(b"NSWorkspace\0"), b"sharedWorkspace\0");
        let arr = msg0(ws, b"runningApplications\0");
        let n = msg_usize(arr, b"count\0");
        for i in 0..n {
            if let Some((_, name, _, _)) = running_app_info(msg1_usize(arr, b"objectAtIndex:\0", i)) {
                if seen.insert(name.to_lowercase()) {
                    out.push(name);
                }
            }
        }
    }
    for pid in all_pids() {
        if let Some((name, _)) = process_identity(pid) {
            if seen.insert(name.to_lowercase()) {
                out.push(name);
            }
        }
    }
    out
}

/// 当前用户会话中满足名称过滤条件的运行中进程 `(名称, 路径)`。
pub fn running_in_session(mut want: impl FnMut(&str) -> bool) -> Vec<(String, String)> {
    let _pool = Pool::new();
    let uid = unsafe { libc::geteuid() };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    unsafe {
        let ws = msg0(cls(b"NSWorkspace\0"), b"sharedWorkspace\0");
        let arr = msg0(ws, b"runningApplications\0");
        let n = msg_usize(arr, b"count\0");
        for i in 0..n {
            if let Some((_, name, path, _)) = running_app_info(msg1_usize(arr, b"objectAtIndex:\0", i)) {
                if want(&name) && seen.insert(name.to_lowercase()) {
                    out.push((name, path));
                }
            }
        }
    }
    for pid in all_pids() {
        // 仅统计当前用户自己的进程
        let mut bsd: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
        let sz = std::mem::size_of::<libc::proc_bsdinfo>() as c_int;
        let got = unsafe { proc_pidinfo(pid as c_int, libc::PROC_PIDTBSDINFO, 0, (&mut bsd as *mut libc::proc_bsdinfo).cast::<c_void>(), sz) };
        if got == sz && bsd.pbi_uid != uid {
            continue;
        }
        if let Some((name, path)) = process_identity(pid) {
            if want(&name) && seen.insert(name.to_lowercase()) {
                out.push((name, path));
            }
        }
    }
    out
}

// Darwin `<sys/proc_info.h>` ABI 常量与 `struct socket_fdinfo` 布局（XNU 内核稳定 ABI）
const PROC_PIDFDSOCKETINFO: c_int = 3;
const SOCKINFO_IN: i32 = 1;
const SOCKINFO_TCP: i32 = 2;
const INI_IPV4: u8 = 1;
const SOCKET_FDINFO_SIZE: usize = 792;
const OFFSET_SOI_KIND: usize = 256;
const OFFSET_INSI_FPORT: usize = 264;
const OFFSET_INSI_LPORT: usize = 268;
const OFFSET_INSI_VFLAG: usize = 288;
const OFFSET_INSI_FADDR4: usize = 308;
const OFFSET_INSI_LADDR4: usize = 324;

#[repr(C, align(8))]
struct RawSocketFdInfo([u8; SOCKET_FDINFO_SIZE]);

/// 查找本机回环连接 `127.0.0.1:theirs -> 127.0.0.1:ours` 对端所属应用（`process_key`）。
/// 对于 Chromium 的 `Google Chrome Helper.app` 网络子进程，`process_identity` 会自动归一到最外层 `Google Chrome`。
pub fn local_peer(ours: u16, theirs: u16) -> Option<String> {
    if ours == 0 || theirs == 0 {
        return None;
    }
    let want_lport = theirs.to_be();
    let want_fport = ours.to_be();
    let loopback_be = u32::from_ne_bytes([127, 0, 0, 1]);
    let uid = unsafe { libc::geteuid() };
    for pid in all_pids() {
        let mut bsd: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
        let bsd_sz = std::mem::size_of::<libc::proc_bsdinfo>() as c_int;
        let got = unsafe { proc_pidinfo(pid as c_int, libc::PROC_PIDTBSDINFO, 0, (&mut bsd as *mut libc::proc_bsdinfo).cast::<c_void>(), bsd_sz) };
        if got == bsd_sz && bsd.pbi_uid != uid {
            continue;
        }
        let fd_bytes = unsafe { proc_pidinfo(pid as c_int, libc::PROC_PIDLISTFDS, 0, std::ptr::null_mut(), 0) };
        if fd_bytes <= 0 {
            continue;
        }
        let fd_sz = std::mem::size_of::<libc::proc_fdinfo>();
        let cap = (fd_bytes as usize / fd_sz) + 16;
        let mut fds: Vec<libc::proc_fdinfo> = vec![unsafe { std::mem::zeroed() }; cap];
        let actual = unsafe {
            proc_pidinfo(
                pid as c_int,
                libc::PROC_PIDLISTFDS,
                0,
                fds.as_mut_ptr().cast::<c_void>(),
                (cap * fd_sz) as c_int,
            )
        };
        if actual <= 0 {
            continue;
        }
        let n = (actual as usize / fd_sz).min(cap);
        for fd in &fds[..n] {
            if fd.proc_fdtype != libc::PROX_FDTYPE_SOCKET as u32 {
                continue;
            }
            let mut sock = RawSocketFdInfo([0u8; SOCKET_FDINFO_SIZE]);
            let sock_sz = SOCKET_FDINFO_SIZE as c_int;
            let r = unsafe {
                proc_pidfdinfo(
                    pid as c_int,
                    fd.proc_fd,
                    PROC_PIDFDSOCKETINFO,
                    (&mut sock as *mut RawSocketFdInfo).cast::<c_void>(),
                    sock_sz,
                )
            };
            if r != sock_sz {
                continue;
            }
            let b = &sock.0;
            let soi_kind = i32::from_ne_bytes(b[OFFSET_SOI_KIND..OFFSET_SOI_KIND + 4].try_into().unwrap());
            if soi_kind != SOCKINFO_TCP && soi_kind != SOCKINFO_IN {
                continue;
            }
            let fport = i32::from_ne_bytes(b[OFFSET_INSI_FPORT..OFFSET_INSI_FPORT + 4].try_into().unwrap()) as u16;
            let lport = i32::from_ne_bytes(b[OFFSET_INSI_LPORT..OFFSET_INSI_LPORT + 4].try_into().unwrap()) as u16;
            if lport != want_lport || fport != want_fport {
                continue;
            }
            let vflag = b[OFFSET_INSI_VFLAG];
            if (vflag & INI_IPV4) != 0 {
                let faddr = u32::from_ne_bytes(b[OFFSET_INSI_FADDR4..OFFSET_INSI_FADDR4 + 4].try_into().unwrap());
                let laddr = u32::from_ne_bytes(b[OFFSET_INSI_LADDR4..OFFSET_INSI_LADDR4 + 4].try_into().unwrap());
                if faddr != loopback_be || laddr != loopback_be {
                    continue;
                }
            }
            return process_name_by_pid(pid).map(|name| crate::filter::process_key(&name));
        }
    }
    None
}

/// 查询系统中注册为可打开 `https://` 网页的所有浏览器（`process_key` 小写集合）。
pub fn registered_browsers() -> HashSet<String> {
    let mut out = HashSet::new();
    let probe = b"https://example.com";
    unsafe {
        let url = CFURLCreateWithBytes(
            std::ptr::null(),
            probe.as_ptr(),
            probe.len() as isize,
            K_CF_STRING_ENCODING_UTF8,
            std::ptr::null(),
        );
        if url.is_null() {
            return out;
        }
        let _u = CfGuard(url);
        let arr = LSCopyApplicationURLsForURL(url, 0xFFFF_FFFF);
        if arr.is_null() {
            return out;
        }
        let _a = CfGuard(arr);
        if CFGetTypeID(arr) != CFArrayGetTypeID() {
            return out;
        }
        let n = CFArrayGetCount(arr);
        for i in 0..n {
            let item = CFArrayGetValueAtIndex(arr, i);
            if item.is_null() {
                continue;
            }
            let cf_path = CFURLCopyFileSystemPath(item, 0 /* kCFURLPOSIXPathStyle */);
            if cf_path.is_null() {
                continue;
            }
            let _p = CfGuard(cf_path);
            if let Some(path) = cf_to_string(cf_path) {
                if let Some((name, _)) = app_identity_from_path(&path) {
                    let key = crate::filter::process_key(&name);
                    if !key.is_empty() {
                        out.insert(key);
                    }
                }
            }
        }
    }
    out
}

// ------------------------------------------------------------------ 应用元数据与图标提取

fn app_bundle_id(path: &str) -> Option<String> {
    let _pool = Pool::new();
    let bundle_path = outermost_app_bundle(path).unwrap_or(path);
    unsafe {
        let ns_path = rust_to_nsstring(bundle_path)?;
        let bundle = msg1_ptr(cls(b"NSBundle\0"), b"bundleWithPath:\0", ns_path);
        nsstring_to_rust(msg0(bundle, b"bundleIdentifier\0"))
    }
}

fn vendor_from_bundle_id(bundle_id: &str) -> String {
    let mut parts = bundle_id.split('.');
    let _tld = parts.next();
    match parts.next().unwrap_or("").to_ascii_lowercase().as_str() {
        "" => String::new(),
        "apple" => "Apple Inc.".into(),
        "google" => "Google LLC".into(),
        "microsoft" => "Microsoft Corporation".into(),
        "mozilla" => "Mozilla".into(),
        "jetbrains" => "JetBrains".into(),
        "tencent" => "Tencent".into(),
        "alibaba" | "dingtalk" => "Alibaba".into(),
        "bytedance" => "ByteDance".into(),
        other => other.to_string(),
    }
}

/// 读取 `.app` 包或可执行文件的本地化显示名称、产品名称与厂商信息。
pub fn file_about(path: &str) -> FileAbout {
    if path.is_empty() {
        return FileAbout::default();
    }
    let _pool = Pool::new();
    let target = outermost_app_bundle(path).unwrap_or(path);
    unsafe {
        let Some(ns_path) = rust_to_nsstring(target) else {
            return FileAbout::default();
        };
        let fm = msg0(cls(b"NSFileManager\0"), b"defaultManager\0");
        let disp = nsstring_to_rust(msg1_ptr(fm, b"displayNameAtPath:\0", ns_path))
            .map(|s| s.strip_suffix(".app").unwrap_or(&s).trim().to_string())
            .unwrap_or_default();

        let bundle = msg1_ptr(cls(b"NSBundle\0"), b"bundleWithPath:\0", ns_path);
        if bundle.is_null() {
            return FileAbout { description: disp, product: String::new(), company: String::new() };
        }
        let info = msg0(bundle, b"infoDictionary\0");
        let loc_info = msg0(bundle, b"localizedInfoDictionary\0");
        let dict_get = |d: *mut c_void, k: &str| -> Option<String> {
            if d.is_null() {
                return None;
            }
            let nk = rust_to_nsstring(k)?;
            nsstring_to_rust(msg1_ptr(d, b"objectForKey:\0", nk)).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
        };
        let loc_name = dict_get(loc_info, "CFBundleDisplayName")
            .or_else(|| dict_get(loc_info, "CFBundleName"))
            .or_else(|| dict_get(info, "CFBundleDisplayName"));
        let product = dict_get(info, "CFBundleName")
            .or_else(|| Path::new(target).file_stem().and_then(|s| s.to_str()).map(str::to_string))
            .unwrap_or_default();
        let bundle_id = nsstring_to_rust(msg0(bundle, b"bundleIdentifier\0")).unwrap_or_default();
        let company = dict_get(info, "NSHumanReadableCopyright")
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| vendor_from_bundle_id(&bundle_id));
        let description = if !disp.is_empty() {
            disp
        } else {
            loc_name.unwrap_or_else(|| product.clone())
        };
        FileAbout { description, product, company }
    }
}

pub fn file_description(path: &str) -> String {
    file_about(path).description
}

/// 提取应用图标为 `64x64` RGBA PNG 文件（通过 `CGImageForProposedRect` + `CGBitmapContext` 渲染，后台线程安全）。
pub fn extract_icon_png(app_path: &str, out: &Path) -> bool {
    if app_path.is_empty() || !Path::new(app_path).exists() {
        return false;
    }
    let _pool = Pool::new();
    const SIZE: usize = 64;
    let mut pixels = vec![0u8; SIZE * SIZE * 4];
    let drawn = unsafe {
        let Some(ns_path) = rust_to_nsstring(outermost_app_bundle(app_path).unwrap_or(app_path)) else {
            return false;
        };
        let ws = msg0(cls(b"NSWorkspace\0"), b"sharedWorkspace\0");
        let icon = msg1_ptr(ws, b"iconForFile:\0", ns_path);
        if icon.is_null() {
            return false;
        }
        let mut rect = CGRect { origin: CGPoint { x: 0.0, y: 0.0 }, size: CGSize { width: SIZE as f64, height: SIZE as f64 } };
        let cg_img_fn: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut CGRect, *mut c_void, *mut c_void) -> *mut c_void =
            std::mem::transmute(objc_msgSend as *const ());
        let cg_img = cg_img_fn(icon, sel(b"CGImageForProposedRect:context:hints:\0"), &mut rect, std::ptr::null_mut(), std::ptr::null_mut());
        if cg_img.is_null() {
            return false;
        }
        let space = CGColorSpaceCreateDeviceRGB();
        if space.is_null() {
            return false;
        }
        // kCGImageAlphaPremultipliedLast (1) | kCGBitmapByteOrder32Big (4 << 12) => 内存固定为 [R, G, B, A]
        let ctx = CGBitmapContextCreate(pixels.as_mut_ptr().cast(), SIZE, SIZE, 8, SIZE * 4, space, 1 | (4 << 12));
        CGColorSpaceRelease(space);
        if ctx.is_null() {
            return false;
        }
        let draw_rect = CGRect { origin: CGPoint { x: 0.0, y: 0.0 }, size: CGSize { width: SIZE as f64, height: SIZE as f64 } };
        CGContextDrawImage(ctx, draw_rect, cg_img);
        CGContextRelease(ctx);
        true
    };
    if !drawn || pixels.chunks_exact(4).all(|px| px[3] == 0) {
        return false;
    }
    // 解除预乘 Alpha，恢复真实 RGB 颜色以供前端图表提取主色调
    for px in pixels.chunks_exact_mut(4) {
        let a = px[3] as u32;
        if a > 0 && a < 255 {
            px[0] = ((px[0] as u32 * 255 + a / 2) / a).min(255) as u8;
            px[1] = ((px[1] as u32 * 255 + a / 2) / a).min(255) as u8;
            px[2] = ((px[2] as u32 * 255 + a / 2) / a).min(255) as u8;
        }
    }
    if let Some(dir) = out.parent() {
        if std::fs::create_dir_all(dir).is_err() {
            return false;
        }
    }
    let mut buf = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut buf, SIZE as u32, SIZE as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let Ok(mut writer) = enc.write_header() else { return false };
        if writer.write_image_data(&pixels).is_err() {
            return false;
        }
    }
    std::fs::write(out, buf).is_ok()
}

// ------------------------------------------------------------------ 闲置、锁屏、全屏与音频检测

/// 距离用户最后一次键盘/鼠标/触控板输入事件的毫秒数。
pub fn idle_millis() -> u64 {
    const COMBINED_SESSION_STATE: i32 = 0;
    const ANY_INPUT_EVENT: u32 = !0;
    let secs = unsafe { CGEventSourceSecondsSinceLastEventType(COMBINED_SESSION_STATE, ANY_INPUT_EVENT) };
    if !secs.is_finite() || secs <= 0.0 {
        0
    } else {
        (secs * 1000.0) as u64
    }
}

/// 单调递增毫秒计数。
pub fn tick_millis() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// 当前会话是否处于锁屏或切换到其他用户状态。
pub fn is_session_locked() -> bool {
    unsafe {
        let dict = CGSessionCopyCurrentDictionary();
        if dict.is_null() {
            return false;
        }
        let _g = CfGuard(dict);
        if CFGetTypeID(dict) != CFDictionaryGetTypeID() {
            return false;
        }
        if dict_bool(dict, "CGSSessionScreenIsLocked") == Some(true) {
            return true;
        }
        if dict_bool(dict, "kCGSSessionOnConsoleKey") == Some(false) {
            return true;
        }
        false
    }
}

/// 当前前台应用是否处于全屏显示状态（全屏观看视频或全屏游戏时防止误判离开）。
pub fn is_fullscreen() -> bool {
    let _pool = Pool::new();
    unsafe {
        let main = CGDisplayBounds(CGMainDisplayID());
        if main.size.width <= 0.0 || main.size.height <= 0.0 {
            return false;
        }
        let ws = msg0(cls(b"NSWorkspace\0"), b"sharedWorkspace\0");
        let front = msg0(ws, b"frontmostApplication\0");
        let pid = msg_i32(front, b"processIdentifier\0");
        if pid <= 0 {
            return false;
        }
        on_screen_windows().iter().any(|w| {
            w.pid == pid as u32
                && w.alpha > 0.05
                && w.bounds.size.width >= main.size.width - 2.0
                && w.bounds.size.height >= main.size.height - 2.0
        })
    }
}

const K_AUDIO_OBJECT_SYSTEM_OBJECT: u32 = 1;
const K_AUDIO_SCOPE_GLOBAL: u32 = u32::from_be_bytes(*b"glob");
const K_AUDIO_DEFAULT_OUTPUT_DEVICE: u32 = u32::from_be_bytes(*b"dOut");
const K_AUDIO_DEVICE_IS_RUNNING_SOMEWHERE: u32 = u32::from_be_bytes(*b"gone");
const K_AUDIO_PROCESS_OBJECT_LIST: u32 = u32::from_be_bytes(*b"prs#");
const K_AUDIO_PROCESS_PID: u32 = u32::from_be_bytes(*b"ppid");
const K_AUDIO_PROCESS_IS_RUNNING_OUTPUT: u32 = u32::from_be_bytes(*b"piro");

/// 系统音频输出检测器（自动跟随默认输出设备切换，如扬声器 / AirPods）。
#[derive(Default)]
pub struct AudioMeter;

impl AudioMeter {
    pub fn new() -> Self {
        Self
    }

    pub fn is_playing(&mut self) -> bool {
        unsafe {
            let mut dev: u32 = 0;
            let mut sz = std::mem::size_of::<u32>() as u32;
            let addr_dev = AudioObjectPropertyAddress {
                selector: K_AUDIO_DEFAULT_OUTPUT_DEVICE,
                scope: K_AUDIO_SCOPE_GLOBAL,
                element: 0,
            };
            if AudioObjectGetPropertyData(
                K_AUDIO_OBJECT_SYSTEM_OBJECT,
                &addr_dev,
                0,
                std::ptr::null(),
                &mut sz,
                (&mut dev as *mut u32).cast(),
            ) != 0
                || dev == 0
            {
                return false;
            }
            let mut running: u32 = 0;
            let mut rsz = std::mem::size_of::<u32>() as u32;
            let addr_run = AudioObjectPropertyAddress {
                selector: K_AUDIO_DEVICE_IS_RUNNING_SOMEWHERE,
                scope: K_AUDIO_SCOPE_GLOBAL,
                element: 0,
            };
            AudioObjectGetPropertyData(dev, &addr_run, 0, std::ptr::null(), &mut rsz, (&mut running as *mut u32).cast()) == 0
                && running != 0
        }
    }
}

/// 按进程粒度的音频输出会话检测器（CoreAudio Process Object API，支持 macOS 14.2+）。
#[derive(Default)]
pub struct AudioSessions;

impl AudioSessions {
    pub fn new() -> Self {
        Self
    }

    /// 返回当前正在播放音频的所有进程 PID。
    pub fn playing(&mut self) -> Vec<u32> {
        let mut out = Vec::new();
        unsafe {
            let addr_list = AudioObjectPropertyAddress {
                selector: K_AUDIO_PROCESS_OBJECT_LIST,
                scope: K_AUDIO_SCOPE_GLOBAL,
                element: 0,
            };
            let mut byte_sz: u32 = 0;
            if AudioObjectGetPropertyDataSize(K_AUDIO_OBJECT_SYSTEM_OBJECT, &addr_list, 0, std::ptr::null(), &mut byte_sz) != 0
                || byte_sz == 0
            {
                return out;
            }
            let count = byte_sz as usize / std::mem::size_of::<u32>();
            let mut objs = vec![0u32; count];
            if AudioObjectGetPropertyData(
                K_AUDIO_OBJECT_SYSTEM_OBJECT,
                &addr_list,
                0,
                std::ptr::null(),
                &mut byte_sz,
                objs.as_mut_ptr().cast(),
            ) != 0
            {
                return out;
            }
            let actual = byte_sz as usize / std::mem::size_of::<u32>();
            let addr_run = AudioObjectPropertyAddress {
                selector: K_AUDIO_PROCESS_IS_RUNNING_OUTPUT,
                scope: K_AUDIO_SCOPE_GLOBAL,
                element: 0,
            };
            let addr_pid = AudioObjectPropertyAddress {
                selector: K_AUDIO_PROCESS_PID,
                scope: K_AUDIO_SCOPE_GLOBAL,
                element: 0,
            };
            for &obj in &objs[..actual.min(objs.len())] {
                let mut running: u32 = 0;
                let mut rsz = std::mem::size_of::<u32>() as u32;
                if AudioObjectGetPropertyData(obj, &addr_run, 0, std::ptr::null(), &mut rsz, (&mut running as *mut u32).cast()) != 0
                    || running == 0
                {
                    continue;
                }
                let mut pid: i32 = 0;
                let mut psz = std::mem::size_of::<i32>() as u32;
                if AudioObjectGetPropertyData(obj, &addr_pid, 0, std::ptr::null(), &mut psz, (&mut pid as *mut i32).cast()) == 0
                    && pid > 0
                {
                    out.push(pid as u32);
                }
            }
        }
        out
    }
}

// ------------------------------------------------------------------ 机器标识、系统信息、代理与字体

/// 读取硬件 `IOPlatformUUID`（用于区分不同 Mac 的合并账本与本地密钥派生）。
pub fn machine_uuid() -> String {
    unsafe {
        let Some(cls_name) = CString::new("IOPlatformExpertDevice").ok() else { return String::new() };
        let matching = IOServiceMatching(cls_name.as_ptr());
        if matching.is_null() {
            return String::new();
        }
        // IOServiceGetMatchingService 会消费 matching 字典引用
        let service = IOServiceGetMatchingService(0, matching);
        if service == 0 {
            return String::new();
        }
        let res = if let Some(key) = cf_str("IOPlatformUUID") {
            let prop = IORegistryEntryCreateCFProperty(service, key.0, std::ptr::null(), 0);
            if prop.is_null() {
                String::new()
            } else {
                let _g = CfGuard(prop);
                cf_to_string(prop).unwrap_or_default()
            }
        } else {
            String::new()
        };
        IOObjectRelease(service);
        res
    }
}

/// 读取计算机名称（用于备份文件命名与合并来源识别）。
pub fn computer_name() -> String {
    unsafe {
        let s = SCDynamicStoreCopyComputerName(std::ptr::null(), std::ptr::null_mut());
        if !s.is_null() {
            let _g = CfGuard(s);
            if let Some(name) = cf_to_string(s).filter(|n| !n.trim().is_empty()) {
                return name;
            }
        }
        let mut buf = [0u8; 256];
        if libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) == 0 {
            let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            let host = String::from_utf8_lossy(&buf[..end]);
            return host.strip_suffix(".local").unwrap_or(&host).to_string();
        }
    }
    "Mac".into()
}

/// 查询目录所在卷的可用磁盘空间（字节）。
pub fn free_bytes(dir: &Path) -> Option<u64> {
    let mut check = Some(dir);
    while let Some(p) = check {
        if p.exists() {
            let c = CString::new(p.to_string_lossy().as_bytes()).ok()?;
            let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
            if unsafe { libc::statvfs(c.as_ptr(), &mut st) } == 0 {
                let block = if st.f_frsize > 0 { st.f_frsize as u64 } else { st.f_bsize as u64 };
                return Some((st.f_bavail as u64).saturating_mul(block));
            }
            return None;
        }
        check = p.parent();
    }
    None
}

/// 读取 macOS 系统版本字符串（如 `macOS Version 27.2 (Build 26B118) arm64`）。
pub fn os_version() -> String {
    let _pool = Pool::new();
    unsafe {
        let info = msg0(cls(b"NSProcessInfo\0"), b"processInfo\0");
        let ver = nsstring_to_rust(msg0(info, b"operatingSystemVersionString\0")).unwrap_or_default();
        if ver.is_empty() {
            format!("macOS ({})", std::env::consts::ARCH)
        } else {
            format!("macOS {ver} ({})", std::env::consts::ARCH)
        }
    }
}

/// 读取系统首选界面语言，映射为 `i18n::resolve` 识别的 LANGID（简体中文 `0x0804`，其余默认英语 `0x0409`）。
pub fn ui_langid() -> u16 {
    unsafe {
        let arr = CFLocaleCopyPreferredLanguages();
        if arr.is_null() {
            return 0x0409;
        }
        let _g = CfGuard(arr);
        if CFGetTypeID(arr) == CFArrayGetTypeID() && CFArrayGetCount(arr) > 0 {
            if let Some(first) = cf_to_string(CFArrayGetValueAtIndex(arr, 0)) {
                let lower = first.to_ascii_lowercase();
                if lower.starts_with("zh") {
                    return 0x0804;
                }
            }
        }
    }
    0x0409
}

/// 读取 macOS 系统网络设置中的 HTTP/HTTPS 代理 `(server, semicolon_separated_exceptions)`。
pub fn system_proxy() -> Option<(String, String)> {
    unsafe {
        let dict = SCDynamicStoreCopyProxies(std::ptr::null());
        if dict.is_null() {
            return None;
        }
        let _g = CfGuard(dict);
        if CFGetTypeID(dict) != CFDictionaryGetTypeID() {
            return None;
        }
        let pick_proto = |enable_k: &str, host_k: &str, port_k: &str| -> Option<String> {
            if dict_bool(dict, enable_k) != Some(true) {
                return None;
            }
            let host = dict_str(dict, host_k)?.trim().to_string();
            let port = dict_i64(dict, port_k).unwrap_or(0);
            (!host.is_empty() && port > 0).then(|| format!("http://{host}:{port}"))
        };
        let server = pick_proto("HTTPSEnable", "HTTPSProxy", "HTTPSPort")
            .or_else(|| pick_proto("HTTPEnable", "HTTPProxy", "HTTPPort"))?;
        let mut except = Vec::new();
        if let Some(k) = cf_str("ExceptionsList") {
            let arr = CFDictionaryGetValue(dict, k.0);
            if !arr.is_null() && CFGetTypeID(arr) == CFArrayGetTypeID() {
                for i in 0..CFArrayGetCount(arr) {
                    if let Some(s) = cf_to_string(CFArrayGetValueAtIndex(arr, i)) {
                        if !s.trim().is_empty() {
                            except.push(s);
                        }
                    }
                }
            }
        }
        Some((server, except.join(";")))
    }
}

/// 枚举系统中已安装的所有字体族：返回 `(英文族名, 当前界面语言本地化名称)` 列表。
pub fn installed_fonts() -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    unsafe {
        let arr = CTFontManagerCopyAvailableFontFamilyNames();
        if arr.is_null() {
            return out;
        }
        let _g = CfGuard(arr);
        if CFGetTypeID(arr) != CFArrayGetTypeID() {
            return out;
        }
        let Some(family_key) = cf_str("CTFontFamilyNameAttribute") else { return out };
        // CoreText `kCTFontFamilyNameKey` 对应 OpenType name table key "family"
        let ot_family = cf_str("family").unwrap_or(family_key);
        let n = CFArrayGetCount(arr);
        for i in 0..n {
            let item = CFArrayGetValueAtIndex(arr, i);
            let Some(name) = cf_to_string(item).map(|s| s.trim().to_string()) else { continue };
            if name.is_empty() || name.starts_with('.') || !seen.insert(name.to_lowercase()) {
                continue;
            }
            let mut label = name.clone();
            let font = CTFontCreateWithName(item, 12.0, std::ptr::null());
            if !font.is_null() {
                let _fg = CfGuard(font);
                let loc = CTFontCopyLocalizedName(font, ot_family.0, std::ptr::null_mut());
                if !loc.is_null() {
                    let _lg = CfGuard(loc);
                    if let Some(l) = cf_to_string(loc).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
                        label = l;
                    }
                }
            }
            out.push((name, label));
        }
    }
    out
}

/// 发送 macOS 原生系统通知。
/// 使用 `osascript` 的 `display notification` 以兼容未签名开发态二进制与 `.app` 打包形态（避免未打包进程调用 `UNUserNotificationCenter` 触发异常崩溃）。
pub fn show_notification(title: &str, body: &str) -> Result<(), String> {
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!("display notification \"{}\" with title \"{}\"", esc(body), esc(title));
    match std::process::Command::new("osascript").args(["-e", &script]).output() {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(String::from_utf8_lossy(&o.stderr).trim().to_string()),
        Err(e) => Err(e.to_string()),
    }
}

/// 读取 `~/Library/LaunchAgents` 下的开机自启动项（配合 `tauri-plugin-autostart` 的 `LaunchAgent` 模式）。
pub fn read_launch_agents(name: &str) -> std::io::Result<Vec<crate::autostart::RunEntry>> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return Ok(Vec::new());
    };
    let agents = home.join("Library").join("LaunchAgents");
    let mut candidates = vec![agents.join("io.github.woijfwefw.tai.plist")];
    if !name.is_empty() && name != "io.github.woijfwefw.tai" {
        candidates.push(agents.join(format!("{name}.plist")));
    }
    let mut out = Vec::new();
    for plist in candidates {
        if !plist.is_file() {
            continue;
        }
        let xml = std::fs::read_to_string(&plist)?;
        if let Some(entry) = parse_launch_agent_plist(&xml) {
            out.push(entry);
        }
    }
    Ok(out)
}

pub(crate) fn parse_launch_agent_plist(xml: &str) -> Option<crate::autostart::RunEntry> {
    let args_pos = xml.find("<key>ProgramArguments</key>")?;
    let after_key = &xml[args_pos + "<key>ProgramArguments</key>".len()..];
    let arr_start = after_key.find("<array>")? + "<array>".len();
    let arr_end = after_key[arr_start..].find("</array>")? + arr_start;
    let arr = &after_key[arr_start..arr_end];
    let s_start = arr.find("<string>")? + "<string>".len();
    let s_end = arr[s_start..].find("</string>")? + s_start;
    let exe = arr[s_start..s_end]
        .trim()
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'");
    if exe.is_empty() {
        return None;
    }
    let run_at_load = if let Some(pos) = xml.find("<key>RunAtLoad</key>") {
        let rest = xml[pos + "<key>RunAtLoad</key>".len()..].trim_start();
        !rest.starts_with("<false/>")
    } else {
        true
    };
    let disabled = if let Some(pos) = xml.find("<key>Disabled</key>") {
        let rest = xml[pos + "<key>Disabled</key>".len()..].trim_start();
        rest.starts_with("<true/>")
    } else {
        false
    };
    let approval = Some(if !run_at_load || disabled { 1 } else { 2 });
    Some(crate::autostart::RunEntry {
        command: format!("\"{exe}\""),
        approval,
        machine: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_outermost_app_bundles() {
        assert_eq!(
            app_identity_from_path("/Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Framework.framework/Helpers/Google Chrome Helper.app/Contents/MacOS/Google Chrome Helper"),
            Some(("Google Chrome".into(), "/Applications/Google Chrome.app".into()))
        );
        assert_eq!(
            app_identity_from_path("/Applications/Visual Studio Code.app/Contents/MacOS/Electron"),
            Some(("Visual Studio Code".into(), "/Applications/Visual Studio Code.app".into()))
        );
        assert_eq!(
            app_identity_from_path("/opt/homebrew/bin/nvim"),
            Some(("nvim".into(), "/opt/homebrew/bin/nvim".into()))
        );
    }

    #[test]
    fn finds_the_program_at_the_other_end() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let c = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let (ours, theirs) = (l.local_addr().unwrap().port(), c.local_addr().unwrap().port());
        let me = crate::filter::process_key(&process_name_by_pid(std::process::id()).unwrap());
        assert_eq!(local_peer(ours, theirs), Some(me));
        drop((c, l));
        assert_eq!(local_peer(1, 1), None);
    }

    #[test]
    fn reads_own_process_and_system_facts() {
        let pid = std::process::id();
        let p = process_path(pid).unwrap();
        assert!(!p.is_empty());
        assert!(process_name_by_pid(pid).is_some());
        assert!(running_process_names().len() > 3);
        assert!(!machine_uuid().is_empty());
        assert!(!computer_name().is_empty());
        assert!(free_bytes(Path::new("/tmp")).unwrap() > 1_000_000);
        assert!(os_version().contains("macOS"));
        let _ = (idle_millis(), tick_millis(), is_session_locked(), is_fullscreen());
        let mut meter = AudioMeter::new();
        let _ = meter.is_playing();
        let mut sessions = AudioSessions::new();
        let _ = sessions.playing();
        assert!(!installed_fonts().is_empty());
    }

    #[test]
    fn extracts_safari_or_finder_metadata_and_icon() {
        let finder = "/System/Library/CoreServices/Finder.app";
        if !Path::new(finder).exists() {
            return;
        }
        let about = file_about(finder);
        assert!(!about.description.is_empty() && !about.product.is_empty(), "{about:?}");
        let dir = tempfile::tempdir().unwrap();
        let icon = dir.path().join("finder.png");
        assert!(extract_icon_png(finder, &icon));
        assert!(std::fs::metadata(&icon).unwrap().len() > 100);
    }

    #[test]
    fn parses_launch_agent_plist() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
  <key>Label</key><string>io.github.woijfwefw.tai</string>
  <key>ProgramArguments</key>
  <array>
    <string>/Applications/Tai.app/Contents/MacOS/tai-app</string>
    <string>--selfStart</string>
  </array>
  <key>RunAtLoad</key><true/>
</dict></plist>"#;
        let e = parse_launch_agent_plist(xml).unwrap();
        assert!(!e.is_disabled());
        assert!(e.starts(Path::new("/Applications/Tai.app/Contents/MacOS/tai-app")));
    }
}
