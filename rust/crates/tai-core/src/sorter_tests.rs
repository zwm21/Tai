//! Tests of `sorter.rs`: 整理未分类 and the switch for new apps and websites, with the real library.

use std::collections::BTreeMap;

use super::*;
use crate::db::parse_dt;
use crate::i18n::with_lang;
use crate::models::{Category, WebCategory};
use crate::config::Config;

const AT: &str = "2026-12-01 10:00:00";
const APP: ItemKind = ItemKind::App;
const SITE: ItemKind = ItemKind::Site;
const SHARE: ItemKind = ItemKind::Share;

fn app(db: &Db, name: &str) -> i64 {
    db.ensure_app(name, "", "", "").unwrap().id
}

/// As the tracker does it for a program it has not seen before.
fn new_app(db: &Db, name: &str) -> i64 {
    let id = app(db, name);
    db.sort_new_app(id, "", "");
    db.record_app_duration(name, 60, parse_dt(AT).unwrap()).unwrap();
    id
}

fn site(db: &Db, domain: &str) -> i64 {
    db.record_web_duration(&format!("https://{domain}/"), "", 60, parse_dt(AT).unwrap()).unwrap();
    db.site_id_by_domain(domain).unwrap().unwrap()
}

fn cat(db: &Db, name: &str) -> i64 {
    db.create_category(&Category { name: name.into(), color: "#123456".into(), ..Default::default() }).unwrap()
}

fn web_cat(db: &Db, name: &str, color: &str) -> i64 {
    db.create_web_category(&WebCategory { name: name.into(), color: color.into(), ..Default::default() }).unwrap()
}

/// The name of the category, "" = none.
fn at(db: &Db, kind: ItemKind, item: i64) -> String {
    let id = sort_log::current(&db.conn(), kind, item).unwrap().unwrap().1;
    looks(&db.conn(), kind.categories()).unwrap().into_iter().find(|l| l.id == id).map(|l| l.name).unwrap_or_default()
}

/// Locks the database: not `looks(&db.conn(), …)` twice in one statement.
fn all(db: &Db, kind: RuleKind) -> Vec<Look> {
    looks(&db.conn(), kind).unwrap()
}

fn names(db: &Db, kind: RuleKind) -> Vec<String> {
    all(db, kind).into_iter().map(|l| l.name).collect()
}

fn nothing_ignored() -> Filter {
    Filter::new(&Default::default())
}

fn plan(db: &Db, choice: &Choice) -> SortPlan {
    db.sort_plan(choice, &nothing_ignored(), |_| Default::default()).unwrap()
}

fn pick(i: &PlanItem) -> Pick {
    Pick { kind: i.kind, id: i.id, name: i.about.clone(), goal: i.goal.clone(), class: i.class.clone(), reason: i.reason.clone(), by_hand: false }
}

/// 整理未分类 with everything that is ticked at first.
fn sort_sure(db: &Db, choice: &Choice) -> Sorted {
    let picks: Vec<Pick> = plan(db, choice).items.iter().filter(|i| i.sure).map(pick).collect();
    db.sort_apply(choice, &picks, &[]).unwrap()
}

fn undo(db: &Db, batch: i64) -> sort_log::Undone {
    db.undo_sort(batch, &mut Config::default()).unwrap()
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

/// Rows in the tables of `sort_log.rs`.
fn log_rows(db: &Db) -> usize {
    let mine = ["SortBatchModels", "SortItemModels", "SortNoneModels", "SortCategoryModels", "SortUndoModels", "CategoryClassModels"];
    dump(db).iter().filter(|(t, _)| mine.contains(&t.as_str())).map(|(_, r)| r.len()).sum()
}

fn on(db: &Db) {
    db.set_sorter(Some(Choice::default()));
}

fn english(f: impl FnOnce()) {
    with_lang("en", f)
}

#[test]
fn a_list_is_made_and_applied() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let [word, code, steam, infuse] = ["WINWORD", "Code", "steam", "infuse"].map(|n| app(&db, n));
        for n in ["javaw", "ChromeSetup"] {
            app(&db, n);
        }
        let [bili, git, below] = ["www.bilibili.com", "github.com", "something.bilibili.com"].map(|d| site(&db, d));
        for d in ["localhost:3000", "qzxv.org"] {
            site(&db, d);
        }
        let before = dump(&db);
        let p = plan(&db, &Choice::default());
        assert_eq!(dump(&db), before, "a plan writes nothing");
        let mut got: Vec<(&str, bool, &str)> = p.items.iter().map(|i| (i.about.as_str(), i.sure, i.goal.key.as_str())).collect();
        got.sort();
        let want = [
            ("ChromeSetup", true, "rest"),
            ("Code", true, "dev"),
            ("WINWORD", true, "office"),
            ("github.com", true, "dev"),
            ("infuse", false, "media"),
            ("localhost:3000", true, "dev"),
            ("something.bilibili.com", false, "media"),
            ("steam", true, "game"),
            ("www.bilibili.com", true, "media"),
        ];
        assert_eq!(got, want);
        assert_eq!((p.unknown_apps, p.unknown_sites), (1, 1), "an installer is no riddle");
        let mut hints: Vec<(ItemKind, i64, String)> = db.sort_hints(&Choice::default()).unwrap().into_iter().map(|h| (h.kind, h.id, h.category)).collect();
        hints.retain(|h| [(APP, infuse), (SITE, git)].contains(&(h.0, h.1)));
        hints.sort_by_key(|h| h.1);
        hints.sort_by_key(|h| h.0 != APP);
        assert_eq!(hints, [(APP, infuse, "Video, music & books".into()), (SITE, git, "Development & data".into())]);
        let (rest, own) = p.targets.split_last().unwrap();
        assert_eq!(own.len(), Library::load().targets("", &[]).len());
        assert!(own.iter().all(|t| t.app.id == 0 && t.app == t.site && t.app.icon_file.ends_with(").png")), "{own:?}");
        assert_eq!((rest.key.as_str(), rest.app.name.as_str(), rest.app.icon_file.as_str(), &rest.app), (REST, "Other", "", &rest.site));

        let done = sort_sure(&db, &Choice::default());
        assert_eq!((done.items, done.skipped, done.categories), (7, 0, 6));
        assert_eq!([word, code, steam, infuse].map(|a| at(&db, APP, a)), ["Office & business", "Development & data", "Games", ""]);
        assert_eq!([bili, git, below].map(|s| at(&db, SITE, s)), ["Video, music & books", "Development & data", ""]);
        assert_eq!([bili, git].map(|s| at(&db, SHARE, s)), ["", ""], "the time of websites stays where it was");
        // Only the halves that are needed.
        assert_eq!(names(&db, RuleKind::App).len(), 4);
        assert_eq!(names(&db, RuleKind::Site).len(), 2);
        assert_eq!(db.sorted_by(APP, word).unwrap(), Some(SortedBy { reason: "name".into(), by_hand: false }));
        assert_eq!(db.sorted_by(SITE, bili).unwrap().unwrap().reason, "domain:bilibili.com");
        assert_eq!(db.sorted_by(APP, infuse).unwrap(), None);

        assert_eq!(undo(&db, done.batch).items, 7);
        assert_eq!(dump(&db), before);
    });
}

