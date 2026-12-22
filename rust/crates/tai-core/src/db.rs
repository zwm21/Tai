//! SQLite storage, schema-compatible with the C# version's `Data/data.db`.
//!
//! Dates are stored as TEXT `yyyy-MM-dd HH:mm:ss` (local time), exactly like
//! System.Data.SQLite wrote them, so an existing database keeps working and the
//! old C# build can still read what we write.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use chrono::NaiveDateTime;
use parking_lot::{Mutex, MutexGuard};
use rusqlite::{Connection, OpenFlags};

pub const DATETIME_FMT: &str = "%Y-%m-%d %H:%M:%S";

/// Format a local date-time the way the C# app stored it.
pub fn fmt_dt(dt: NaiveDateTime) -> String {
    dt.format(DATETIME_FMT).to_string()
}

/// Parse a stored date-time. Accepts the C# format plus a few tolerated variants
/// (fractional seconds, `T` separator, date only).
pub fn parse_dt(s: &str) -> Option<NaiveDateTime> {
    let s = s.trim();
    for f in [DATETIME_FMT, "%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M:%S%.f"] {
        if let Ok(v) = NaiveDateTime::parse_from_str(s, f) {
            return Some(v);
        }
    }
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .ok()
        .and_then(|d| d.and_hms_opt(0, 0, 0))
}

