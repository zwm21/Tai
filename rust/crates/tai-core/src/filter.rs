//! Which apps and URLs get tracked (ignore lists, whitelist, built-in exclusions).

use std::collections::HashSet;

use regex::Regex;

use crate::config::Behavior;
use crate::url;

/// Processes never tracked (system shell components and Tai itself).
pub const DEFAULT_IGNORE_PROCESS: &[&str] = &[
    "Tai",
    "tai",
    "tai-app",
    "SearchHost",
    "Taskmgr",
    "ApplicationFrameHost",
    "StartMenuExperienceHost",
    "ShellExperienceHost",
    "OpenWith",
    "Updater",
    "LockApp",
    "dwm",
    "SystemSettingsAdminFlows",
];

const DEFAULT_IGNORE_URL: &[&str] = &["^chrome://(.*)", "^edge://(.*)", "^view-source:(.*)", "^about:(.*)", "^moz-extension://(.*)"];

/// An entry is treated as a regex if it contains regex metacharacters (C# rule).
fn looks_like_process_regex(s: &str) -> bool {
    s.chars().any(|c| matches!(c, '.' | '*' | '?' | '{' | '\\' | '[' | '^' | '|'))
}

fn looks_like_url_regex(s: &str) -> bool {
    s.chars().any(|c| matches!(c, '*' | '$' | '!' | '(' | ')' | '{' | '\\' | '[' | '^' | '|'))
}

fn compile(list: &[String], is_regex: fn(&str) -> bool) -> (HashSet<String>, Vec<Regex>) {
    let mut names = HashSet::new();
    let mut regs = Vec::new();
    for e in list {
        let e = e.trim();
        if e.is_empty() {
            continue;
        }
        if is_regex(e) {
            match Regex::new(e) {
                Ok(r) => regs.push(r),
                Err(err) => log::warn!("invalid regex '{e}': {err}"),
            }
        } else {
            names.insert(e.to_string());
        }
    }
    (names, regs)
}

/// Compiled filter rules; rebuild with [`Filter::new`] whenever the config changes.
pub struct Filter {
    ignore_names: HashSet<String>,
    ignore_regs: Vec<Regex>,
    white_enabled: bool,
    white_names: HashSet<String>,
    white_regs: Vec<Regex>,
    url_domains: HashSet<String>,
    /// The user's URL regexes first, then the built-in ones ([`DEFAULT_IGNORE_URL`]).
    url_regs: Vec<Regex>,
    /// How many of `url_regs` come from the user's list.
    url_user_regs: usize,
}

impl Filter {
    pub fn new(b: &Behavior) -> Self {
        let (ignore_names, ignore_regs) = compile(&b.ignore_process_list, looks_like_process_regex);
        let (white_names, white_regs) = compile(&b.process_white_list, looks_like_process_regex);
        let (url_domains, mut url_regs) = compile(&b.ignore_url_list, looks_like_url_regex);
        let url_user_regs = url_regs.len();
        url_regs.extend(DEFAULT_IGNORE_URL.iter().map(|r| Regex::new(r).expect("builtin regex")));
        Self {
            ignore_names,
            ignore_regs,
            white_enabled: b.is_white_list && !b.process_white_list.is_empty(),
            white_names,
            white_regs,
            url_domains,
            url_regs,
            url_user_regs,
        }
    }

    /// Whether this process (by name and executable path) should be tracked.
    pub fn should_track_app(&self, process: &str, exe_path: &str) -> bool {
        if process.is_empty() || exe_path.is_empty() || DEFAULT_IGNORE_PROCESS.contains(&process) {
            return false;
        }
        if self.is_app_ignored(process, exe_path) {
            return false;
        }
        if self.white_enabled {
            let white = self.white_names.contains(process)
                || self.white_regs.iter().any(|r| r.is_match(process) || r.is_match(exe_path));
            if !white {
                return false;
            }
        }
        true
    }

    /// Matched by the user's ignore list (exact name or regex on name/path).
    pub fn is_app_ignored(&self, process: &str, exe_path: &str) -> bool {
        self.ignore_names.contains(process) || self.ignore_regs.iter().any(|r| r.is_match(process) || r.is_match(exe_path))
    }

