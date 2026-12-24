//! Tests of 重新整理全部 (`resort.rs`, `resort_apply.rs`, `resort_undo.rs`), with the real library.

use std::path::Path;

use super::*;
use crate::config::Config;
use crate::db::parse_dt;
use crate::i18n::with_lang;
use crate::models::{Category, WebCategory};
use crate::sort_log::{BatchKind, Undone};

const AT: &str = "2026-12-01 10:00:00";
const APP: ItemKind = ItemKind::App;
const SITE: ItemKind = ItemKind::Site;
const SHARE: ItemKind = ItemKind::Share;

const DEV: &str = "Development & data";
const OFFICE: &str = "Office & business";
const MEDIA: &str = "Video, music & books";

fn english(f: impl FnOnce()) {
    with_lang("en", f)
}

fn use_app(db: &Db, name: &str, seconds: i64) -> i64 {
    let id = db.ensure_app(name, "", "", "").unwrap().id;
    db.record_app_duration(name, seconds, parse_dt(AT).unwrap()).unwrap();
    id
}

fn app(db: &Db, name: &str) -> i64 {
    use_app(db, name, 60)
}

fn site(db: &Db, domain: &str) -> i64 {
    db.record_web_duration(&format!("https://{domain}/"), "", 60, parse_dt(AT).unwrap()).unwrap();
    db.site_id_by_domain(domain).unwrap().unwrap()
}

/// A category with these apps, put there by hand.
fn cat(db: &Db, name: &str, apps: &[&str]) -> i64 {
    let id = db.create_category(&Category { name: name.into(), color: "#123456".into(), ..Default::default() }).unwrap();
    let apps: Vec<i64> = apps.iter().map(|n| app(db, n)).collect();
    db.set_app_category(&apps, id).unwrap();
    id
}

fn web_cat(db: &Db, name: &str, color: &str, sites: &[&str]) -> i64 {
    let id = db.create_web_category(&WebCategory { name: name.into(), color: color.into(), ..Default::default() }).unwrap();
    let sites: Vec<i64> = sites.iter().map(|d| site(db, d)).collect();
    db.set_site_category(&sites, id).unwrap();
    id
}

fn names(db: &Db, kind: RuleKind) -> Vec<String> {
    looks(&db.conn(), kind).unwrap().into_iter().map(|l| l.name).collect()
}

/// The name of the category, "" = none.
fn at(db: &Db, kind: ItemKind, item: i64) -> String {
    let id = sort_log::current(&db.conn(), kind, item).unwrap().unwrap().1;
    looks(&db.conn(), kind.categories()).unwrap().into_iter().find(|l| l.id == id).map(|l| l.name).unwrap_or_default()
}

fn app_at(db: &Db, name: &str) -> String {
    at(db, APP, db.app_by_name(name).unwrap().unwrap().id)
}

/// Every row of every table.
fn dump(db: &Db) -> BTreeMap<String, Vec<String>> {
    let c = db.conn();
    let mut s = c.prepare("SELECT name FROM sqlite_master WHERE type='table'").unwrap();
    let tables: Vec<String> = s.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    let rows = |t: &String| {
        let mut s = c.prepare(&format!("SELECT * FROM \"{t}\"")).unwrap();
        let n = s.column_count();
        let v = s.query_map([], |r| (0..n).map(|i| r.get::<_, rusqlite::types::Value>(i)).collect::<rusqlite::Result<Vec<_>>>());
        let mut v: Vec<String> = v.unwrap().map(|r| format!("{:?}", r.unwrap())).collect();
        v.sort();
        v
    };
    tables.iter().map(|t| (t.clone(), rows(t))).collect()
}

/// The same without the tables of `sort_log.rs`.
fn content(db: &Db) -> BTreeMap<String, Vec<String>> {
    let mut all = dump(db);
    all.retain(|t, _| !t.starts_with("Sort") && t != "CategoryClassModels");
    all
}

fn plan_of(db: &Db, set: &str, cfg: &Config) -> ResortPlan {
    let choice = Choice { set: set.into(), ..Default::default() };
    db.resort_plan(&choice, &cfg.reminders, |_| Default::default()).unwrap()
}

fn line(p: &ResortPlan, kind: ItemKind, about: &str) -> usize {
    p.lines.iter().position(|l| l.kind == kind && l.about == about).unwrap_or_else(|| panic!("{about} is not in {:?}", p.lines))
}

