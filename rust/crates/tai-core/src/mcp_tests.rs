//! Tests of `mcp.rs`. Records are written on fixed days of January 2026 into a file, as Tai does it, and asked for over the
//! protocol.

use super::*;
use crate::i18n::with_lang;
use crate::timeutil::with_day_start;
use crate::session::TitleSpan;

fn at(s: &str) -> NaiveDateTime {
    parse_dt(&format!("2026-01-{s}")).unwrap()
}

/// A folder of Tai with records; the switch is on.
fn tai() -> (tempfile::TempDir, Db) {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open(&dir.path().join("Data").join("data.db")).unwrap();
    db.set_timeline(true);
    db.ensure_app("Code", "Visual Studio Code", r"C:\x\Code.exe", "").unwrap();
    db.ensure_app("chrome", "Google Chrome", "", "").unwrap();
    db.ensure_app("CodeHelper", "", "", "").unwrap();
    db.ensure_app("secret", "", "", "").unwrap();
    for (app, secs, t) in [("Code", 600, "05 09:00:00"), ("chrome", 1200, "05 10:00:00"), ("Code", 300, "06 02:00:00"), ("secret", 60, "05 11:00:00")] {
        db.record_app_duration(app, secs, at(t)).unwrap();
    }
    db.record_title_spans(&[TitleSpan { process: "Code".into(), start: at("05 09:00:00"), seconds: 600, title: Some("plan.md".into()) }]).unwrap();
    db.record_web_duration("https://github.com/a", "A page", 400, at("05 10:00:00")).unwrap();
    db.record_web_duration("https://github.com/b", "B page", 500, at("05 10:10:00")).unwrap();
    set(&dir, |c| c.mcp.is_enabled = true);
    (dir, db)
}

fn set(dir: &tempfile::TempDir, f: impl FnOnce(&mut Config)) {
    let p = dir.path().join("Data").join("AppConfig.json");
    let mut c = Config::peek(&p).unwrap();
    f(&mut c);
    c.save(&p).unwrap();
}

fn server(dir: &tempfile::TempDir) -> Server {
    Server { root: dir.path().into(), version: "9.9.9".into(), lang: |_| i18n::resolve("zh-CN", 0), kept: Default::default() }
}

/// The answer to one line. The language of the tests is one for each thread, the process keeps its own.
fn say(s: &Server, m: Value) -> Value {
    s.answer(m.to_string().as_bytes()).expect("an answer")
}

fn ask(s: &Server, tool: &str, arguments: Value) -> std::result::Result<Value, String> {
    let r = say(s, json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": arguments } }));
    let text = r["result"]["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{r}")).to_string();
    if r["result"]["isError"] == true { Err(text) } else { Ok(serde_json::from_str(&text).unwrap()) }
}

/// `keys` of the rows, one text for each.
fn rows(v: &Value, keys: &[&str]) -> Vec<String> {
    let text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), Into::into);
    v["rows"].as_array().unwrap().iter().map(|r| keys.iter().map(|k| text(&r[k])).collect::<Vec<_>>().join(" | ")).collect()
}

