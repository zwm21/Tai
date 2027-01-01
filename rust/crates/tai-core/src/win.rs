//! Win32 queries used by the tracker. Everything here is a thin, panic-free wrapper:
//! failures return `None`/defaults so a weird window never stops tracking.

#![allow(clippy::upper_case_acronyms)]

use std::collections::HashMap;
use std::ffi::c_void;
use std::path::Path;

use windows::core::{BOOL, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, MAX_PATH, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, SelectObject, BITMAP, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::RemoteDesktop::{
    ProcessIdToSessionId, WTSEnumerateProcessesW, WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfoEx,
    WTSINFOEXW, WTS_CURRENT_SESSION, WTS_PROCESS_INFOW, WTS_SESSIONSTATE_LOCK,
};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{
    GetCurrentProcessId, GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, EnumChildWindows, GetAncestor, GetClassNameW, GetCursorPos, GetForegroundWindow, GetIconInfo, GetWindow,
    GetWindowLongW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, PrivateExtractIconsW, WindowFromPoint, GA_ROOT, GA_ROOTOWNER, GWL_EXSTYLE, GW_HWNDNEXT, HICON,
    ICONINFO, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};

use crate::filter::Filter;
use crate::session::PadState;

/// The app owning the foreground window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForegroundApp {
    pub pid: u32,
    /// Process name without `.exe` (C#: `Process.ProcessName`).
    pub process: String,
    pub exe_path: String,
    /// Shell components (desktop, taskbar, start menu...) and our own windows are not tracked.
    pub is_system: bool,
    /// The top-level window, for [`window_title`]; of a UWP app its frame.
    pub hwnd: isize,
}

const SYS_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "NotifyIconOverflowWindow",
    "XamlExplorerHostIslandWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "Shell_InputSwitchTopLevelWindow",
    "LockScreenControllerProxyWindow",
    "ForegroundStaging",
    "DV2ControlHost",
    "Button",
    "tooltips_class32",
    "IME",
    "MSCTFIME UI",
];

const SYS_PROCESSES: &[&str] = &[
    "ShellExperienceHost",
    "StartMenuExperienceHost",
    "SearchHost",
    "SearchApp",
    "LockApp",
    "TextInputHost",
    "chsime",
    "ctfmon",
];

/// Maximum user idle time (ms) during which a cursor-hovered `WS_EX_NOACTIVATE` topmost panel counts as active (#463).
pub const NOACTIVATE_ACTIVE_MS: u64 = 15_000;

/// The app the foreground time belongs to. An active topmost `WS_EX_NOACTIVATE` popup panel under the cursor (such as
/// Quicker's action panel, #463) takes precedence while the user interacts with it; otherwise an overlay in front
/// (invisible, DWM-cloaked, zero-size or click-through window, or a process on the overlay list: frame generation, GPU
/// driver overlays) passes the time on to the first normal top-level window below it (discussions #368, #410); None when
/// there is none.
pub fn foreground_app(filter: &Filter) -> Option<ForegroundApp> {
    unsafe {
        let fg = GetForegroundWindow();
        if let Some(panel) = noactivate_at_cursor(fg, filter) {
            return Some(panel);
        }
        if fg.0.is_null() {
            return None;
        }
        let app = app_of_window(fg)?;
        if !is_passthrough(&window_traits(fg), filter.is_overlay_process(&app.process)) {
            return Some(app);
        }
        let mut h = fg;
        for _ in 0..MAX_OVERLAY_WALK {
            h = GetWindow(h, GW_HWNDNEXT).ok()?;
            if !IsWindowVisible(h).as_bool() || !is_normal_target(&window_traits(h)) {
                continue;
            }
            let Some(below) = app_of_window(h) else { continue };
            // A normal window of the same process counts: the one in front may be the app's own hidden helper window.
            if filter.is_overlay_process(&below.process) {
                continue;
            }
            return Some(below);
        }
        None
    }
}

/// Topmost non-activating popup panel (`WS_EX_NOACTIVATE | WS_EX_TOPMOST`) under the pointer (#463). Popups belonging
/// to the foreground process itself are skipped so the foreground window keeps its own title.
unsafe fn noactivate_at_cursor(fg: HWND, filter: &Filter) -> Option<ForegroundApp> {
    let idle = idle_millis();
    if idle >= NOACTIVATE_ACTIVE_MS {
        return None;
    }
    let mut pt = POINT::default();
    GetCursorPos(&mut pt).ok()?;
    let hit = WindowFromPoint(pt);
    if hit.0.is_null() {
        return None;
    }
    let root = GetAncestor(hit, GA_ROOT);
    if root.0.is_null() || root == fg {
        return None;
    }
    if !fg.0.is_null() && window_pid(root) == window_pid(fg) {
        return None;
    }
    let traits = window_traits(root);
    if !traits.noactivate || !traits.topmost {
        return None;
    }
    let app = app_of_window(root)?;
    if app.is_system || !is_noactivate_panel(&traits, filter.is_overlay_process(&app.process), idle) {
        return None;
    }
    Some(app)
}

/// Top-level windows looked at below an overlay before giving up.
const MAX_OVERLAY_WALK: usize = 1024;

/// What decides whether a top-level window is an overlay, a normal window, or an interactive non-activating panel.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WinTraits {
    pub visible: bool,
    /// Hidden by DWM (`DWMWA_CLOAKED`: other virtual desktop, suspended UWP app, some overlays).
    pub cloaked: bool,
    /// Zero width or height.
    pub empty: bool,
    /// `WS_EX_TRANSPARENT | WS_EX_LAYERED`: mouse input goes through it.
    pub click_through: bool,
    pub tool: bool,
    pub minimized: bool,
    /// `WS_EX_NOACTIVATE`: clicking it leaves `GetForegroundWindow()` on the target app (#463).
    pub noactivate: bool,
    /// `WS_EX_TOPMOST`.
    pub topmost: bool,
}

/// The foreground window does not own its time: it is invisible, cloaked, empty, click-through, or belongs to an
/// overlay process.
pub fn is_passthrough(w: &WinTraits, overlay_process: bool) -> bool {
    overlay_process || !w.visible || w.cloaked || w.empty || w.click_through
}

/// A window below an overlay that can take its time: visible, on screen, takes input, not a tool window.
pub fn is_normal_target(w: &WinTraits) -> bool {
    w.visible && !w.cloaked && !w.empty && !w.click_through && !w.tool && !w.minimized
}

/// A visible topmost `WS_EX_NOACTIVATE` popup panel under the cursor while the user is active (#463).
pub fn is_noactivate_panel(w: &WinTraits, overlay_process: bool, idle_ms: u64) -> bool {
    idle_ms < NOACTIVATE_ACTIVE_MS && w.noactivate && w.topmost && !w.minimized && !is_passthrough(w, overlay_process)
}

