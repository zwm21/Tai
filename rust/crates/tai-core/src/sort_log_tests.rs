//! Tests of `sort_log.rs`: what Tai has sorted, taking it back, and what imports do with it. The runs are written by
//! hand here, as the library would do it.

use std::path::Path;

use super::*;
use crate::cat_io::{export_categories, import_categories, CategoryFile};
use crate::config::Reminder;
use crate::db::parse_dt;
use crate::legacy::{import_data, merge_data, Source};
use crate::models::{Category, WebCategory};

const AT: &str = "2026-12-01 10:00:00";
const APP: ItemKind = ItemKind::App;
const SITE: ItemKind = ItemKind::Site;
const SHARE: ItemKind = ItemKind::Share;

fn app(db: &Db, name: &str) -> i64 {
    db.ensure_app(name, "", "", "").unwrap().id
}

fn site(db: &Db, domain: &str) -> i64 {
    db.record_web_duration(&format!("https://{domain}/"), "", 60, parse_dt(AT).unwrap()).unwrap();
    db.site_id_by_domain(domain).unwrap().unwrap()
}

fn cat(db: &Db, name: &str) -> i64 {
    db.create_category(&Category { name: name.into(), color: "#123456".into(), ..Default::default() }).unwrap()
}

fn web_cat(db: &Db, name: &str) -> i64 {
    db.create_web_category(&WebCategory { name: name.into(), color: format!("#{name}"), ..Default::default() }).unwrap()
}

fn run(db: &Db, sql: &str) {
    db.conn().execute_batch(sql).unwrap();
}

fn q(db: &Db, sql: &str) -> i64 {
    db.conn().query_row(sql, [], |r| r.get::<_, Option<i64>>(0)).unwrap().unwrap_or(0)
}

fn now(db: &Db, kind: ItemKind, item: i64) -> i64 {
    current(&db.conn(), kind, item).unwrap().unwrap().1
}

fn by_tai(db: &Db, kind: ItemKind, item: i64) -> bool {
    origin(&db.conn(), kind, item).unwrap().is_some()
}

/// Rows in the tables of this module.
fn rows(db: &Db) -> Vec<i64> {
    ["SortBatchModels", "SortItemModels", "SortNoneModels", "SortCategoryModels", "SortUndoModels", "CategoryClassModels"]
        .map(|t| q(db, &format!("SELECT COUNT(*) FROM {t}")))
        .to_vec()
}

/// A category Tai makes for a class.
fn make(db: &Db, batch: i64, kind: RuleKind, name: &str, class: &str) -> i64 {
    let id = match kind {
        RuleKind::App => cat(db, name),
        RuleKind::Site => web_cat(db, name),
    };
    let c = db.conn();
    made(&c, batch, kind, id).unwrap();
    link(&c, batch, kind, class, id).unwrap();
    id
}

fn put_all(db: &Db, batch: i64, items: &[(ItemKind, i64, i64, &str)], count: usize) {
    let c = db.conn();
    for (kind, item, category, class) in items {
        assert!(put(&c, batch, &Put { kind: *kind, item: *item, category: *category, class, reason: "name", by_hand: false }).unwrap());
    }
    close_batch(&c, batch, count).unwrap();
}

fn batch(db: &Db, kind: BatchKind) -> i64 {
    open_batch(&db.conn(), kind).unwrap()
}

/// One run that sorts apps into categories that are there.
fn sort(db: &Db, kind: BatchKind, items: &[(i64, i64)]) -> i64 {
    let b = batch(db, kind);
    let items: Vec<_> = items.iter().map(|(item, category)| (APP, *item, *category, "game.play")).collect();
    put_all(db, b, &items, items.len());
    b
}

fn undo(db: &Db, batch: i64) -> Undone {
    db.undo_sort(batch, &mut Config::default()).unwrap()
}

/// Three apps and a website in one run, into categories that were made for it.
struct Sorted {
    db: Db,
    apps: [i64; 3],
    site: i64,
    games: i64,
    web_games: i64,
    batch: i64,
}