fn group(p: &ResortPlan, name: &str) -> usize {
    p.groups.iter().position(|g| g.look.name == name).unwrap()
}

fn counted() -> Changes {
    Changes { count_sites: true, ..Default::default() }
}

/// Plan and apply without a change of the user.
fn resort(db: &Db, cfg: &mut Config) -> Resorted {
    db.resort(&plan_of(db, "", cfg), &counted(), cfg).unwrap()
}

fn undo(db: &Db, batch: i64, cfg: &mut Config) -> Undone {
    db.undo_sort(batch, cfg).unwrap()
}

/// Three categories of the user: one of a kind with something unknown in it, one of a kind, one with too little known.
fn three(db: &Db) -> [i64; 3] {
    let ids = [
        cat(db, "Work", &["WINWORD", "EXCEL", "POWERPNT", "my tool"]),
        cat(db, "Play", &["steam", "cs2", "dota2"]),
        cat(db, "Fun", &["cloudmusic", "PotPlayerMini64", "odd"]),
    ];
    for n in ["Code", "infuse", "nobody knows"] {
        app(db, n);
    }
    ids
}

#[test]
fn three_own_categories() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let [work, play, fun] = three(&db);
        let bili = site(&db, "bilibili.com");
        let (before, mut cfg) = (dump(&db), Config::default());
        let p = plan_of(&db, "", &cfg);
        assert_eq!(dump(&db), before, "a plan writes nothing");
        let of = |name: &str| &p.groups[group(&p, name)];
        assert_eq!([of("Work"), of("Play"), of("Fun")].map(|g| (g.whole.as_str(), g.choose)), [("office", false), ("game", false), ("", true)]);
        let tool = &p.lines[line(&p, APP, "my tool")];
        assert_eq!((tool.goal.key.as_str(), tool.sure, tool.reason.as_str(), tool.by_hand), ("office", true, "with:Work", true));
        assert!(!p.lines[line(&p, APP, "odd")].sure && !p.lines[line(&p, APP, "infuse")].sure);
        assert_eq!(p.unknown, 1);

        let r = resolve(&p, &counted());
        assert_eq!((r.items, r.renamed.len(), r.removed.len(), r.made.clone()), (11, 2, 0, vec!["dev".to_string(), "media".to_string()]));
        assert_eq!(r.seconds, 11 * 60);
        let done = db.resort(&p, &counted(), &mut cfg).unwrap();
        assert_eq!((done.items, done.skipped, done.made, done.renamed, done.removed), (11, 0, 3, 2, 0));
        assert_eq!(names(&db, RuleKind::App), [OFFICE, "Games", "Fun", DEV, MEDIA].map(String::from));
        let id_of = |n: &str| db.app_by_name(n).unwrap().unwrap().category_id;
        assert_eq!(["my tool", "dota2", "odd", "infuse"].map(id_of), [work, play, fun, 0], "the old rows keep their id");
        assert_eq!(["cloudmusic", "Code"].map(|n| app_at(&db, n)), [MEDIA, DEV]);
        assert_eq!((at(&db, SITE, bili), at(&db, SHARE, bili)), (MEDIA.to_string(), MEDIA.to_string()));
        assert!(cfg.sorting.count_sites && !cfg.sorting.is_enabled);

        let list = db.sort_batches().unwrap();
        assert_eq!(list.iter().map(|b| (b.id, b.kind, b.items)).collect::<Vec<_>>(), [(done.batch, BatchKind::All, 11)]);
        assert_eq!(undo(&db, done.batch, &mut cfg), Undone { kind: BatchKind::All, items: 11, kept: 0, categories: 3 });
        assert_eq!((dump(&db), cfg), (before, Config::default()));
    });
}

