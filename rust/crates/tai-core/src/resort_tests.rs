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
    db.resort_plan(&choice, false, &cfg.reminders, |_| Default::default()).unwrap()
}

/// 换成系统分类.
fn fresh_plan(db: &Db, cfg: &Config) -> ResortPlan {
    db.resort_plan(&Choice::default(), true, &cfg.reminders, |_| Default::default()).unwrap()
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
        assert_eq!(undo(&db, done.batch, &mut cfg), Undone { kind: BatchKind::All, items: 11, kept: 0, later: 0, categories: 3 });
        assert_eq!((dump(&db), cfg), (before, Config::default()));
    });
}

/// The category for the rest is none of the set: what the library knows by now leaves it, the others stay.
#[test]
fn the_category_for_the_rest() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let ids = ["ChromeSetup", "nobody knows", "steam"].map(|n| app(&db, n));
        let goal = crate::sorter::Goal { key: crate::sorter::REST.into(), category: 0 };
        let one = |(id, name): (i64, &str)| crate::sorter::Pick { kind: APP, id, name: name.into(), goal: goal.clone(), class: String::new(), reason: "unknown".into(), by_hand: false };
        let picks: Vec<_> = ids.into_iter().zip(["ChromeSetup", "nobody knows", "steam"]).map(one).collect();
        assert_eq!(db.sort_apply(&Choice::default(), &picks, &[]).unwrap().items, 3);
        let (before, mut cfg) = (content(&db), Config::default());
        let done = resort(&db, &mut cfg);
        assert_eq!(["ChromeSetup", "nobody knows", "steam"].map(|n| app_at(&db, n)), ["Other", "Other", "Games"]);
        undo(&db, done.batch, &mut cfg);
        assert_eq!(content(&db), before);
        // 换成系统分类 starts from nothing: it is made again when something goes into it.
        let p = fresh_plan(&db, &cfg);
        db.resort(&p, &Changes::default(), &mut cfg).unwrap();
        assert_eq!((app_at(&db, "nobody knows"), names(&db, RuleKind::App)), (String::new(), vec!["Games".to_string()]));
        let left = db.sort_plan(&Choice::default(), &crate::filter::Filter::new(&Default::default()), |_| Default::default()).unwrap();
        assert_eq!((left.items.len(), left.items[0].goal.key.as_str(), left.unknown.len()), (1, crate::sorter::REST, 1));
        assert_eq!(db.sort_apply(&Choice::default(), &picks[1..2], &[]).unwrap().categories, 1);
        assert_eq!(app_at(&db, "nobody knows"), "Other");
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

/// 换成系统分类: nothing the user has made is left, and all of it comes back.
#[test]
fn only_the_system_categories() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let [work, ..] = three(&db);
        cat(&db, "Empty", &[]);
        let mine = Category { id: work, name: "Work".into(), color: "#123456".into(), directories: vec![r"D:\work".into()], is_directory_match: true, ..Default::default() };
        db.save_category(&mine, Some(&["steam*".to_string()]), &[]).unwrap();
        let excel = db.app_by_name("EXCEL").unwrap().unwrap().id;
        db.save_window_rule(None, excel, "*budget*", work).unwrap();
        let web = web_cat(&db, "Clips", "#abcdef", &["bilibili.com", "nobody.example.org"]);
        let remind = |id: i64, kind: ReminderKind, target: i64| Reminder { id, kind, target_id: target, minutes: 60, enabled: true, ..Default::default() };
        let mut cfg = Config { reminders: vec![remind(1, ReminderKind::Category, work), remind(2, ReminderKind::SiteCategory, web), remind(3, ReminderKind::App, excel)], ..Default::default() };
        let (before, was) = (dump(&db), cfg.clone());

        let p = fresh_plan(&db, &cfg);
        assert_eq!(dump(&db), before, "a plan writes nothing");
        assert!(p.groups.iter().all(|g| g.goes == (g.look.id != 0) && g.whole.is_empty() && !g.choose));
        let r = resolve(&p, &counted());
        assert_eq!((r.removed.len(), r.renamed.len()), (5, 0));
        let done = db.resort(&p, &counted(), &mut cfg).unwrap();
        assert_eq!((done.removed, done.renamed, done.skipped), (5, 0, 0));
        assert_eq!((done.items, done.unsorted), (r.items, 3), "my tool, odd and nobody.example.org");
        let left = names(&db, RuleKind::App);
        assert!(["Work", "Play", "Fun", "Empty"].iter().all(|n| !left.contains(&n.to_string())), "{left:?}");
        assert_eq!(names(&db, RuleKind::Site), [MEDIA]);
        assert_eq!(["WINWORD", "steam", "Code", "my tool", "odd", "nobody knows"].map(|n| app_at(&db, n)), [OFFICE, "Games", DEV, "", "", ""]);
        assert_eq!(cfg.reminders.iter().map(|r| r.id).collect::<Vec<_>>(), [3]);

        // The rules are out of use, also after a start.
        crate::db::migrate(&db.conn()).unwrap();
        assert_eq!(app_at(&db, "steam"), "Games");
        let new = db.ensure_app("steamnew", r"D:\work\steamnew.exe", "", "").unwrap();
        assert_eq!(new.category_id, 0);
        db.conn().execute("DELETE FROM AppModels WHERE ID=?1", [new.id]).unwrap();
        assert!(db.window_rules().unwrap().is_empty());

        let list = db.sort_batches().unwrap();
        assert_eq!((list.len(), list[0].fresh, list[0].items), (1, true, done.items as i64));
        undo(&db, done.batch, &mut cfg);
        assert_eq!((dump(&db), cfg), (before, was));
    });
}

