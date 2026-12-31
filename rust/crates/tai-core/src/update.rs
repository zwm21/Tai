//! Check for a newer release (#294): one GET to the GitHub API, only when the user clicks 检查更新 or 下载并更新, or switched
//! on 启动时检查更新. Nothing is uploaded. Getting the new version is in `update_get.rs`.

use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

const LATEST: &str = "https://api.github.com/repos/woijfwefw/Tai/releases/latest";
const RELEASES: &str = "https://github.com/woijfwefw/Tai/releases";
/// Only for a build that tests updating against a server on this computer, `http://127.0.0.1:<port>/latest`
/// (installer-test.yml). A release is built without it.
const TEST_API: Option<&str> = option_env!("TAI_UPDATE_TEST_API");
/// This is such a build.
pub const TEST: bool = TEST_API.is_some();
/// In `Data/`, next to the config.
pub const STATE_FILE: &str = "update-state.json";

/// Longer release notes are cut: they are kept in the state file.
const NOTES_MAX: usize = 20_000;
/// Nothing larger is downloaded; the setup of 2.7 has 5 MB, the zip 7.
const FILE_MAX: u64 = 64 << 20;

/// Where releases come from, and how patient Tai is with it.
#[derive(Debug, Clone)]
pub struct Source {
    pub(crate) latest: String,
    /// The files are at `<files>/<tag>/<name>`.
    pub(crate) files: String,
    /// GitHub. Without it: the test server or one of a unit test.
    pub(crate) https: bool,
    /// The longest wait for the next bytes of a download, and the first pause before trying again.
    pub(crate) read: Duration,
    pub(crate) pause: Duration,
}

impl Source {
    fn github() -> Self {
        Self { latest: LATEST.into(), files: format!("{RELEASES}/download"), https: true, read: Duration::from_secs(30), pause: Duration::from_secs(1) }
    }

    pub fn of_build() -> Self {
        match TEST_API.and_then(|u| u.strip_suffix("/latest")).filter(|u| u.starts_with("http://127.0.0.1:")) {
            Some(u) => Self { latest: format!("{u}/latest"), files: format!("{u}/download"), https: false, ..Self::github() },
            None => Self::github(),
        }
    }

    /// The ways to ask, best first (see [`crate::proxy::ways`]).
    pub(crate) fn agents(&self, set: impl Fn(Builder) -> Builder) -> Vec<ureq::Agent> {
        let ways = if self.https { crate::proxy::ways() } else { vec![None] };
        let agent = |proxy| {
            let b = ureq::Agent::config_builder().user_agent("Tai").https_only(self.https).proxy(proxy);
            ureq::Agent::new_with_config(set(b).build())
        };
        ways.into_iter().map(agent).collect()
    }
}

type Builder = ureq::config::ConfigBuilder<ureq::typestate::AgentScope>;

/// A file of a release, as GitHub describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    /// Lower case hex digits.
    pub sha256: String,
}

/// A published release: version without the leading `v`, its page, and what is new (Markdown, both languages).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub notes: String,
    /// Sizes of the files Tai can update itself with; 0 = not there.
    pub setup_size: u64,
    pub zip_size: u64,
    /// The files themselves: only right after asking GitHub, never from the state file.
    #[serde(skip)]
    pub setup: Option<Asset>,
    #[serde(skip)]
    pub zip: Option<Asset>,
}

impl Release {
    /// Only the version is known.
    pub fn page_of(version: &str) -> Self {
        Self { version: version.into(), url: RELEASES.into(), ..Self::default() }
    }
}

/// An update Tai has started; the next start tells how it went.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Installing {
    pub from: String,
    pub to: String,
}

/// A release newer than the running version, for the page.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    #[serde(flatten)]
    pub release: Release,
    /// The running version.
    pub current: String,
    /// The dialog about it was open already: it does not open by itself again.
    pub told: bool,
    /// 跳过这个版本: only 检查更新 still shows it.
    pub skipped: bool,
}