fn sorted_in(db: Db) -> Sorted {
    let apps = ["steam", "cs2", "dota2"].map(|n| app(&db, n));
    let site = site(&db, "nga.cn");
    let batch = batch(&db, BatchKind::Unsorted);
    let games = make(&db, batch, RuleKind::App, "Games", "game");
    let web_games = make(&db, batch, RuleKind::Site, "Games", "game");
    let mut items: Vec<_> = apps.iter().map(|a| (APP, *a, games, "game.play")).collect();
    items.extend([(SITE, site, web_games, "game.info"), (SHARE, site, games, "game.info")]);
    put_all(&db, batch, &items, 4);
    Sorted { db, apps, site, games, web_games, batch }
}

fn sorted() -> Sorted {
    sorted_in(Db::open_in_memory().unwrap())
}

#[test]
fn a_run_is_taken_back() {
    let s = sorted();
    assert_eq!(s.db.sort_batches().unwrap().iter().map(|b| (b.id, b.kind, b.items)).collect::<Vec<_>>(), [(s.batch, BatchKind::Unsorted, 4)]);
    assert_eq!(s.apps.map(|a| now(&s.db, APP, a)), [s.games; 3]);
    assert_eq!((now(&s.db, SITE, s.site), now(&s.db, SHARE, s.site)), (s.web_games, s.games));
    assert_eq!(undo(&s.db, s.batch), Undone { kind: BatchKind::Unsorted, items: 4, kept: 0, later: 0, categories: 2 });
    assert_eq!(s.apps.map(|a| now(&s.db, APP, a)), [0; 3]);
    assert_eq!((now(&s.db, SITE, s.site), now(&s.db, SHARE, s.site)), (0, 0));
    assert_eq!(q(&s.db, "SELECT (SELECT COUNT(*) FROM CategoryModels)+(SELECT COUNT(*) FROM WebSiteCategoryModels)"), 0);
    assert_eq!(rows(&s.db), [0; 6]);
    assert!(s.db.sort_batches().unwrap().is_empty() && s.db.undo_sort(s.batch, &mut Config::default()).is_err());
}

/// Alias, time, icon and records of today are not touched, and everything still works after a restart.
#[test]
fn undo_after_a_restart_and_more_use() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("data.db");
    let s = sorted_in(Db::open(&path).unwrap());
    let (steam, batch) = (s.apps[0], s.batch);
    drop(s);
    let db = Db::open(&path).unwrap();
    assert_eq!(db.sort_batches().unwrap()[0].items, 4);
    db.set_app_alias(steam, "mine").unwrap();
    db.set_app_meta(steam, "Steam", "C:\\steam.exe", "s.png").unwrap();
    db.record_app_duration("steam", 3600, parse_dt(AT).unwrap()).unwrap();
    let later = app(&db, "new");
    drop(db);
    let db = Db::open(&path).unwrap();
    assert_eq!(undo(&db, batch).items, 4);
    let a = db.app_by_id(steam).unwrap().unwrap();
    assert_eq!((a.alias.as_str(), a.description.as_str(), a.icon_file.as_str(), a.category_id), ("mine", "Steam", "s.png", 0));
    assert_eq!(q(&db, "SELECT TotalTime FROM AppModels WHERE Name='steam'"), 3600);
    assert_eq!(now(&db, APP, later), 0);
}

#[test]
fn what_the_user_has_changed_since_stays() {
    let s = sorted();
    let mine = cat(&s.db, "Mine");
    s.db.set_app_category(&s.apps[..1], mine).unwrap();
    // into the same category by hand: that is a choice too
    s.db.set_app_category_members(&s.apps[1..2], &[], s.games).unwrap();
    assert_eq!(s.db.sort_batches().unwrap()[0].items, 2);
    let u = undo(&s.db, s.batch);
    assert_eq!((u.items, u.kept, u.categories), (2, 2, 1));
    assert_eq!(s.apps.map(|a| now(&s.db, APP, a)), [mine, s.games, 0]);
    // its category is still used: it stays
    assert_eq!(q(&s.db, "SELECT COUNT(*) FROM CategoryModels WHERE Name='Games'"), 1);
}

