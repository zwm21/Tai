//! Win32 queries used by the tracker. Everything here is a thin, panic-free wrapper:
//! failures return `None`/defaults so a weird window never stops tracking.

#![allow(clippy::upper_case_acronyms)]

use std::ffi::c_void;
use std::path::Path;

use windows::core::{BOOL, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, MAX_PATH};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, SelectObject, BITMAP, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::RemoteDesktop::{
    WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfoEx, WTSINFOEXW, WTS_CURRENT_SESSION,
    WTS_SESSIONSTATE_LOCK,
};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, EnumChildWindows, GetClassNameW, GetForegroundWindow, GetIconInfo, GetWindowTextLengthW,
    GetWindowThreadProcessId, PrivateExtractIconsW, HICON, ICONINFO,
};

/// The app owning the foreground window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForegroundApp {
    pub pid: u32,
    /// Process name without `.exe` (C#: `Process.ProcessName`).
    pub process: String,
    pub exe_path: String,
    /// Shell components (desktop, taskbar, start menu...) are not tracked.
    pub is_system: bool,
}

const SYS_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "XamlExplorerHostIslandWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "Shell_InputSwitchTopLevelWindow",
    "LockScreenControllerProxyWindow",
    "ForegroundStaging",
    "DV2ControlHost",
    "Button",
];

const SYS_PROCESSES: &[&str] = &["ShellExperienceHost", "StartMenuExperienceHost", "SearchHost", "SearchApp", "LockApp"];

pub fn foreground_app() -> Option<ForegroundApp> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let mut exe = process_path(pid)?;
        let mut proc_name = stem(&exe);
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

        let is_system = if proc_name.eq_ignore_ascii_case("explorer") {
            let class = class_name(hwnd);
            if class.is_empty() {
                GetWindowTextLengthW(hwnd) <= 0
            } else {
                SYS_CLASSES.contains(&class.as_str())
            }
        } else {
            SYS_PROCESSES.iter().any(|s| s.eq_ignore_ascii_case(&proc_name))
        };

        Some(ForegroundApp { pid: real_pid, process: proc_name, exe_path: exe, is_system })
    }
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
    unsafe {
        let wide = to_wide(path);
        let size = GetFileVersionInfoSizeW(PCWSTR(wide.as_ptr()), None);
        if size == 0 {
            return String::new();
        }
        let mut data = vec![0u8; size as usize];
        if GetFileVersionInfoW(PCWSTR(wide.as_ptr()), None, size, data.as_mut_ptr() as *mut c_void).is_err() {
            return String::new();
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
        for (lang, cp) in langs {
            let key = to_wide(&format!(r"\StringFileInfo\{lang:04x}{cp:04x}\FileDescription"));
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
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Names (without `.exe`) of all running processes.
pub fn running_process_names() -> Vec<String> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return out;
        };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snap, &mut e).is_ok() {
            loop {
                let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                out.push(stem(&String::from_utf16_lossy(&e.szExeFile[..n])));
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

/// Decode bytes in the console's OEM code page (what console tools write to a pipe). Lossy on failure.
pub fn decode_oem(bytes: &[u8]) -> String {
    use windows::Win32::Globalization::{MultiByteToWideChar, CP_OEMCP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS};
    if bytes.is_empty() || bytes.len() > i32::MAX as usize {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    unsafe {
        let n = MultiByteToWideChar(CP_OEMCP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), bytes, None);
        if n <= 0 {
            return String::from_utf8_lossy(bytes).into_owned();
        }
        let mut buf = vec![0u16; n as usize];
        let m = MultiByteToWideChar(CP_OEMCP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), bytes, Some(&mut buf));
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
pub struct AudioMeter {
    meter: Option<windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation>,
}

impl AudioMeter {
    /// Must be created on a thread that called [`com_init`].
    pub fn new() -> Self {
        Self { meter: Self::open().ok() }
    }

    fn open() -> windows::core::Result<windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation> {
        use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
        use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
        unsafe {
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let dev = en.GetDefaultAudioEndpoint(eRender, eConsole)?;
            dev.Activate(CLSCTX_ALL, None)
        }
    }

    pub fn is_playing(&mut self) -> bool {
        if self.meter.is_none() {
            self.meter = Self::open().ok();
        }
        let Some(m) = &self.meter else { return false };
        match unsafe { m.GetPeakValue() } {
            Ok(v) => v > 0.0001,
            Err(_) => {
                // Default device changed or went away; reopen next time.
                self.meter = None;
                false
            }
        }
    }
}

impl Default for AudioMeter {
    fn default() -> Self {
        Self::new()
    }
}

/// A `REG_SZ` / `REG_DWORD` value under `HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion`.
fn nt_version_value(name: &str) -> Option<String> {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ};
    let key: Vec<u16> = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\0".encode_utf16().collect();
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

/// A modal error box (works before any window exists).
pub fn error_box(title: &str, text: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK, MB_SETFOREGROUND};
    let t: Vec<u16> = format!("{text}\0").encode_utf16().collect();
    let c: Vec<u16> = format!("{title}\0").encode_utf16().collect();
    unsafe {
        MessageBoxW(None, PCWSTR(t.as_ptr()), PCWSTR(c.as_ptr()), MB_OK | MB_ICONERROR | MB_SETFOREGROUND);
    }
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
    fn reads_description_and_icon_of_system_exe() {
        let notepad = r"C:\Windows\System32\notepad.exe";
        if !Path::new(notepad).exists() {
            return;
        }
        assert!(!file_description(notepad).is_empty());
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("n.png");
        assert!(extract_icon_png(notepad, &out));
        assert!(std::fs::metadata(&out).unwrap().len() > 100);
    }
}
