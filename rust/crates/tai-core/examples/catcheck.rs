//! Categories page (design 16 §10) on a real database: timings + the numbers to diff against the approved mock's
//! `tai_tools/cat_rd2/combo/data.json` and `cands/s6_events_timeline/events.json`.
//!
//! Usage: cargo run -p tai-core --example catcheck -- <COPY of data.db> [end yyyy-mm-dd] [dump.json]
//! (`Db::open` adds indexes, so never point it at a live install.)

use std::time::Instant;

use anyhow::Result;
use chrono::NaiveDate;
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
    println!("{name:<44} first {first:>8.1} ms   median {:>8.1} ms", ms[2]);
    Ok(v.expect("ran"))
}

fn h(s: i64) -> String {
    format!("{:.1}h", s as f64 / 3600.0)
}

fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let db = Db::open(std::path::Path::new(&a[1]))?;
    let end = d(a.get(2).map(String::as_str).unwrap_or("2026-12-20"));
    let (ws, we) = (end - chrono::Duration::days(6), end);
    println!("== timings (end {end})");
    timed("app_catalog week (reference)", || db.app_catalog(ws, we, ws - chrono::Duration::days(7), we - chrono::Duration::days(7), Some(0), None))?;
    let tl = timed("category_timeline app", || db.category_timeline(Kind::App, end, 3600))?;
    let stl = timed("category_timeline site", || db.category_timeline(Kind::Site, end, 3600))?;
    let y = timed("category_year app 2026", || db.category_year(Kind::App, 2026, end))?;
    timed("category_year app 2024", || db.category_year(Kind::App, 2024, end))?;
    let sy = timed("category_year site 2026", || db.category_year(Kind::Site, 2026, end))?;
    let uh = timed("uncategorized_hints app", || db.uncategorized_hints(Kind::App, end))?;
    let su = timed("uncategorized_hints site", || db.uncategorized_hints(Kind::Site, end))?;
    let hr = timed("category_hours app 社交 week", || db.category_hours(Kind::App, 4, d("2026-12-14"), end))?;
    timed("category_hours app 社交 year", || db.category_hours(Kind::App, 4, d("2026-01-01"), end))?;
    timed("category_hours site 学习 month", || db.category_hours(Kind::Site, 3, d("2026-12-01"), end))?;
    let near = timed("category_near app 社交", || db.category_near(Kind::App, 4))?;
    timed("category_near site 学习", || db.category_near(Kind::Site, 3))?;
    let ch = timed("category_changes app 社交", || db.category_changes(Kind::App, 4, end))?;
    timed("category_changes site 学习", || db.category_changes(Kind::Site, 3, end))?;
    timed("insight_lifelines app x12", || db.lifelines(Kind::App, &tl.items.iter().take(12).map(|i| i.ids[0]).collect::<Vec<_>>(), end))?;

    println!("\n== category_timeline app: first {} last {} month0 {}", tl.first, tl.last, tl.month0);
    for c in &tl.cats {
        println!(
            "  cat {:>2} members {:>4} total {:>8} first {} last {} lastAny {} topFirst {} topLast {}",
            c.id, c.members, h(c.total), c.first, c.last, c.last_any, c.top_first, c.top_last
        );
    }
    println!("  items >= 1h: {}  top 12:", tl.items.len());
    for i in tl.items.iter().take(12) {
        println!("    {:<28} ids {:?} cat {} unc {} {}..{} {}", i.name, i.ids, i.cat_id, i.all_unc, i.first, i.last, h(i.total));
    }
    for n in ["Codex", "Claude", "Cursor", "T3 Code (Beta)", "Weixin", "QQ"] {
        if let Some(i) = tl.items.iter().find(|i| i.name == n) {
            println!("    [{n}] ids {:?} cat {} allUnc {} first {} total {}", i.ids, i.cat_id, i.all_unc, i.first, h(i.total));
        }
    }
    println!("== category_timeline site: first {} last {} cats {} items {}", stl.first, stl.last, stl.cats.len(), stl.items.len());
    for c in &stl.cats {
        println!("  wcat {:>2} members {:>5} total {:>8} first {} last {}", c.id, c.members, h(c.total), c.first, c.last);
    }

    let lead = |days: &[tai_core::categories::DayTop], named: bool| {
        let mut m = std::collections::BTreeMap::<i64, i64>::new();
        for x in days.iter().filter(|x| x.total >= 60) {
            *m.entry(if named { x.named } else { x.top }).or_default() += 1;
        }
        m
    };
    println!(
        "\n== category_year app 2026: years {:?} first {} last {} days {} recorded(>=60s) {} lead {:?} leadNamed {:?}",
        y.years,
        y.first,
        y.last,
        y.days.len(),
        y.days.iter().filter(|x| x.total >= 60).count(),
        lead(&y.days, false),
        lead(&y.days, true)
    );
    println!("== category_year site 2026: last {} recorded {} lead {:?}", sy.last, sy.days.iter().filter(|x| x.total >= 60).count(), lead(&sy.days, false));

    let inst = uh.iter().filter(|x| x.installer).count();
    let never = uh.iter().filter(|x| x.total == 0).count();
    println!("\n== uncategorized_hints app: {} rows, installers {inst}, never used {never}, merge groups {}", uh.len(), uh.iter().filter(|x| !x.group.is_empty()).count());
    for x in uh.iter().filter(|x| !x.installer && x.recent > 0).take(24) {
        println!(
            "    {:>5} {:<28} total {:>7} recent {:>6} first {} group {:?} like {:?} same {:?}",
            x.id, x.name, h(x.total), h(x.recent), x.first, x.group, x.like.as_ref().map(|l| (l.cat_id, l.example_id)), x.same.as_ref().map(|s| (s.cat_id, s.n))
        );
    }
    for id in [1160, 974, 1040, 884, 1166, 1142, 824, 1143, 1151, 1171, 640, 1173, 1174] {
        if let Some(x) = uh.iter().find(|x| x.id == id) {
            println!("    [{id}] {} installer {} like {:?} same {:?} group {:?}", x.name, x.installer, x.like.as_ref().map(|l| (l.cat_id, l.example_id)), x.same.as_ref().map(|s| (s.cat_id, s.n)), x.group);
        }
    }
    println!("== uncategorized_hints site: {} rows, local {}", su.len(), su.iter().filter(|x| x.local).count());
    for x in su.iter().filter(|x| x.same.is_some()).take(8) {
        println!("    {:>5} {:<28} same {:?}", x.id, x.name, x.same);
    }

    println!("\n== category_hours 社交 week: days {}", hr.days);
    println!("  cat min: {:?}", hr.cat.iter().map(|v| (v / 60.0 * 100.0).round() / 100.0).collect::<Vec<_>>());
    println!("  all min: {:?}", hr.all.iter().map(|v| (v / 60.0 * 100.0).round() / 100.0).collect::<Vec<_>>());
    println!("== category_near 社交:");
    for n in &near {
        println!("    {:>5} {:<20} ids {:?} cat {} via {} {} last {}", n.id, n.name, n.ids, n.cat_id, n.via_id, h(n.total), n.last_day);
    }
    println!("== category_changes 社交: {ch:?}");
    for cid in [1, 2, 7, 11, 13] {
        println!("   changes cat {cid}: {:?}", db.category_changes(Kind::App, cid, end)?);
    }
    if let Some(out) = a.get(3) {
        let names: std::collections::HashMap<i64, String> = db
            .all_apps()?
            .into_iter()
            .map(|x| {
                let n = tai_core::categories::app_display(&x.name, &x.alias, &x.description);
                (x.id, n)
            })
            .collect();
        let snames: std::collections::HashMap<i64, String> =
            db.all_sites()?.into_iter().map(|x| (x.id, tai_core::categories::site_display(&x.title, &x.domain, &x.alias))).collect();
        let cats: Vec<_> = db.categories()?.into_iter().map(|c| serde_json::json!({"id": c.id, "name": c.name})).collect();
        let wcats: Vec<_> = db.web_categories()?.into_iter().map(|c| serde_json::json!({"id": c.id, "name": c.name})).collect();
        let wk = (d("2026-12-14"), d("2026-12-20"), d("2026-12-07"), d("2026-12-13"));
        let acat = db.app_catalog(wk.0, wk.1, wk.2, wk.3, Some(0), None)?;
        let scat = db.site_catalog(wk.0, wk.1, wk.2, wk.3, Some(0), None)?;
        let v = serde_json::json!({
            "app": {"tl": tl, "year": y, "names": names, "cats": cats, "catalog": acat, "hints": uh},
            "site": {"tl": stl, "year": sy, "names": snames, "cats": wcats, "catalog": scat, "hints": su},
        });
        std::fs::write(out, serde_json::to_string(&v)?)?;
        println!("wrote {out}");
    }
    Ok(())
}