#[test]
fn categories_the_user_uses_or_has_changed_stay() {
    let changes = [
        "UPDATE CategoryModels SET Name='Play' WHERE ID=1",
        "UPDATE CategoryModels SET Color='#000000' WHERE ID=1",
        "INSERT INTO CategoryRuleModels (Kind, CategoryID, Pattern) VALUES ('app',1,'x*')",
        "INSERT INTO CategoryRuleModels (Kind, CategoryID, Pattern, Process) VALUES ('title',1,'x*','word')",
        r#"UPDATE CategoryModels SET Directories='["D:\\Games"]' WHERE ID=1"#,
    ];
    for change in changes {
        let s = sorted();
        assert_eq!(s.games, 1);
        run(&s.db, change);
        assert_eq!(undo(&s.db, s.batch).categories, 1, "only the website category goes: {change}");
        assert_eq!((q(&s.db, "SELECT COUNT(*) FROM CategoryModels"), now(&s.db, APP, s.apps[0])), (1, 0), "{change}");
    }
    // a reminder is outside of the database
    let s = sorted();
    let reminder = Reminder { kind: ReminderKind::Category, target_id: s.games, ..Default::default() };
    let u = s.db.undo_sort(s.batch, &mut Config { reminders: vec![reminder], ..Default::default() }).unwrap();
    assert_eq!((u.items, u.categories, q(&s.db, "SELECT COUNT(*) FROM CategoryModels")), (4, 1, 1));
}

/// SQLite gives the id of a deleted category to the next one: nothing of the old one may stick to it.
#[test]
fn undo_after_an_id_was_given_out_again() {
    let s = sorted();
    s.db.delete_category(s.games).unwrap();
    // The user does not want it: Tai must not make it again.
    assert_eq!(links(&s.db.conn()).unwrap()[&(RuleKind::App, "game".to_string())], 0);
    let mine = cat(&s.db, "Mine");
    assert_eq!(mine, s.games);
    s.db.set_app_category(&s.apps[..1], mine).unwrap();
    let u = undo(&s.db, s.batch);
    assert_eq!((u.items, u.categories), (1, 1), "only the website category is left of the run");
    assert_eq!(s.apps.map(|a| now(&s.db, APP, a)), [mine, 0, 0]);
    assert_eq!(q(&s.db, "SELECT COUNT(*) FROM CategoryModels WHERE Name='Mine'"), 1);
}

/// The category an item came from is gone: then it has none, not the one that got the id.
#[test]
fn the_old_category_is_gone() {
    let db = Db::open_in_memory().unwrap();
    let (new, old, a) = (cat(&db, "new"), cat(&db, "old"), app(&db, "a"));
    db.set_app_category(&[a], old).unwrap();
    let b = sort(&db, BatchKind::Unsorted, &[(a, new)]);
    db.delete_category(old).unwrap();
    assert_eq!(cat(&db, "other"), old);
    assert_eq!((undo(&db, b).items, now(&db, APP, a)), (1, 0));
}

#[test]
fn runs_are_taken_back_in_any_order() {
    let setup = || {
        let db = Db::open_in_memory().unwrap();
        let (x, y, z, a) = (cat(&db, "x"), cat(&db, "y"), cat(&db, "z"), app(&db, "a"));
        db.set_app_category(&[a], x).unwrap();
        let first = sort(&db, BatchKind::Unsorted, &[(a, y)]);
        let second = sort(&db, BatchKind::Unsorted, &[(a, z)]);
        (db, [x, y, z], a, first, second)
    };
    let (db, [x, y, _], a, first, second) = setup();
    assert_eq!(db.sort_batches().unwrap().iter().map(|b| b.id).collect::<Vec<_>>(), [second], "the first has nothing to give back now");
    undo(&db, second);
    assert_eq!(now(&db, APP, a), y);
    assert_eq!(db.sort_batches().unwrap()[0].id, first);
    undo(&db, first);
    assert_eq!(now(&db, APP, a), x);

    let (db, [x, _, z], a, first, second) = setup();
    assert_eq!(undo(&db, first).items, 0);
    assert_eq!(now(&db, APP, a), z);
    undo(&db, second);
    assert_eq!((now(&db, APP, a), rows(&db)), (x, vec![0; 6]));
}

/// A category made by the first run and used by the second goes with the last one of them.
#[test]
fn a_category_of_two_runs() {
    let s = sorted();
    let extra = app(&s.db, "extra");
    let auto = sort(&s.db, BatchKind::Auto, &[(extra, s.games)]);
    assert_eq!(undo(&s.db, s.batch).categories, 1);
    assert_eq!((now(&s.db, APP, extra), links(&s.db.conn()).unwrap().len()), (s.games, 1));
    assert_eq!((undo(&s.db, auto).categories, rows(&s.db)), (1, vec![0; 6]));
}

