//! Tests of `sort_news.rs`.

use std::sync::Arc;

use super::*;
use crate::config::{Config, Sorting};
use crate::db::parse_dt;
use crate::i18n::with_lang;

const AT: &str = "2026-12-01 10:00:00";

fn sorting(silent: bool) -> Config {
    Config { sorting: Sorting { is_enabled: true, is_silent: silent, ..Default::default() }, ..Config::default() }
}

/// What the shell is told.
type Told = Arc<parking_lot::Mutex<Vec<Vec<SortNews>>>>;

fn shared(config: Config) -> (Arc<Shared>, Told) {
    let shared = Shared::new(Arc::new(Db::open_in_memory().unwrap()), std::env::temp_dir(), config);
    let told = Told::default();
    let to = told.clone();
    *shared.on_sorted.lock() = Some(Box::new(move |n| to.lock().push(n)));
    (shared, told)
}

fn new_app(s: &Shared, name: &str, description: &str) -> i64 {
    let id = s.db.ensure_app(name, description, "", "").unwrap().id;
    s.db.sort_new_app(id, "", "");
    id
}

fn visit(s: &Shared, url: &str, title: &str, seconds: i64, at: &str) {
    s.db.record_web_duration(url, title, seconds, parse_dt(at).unwrap()).unwrap();
}

#[test]
fn what_is_new_is_told_once_with_its_category() {
    with_lang("en", || {
        let (s, told) = shared(sorting(false));
        let word = new_app(&s, "WINWORD", "Microsoft Word");
        visit(&s, "https://www.bilibili.com/", "", 60, AT);
        visit(&s, "https://nobody.example/", "", 60, AT);
        visit(&s, "https://pornhub.com/", "", 60, AT);
        s.tell_sorted();
        s.tell_sorted();
        let all = told.lock().clone();
        assert_eq!(all.len(), 1);
        let site = &all[0][1];
        assert_eq!((all[0][0].id, all[0][0].name.as_str(), site.kind, site.name.contains("bilibili")), (word, "Microsoft Word", ItemKind::Site, true));
        assert_eq!(all[0].len(), 2, "unknown and adult ones are not told: {all:?}");
        assert!(all[0].iter().all(|n| !n.category.is_empty()));
        // The adult one has a category all the same.
        let id = s.db.site_id_by_domain("pornhub.com").unwrap().unwrap();
        assert!(sort_log::current(&s.db.conn(), ItemKind::Site, id).unwrap().unwrap().1 > 0);
        // Seen again.
        visit(&s, "https://www.bilibili.com/", "", 60, "2026-12-01 11:00:00");
        s.tell_sorted();
        assert_eq!(told.lock().len(), 1);
    });
}

#[test]
fn nothing_is_told_when_it_is_not_wanted() {
    let mut simple = sorting(false);
    simple.general.ui_mode = crate::config::UI_SIMPLE.into();
    for config in [sorting(true), Config::default(), simple] {
        let (s, told) = shared(config);
        new_app(&s, "WINWORD", "");
        s.tell_sorted();
        // Nor afterwards, when it is wanted again.
        s.set_config(sorting(false));
        s.tell_sorted();
        assert!(told.lock().is_empty());
    }
}

#[test]
fn the_pages_of_1x_have_no_sorting() {
    let category = |s: &Shared, name: &str| s.db.app_by_name(name).unwrap().unwrap().category_id;
    let mut simple = sorting(false);
    simple.general.ui_mode = crate::config::UI_SIMPLE.into();
    let (s, _) = shared(simple.clone());
    new_app(&s, "WINWORD", "");
    assert_eq!(category(&s, "WINWORD"), 0);
    s.set_config(sorting(false));
    new_app(&s, "steam", "");
    assert!(category(&s, "steam") > 0);
    s.set_config(simple);
    new_app(&s, "Code", "");
    assert_eq!(category(&s, "Code"), 0);
}

/// The write failed, or somebody was faster.
#[test]
fn only_what_is_really_there() {
    let (s, told) = shared(sorting(false));
    let id = new_app(&s, "WINWORD", "");
    s.db.fresh.lock().push(Fresh { kind: ItemKind::App, id: id + 100, name: "gone".into() });
    s.db.fresh.lock().push(Fresh { kind: ItemKind::App, id, name: "another".into() });
    s.db.fresh.lock().push(Fresh { kind: ItemKind::App, id, name: "WINWORD".into() });
    s.tell_sorted();
    assert_eq!(told.lock().iter().map(|n| n.len()).collect::<Vec<_>>(), [1]);
    new_app(&s, "steam", "");
    s.db.conn().execute("UPDATE AppModels SET CategoryID=0", []).unwrap();
    s.tell_sorted();
    assert_eq!(told.lock().len(), 1);
}