/// The day of the last check and the release it found, so a restart neither asks again nor forgets the answer; and what
/// the user was told or has said about it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct State {
    pub checked: Option<NaiveDate>,
    pub latest: Option<Release>,
    /// The version whose dialog was open.
    pub told: Option<String>,
    /// 跳过这个版本.
    pub skipped: Option<String>,
    /// Tai asked whether to check after starting.
    pub asked: bool,
    pub installing: Option<Installing>,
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
    pub fn newer_than(&self, current: &str) -> Option<Update> {
        let release = self.latest.clone().filter(|r| is_newer(&r.version, current))?;
        let is = |v: &Option<String>| v.as_ref() == Some(&release.version);
        let (told, skipped) = (is(&self.told), is(&self.skipped));
        Some(Update { release, current: current.into(), told, skipped })
    }

    /// The same, but nothing about a version the user skipped.
    pub fn to_tell(&self, current: &str) -> Option<Update> {
        self.newer_than(current).filter(|u| !u.skipped)
    }

    /// Whether to ask the user about checking after starting: once, and not somebody who has checked before. They know
    /// the switch, and may have turned it off.
    pub fn ask(&mut self) -> bool {
        !std::mem::replace(&mut self.asked, true) && self.checked.is_none()
    }
}

/// Ask GitHub for the latest release (drafts and pre-releases are never "latest").
pub fn fetch_latest(source: &Source) -> Result<Release> {
    let agents = source.agents(|b| b.timeout_connect(Some(Duration::from_secs(5))).timeout_global(Some(Duration::from_secs(10))));
    let ask = |agent: &ureq::Agent| {
        let mut resp = agent.get(&source.latest).header("Accept", "application/vnd.github+json").call()?;
        resp.body_mut().with_config().limit(1024 * 1024).read_to_string()
    };
    let mut answer = ask(&agents[0]);
    for agent in &agents[1..] {
        if let Err(e) = &answer {
            log::info!("update check: {}; again without the proxy", crate::diag::scrub_urls(&e.to_string()));
            answer = ask(agent);
        }
    }
    parse_release(&answer?, source)
}

/// The setup and the portable zip of `version` for this processor. The Arm64 names sort after the x64 setup, because
/// Tai 1.x downloads the first file of a release.
fn file_names(version: &str) -> (String, String) {
    if cfg!(target_os = "macos") {
        let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" };
        (format!("Tai_macos_{version}_{arch}.dmg"), format!("Tai_macos_{version}_{arch}.app.tar.gz"))
    } else if cfg!(target_arch = "aarch64") {
        (format!("Tai_arm64_{version}-setup.exe"), format!("Tai_arm64_{version}_portable.zip"))
    } else {
        (format!("Tai_{version}_x64-setup.exe"), format!("Tai_{version}_x64_portable.zip"))
    }
}

