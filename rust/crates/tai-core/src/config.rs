//! `Data/AppConfig.json`, field-compatible with the C# `ConfigModel` (PascalCase keys).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct General {
    pub is_startatboot: bool,
    /// 0 = light, 1 = dark, 2 = follow system (new in the Rust version).
    pub theme: i32,
    pub theme_color: String,
    pub is_save_window_size: bool,
    pub window_width: f64,
    pub window_height: f64,
    /// 0 overview, 1 chart, 2 detail, 3 category.
    pub start_page: i32,
    pub is_startup_show_main_window: bool,
    /// Option index: shows `value + 1` items.
    pub index_page_frequent_use_num: i32,
    /// Option index: shows `value + 1` items.
    pub index_page_more_num: i32,
    pub is_web_enabled: bool,
}

impl Default for General {
    fn default() -> Self {
        Self {
            is_startatboot: false,
            theme: 0,
            theme_color: "#2b20d9".into(),
            is_save_window_size: false,
            window_width: 815.0,
            window_height: 585.0,
            start_page: 0,
            is_startup_show_main_window: true,
            index_page_frequent_use_num: 2,
            index_page_more_num: 11,
            is_web_enabled: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct Behavior {
    pub is_sleep_watch: bool,
    #[serde(rename = "IgnoreProcessList")]
    pub ignore_process_list: Vec<String>,
    #[serde(rename = "IgnoreURLList")]
    pub ignore_url_list: Vec<String>,
    pub is_white_list: bool,
    pub process_white_list: Vec<String>,
}

impl Default for Behavior {
    fn default() -> Self {
        Self {
            is_sleep_watch: true,
            ignore_process_list: vec![],
            ignore_url_list: vec![],
            is_white_list: false,
            process_white_list: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct Link {
    pub name: String,
    pub process_list: Vec<String>,
}

impl Default for Link {
    fn default() -> Self {
        Self { name: "新的关联".into(), process_list: vec![] }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct Config {
    pub links: Vec<Link>,
    pub general: General,
    pub behavior: Behavior,
}

impl Config {
    /// Load the config; a missing file gives defaults, a corrupt file is backed up and replaced.
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                let text = text.trim_start_matches('\u{feff}');
                match serde_json::from_str::<Config>(text) {
                    Ok(c) => Ok(c),
                    Err(e) => {
                        log::error!("config parse failed ({e}); backing up and using defaults");
                        let _ = std::fs::copy(path, backup_path(path));
                        let c = Config::default();
                        c.save(path)?;
                        Ok(c)
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let c = Config::default();
                c.save(path)?;
                Ok(c)
            }
            Err(e) => Err(e).with_context(|| format!("read {}", path.display())),
        }
    }

    /// Atomic save (write temp file, then rename).
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    pub fn frequent_count(&self) -> usize {
        (self.general.index_page_frequent_use_num.max(0) + 1) as usize
    }

    pub fn more_count(&self) -> usize {
        (self.general.index_page_more_num.max(0) + 1) as usize
    }
}

fn backup_path(path: &Path) -> PathBuf {
    path.with_extension("json.bad")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_csharp_config() {
        let json = r##"{"Links":[{"Name":"写代码","ProcessList":["Code","WindowsTerminal"]}],
            "General":{"IsStartatboot":true,"Theme":1,"ThemeColor":"#ff0000","IsSaveWindowSize":false,
            "WindowWidth":815.0,"WindowHeight":585.0,"StartPage":0,"IsStartupShowMainWindow":true,
            "IndexPageFrequentUseNum":2,"IndexPageMoreNum":11,"IsWebEnabled":true},
            "Behavior":{"IsSleepWatch":true,"IgnoreProcessList":["steam"],"IgnoreURLList":["localhost"],
            "IsWhiteList":false,"ProcessWhiteList":[]}}"##;
        let c: Config = serde_json::from_str(json).unwrap();
        assert!(c.general.is_startatboot);
        assert_eq!(c.general.theme, 1);
        assert_eq!(c.behavior.ignore_url_list, vec!["localhost"]);
        assert_eq!(c.links[0].process_list.len(), 2);
        assert_eq!(c.frequent_count(), 3);
        // round-trips with the same key names
        let out = serde_json::to_string(&c).unwrap();
        assert!(out.contains("\"IgnoreURLList\""));
        assert!(out.contains("\"IsStartatboot\""));
    }

    #[test]
    fn missing_fields_use_defaults_and_corrupt_file_recovers() {
        let c: Config = serde_json::from_str(r#"{"General":{"Theme":1}}"#).unwrap();
        assert!(c.behavior.is_sleep_watch);
        assert_eq!(c.general.theme_color, "#2b20d9");

        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("AppConfig.json");
        std::fs::write(&p, "{not json").unwrap();
        let c = Config::load(&p).unwrap();
        assert_eq!(c, Config::default());
        assert!(p.with_extension("json.bad").exists());
    }
}