#[test]
fn one_notification_for_all() {
    with_lang("en", || {
        let one = |kind, id: i64| SortNews { kind, id, name: format!("n{id}"), category: "Games".into() };
        assert!(notice(&[]).is_none());
        let (n, path) = notice(&[one(ItemKind::App, 7)]).unwrap();
        assert_eq!((n.title.as_str(), path.as_str()), ("n7 → Games", "/app/7"));
        let (m, path) = notice(&[one(ItemKind::Site, 8)]).unwrap();
        assert_eq!(path, "/site/8");
        assert!(m.body != n.body && !m.body.contains("rs.") && !n.body.contains("rs."));
        let many: Vec<_> = (1..=5).map(|i| one(ItemKind::Site, i)).collect();
        let (n, path) = notice(&many).unwrap();
        assert_eq!((n.title.as_str(), path.as_str()), ("5 new apps and websites sorted", "/categories"));
        assert_eq!(n.body, "n1 → Games\nn2 → Games\nn3 → Games\nand 2 more");
        assert_eq!(notice(&many[..3]).unwrap().0.body.lines().count(), 3);
    });
}

#[test]
fn a_sample_looks_like_a_real_one() {
    for (lang, site, category) in [("zh-CN", "www.bilibili.com", "影音阅读"), ("en", "www.youtube.com", "Video, music & books")] {
        with_lang(lang, || {
            let (s, told) = shared(sorting(false));
            let sample = |s: &Shared| s.db.sample_notice(&s.config.read().sorting).unwrap().unwrap();
            let (n, path) = sample(&s);
            assert_eq!((n.title, path.as_str()), (format!("{site} → {category}"), "/categories"));
            assert_eq!(s.db.site_id_by_domain(site).unwrap(), None, "nothing is written");
            // Every set has a category for it.
            for set in crate::sorter::options() {
                let sorting = Sorting { set: set.id.into(), ..Default::default() };
                assert!(s.db.sample_notice(&sorting).unwrap().is_some(), "{}", set.id);
            }

            visit(&s, &format!("https://{site}/"), "", 60, AT);
            s.tell_sorted();
            let real = notice(&told.lock()[0]).unwrap();
            let (n, path) = sample(&s);
            assert_eq!((&n.title, &n.body, &path), (&real.0.title, &real.0.body, &real.1));
            assert!(path.starts_with("/site/"));
            // In a category of the user, and in none.
            s.db.conn().execute("UPDATE WebSiteCategoryModels SET Name='Mine'", []).unwrap();
            assert_eq!(sample(&s).0.title, format!("{site} → Mine"));
            s.db.conn().execute("UPDATE WebSiteModels SET CategoryID=0", []).unwrap();
            let (n, path) = sample(&s);
            assert_eq!((n.title, path.as_str()), (format!("{site} → {category}"), "/categories"));
        });
    }
}

#[test]
fn what_an_item_was_used_for() {
    let (s, _) = shared(Config::default());
    let db = &s.db;
    visit(&s, "https://a.example/one", "One", 30, AT);
    visit(&s, "https://a.example/two", " Two ", 90, "2026-12-03 09:00:00");
    visit(&s, "https://a.example/two?x", " Two ", 5, "2026-12-02 09:00:00");
    visit(&s, "https://a.example/three", "Three", 60, AT);
    visit(&s, "https://a.example/four", "Four", 10, AT);
    visit(&s, "https://a.example/none", "", 500, AT);
    visit(&s, "https://b.example/", "Another", 500, "2026-12-09 09:00:00");
    let id = db.site_id_by_domain("a.example").unwrap().unwrap();
    let h = db.item_hint(ItemKind::Site, id).unwrap();
    assert_eq!((h.last.as_str(), h.titles, h.file.as_str()), ("2026-12-03", vec!["Two".to_string(), "Three".into(), "One".into()], ""));

    let app = db.ensure_app("tool", "A tool", r"C:\t\tool.exe", "").unwrap().id;
    let h = db.item_hint(ItemKind::App, app).unwrap();
    assert_eq!((h.last.as_str(), h.titles.len(), h.file.as_str(), h.description.as_str()), ("", 0, r"C:\t\tool.exe", "A tool"));
    db.record_app_duration("tool", 60, parse_dt(AT).unwrap()).unwrap();
    let sql = "INSERT INTO WindowTitleModels (ID, AppModelID, Title) VALUES (1, ?1, 'less'), (2, ?1, 'most')";
    db.conn().execute(sql, [app]).unwrap();
    db.conn().execute("INSERT INTO TitleHourLogModels (AppModelID, Hour, TitleID, Time) VALUES (?1, 1, 1, 50), (?1, 1, 2, 40), (?1, 2, 2, 40)", [app]).unwrap();
    let h = db.item_hint(ItemKind::App, app).unwrap();
    assert_eq!((h.last.as_str(), h.titles), ("2026-12-01", vec!["most".to_string(), "less".into()]));
    // Not there any more.
    assert_eq!(db.item_hint(ItemKind::App, 999).unwrap(), ItemHint::default());
    assert_eq!(db.item_hint(ItemKind::Site, 999).unwrap(), ItemHint::default());
}