pub(crate) fn window_traits(hwnd: HWND) -> WinTraits {
    unsafe {
        let mut cloaked = 0u32;
        let cloaked = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut c_void, 4).is_ok() && cloaked != 0;
        let mut r = RECT::default();
        let empty = GetWindowRect(hwnd, &mut r).is_ok() && (r.right <= r.left || r.bottom <= r.top);
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        let through = WS_EX_TRANSPARENT.0 | WS_EX_LAYERED.0;
        WinTraits {
            visible: IsWindowVisible(hwnd).as_bool(),
            cloaked,
            empty,
            click_through: ex & through == through,
            tool: ex & WS_EX_TOOLWINDOW.0 != 0,
            minimized: IsIconic(hwnd).as_bool(),
            noactivate: ex & WS_EX_NOACTIVATE.0 != 0,
            topmost: ex & WS_EX_TOPMOST.0 != 0,
        }
    }
}

/// The app owning a top-level window (UWP frames resolved to the hosted app).
unsafe fn app_of_window(hwnd: HWND) -> Option<ForegroundApp> {
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 {
        return None;
    }
    let (mut proc_name, mut exe) = process_identity(pid)?;
    let mut real_pid = pid;

    // UWP apps are hosted by ApplicationFrameHost; the real app owns a child window.
    if proc_name.eq_ignore_ascii_case("ApplicationFrameHost") {
        if let Some(child) = uwp_child_pid(hwnd, pid) {
            if let Some(p) = process_path(child) {
                exe = p;
                proc_name = stem(&exe);
                real_pid = child;
            }
        }
    }

    let is_system = if pid == GetCurrentProcessId() {
        true
    } else if proc_name.eq_ignore_ascii_case("explorer") {
        let class = class_name(hwnd);
        if class.is_empty() {
            GetWindowTextLengthW(hwnd) <= 0
        } else {
            SYS_CLASSES.contains(&class.as_str())
        }
    } else {
        SYS_PROCESSES.iter().any(|s| s.eq_ignore_ascii_case(&proc_name))
    };

    Some(ForegroundApp { pid: real_pid, process: proc_name, exe_path: exe, is_system, hwnd: hwnd.0 as isize })
}

/// The title of a window; of a dialog or a window without a title that of the window it belongs to. Empty for our own
/// windows: reading those sends a message to our own main thread, which may be waiting for this one.
pub fn window_title(hwnd: isize) -> String {
    let h = HWND(hwnd as *mut c_void);
    unsafe {
        let pid = window_pid(h);
        if pid == 0 || pid == GetCurrentProcessId() {
            return String::new();
        }
        let title = window_text(h);
        if !title.is_empty() && class_name(h) != "#32770" {
            return title;
        }
        let owner = GetAncestor(h, GA_ROOTOWNER);
        if owner == h || !IsWindowVisible(owner).as_bool() || window_pid(owner) != pid {
            return title;
        }
        let above = window_text(owner);
        if above.trim().is_empty() { title } else { above }
    }
}

/// `GetWindowTextW` takes the text of other programs' windows from Windows itself, so a program that hangs does not
/// hold us up (`WM_GETTEXT` would).
fn window_text(hwnd: HWND) -> String {
    let mut buf = [0u16; 512];
    let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn window_pid(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid
}

/// The browsers installed on this PC, as [`crate::filter::process_key`]s: those Windows can offer as the default one.
pub fn registered_browsers() -> std::collections::HashSet<String> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ,
    };
    let mut out = std::collections::HashSet::new();
    for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let mut key = HKEY::default();
        unsafe {
            if RegOpenKeyExW(root, &HSTRING::from(r"SOFTWARE\Clients\StartMenuInternet"), None, KEY_READ, &mut key).is_err() {
                continue;
            }
            for i in 0..100 {
                let mut name = [0u16; 256];
                if RegEnumKeyW(key, i, Some(&mut name)).is_err() {
                    break;
                }
                let name = String::from_utf16_lossy(&name);
                let command = HSTRING::from(format!(r"{}\shell\open\command", name.trim_end_matches('\0')));
                let mut buf = [0u16; 1024];
                let mut size = std::mem::size_of_val(&buf) as u32;
                if RegGetValueW(key, &command, None, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut size)).is_ok() {
                    let text = String::from_utf16_lossy(&buf[..(size as usize / 2).min(buf.len())]);
                    out.extend(program_of(text.trim_end_matches('\0')));
                }
            }
            let _ = RegCloseKey(key);
        }
    }
    out
}

/// The program that is connected from its port `theirs` to the port `ours` on this PC (IPv4), as a
/// [`crate::filter::process_key`].
pub fn local_peer(ours: u16, theirs: u16) -> Option<String> {
    use windows::Win32::NetworkManagement::IpHelper::{GetExtendedTcpTable, TCP_TABLE_OWNER_PID_CONNECTIONS};
    const AF_INET: u32 = 2;
    // The number of rows, then six numbers for each: state, local address and port, remote address and port, process.
    let mut table = vec![0u32; 4096];
    let mut filled = false;
    for _ in 0..4 {
        let mut size = std::mem::size_of_val(&table[..]) as u32;
        let r = unsafe { GetExtendedTcpTable(Some(table.as_mut_ptr().cast()), &mut size, false, AF_INET, TCP_TABLE_OWNER_PID_CONNECTIONS, 0) };
        filled = r == 0;
        if filled {
            break;
        }
        // Too small: with some room for connections made meanwhile.
        table = vec![0; size as usize / 4 + 600];
    }
    let port = |v: u32| u16::from_be(v as u16);
    let (rows, table) = table.split_first().filter(|_| filled)?;
    let row = table.chunks_exact(6).take(*rows as usize).find(|r| port(r[2]) == theirs && port(r[4]) == ours && r[1] == r[3])?;
    Some(crate::filter::process_key(&process_identity(row[5])?.0))
}

/// The program a command line starts, as a [`crate::filter::process_key`].
fn program_of(command: &str) -> Option<String> {
    let c = command.trim();
    let path = match c.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => c.split(" -").next()?.split(" /").next()?.trim(),
    };
    Some(crate::filter::process_key(&stem(path))).filter(|k| !k.is_empty())
}

/// `(name without .exe, full path)` of a process. When the process cannot be opened (elevated or anti-cheat
/// protected games, #99) the name comes from a process snapshot and the path is empty.
pub(crate) fn process_identity(pid: u32) -> Option<(String, String)> {
    if let Some(p) = process_path(pid) {
        return Some((stem(&p), p));
    }
    let name = snapshot_name(pid)?;
    Some((name, String::new()))
}

/// Snapshot names of unreadable processes, cached per pid for a minute (the foreground game is asked every second).
fn snapshot_name(pid: u32) -> Option<String> {
    use std::cell::RefCell;
    thread_local! {
        static CACHE: RefCell<Option<(u32, String, u64)>> = const { RefCell::new(None) };
    }
    let now = tick_millis();
    if let Some(n) = CACHE.with_borrow(|c| c.as_ref().filter(|(p, _, at)| *p == pid && now.saturating_sub(*at) < 60_000).map(|(_, n, _)| n.clone())) {
        return Some(n);
    }
    let name = process_name_by_pid(pid)?;
    CACHE.with_borrow_mut(|c| *c = Some((pid, name.clone(), now)));
    Some(name)
}