/// One known program must not take nine unknown ones with it.
#[test]
fn too_little_known() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let unknown: Vec<String> = (0..9).map(|i| format!("home {i}")).collect();
        let mut all: Vec<&str> = unknown.iter().map(String::as_str).collect();
        all.push("steam");
        cat(&db, "Home", &all);
        // Three are known, but they are not half of it.
        cat(&db, "Mix", &["Code", "devenv", "idea64", "m1", "m2", "m3", "m4"]);
        // Only suggestions.
        cat(&db, "Guess", &["infuse"]);
        let mut cfg = Config::default();
        let p = plan_of(&db, "", &cfg);
        for n in ["Home", "Mix", "Guess"] {
            let g = &p.groups[group(&p, n)];
            assert_eq!((g.whole.as_str(), g.choose), ("", true), "{n}");
        }
        assert_eq!(db.resort(&p, &counted(), &mut cfg).unwrap().items, 4);
        assert_eq!(["home 3", "m2", "infuse", "steam", "Code"].map(|n| app_at(&db, n)), ["Home", "Mix", "Guess", "Games", DEV]);

        // Half of the time is enough.
        let db = Db::open_in_memory().unwrap();
        cat(&db, "Mix", &["Code", "devenv", "idea64", "m1", "m2", "m3", "m4"]);
        use_app(&db, "Code", 1000);
        resort(&db, &mut cfg);
        assert_eq!((app_at(&db, "m2"), names(&db, RuleKind::App)), (DEV.to_string(), vec![DEV.to_string()]));
    });
}

#[test]
fn sixty_categories_with_one_program() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        for i in 0..50 {
            cat(&db, &format!("own {i}"), &[&format!("program {i}")]);
        }
        for n in ["Code", "devenv", "WINWORD", "EXCEL", "steam", "cs2", "dota2", "cloudmusic", "PotPlayerMini64", "Figma"] {
            cat(&db, &format!("my {n}"), &[n]);
        }
        let (before, mut cfg) = (dump(&db), Config::default());
        let done = resort(&db, &mut cfg);
        assert_eq!((done.items, done.renamed, done.made, done.removed), (10, 0, 5, 10));
        let left = names(&db, RuleKind::App);
        assert_eq!((left.len(), left.iter().filter(|n| n.starts_with("own ")).count()), (55, 50));
        assert_eq!(undo(&db, done.batch, &mut cfg).items, 10);
        assert_eq!(dump(&db), before);
        // The empty ones can stay.
        let keep = Changes { keep_empty: true, ..Default::default() };
        let done = db.resort(&plan_of(&db, "", &cfg), &keep, &mut cfg).unwrap();
        assert_eq!((done.removed, names(&db, RuleKind::App).len()), (0, 60 + done.made));
    });
}

/// The second run starts from what the first one has made. Only the last one can be taken back.
#[test]
fn a_second_run() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        three(&db);
        cat(&db, "Tiny", &["Figma"]);
        let mut cfg = Config::default();
        let first = resort(&db, &mut cfg);
        let state = dump(&db);
        let again = resort(&db, &mut cfg);
        assert_eq!((again, dump(&db)), (Resorted::default(), state));

        app(&db, "devenv");
        // Put there by hand since: the library does not know better.
        let games = db.app_by_name("steam").unwrap().unwrap().category_id;
        db.set_app_category(&[db.app_by_name("EXCEL").unwrap().unwrap().id], games).unwrap();
        let (state, was) = (content(&db), cfg.clone());
        let second = resort(&db, &mut cfg);
        assert_eq!((second.items, second.made, second.renamed, second.removed), (1, 0, 0, 0));
        assert_eq!((app_at(&db, "devenv"), app_at(&db, "EXCEL")), (DEV.to_string(), "Games".to_string()));
        assert_eq!(db.sort_batches().unwrap().iter().map(|b| b.id).collect::<Vec<_>>(), [second.batch]);
        assert!(db.undo_sort(first.batch, &mut cfg).is_err());
        assert_eq!(undo(&db, second.batch, &mut cfg).items, 1);
        assert_eq!((content(&db), cfg.clone()), (state, was));
        // The clean-up at the start changes nothing, and a third run still knows the categories.
        let state = dump(&db);
        sort_log::tidy(&db.conn()).unwrap();
        assert_eq!(dump(&db), state);
        assert_eq!((resort(&db, &mut cfg).items, app_at(&db, "my tool")), (1, OFFICE.to_string()));
    });
}