/// Installers, and what nobody finds a category for.
#[test]
fn the_category_for_the_rest() {
    assert!(!Library::load().has_class(REST) && target_of(&Library::load().targets("", &[]), REST).is_none());
    let rest = || Goal { key: REST.into(), category: 0 };
    let ask = |db: &Db| db.sort_questions(&Choice::default(), &[], &nothing_ignored(), |_| Default::default()).unwrap();
    let odd = |id: i64| Pick { kind: APP, id, name: "odd one".into(), goal: rest(), class: String::new(), reason: "unknown".into(), by_hand: false };
    let picture = |file: &str| Idea { key: REST.into(), icon_file: file.into(), ..Default::default() };
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let [setup, a, _] = ["ChromeSetup", "odd one", "infuse"].map(|n| app(&db, n));
        site(&db, "chrome-something.com");
        let before = dump(&db);
        // It is no riddle, no choice for a model, and nothing the library knows.
        let q = ask(&db);
        let mut asked: Vec<(&str, Option<&str>)> = q.items.iter().map(|i| (i.name.as_str(), i.guess.as_ref().map(|g| g.key.as_str()))).collect();
        asked.sort();
        assert_eq!(asked, [("chrome-something.com", None), ("infuse", Some("media")), ("odd one", None)]);
        assert_eq!(q.rest, rest());
        assert!(!q.apps.iter().chain(&q.sites).any(|p| p.goal.key == REST || p.name == "Other"));
        assert!(!db.sort_hints(&Choice::default()).unwrap().iter().any(|h| h.id == setup && h.kind == APP));
        // Nor one to think of.
        for name in ["Other", "others", "其他", " 其它"] {
            assert_eq!(db.dress_ideas(&Choice::default(), &[], vec![Idea { name: name.into(), ..Default::default() }]).unwrap(), [], "{name}");
        }
        let done = db.sort_apply(&Choice::default(), &[pick(&plan(&db, &Choice::default()).items.into_iter().find(|i| i.id == setup).unwrap()), odd(a)], &[picture("AppIcons\\box.png")]).unwrap();
        assert_eq!((done.items, done.categories, at(&db, APP, setup), at(&db, APP, a)), (2, 1, "Other".into(), "Other".into()));
        assert_eq!((db.sorted_by(APP, setup).unwrap().unwrap().reason, db.sorted_by(APP, a).unwrap().unwrap().reason), ("installer".into(), "unknown".into()));
        let look = all(&db, RuleKind::App).remove(0);
        assert_eq!((look.icon_file.as_str(), look.color.as_str(), all(&db, RuleKind::Site)), ("AppIcons\\box.png", "#a98467", Vec::new()));
        // It is found again, whatever it is called by now, and its other half looks the same.
        db.conn().execute("UPDATE CategoryModels SET Name='Misc'", []).unwrap();
        let target = plan(&db, &Choice::default()).targets.pop().unwrap();
        assert_eq!((target.app.id, target.site.id, target.site.name.as_str(), &target.site.icon_file), (look.id, 0, "Misc", &look.icon_file));
        assert!(!ask(&db).apps.iter().any(|p| p.name == "Misc"));
        // New ones do not go there by themselves.
        on(&db);
        assert_eq!(at(&db, APP, new_app(&db, "FirefoxSetup")), "");
        db.set_sorter(None);
        db.conn().execute_batch("UPDATE CategoryModels SET Name='Other'; DELETE FROM HoursLogModels; DELETE FROM DailyLogModels; DELETE FROM AppModels WHERE Name='FirefoxSetup'").unwrap();
        undo(&db, done.batch);
        assert_eq!((names(&db, RuleKind::App), log_rows(&db)), (Vec::new(), 0));
        assert_eq!(dump(&db)["AppModels"], before["AppModels"]);
    });
    // One of the user is taken, by any of its names.
    for (lang, name) in [("en", "others"), ("en", "其它"), ("zh-CN", "Other"), ("zh-CN", "其他")] {
        with_lang(lang, || {
            let db = Db::open_in_memory().unwrap();
            let (setup, mine) = (app(&db, "ChromeSetup"), cat(&db, name));
            assert!(!ask(&db).apps.iter().any(|p| p.goal.category == mine));
            assert_eq!((sort_sure(&db, &Choice::default()).categories, at(&db, APP, setup)), (0, name.to_string()));
            assert_eq!(all(&db, RuleKind::App).len(), 1);
            // Nor is a second one a choice.
            for more in ["Others", "其他", "Mine"] {
                cat(&db, more);
            }
            app(&db, "odd one");
            let own: Vec<String> = ask(&db).apps.into_iter().filter(|p| p.goal.category != 0).map(|p| p.name).collect();
            assert_eq!(own, ["Mine"]);
        });
    }
}