/// The name of a system category does not save one of the user, what Tai has made stays.
#[test]
fn own_ones_with_a_system_name() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let games = cat(&db, "Games", &["steam", "home made"]);
        cat(&db, "Chat", &["Telegram"]);
        let (before, mut cfg) = (dump(&db), Config::default());
        let p = fresh_plan(&db, &cfg);
        assert!(p.groups.iter().all(|g| g.goes == (g.look.id != 0)));
        assert!(p.targets.iter().all(|t| t.app.id == 0 && t.site.id == 0));
        let done = db.resort(&p, &counted(), &mut cfg).unwrap();
        assert_eq!((done.removed, done.made), (2, 2));
        assert_eq!(["steam", "home made"].map(|n| app_at(&db, n)), ["Games", ""]);
        let new = db.app_by_name("steam").unwrap().unwrap().category_id;
        assert_ne!(new, games);

        // Again: nothing is left to do.
        let (once, p) = (dump(&db), fresh_plan(&db, &cfg));
        assert!(p.groups.iter().all(|g| !g.goes));
        let r = resolve(&p, &counted());
        assert_eq!((r.items, r.removed.len(), r.made.len()), (0, 0, 0));
        assert_eq!(db.resort(&p, &counted(), &mut cfg).unwrap().batch, 0);
        assert_eq!(dump(&db), once);
        undo(&db, done.batch, &mut cfg);
        assert_eq!(dump(&db), before);
    });
}

/// What has no category since then can be sorted again, and is no choice of the user.
#[test]
fn sorted_after_the_system_categories() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        three(&db);
        let (before, mut cfg) = (dump(&db), Config::default());
        let done = db.resort(&fresh_plan(&db, &cfg), &counted(), &mut cfg).unwrap();
        let all = crate::filter::Filter::new(&Default::default());
        let q = db.sort_questions(&Choice::default(), &[], &all, |_| Default::default()).unwrap();
        let mut asked: Vec<&str> = q.items.iter().map(|i| i.name.as_str()).collect();
        asked.sort();
        assert_eq!(asked, ["infuse", "my tool", "nobody knows", "odd"]);
        let odd = db.app_by_name("odd").unwrap().unwrap().id;
        // What has an answer is not asked again.
        let rest = db.sort_questions(&Choice::default(), &[(APP, odd)], &all, |_| Default::default()).unwrap();
        assert_eq!(rest.items.len(), 3);
        assert!(rest.items.iter().all(|i| i.id != odd || i.kind != APP));
        let pick = crate::sorter::Pick { kind: APP, id: odd, name: "odd".into(), goal: to("dev"), class: String::new(), reason: "ai:88".into(), by_hand: false };
        let sorted = db.sort_apply(&Choice::default(), &[pick], &[]).unwrap();
        assert_eq!((sorted.items, app_at(&db, "odd")), (1, DEV.to_string()));
        assert_eq!(db.sorted_by(APP, odd).unwrap().unwrap().reason, "ai:88");
        // Either run can go first.
        assert_eq!(undo(&db, sorted.batch, &mut cfg).items, 1);
        assert_eq!(app_at(&db, "odd"), "");
        undo(&db, done.batch, &mut cfg);
        assert_eq!(dump(&db), before);
        let done = db.resort(&fresh_plan(&db, &cfg), &counted(), &mut cfg).unwrap();
        let pick = crate::sorter::Pick { kind: APP, id: odd, name: "odd".into(), goal: to("dev"), class: String::new(), reason: "ai:88".into(), by_hand: false };
        db.sort_apply(&Choice::default(), &[pick], &[]).unwrap();
        let back = undo(&db, done.batch, &mut cfg);
        assert_eq!((back.items, back.kept, back.later), (done.items as i64 - 1, 0, 1), "the user has changed nothing");
        assert_eq!(app_at(&db, "odd"), DEV, "what was sorted since then stays");
        assert_eq!(app_at(&db, "my tool"), "Work");
    });
}