/// Image name (without `.exe`) of a process from a Toolhelp32 snapshot: works when `OpenProcess` is denied.
pub fn process_name_by_pid(pid: u32) -> Option<String> {
    let mut found = None;
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snap, &mut e).is_ok() {
            loop {
                if e.th32ProcessID == pid {
                    let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                    found = Some(stem(&String::from_utf16_lossy(&e.szExeFile[..n])));
                    break;
                }
                if Process32NextW(snap, &mut e).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    found.filter(|n| !n.is_empty())
}

fn stem(path: &str) -> String {
    Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Full image path of a process (works for elevated processes with limited rights).
pub fn process_path(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 32_768];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        if !ok || len == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// Whether `pid` still refers to a running process (handles open process handles that have already exited).
pub(crate) fn pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    const STILL_ACTIVE: u32 = 259;
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut code = 0u32;
            let ok = GetExitCodeProcess(h, &mut code).is_ok();
            let _ = CloseHandle(h);
            return ok && code == STILL_ACTIVE;
        }
    }
    process_name_by_pid(pid).is_some()
}

fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

struct ChildSearch {
    owner: u32,
    found: u32,
}

unsafe extern "system" fn enum_child(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let s = &mut *(lparam.0 as *mut ChildSearch);
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid != 0 && pid != s.owner {
        s.found = pid;
        return BOOL(0);
    }
    BOOL(1)
}

fn uwp_child_pid(hwnd: HWND, owner: u32) -> Option<u32> {
    let mut s = ChildSearch { owner, found: 0 };
    unsafe {
        let _ = EnumChildWindows(Some(hwnd), Some(enum_child), LPARAM(&mut s as *mut _ as isize));
    }
    (s.found != 0).then_some(s.found)
}

/// `FileDescription` from the executable's version resource (C#: `FileVersionInfo.FileDescription`).
pub fn file_description(path: &str) -> String {
    file_about(path).description
}

/// What an executable says about itself.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FileAbout {
    pub description: String,
    pub product: String,
    pub company: String,
}

/// The version resource of an executable; empty texts for what it does not have.
pub fn file_about(path: &str) -> FileAbout {
    unsafe {
        let wide = to_wide(path);
        let size = GetFileVersionInfoSizeW(PCWSTR(wide.as_ptr()), None);
        if size == 0 {
            return FileAbout::default();
        }
        let mut data = vec![0u8; size as usize];
        if GetFileVersionInfoW(PCWSTR(wide.as_ptr()), None, size, data.as_mut_ptr() as *mut c_void).is_err() {
            return FileAbout::default();
        }
        // Read the first language/codepage pair, then fall back to common ones.
        let mut langs: Vec<(u16, u16)> = Vec::new();
        let mut ptr: *mut c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let q = to_wide(r"\VarFileInfo\Translation");
        if VerQueryValueW(data.as_ptr() as *const c_void, PCWSTR(q.as_ptr()), &mut ptr, &mut len).as_bool() && len >= 4 {
            let pairs = std::slice::from_raw_parts(ptr as *const u16, (len / 2) as usize);
            for c in pairs.chunks_exact(2) {
                langs.push((c[0], c[1]));
            }
        }
        langs.extend([(0x0409, 0x04B0), (0x0409, 0x04E4), (0x0804, 0x04B0), (0x0000, 0x04B0)]);
        let text = |name: &str| {
            for (lang, cp) in &langs {
                let key = to_wide(&format!(r"\StringFileInfo\{lang:04x}{cp:04x}\{name}"));
                let mut p: *mut c_void = std::ptr::null_mut();
                let mut l = 0u32;
                if VerQueryValueW(data.as_ptr() as *const c_void, PCWSTR(key.as_ptr()), &mut p, &mut l).as_bool() && l > 1 {
                    let s = std::slice::from_raw_parts(p as *const u16, l as usize);
                    let s = String::from_utf16_lossy(s);
                    let s = s.trim_end_matches('\0').trim().to_string();
                    if !s.is_empty() {
                        return s;
                    }
                }
            }
            String::new()
        };
        FileAbout { description: text("FileDescription"), product: text("ProductName"), company: text("CompanyName") }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Names (without `.exe`) of all running processes.
pub fn running_process_names() -> Vec<String> {
    processes().into_iter().map(|p| p.1).collect()
}

fn session_of(pid: u32) -> Option<u32> {
    let mut id = 0;
    unsafe { ProcessIdToSessionId(pid, &mut id) }.ok().map(|_| id)
}

/// Windows session by process id, of all processes: [`session_of`] says nothing about one that cannot be opened.
fn process_sessions() -> HashMap<u32, u32> {
    let mut out = HashMap::new();
    unsafe {
        let (mut list, mut n): (*mut WTS_PROCESS_INFOW, u32) = (std::ptr::null_mut(), 0);
        if WTSEnumerateProcessesW(None, 0, 1, &mut list, &mut n).is_ok() && !list.is_null() {
            out.extend(std::slice::from_raw_parts(list, n as usize).iter().map(|p| (p.ProcessId, p.SessionId)));
            WTSFreeMemory(list.cast());
        }
    }
    out
}

/// `(name, path)` of the running programs of this Windows session that `wanted` picks by name, each name once. The path
/// is empty when the process cannot be opened.
pub(crate) fn running_in_session(wanted: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    let own = session_of(std::process::id());
    let mut sessions = None;
    let mut out: Vec<(String, String)> = Vec::new();
    for (pid, name) in processes() {
        if !wanted(&name) || out.iter().any(|o| crate::app_names::same_name(&o.0, &name)) {
            continue;
        }
        let session = session_of(pid).or_else(|| sessions.get_or_insert_with(process_sessions).get(&pid).copied());
        if session.is_some() && session == own {
            out.push((name, process_path(pid).unwrap_or_default()));
        }
    }
    out
}

/// `(process id, name without .exe)` of all running processes.
fn processes() -> Vec<(u32, String)> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return out;
        };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snap, &mut e).is_ok() {
            loop {
                let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                out.push((e.th32ProcessID, stem(&String::from_utf16_lossy(&e.szExeFile[..n]))));
                if Process32NextW(snap, &mut e).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    out
}

/// `(pid, full exe path)` of every running process whose image file name is `exe_name` (e.g. `Tai.exe`,
/// case-insensitive). Processes whose path cannot be read are skipped.
pub fn processes_named(exe_name: &str) -> Vec<(u32, String)> {
    let mut pids = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return Vec::new();
        };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snap, &mut e).is_ok() {
            loop {
                let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                if String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case(exe_name) {
                    pids.push(e.th32ProcessID);
                }
                if Process32NextW(snap, &mut e).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    pids.into_iter().filter_map(|pid| process_path(pid).map(|p| (pid, p))).collect()
}

/// End the other processes of this program, which answer AI tools (`mcp.rs`): it is about to be replaced. The AI tool starts
/// them again.
pub fn end_others() {
    use windows::Win32::System::Threading::{TerminateProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE};
    let own = std::process::id();
    // Not `current_exe`: with Scoop that is a path over a link, which leads to the folder of the version.
    let Some(path) = process_path(own) else { return };
    let name = path.rsplit('\\').next().unwrap_or_default();
    for (pid, _) in processes_named(name).into_iter().filter(|(pid, p)| *pid != own && p.eq_ignore_ascii_case(&path)) {
        let ended = unsafe {
            OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid).and_then(|h| {
                let r = TerminateProcess(h, 0);
                if r.is_ok() {
                    WaitForSingleObject(h, 2000);
                }
                let _ = CloseHandle(h);
                r
            })
        };
        match ended {
            Ok(()) => log::info!("ended process {pid} of this program"),
            Err(e) => log::warn!("ending process {pid} of this program: {e}"),
        }
    }
}