/// What the pages of a website are called says more than its name. Not those of the windows of an app.
#[test]
fn titles_of_pages_are_asked_with() {
    let db = Db::open_in_memory().unwrap();
    let at = parse_dt(AT).unwrap();
    let view = |url: &str, title: &str, secs: i64| db.record_web_duration(&format!("https://qx7zz.com/{url}"), title, secs, at).unwrap();
    for (url, title, secs) in [("a", "Season 5, watch online - Qx films", 50), ("b", "Season 4, watch online - Qx films", 90), ("c", "https://qx7zz.com/c?user=1", 500), ("d", "Login", 400), ("e", "Third", 30)] {
        view(url, title, secs);
    }
    for i in 0..9 {
        view(&format!("p{i}"), &format!("Page {i}"), 20 - i);
    }
    app(&db, "odd one");
    let q = db.sort_questions(&Choice::default(), &[], &nothing_ignored(), |_| Default::default()).unwrap();
    let pages = |name: &str| q.items.iter().find(|i| i.name == name).unwrap().pages.clone();
    assert_eq!(pages("qx7zz.com"), ["https://qx7zz.com/c?user=1", "Login", "Season 4, watch online - Qx films", "Season 5, watch online - Qx films", "Third", "Page 0", "Page 1", "Page 2", "Page 3", "Page 4"], "as they are");
    assert_eq!(pages("odd one"), Vec::<String>::new());
}

#[test]
fn addresses_need_nobody() {
    let targets = Library::load().targets("", &[]);
    let of = |d: &str| propose_local(&targets, d).map(|(f, g)| (g.key, f.reason, f.sure));
    let is = |key: &str, why: &str| Some((key.to_string(), why.to_string(), true));
    for d in ["localhost", "localhost:3000", "app.localhost", "127.0.0.1:81", "192.168.1.5", "20.30.40.50:8080", "[::1]:3000", "nas", "edgerouter", "chromebox:81", "printer.lan", "fritz.box"] {
        assert_eq!(of(d), is("dev", "local"), "{d}");
    }
    for d in ["about:blank", "about", "file:", "chrome-extension:", "edge-extension:", "newtab.edge-something"] {
        let want = if d.contains('.') { None } else { is("web", "browser") };
        assert_eq!(of(d), want, "{d}");
    }
    assert_eq!((of(""), of("example.org"), of("nobody.com:8080")), (None, None, None));
}

/// Neither the list nor the switch touches what has a category, also a website with only one of its two.
#[test]
fn what_has_a_category_stays() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let (mine, games, web) = (cat(&db, "Mine"), cat(&db, " games"), web_cat(&db, "Web", "#abcdef"));
        let [word, steam] = ["WINWORD", "steam"].map(|n| app(&db, n));
        let [bili, git, zhihu] = ["bilibili.com", "github.com", "zhihu.com"].map(|d| site(&db, d));
        db.set_app_category(&[word], mine).unwrap();
        db.set_site_category(&[bili], web).unwrap();
        db.set_app_category_members(&[], &[git], mine).unwrap();
        let (cats, webs) = (all(&db, RuleKind::App), all(&db, RuleKind::Site));

        let every = Choice { count_sites: true, ..Default::default() };
        let about: Vec<String> = plan(&db, &every).items.into_iter().map(|i| i.about).collect();
        assert_eq!(about.len(), 2, "{about:?}");
        // Somebody who sends the others as well changes nothing.
        let goal = |key: &str| Goal { key: key.into(), category: 0 };
        let forced = |kind, id, key: &str| {
            let name = sort_log::current(&db.conn(), kind, id).unwrap().unwrap().0;
            Pick { kind, id, name, goal: goal(key), class: String::new(), reason: "name".into(), by_hand: false }
        };
        let picks = [
            forced(APP, word, "office"),
            forced(SITE, bili, "media"),
            forced(SITE, git, "dev"),
            forced(SHARE, zhihu, "social"),
            forced(APP, steam, "game"),
            forced(SITE, zhihu, "social"),
        ];
        let done = db.sort_apply(&every, &picks, &[]).unwrap();
        assert_eq!((done.items, done.skipped), (2, 4));
        assert_eq!((at(&db, APP, word), at(&db, SITE, bili), at(&db, SHARE, bili)), ("Mine".into(), "Web".into(), "".into()));
        assert_eq!((at(&db, SITE, git), at(&db, SHARE, git)), ("".into(), "Mine".into()));
        // The category with the name of a new one is used as it is.
        assert_eq!(at(&db, APP, steam), " games");
        assert_eq!((at(&db, SITE, zhihu), at(&db, SHARE, zhihu)), ("Social & news".into(), "Social & news".into()));
        let now = all(&db, RuleKind::App);
        assert!(cats.iter().all(|x| now.contains(x)) && now.len() == cats.len() + 1, "{now:?}");
        let now = all(&db, RuleKind::Site);
        assert!(webs.iter().all(|x| now.contains(x)) && now.len() == webs.len() + 1, "{now:?}");
        assert_eq!(undo(&db, done.batch).categories, 2);
        assert_eq!(db.categories().unwrap().iter().map(|c| c.id).collect::<Vec<_>>(), [mine, games]);
    });
}

/// With the switch off Tai writes what it wrote before there was one; and what the switch did goes without a trace.
#[test]
fn switched_off_nothing_is_different() {
    english(|| {
        let use_it = |db: &Db| {
            for n in ["WINWORD", "steam", "infuse", "javaw", "Code"] {
                new_app(db, n);
            }
            for d in ["bilibili.com", "something.bilibili.com", "creator.douyin.com", "nobody.example"] {
                site(db, d);
            }
        };
        let off = Db::open_in_memory().unwrap();
        use_it(&off);
        assert_eq!(log_rows(&off), 0);
        assert!(names(&off, RuleKind::App).is_empty() && names(&off, RuleKind::Site).is_empty());
        assert!(off.all_apps().unwrap().iter().all(|a| a.category_id == 0) && off.all_sites().unwrap().iter().all(|s| s.category_id == 0));
        assert!(!off.take_sorted() && off.sorter.read().is_none());

        let db = Db::open_in_memory().unwrap();
        on(&db);
        use_it(&db);
        assert!(db.take_sorted() && !db.take_sorted());
        let batches = db.sort_batches().unwrap();
        assert_eq!(batches.iter().map(|b| (b.kind, b.items)).collect::<Vec<_>>(), [(BatchKind::Auto, 5)]);
        // Only the category is another one.
        let without = |db: &Db| {
            let c = db.conn();
            let sql = "SELECT group_concat(Name||Description||File||IconFile||TotalTime) FROM AppModels UNION ALL SELECT group_concat(Domain||Title||Duration) FROM WebSiteModels";
            let v: Vec<Option<String>> = c.prepare(sql).unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
            v
        };
        assert_eq!(without(&db), without(&off));
        undo(&db, batches[0].id);
        assert_eq!(dump(&db), dump(&off));
        // Switched off again.
        db.set_sorter(None);
        let id = new_app(&db, "cs2");
        assert_eq!((at(&db, APP, id), log_rows(&db)), (String::new(), 0));
    });
}