/// Tables as created by the C# `SQLiteBuilder`. `IF NOT EXISTS` keeps existing data.
const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS "AppModels" ([ID] INTEGER PRIMARY KEY,[Name] nvarchar NULL DEFAULT '',[Alias] nvarchar NULL DEFAULT '',[Description] nvarchar NULL DEFAULT '',[File] nvarchar NULL DEFAULT '',[CategoryID] int NULL DEFAULT 0,[IconFile] nvarchar NULL DEFAULT '',[TotalTime] int NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS "CategoryModels" ([ID] INTEGER PRIMARY KEY,[Name] nvarchar NULL DEFAULT '',[IconFile] nvarchar NULL DEFAULT '',[Color] nvarchar NULL DEFAULT '',[IsDirectoryMath] INTEGER DEFAULT 0,[Directories] nvarchar NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS "DailyLogModels" ([ID] INTEGER PRIMARY KEY,[Date] datetime NULL DEFAULT '',[Time] int NULL DEFAULT 0,[AppModelID] int NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS "HoursLogModels" ([ID] INTEGER PRIMARY KEY,[DataTime] datetime NULL DEFAULT '',[Time] int NULL DEFAULT 0,[AppModelID] int NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS "WebBrowseLogModels" ([ID] INTEGER PRIMARY KEY,[UrlId] int NULL DEFAULT 0,[LogTime] datetime NULL DEFAULT '',[Duration] int NULL DEFAULT 0,[SiteId] int NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS "WebSiteModels" ([ID] INTEGER PRIMARY KEY,[Title] nvarchar NULL DEFAULT '',[Domain] nvarchar NULL DEFAULT '',[Alias] nvarchar NULL DEFAULT '',[CategoryID] int NULL DEFAULT 0,[IconFile] nvarchar NULL DEFAULT '',[Duration] int NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS "WebSiteCategoryModels" ([ID] INTEGER PRIMARY KEY,[Name] nvarchar NULL DEFAULT '',[IconFile] nvarchar NULL DEFAULT '',[Color] nvarchar NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS "WebUrlModels" ([ID] INTEGER PRIMARY KEY,[Title] nvarchar NULL DEFAULT '',[Url] nvarchar NULL DEFAULT '',[IconFile] nvarchar NULL DEFAULT '');
"#;

/// Tables only the Rust version uses. 1.x never reads them (it only touches its own tables), so adding them keeps the
/// file openable by 1.x.
///
/// `LinkLogModels`: time credited to apps through a 关联 group while another app of the group was in the foreground
/// (same shape as `HoursLogModels`, one row per app per clock hour, capped at 3600 s). It is kept out of
/// `HoursLogModels` / `DailyLogModels` so it never adds to screen time, hourly / daily bars, category totals or
/// rankings; only the linked app's own detail page shows it (issues #323 / #407).
const RUST_SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS "LinkLogModels" ([ID] INTEGER PRIMARY KEY,[DataTime] datetime NULL DEFAULT '',[Time] int NULL DEFAULT 0,[AppModelID] int NULL DEFAULT 0);
CREATE INDEX IF NOT EXISTS idx_link_app_time ON LinkLogModels(AppModelID, DataTime, Time);
"#;

/// Indexes the C# version never had. Plain indexes are invisible to the old app,
/// so adding them keeps the file backward compatible while making range queries fast.
const INDEXES: &str = r#"
CREATE INDEX IF NOT EXISTS idx_daily_date_app ON DailyLogModels(Date, AppModelID);
CREATE INDEX IF NOT EXISTS idx_hours_time_app ON HoursLogModels(DataTime, AppModelID);
CREATE INDEX IF NOT EXISTS idx_hours_app ON HoursLogModels(AppModelID);
CREATE INDEX IF NOT EXISTS idx_daily_app ON DailyLogModels(AppModelID);
CREATE INDEX IF NOT EXISTS idx_app_name ON AppModels(Name);
CREATE INDEX IF NOT EXISTS idx_weblog_time ON WebBrowseLogModels(LogTime);
CREATE INDEX IF NOT EXISTS idx_weblog_site ON WebBrowseLogModels(SiteId);
CREATE INDEX IF NOT EXISTS idx_weblog_url_time ON WebBrowseLogModels(UrlId, LogTime);
CREATE INDEX IF NOT EXISTS idx_site_domain ON WebSiteModels(Domain);
CREATE INDEX IF NOT EXISTS idx_url_url ON WebUrlModels(Url);
-- Covering indexes: every range aggregate below reads only index pages (no table lookups).
-- Measured on a 2.5-year real database (299k web rows, 90k hour rows).
CREATE INDEX IF NOT EXISTS idx_weblog_time_cover ON WebBrowseLogModels(LogTime, UrlId, SiteId, Duration);
CREATE INDEX IF NOT EXISTS idx_weblog_site_time ON WebBrowseLogModels(SiteId, LogTime, Duration, UrlId);
CREATE INDEX IF NOT EXISTS idx_hours_time_cover ON HoursLogModels(DataTime, AppModelID, Time);
CREATE INDEX IF NOT EXISTS idx_hours_app_time ON HoursLogModels(AppModelID, DataTime, Time);
CREATE INDEX IF NOT EXISTS idx_daily_date_cover ON DailyLogModels(Date, AppModelID, Time);
CREATE INDEX IF NOT EXISTS idx_daily_app_date ON DailyLogModels(AppModelID, Date, Time);
"#;

/// Columns added by later C# versions. Older databases may lack them.
const LATE_COLUMNS: &[(&str, &str, &str)] = &[
    ("AppModels", "Alias", "nvarchar NULL DEFAULT ''"),
    ("CategoryModels", "IsDirectoryMath", "INTEGER DEFAULT 0"),
    ("CategoryModels", "Directories", "nvarchar NULL DEFAULT ''"),
    ("WebSiteModels", "Alias", "nvarchar NULL DEFAULT ''"),
];

/// One serialized connection. All tracking writes are tiny, and the UI reads are
/// short aggregate queries, so a single mutex-guarded connection removes every
/// "database is locked" race the old reader/writer juggling had.
pub struct Db {
    path: PathBuf,
    conn: Mutex<Connection>,
    /// Memo of the all-time site day rows (categories.rs), keyed by the data version; see `categories::site_days_memo`.
    pub(crate) site_days: Mutex<Option<crate::categories::SiteDaysMemo>>,
    /// Bumped by every write to the browse log on this connection (the `site_days` key; app writes leave it alone).
    pub(crate) web_gen: std::sync::atomic::AtomicU64,
    /// Bumped when the whole content is replaced ([`Db::replace_from`]); part of every path-keyed cache key.
    pub(crate) epoch: std::sync::atomic::AtomicU64,
    /// Apps left out of statistics (`General.HideIgnoredInStats` + the ignore list); None = nothing is left out.
    /// Set by [`Db::set_stats_filter`] (the tracker's `Shared::set_config`).
    pub(crate) stats_rule: parking_lot::RwLock<Option<std::sync::Arc<crate::filter::Filter>>>,
    /// Bumped when the rule or the app rows it is matched against change (key of `stats_memo`).
    pub(crate) stats_gen: std::sync::atomic::AtomicU64,
    /// `((stats_gen, epoch), hidden app ids)`, see `store.rs` `stats_hidden`.
    pub(crate) stats_memo: Mutex<Option<crate::store::StatsMemo>>,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        let t0 = Instant::now();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
        }
        let existed = path.exists();
        let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
        )
        .with_context(|| format!("open {}", path.display()))?;
        conn.busy_timeout(Duration::from_secs(10))?;
        let opened = t0.elapsed();
        let report = migrate(&conn).context("migrate")?;
        log::info!(
            "database {} ({}, {:.1} MB): opened in {} ms; {}",
            path.display(),
            if existed { "existing" } else { "new" },
            size as f64 / 1_048_576.0,
            opened.as_millis(),
            report
        );
        Ok(Self::with_conn(path.to_path_buf(), conn))
    }

    fn with_conn(path: PathBuf, conn: Connection) -> Self {
        Self {
            path,
            conn: Mutex::new(conn),
            site_days: Mutex::new(None),
            web_gen: Default::default(),
            epoch: Default::default(),
            stats_rule: Default::default(),
            stats_gen: Default::default(),
            stats_memo: Mutex::new(None),
        }
    }

    /// In-memory database for tests.
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(SCHEMA)?;
        conn.execute_batch(INDEXES)?;
        conn.execute_batch(RUST_SCHEMA)?;
        Ok(Self::with_conn(PathBuf::from(":memory:"), conn))
    }

    /// Mark the browse log as changed (invalidates the all-time site memo of categories.rs).
    pub(crate) fn web_changed(&self) {
        self.web_gen.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock()
    }

    /// Key for process-wide caches of query results: the file plus the content epoch, so a cache filled before
    /// [`Db::replace_from`] is never served afterwards.
    pub(crate) fn cache_key(&self) -> (PathBuf, u64) {
        (self.path.clone(), self.epoch.load(std::sync::atomic::Ordering::Relaxed))
    }

    /// True when any app, daily or browse row exists.
    pub fn has_rows(&self) -> Result<bool> {
        let c = self.conn();
        Ok(c.query_row(
            "SELECT EXISTS(SELECT 1 FROM AppModels) OR EXISTS(SELECT 1 FROM DailyLogModels) OR EXISTS(SELECT 1 FROM WebBrowseLogModels)",
            [],
            |r| r.get::<_, bool>(0),
        )?)
    }

    /// Copy the live database to a new file with the online backup API (consistent snapshot, no file copy of the open DB).
    pub fn backup_to(&self, dst: &Path) -> Result<()> {
        if let Some(dir) = dst.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
        }
        self.conn()
            .backup(rusqlite::MAIN_DB, dst, None)
            .with_context(|| format!("backup to {}", dst.display()))
    }

    /// Replace the whole content of the live database with the database file `src`, in place: the file is opened
    /// read-only and copied page by page into this connection (SQLite online backup API) while the connection lock is
    /// held, then the schema/indexes are re-applied and checked. Nothing is renamed and no restart is needed.
    /// The source must look like a Tai database (`AppModels` + `DailyLogModels`).
    pub fn replace_from(&self, src: &Path) -> Result<()> {
        self.replace_from_conn(&open_tai_source(src)?)
    }

    /// Replace the content with an empty Tai database (schema only).
    pub fn replace_with_empty(&self) -> Result<()> {
        let empty = Connection::open_in_memory()?;
        empty.execute_batch(SCHEMA)?;
        self.replace_from_conn(&empty)
    }

    /// [`Db::replace_from`] with an already opened source (see [`open_tai_source`]).
    pub(crate) fn replace_from_conn(&self, source: &Connection) -> Result<()> {
        use rusqlite::backup::{Backup, StepResult};
        let result = (|| -> Result<()> {
            let mut c = self.conn();
            {
                let b = Backup::new(source, &mut c)?;
                let mut waits = 0;
                loop {
                    match b.step(-1)? {
                        StepResult::Done => break,
                        StepResult::More => {}
                        _ if waits < 50 => {
                            waits += 1;
                            std::thread::sleep(Duration::from_millis(100));
                        }
                        _ => anyhow::bail!("source database is busy"),
                    }
                }
            }
            let report = migrate(&c)?;
            log::info!("database content replaced; {report}");
            let check: String = c.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
            if check != "ok" {
                anyhow::bail!("integrity check failed: {check}");
            }
            Ok(())
        })();
        // Whatever happened, cached results may describe the old content.
        *self.site_days.lock() = None;
        *self.stats_memo.lock() = None;
        self.web_changed();
        self.epoch.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        result
    }
}

/// Open the database file `src` read-only for [`Db::replace_from`] and check that it looks like a Tai database
/// (`AppModels` + `DailyLogModels`).
pub(crate) fn open_tai_source(src: &Path) -> Result<Connection> {
    let source = Connection::open_with_flags(src, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)
        .with_context(|| format!("open {}", src.display()))?;
    source.busy_timeout(Duration::from_secs(2))?;
    let tables: i64 = source
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('AppModels','DailyLogModels')",
            [],
            |r| r.get(0),
        )
        .with_context(|| format!("read {}", src.display()))?;
    if tables < 2 {
        anyhow::bail!("{} is not a Tai database", src.display());
    }
    Ok(source)
}

/// What [`migrate`] did, for the log (issue #378: "migration stuck").
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MigrateReport {
    /// Tables that did not exist before.
    pub new_tables: Vec<String>,
    /// `Table.Column` added.
    pub new_columns: Vec<String>,
    /// Indexes that did not exist before.
    pub new_indexes: Vec<String>,
    pub tables_ms: u128,
    pub indexes_ms: u128,
}

impl std::fmt::Display for MigrateReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let list = |v: &[String]| if v.is_empty() { "none".to_string() } else { v.join(", ") };
        write!(
            f,
            "schema {} ms (new tables: {}; new columns: {}), indexes {} ms (new: {})",
            self.tables_ms,
            list(&self.new_tables),
            list(&self.new_columns),
            self.indexes_ms,
            list(&self.new_indexes)
        )
    }
}

