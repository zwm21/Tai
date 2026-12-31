//! What Tai takes on the disk, by kind (设置 › 数据 › 存储占用), and giving back what it does not need: this and [`icon_files::clean`].

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

use crate::db::Db;
use crate::{app_merge, icon_files, legacy, resort_apply};

/// A file in a folder.
#[derive(Debug, Clone)]
pub struct DirFile {
    pub name: String,
    pub path: PathBuf,
    pub bytes: u64,
    /// The same for two names of one file; 0 = the disk does not say.
    pub id: u64,
}

/// The files right in `dir`.
pub(crate) fn files(dir: &Path) -> std::io::Result<Vec<DirFile>> {
    #[cfg(windows)]
    if let Ok(v) = crate::win::list_files(dir) {
        return Ok(v);
    }
    let one = |e: std::fs::DirEntry| {
        let m = e.metadata().ok().filter(|m| m.is_file())?;
        #[cfg(unix)]
        let id = {
            use std::os::unix::fs::MetadataExt;
            m.ino()
        };
        #[cfg(not(unix))]
        let id = 0;
        Some(DirFile { name: e.file_name().to_string_lossy().into_owned(), path: e.path(), bytes: m.len(), id })
    };
    Ok(std::fs::read_dir(dir)?.flatten().filter_map(one).collect())
}

/// Where Tai keeps things.
pub struct Places<'a> {
    pub root: &'a Path,
    pub program: Option<PathBuf>,
    /// The folder of WebView2.
    pub page: Option<PathBuf>,
    /// The files of the automatic backup ([`there`]).
    pub backups: Vec<(PathBuf, u64)>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Part {
    /// `set.storage.<key>` on the page.
    pub key: &'static str,
    pub bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Usage {
    pub total: u64,
    /// Largest first, without empty ones.
    pub parts: Vec<Part>,
}

impl Usage {
    pub fn of(&self, key: &str) -> u64 {
        self.parts.iter().find(|p| p.key == key).map_or(0, |p| p.bytes)
    }
}

/// Those of `listed` that are in `folder`, with their size. The folder is asked once: it can be on a network that is not
/// there, and that takes its time.
pub fn there(folder: &Path, listed: &[PathBuf]) -> Vec<(PathBuf, u64)> {
    let listed: HashSet<String> = listed.iter().map(|p| key(p)).collect();
    files(folder).unwrap_or_default().into_iter().filter(|f| listed.contains(&key(&f.path))).map(|f| (f.path, f.bytes)).collect()
}

pub fn measure(db: &Db, at: &Places) -> Usage {
    let data = at.root.join("Data");
    let size = |p: &Path| std::fs::metadata(p).map_or(0, |m| m.len());
    let whole = size(db.path());
    let (indexes, free) = inside(db.path()).unwrap_or_else(|e| {
        log::warn!("storage: {e:#}");
        (0, 0)
    });
    let backups: u64 = at.backups.iter().map(|b| b.1).sum();
    let listed: HashSet<String> = at.backups.iter().map(|b| key(&b.0)).collect();
    let own: HashSet<String> = copies_in(at.root).iter().map(|p| key(p)).collect();
    let copies = all(&data.join("backup"), &|p| own.contains(&key(p)));
    let is_other = |p: &Path| p != db.path() && !own.contains(&key(p)) && !listed.contains(&key(p));
    let other = all(&data, &is_other) + all(&at.root.join("AppIcons"), &|_| true) + all(&at.root.join("Log"), &|_| true);
    let parts = [
        ("icons", once(&at.root.join(icon_files::DIR))),
        ("records", whole.saturating_sub(indexes + free)),
        ("indexes", indexes),
        ("free", free),
        ("copies", copies),
        ("backups", backups),
        ("page", at.page.as_deref().map_or(0, |p| all(p, &|_| true))),
        ("program", at.program.as_deref().map_or(0, size)),
        ("other", other),
    ];
    let mut parts: Vec<Part> = parts.into_iter().filter(|p| p.1 > 0).map(|(key, bytes)| Part { key, bytes }).collect();
    parts.sort_by_key(|p| std::cmp::Reverse(p.bytes));
    Usage { total: parts.iter().map(|p| p.bytes).sum(), parts }
}

fn key(p: &Path) -> String {
    p.to_string_lossy().replace('/', "\\").to_lowercase()
}

/// The size of the files in `dir`, a file with several names once.
fn once(dir: &Path) -> u64 {
    let mut seen = HashSet::new();
    files(dir).map_or(0, |v| v.iter().filter(|f| f.id == 0 || seen.insert(f.id)).map(|f| f.bytes).sum())
}

/// The size of the files in `dir` and its folders.
fn all(dir: &Path, counts: &dyn Fn(&Path) -> bool) -> u64 {
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    let one = |e: std::fs::DirEntry| match e.metadata() {
        Ok(m) if m.is_dir() => all(&e.path(), counts),
        Ok(m) if m.is_file() && counts(&e.path()) => m.len(),
        _ => 0,
    };
    rd.flatten().map(one).sum()
}

/// The bytes of the indexes and of the empty pages in a database file. On a connection of its own and index by index: they
/// are read from end to end, and recording must not wait for that.
fn inside(file: &Path) -> Result<(u64, u64)> {
    let c = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).context("open the database")?;
    c.busy_timeout(Duration::from_secs(5))?;
    let names: Vec<String> = c.prepare("SELECT name FROM sqlite_master WHERE type='index'")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    let mut s = c.prepare("SELECT COALESCE(SUM(pgsize),0) FROM dbstat WHERE aggregate=TRUE AND name=?1")?;
    let mut indexes = 0;
    for n in names {
        indexes += s.query_row([n], |r| r.get::<_, i64>(0))?;
    }
    let ask = |what: &str| c.query_row(&format!("PRAGMA {what}"), [], |r| r.get::<_, i64>(0));
    Ok((indexes as u64, (ask("freelist_count")? * ask("page_size")?) as u64))
}