/// What the switch sorts belongs to one run for as long as it is not taken back.
#[test]
fn the_background_has_one_run() {
    let s = sorted();
    let [a, b] = ["a", "b"].map(|n| app(&s.db, n));
    let first = sort(&s.db, BatchKind::Auto, &[(a, s.games)]);
    assert_eq!(sort(&s.db, BatchKind::Auto, &[(b, s.games)]), first);
    assert_eq!(s.db.sort_batches().unwrap().iter().find(|b| b.id == first).unwrap().items, 2);
    let u = undo(&s.db, first);
    assert_eq!((u.kind, u.items, u.kept, now(&s.db, APP, s.apps[0])), (BatchKind::Auto, 2, 0, s.games));
}

#[test]
fn merged_programs() {
    // the target keeps the row it has
    let s = sorted();
    let other = app(&s.db, "other");
    s.db.merge_apps(other, s.apps[0]).unwrap();
    assert_eq!((undo(&s.db, s.batch).items, now(&s.db, APP, s.apps[0])), (4, 0));
    // sorted by Tai, into an app without a category: it can still be taken back
    let s = sorted();
    let other = app(&s.db, "other");
    s.db.merge_apps(s.apps[0], other).unwrap();
    assert_eq!((now(&s.db, APP, other), by_tai(&s.db, APP, other)), (s.games, true));
    assert_eq!((undo(&s.db, s.batch).items, now(&s.db, APP, other)), (4, 0));
    // a choice by hand goes before one of Tai, whichever app is the target
    for hand_is_target in [true, false] {
        let s = sorted();
        let (mine, other) = (cat(&s.db, "Mine"), app(&s.db, "other"));
        s.db.set_app_category(&[other], mine).unwrap();
        let (from, to) = if hand_is_target { (s.apps[0], other) } else { (other, s.apps[0]) };
        s.db.merge_apps(from, to).unwrap();
        assert_eq!((now(&s.db, APP, to), by_tai(&s.db, APP, to)), (mine, false));
        assert_eq!((undo(&s.db, s.batch).items, now(&s.db, APP, to)), (3, mine));
    }
    // the id of the app that is gone is given out again
    let s = sorted();
    let last = app(&s.db, "last");
    sort(&s.db, BatchKind::Auto, &[(last, s.games)]);
    s.db.merge_apps(last, s.apps[0]).unwrap();
    let new = app(&s.db, "new");
    assert_eq!((new, by_tai(&s.db, APP, new)), (last, false));
}

/// The tracker writes the name as Windows gives it now.
#[test]
fn a_name_in_another_case() {
    let s = sorted();
    assert_eq!(app(&s.db, "Steam"), s.apps[0]);
    assert!(by_tai(&s.db, APP, s.apps[0]));
    assert_eq!(undo(&s.db, s.batch).items, 4);
}

#[test]
fn both_categories_of_a_website_go_together() {
    // the user picks another website category: with a partner the app category follows, without one it goes
    let s = sorted();
    let (video, web_video) = (cat(&s.db, "Video"), web_cat(&s.db, "Video"));
    for (kind, id) in [(RuleKind::App, video), (RuleKind::Site, web_video)] {
        link(&s.db.conn(), 0, kind, "media", id).unwrap();
    }
    s.db.set_site_category(&[s.site], web_video).unwrap();
    assert_eq!((now(&s.db, SITE, s.site), now(&s.db, SHARE, s.site)), (web_video, video));
    assert!(!by_tai(&s.db, SHARE, s.site));

    let s = sorted();
    let own = web_cat(&s.db, "Own");
    s.db.set_site_category(&[s.site], own).unwrap();
    assert_eq!((now(&s.db, SITE, s.site), now(&s.db, SHARE, s.site)), (own, 0));

    // a partner can also be one of the same name
    let s = sorted();
    let (lab, web_lab) = (cat(&s.db, "Lab"), web_cat(&s.db, "lab "));
    s.db.set_site_category(&[s.site], web_lab).unwrap();
    assert_eq!((now(&s.db, SITE, s.site), now(&s.db, SHARE, s.site)), (web_lab, lab));

    // the other way round the website category stays
    let s = sorted();
    s.db.set_app_category_members(&[], &[s.site], 0).unwrap();
    assert_eq!((now(&s.db, SITE, s.site), now(&s.db, SHARE, s.site)), (s.web_games, 0));

    // what the user has set does not follow anything
    let s = sorted();
    let mine = cat(&s.db, "Mine");
    s.db.set_app_category_members(&[], &[s.site], mine).unwrap();
    s.db.set_site_category(&[s.site], 0).unwrap();
    assert_eq!(now(&s.db, SHARE, s.site), mine);
}