/// UI language of Windows for this user, as a language id (0x0804 = Chinese, simplified).
pub fn ui_langid() -> u16 {
    unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() }
}

/// Decode bytes in the console's OEM code page (what console tools write to a pipe). Lossy on failure.
pub fn decode_oem(bytes: &[u8]) -> String {
    decode(windows::Win32::Globalization::CP_OEMCP, bytes)
}

/// Decode bytes in a code page of Windows. Lossy on failure.
pub fn decode(page: u32, bytes: &[u8]) -> String {
    use windows::Win32::Globalization::{MultiByteToWideChar, MULTI_BYTE_TO_WIDE_CHAR_FLAGS};
    if bytes.is_empty() || bytes.len() > i32::MAX as usize {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    unsafe {
        let n = MultiByteToWideChar(page, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), bytes, None);
        if n <= 0 {
            return String::from_utf8_lossy(bytes).into_owned();
        }
        let mut buf = vec![0u16; n as usize];
        let m = MultiByteToWideChar(page, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), bytes, Some(&mut buf));
        String::from_utf16_lossy(&buf[..m.max(0) as usize])
    }
}

/// Root paths (`C:\`) of the fixed (local hard disk) drives.
pub fn fixed_drives() -> Vec<String> {
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    const DRIVE_FIXED: u32 = 3;
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| format!("{}:\\", (b'A' + i) as char))
        .filter(|root| {
            let w = to_wide(root);
            unsafe { GetDriveTypeW(PCWSTR(w.as_ptr())) == DRIVE_FIXED }
        })
        .collect()
}

/// Milliseconds since the last keyboard/mouse input in this session.
pub fn idle_millis() -> u64 {
    unsafe {
        let mut li = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if !GetLastInputInfo(&mut li).as_bool() {
            return 0;
        }
        // dwTime is a 32-bit tick count; compare in the 32-bit domain to survive wrap-around.
        let now = GetTickCount64() as u32;
        now.wrapping_sub(li.dwTime) as u64
    }
}

/// Milliseconds since boot (monotonic), for [`crate::session::PadWatch`].
pub fn tick_millis() -> u64 {
    unsafe { GetTickCount64() }
}

/// XInput state of a controller slot (0–3), None when no controller is connected there.
pub fn gamepad_state(slot: u32) -> Option<PadState> {
    use windows::Win32::UI::Input::XboxController::{XInputGetState, XINPUT_STATE};
    let mut st = XINPUT_STATE::default();
    // ERROR_SUCCESS = 0; ERROR_DEVICE_NOT_CONNECTED otherwise.
    let ok = unsafe { XInputGetState(slot, &mut st) } == 0;
    let g = st.Gamepad;
    ok.then_some(PadState {
        buttons: g.wButtons.0,
        triggers: [g.bLeftTrigger, g.bRightTrigger],
        sticks: [(g.sThumbLX, g.sThumbLY), (g.sThumbRX, g.sThumbRY)],
    })
}

/// True while a Direct3D exclusive full-screen app (a game) runs. Only `QUNS_RUNNING_D3D_FULL_SCREEN`: the broader
/// `QUNS_BUSY` (any full-screen window, presentations) would keep away detection off far too often.
pub fn is_d3d_fullscreen() -> bool {
    use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_RUNNING_D3D_FULL_SCREEN};
    unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN)
}

/// True when the current session shows the lock screen.
pub fn is_session_locked() -> bool {
    unsafe {
        let mut buf = PWSTR::null();
        let mut bytes = 0u32;
        if WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut buf, &mut bytes).is_err()
            || buf.is_null()
        {
            return false;
        }
        let info = &*(buf.0 as *const WTSINFOEXW);
        let locked = info.Level == 1 && info.Data.WTSInfoExLevel1.SessionFlags == WTS_SESSIONSTATE_LOCK as i32;
        WTSFreeMemory(buf.0 as *mut c_void);
        locked
    }
}

/// Audio output peak meter for "is something playing" checks (video, music).
#[derive(Default)]
pub struct AudioMeter {
    devices: Option<windows::Win32::Media::Audio::IMMDeviceEnumerator>,
    /// Id of the default device, and its meter.
    meter: Option<(String, windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation)>,
}

impl AudioMeter {
    /// Must be used on a thread that called [`com_init`].
    pub fn new() -> Self {
        Self::default()
    }

    /// The meter of a device that is not the default one any more keeps working and tells of silence (#459): so it is
    /// looked up every time.
    fn peak(&mut self) -> windows::core::Result<f32> {
        use windows::Win32::Media::Audio::{eConsole, eRender, MMDeviceEnumerator};
        use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};
        unsafe {
            if self.devices.is_none() {
                self.devices = Some(CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?);
            }
            let Some(devices) = &self.devices else { return Ok(0.0) };
            let device = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let raw = device.GetId()?;
            let id = raw.to_string().unwrap_or_default();
            CoTaskMemFree(Some(raw.0 as *const c_void));
            if self.meter.as_ref().is_none_or(|m| m.0 != id) {
                self.meter = Some((id, device.Activate(CLSCTX_ALL, None)?));
            }
            self.meter.as_ref().map_or(Ok(0.0), |m| m.1.GetPeakValue())
        }
    }

    pub fn is_playing(&mut self) -> bool {
        // No device, or the audio service ended: again from the start next time.
        self.peak().inspect_err(|_| *self = Self::default()).unwrap_or(0.0) > 0.0001
    }
}

/// Which programs make sound, on any output device. [`AudioMeter`] knows only whether there is sound at all.
#[derive(Default)]
pub(crate) struct AudioSessions {
    devices: Option<windows::Win32::Media::Audio::IMMDeviceEnumerator>,
}