    pub fn is_url_ignored(&self, page_url: &str) -> bool {
        if page_url.is_empty() {
            return true;
        }
        self.url_domains.contains(&url::domain(page_url)) || self.url_regs.iter().any(|r| r.is_match(page_url))
    }

    /// Matched by the user's own URL ignore list (exact domain or regex), leaving out the built-in rules
    /// (`chrome://` and the like). Used to clear the data of ignored sites (#383).
    pub fn is_url_ignored_by_user(&self, page_url: &str) -> bool {
        !page_url.is_empty()
            && (self.url_domains.contains(&url::domain(page_url)) || self.url_regs[..self.url_user_regs].iter().any(|r| r.is_match(page_url)))
    }

    /// True when the user's URL ignore list has at least one usable rule.
    pub fn has_user_url_rules(&self) -> bool {
        !self.url_domains.is_empty() || self.url_user_regs > 0
    }

    /// True when only a regex (not an exact entry) ignores this domain.
    pub fn is_url_regex_ignored(&self, page_url: &str) -> bool {
        self.url_regs.iter().any(|r| r.is_match(page_url))
    }
}

// ------------------------------------------------------------- background apps / local sites

/// Words in an app's process name or description that mark installers / updaters (case-sensitive,
/// the listed case variants only — same list as the approved Apps-page mock).
const BG_JUNK: &[&str] = &[
    "安装", "setup", "Setup", "SETUP", "install", "Install", "INSTALL", "Update", "update", "updater", "Updater", "卸载",
    ".tmp", "Uninstall", "uninst", "Unins", "Installer", "redist", "Redist",
];
/// Words that mark system helpers / hosts / services.
const BG_SYS: &[&str] = &[
    "Host", "Broker", "Surrogate", "Service", "服务", "rundll32", "regsvr32", "dllhost", "WerFault", "问题报告", "crashpad",
    "WebView", "webview", "AppEx", "helper", "Helper", "msiexec",
];
/// Apps used at least this long (all time) are never background, except [`BG_ALWAYS`].
pub const BG_MAX_TOTAL_SECONDS: i64 = 50 * 3600;
/// Matched apps that stay background however long they ran.
const BG_ALWAYS: &[&str] = &["steamwebhelper", "WeChatAppEx"];

/// "后台程序" rule (design 14 §7.5), shared by the Apps list and its charts so their numbers agree:
/// the process name or description contains an installer / system-helper word AND the app was used
/// less than 50 h in total (steamwebhelper / WeChatAppEx: always).
pub fn is_background_app(process: &str, description: &str, total_seconds: i64) -> bool {
    if total_seconds >= BG_MAX_TOTAL_SECONDS && !BG_ALWAYS.contains(&process) {
        return false;
    }
    BG_JUNK.iter().chain(BG_SYS).any(|w| process.contains(w) || description.contains(w))
}

/// 安装 / 更新程序 (design 16 §3.5): the process name, the description or the file name (last segment of `file`)
/// contains one of the installer / updater words of [`BG_JUNK`] (case-sensitive, like [`is_background_app`]).
/// Unlike the 后台程序 rule there is no 50 h cap: an installer stays an installer however long it ran.
pub fn is_installer(process: &str, description: &str, file: &str) -> bool {
    let base = file.rsplit(['\\', '/']).next().unwrap_or(file);
    BG_JUNK.iter().any(|w| process.contains(w) || description.contains(w) || base.contains(w))
        || versioned_package(process)
        || versioned_package(base)
}

/// A downloaded package name: a `-1.2.3` version together with a platform / pre-release word
/// (`T3-Code-0.1.11-x64`, `deepseek-harness-0.2.2-rc.5-win-x64`, `QQ-9.9.15-26909-win64`).
fn versioned_package(name: &str) -> bool {
    static VER: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    static TAG: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let ver = VER.get_or_init(|| Regex::new(r"-\d+\.\d+\.\d+").expect("regex"));
    let tag = TAG.get_or_init(|| Regex::new(r"(?i)x64|win|(^|[-_.])rc([-_.\d]|$)").expect("regex"));
    ver.is_match(name) && tag.is_match(name)
}