#[test]
fn put_back_to_none_on_purpose() {
    let s = sorted();
    let none = |a: i64| is_none_on_purpose(&s.db.conn(), APP, a).unwrap();
    s.db.set_app_category(&s.apps[..1], 0).unwrap();
    assert!(none(s.apps[0]) && !none(s.apps[1]));
    s.db.set_app_category(&s.apps[..1], 0).unwrap();
    assert!(none(s.apps[0]), "said twice");
    // sorted by hand: no longer
    s.db.set_app_category(&s.apps[..1], s.games).unwrap();
    assert!(!none(s.apps[0]));
    // only what Tai had sorted is remembered: without the sorting nothing is written
    let other = app(&s.db, "other");
    s.db.set_app_category(&[other], 0).unwrap();
    assert!(!none(other));
}

/// 1.x does not know these tables. What it has changed is a choice by hand.
#[test]
fn after_1x_was_used() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("data.db");
    let s = sorted_in(Db::open(&path).unwrap());
    let mine = cat(&s.db, "Mine");
    let (apps, site, games, batch) = (s.apps, s.site, s.games, s.batch);
    run(
        &s.db,
        &format!(
            "UPDATE AppModels SET CategoryID={mine} WHERE ID={0}; DELETE FROM AppModels WHERE ID={1};
             INSERT INTO AppModels (ID, Name, CategoryID) VALUES ({1},'reborn',{games}); DELETE FROM WebSiteCategoryModels WHERE ID={2}",
            apps[0], apps[1], s.web_games
        ),
    );
    drop(s);
    let db = Db::open(&path).unwrap();
    assert_eq!(db.sort_batches().unwrap()[0].items, 2);
    assert!(!by_tai(&db, APP, apps[1]), "another program has the id now");
    let u = undo(&db, batch);
    assert_eq!((u.items, u.kept), (2, 2));
    assert_eq!((apps.map(|a| now(&db, APP, a)), now(&db, SHARE, site)), ([mine, games, 0], 0));
}

/// 1.x 风格 sets a category like 1.x and writes nothing for the sorting.
#[test]
fn by_hand_in_the_1x_style() {
    let s = sorted();
    let rows = |db: &Db| ["SortItemModels", "SortNoneModels", "SiteAppCategoryModels"].map(|t| db.conn().query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get::<_, i64>(0)).unwrap());
    let (before, share) = (rows(&s.db), now(&s.db, SHARE, s.site));
    s.db.set_plain(true);
    s.db.set_app_category(&[s.apps[0]], 0).unwrap();
    s.db.set_site_category(&[s.site], 0).unwrap();
    assert_eq!((now(&s.db, APP, s.apps[0]), now(&s.db, SITE, s.site)), (0, 0));
    assert_eq!((rows(&s.db), now(&s.db, SHARE, s.site)), (before, share));
    s.db.set_plain(false);
    assert!(!by_tai(&s.db, APP, s.apps[0]));
}

/// `site_share::inherit` follows the user, not the library.
#[test]
fn new_websites_follow_only_the_user() {
    let s = sorted();
    let below = site(&s.db, "bbs.nga.cn");
    assert_eq!(now(&s.db, SHARE, below), 0);
    s.db.set_app_category_members(&[], &[s.site], s.games).unwrap();
    let below = site(&s.db, "img.nga.cn");
    assert_eq!((now(&s.db, SHARE, below), by_tai(&s.db, SHARE, below)), (s.games, false));
}

// ------------------------------------------------------------------ imports

fn open(dir: &Path) -> Db {
    Db::open(&dir.join("Data").join("data.db")).unwrap()
}