impl AudioSessions {
    /// Must be used on a thread that called [`com_init`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Process ids, each once.
    pub fn playing(&mut self) -> Vec<u32> {
        self.look().unwrap_or_else(|_| {
            // The audio service ended; again from the start next time.
            self.devices = None;
            Vec::new()
        })
    }

    fn look(&mut self) -> windows::core::Result<Vec<u32>> {
        use windows::Win32::Media::Audio::{eRender, IAudioSessionManager2, MMDeviceEnumerator, DEVICE_STATE_ACTIVE};
        use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
        let mut out = Vec::new();
        unsafe {
            if self.devices.is_none() {
                self.devices = Some(CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?);
            }
            let Some(devices) = &self.devices else { return Ok(out) };
            let all = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            for i in 0..all.GetCount()? {
                // A device can go away meanwhile.
                let Ok(manager) = all.Item(i).and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)) else { continue };
                let Ok(sessions) = manager.GetSessionEnumerator() else { continue };
                for n in 0..sessions.GetCount().unwrap_or(0) {
                    if let Some(pid) = sessions.GetSession(n).ok().and_then(|s| playing_process(&s)) {
                        if !out.contains(&pid) {
                            out.push(pid);
                        }
                    }
                }
            }
        }
        Ok(out)
    }
}

/// The process of an audio session that can be heard. Being active is not enough: a program can hold a session open
/// in silence.
fn playing_process(s: &windows::Win32::Media::Audio::IAudioSessionControl) -> Option<u32> {
    use windows::core::Interface;
    use windows::Win32::Foundation::S_OK;
    use windows::Win32::Media::Audio::{AudioSessionStateActive, Endpoints::IAudioMeterInformation, IAudioSessionControl2};
    unsafe {
        if s.GetState().ok()? != AudioSessionStateActive {
            return None;
        }
        let c: IAudioSessionControl2 = s.cast().ok()?;
        if c.IsSystemSoundsSession() == S_OK || s.cast::<IAudioMeterInformation>().ok()?.GetPeakValue().ok()? <= 0.0001 {
            return None;
        }
        c.GetProcessId().ok().filter(|p| *p != 0)
    }
}

/// A `REG_SZ` / `REG_DWORD` value under `HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion`.
fn nt_version_value(name: &str) -> Option<String> {
    machine_value("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", name)
}

/// The id Windows got when it was installed; "" when it cannot be read.
pub fn machine_guid() -> String {
    machine_value("SOFTWARE\\Microsoft\\Cryptography", "MachineGuid").unwrap_or_default()
}

/// The name of this computer; "" when Windows does not tell.
pub fn computer_name() -> String {
    use windows::Win32::System::SystemInformation::{ComputerNamePhysicalDnsHostname, GetComputerNameExW};
    let mut buf = [0u16; 256];
    let mut len = buf.len() as u32;
    match unsafe { GetComputerNameExW(ComputerNamePhysicalDnsHostname, Some(PWSTR(buf.as_mut_ptr())), &mut len) } {
        Ok(()) => String::from_utf16_lossy(&buf[..(len as usize).min(buf.len())]),
        Err(_) => String::new(),
    }
}

/// Free space for this user on the drive of the folder `dir`.
pub fn free_bytes(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let w: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0u64;
    unsafe { GetDiskFreeSpaceExW(PCWSTR(w.as_ptr()), Some(&mut free), None, None) }.ok()?;
    Some(free)
}

/// The files right in `dir`, with the number the disk has for each: two names of one file have the same.
pub(crate) fn list_files(dir: &Path) -> std::io::Result<Vec<crate::storage::DirFile>> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows::Win32::Foundation::ERROR_NO_MORE_FILES;
    use windows::Win32::Storage::FileSystem::{
        FileIdBothDirectoryInfo, GetFileInformationByHandleEx, FILE_ATTRIBUTE_DIRECTORY, FILE_FLAG_BACKUP_SEMANTICS, FILE_ID_BOTH_DIR_INFO, FILE_LIST_DIRECTORY,
    };
    let folder = std::fs::OpenOptions::new().access_mode(FILE_LIST_DIRECTORY.0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0).open(dir)?;
    // u64: every entry begins at a multiple of 8 bytes.
    let mut buf = vec![0u64; 8 * 1024];
    let mut out = Vec::new();
    loop {
        // SAFETY: the handle is open, and the size is the one of the buffer.
        let r = unsafe { GetFileInformationByHandleEx(HANDLE(folder.as_raw_handle()), FileIdBothDirectoryInfo, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32) };
        if let Err(e) = r {
            return if e.code() == ERROR_NO_MORE_FILES.to_hresult() { Ok(out) } else { Err(std::io::Error::other(e)) };
        }
        let mut at = 0;
        loop {
            // SAFETY: Windows has filled the buffer with entries, each with the distance to the next one and the length of
            // its name. Only fields are read: the last entry can be shorter than the type.
            let (next, attributes, bytes, id, name) = unsafe {
                let e = buf.as_ptr().cast::<u8>().add(at).cast::<FILE_ID_BOTH_DIR_INFO>();
                let name = std::slice::from_raw_parts(std::ptr::addr_of!((*e).FileName).cast::<u16>(), (*e).FileNameLength as usize / 2);
                ((*e).NextEntryOffset, (*e).FileAttributes, (*e).EndOfFile, (*e).FileId, <std::ffi::OsString as std::os::windows::ffi::OsStringExt>::from_wide(name))
            };
            if attributes & FILE_ATTRIBUTE_DIRECTORY.0 == 0 {
                out.push(crate::storage::DirFile { path: dir.join(&name), name: name.to_string_lossy().into_owned(), bytes: bytes as u64, id: id as u64 });
            }
            if next == 0 {
                break;
            }
            at += next as usize;
        }
    }
}

/// Rename a file on the same drive, also a running program; `to` must not exist. Back only when the disk has it, so a
/// power cut right after it does not undo it.
pub fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_WRITE_THROUGH};
    let wide = |p: &Path| -> Vec<u16> { p.as_os_str().encode_wide().chain([0]).collect() };
    let (from, to) = (wide(from), wide(to));
    unsafe { MoveFileExW(PCWSTR(from.as_ptr()), PCWSTR(to.as_ptr()), MOVEFILE_WRITE_THROUGH) }.map_err(|_| std::io::Error::last_os_error())
}

