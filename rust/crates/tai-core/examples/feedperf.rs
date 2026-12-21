//! 明细 feed + site catalogue timings on a COPY of a real data.db (design 14 §13).
//! Usage: cargo run --release -p tai-core --example feedperf -- <copy of data.db>

use std::time::Instant;

use chrono::NaiveDate;
use tai_core::Db;

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").expect("date")
}

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let db = Db::open(std::path::Path::new(&a[1]))?;
    for (k, s, e) in [("day", "2026-12-14", "2026-12-14"), ("month", "2026-11-01", "2026-11-30"), ("year", "2026-01-01", "2026-12-31")] {
        for _ in 0..2 {
            let t = Instant::now();
            let v = db.app_hour_cells(d(s), d(e))?;
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            let t = Instant::now();
            let w = db.web_history(d(s), d(e), 3000, 0)?;
            println!("{k:<6} app cells {:>6} in {ms:>7.1} ms | web history {:>6}/{:>6} in {:>7.1} ms", v.len(), w.rows.len(), w.total, t.elapsed().as_secs_f64() * 1000.0);
        }
    }
    for _ in 0..3 {
        let t = Instant::now();
        let rows = db.site_catalog(d("2026-12-14"), d("2026-12-14"), d("2026-12-13"), d("2026-12-13"), None, None)?;
        let with = rows.iter().filter(|r| !r.top_title.is_empty()).count();
        println!("site_catalog {} rows ({with} titled) in {:.1} ms", rows.len(), t.elapsed().as_secs_f64() * 1000.0);
    }
    for r in db.site_catalog(d("2026-12-14"), d("2026-12-14"), d("2026-12-13"), d("2026-12-13"), None, None)?.iter().take(12) {
        println!("  {:<28} {}", r.site.domain, r.top_title);
    }
    Ok(())
}