/// What a rule of the user has sorted goes where the rule goes, whatever the library says.
#[test]
fn a_rule_against_the_library() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let mixed = cat(&db, "Mixed", &["WINWORD", "Code"]);
        let mine = Category { id: mixed, name: "Mixed".into(), color: "#123456".into(), ..Default::default() };
        db.save_category(&mine, Some(&["steam*".to_string()]), &[]).unwrap();
        let steam = app(&db, "steam");
        assert_eq!(at(&db, APP, steam), "Mixed");
        let (before, mut cfg) = (dump(&db), Config::default());
        let p = plan_of(&db, "", &cfg);
        assert_eq!((p.owned.len(), p.owned[0].what, p.owned[0].goal.key.as_str()), (1, What::Rule, "game"));
        assert_eq!((p.lines[line(&p, APP, "steam")].follows, p.lines[line(&p, APP, "Code")].follows), (Some(0), None));

        // Somewhere else than the library says: also for new programs from now on.
        let ch = Changes { owned: [(0, to("media"))].into(), ..Default::default() };
        let done = db.resort(&p, &ch, &mut cfg).unwrap();
        assert_eq!((done.items, done.removed), (3, 1));
        assert_eq!((at(&db, APP, steam), db.sorted_by(APP, steam).unwrap().unwrap().by_hand), (MEDIA.to_string(), true));
        assert_eq!(app_at(&db, "Code"), DEV);
        let helper = app(&db, "steamwebhelper");
        assert_eq!(at(&db, APP, helper), MEDIA);
        db.conn().execute("DELETE FROM AppModels WHERE ID=?1", [helper]).unwrap();
        db.conn().execute_batch("DELETE FROM DailyLogModels WHERE AppModelID NOT IN (SELECT ID FROM AppModels); DELETE FROM HoursLogModels WHERE AppModelID NOT IN (SELECT ID FROM AppModels)").unwrap();
        undo(&db, done.batch, &mut cfg);
        assert_eq!(dump(&db), before);

        // It stays with its category, and so does what it has sorted.
        let ch = Changes { owned: [(0, stay(mixed))].into(), ..Default::default() };
        let done = db.resort(&plan_of(&db, "", &cfg), &ch, &mut cfg).unwrap();
        assert_eq!((done.items, done.removed, at(&db, APP, steam)), (2, 0, "Mixed".to_string()));
        assert_eq!(db.category_rules(RuleKind::App, mixed).unwrap(), ["steam*"]);
    });
}

#[test]
fn sub_domains() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        web_cat(&db, "Clips", "#abcdef", &["douyin.com", "creator.douyin.com"]);
        let [main, creator] = ["douyin.com", "creator.douyin.com"].map(|d| site(&db, d));
        let mut cfg = Config::default();
        resort(&db, &mut cfg);
        for kind in [SITE, SHARE] {
            assert_eq!([main, creator].map(|s| at(&db, kind, s)), [MEDIA, OFFICE]);
        }
        // The switch is off: what the library has said about one is not spread to another one.
        let below = site(&db, "something.douyin.com");
        assert_eq!((at(&db, SITE, below), at(&db, SHARE, below)), (String::new(), String::new()));
    });
}

/// A website that the user counts in an app category is a line of its own.
#[test]
fn a_website_counted_by_hand() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let study = cat(&db, "Study", &["st1"]);
        let bili = site(&db, "bilibili.com");
        db.set_app_category_members(&[], &[bili], study).unwrap();
        let (before, mut cfg) = (dump(&db), Config::default());
        let p = plan_of(&db, "", &cfg);
        let i = line(&p, SHARE, "bilibili.com");
        let l = &p.lines[i];
        assert_eq!((l.from, l.by_hand, l.goal.key.as_str(), p.groups[l.group].look.name.as_str()), (study, true, "media", "Study"));
        assert!(!p.lines[line(&p, SITE, "bilibili.com")].can_share);
        // It stays.
        let done = db.resort(&p, &Changes { lines: [(i, stay(study))].into(), ..counted() }, &mut cfg).unwrap();
        assert_eq!((at(&db, SITE, bili), at(&db, SHARE, bili)), (MEDIA.to_string(), "Study".to_string()));
        undo(&db, done.batch, &mut cfg);
        assert_eq!(dump(&db), before);
        let done = resort(&db, &mut cfg);
        assert_eq!((done.items, at(&db, SHARE, bili)), (1, MEDIA.to_string()));
        undo(&db, done.batch, &mut cfg);
        assert_eq!(dump(&db), before);
    });
}