/// A `REG_SZ` / `REG_DWORD` value under `HKEY_LOCAL_MACHINE`.
fn machine_value(key: &str, name: &str) -> Option<String> {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ};
    let key: Vec<u16> = format!("{key}\0").encode_utf16().collect();
    let val: Vec<u16> = format!("{name}\0").encode_utf16().collect();
    unsafe {
        let mut buf = [0u16; 256];
        let mut len = (buf.len() * 2) as u32;
        if RegGetValueW(HKEY_LOCAL_MACHINE, PCWSTR(key.as_ptr()), PCWSTR(val.as_ptr()), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut c_void), Some(&mut len)).is_ok() {
            let n = (len as usize / 2).min(buf.len());
            return Some(String::from_utf16_lossy(&buf[..n]).trim_end_matches('\0').to_string());
        }
        let mut dw = 0u32;
        let mut len = 4u32;
        if RegGetValueW(HKEY_LOCAL_MACHINE, PCWSTR(key.as_ptr()), PCWSTR(val.as_ptr()), RRF_RT_REG_DWORD, None, Some(&mut dw as *mut u32 as *mut c_void), Some(&mut len)).is_ok() {
            return Some(dw.to_string());
        }
    }
    None
}

/// `Windows 11 Home China 24H2 (build 26100.4061)`. The registry still says "Windows 10" on Windows 11; the build
/// number (>= 22000) decides.
pub fn os_version() -> String {
    let product = nt_version_value("ProductName").unwrap_or_else(|| "Windows".into());
    let build = nt_version_value("CurrentBuildNumber").or_else(|| nt_version_value("CurrentBuild")).unwrap_or_default();
    let product = if build.parse::<u32>().is_ok_and(|b| b >= 22000) { product.replacen("Windows 10", "Windows 11", 1) } else { product };
    let display = nt_version_value("DisplayVersion").or_else(|| nt_version_value("ReleaseId")).unwrap_or_default();
    let ubr = nt_version_value("UBR").map(|u| format!(".{u}")).unwrap_or_default();
    let arch = std::env::consts::ARCH;
    format!("{product} {display} (build {build}{ubr}, {arch})").replace("  ", " ")
}

/// Ask Windows to start Tai again (with `args`) after a crash or a hang it ended; Windows only does so for a process
/// that ran for 60 s. Not after an update or a reboot: that is the autostart entry's job.
pub fn register_restart(args: &str) -> windows::core::Result<()> {
    use windows::Win32::System::Recovery::{RegisterApplicationRestart, RESTART_NO_PATCH, RESTART_NO_REBOOT};
    unsafe { RegisterApplicationRestart(&windows::core::HSTRING::from(args), RESTART_NO_PATCH | RESTART_NO_REBOOT) }
}

/// How a program started by [`run_as_admin`] went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdminRun {
    /// It ended with this exit code.
    Exit(u32),
    /// The user said no, or closed the question of Windows.
    Declined,
    /// It did not start, or did not end in time.
    Failed,
}

/// Start a program of the Windows system folder without a window, as administrator: Windows asks the user, over the
/// window `owner`. Waits for its end, at most `max`. Call it on a thread of its own.
pub fn run_as_admin(owner: isize, program: &str, args: &str, max: std::time::Duration) -> AdminRun {
    use windows::core::{w, HSTRING};
    use windows::Win32::Foundation::{ERROR_CANCELLED, WAIT_OBJECT_0};
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
    use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    let mut dir = [0u16; MAX_PATH as usize];
    let n = unsafe { GetSystemDirectoryW(Some(&mut dir)) } as usize;
    if n == 0 || n >= dir.len() {
        return AdminRun::Failed;
    }
    // The full path: a program with the same name in another folder must never get these rights.
    let file = HSTRING::from(format!(r"{}\{program}", String::from_utf16_lossy(&dir[..n])));
    let args = HSTRING::from(args);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        hwnd: HWND(owner as *mut c_void),
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(args.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // ShellExecuteEx can hand the start over to shell extensions, which need COM.
    let started = unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
        let r = ShellExecuteExW(&mut info);
        if com {
            CoUninitialize();
        }
        r
    };
    if let Err(e) = started {
        if e.code() == ERROR_CANCELLED.to_hresult() {
            return AdminRun::Declined;
        }
        log::warn!("{program} as administrator: {e}");
        return AdminRun::Failed;
    }
    if info.hProcess.is_invalid() {
        return AdminRun::Failed;
    }
    let mut code = 0;
    let ended = unsafe {
        let ended = WaitForSingleObject(info.hProcess, max.as_millis() as u32) == WAIT_OBJECT_0
            && GetExitCodeProcess(info.hProcess, &mut code).is_ok();
        let _ = CloseHandle(info.hProcess);
        ended
    };
    if ended { AdminRun::Exit(code) } else { AdminRun::Failed }
}

/// Whether this window is the one the user works in.
pub fn is_in_front(window: isize) -> bool {
    unsafe { GetForegroundWindow().0 as isize == window }
}

/// Windows is shutting down, or the user is signing out.
pub fn shutting_down() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SHUTTINGDOWN};
    unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) != 0 }
}

/// Undo [`register_restart`] before a deliberate exit.
pub fn unregister_restart() {
    let _ = unsafe { windows::Win32::System::Recovery::UnregisterApplicationRestart() };
}

/// Where the tray icon is drawn. Any change (scaling, resolution, Explorer restarted) means the icon has to be set
/// again, or Windows keeps showing a stretched copy (#206).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskbarDisplay {
    taskbar: isize,
    dpi: u32,
    screen: (i32, i32),
}

impl TaskbarDisplay {
    /// None while there is no taskbar (Explorer not started yet, or restarting).
    pub fn current() -> Option<Self> {
        use windows::Win32::UI::HiDpi::GetDpiForWindow;
        use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
        unsafe {
            let taskbar = FindWindowW(windows::core::w!("Shell_TrayWnd"), None).ok()?;
            let dpi = GetDpiForWindow(taskbar);
            (dpi > 0).then(|| Self { taskbar: taskbar.0 as isize, dpi, screen: (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) })
        }
    }

    /// Side of the small icon at the taskbar's scaling, in pixels (16 at 100 %, 32 at 200 %).
    pub fn icon_size(&self) -> u32 {
        small_icon_size(self.dpi)
    }
}

fn small_icon_size(dpi: u32) -> u32 {
    use windows::Win32::UI::HiDpi::GetSystemMetricsForDpi;
    use windows::Win32::UI::WindowsAndMessaging::SM_CXSMICON;
    unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) }.max(16) as u32
}

/// Whether a program with more rights than this one holds the mutex `name`: it is there, but may not be opened with the
/// rights `CreateMutex` asks for.
pub fn mutex_denied(name: &str) -> bool {
    use windows::Win32::Foundation::ERROR_ACCESS_DENIED;
    use windows::Win32::System::Threading::{OpenMutexW, MUTEX_ALL_ACCESS};
    match unsafe { OpenMutexW(MUTEX_ALL_ACCESS, false, &windows::core::HSTRING::from(name)) } {
        Ok(h) => {
            let _ = unsafe { CloseHandle(h) };
            false
        }
        Err(e) => e.code() == ERROR_ACCESS_DENIED.to_hresult(),
    }
}