/// A database of another computer as a file.
fn other(dir: &Path, fill: impl FnOnce(&Db)) -> Source {
    let path = dir.join("other.db");
    let db = Db::open(&path).unwrap();
    db.set_host("other");
    db.ensure_segment(parse_dt(AT).unwrap().date(), false).unwrap();
    fill(&db);
    Source::File(path)
}

fn name_of(db: &Db, app: &str) -> String {
    let id = db.app_by_name(app).unwrap().unwrap().category_id;
    db.categories().unwrap().into_iter().find(|c| c.id == id).map(|c| c.name).unwrap_or_default()
}

#[test]
fn a_choice_by_hand_from_elsewhere_wins() {
    let dir = tempfile::tempdir().unwrap();
    let s = sorted_in(open(dir.path()));
    let mine = cat(&s.db, "Mine");
    s.db.set_app_category(&s.apps[..1], mine).unwrap();
    let src = other(dir.path(), |db| {
        let work = cat(db, "Work");
        for a in ["steam", "cs2"] {
            let id = app(db, a);
            db.set_app_category(&[id], work).unwrap();
        }
        let id = site(db, "nga.cn");
        db.set_app_category_members(&[], &[id], work).unwrap();
    });
    let rep = merge_data(&s.db, dir.path(), &src).unwrap().merge.unwrap();
    assert_eq!(["steam", "cs2", "dota2"].map(|a| name_of(&s.db, a)), ["Mine", "Work", "Games"]);
    assert_eq!((rep.replaced, by_tai(&s.db, APP, s.apps[1])), (2, false));
    // The website: counted by hand there. Its website category was Tai's and has no partner: it stays.
    let work = now(&s.db, APP, s.apps[1]);
    assert_eq!((now(&s.db, SHARE, s.site), now(&s.db, SITE, s.site)), (work, s.web_games));
    // once more: nothing new
    let rep = merge_data(&s.db, dir.path(), &src).unwrap().merge.unwrap();
    assert_eq!((rep.replaced, rep.changed), (0, false));
    let u = undo(&s.db, s.batch);
    assert_eq!(["steam", "cs2", "dota2"].map(|a| name_of(&s.db, a)), ["Mine", "Work", ""]);
    assert_eq!(u.items, 2);
}

/// What Tai had sorted there is no choice of the user here either, and it goes into the category of the same class.
#[test]
fn what_tai_had_sorted_there_can_be_taken_back_here() {
    let dir = tempfile::tempdir().unwrap();
    let s = sorted_in(open(dir.path()));
    let mine = cat(&s.db, "Mine");
    s.db.set_app_category(&s.apps[..1], mine).unwrap();
    let fresh = app(&s.db, "fresh");
    let src = other(dir.path(), |db| {
        let b = batch(db, BatchKind::Auto);
        let games = make(db, b, RuleKind::App, "Jeux", "game");
        let video = make(db, b, RuleKind::App, "Films", "media");
        let items = [("steam", games, "game.hub"), ("fresh", games, "game.play"), ("player", video, "media.video")];
        put_all(db, b, &items.map(|(a, category, class)| (APP, app(db, a), category, class)), 3);
    });
    let rep = merge_data(&s.db, dir.path(), &src).unwrap().merge.unwrap();
    assert_eq!((rep.replaced, rep.new_categories), (0, 1), "no second category for games");
    assert_eq!(["steam", "fresh", "player"].map(|a| name_of(&s.db, a)), ["Mine", "Games", "Films"]);
    let run = s.db.sort_batches().unwrap().into_iter().find(|b| b.kind == BatchKind::Import).unwrap();
    assert_eq!((run.items, by_tai(&s.db, APP, fresh)), (2, true));
    let u = undo(&s.db, run.id);
    assert_eq!((u.items, u.categories), (2, 1));
    assert_eq!(["steam", "cs2", "fresh", "player"].map(|a| name_of(&s.db, a)), ["Mine", "Games", "", ""]);
}

/// A category without a class (a model has thought of it) goes too when it is empty again.
#[test]
fn a_category_without_a_class_from_there() {
    let dir = tempfile::tempdir().unwrap();
    let s = sorted_in(open(dir.path()));
    let src = other(dir.path(), |db| {
        let b = batch(db, BatchKind::Unsorted);
        let lab = cat(db, "Laboratory");
        made(&db.conn(), b, RuleKind::App, lab).unwrap();
        put_all(db, b, &[(APP, app(db, "labtool"), lab, "")], 1);
    });
    merge_data(&s.db, dir.path(), &src).unwrap();
    assert_eq!(name_of(&s.db, "labtool"), "Laboratory");
    let run = s.db.sort_batches().unwrap().into_iter().find(|b| b.kind == BatchKind::Import).unwrap();
    let u = undo(&s.db, run.id);
    assert_eq!((u.items, u.categories, name_of(&s.db, "labtool")), (1, 1, String::new()));
}

