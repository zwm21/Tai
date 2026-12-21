//! Apps page (design 14) data on a real database: timings + a JSON dump to diff against the mock's
//! `apps_rd4/fw/fdata.py`.
//!
//! Usage: cargo run --release -p tai-core --example catalogcheck -- <COPY of data.db> <out.json>
//! (`Db::open` adds indexes, so never point it at a live install.)

use std::time::Instant;

use anyhow::Result;
use chrono::NaiveDate;
use serde_json::json;
use tai_core::catalog::Kind;
use tai_core::Db;

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").expect("date")
}

fn timed<T>(name: &str, f: impl Fn() -> Result<T>) -> Result<T> {
    let mut ms = Vec::new();
    let mut v = None;
    for _ in 0..5 {
        let t = Instant::now();
        v = Some(f()?);
        ms.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let first = ms[0];
    ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("{name:<40} first {first:>8.1} ms   median {:>8.1} ms", ms[2]);
    Ok(v.expect("ran"))
}

fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let db = Db::open(std::path::Path::new(&a[1]))?;
    let mut out = serde_json::Map::new();
    // (label, start, end, prev start, prev end, cut)
    let vars = [
        ("day14", "2026-12-14", "2026-12-14", "2026-12-13", "2026-12-13", None),
        ("day16", "2026-12-16", "2026-12-16", "2026-12-15", "2026-12-15", Some(19)),
        ("week14", "2026-12-14", "2026-12-20", "2026-12-07", "2026-12-09", Some(19)),
        ("month11", "2026-11-01", "2026-11-30", "2026-10-01", "2026-10-31", None),
    ];
    for (k, s, e, ps, pe, cut) in vars {
        let apps = timed(&format!("app_catalog {k}"), || db.app_catalog(d(s), d(e), d(ps), d(pe), cut, None))?;
        let sites = timed(&format!("site_catalog {k}"), || db.site_catalog(d(s), d(e), d(ps), d(pe), cut, None))?;
        let vis = apps.iter().filter(|r| !r.background).count();
        let svis = sites.iter().filter(|r| !r.local).count();
        println!(
            "  {k}: apps {} visible {vis} background {} used {} | sites {} visible {svis} local {} used {}",
            apps.len(),
            apps.len() - vis,
            apps.iter().filter(|r| !r.background && r.period > 0).count(),
            sites.len(),
            sites.len() - svis,
            sites.iter().filter(|r| !r.local && r.period > 0).count()
        );
        let rows: Vec<_> = apps
            .iter()
            .map(|r| json!({"id": r.app.id, "proc": r.app.name, "bg": r.background, "first": r.first_day, "last": r.last_used,
                             "nd": r.days, "ever": r.total, "t": r.period, "p": r.prev}))
            .collect();
        let srows: Vec<_> = sites
            .iter()
            .map(|r| json!({"id": r.site.id, "domain": r.site.domain, "local": r.local, "first": r.first_day, "last": r.last_used,
                             "nd": r.days, "ever": r.total, "t": r.period, "p": r.prev}))
            .collect();
        out.insert(k.into(), json!({"rows": rows, "srows": srows}));
    }
    let end = d("2026-12-14");
    let sp = timed("catalog_sparks app x40", || db.catalog_sparks(Kind::App, &(1..=40).collect::<Vec<_>>(), end))?;
    timed("catalog_sparks site x40", || db.catalog_sparks(Kind::Site, &(1..=40).collect::<Vec<_>>(), end))?;
    let co = timed("co_use app 30d", || db.co_use(Kind::App, d("2026-11-15"), end, end, end, 300, 8, false))?;
    let sco = timed("co_use site 60d", || db.co_use(Kind::Site, d("2026-10-16"), end, end, end, 180, 8, false))?;
    let hp = timed("hour_profiles app 30d x7", || db.hour_profiles(Kind::App, &[7, 974, 1040, 1160, 14, 620, 9], d("2026-11-15"), end))?;
    timed("web_hour_profile 30d", || db.web_hour_profile(d("2026-11-15"), end, None))?;
    let life = timed("lifelines app x9", || db.lifelines(Kind::App, &[974, 1160, 620, 7, 1040, 9, 1219, 332, 20], end))?;
    let st = timed("stopped_items app", || db.stopped_items(Kind::App, end, 1800, 4))?;
    timed("stopped_items site", || db.stopped_items(Kind::Site, end, 1800, 3))?;
    out.insert("sparks7".into(), serde_json::to_value(sp.iter().find(|s| s.id == 7))?);
    out.insert("co".into(), serde_json::to_value(&co)?);
    out.insert("sco".into(), serde_json::to_value(&sco)?);
    out.insert("hp".into(), serde_json::to_value(&hp)?);
    out.insert("life".into(), serde_json::to_value(&life)?);
    out.insert("stopped".into(), serde_json::to_value(&st)?);
    std::fs::write(&a[2], serde_json::to_string(&out)?)?;
    Ok(())
}