#[test]
fn the_switch_sorts_only_what_is_new_and_sure() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let mine = cat(&db, "Mine");
        db.save_category(&Category { id: mine, name: "Mine".into(), ..Default::default() }, Some(&["steam".to_string()]), &[]).unwrap();
        let old = app(&db, "WINWORD");
        let old_site = site(&db, "zhihu.com");
        on(&db);
        // Seen before: a record more does not sort it.
        db.record_app_duration("WINWORD", 60, parse_dt(AT).unwrap()).unwrap();
        site(&db, "zhihu.com");
        assert_eq!((at(&db, APP, old), at(&db, SITE, old_site)), (String::new(), String::new()));
        // The user's rule goes before the library, and is no work of Tai.
        let steam = new_app(&db, "steam");
        assert_eq!((at(&db, APP, steam), db.sorted_by(APP, steam).unwrap()), ("Mine".into(), None));
        let infuse = new_app(&db, "infuse");
        assert_eq!(at(&db, APP, infuse), "", "only a suggestion");
        let game = new_app(&db, "cs2");
        assert_eq!(at(&db, APP, game), "Games");
        // Taken out by hand: it stays out, also of the next list.
        db.set_app_category(&[game], 0).unwrap();
        db.sort_new_app(game, "", "");
        assert_eq!(at(&db, APP, game), "");
        let list: Vec<String> = plan(&db, &Choice::default()).items.into_iter().map(|i| i.about).collect();
        assert_eq!(list, ["zhihu.com", "WINWORD", "infuse"]);
    });
}

/// What the user ignores stays in the list as before, but nobody else is asked about it.
#[test]
fn ignored_ones_are_not_asked_about() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        for n in ["odd one", "secret tool", "infuse"] {
            app(&db, n);
        }
        db.ensure_app("private", "", r"D:\Private\private.exe", "").unwrap();
        for d in ["nobody.example.org", "secret.example.org", "by-pattern.example.org", "old.example.org"] {
            site(&db, d);
        }
        let b = crate::config::Behavior {
            ignore_process_list: vec!["secret tool".into(), r"^D:\\Private\\".into(), "infuse".into()],
            ignore_url_list: vec!["secret.example.org".into(), "^https://by-pattern".into(), r"^http://old\.example\.org/.*".into()],
            ..Default::default()
        };
        let asked = |f: &Filter| {
            let q = db.sort_questions(&Choice::default(), &[], f, |_| Default::default()).unwrap();
            let mut v: Vec<String> = q.items.into_iter().map(|i| i.name).collect();
            v.sort();
            v
        };
        assert_eq!(asked(&nothing_ignored()).len(), 8);
        assert_eq!(asked(&Filter::new(&b)), ["nobody.example.org", "odd one"]);
        let p = db.sort_plan(&Choice::default(), &Filter::new(&b), |_| Default::default()).unwrap();
        assert_eq!((p.items.len() + p.unknown.len(), p.items.iter().chain(&p.unknown).filter(|i| i.ignored).count()), (8, 6));
    });
}

/// The company and the product name can make a short name sure.
#[test]
fn what_the_file_says_counts() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        on(&db);
        let id = db.ensure_app("infuse", "", r"D:\Tools\infuse.exe", "").unwrap().id;
        db.sort_new_app(id, "", "Firecore");
        assert_eq!(at(&db, APP, id), "Video, music & books");
        db.set_sorter(None);
        db.ensure_app("rstudio", "", r"C:\Program Files\RStudio\rstudio.exe", "").unwrap();
        db.ensure_app("Code", "", r"C:\Code.exe", "").unwrap();
        let asked = std::cell::RefCell::new(Vec::new());
        let p = db.sort_plan(&Choice::default(), &nothing_ignored(), |path| {
            asked.borrow_mut().push(path.to_string());
            (String::new(), "Posit Software, PBC".into())
        });
        let items = p.unwrap().items;
        assert!(items.iter().all(|i| i.sure) && items.len() == 2, "{items:?}");
        assert_eq!(asked.into_inner(), [r"C:\Program Files\RStudio\rstudio.exe"], "only files that can make a difference are read");
    });
}

/// Somebody with a few categories: they are used, by name or by what is in them.
#[test]
fn own_categories_are_used_first() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let (work, _games) = (cat(&db, "Work"), cat(&db, "Games"));
        let fun = db.create_category(&Category { name: "Fun".into(), color: "#654321".into(), ..Default::default() }).unwrap();
        let own: Vec<i64> = ["WINWORD", "EXCEL", "POWERPNT", "steam"].iter().map(|n| app(&db, n)).collect();
        db.set_app_category(&own, work).unwrap();
        // Two are not enough.
        db.set_app_category(&["cloudmusic", "PotPlayerMini64"].map(|n| app(&db, n)), fun).unwrap();
        let [obsidian, cs2, bili] = [app(&db, "Obsidian"), app(&db, "cs2"), site(&db, "bilibili.com")];
        let done = sort_sure(&db, &Choice { count_sites: true, ..Default::default() });
        assert_eq!((at(&db, APP, obsidian), at(&db, APP, cs2)), ("Work".into(), "Games".into()));
        assert_eq!((at(&db, SITE, bili), at(&db, SHARE, bili)), ("Video, music & books".into(), "Video, music & books".into()));
        assert_eq!((done.categories, names(&db, RuleKind::App).len()), (2, 4));
        undo(&db, done.batch);
        // With a third one it is clear what the category is for. Its other half gets its name and colour.
        let cloud = site(&db, "music.163.com");
        db.set_app_category_members(&[], &[cloud], fun).unwrap();
        let done = sort_sure(&db, &Choice { count_sites: true, ..Default::default() });
        assert_eq!((at(&db, SITE, bili), at(&db, SHARE, bili), done.categories), ("Fun".into(), "Fun".into(), 1));
        assert_eq!(db.web_categories().unwrap()[0].color, "#654321");
        // What Tai has put somewhere teaches nothing.
        undo(&db, done.batch);
        db.set_app_category_members(&[], &[cloud], 0).unwrap();
        sort_sure(&db, &Choice::default());
        let c = db.conn();
        let lib = Library::load();
        let found = learned(&c, &lib, &lib.targets("", &[]), RuleKind::App, &HashSet::new()).unwrap();
        assert_eq!(found, [("office".to_string(), work)]);
    });
}