/// First what the user says about an item, then about its group, then the plan. Both are choices by hand.
#[test]
fn choices_of_the_user() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let slack = cat(&db, "Slack off", &["cloudmusic", "PotPlayerMini64", "odd"]);
        let keep = cat(&db, "Keep", &["steam", "cs2", "dota2"]);
        let (before, mut cfg) = (dump(&db), Config::default());
        let p = plan_of(&db, "", &cfg);
        let ch = Changes {
            groups: [(group(&p, "Slack off"), to("social")), (group(&p, "Keep"), stay(keep))].into(),
            lines: [(line(&p, APP, "PotPlayerMini64"), to("learn")), (line(&p, APP, "cs2"), to("game"))].into(),
            ..Default::default()
        };
        let done = db.resort(&p, &ch, &mut cfg).unwrap();
        assert_eq!((done.items, done.renamed, done.made), (4, 1, 2));
        let now = ["cloudmusic", "odd", "PotPlayerMini64", "steam", "cs2"].map(|n| app_at(&db, n));
        assert_eq!(now, ["Social & news", "Social & news", "Learning & reference", "Keep", "Games"]);
        let by_hand = |n: &str| db.sorted_by(APP, db.app_by_name(n).unwrap().unwrap().id).unwrap().map(|s| s.by_hand);
        assert_eq!(["cloudmusic", "odd", "PotPlayerMini64", "steam"].map(by_hand), [Some(true), Some(true), Some(true), None]);
        assert_eq!(db.app_by_name("odd").unwrap().unwrap().category_id, slack, "the whole category has become the other one");
        // The next run leaves them there.
        assert!(!resolve(&plan_of(&db, "", &cfg), &Changes::default()).lines.iter().zip(&plan_of(&db, "", &cfg).lines).any(|(l, x)| l.moves && x.from != keep));
        undo(&db, done.batch, &mut cfg);
        assert_eq!(dump(&db), before);
        // A target that does not exist changes nothing.
        let ch = Changes { groups: [(group(&p, "Slack off"), to("nothing"))].into(), ..Default::default() };
        let r = resolve(&p, &ch);
        assert!([line(&p, APP, "cloudmusic"), line(&p, APP, "odd")].iter().all(|i| !r.lines[*i].moves));
    });
}

fn limit(id: i64, target_id: i64, minutes: u32, enabled: bool) -> Reminder {
    Reminder { id, kind: ReminderKind::Category, target_id, name: "old name".into(), minutes, enabled }
}

/// Two categories become one: rules, folders, rules for windows, websites and reminders go along.
#[test]
fn what_belongs_to_a_category_goes_along() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let save = |name: &str, apps: &[&str], rule: &str, dir: &str, on: bool| {
            let id = cat(&db, name, apps);
            let c = Category { id, name: name.into(), color: "#123456".into(), is_directory_match: on, directories: vec![dir.into()], ..Default::default() };
            db.save_category(&c, Some(&[rule.to_string()]), &[]).unwrap();
            id
        };
        let coding = save("Coding", &["Code", "devenv", "idea64"], "code*", r"D:\Code", true);
        let programs = save("Programs", &["pycharm64", "clion64", "rider64"], "py*", r"E:\Dev", false);
        use_app(&db, "Code", 600);
        let word = app(&db, "WINWORD");
        db.save_window_rule(None, word, "Secret-Zebra*", programs).unwrap();
        let git = site(&db, "github.com");
        db.set_app_category_members(&[], &[git], programs).unwrap();
        let mut cfg = Config { reminders: vec![limit(1, coding, 60, true), limit(2, programs, 30, false), limit(3, programs, 120, true)], ..Default::default() };
        let (before, was) = (dump(&db), cfg.clone());
        let p = plan_of(&db, "", &cfg);
        let r = resolve(&p, &counted());
        let dropped: Vec<i64> = p.owned.iter().zip(&r.owned).filter(|x| x.1.dropped).map(|x| x.0.id).collect();
        assert_eq!((dropped, r.renamed.len(), r.removed.len()), (vec![1], 1, 1));

        let done = db.resort(&p, &counted(), &mut cfg).unwrap();
        assert_eq!((done.renamed, done.removed), (1, 1));
        let all = db.categories().unwrap();
        let dev = all.iter().find(|c| c.name == DEV).unwrap();
        assert_eq!((dev.id, dev.directories.clone(), dev.is_directory_match), (coding, vec![r"D:\Code".to_string(), r"E:\Dev".to_string()], true));
        assert_eq!(db.category_rules(RuleKind::App, coding).unwrap(), ["code*", "py*"]);
        assert_eq!((db.window_rules().unwrap()[0].category_id, at(&db, SHARE, git)), (coding, DEV.to_string()));
        let left: Vec<_> = cfg.reminders.iter().map(|r| (r.id, r.target_id, r.name.as_str())).collect();
        assert_eq!(left, [(2, coding, DEV), (3, coding, DEV)]);
        let undo_rows = dump(&db)["SortUndoModels"].join("\n");
        assert!(!undo_rows.contains("Zebra") && !undo_rows.contains("py*"), "{undo_rows}");

        undo(&db, done.batch, &mut cfg);
        assert_eq!((dump(&db), cfg), (before, was));
    });
}