/// Only what Tai has turned into a system category is one, also when an ordinary run has linked one of the user.
#[test]
fn turned_or_only_the_same_name() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let games = cat(&db, "Games", &["steam", "cs2", "dota2"]);
        let work = cat(&db, "Work", &["WINWORD", "EXCEL", "POWERPNT"]);
        let mut cfg = Config::default();
        resort(&db, &mut cfg);
        assert_eq!(names(&db, RuleKind::App), ["Games", OFFICE]);
        let goes = |cfg: &Config| {
            let p = fresh_plan(&db, cfg);
            [games, work].map(|id| p.groups.iter().any(|g| g.goes && g.look.id == id))
        };
        assert_eq!(goes(&cfg), [true, false]);
        // Still known when that run cannot be taken back any more, and after a start.
        app(&db, "Code");
        resort(&db, &mut cfg);
        sort_log::tidy(&db.conn()).unwrap();
        assert_eq!(goes(&cfg), [true, false]);
        let (before, was) = (content(&db), cfg.clone());
        let done = db.resort(&fresh_plan(&db, &cfg), &counted(), &mut cfg).unwrap();
        assert_ne!(db.app_by_name("steam").unwrap().unwrap().category_id, games);
        undo(&db, done.batch, &mut cfg);
        assert_eq!((content(&db), cfg.clone()), (before, was));
        assert_eq!(goes(&cfg), [true, false]);
        // With a name of the user it is theirs again.
        let look = db.categories().unwrap().into_iter().find(|c| c.id == work).unwrap();
        db.save_category(&Category { name: "Papers".into(), ..look }, None, &[]).unwrap();
        assert_eq!(goes(&cfg), [true, true]);
    });
}

/// The rules went with their category, and the user has made some of them again: the undo leaves one of each.
#[test]
fn rules_made_again() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let [work, ..] = three(&db);
        let excel = db.app_by_name("EXCEL").unwrap().unwrap().id;
        let mine = Category { id: work, name: "Work".into(), color: "#123456".into(), ..Default::default() };
        db.save_category(&mine, Some(&["zzz*".to_string(), "yyy*".to_string()]), &[]).unwrap();
        db.save_window_rule(None, excel, "*budget*", work).unwrap();
        db.save_window_rule(None, excel, "*tax*", work).unwrap();
        let mut cfg = Config::default();
        let done = db.resort(&fresh_plan(&db, &cfg), &counted(), &mut cfg).unwrap();
        let own = cat(&db, "Own", &[]);
        let look = Category { id: own, name: "Own".into(), color: "#654321".into(), ..Default::default() };
        db.save_category(&look, Some(&["ZZZ*".to_string()]), &[]).unwrap();
        db.save_window_rule(None, excel, "*Budget*", own).unwrap();
        undo(&db, done.batch, &mut cfg);
        let work = db.categories().unwrap().into_iter().find(|c| c.name == "Work").unwrap().id;
        assert_eq!([own, work].map(|id| db.category_rules(RuleKind::App, id).unwrap()), [["ZZZ*"], ["yyy*"]]);
        let titles = db.conn().prepare("SELECT Pattern||' '||CategoryID FROM CategoryRuleModels WHERE Kind='title' ORDER BY Pattern").unwrap()
            .query_map([], |r| r.get::<_, String>(0)).unwrap().map(Result::unwrap).collect::<Vec<_>>();
        assert_eq!(titles, [format!("*Budget* {own}"), format!("*tax* {work}")]);
    });
}

