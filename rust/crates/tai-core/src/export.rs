//! CSV export (UTF-8 with BOM so Excel opens Chinese text correctly).

use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::Result;
use chrono::NaiveDate;

use crate::db::Db;

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn write_csv(path: &Path, header: &[&str], rows: impl Iterator<Item = Vec<String>>) -> Result<()> {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    f.write_all(b"\xEF\xBB\xBF")?;
    writeln!(f, "{}", header.join(","))?;
    for r in rows {
        writeln!(f, "{}", r.iter().map(|s| csv_field(s)).collect::<Vec<_>>().join(","))?;
    }
    f.flush()?;
    Ok(())
}

fn range_label(start: NaiveDate, end: NaiveDate) -> String {
    let (a, b) = (start.format("%Y年%m月").to_string(), end.format("%Y年%m月").to_string());
    if a == b { a } else { format!("{a}-{b}") }
}

/// Export app and web data to CSV files in `dir`. Returns the written paths.
pub fn export(db: &Db, dir: &Path, start: NaiveDate, end: NaiveDate) -> Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let label = range_label(start, end);
    let cats: std::collections::HashMap<i64, String> =
        db.categories()?.into_iter().map(|c| (c.id, c.name)).collect();
    let cat = |id: i64| cats.get(&id).cloned().unwrap_or_else(|| "未分类".into());
    let (daily, hourly) = db.export_rows(start, end)?;
    let web = db.web_export_rows(start, end)?;
    log::info!("export {start}..{end}: {} day, {} hour, {} web row(s)", daily.len(), hourly.len(), web.len());
    let mut out = Vec::new();

    let p = dir.join(format!("Tai数据({label})-每日.csv"));
    write_csv(
        &p,
        &["日期", "应用", "描述", "时长（秒）", "分类"],
        daily.into_iter().map(|(t, a, s)| vec![t[..10.min(t.len())].to_string(), a.name.clone(), a.description.clone(), s.to_string(), cat(a.category_id)]),
    )?;
    out.push(p);

    let p = dir.join(format!("Tai数据({label})-时段.csv"));
    write_csv(
        &p,
        &["时段", "应用", "描述", "时长（秒）", "分类"],
        hourly.into_iter().map(|(t, a, s)| vec![t, a.name.clone(), a.description.clone(), s.to_string(), cat(a.category_id)]),
    )?;
    out.push(p);

    let p = dir.join(format!("Tai网页统计数据({label}).csv"));
    write_csv(
        &p,
        &["时间", "标题", "网址", "时长（秒）"],
        web.into_iter().map(|(t, ti, u, s)| vec![t, ti, u, s.to_string()]),
    )?;
    out.push(p);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_with_escaping() {
        let db = Db::open_in_memory().unwrap();
        db.ensure_app("a", "Desc, with comma", "", "").unwrap();
        let t = NaiveDate::from_ymd_opt(2026, 1, 5).unwrap().and_hms_opt(10, 0, 0).unwrap();
        db.record_app_duration("a", 30, t).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let d = t.date();
        let files = export(&db, dir.path(), d, d).unwrap();
        let text = std::fs::read_to_string(&files[0]).unwrap();
        assert!(text.starts_with('\u{feff}'));
        assert!(text.contains("\"Desc, with comma\""));
        assert!(text.contains("2026-01-05,a,"));
    }
}