/// "Chat" is what the other set calls the category for the same things.
#[test]
fn a_name_of_another_set_counts() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        cat(&db, "chat");
        web_cat(&db, "Learning", "#abcdef");
        let [chat, wiki] = [app(&db, "WeChat"), site(&db, "en.wikipedia.org")];
        assert_eq!(sort_sure(&db, &Choice::default()).categories, 0);
        assert_eq!((at(&db, APP, chat), at(&db, SITE, wiki)), ("chat".into(), "Learning".into()));
    });
}

/// "Work" of the simple set joins development, office and more. A category of the user that is for one of them does not
/// get the others.
#[test]
fn a_set_that_joins_several_kinds() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let simple = Choice { set: "simple".into(), ..Default::default() };
        let coding = cat(&db, "Coding");
        db.set_app_category(&["Code", "devenv", "idea64"].map(|n| app(&db, n)), coding).unwrap();
        let [word, pycharm, git] = [app(&db, "WINWORD"), app(&db, "pycharm64"), site(&db, "github.com")];
        assert_eq!(sort_sure(&db, &simple).categories, 2);
        assert_eq!([at(&db, APP, word), at(&db, APP, pycharm), at(&db, SITE, git)], ["Work", "Coding", "Coding"]);
        // The second run and the switch know it too.
        let clion = app(&db, "clion64");
        assert_eq!((sort_sure(&db, &simple).categories, at(&db, APP, clion)), (0, "Coding".into()));
        db.set_sorter(Some(simple.clone()));
        let [excel, rider, docs] = [new_app(&db, "EXCEL"), new_app(&db, "rider64"), site(&db, "stackoverflow.com")];
        assert_eq!([at(&db, APP, excel), at(&db, APP, rider), at(&db, SITE, docs)], ["Work", "Coding", "Coding"]);
        // Also after the half that Tai has made got another name.
        let web = db.web_categories().unwrap().remove(0);
        db.save_web_category(&WebCategory { name: "Dev sites".into(), ..web }, None, &[]).unwrap();
        let crates = site(&db, "crates.io");
        assert_eq!((at(&db, SITE, crates), names(&db, RuleKind::Site).len()), ("Dev sites".into(), 1));

        // One with both kinds in it gets all of them.
        let db = Db::open_in_memory().unwrap();
        db.set_app_category(&["Code", "devenv", "WINWORD", "EXCEL"].map(|n| app(&db, n)), cat(&db, "Office hours")).unwrap();
        let figma = app(&db, "Figma");
        assert_eq!((sort_sure(&db, &simple).categories, at(&db, APP, figma)), (0, "Office hours".into()));

        // What Tai has made for the other set does not count: the user wants fewer categories now.
        let db = Db::open_in_memory().unwrap();
        app(&db, "Code");
        sort_sure(&db, &Choice::default());
        let pycharm = app(&db, "pycharm64");
        sort_sure(&db, &simple);
        assert_eq!(at(&db, APP, pycharm), "Work");
    });
}

#[test]
fn sixty_categories_and_one_new_program() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        for i in 0..60 {
            let id = app(&db, &format!("own program {i}"));
            db.set_app_category(&[id], cat(&db, &format!("own {i}"))).unwrap();
        }
        let cs2 = app(&db, "cs2");
        assert_eq!(sort_sure(&db, &Choice::default()).categories, 1);
        assert_eq!((at(&db, APP, cs2), names(&db, RuleKind::App).len(), names(&db, RuleKind::Site).len()), ("Games".into(), 61, 0));
    });
}

/// Website categories need a colour of their own; the two halves of a new one look the same.
#[test]
fn a_new_category_gets_a_free_look() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let lib = Library::load();
        let media = lib.targets("", &[]).into_iter().find(|t| t.key == "media").unwrap();
        db.create_web_category(&WebCategory { name: "taken".into(), color: media.color.to_uppercase(), icon_file: emoji_file(media.icon), ..Default::default() }).unwrap();
        site(&db, "bilibili.com");
        sort_sure(&db, &Choice { count_sites: true, ..Default::default() });
        let (a, w) = (all(&db, RuleKind::App), all(&db, RuleKind::Site));
        assert_eq!((&a[0].name, &a[0].color, &a[0].icon_file), (&w[1].name, &w[1].color, &w[1].icon_file));
        assert!(!w[1].color.eq_ignore_ascii_case(media.color) && w[1].icon_file != emoji_file(media.icon), "{w:?}");
        // More categories than colours.
        let used: HashSet<String> = COLORS.iter().map(|c| c.to_string()).collect();
        let more = free_color(&used, COLORS[0]);
        assert!(more.len() == 7 && !used.contains(&more), "{more}");
    });
}

/// The second run knows the categories of the first, whatever they are called by now. One the user has deleted comes back
/// only when they ask for it.
#[test]
fn a_second_run_and_deleted_categories() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        app(&db, "cs2");
        sort_sure(&db, &Choice::default());
        let games = db.categories().unwrap().remove(0);
        db.save_category(&Category { name: "Play".into(), ..games.clone() }, None, &[]).unwrap();
        let steam = app(&db, "steam");
        let second = sort_sure(&db, &Choice::default());
        assert_eq!((at(&db, APP, steam), second.categories), ("Play".into(), 0));
        db.delete_category(games.id).unwrap();
        on(&db);
        let dota = new_app(&db, "dota2");
        assert_eq!((at(&db, APP, dota), names(&db, RuleKind::App).len()), (String::new(), 0));
        assert!(sort_sure(&db, &Choice::default()).items >= 2);
        assert_eq!(at(&db, APP, dota), "Games");
        // A set with other categories next to it.
        let bank = app(&db, "WINWORD");
        let money = site(&db, "eastmoney.com");
        let simple = Choice { set: "simple".into(), own: vec!["finance.market".into()], count_sites: false };
        undo(&db, db.sort_batches().unwrap().iter().find(|b| b.kind == BatchKind::Auto).unwrap().id);
        sort_sure(&db, &simple);
        assert_eq!((at(&db, APP, bank), at(&db, SITE, money)), ("Work".into(), "Markets & trading".into()));
    });
}