/// Two categories never have one name: not when the user keeps an old one, and not after an undo that leaves a new one.
#[test]
fn no_name_twice() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let games = cat(&db, "Games", &["steam", "home made"]);
        let mut cfg = Config::default();
        let p = fresh_plan(&db, &cfg);
        let ch = Changes { lines: [(line(&p, APP, "home made"), stay(games))].into(), ..Default::default() };
        let done = db.resort(&p, &ch, &mut cfg).unwrap();
        assert_eq!(names(&db, RuleKind::App), ["Games", "Games 2"]);
        assert_eq!(["steam", "home made"].map(|n| app_at(&db, n)), ["Games 2", "Games"]);
        undo(&db, done.batch, &mut cfg);
        assert_eq!(names(&db, RuleKind::App), ["Games"]);

        // Something was sorted into the new one since: it stays with its name.
        let done = db.resort(&fresh_plan(&db, &cfg), &counted(), &mut cfg).unwrap();
        app(&db, "cs2");
        let choice = Choice::default();
        let picks = [crate::sorter::Pick { kind: APP, id: db.app_by_name("cs2").unwrap().unwrap().id, name: "cs2".into(), goal: to("game"), class: String::new(), reason: "ai:88".into(), by_hand: false }];
        db.sort_apply(&choice, &picks, &[]).unwrap();
        undo(&db, done.batch, &mut cfg);
        let mut left = names(&db, RuleKind::App);
        left.sort();
        assert_eq!(left, ["Games", "Games 2"]);
        assert_eq!(["cs2", "steam", "home made"].map(|n| app_at(&db, n)), ["Games", "Games 2", "Games 2"]);
    });
}

/// What has come into an old category since the plan was made is not in it: nothing is deleted then.
#[test]
fn something_new_in_an_old_category() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let [work, play, _] = three(&db);
        let mut cfg = Config::default();
        let refused = |change: &dyn Fn(&mut Config)| {
            let (p, mut cfg) = (fresh_plan(&db, &cfg), cfg.clone());
            change(&mut cfg);
            let before = dump(&db);
            assert!(matches!(db.resort(&p, &counted(), &mut cfg), Err(ResortError::Changed)));
            assert_eq!(dump(&db), before);
        };
        refused(&|_| db.set_app_category(&[app(&db, "new one")], work).unwrap());
        refused(&|_| db.set_app_category(&[db.app_by_name("odd").unwrap().unwrap().id], play).unwrap());
        refused(&|_| {
            let mine = Category { id: play, name: "Play".into(), color: "#123456".into(), ..Default::default() };
            db.save_category(&mine, Some(&["zzz*".to_string()]), &[]).unwrap();
        });
        refused(&|cfg| cfg.reminders.push(limit(1, play, 60, true)));
        assert!(db.resort(&fresh_plan(&db, &cfg), &counted(), &mut cfg).is_ok());
    });
}

/// A program without a category since the run becomes part of another one: the undo still knows where it was.
#[test]
fn merged_without_a_category() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        three(&db);
        let mut cfg = Config::default();
        let done = db.resort(&fresh_plan(&db, &cfg), &counted(), &mut cfg).unwrap();
        let id = |n: &str| db.app_by_name(n).unwrap().unwrap().id;
        let (new, old) = (app(&db, "my new tool"), id("my tool"));
        db.merge_apps(old, new).unwrap();
        // Both were in one before now: that of the target counts.
        db.merge_apps(id("odd"), new).unwrap();
        assert_eq!(app_at(&db, "my new tool"), "");
        undo(&db, done.batch, &mut cfg);
        assert_eq!(app_at(&db, "my new tool"), "Work");
    });
}