/// "本机地址" rule for sites (design 14 §7.1): empty domain, `localhost`, any IPv4 literal (with or without a
/// port), `[::1]`, and browser-internal pages (`chrome-*`, `edge-*`, `about`, `file`).
pub fn is_local_site(domain: &str) -> bool {
    let d = domain.trim();
    if d.is_empty() || d.starts_with("localhost") || d.starts_with("[::1]") {
        return true;
    }
    if d.starts_with("chrome-") || d.starts_with("edge-") || d == "about" || d.starts_with("about:") || d == "file" || d.starts_with("file:") {
        return true;
    }
    // IPv4 literal: four dot-separated digit groups at the start (port / path allowed after).
    let host = d.split([':', '/']).next().unwrap_or(d);
    let parts: Vec<&str> = host.split('.').collect();
    parts.len() == 4 && parts.iter().all(|p| !p.is_empty() && p.len() <= 3 && p.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_rules() {
        let b = Behavior {
            ignore_process_list: vec!["steam".into(), r"^C:\\Games\\.*".into()],
            ..Default::default()
        };
        let f = Filter::new(&b);
        assert!(!f.should_track_app("steam", r"C:\steam.exe"));
        assert!(!f.should_track_app("game", r"C:\Games\game.exe"));
        assert!(!f.should_track_app("dwm", r"C:\Windows\dwm.exe"));
        assert!(f.should_track_app("Code", r"C:\Code.exe"));
        assert!(!f.should_track_app("Code", ""));
    }

    #[test]
    fn versioned_packages_are_installers() {
        assert!(is_installer("T3-Code-0.1.11-x64", "T3 Code is an open-source desktop app", r"C:\d\T3-Code-0.1.11-x64.exe"));
        assert!(is_installer("deepseek-harness-0.2.2-rc.5-win-x64", "Electron desktop shell", ""));
        assert!(is_installer("x", "", r"C:\Users\a\Downloads\QQ-9.9.15-26909-win64.exe"));
        assert!(!is_installer("python-3.12.5", "Python", r"C:\p\python-3.12.5.exe"), "a version alone is not enough");
        assert!(!is_installer("winword", "Microsoft Word", r"C:\Office\WINWORD.EXE"), "a platform word alone is not enough");
        assert!(!is_installer("studio64", "Android Studio", r"D:\android-studio-2024.3.2.14-windows\bin\studio64.exe"));
    }

    #[test]
    fn whitelist() {
        let b = Behavior { is_white_list: true, process_white_list: vec!["Code".into()], ..Default::default() };
        let f = Filter::new(&b);
        assert!(f.should_track_app("Code", r"C:\Code.exe"));
        assert!(!f.should_track_app("chrome", r"C:\chrome.exe"));
    }

    #[test]
    fn url_rules() {
        let b = Behavior { ignore_url_list: vec!["localhost:3000".into(), r"^https://mail\.".into()], ..Default::default() };
        let f = Filter::new(&b);
        assert!(f.is_url_ignored("http://localhost:3000/x"));
        assert!(f.is_url_ignored("https://mail.google.com/"));
        assert!(f.is_url_ignored("chrome://settings"));
        assert!(!f.is_url_ignored("https://github.com"));
        // the user's own rules only (no chrome://)
        assert!(f.has_user_url_rules());
        assert!(f.is_url_ignored_by_user("http://localhost:3000/x") && f.is_url_ignored_by_user("https://mail.google.com/"));
        assert!(!f.is_url_ignored_by_user("chrome://settings") && !f.is_url_ignored_by_user(""));
        assert!(!Filter::new(&Behavior::default()).has_user_url_rules());
        // a bad regex entry is skipped, not fatal
        let f = Filter::new(&Behavior { ignore_url_list: vec!["(".into()], ..Default::default() });
        assert!(!f.is_url_ignored("https://github.com"));
    }
}