/// What the library says about a main domain does not hold for all below it; what the user has chosen for one is
/// followed by those of the same kind.
#[test]
fn sub_domains() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        on(&db);
        let [main, creator, below] = ["douyin.com", "creator.douyin.com", "something.douyin.com"].map(|d| site(&db, d));
        assert_eq!([main, creator, below].map(|s| at(&db, SITE, s)), ["Video, music & books", "Office & business", ""]);

        let db = Db::open_in_memory().unwrap();
        let mine = web_cat(&db, "Mine", "#abcdef");
        let bili = site(&db, "bilibili.com");
        db.set_site_category(&[bili], mine).unwrap();
        on(&db);
        let [www, manga, member, other] = ["www.bilibili.com", "manga.bilibili.com", "member.bilibili.com", "something.bilibili.com"].map(|d| site(&db, d));
        assert_eq!([www, manga, member, other].map(|s| at(&db, SITE, s)), ["Mine", "Mine", "Office & business", ""]);
        assert_eq!(db.sorted_by(SITE, www).unwrap().unwrap().reason, "follow:bilibili.com");
        let p = plan(&db, &Choice::default());
        assert_eq!(p.items.iter().map(|i| (i.about.as_str(), i.sure, i.goal.category)).collect::<Vec<_>>(), [("something.bilibili.com", false, mine)]);

        // 本机地址（127.0.0.1:*、localhost:*）以及已归类私有父域名下的新子域名（core.caporia.ai -> ops.core.caporia.ai）
        // 在首次访问时应自动完成归类；多租户公共托管后缀（foo.github.io、bar.pages.dev）不应跨租户继承。
        let db = Db::open_in_memory().unwrap();
        let ai_web = web_cat(&db, "AI", "#112233");
        let parent = site(&db, "core.caporia.ai");
        db.set_site_category(&[parent], ai_web).unwrap();
        on(&db);
        let [local_ip, local_host, sub, gh_page, cf_page] =
            ["127.0.0.1:3773", "localhost:5173", "ops.core.caporia.ai", "stlin256.github.io", "mydouyin.pages.dev"].map(|d| site(&db, d));
        assert_eq!(at(&db, SITE, local_ip), "Development & data");
        assert_eq!(at(&db, SITE, local_host), "Development & data");
        assert_eq!(at(&db, SITE, sub), "AI");
        assert_eq!(db.sorted_by(SITE, sub).unwrap().unwrap().reason, "follow:core.caporia.ai");
        assert_eq!(at(&db, SITE, gh_page), "");
        assert_eq!(at(&db, SITE, cf_page), "");
    });
}

#[test]
fn choices_in_the_list() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let mine = cat(&db, "Mine");
        let [word, steam, gone, late] = ["WINWORD", "steam", "Code", "cs2"].map(|n| app(&db, n));
        let mut picks: Vec<Pick> = plan(&db, &Choice::default()).items.iter().map(pick).collect();
        for p in &mut picks {
            if p.id == word {
                (p.goal, p.by_hand) = (Goal { key: String::new(), category: mine }, true);
            } else if p.id == gone {
                p.goal = Goal { key: String::new(), category: 99 };
            }
        }
        // Sorted while the list was open.
        db.set_app_category(&[late], mine).unwrap();
        let done = db.sort_apply(&Choice::default(), &picks, &[]).unwrap();
        assert_eq!((done.items, done.skipped), (2, 2));
        assert_eq!([word, steam, gone, late].map(|a| at(&db, APP, a)), ["Mine", "Games", "", "Mine"]);
        assert!(db.sorted_by(APP, word).unwrap().unwrap().by_hand);
        assert_eq!(db.sorted_by(APP, late).unwrap(), None);
        // Nothing done: nothing to take back.
        assert_eq!(db.sort_apply(&Choice::default(), &picks[..0], &[]).unwrap(), Sorted::default());
        assert_eq!(undo(&db, done.batch).items, 2);
        assert_eq!([word, steam, gone, late].map(|a| at(&db, APP, a)), ["", "", "", "Mine"]);
        assert_eq!((names(&db, RuleKind::App), log_rows(&db)), (vec!["Mine".to_string()], 0));
        // The id belongs to another app now.
        for p in &mut picks {
            p.name = "other".into();
        }
        assert_eq!(db.sort_apply(&Choice::default(), &picks, &[]).unwrap().items, 0);
    });
}

