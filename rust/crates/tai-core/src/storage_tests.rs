//! Tests of `storage.rs`.

use super::*;
use crate::db::parse_dt;

fn put(p: &Path, bytes: usize) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, vec![1; bytes]).unwrap();
}

fn filled(root: &Path) -> Db {
    let db = Db::open(&root.join("Data").join("data.db")).unwrap();
    for i in 0..400 {
        let url = format!("https://site{i}.example/a/long/address/that/takes/some/room/{i}");
        db.record_web_duration(&url, "A title", 60, parse_dt("2026-12-01 10:00:00").unwrap()).unwrap();
    }
    db
}

#[test]
fn every_file_counts_once() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("Tai");
    let db = filled(&root);
    put(&root.join("WebFavicons").join("a202601.ico"), 1000);
    std::fs::hard_link(root.join("WebFavicons").join("a202601.ico"), root.join("WebFavicons").join("b202601.ico")).unwrap();
    put(&root.join("AppIcons").join("x.png"), 10);
    put(&root.join("Log").join("2026-12-01.log"), 20);
    put(&root.join("Data").join("AppConfig.json"), 30);
    put(&root.join("Data").join("backup").join("data-before-resort-20261201-100000.db"), 5000);
    // The automatic backup can be told to use this folder too.
    let auto = root.join("Data").join("backup").join("Tai-backup-PC-20261201-100000.db");
    put(&auto, 700);
    // Of 1.x: not one that 「删除」 takes.
    put(&root.join("Data").join("backup").join("data.handle.backup"), 40);
    put(&t.path().join("far").join("b.db"), 300);
    put(&t.path().join("page").join("EBWebView").join("Default").join("Cache").join("x"), 400);
    put(&t.path().join("tai-app.exe"), 90);
    // Not one of Tai's.
    put(&root.join("Holiday").join("film.mp4"), 1_000_000);
    let places = Places {
        root: &root,
        program: Some(t.path().join("tai-app.exe")),
        page: Some(t.path().join("page")),
        backups: [there(auto.parent().unwrap(), &[auto.clone()]), there(&t.path().join("far"), &[t.path().join("far").join("B.db"), t.path().join("far").join("gone.db")])].concat(),
    };
    let u = measure(&db, &places);
    let icons = if cfg!(any(windows, unix)) { 1000 } else { 2000 };
    let known = ["icons", "copies", "backups", "page", "program", "other"].map(|k| u.of(k));
    assert_eq!(known, [icons, 5000, 1000, 400, 90, 100]);
    let size = std::fs::metadata(db.path()).unwrap().len();
    assert_eq!(u.of("records") + u.of("indexes") + u.of("free"), size);
    assert!(u.of("indexes") > 0 && u.of("records") > 0);
    assert_eq!(u.total, u.parts.iter().map(|p| p.bytes).sum::<u64>());
    assert!(u.parts.windows(2).all(|w| w[0].bytes >= w[1].bytes));
}

#[test]
fn cleaning_keeps_every_record() {
    let t = tempfile::tempdir().unwrap();
    let db = filled(t.path());
    let content = |db: &Db| {
        let c = db.conn();
        let one = |sql: &str| -> Vec<String> { c.prepare(sql).unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect() };
        [
            one("SELECT ID||'|'||UrlId||'|'||LogTime||'|'||Duration||'|'||SiteId FROM WebBrowseLogModels ORDER BY ID"),
            one("SELECT ID||'|'||Url||'|'||Title FROM WebUrlModels ORDER BY ID"),
            one("SELECT ID||'|'||Domain||'|'||Duration FROM WebSiteModels ORDER BY ID"),
        ]
    };
    // Room worth writing it anew.
    db.conn().execute_batch("CREATE TABLE Old (X); INSERT INTO Old VALUES (zeroblob(3000000)); DROP TABLE Old; DELETE FROM WebBrowseLogModels WHERE ID%2=0").unwrap();
    let places = Places { root: t.path(), program: None, page: None, backups: vec![] };
    let (before, had) = (measure(&db, &places), content(&db));
    assert!(before.of("free") > 1 << 20);
    compact(&db).unwrap();
    let after = measure(&db, &places);
    assert_eq!(after.of("free"), 0);
    assert!(after.total < before.total);
    assert_eq!(content(&db), had);
    crate::db::quick_check(&db.conn()).unwrap();
    // It goes on recording.
    db.record_web_duration("https://site1.example/", "", 60, parse_dt("2026-12-02 10:00:00").unwrap()).unwrap();
}

#[test]
fn only_its_own_copies_are_deleted() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("Data").join("backup");
    for n in [
        "data-before-import-20261201-100000.db",
        "data-before-merge-20261201-100000.db",
        "data-before-merge-20261201-100000-2.db",
        "data-before-resort-20261201-100000.db",
        "data-before-resort-keep this.db",
        "Tai-backup-PC-20261201-100000.db",
    ] {
        put(&dir.join(n), 5);
    }
    drop_copies(t.path()).unwrap();
    let mut left: Vec<_> = files(&dir).unwrap().into_iter().map(|f| f.name).collect();
    left.sort();
    assert_eq!(left, ["Tai-backup-PC-20261201-100000.db", "data-before-resort-keep this.db"]);
    drop_copies(&t.path().join("none")).unwrap();
}

#[cfg(windows)]
#[test]
fn a_copy_in_use_does_not_keep_the_others() {
    use std::os::windows::fs::OpenOptionsExt;
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("Data").join("backup");
    for day in 1..=3 {
        put(&dir.join(format!("data-before-merge-2026120{day}-100000.db")), 5);
    }
    let used = "data-before-merge-20261202-100000.db";
    let open = std::fs::OpenOptions::new().read(true).share_mode(1).open(dir.join(used)).unwrap();
    assert!(drop_copies(t.path()).is_err());
    assert_eq!(files(&dir).unwrap().into_iter().map(|f| f.name).collect::<Vec<_>>(), [used]);
    drop(open);
    drop_copies(t.path()).unwrap();
    assert!(files(&dir).unwrap().is_empty());
}