/// A modal error box (works before any window exists).
pub fn error_box(title: &str, text: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK, MB_SETFOREGROUND};
    let t: Vec<u16> = format!("{text}\0").encode_utf16().collect();
    let c: Vec<u16> = format!("{title}\0").encode_utf16().collect();
    unsafe {
        MessageBoxW(None, PCWSTR(t.as_ptr()), PCWSTR(c.as_ptr()), MB_OK | MB_ICONERROR | MB_SETFOREGROUND);
    }
}

/// Give this process an explicit AppUserModelID, the one its notifications are sent under. Call before any window.
pub fn set_app_id(id: &str) -> windows::core::Result<()> {
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    unsafe { SetCurrentProcessExplicitAppUserModelID(&windows::core::HSTRING::from(id)) }
}

fn app_id_key(id: &str) -> windows::core::HSTRING {
    format!(r"Software\Classes\AppUserModelId\{id}").into()
}

/// Register the name and icon shown on this AppUserModelID's notifications (HKCU). Windows drops notifications of an
/// unknown id, and without the installer (portable, Scoop) no start menu shortcut makes it known.
pub fn register_app_id(id: &str, name: &str, icon: &Path) -> windows::core::Result<()> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
    let key = app_id_key(id);
    for (value, text) in [("DisplayName", HSTRING::from(name)), ("IconUri", HSTRING::from(icon.as_os_str()))] {
        // The size includes the terminating NUL.
        let size = (text.len() as u32 + 1) * 2;
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &key, &HSTRING::from(value), REG_SZ.0, Some(text.as_ptr().cast()), size).ok()? };
    }
    Ok(())
}

fn toast(title: &str, body: &str) -> windows::core::Result<windows::UI::Notifications::ToastNotification> {
    use windows::core::{h, HSTRING};
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager, ToastTemplateType};
    let xml = ToastNotificationManager::GetTemplateContent(ToastTemplateType::ToastText02)?;
    let slots = xml.GetElementsByTagName(h!("text"))?;
    for (i, text) in [title, body].into_iter().enumerate() {
        slots.Item(i as u32)?.AppendChild(&xml.CreateTextNode(&HSTRING::from(text))?)?;
    }
    ToastNotification::CreateToastNotification(&xml)
}

/// Show a Windows notification under a registered AppUserModelID. Windows drops it without an error when notifications
/// are switched off, see [`toasts_blocked`]. `on_click` is called on a thread of Windows.
pub fn show_toast(id: &str, title: &str, body: &str, on_click: Option<Box<dyn Fn() + Send>>) -> windows::core::Result<()> {
    use windows::Foundation::TypedEventHandler;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    /// Without the object nobody is told about the click. As many as somebody would go back to in the notification centre.
    static KEPT: parking_lot::Mutex<std::collections::VecDeque<ToastNotification>> = parking_lot::Mutex::new(std::collections::VecDeque::new());
    com_init();
    let toast = toast(title, body)?;
    if let Some(f) = on_click {
        toast.Activated(&TypedEventHandler::new(move |_, _| {
            f();
            Ok(())
        }))?;
        let mut kept = KEPT.lock();
        kept.push_back(toast.clone());
        if kept.len() > 20 {
            kept.pop_front();
        }
    }
    ToastNotificationManager::CreateToastNotifierWithId(&windows::core::HSTRING::from(id))?.Show(&toast)
}

/// Notifications are switched off in the Windows settings, for everything or for this registered AppUserModelID.
/// false when Windows does not say.
pub fn toasts_blocked(id: &str) -> bool {
    use windows::UI::Notifications::{NotificationSetting, ToastNotificationManager};
    com_init();
    ToastNotificationManager::CreateToastNotifierWithId(&windows::core::HSTRING::from(id))
        .and_then(|n| n.Setting())
        .is_ok_and(|s| s != NotificationSetting::Enabled)
}

/// Initialize COM (multithreaded) for the current thread.
pub fn com_init() {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

/// Extract the executable's icon as a 64x64 RGBA PNG. Returns false when there is no icon.
pub fn extract_icon_png(exe_path: &str, out: &Path) -> bool {
    unsafe {
        let mut name = [0u16; MAX_PATH as usize];
        let w: Vec<u16> = exe_path.encode_utf16().collect();
        if w.len() >= name.len() {
            return false;
        }
        name[..w.len()].copy_from_slice(&w);
        let mut icons = [HICON::default(); 1];
        let n = PrivateExtractIconsW(&name, 0, 64, 64, Some(&mut icons), None, 0);
        if n == 0 || n == u32::MAX || icons[0].is_invalid() {
            return false;
        }
        let ok = icon_to_png(icons[0], out);
        let _ = DestroyIcon(icons[0]);
        ok
    }
}

unsafe fn icon_to_png(icon: HICON, out: &Path) -> bool {
    let mut ii = ICONINFO::default();
    if GetIconInfo(icon, &mut ii).is_err() {
        return false;
    }
    let result = (|| {
        if ii.hbmColor.is_invalid() {
            return None;
        }
        let mut bm = BITMAP::default();
        if GetObjectW(HGDIOBJ(ii.hbmColor.0), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut c_void)) == 0 {
            return None;
        }
        let (w, h) = (bm.bmWidth, bm.bmHeight);
        if w <= 0 || h <= 0 {
            return None;
        }
        let dc = CreateCompatibleDC(None);
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut px = vec![0u8; (w * h * 4) as usize];
        let old = SelectObject(dc, HGDIOBJ(ii.hbmColor.0));
        let lines = GetDIBits(dc, ii.hbmColor, 0, h as u32, Some(px.as_mut_ptr() as *mut c_void), &mut bmi, DIB_RGB_COLORS);
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        if lines == 0 {
            return None;
        }
        // BGRA -> RGBA. Icons without alpha (all zero) are made opaque.
        let has_alpha = px.chunks_exact(4).any(|p| p[3] != 0);
        for p in px.chunks_exact_mut(4) {
            p.swap(0, 2);
            if !has_alpha {
                p[3] = 255;
            }
        }
        Some((w as u32, h as u32, px))
    })();
    let _ = DeleteObject(HGDIOBJ(ii.hbmColor.0));
    let _ = DeleteObject(HGDIOBJ(ii.hbmMask.0));
    let Some((w, h, px)) = result else { return false };
    write_png(out, w, h, &px).is_ok()
}

fn write_png(path: &Path, w: u32, h: u32, rgba: &[u8]) -> anyhow::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let f = std::fs::File::create(path)?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(rgba)?;
    Ok(())
}