/// A category that goes, and its id is given out again: it comes back with another one, and everything with it.
#[test]
fn its_id_belongs_to_another_one_by_now() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let games = cat(&db, "Games", &["dota2"]);
        let zock = cat(&db, "Zock", &["steam", "cs2"]);
        let c = Category { id: zock, name: "Zock".into(), directories: vec![r"D:\Zock".into()], is_directory_match: true, ..Default::default() };
        db.save_category(&c, Some(&["zock*".to_string()]), &[]).unwrap();
        let mut cfg = Config { reminders: vec![limit(7, zock, 60, true)], ..Default::default() };
        let done = resort(&db, &mut cfg);
        assert_eq!((done.removed, names(&db, RuleKind::App)), (1, vec!["Games".to_string()]));
        assert_eq!((db.category_rules(RuleKind::App, games).unwrap(), cfg.reminders[0].target_id), (vec!["zock*".to_string()], games));
        let is_on = |id: i64| db.categories().unwrap().into_iter().find(|c| c.id == id).map(|c| (c.directories, c.is_directory_match));
        assert_eq!(is_on(games), Some((vec![r"D:\Zock".to_string()], true)));

        let mine = cat(&db, "Mine", &["odd"]);
        assert_eq!(mine, zock, "the test needs it");
        assert_eq!(undo(&db, done.batch, &mut cfg).items, 2);
        let back = db.app_by_name("steam").unwrap().unwrap().category_id;
        assert!(back != mine && back != games);
        assert_eq!(["steam", "cs2", "dota2", "odd"].map(|n| app_at(&db, n)), ["Zock", "Zock", "Games", "Mine"]);
        assert_eq!(db.category_rules(RuleKind::App, back).unwrap(), ["zock*"]);
        assert_eq!((is_on(back), is_on(games)), (Some((vec![r"D:\Zock".to_string()], true)), Some((vec![], false))));
        assert_eq!(cfg.reminders, [limit(7, back, 60, true)]);
    });
}