fn parse_release(json: &str, source: &Source) -> Result<Release> {
    #[derive(Deserialize)]
    struct Latest {
        tag_name: String,
        #[serde(default)]
        html_url: String,
        body: Option<String>,
        #[serde(default)]
        assets: Vec<File>,
    }
    #[derive(Deserialize)]
    struct File {
        name: String,
        #[serde(default)]
        state: String,
        #[serde(default)]
        size: u64,
        digest: Option<String>,
        #[serde(default)]
        browser_download_url: String,
    }
    let r: Latest = serde_json::from_str(json).context("unexpected answer")?;
    let version = r.tag_name.trim().trim_start_matches(['v', 'V']).to_string();
    version_key(&version).context("the release tag is not a version")?;
    // This page gets opened in the browser: only ever a GitHub one.
    let url = if r.html_url.starts_with("https://github.com/") { r.html_url } else { RELEASES.into() };
    let notes = r.body.unwrap_or_default().trim().chars().take(NOTES_MAX).collect();
    // Exactly the file of this version, whole, with a hash to check it by; else the page is all there is.
    let file = |name: String| {
        let f = r.assets.iter().find(|f| f.name == name)?;
        let sha256 = f.digest.as_deref()?.strip_prefix("sha256:")?.to_ascii_lowercase();
        let good = f.state == "uploaded"
            && (1..=FILE_MAX).contains(&f.size)
            && f.browser_download_url == format!("{}/{}/{name}", source.files, r.tag_name)
            && sha256.len() == 64
            && sha256.bytes().all(|b| b.is_ascii_hexdigit());
        good.then(|| Asset { url: f.browser_download_url.clone(), size: f.size, sha256, name })
    };
    let (setup, zip) = file_names(&version);
    let (setup, zip) = (file(setup), file(zip));
    let size = |f: &Option<Asset>| f.as_ref().map_or(0, |f| f.size);
    Ok(Release { url, notes, setup_size: size(&setup), zip_size: size(&zip), setup, zip, version })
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

    fn parse_release(json: &str) -> Result<Release> {
        super::parse_release(json, &Source::github())
    }

    #[test]
    fn reads_the_answer() {
        let r = parse_release(r#"{"tag_name":"v2.1.0","html_url":"https://github.com/o/r/releases/tag/v2.1.0","assets":[]}"#).unwrap();
        assert_eq!(r, Release { version: "2.1.0".into(), url: "https://github.com/o/r/releases/tag/v2.1.0".into(), ..Release::default() });
        let r = parse_release(r#"{"tag_name":"2.1.0","html_url":"file:///C:/x.exe","body":null}"#).unwrap();
        assert_eq!((r.url.as_str(), r.notes.as_str()), (RELEASES, ""), "only a GitHub page is ever opened");
        let r = parse_release(r###"{"tag_name":"2.1.0","body":"## 新功能\r\n\r\n- **圆角**\r\n"}"###).unwrap();
        assert_eq!(r.notes, "## 新功能\r\n\r\n- **圆角**");
        let long = serde_json::json!({ "tag_name": "2.1.0", "body": "圆".repeat(NOTES_MAX + 5) }).to_string();
        assert_eq!(parse_release(&long).unwrap().notes.chars().count(), NOTES_MAX);
        assert!(parse_release(r#"{"tag_name":"nightly"}"#).is_err());
        assert!(parse_release(r#"{"message":"Not Found"}"#).is_err());
        assert!(parse_release("<html>").is_err());
    }

    #[test]
    fn takes_only_the_files_of_the_release() {
        let hash = "Ab".repeat(32);
        let file = |name: &str| {
            serde_json::json!({
                "name": name, "state": "uploaded", "size": 5_480_987, "digest": format!("sha256:{hash}"),
                "browser_download_url": format!("https://github.com/woijfwefw/Tai/releases/download/v2.8.0/{name}"),
            })
        };
        let read = |assets: Vec<serde_json::Value>| parse_release(&serde_json::json!({ "tag_name": "v2.8.0", "assets": assets }).to_string()).unwrap();
        let (setup, zip) = &file_names("2.8.0");
        let r = read(vec![file(&format!("{setup}.sha256")), file(setup), file(zip), file("Tai_extension_chrome_2.8.0.zip")]);
        let s = r.setup.clone().unwrap();
        assert_eq!((&s.name, s.size, s.sha256), (setup, 5_480_987, hash.to_lowercase()));
        assert_eq!((&r.zip.as_ref().unwrap().name, r.setup_size, r.zip_size), (zip, 5_480_987, 5_480_987));

        for (what, key, value) in [
            ("other host", "browser_download_url", serde_json::json!(format!("https://example.com/woijfwefw/Tai/releases/download/v2.8.0/{setup}"))),
            ("other version", "browser_download_url", serde_json::json!(format!("https://github.com/woijfwefw/Tai/releases/download/v2.7.0/{setup}"))),
            ("no hash", "digest", serde_json::Value::Null),
            ("short hash", "digest", serde_json::json!("sha256:abcd")),
            ("no hash digits", "digest", serde_json::json!(format!("sha256:{}", "zz".repeat(32)))),
            ("other hash", "digest", serde_json::json!(format!("sha512:{hash}"))),
            ("still uploading", "state", serde_json::json!("starter")),
            ("empty", "size", serde_json::json!(0)),
            ("too large", "size", serde_json::json!(FILE_MAX + 1)),
            ("other name", "name", serde_json::json!(file_names("2.7.0").0)),
        ] {
            let mut bad = file(setup);
            bad[key] = value;
            let r = read(vec![bad, file(zip)]);
            assert_eq!((r.setup, r.setup_size), (None, 0), "{what}");
            assert!(r.zip.is_some(), "{what}");
        }
    }

    #[test]
    fn remembers_the_last_check() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join(STATE_FILE);
        assert_eq!(State::load(&p), State::default());
        let s = State {
            checked: NaiveDate::from_ymd_opt(2026, 1, 5),
            latest: Some(Release { version: "2.1.0".into(), url: RELEASES.into(), notes: "- 圆角".into(), setup_size: 5, ..Release::default() }),
            installing: Some(Installing { from: "2.0.0".into(), to: "2.1.0".into() }),
            ..State::default()
        };
        s.save(&p).unwrap();
        let back = State::load(&p);
        assert_eq!(back, s);
        assert_eq!(back.newer_than("2.0.0").map(|u| (u.release.version, u.release.notes, u.current)), Some(("2.1.0".into(), "- 圆角".into(), "2.0.0".into())));
        assert_eq!(back.newer_than("2.1.0"), None, "after the update the old answer says nothing");
        std::fs::write(&p, "{bad").unwrap();
        assert_eq!(State::load(&p), State::default());
        // written by 2.5
        std::fs::write(&p, r#"{"checked":"2026-12-20","latest":{"version":"2.6.0","url":"u"}}"#).unwrap();
        let u = State::load(&p).to_tell("2.5.0").unwrap();
        assert_eq!((u.release.notes.as_str(), u.told, u.release.setup_size), ("", false, 0));
        assert_eq!(State::load(&p).installing, None);
        // Where to get it is asked again before every download.
        let asset = Asset { name: "n".into(), url: "u".into(), size: 5, sha256: "h".into() };
        let s = State { latest: Some(Release { setup: Some(asset), setup_size: 5, ..Release::default() }), ..State::default() };
        s.save(&p).unwrap();
        let back = State::load(&p).latest.unwrap();
        assert_eq!((back.setup, back.setup_size), (None, 5));
    }

    #[test]
    fn a_version_is_told_once_and_can_be_skipped() {
        let release = |v: &str| Some(Release { version: v.into(), ..Release::default() });
        let mut s = State { latest: release("2.6.0"), ..State::default() };
        let told = |s: &State| s.to_tell("2.5.0").map(|u| u.told);
        assert_eq!(told(&s), Some(false));
        s.told = Some("2.6.0".into());
        assert_eq!(told(&s), Some(true));
        s.skipped = Some("2.6.0".into());
        assert_eq!(told(&s), None);
        assert!(s.newer_than("2.5.0").unwrap().skipped, "检查更新 still finds it");
        // the next one is news again
        s.latest = release("2.6.1");
        assert_eq!(told(&s), Some(false));
        assert_eq!(s.to_tell("2.6.1"), None);
        let json = serde_json::to_value(s.to_tell("2.5.0").unwrap()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "version": "2.6.1", "url": "", "notes": "", "setupSize": 0, "zipSize": 0, "current": "2.5.0", "told": false, "skipped": false })
        );
    }

    #[test]
    fn asks_once_about_checking() {
        let mut s = State::default();
        assert_eq!((s.ask(), s.ask()), (true, false));
        let mut s = State { checked: NaiveDate::from_ymd_opt(2026, 1, 5), ..State::default() };
        assert!(!s.ask(), "has checked before");
    }

    /// Asks the real GitHub API: `cargo test -p tai-core -- --ignored asks_github`.
    #[test]
    #[ignore]
    fn asks_github() {
        let r = fetch_latest(&Source::github()).unwrap();
        assert!(version_key(&r.version).is_some() && r.url.starts_with("https://github.com/"), "{r:?}");
        assert!(r.setup.is_some() && r.zip.is_some(), "{r:?}");
        assert!(!r.notes.is_empty());
        println!("{} {} {} chars", r.version, r.url, r.notes.chars().count());
    }
}