#[allow(dead_code)]
fn _assert_handle_send(_: HANDLE) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_program_at_the_other_end() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let c = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let (ours, theirs) = (l.local_addr().unwrap().port(), c.local_addr().unwrap().port());
        let me = crate::filter::process_key(&stem(&process_path(std::process::id()).unwrap()));
        assert_eq!(local_peer(ours, theirs), Some(me));
        drop((c, l));
        assert_eq!(local_peer(1, 1), None);
    }

    #[test]
    fn reads_own_exe_info() {
        let exe = std::env::current_exe().unwrap();
        let p = process_path(std::process::id()).unwrap();
        assert!(p.eq_ignore_ascii_case(exe.to_str().unwrap()));
        let names = running_process_names();
        assert!(names.iter().any(|n| n.eq_ignore_ascii_case(&stem(&p))));
        let file = Path::new(&p).file_name().unwrap().to_str().unwrap().to_string();
        assert!(processes_named(&file).iter().any(|(pid, path)| *pid == std::process::id() && path.eq_ignore_ascii_case(&p)));
        assert!(fixed_drives().iter().any(|d| p.to_ascii_uppercase().starts_with(&d.to_ascii_uppercase())));
        assert_eq!(decode_oem(b"abc"), "abc");
    }

    #[test]
    fn snapshot_names_processes() {
        let me = process_name_by_pid(std::process::id()).unwrap();
        assert!(me.eq_ignore_ascii_case(&stem(&process_path(std::process::id()).unwrap())), "{me}");
        assert_eq!(process_identity(std::process::id()).map(|(n, _)| n), Some(me));
        assert_eq!(process_name_by_pid(u32::MAX - 2), None);
        // the probes never panic
        let _ = (is_d3d_fullscreen(), gamepad_state(0), gamepad_state(9));
    }

    #[test]
    fn programs_of_command_lines() {
        for (command, want) in [
            (r#""C:\Program Files\Google\Chrome\Application\chrome.exe""#, Some("chrome")),
            (r#""C:\Program Files (x86)\My Browser\Browser.EXE" --start "x""#, Some("browser")),
            (r"C:\Program Files\Some Browser\some.exe -url", Some("some")),
            (r"C:\b\some.exe", Some("some")),
            ("", None),
            (r#""""#, None),
        ] {
            assert_eq!(program_of(command).as_deref(), want, "{command}");
        }
        assert!(registered_browsers().iter().all(|b| !b.is_empty() && *b == b.to_lowercase() && !b.ends_with(".exe")));
    }

    /// Any window of another program will do; its title is not looked at.
    #[test]
    fn reading_titles_never_fails() {
        assert_eq!(window_title(0), "");
        if let Some(f) = foreground_app(&Filter::new(&Default::default())) {
            assert_ne!(f.hwnd, 0);
            let _ = window_title(f.hwnd);
        }
    }

    /// Discussions #368 / #410: which foreground windows pass their time on, and which windows can take it.
    #[test]
    fn overlay_rules() {
        let normal = WinTraits { visible: true, ..Default::default() };
        assert!(!is_passthrough(&normal, false) && is_normal_target(&normal));
        assert!(is_passthrough(&normal, true), "overlay process");
        for w in [
            WinTraits { visible: false, ..normal },
            WinTraits { cloaked: true, ..normal },
            WinTraits { empty: true, ..normal },
            WinTraits { click_through: true, ..normal },
        ] {
            assert!(is_passthrough(&w, false), "{w:?}");
            assert!(!is_normal_target(&w), "{w:?}");
        }
        // a tool or minimized window in front keeps its time, but is skipped as a target below an overlay
        for w in [WinTraits { tool: true, ..normal }, WinTraits { minimized: true, ..normal }] {
            assert!(!is_passthrough(&w, false) && !is_normal_target(&w), "{w:?}");
        }
    }

    /// Issue #463: topmost `WS_EX_NOACTIVATE` popup panels (such as Quicker) count while the user is actively
    /// interacting with them, without matching regular unfocused windows, overlays or idle cursors.
    #[test]
    fn noactivate_panel_rules() {
        let panel = WinTraits { visible: true, noactivate: true, topmost: true, tool: true, ..Default::default() };
        assert!(is_noactivate_panel(&panel, false, 0));
        assert!(is_noactivate_panel(&panel, false, NOACTIVATE_ACTIVE_MS - 1));
        assert!(!is_noactivate_panel(&panel, false, NOACTIVATE_ACTIVE_MS), "idle cursor does not count");
        assert!(!is_noactivate_panel(&panel, true, 0), "overlay process excluded");
        for w in [
            WinTraits { noactivate: false, ..panel },
            WinTraits { topmost: false, ..panel },
            WinTraits { visible: false, ..panel },
            WinTraits { cloaked: true, ..panel },
            WinTraits { empty: true, ..panel },
            WinTraits { click_through: true, ..panel },
            WinTraits { minimized: true, ..panel },
        ] {
            assert!(!is_noactivate_panel(&w, false, 0), "{w:?}");
        }
    }

    /// A registered id is enough for Windows to take a notification (no start menu shortcut). Silent: it goes straight
    /// to the notification centre and is removed again. Needs notifications switched on in the Windows settings.
    /// `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn registered_id_can_show_a_toast() {
        use windows::core::HSTRING;
        use windows::Win32::System::Registry::{RegDeleteTreeW, HKEY_CURRENT_USER};
        use windows::UI::Notifications::ToastNotificationManager;
        com_init();
        let id = "io.github.woijfwefw.tai.unittest";
        let hid = HSTRING::from(id);
        register_app_id(id, "Tai test", Path::new(r"C:\nowhere\icon.png")).unwrap();
        let blocked = toasts_blocked(id);
        let shown = (|| {
            let t = toast("A & B <c>", "text")?;
            t.SetSuppressPopup(true)?;
            ToastNotificationManager::CreateToastNotifierWithId(&hid)?.Show(&t)?;
            std::thread::sleep(std::time::Duration::from_secs(2));
            let history = ToastNotificationManager::History()?;
            let list = history.GetHistoryWithId(&hid)?;
            let found = (list.Size()?, list.GetAt(0)?.Content()?.GetXml()?.to_string());
            history.ClearWithId(&hid)?;
            windows::core::Result::Ok(found)
        })();
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &app_id_key(id)).ok().unwrap() };
        assert!(!blocked, "notifications are switched off in the Windows settings");
        let (n, xml) = shown.unwrap();
        assert_eq!(n, 1);
        assert!(xml.contains("A &amp; B &lt;c&gt;"), "{xml}");
    }

    #[test]
    fn small_icon_follows_the_scaling() {
        assert_eq!([96, 120, 144, 192].map(small_icon_size), [16, 20, 24, 32]);
    }

    #[test]
    fn reads_description_and_icon_of_system_exe() {
        let notepad = r"C:\Windows\System32\notepad.exe";
        if !Path::new(notepad).exists() {
            return;
        }
        assert!(!file_description(notepad).is_empty());
        let about = file_about(notepad);
        assert!(about.description == file_description(notepad) && about.company.contains("Microsoft") && !about.product.is_empty(), "{about:?}");
        assert_eq!(file_about(r"C:\no such file.exe"), FileAbout::default());
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("n.png");
        assert!(extract_icon_png(notepad, &out));
        assert!(std::fs::metadata(&out).unwrap().len() > 100);
    }
}