/// Websites that count in an app category by hand: that goes too, and comes back.
#[test]
fn websites_counted_in_a_category_that_goes() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let work = cat(&db, "Work", &["WINWORD"]);
        let [known, nobody] = ["bilibili.com", "nobody.example.org"].map(|d| site(&db, d));
        db.set_app_category_members(&[], &[known, nobody], work).unwrap();
        let (before, mut cfg) = (dump(&db), Config::default());
        let done = db.resort(&fresh_plan(&db, &cfg), &Changes::default(), &mut cfg).unwrap();
        assert_eq!((done.items, done.unsorted, done.skipped, done.removed), (3, 1, 0, 1));
        assert_eq!([SITE, SHARE].map(|k| at(&db, k, known)), [MEDIA, MEDIA]);
        assert_eq!([SITE, SHARE].map(|k| at(&db, k, nobody)), ["", ""]);
        undo(&db, done.batch, &mut cfg);
        assert_eq!(dump(&db), before);

        // One that got a category here is sorted, also when the library does not know what it counted for.
        let media = {
            let other = site(&db, "youtube.com");
            db.sort_apply(&Choice::default(), &[crate::sorter::Pick { kind: SITE, id: other, name: "youtube.com".into(), goal: to("media"), class: String::new(), reason: "ai:88".into(), by_hand: false }], &[]).unwrap();
            looks(&db.conn(), RuleKind::Site).unwrap().into_iter().find(|l| l.name == MEDIA).unwrap()
        };
        let look = WebCategory { id: media.id, name: media.name, color: media.color, icon_file: media.icon_file };
        db.save_web_category(&look, Some(&["nobody.*".to_string()]), &[]).unwrap();
        let done = db.resort(&fresh_plan(&db, &cfg), &Changes::default(), &mut cfg).unwrap();
        assert_eq!([SITE, SHARE].map(|k| at(&db, k, nobody)), [MEDIA, ""]);
        assert_eq!((done.items, done.unsorted), (3, 0));
    });
}

/// A rule in a category that stays counts for what was in one that goes, also when one of that category came first.
#[test]
fn rules_of_a_category_that_stays() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        app(&db, "Code");
        let pick = crate::sorter::Pick { kind: APP, id: app(&db, "Code"), name: "Code".into(), goal: to("dev"), class: "dev.code".into(), reason: "name".into(), by_hand: false };
        db.sort_apply(&Choice::default(), &[pick], &[]).unwrap();
        let dev = db.categories().unwrap().into_iter().find(|c| c.name == DEV).unwrap();
        db.save_category(&dev, Some(&["acme*".to_string(), "steam*".to_string()]), &[]).unwrap();
        let work = cat(&db, "Work", &["acmetool", "steam", "my tool"]);
        let mine = Category { id: work, name: "Work".into(), color: "#123456".into(), ..Default::default() };
        db.save_category(&mine, Some(&["acmetool".to_string()]), &[]).unwrap();
        assert_eq!(["acmetool", "steam"].map(|n| app_at(&db, n)), ["Work", "Work"]);

        let (before, mut cfg) = (dump(&db), Config::default());
        let done = db.resort(&fresh_plan(&db, &cfg), &counted(), &mut cfg).unwrap();
        assert_eq!(["Code", "acmetool", "steam", "my tool"].map(|n| app_at(&db, n)), [DEV, DEV, DEV, ""]);
        assert_eq!((done.items, done.unsorted, done.removed), (3, 1, 1));
        assert_eq!(db.category_rules(RuleKind::App, dev.id).unwrap(), ["acme*", "steam*"]);
        undo(&db, done.batch, &mut cfg);
        assert_eq!(dump(&db), before);
    });
}

/// The rules of a run that cannot be taken back any more are deleted.
#[test]
fn parked_rules_go() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let [work, ..] = three(&db);
        let mine = Category { id: work, name: "Work".into(), color: "#123456".into(), ..Default::default() };
        db.save_category(&mine, Some(&["zzz*".to_string()]), &[]).unwrap();
        let mut cfg = Config::default();
        let count = |db: &Db| db.conn().query_row("SELECT COUNT(*) FROM CategoryRuleModels", [], |r| r.get::<_, i64>(0)).unwrap();
        db.resort(&fresh_plan(&db, &cfg), &counted(), &mut cfg).unwrap();
        assert_eq!(count(&db), 1);
        app(&db, "devenv");
        resort(&db, &mut cfg);
        assert_eq!(count(&db), 0);
    });
}