/// An older copy of the same database is no other opinion.
#[test]
fn an_own_backup_changes_nothing_that_is_sorted() {
    let dir = tempfile::tempdir().unwrap();
    let db = open(dir.path());
    db.set_host("me");
    db.ensure_segment(parse_dt(AT).unwrap().date(), false).unwrap();
    let (old, new, a) = (cat(&db, "old"), cat(&db, "new"), app(&db, "a"));
    db.set_app_category(&[a], old).unwrap();
    let copy = dir.path().join("copy.db");
    db.backup_to(&copy).unwrap();
    let b = sort(&db, BatchKind::Unsorted, &[(a, new)]);
    let rep = merge_data(&db, dir.path(), &Source::File(copy)).unwrap().merge.unwrap();
    assert_eq!((rep.own_backup, rep.replaced, now(&db, APP, a)), (true, 0, new));
    assert_eq!((undo(&db, b).items, now(&db, APP, a)), (1, old));
}

/// Replaced by the records of 1.x: nothing of what Tai has sorted here is left, and all of it is the user's.
#[test]
fn replacing_everything() {
    let dir = tempfile::tempdir().unwrap();
    let s = sorted_in(open(dir.path()));
    let src = other(dir.path(), |db| {
        let work = cat(db, "Work");
        let id = app(db, "steam");
        db.set_app_category(&[id], work).unwrap();
    });
    import_data(&s.db, dir.path(), &src).unwrap();
    assert_eq!((rows(&s.db), name_of(&s.db, "steam")), (vec![0; 6], "Work".to_string()));
    assert!(s.db.sort_batches().unwrap().is_empty());
}

#[test]
fn a_category_file_says_what_tai_had_sorted() {
    let s = sorted();
    let mine = cat(&s.db, "Mine");
    s.db.set_app_category(&s.apps[..1], mine).unwrap();
    let file = CategoryFile::parse(export_categories(&s.db).unwrap().to_text().unwrap().as_bytes()).unwrap();
    // without the sorting the file is what it was before
    let plain = Db::open_in_memory().unwrap();
    let (a, x) = (app(&plain, "a"), cat(&plain, "x"));
    plain.set_app_category(&[a], x).unwrap();
    let text = export_categories(&plain).unwrap().to_text().unwrap();
    assert!(!text.contains("SortedByTai") && !text.contains("\"Class\""), "{text}");

    // another language, and other choices by hand
    let db = Db::open_in_memory().unwrap();
    let [steam, cs2, dota2] = ["steam", "cs2", "dota2"].map(|n| app(&db, n));
    let b = batch(&db, BatchKind::Unsorted);
    let games = make(&db, b, RuleKind::App, "Jeux", "game");
    put_all(&db, b, &[(APP, steam, games, "game.hub")], 1);
    let own = cat(&db, "Own");
    db.set_app_category(&[cs2], own).unwrap();
    let r = import_categories(&db, &file, false).unwrap();
    assert_eq!(["steam", "cs2", "dota2"].map(|a| name_of(&db, a)), ["Mine", "Own", "Jeux"]);
    assert_eq!((r.replaced, r.apps, r.kept), (1, 2, 1));
    assert!(!by_tai(&db, APP, steam) && by_tai(&db, APP, dota2));
}

/// The import dialog replaces an empty database without asking. Categories Tai has made are no content.
#[test]
fn categories_of_tai_are_no_content() {
    let db = Db::open_in_memory().unwrap();
    let b = batch(&db, BatchKind::Unsorted);
    let id = make(&db, b, RuleKind::App, "Games", "game");
    make(&db, b, RuleKind::Site, "Games", "game");
    assert!(!db.has_rows().unwrap());
    db.save_category(&Category { id, name: "Play".into(), color: "#123456".into(), ..Default::default() }, None, &[]).unwrap();
    assert!(db.has_rows().unwrap());
}