/// A category a model has thought of is made with the first item, and goes with the undo.
#[test]
fn new_categories_of_a_model() {
    english(|| {
        let db = Db::open_in_memory().unwrap();
        let mine = cat(&db, "Mine");
        let [a, b] = ["odd one", "odd two"].map(|n| app(&db, n));
        site(&db, "nobody.example.org");
        let idea = |name: &str| Idea { name: name.into(), emoji: "x".into(), about: "Measuring".into(), ..Default::default() };
        let dress = |before: &[Idea], names: &[&str]| db.dress_ideas(&Choice::default(), before, names.iter().map(|n| idea(n)).collect()).unwrap();
        let keys = |v: &[Idea]| v.iter().map(|i| i.key.clone()).collect::<Vec<_>>();
        let ideas = dress(&[], &["Laboratory", "Games", "laboratory", "Unused", ""]);
        assert_eq!(keys(&ideas), ["ai:Laboratory", "ai:Unused"]);
        assert!(ideas[0].color != ideas[1].color && all(&db, RuleKind::App).iter().all(|l| l.color != ideas[0].color));
        // Another look-up before these are made.
        let later = dress(&ideas, &["LABORATORY", "Astronomy"]);
        assert_eq!(keys(&later), ["ai:Astronomy"]);
        assert!(ideas.iter().all(|i| i.color != later[0].color));
        // Only apps have it: websites can get it too, and it looks the same, but for a colour that is taken there.
        db.conn().execute("UPDATE CategoryModels SET IconFile='mine.png'", []).unwrap();
        let half = dress(&[], &[" mine"]);
        let look = all(&db, RuleKind::App).remove(0);
        assert_eq!((half[0].key.as_str(), &half[0].color, &half[0].icon_file, half[0].emoji.as_str()), ("ai:Mine", &look.color, &look.icon_file, ""));
        let other = Db::open_in_memory().unwrap();
        cat(&other, "Mine");
        web_cat(&other, "News", "#123456");
        let clash = other.dress_ideas(&Choice::default(), &[], vec![idea("Mine")]).unwrap();
        assert!(clash[0].color != "#123456" && clash[0].emoji == "x", "it has no icon to take over");
        let mut q = db.sort_questions(&Choice::default(), &[], &nothing_ignored(), |_| Default::default()).unwrap();
        q.add(&half);
        let of = |v: &[Place]| v.iter().filter(|p| p.name == "Mine").map(|p| p.goal.clone()).collect::<Vec<_>>();
        assert_eq!((of(&q.apps), of(&q.sites)), (vec![Goal { key: String::new(), category: mine }], vec![Goal { key: "ai:Mine".into(), category: 0 }]));
        let mut q = db.sort_questions(&Choice::default(), &[], &nothing_ignored(), |_| Default::default()).unwrap();
        q.add(&ideas);
        assert_eq!((q.items.len(), q.apps.last().unwrap().name.as_str(), q.sites.last().unwrap().goal.key.as_str()), (3, "Unused", "ai:Unused"));
        let goal = Goal { key: "ai:Laboratory".into(), category: 0 };
        let picks: Vec<Pick> = q.items.iter().filter(|i| i.id != b || i.kind != APP).map(|i| Pick { kind: i.kind, id: i.id, name: i.name.clone(), goal: goal.clone(), class: String::new(), reason: "ai:88".into(), by_hand: false }).collect();
        let done = db.sort_apply(&Choice::default(), &picks, &ideas).unwrap();
        assert_eq!((done.items, done.categories, at(&db, APP, a)), (2, 2, "Laboratory".to_string()));
        assert_eq!((names(&db, RuleKind::App), names(&db, RuleKind::Site)), (vec!["Mine".to_string(), "Laboratory".into()], vec!["Laboratory".to_string()]));
        // Once more: it is there now.
        let more = [Pick { id: b, name: "odd two".into(), ..picks.iter().find(|p| p.kind == APP).unwrap().clone() }];
        let again = db.sort_apply(&Choice::default(), &more, &ideas).unwrap();
        assert_eq!((again.items, again.categories, at(&db, APP, b)), (1, 0, "Laboratory".to_string()));
        undo(&db, again.batch);
        undo(&db, done.batch);
        assert_eq!((names(&db, RuleKind::App), names(&db, RuleKind::Site), log_rows(&db)), (vec!["Mine".to_string()], Vec::new(), 0));
        // A website goes into one that is there, and its time into one that is made for an app after it in the list.
        let pots = web_cat(&db, "Pottery", "#abcdef");
        let idea = dress(&[], &["Pottery"]);
        let site = picks.iter().find(|p| p.kind == SITE).unwrap();
        let app = picks.iter().find(|p| p.kind == APP).unwrap();
        let both = [Pick { goal: Goal { key: String::new(), category: pots }, ..site.clone() }, Pick { goal: Goal { key: "ai:Pottery".into(), category: 0 }, ..app.clone() }];
        let counted = db.sort_apply(&Choice { count_sites: true, ..Default::default() }, &both, &idea).unwrap();
        assert_eq!((counted.items, counted.categories, at(&db, SHARE, site.id)), (2, 1, "Pottery".to_string()));
        undo(&db, counted.batch);
        db.conn().execute("DELETE FROM WebSiteCategoryModels WHERE ID=?1", [pots]).unwrap();
        // Without the ideas nothing knows the key.
        assert_eq!(db.sort_apply(&Choice::default(), &picks, &[]).unwrap().items, 0);
        db.set_app_category(&[a], mine).unwrap();
        assert_eq!(db.category_shares().unwrap(), Vec::new(), "no time at all");
    });
}

/// Rules that were made later put old items somewhere, and go before the library.
#[test]
fn rules_come_first_in_the_list() {
    let db = Db::open_in_memory().unwrap();
    let id = app(&db, "steam");
    let mine = db.save_category(&Category { name: "Mine".into(), ..Default::default() }, Some(&["steam*".to_string()]), &[]).unwrap().id;
    let p = plan(&db, &Choice::default());
    assert_eq!((p.items[0].reason.as_str(), p.items[0].class.as_str(), p.items[0].goal.category), ("rule", "", mine));
    assert_eq!(sort_sure(&db, &Choice::default()).items, 1);
    assert_eq!(at(&db, APP, id), "Mine");
}

/// What was sorted in the background goes back after a restart, whatever happened since.
#[test]
fn the_background_is_taken_back_after_a_restart() {
    english(|| {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.db");
        let (word, steam, code, bili);
        {
            let db = Db::open(&path).unwrap();
            db.set_sorter(Some(Choice { count_sites: true, ..Default::default() }));
            [word, steam, code] = ["WINWORD", "steam", "Code"].map(|n| new_app(&db, n));
            bili = site(&db, "bilibili.com");
        }
        let db = Db::open(&path).unwrap();
        on(&db);
        new_app(&db, "cs2");
        db.set_app_alias(word, "Letters").unwrap();
        db.record_app_duration("WINWORD", 600, parse_dt("2026-12-02 10:00:00").unwrap()).unwrap();
        let mine = cat(&db, "Mine");
        db.set_app_category(&[steam], mine).unwrap();
        db.merge_apps(code, word).unwrap();
        let batches = db.sort_batches().unwrap();
        assert_eq!(batches.iter().map(|b| (b.kind, b.items)).collect::<Vec<_>>(), [(BatchKind::Auto, 3)]);
        let back = undo(&db, batches[0].id);
        assert_eq!((back.items, back.kept), (3, 2));
        let a = db.app_by_id(word).unwrap().unwrap();
        assert_eq!((a.category_id, a.alias.as_str(), a.total_time), (0, "Letters", 720));
        assert_eq!((at(&db, APP, steam), at(&db, SITE, bili), at(&db, SHARE, bili)), ("Mine".into(), "".into(), "".into()));
        assert_eq!((names(&db, RuleKind::App), names(&db, RuleKind::Site)), (vec!["Mine".to_string()], vec![]));
    });
}