fn names_of(conn: &Connection, kind: &str) -> Result<std::collections::HashSet<String>> {
    let mut s = conn.prepare("SELECT name FROM sqlite_master WHERE type=?1")?;
    let v = s.query_map([kind], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(v)
}

/// Create missing tables, late columns and indexes (keeps existing data).
fn migrate(conn: &Connection) -> Result<MigrateReport> {
    let mut rep = MigrateReport::default();
    let t0 = Instant::now();
    let (tables0, indexes0) = (names_of(conn, "table")?, names_of(conn, "index")?);
    conn.execute_batch(SCHEMA).context("create tables")?;
    for (table, column, ty) in LATE_COLUMNS {
        if !has_column(conn, table, column)? {
            conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN [{column}] {ty}")).with_context(|| format!("add {table}.{column}"))?;
            rep.new_columns.push(format!("{table}.{column}"));
        }
    }
    rep.tables_ms = t0.elapsed().as_millis();
    let t1 = Instant::now();
    conn.execute_batch(INDEXES).context("create indexes")?;
    conn.execute_batch(RUST_SCHEMA).context("create 2.0 tables")?;
    rep.indexes_ms = t1.elapsed().as_millis();
    let (tables1, indexes1) = (names_of(conn, "table")?, names_of(conn, "index")?);
    rep.new_tables = tables1.difference(&tables0).cloned().collect();
    rep.new_tables.sort();
    rep.new_indexes = indexes1.difference(&indexes0).filter(|n| !n.starts_with("sqlite_")).cloned().collect();
    rep.new_indexes.sort();
    Ok(rep)
}

fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = stmt.query_map([], |r| r.get::<_, String>(1))?;
    for n in names {
        if n?.eq_ignore_ascii_case(column) {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_csharp_format() {
        let dt = parse_dt("2026-01-05 10:00:00").unwrap();
        assert_eq!(fmt_dt(dt), "2026-01-05 10:00:00");
        assert!(parse_dt("2026-01-05").is_some());
        assert!(parse_dt("2026-01-05 10:00:00.123").is_some());
    }

    #[test]
    fn adds_missing_late_columns() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("old.db");
        {
            let c = Connection::open(&p).unwrap();
            c.execute_batch(
                "CREATE TABLE AppModels ([ID] INTEGER PRIMARY KEY,[Name] nvarchar,[Description] nvarchar,[File] nvarchar,[CategoryID] int,[IconFile] nvarchar,[TotalTime] int);",
            )
            .unwrap();
        }
        let db = Db::open(&p).unwrap();
        assert!(has_column(&db.conn(), "AppModels", "Alias").unwrap());
    }

    /// The migration report names what was added (for the startup log), and nothing on a second run.
    #[test]
    fn migrate_reports_changes() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(
            "CREATE TABLE AppModels ([ID] INTEGER PRIMARY KEY,[Name] nvarchar,[Description] nvarchar,[File] nvarchar,[CategoryID] int,[IconFile] nvarchar,[TotalTime] int);",
        )
        .unwrap();
        let r = migrate(&c).unwrap();
        assert_eq!(r.new_columns, ["AppModels.Alias"]);
        assert!(r.new_tables.contains(&"LinkLogModels".to_string()) && !r.new_tables.contains(&"AppModels".to_string()));
        assert!(r.new_indexes.contains(&"idx_hours_app_time".to_string()));
        let text = r.to_string();
        assert!(text.contains("new columns: AppModels.Alias"), "{text}");
        let again = migrate(&c).unwrap();
        assert!(again.new_tables.is_empty() && again.new_columns.is_empty() && again.new_indexes.is_empty());
        assert!(again.to_string().contains("new tables: none"));
    }
}