/// Why nothing was done.
#[derive(Debug, thiserror::Error)]
pub enum CleanError {
    #[error("not enough disk space, {need} bytes needed")]
    NoSpace { need: u64 },
    #[error("{0:#}")]
    Failed(#[from] anyhow::Error),
}

/// Write the database anew when that gives room back; nothing is recorded meanwhile. No record changes. The caller keeps
/// backups and imports away.
pub fn compact(db: &Db) -> Result<(), CleanError> {
    if inside(db.path())?.1 < 1 << 20 {
        return Ok(());
    }
    // SQLite writes the new database into the folder for temporary files first, and what was there beside the old one.
    let need = 2 * std::fs::metadata(db.path()).map_or(0, |m| m.len()) + (20 << 20);
    for dir in [db.path().parent().unwrap_or(db.path()).to_path_buf(), std::env::temp_dir()] {
        if crate::backup::free_bytes(&dir).is_some_and(|free| free < need) {
            return Err(CleanError::NoSpace { need });
        }
    }
    Ok(db.compact()?)
}

/// The copies of the database that Tai has made before an import, a merge of apps and 换成系统分类. One with another name is
/// the user's.
fn copies_in(root: &Path) -> Vec<PathBuf> {
    let of = |prefix| legacy::own_backups(root, prefix).into_iter().map(|b| b.1);
    [legacy::BEFORE_IMPORT, app_merge::BEFORE_MERGE, resort_apply::BEFORE_RESORT, crate::store::BEFORE_REPAIR]
        .into_iter()
        .flat_map(of)
        .collect()
}

/// Delete them. One that cannot be deleted does not keep the others.
pub fn drop_copies(root: &Path) -> Result<()> {
    let mut all = Ok(());
    for p in copies_in(root) {
        all = all.and(std::fs::remove_file(&p).with_context(|| format!("delete {}", p.display())));
    }
    all
}

#[cfg(test)]
#[path = "storage_tests.rs"]
mod tests;