/// What the category page and the lists cost with 300,000 page visits, before and after 1,000 websites count in app
/// categories: `cargo test -p tai-core -- --ignored speed_with --nocapture`.
#[test]
#[ignore]
fn speed_with_many_websites() {
    use crate::catalog::Kind;
    use crate::site_share::ShareArgs;
    use chrono::{Datelike, Duration, NaiveDate};
    use rusqlite::params;
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open(&dir.path().join("data.db")).unwrap();
    let last = chrono::Local::now().date_naive();
    let cats: Vec<i64> = (0..10).map(|i| cat(&db, &format!("own {i}"))).collect();
    {
        let mut c = db.conn();
        let tx = c.transaction().unwrap();
        for a in 1..=300 {
            let name = if a == 1 { "chrome".to_string() } else { format!("app{a}") };
            tx.execute("INSERT INTO AppModels (ID, Name, CategoryID) VALUES (?1, ?2, ?3)", params![a, name, cats[a as usize % 10]]).unwrap();
        }
        for s in 1..=1000 {
            tx.execute("INSERT INTO WebSiteModels (ID, Domain) VALUES (?1, 'site'||?1||'.com')", [s]).unwrap();
            tx.execute("INSERT INTO WebUrlModels (ID, Url, Title) VALUES (?1, 'https://site'||?1||'.com/', 'Page '||?1)", [s]).unwrap();
        }
        for d in 0..1000i64 {
            let day = (last - Duration::days(d)).format("%Y-%m-%d").to_string();
            for i in 0..100i64 {
                let (a, hour) = (if i < 14 { 1 } else { (d * 7 + i * 13) % 299 + 2 }, format!("{day} {:02}:00:00", i % 14 + 8));
                tx.execute("INSERT INTO HoursLogModels (DataTime, Time, AppModelID) VALUES (?1,?2,?3)", params![hour, if a == 1 { 2400 } else { 150 }, a]).unwrap();
            }
            for i in 0..300i64 {
                let s = (d * 31 + i * 7) % 1000 + 1;
                tx.execute("INSERT INTO WebBrowseLogModels (LogTime, Duration, UrlId, SiteId) VALUES (?1,?2,?3,?3)", params![format!("{day} {:02}:00:00", i % 14 + 8), 60 + i % 90, s]).unwrap();
            }
        }
        tx.execute_batch("INSERT INTO DailyLogModels (Date, Time, AppModelID) SELECT substr(DataTime,1,10)||' 00:00:00', SUM(Time), AppModelID FROM HoursLogModels GROUP BY 1, 3").unwrap();
        tx.commit().unwrap();
    }
    let ms = |f: &dyn Fn()| {
        let t = std::time::Instant::now();
        f();
        t.elapsed().as_secs_f64() * 1000.0
    };
    let week = last - Duration::days(6);
    let args = ShareArgs {
        start: week,
        end: last,
        prev_start: week - Duration::days(7),
        prev_end: week - Duration::days(1),
        prev_cut_hour: None,
        data_end: last,
        months_end: last,
        hours: None,
    };
    let list = || drop(db.app_catalog_shared(&args, None).unwrap());
    let lines = || drop(db.category_timeline(Kind::App, last, 3600).unwrap());
    let year = || drop(db.category_year(Kind::App, last.year(), last).unwrap());
    let totals = || drop(db.category_totals(week, last).unwrap());
    let visit = |day: NaiveDate| db.record_web_duration("https://site1.com/", "", 60, day.and_hms_opt(9, 0, 0).unwrap()).unwrap();
    let pages: [(&str, &dyn Fn()); 4] = [("list", &list), ("lines", &lines), ("year", &year), ("totals of a week", &totals)];
    let show = |what: &str| {
        for (name, f) in pages {
            // A late record drops what was remembered, one of today does not.
            visit(week);
            let first = ms(f);
            visit(last);
            println!("measured {what}, {name}: {first:.0} ms, after a visit {:.0} ms, again {:.0} ms", ms(f), ms(f));
        }
    };
    println!();
    show("no website in an app category");
    println!("measured the list of proposals: {:.0} ms, hints: {:.0} ms", ms(&|| drop(plan(&db, &Choice::default()))), ms(&|| drop(db.sort_hints(&Choice::default()).unwrap())));
    for (i, cat) in cats.iter().enumerate() {
        let sites: Vec<i64> = (1..=1000).filter(|s| *s as usize % 10 == i).collect();
        db.set_app_category_members(&[], &sites, *cat).unwrap();
    }
    show("1000 websites in app categories");
    println!("measured a new website, switch off: {:.1} ms", ms(&|| _ = site(&db, "new1.example")));
    on(&db);
    println!("measured the first new website, switch on: {:.1} ms", ms(&|| _ = site(&db, "zhihu.com")));
    println!("measured the next one: {:.1} ms, one nobody knows: {:.1} ms", ms(&|| _ = site(&db, "github.com")), ms(&|| _ = site(&db, "new2.example")));
}

#[test]
fn options_have_names_in_the_language_of_the_pages() {
    let en = with_lang("en", options);
    let lib = Library::load();
    let all = lib.singles().len();
    let of = |id: &'static str, name: &'static str, own: usize| (id, name, lib.targets(id, &[]).len() + own, own);
    assert_eq!(en.iter().map(|s| (s.id, s.name, s.count, s.own.len())).collect::<Vec<_>>(), [of("general", "General", all), of("simple", "Simple", 0)]);
    let zh = with_lang("zh-CN", options);
    assert!(zh.iter().zip(&en).all(|(a, b)| a.id == b.id && a.name != b.name));
    // The lists begin with the same, whatever was ticked in an older version.
    let old = crate::config::Sorting { own: vec!["finance.market".into()], ..Default::default() };
    assert_eq!((last_choice(&old).own.len(), old.for_new()), (all, None));
}
