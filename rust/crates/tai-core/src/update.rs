//! Check for a newer release (#294): one GET to the GitHub API, only when the user clicks 检查更新 or switched on
//! 启动时检查更新. Nothing is uploaded. The shell opens the download page; Tai never updates itself.

use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

const LATEST: &str = "https://api.github.com/repos/woijfwefw/Tai/releases/latest";
const RELEASES: &str = "https://github.com/woijfwefw/Tai/releases";
/// In `Data/`, next to the config.
pub const STATE_FILE: &str = "update-state.json";

/// A published release: version without the leading `v`, and its page.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Release {
    pub version: String,
    pub url: String,
}

/// The day of the last check and the release it found, so a restart neither asks again nor forgets the answer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct State {
    pub checked: Option<NaiveDate>,
    pub latest: Option<Release>,
}

impl State {
    /// A missing or unreadable file means never checked.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string(self)?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    /// The release found last, when it is newer than the running version.
    pub fn newer_than(&self, current: &str) -> Option<&Release> {
        self.latest.as_ref().filter(|r| is_newer(&r.version, current))
    }
}

/// Ask GitHub for the latest release (drafts and pre-releases are never "latest").
pub fn fetch_latest() -> Result<Release> {
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .user_agent("Tai")
            .https_only(true)
            .timeout_connect(Some(Duration::from_secs(5)))
            .timeout_global(Some(Duration::from_secs(10)))
            .build(),
    );
    let mut resp = agent.get(LATEST).header("Accept", "application/vnd.github+json").call()?;
    parse_release(&resp.body_mut().with_config().limit(1024 * 1024).read_to_string()?)
}

fn parse_release(json: &str) -> Result<Release> {
    #[derive(Deserialize)]
    struct Latest {
        tag_name: String,
        #[serde(default)]
        html_url: String,
    }
    let r: Latest = serde_json::from_str(json).context("unexpected answer")?;
    let version = r.tag_name.trim().trim_start_matches(['v', 'V']).to_string();
    version_key(&version).context("the release tag is not a version")?;
    // This page gets opened in the browser: only ever a GitHub one.
    let url = if r.html_url.starts_with("https://github.com/") { r.html_url } else { RELEASES.into() };
    Ok(Release { version, url })
}

/// `2.1.0` / `v2.1` / `1.5.0.6` / `2.1.0-beta.1` as (numbers, not a pre-release), ordered by version; None = not a
/// version.
fn version_key(v: &str) -> Option<([u64; 4], bool)> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let v = v.split('+').next()?; // build metadata does not count
    let (nums, pre) = v.split_once('-').map_or((v, None), |(n, p)| (n, Some(p)));
    let mut key = [0; 4];
    for (i, part) in nums.split('.').enumerate() {
        *key.get_mut(i)? = part.parse().ok()?;
    }
    Some((key, pre.is_none()))
}

/// Is `latest` a later version than `current`? False when either is not a version.
pub fn is_newer(latest: &str, current: &str) -> bool {
    matches!((version_key(latest), version_key(current)), (Some(l), Some(c)) if l > c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        for (latest, current) in [("2.0.1", "2.0.0"), ("v2.1", "2.0.9"), ("2.10.0", "2.9.0"), ("3", "2.9.9"), ("2.0.0", "2.0.0-beta.1"), ("2.0.0", "1.5.0.6")] {
            assert!(is_newer(latest, current), "{latest} > {current}");
            assert!(!is_newer(current, latest), "{current} < {latest}");
        }
        for (latest, current) in [("2.0.0", "2.0.0"), ("v2.0", "2.0.0"), ("2.0.0+7", "2.0.0"), ("nightly", "2.0.0"), ("", "2.0.0"), ("2.x", "1.0.0"), ("1.2.3.4.5", "1.0.0")] {
            assert!(!is_newer(latest, current), "{latest} is not newer than {current}");
        }
    }

    #[test]
    fn reads_the_answer() {
        let r = parse_release(r#"{"tag_name":"v2.1.0","html_url":"https://github.com/o/r/releases/tag/v2.1.0","assets":[]}"#).unwrap();
        assert_eq!(r, Release { version: "2.1.0".into(), url: "https://github.com/o/r/releases/tag/v2.1.0".into() });
        let r = parse_release(r#"{"tag_name":"2.1.0","html_url":"file:///C:/x.exe"}"#).unwrap();
        assert_eq!(r.url, RELEASES, "only a GitHub page is ever opened");
        assert!(parse_release(r#"{"tag_name":"nightly"}"#).is_err());
        assert!(parse_release(r#"{"message":"Not Found"}"#).is_err());
        assert!(parse_release("<html>").is_err());
    }

    #[test]
    fn remembers_the_last_check() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join(STATE_FILE);
        assert_eq!(State::load(&p), State::default());
        let s = State {
            checked: NaiveDate::from_ymd_opt(2026, 1, 5),
            latest: Some(Release { version: "2.1.0".into(), url: RELEASES.into() }),
        };
        s.save(&p).unwrap();
        let back = State::load(&p);
        assert_eq!(back, s);
        assert_eq!(back.newer_than("2.0.0").map(|r| r.version.as_str()), Some("2.1.0"));
        assert_eq!(back.newer_than("2.1.0"), None, "after the update the old answer says nothing");
        std::fs::write(&p, "{bad").unwrap();
        assert_eq!(State::load(&p), State::default());
    }

    /// Asks the real GitHub API: `cargo test -p tai-core -- --ignored asks_github`.
    #[test]
    #[ignore]
    fn asks_github() {
        let r = fetch_latest().unwrap();
        assert!(version_key(&r.version).is_some() && r.url.starts_with("https://github.com/"), "{r:?}");
        println!("{r:?}");
    }
}