#[test]
fn older_clients_begin_with_initialize() {
    let (dir, _db) = tai();
    let init = |v: &str| json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": v, "capabilities": {}, "clientInfo": { "name": "x", "version": "1" } } });
    let lines = [
        init("2025-06-18").to_string(),
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#.into(),
        "\r".into(),
        r#"{"jsonrpc":"2.0","id":"a","method":"ping"}"#.into(),
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#.into(),
        r#"{"jsonrpc":"2.0","id":3,"method":"resources/list"}"#.into(),
        r#"{"jsonrpc":"2.0","id":4,"method":"server/discover"}"#.into(),
        "{oops".into(),
        r#"[{"jsonrpc":"2.0","id":5,"method":"ping"}]"#.into(),
        r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"drop_all"}}"#.into(),
        r#"{"jsonrpc":"2.0","id":7,"result":{}}"#.into(),
    ];
    let mut out = Vec::new();
    // the last line has no end
    serve(&server(&dir), lines.join("\n").as_bytes(), &mut out).unwrap();
    let out: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    let seen: Vec<String> = out.iter().map(|m| format!("{} {}", m["id"], m["error"]["code"])).collect();
    assert_eq!(seen, ["0 null", "\"a\" null", "2 null", "3 -32601", "4 -32602", "null -32700", "null -32600", "6 -32602"]);
    assert_eq!(out[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(out[0]["result"]["serverInfo"], json!({ "name": "tai", "title": "Tai", "version": "9.9.9" }));
    assert_eq!(out[1]["result"], json!({}));
    let tools = out[2]["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.iter().map(|t| t["name"].as_str().unwrap()).collect::<Vec<_>>(), ["get_usage", "get_timeline", "get_titles", "search"]);
    assert!(tools.iter().all(|t| t["annotations"]["readOnlyHint"] == true && t["inputSchema"]["type"] == "object"));
    assert!(out[2]["result"].get("resultType").is_none());
    // a version nobody knows gets the newest one of its kind
    assert_eq!(say(&server(&dir), init("1.0"))["result"]["protocolVersion"], "2025-11-25");
}

#[test]
fn newer_clients_say_their_version_every_time() {
    let (dir, _db) = tai();
    let s = server(&dir);
    let with = |method: &str, meta: Value, more: Value| {
        let mut p = more;
        p["_meta"] = meta;
        say(&s, json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": p }))
    };
    let meta = json!({ META_VERSION: VERSION, META_CAPS: {} });
    let r = with("server/discover", meta.clone(), json!({}));
    assert_eq!(r["result"]["supportedVersions"], json!([VERSION]));
    let all = ["resultType", "ttlMs", "cacheScope"];
    assert!(all.iter().all(|k| !r["result"][k].is_null()), "{r}");
    assert_eq!(r["result"]["_meta"][META_SERVER]["name"], "tai");
    let r = with("tools/list", meta.clone(), json!({}));
    assert!(all.iter().all(|k| !r["result"][k].is_null()) && r["result"]["tools"].as_array().unwrap().len() == 4);
    let r = with("tools/call", meta.clone(), json!({ "name": "search", "arguments": { "query": "code" } }));
    assert_eq!((&r["result"]["resultType"], &r["result"]["isError"]), (&json!("complete"), &json!(false)));
    // `ping` is gone there
    assert_eq!(with("ping", meta, json!({}))["error"]["code"], NO_METHOD);
    let r = with("tools/list", json!({ META_VERSION: "1900-01-01", META_CAPS: {} }), json!({}));
    assert_eq!(r["error"], json!({ "code": -32022, "message": "Unsupported protocol version", "data": { "supported": [VERSION], "requested": "1900-01-01" } }));
    assert_eq!(with("tools/list", json!({ META_VERSION: VERSION }), json!({}))["error"]["code"], BAD_PARAMS);
}

#[test]
fn usage_of_a_range() {
    with_lang("en", usage_rows);
}

fn usage_rows() {
    let (dir, db) = tai();
    let s = server(&dir);
    let r = ask(&s, "get_usage", json!({ "start": "2026-01-05", "end": "2026-01-06" })).unwrap();
    assert_eq!(rows(&r, &["name", "process", "category", "seconds", "time"]), [
        "Google Chrome | chrome | Uncategorized | 1200 | 0:20:00",
        "Visual Studio Code | Code | Uncategorized | 900 | 0:15:00",
        "secret | secret | Uncategorized | 60 | 0:01:00"
    ]);
    assert_eq!((&r["totalSeconds"], &r["totalTime"], &r["rowCount"], &r["nextOffset"]), (&json!(2160), &json!("0:36:00"), &json!(3), &Value::Null));
    // one day, the longest only
    let r = ask(&s, "get_usage", json!({ "end": "2026-01-05", "limit": 1 })).unwrap();
    assert_eq!((rows(&r, &["name"]), &r["start"], &r["rowCount"], &r["nextOffset"]), (vec!["Google Chrome".into()], &json!("2026-01-05"), &json!(3), &json!(1)));

    let day = |more: Value| {
        let mut a = json!({ "start": "2026-01-05", "end": "2026-01-05" });
        a.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        ask(&s, "get_usage", a)
    };
    assert_eq!(rows(&day(json!({ "by": "website" })).unwrap(), &["name", "domain", "seconds"]), ["Github | github.com | 900"]);
    assert_eq!(rows(&day(json!({ "by": "hour" })).unwrap(), &["hour", "seconds"]), ["2026-01-05 09:00 | 600", "2026-01-05 10:00 | 1200", "2026-01-05 11:00 | 60"]);
    assert_eq!(rows(&day(json!({ "by": "hour", "app": "code" })).unwrap(), &["hour", "seconds"]), ["2026-01-05 09:00 | 600"]);
    for by in ["day", "hour"] {
        let r = day(json!({ "by": by, "website": "github" })).unwrap();
        assert_eq!((rows(&r, &["seconds"]), &r["totalSeconds"], &r["website"]), (vec!["900".into()], &json!(900), &json!("Github")));
    }
    let r = ask(&s, "get_usage", json!({ "start": "2026-01-04", "end": "2026-01-06", "by": "day", "app": "Visual Studio Code" })).unwrap();
    assert_eq!(rows(&r, &["day", "seconds"]), ["2026-01-05 | 600", "2026-01-06 | 300"]);

    // a category, and one that is gone
    let c = db.create_category(&crate::models::Category { name: "Work".into(), ..Default::default() }).unwrap();
    db.set_app_category(&[1], c).unwrap();
    db.conn().execute("UPDATE AppModels SET CategoryID=77 WHERE ID=2", []).unwrap();
    assert_eq!(rows(&day(json!({ "by": "category" })).unwrap(), &["name", "seconds"]), ["Uncategorized | 1260", "Work | 600"]);
    assert_eq!(rows(&day(json!({ "by": "website_category" })).unwrap(), &["name", "seconds"]), ["Uncategorized | 900"]);

    // what the statistics leave out stays out here
    set(&dir, |c| {
        c.general.hide_ignored_in_stats = true;
        c.behavior.ignore_process_list = vec!["secret".into()];
    });
    assert_eq!(rows(&day(json!({})).unwrap(), &["process"]), ["chrome", "Code"]);
    assert_eq!(ask(&s, "search", json!({ "query": "secret" })).unwrap()["rowCount"], 0);
    for tool in ["get_titles", "get_timeline"] {
        assert!(ask(&s, tool, json!({ "app": "secret" })).unwrap_err().contains("no app"));
    }
    let r = ask(&s, "get_timeline", json!({ "date": "2026-01-05" })).unwrap();
    assert_eq!(rows(&r, &["app"]), ["Visual Studio Code", "Google Chrome"]);
}

#[test]
fn timeline_titles_and_search() {
    let (dir, db) = tai();
    let s = server(&dir);
    let r = ask(&s, "get_timeline", json!({ "date": "2026-01-05", "app": "Code" })).unwrap();
    assert_eq!(rows(&r, &["app", "start", "end", "seconds"]), ["Visual Studio Code | 2026-01-05 09:00:00 | 2026-01-05 09:10:00 | 600"]);
    let r = ask(&s, "get_titles", json!({ "start": "2026-01-05", "end": "2026-01-05", "app": "Code" })).unwrap();
    assert_eq!(rows(&r, &["title", "seconds", "lastUsed"]), ["plan.md | 600 | 2026-01-05 09:00"]);
    let r = ask(&s, "get_titles", json!({ "start": "2026-01-05", "end": "2026-01-05", "website": "github.com" })).unwrap();
    assert_eq!(rows(&r, &["title", "url", "seconds"]), ["B page | https://github.com/b | 500", "A page | https://github.com/a | 400"]);
    let r = ask(&s, "search", json!({ "query": "G" })).unwrap();
    assert_eq!(rows(&r, &["kind", "name", "seconds", "firstDay", "days"]), ["app | Google Chrome | 1200 | 2026-01-05 | 1", "website | Github | 900 | 2026-01-05 | 1"]);
    // a part of the day
    let part = |a: Value| rows(&ask(&s, "get_timeline", a).unwrap(), &["app", "seconds"]);
    assert_eq!(part(json!({ "date": "2026-01-05", "from": "09:10" })), ["Google Chrome | 1200", "secret | 60"]);
    assert_eq!(part(json!({ "date": "2026-01-05", "from": "09:09", "to": "10:00" })), ["Visual Studio Code | 600"]);
    assert_eq!(part(json!({ "date": "2026-01-05", "from": "10:19", "to": "11:01" })), ["Google Chrome | 1200", "secret | 60"]);
    // as others write the names: with .exe, and the title of the page that Tai shows
    let named = |q: &str| rows(&ask(&s, "search", json!({ "query": q })).unwrap(), &["name"]);
    assert_eq!((named("Code.EXE"), named("b page"), named(".exe")), (vec!["Visual Studio Code".to_string()], vec!["Github".to_string()], vec![]));
    let r = ask(&s, "get_titles", json!({ "start": "2026-01-05", "end": "2026-01-05", "app": "code.exe", "website": null })).unwrap();
    assert_eq!((&r["app"], &r["rowCount"], &r["nextOffset"]), (&json!("Visual Studio Code"), &json!(1), &Value::Null));
    let r = ask(&s, "get_titles", json!({ "start": "2026-01-05", "end": "2026-01-05", "website": "B PAGE", "limit": 1 })).unwrap();
    assert_eq!((&r["website"], &r["rowCount"], &r["nextOffset"]), (&json!("Github"), &json!(2), &json!(1)));
    // a website with its sub-domains, as its page shows it; a clock hour has one hour
    db.record_web_duration("https://gist.github.com/c", "C page", 3300, at("05 10:00:00")).unwrap();
    let r = ask(&s, "get_titles", json!({ "start": "2026-01-05", "end": "2026-01-05", "website": "github.com" })).unwrap();
    assert_eq!(rows(&r, &["title", "seconds"])[0], "C page | 3300");
    assert_eq!(r["rowCount"], 3);
    let day = |q: &str| ask(&s, "get_usage", json!({ "start": "2026-01-05", "end": "2026-01-05", "by": "day", "website": q })).unwrap()["totalSeconds"].clone();
    assert_eq!((day("github.com"), day("gist.github.com")), (json!(3600), json!(3300)));
    assert_eq!((&r["totalSeconds"], &r["totalTime"]), (&json!(3600), &json!("1:00:00")));
    // a sub-domain alone, also when nobody was on the main domain
    db.record_web_duration("https://mail.example.org/", "Mail", 1000, at("05 11:00:00")).unwrap();
    db.record_web_duration("https://docs.example.org/", "Docs", 800, at("05 12:00:00")).unwrap();
    assert_eq!((day("mail.example.org"), day("docs.example.org")), (json!(1000), json!(800)));
    // time without a title
    db.record_app_duration("Code", 100, at("05 13:00:00")).unwrap();
    let r = ask(&s, "get_titles", json!({ "end": "2026-01-05", "app": "Code" })).unwrap();
    assert_eq!((&r["totalSeconds"], &r["withoutTitleSeconds"], rows(&r, &["title", "seconds"])), (&json!(700), &json!(100), vec!["plan.md | 600".into()]));
    // browsers have no window titles
    assert!(ask(&s, "get_titles", json!({ "app": "chrome" })).unwrap()["note"].as_str().unwrap().contains("website"));
    // nothing recorded because it is off
    let empty = |tool: &str, a: Value| ask(&s, tool, a).unwrap()["note"].is_string();
    assert!(!empty("get_timeline", json!({ "date": "2026-01-05", "from": "20:00" })), "there is one of this day");
    assert!(empty("get_timeline", json!({ "date": "2026-01-01" })) && empty("get_titles", json!({ "end": "2026-01-01", "app": "Code" })));
}

/// All rows of a list, page by page as an AI tool gets them, and how many pages there were.
fn all_pages(s: &Server, tool: &str, a: &Value, between: impl Fn()) -> (Vec<Value>, usize) {
    let (mut got, mut n, mut a) = (Vec::new(), 0, a.clone());
    loop {
        let r = ask(s, tool, a.clone()).unwrap();
        n += 1;
        assert!(r.to_string().len() < PAGE + LONGEST + 1000, "{}", r.to_string().len());
        got.extend(r["rows"].as_array().unwrap().iter().cloned());
        if r["nextOffset"].is_null() {
            assert!(r["incomplete"].is_null());
            assert_eq!(r["rowCount"], got.len());
            return (got, n);
        }
        assert_eq!(r["nextOffset"], got.len());
        assert!(r["incomplete"].as_str().unwrap().contains(&format!("offset = {}", got.len())));
        a["offset"] = r["nextOffset"].clone();
        between();
    }
}

#[test]
fn long_lists_come_in_pages() {
    let (dir, db) = tai();
    let s = server(&dir);
    for i in 0..350 {
        db.record_web_duration(&format!("https://long.example.com/{i}"), &format!("Page {i}"), 1 + i, at("05 12:00:00")).unwrap();
    }
    let long = format!("https://long.example.com/{}", "x".repeat(50_000));
    db.record_web_duration(&long, "Picture", 3000, at("05 13:00:00")).unwrap();
    let a = json!({ "end": "2026-01-05", "website": "long.example.com" });
    // Tai goes on recording: the shortest one becomes the longest
    let (got, n) = all_pages(&s, "get_titles", &a, || db.record_web_duration("https://long.example.com/0", "Page 0", 3600, at("05 14:00:00")).unwrap());
    let titles: Vec<&str> = got.iter().map(|r| r["title"].as_str().unwrap()).collect();
    let want: Vec<String> = std::iter::once("Picture".into()).chain((0..350).rev().map(|i| format!("Page {i}"))).collect();
    assert_eq!(titles, want, "each once, in order");
    assert_eq!(n, 4);
    assert_eq!(got[0]["url"].as_str().unwrap().chars().count(), LONGEST + 1);
    // several pages at once, the last one first
    let mut late = a.clone();
    let mut again: Vec<Value> = Vec::new();
    for offset in [300, 200, 100] {
        late["offset"] = offset.into();
        again.splice(0..0, ask(&s, "get_titles", late.clone()).unwrap()["rows"].as_array().unwrap().iter().cloned());
    }
    assert_eq!(again, got[100..]);
    // from the beginning it is as it is now
    assert_eq!(ask(&s, "get_titles", a.clone()).unwrap()["rows"][0]["title"], "Page 0");
    // pages of another size, after the end, and one nobody has begun
    let part = |more: Value| {
        let mut a = a.clone();
        a.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        ask(&s, "get_titles", a).unwrap()
    };
    assert_eq!(rows(&part(json!({ "offset": 2, "limit": 2 })), &["title"]), ["Page 349", "Page 348"]);
    assert_eq!((rows(&part(json!({ "offset": 9999 })), &["title"]).len(), &part(json!({ "offset": 9999 }))["nextOffset"]), (0, &Value::Null));
    assert_eq!(rows(&part(json!({ "limit": 0, "offset": null })), &["title"]), ["Page 0"]);
    // many lists in turn, while Tai goes on recording
    let ask_for = |d: u32, offset: usize| ask(&s, "get_titles", json!({ "start": format!("2025-01-{d:02}"), "end": "2026-01-05", "website": "long.example.com", "offset": offset })).unwrap();
    let mut lists = vec![Vec::new(); 12];
    for round in 0..4 {
        for (d, list) in lists.iter_mut().enumerate() {
            let r = ask_for(d as u32 + 1, list.len());
            list.extend(rows(&r, &["title"]));
            assert!(r["madeAgain"].is_null() && r["nextOffset"].is_null() == (round == 3));
        }
        db.record_web_duration(&format!("https://long.example.com/{}", round + 1), &format!("Page {}", round + 1), 3000, at(&format!("0{} 15:00:00", round + 1))).unwrap();
    }
    for list in lists {
        assert_eq!((list.len(), list.iter().collect::<HashSet<_>>().len()), (351, 351));
    }
    // the list is gone: made again, and it says so
    s.kept.borrow_mut().clear();
    assert!(ask_for(1, 100)["madeAgain"].is_string());

    // long rows: fewer of them on a page
    for i in 0..60 {
        db.record_web_duration(&format!("https://wide.example.com/{i}/{}", "y".repeat(1900)), "Wide", 60 + i, at("05 15:00:00")).unwrap();
    }
    let (got, n) = all_pages(&s, "get_titles", &json!({ "end": "2026-01-05", "website": "wide.example.com" }), || ());
    let row = got[0].to_string().len() + 1;
    assert_eq!((got.len(), n), (60, 60usize.div_ceil(PAGE / row)));

    // more windows than the page of the app shows; a day keeps 200
    let begin = |i: i64| at("07 00:00:00") + chrono::Duration::days(i / 200) + chrono::Duration::seconds(i % 200 * 60);
    let spans: Vec<TitleSpan> = (0..1200).map(|i| TitleSpan { process: "Code".into(), start: begin(i), seconds: 60, title: Some(format!("file {i}").as_str().into()) }).collect();
    for d in 0..6 {
        db.record_app_duration("Code", 12_000, begin(d * 200)).unwrap();
    }
    db.record_title_spans(&spans).unwrap();
    let (got, _) = all_pages(&s, "get_titles", &json!({ "start": "2026-01-07", "end": "2026-01-12", "app": "Code" }), || ());
    assert_eq!(got.len(), 1200);

    // years by day, from before the timeline
    db.set_timeline(false);
    for i in 0..500 {
        db.record_app_duration("chrome", 60, at("01 12:00:00") - chrono::Duration::days(i)).unwrap();
    }
    let (got, n) = all_pages(&s, "get_usage", &json!({ "start": "2000-01-01", "end": "2025-12-31", "by": "day" }), || ());
    assert_eq!((got.len(), n, &got[498]["day"]), (499, 2, &json!("2025-12-31")));
    // such a day is no day without use
    set(&dir, |c| (c.behavior.is_timeline_enabled, c.behavior.is_timeline_notice_shown) = (true, true));
    let note = |date: &str| ask(&s, "get_timeline", json!({ "date": date })).unwrap()["note"].clone();
    assert!(note("2025-12-31").as_str().unwrap().contains("no timeline"));
    assert!(note("2020-12-31").is_null());
}

#[test]
fn a_day_can_start_in_the_night() {
    let (dir, _db) = tai();
    set(&dir, |c| c.behavior.day_start_hour = 5);
    with_day_start(0, || {
        let s = server(&dir);
        for _ in 0..2 {
            let r = ask(&s, "get_usage", json!({ "end": "2026-01-05", "by": "hour", "app": "Code" })).unwrap();
            // two at night belongs to the day before, and is written as the clock showed it
            assert_eq!(rows(&r, &["hour", "seconds"]), ["2026-01-05 09:00 | 600", "2026-01-06 02:00 | 300"]);
            assert_eq!(r["dayStartsAt"], "05:00");
            let r = ask(&s, "get_usage", json!({ "start": "2026-01-05", "end": "2026-01-06", "by": "day", "app": "Code" })).unwrap();
            assert_eq!(rows(&r, &["day", "seconds"]), ["2026-01-05 | 900"]);
        }
        assert_eq!(ask(&s, "search", json!({ "query": "studio" })).unwrap()["rows"][0]["lastUsed"], "2026-01-06 02:05");
        let r = ask(&s, "get_timeline", json!({ "date": "2026-01-05", "from": "23:00", "to": "03:00" })).unwrap();
        assert_eq!(rows(&r, &["start", "seconds"]), ["2026-01-06 02:00:00 | 300"]);
        assert!(ask(&s, "get_timeline", json!({ "date": "2026-01-05", "from": "04:30", "to": "06:00" })).unwrap_err().contains("starts at 05:00"));
        set(&dir, |c| c.behavior.day_start_hour = 0);
        let r = ask(&s, "get_usage", json!({ "start": "2026-01-05", "end": "2026-01-06", "by": "day", "app": "Code" })).unwrap();
        assert_eq!(rows(&r, &["seconds"]), ["600", "300"]);
    });
}

#[test]
fn mistakes_are_told_to_the_model() {
    let (dir, _db) = tai();
    let s = server(&dir);
    let wrong = |tool: &str, a: Value, says: &str| {
        let e = ask(&s, tool, a.clone()).expect_err(&a.to_string());
        assert!(e.contains(says), "{e}");
    };
    wrong("get_usage", json!({ "start": "05.01.2026" }), "Use YYYY-MM-DD");
    wrong("get_usage", json!({ "start": "2026-1-5" }), "Use YYYY-MM-DD");
    wrong("get_usage", json!({ "start": "2026-01-06", "end": "2026-01-05" }), "is after end");
    wrong("get_usage", json!({ "by": "minute" }), "website_category");
    wrong("get_usage", json!({ "day": "today" }), "unknown field `day`");
    wrong("get_usage", json!({ "app": "Code" }), "by = day");
    wrong("get_usage", json!({ "by": "day", "app": "Code", "website": "github.com" }), "not both");
    wrong("get_usage", json!({ "by": "hour", "start": "2026-01-05" }), "one day");
    wrong("get_usage", json!({ "offset": -1 }), "offset is a whole number");
    wrong("search", json!({ "query": "e", "limit": "many" }), "limit is a whole number");
    wrong("get_timeline", json!({ "from": "9 am" }), "Use HH:MM");
    wrong("get_timeline", json!({ "from": "10:00", "to": "09:00" }), "before to");
    wrong("get_titles", json!({}), "app or website");
    wrong("get_titles", json!({ "app": "nothing like it" }), "Use search");
    wrong("get_titles", json!({ "app": "  " }), "is empty");
    wrong("get_titles", json!({ "app": "od" }), "2 apps match \"od\": Code (Visual Studio Code), CodeHelper.");
    wrong("search", json!({}), "missing field `query`");
    wrong("search", json!({ "query": " " }), "query is empty");
}

#[test]
fn only_when_it_is_on() {
    let (dir, db) = tai();
    let s = server(&dir);
    let r = || ask(&s, "get_usage", json!({}));
    assert!(r().is_ok());
    // in the 1.x style nothing newer than 1.x works
    set(&dir, |c| c.general.ui_mode = "simple".into());
    assert_eq!(r(), Err(tr("rs.mcp.simple").into()));
    set(&dir, |c| c.general.ui_mode = "full".into());
    assert!(r().is_ok());
    set(&dir, |c| c.mcp.is_enabled = false);
    assert_eq!(r(), Err(tr("rs.mcp.off").into()));
    with_lang("en", || assert!(r().unwrap_err().contains("Settings › Data")));
    drop(db);
    // never used: no file is made
    let empty = tempfile::tempdir().unwrap();
    assert!(ask(&server(&empty), "get_usage", json!({})).is_err());
    assert_eq!(std::fs::read_dir(empty.path()).unwrap().count(), 0);
}

#[test]
fn background_usage_and_parallel_agents() {
    with_lang("en", || {
        let (dir, db) = tai();
        db.ensure_app("Claude", "", "", "").unwrap();
        db.ensure_app("Codex", "", "", "").unwrap();
        // Parallel background work on 2026-01-05 09:00 while Code was in front
        db.record_background_duration("Claude", 1500, at("05 09:00:00")).unwrap();
        db.record_background_duration("Codex", 900, at("05 09:00:00")).unwrap();
        db.record_background_duration("Claude", 600, at("06 10:00:00")).unwrap();
        db.record_background_duration("Code", 120, at("05 10:00:00")).unwrap();

        let s = server(&dir);
        let r = ask(&s, "get_usage", json!({ "start": "2026-01-05", "end": "2026-01-06", "by": "background" })).unwrap();
        assert_eq!(
            rows(&r, &["name", "process", "seconds", "time"]),
            [
                "Claude | Claude | 2100 | 0:35:00",
                "Codex | Codex | 900 | 0:15:00",
                "Visual Studio Code | Code | 120 | 0:02:00",
            ]
        );
        assert_eq!(r["totalSeconds"], 3120);

        let r = ask(&s, "get_usage", json!({ "start": "2026-01-05", "end": "2026-01-06", "by": "background", "app": "Claude" })).unwrap();
        assert_eq!(rows(&r, &["day", "seconds"]), ["2026-01-05 | 1500", "2026-01-06 | 600"]);

        let r = ask(&s, "get_usage", json!({ "start": "2026-01-05", "end": "2026-01-05", "by": "background_hour" })).unwrap();
        assert_eq!(
            rows(&r, &["hour", "name", "seconds"]),
            [
                "2026-01-05 09:00 | Claude | 1500",
                "2026-01-05 09:00 | Codex | 900",
                "2026-01-05 10:00 | Visual Studio Code | 120",
            ]
        );

        // Background-only agent is discoverable via search too
        let r = ask(&s, "search", json!({ "query": "claude" })).unwrap();
        assert_eq!(rows(&r, &["name", "seconds", "backgroundSeconds"]), ["Claude | 0 | 2100"]);
    });
}

/// Tai goes on writing while AI tools ask, and nothing of the files changes by it.
#[test]
fn it_only_reads() {
    let (dir, db) = tai();
    let s = server(&dir);
    let files = || {
        let mut v: Vec<_> = std::fs::read_dir(dir.path().join("Data")).unwrap().map(|f| f.unwrap()).map(|f| (f.file_name(), std::fs::read(f.path()).unwrap())).collect();
        v.sort();
        v
    };
    let before = files();
    for (tool, a) in [("get_usage", json!({})), ("get_timeline", json!({})), ("get_titles", json!({ "app": "Code" })), ("search", json!({ "query": "a" }))] {
        ask(&s, tool, a).unwrap();
    }
    assert!(files() == before);
    db.record_app_duration("Code", 60, at("07 09:00:00")).unwrap();
    assert_eq!(ask(&s, "get_usage", json!({ "end": "2026-01-07" })).unwrap()["totalSeconds"], 60);
    let read = Db::open_to_read(&dir.path().join("Data").join("data.db")).unwrap();
    assert!(read.record_app_duration("Code", 60, at("07 10:00:00")).is_err());
}

#[test]
fn what_the_user_enters() {
    let exe = Path::new(r"C:\My Apps\Tai\tai-app.exe");
    let s = setup(exe, None);
    assert_eq!(serde_json::from_str::<Value>(&s.json).unwrap(), json!({ "mcpServers": { "tai": { "command": exe, "args": ["mcp"] } } }));
    assert_eq!(s.claude, r#"claude mcp add --scope user tai "C:\My Apps\Tai\tai-app.exe" mcp"#);
    assert_eq!(s.codex, r#"codex mcp add tai -- "C:\My Apps\Tai\tai-app.exe" mcp"#);
    let s = setup(exe, Some(Path::new(r"D:\my root")));
    assert_eq!(s.claude, r#"claude mcp add --scope user tai --env "TAI_ROOT=D:\my root" -- "C:\My Apps\Tai\tai-app.exe" mcp"#);
    assert_eq!(serde_json::from_str::<Value>(&s.json).unwrap()["mcpServers"]["tai"]["env"], json!({ "TAI_ROOT": r"D:\my root" }));
}