/// Restart, more records, an alias, a category by hand, two programs that become one, new ones sorted in the background.
#[test]
fn undo_after_all_kinds_of_changes() {
    english(|| {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.db");
        let mut cfg = Config::default();
        let batch = {
            let db = Db::open(&path).unwrap();
            three(&db);
            cat(&db, "Tiny", &["Figma"]);
            resort(&db, &mut cfg).batch
        };
        let db = Db::open(&path).unwrap();
        let id = |n: &str| db.app_by_name(n).unwrap().unwrap().id;
        db.set_app_alias(id("steam"), "mine").unwrap();
        db.record_app_duration("steam", 600, parse_dt("2026-12-02 10:00:00").unwrap()).unwrap();
        let own = cat(&db, "Own", &["cs2"]);
        db.merge_apps(id("EXCEL"), id("WINWORD")).unwrap();
        db.set_sorter(Some(Choice::default()));
        for n in ["devenv", "photoshop"] {
            let new = app(&db, n);
            db.sort_new_app(new, "", "");
        }
        assert_eq!(["devenv", "photoshop"].map(|n| app_at(&db, n)), [DEV, "Design & creation"]);
        let kinds: Vec<_> = db.sort_batches().unwrap().iter().map(|b| b.kind).collect();
        assert!(kinds.len() == 2 && kinds.contains(&BatchKind::All) && kinds.contains(&BatchKind::Auto), "{kinds:?}");

        let u = undo(&db, batch, &mut cfg);
        // cs2 has another one, and EXCEL is part of WINWORD.
        assert_eq!((u.items, u.kept), (9, 2));
        let steam = db.app_by_name("steam").unwrap().unwrap();
        assert_eq!((steam.alias.as_str(), steam.total_time, app_at(&db, "steam").as_str()), ("mine", 660, "Play"));
        assert_eq!(["WINWORD", "my tool", "Figma", "Code", "cloudmusic"].map(|n| app_at(&db, n)), ["Work", "Work", "Tiny", "", "Fun"]);
        assert_eq!(db.app_by_name("cs2").unwrap().unwrap().category_id, own);
        // What was sorted since keeps its categories, and can be taken back too.
        assert_eq!(["devenv", "photoshop"].map(|n| app_at(&db, n)), [DEV, "Design & creation"]);
        let left = db.sort_batches().unwrap();
        assert_eq!(left.iter().map(|b| (b.kind, b.items)).collect::<Vec<_>>(), [(BatchKind::Auto, 2)]);
        undo(&db, left[0].id, &mut cfg);
        let mut now = names(&db, RuleKind::App);
        now.sort();
        assert_eq!(now, ["Fun", "Own", "Play", "Tiny", "Work"]);
        assert!(dump(&db).iter().all(|(t, rows)| !(t.starts_with("Sort") || t == "CategoryClassModels") || rows.is_empty()));
    });
}

/// What the user has changed since stays: a name, a rule, a reminder.
#[test]
fn undo_keeps_newer_changes() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let [work, play, _] = three(&db);
        let mut cfg = Config { reminders: vec![limit(1, play, 60, true)], ..Default::default() };
        let done = resort(&db, &mut cfg);
        let look = db.categories().unwrap().into_iter().find(|c| c.id == work).unwrap();
        db.save_category(&Category { name: "Papers".into(), ..look }, None, &[]).unwrap();
        cfg.reminders[0].minutes = 90;
        cfg.sorting.set = "simple".into();
        // The old name is taken.
        cat(&db, "Play", &[]);
        undo(&db, done.batch, &mut cfg);
        let of = |id: i64| db.categories().unwrap().into_iter().find(|c| c.id == id).map(|c| (c.name, c.color));
        assert_eq!((of(work), of(play)), (Some(("Papers".into(), "#123456".into())), Some(("Play 2".into(), "#123456".into()))));
        assert_eq!((cfg.reminders[0].minutes, cfg.reminders[0].target_id, cfg.sorting.set.as_str()), (90, play, "simple"));
    });
}

/// 通用 becomes 简单 in the same way, and back.
#[test]
fn another_set() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        three(&db);
        let mut cfg = Config::default();
        resort(&db, &mut cfg);
        let dev = db.app_by_name("Code").unwrap().unwrap().category_id;
        // Nobody but the user knows it: it goes with its category.
        db.set_app_category(&[app(&db, "nobody knows")], dev).unwrap();
        let (state, links, was) = (content(&db), dump(&db)["CategoryClassModels"].clone(), cfg.clone());
        let done = db.resort(&plan_of(&db, "simple", &cfg), &counted(), &mut cfg).unwrap();
        assert_eq!(["Code", "WINWORD", "my tool", "nobody knows", "steam", "odd"].map(|n| app_at(&db, n)), ["Work", "Work", "Work", "Work", "Games", "Fun"]);
        assert_eq!((names(&db, RuleKind::App).len(), cfg.sorting.set.as_str(), done.removed), (4, "simple", 1));
        undo(&db, done.batch, &mut cfg);
        assert_eq!((content(&db), cfg.clone()), (state, was));
        assert_eq!(dump(&db)["CategoryClassModels"], links, "a link that is left over would make the next run take the wrong one");

        // From few to many: what only the user knows stays, the rest is split.
        db.resort(&plan_of(&db, "simple", &cfg), &counted(), &mut cfg).unwrap();
        resort(&db, &mut cfg);
        assert_eq!(["Code", "WINWORD", "nobody knows", "steam"].map(|n| app_at(&db, n)), [DEV, OFFICE, "Work", "Games"]);
    });
}

/// Taken out of a category of Tai by hand: only listed. When the user wants it all the same and takes that back, Tai
/// still knows.
#[test]
fn taken_out_by_hand() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        three(&db);
        let mut cfg = Config::default();
        resort(&db, &mut cfg);
        let steam = db.app_by_name("steam").unwrap().unwrap().id;
        db.set_app_category(&[steam], 0).unwrap();
        let before = dump(&db);
        let p = plan_of(&db, "", &cfg);
        let i = line(&p, APP, "steam");
        assert!(!p.lines[i].sure && !resolve(&p, &counted()).changes());
        let done = db.resort(&p, &Changes { lines: [(i, to("game"))].into(), ..counted() }, &mut cfg).unwrap();
        assert_eq!(at(&db, APP, steam), "Games");
        undo(&db, done.batch, &mut cfg);
        assert_eq!(dump(&db)["SortNoneModels"], before["SortNoneModels"]);
        assert_eq!(at(&db, APP, steam), "");
    });
}

/// The page sends the positions as the names of a JSON object.
#[test]
fn changes_of_the_page() {
    let text = r#"{"groups":{"2":{"key":"dev","category":0}},"lines":{"10":{"key":"","category":7}},"owned":{},"countSites":true}"#;
    let want = Changes { groups: [(2, to("dev"))].into(), lines: [(10, stay(7))].into(), ..counted() };
    assert_eq!(serde_json::from_str::<Changes>(text).unwrap(), want);
    assert_eq!(serde_json::from_value::<Changes>(serde_json::from_str(text).unwrap()).unwrap(), want);
}

/// A website the user leaves where it is does not count anywhere else either.
#[test]
fn left_alone() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let mine = web_cat(&db, "Mine", "#abcdef", &["github.com"]);
        let git = site(&db, "github.com");
        let mut cfg = Config::default();
        let p = plan_of(&db, "", &cfg);
        for ch in [
            Changes { lines: [(line(&p, SITE, "github.com"), stay(mine))].into(), ..counted() },
            Changes { groups: [(group(&p, "Mine"), stay(mine))].into(), ..counted() },
        ] {
            assert!(!resolve(&p, &ch).changes());
        }
        resort(&db, &mut cfg);
        assert_eq!((at(&db, SITE, git), at(&db, SHARE, git)), (DEV.to_string(), DEV.to_string()));
    });
}

#[test]
fn a_copy_is_made_first() {
    english(|| {
        let dir = tempfile::tempdir().unwrap();
        let root: &Path = dir.path();
        let db = Db::open(&root.join("Data").join("data.db")).unwrap();
        three(&db);
        let mut cfg = Config::default();
        let copies = || crate::legacy::own_backups(root, "data-before-resort-");
        let p = plan_of(&db, "", &cfg);
        // Changed while the list was open: the user has not seen that.
        let late = cat(&db, "Late", &[]);
        assert!(matches!(resort_with_backup(&db, root, &p, &counted(), &mut cfg), Err(ResortError::Changed)));
        assert_eq!((copies().len(), cfg.clone()), (0, Config::default()));
        db.delete_category(late).unwrap();
        // An item that has another category by now is left out.
        let steam = db.app_by_name("steam").unwrap().unwrap().id;
        db.set_app_category(&[steam], 0).unwrap();
        let done = resort_with_backup(&db, root, &p, &counted(), &mut cfg).unwrap();
        assert_eq!((done.items, done.skipped, at(&db, APP, steam)), (9, 1, String::new()));
        let files = copies();
        assert_eq!(files.len(), 1);
        let old = Connection::open(&files[0].1).unwrap();
        assert_eq!(old.query_row("SELECT group_concat(Name) FROM CategoryModels", [], |r| r.get::<_, String>(0)).unwrap(), "Work,Play,Fun");
        // Nothing to do: no copy.
        let sorted = resort_with_backup(&db, root, &plan_of(&db, "", &cfg), &Changes { lines: Default::default(), ..counted() }, &mut cfg).unwrap();
        assert_eq!((sorted.items, copies().len()), (1, 2), "steam has no category again");
        assert_eq!(resort_with_backup(&db, root, &plan_of(&db, "", &cfg), &counted(), &mut cfg).unwrap(), Resorted::default());
        assert_eq!(copies().len(), 2);
    });
}
