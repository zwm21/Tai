//! Tests of `decide.rs` against a server on this PC. The services themselves are never asked.

use std::io::{Read, Write};
use std::sync::Arc;

use super::*;

pub(crate) type Seen = Arc<Mutex<Vec<(String, Value)>>>;

/// Answers one request after the other with `reply(number, body)` = status, more headers, text. Keeps head and body of each.
pub(crate) fn server(reply: impl Fn(usize, &Value) -> (u16, &'static str, String) + Send + 'static) -> (String, Seen) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let (url, seen) = (format!("http://{}/v1/x", l.local_addr().unwrap()), Seen::default());
    let all = seen.clone();
    std::thread::spawn(move || {
        for (n, mut c) in l.incoming().flatten().enumerate() {
            let (mut head, mut one) = (Vec::new(), [0]);
            while !head.ends_with(b"\r\n\r\n") && c.read(&mut one).is_ok_and(|n| n == 1) {
                head.push(one[0]);
            }
            let head = String::from_utf8_lossy(&head).to_string();
            let len = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:")?.trim().parse().ok()).unwrap_or(0);
            let mut body = vec![0; len];
            c.read_exact(&mut body).unwrap();
            let body: Value = serde_json::from_slice(&body).unwrap();
            let (status, more, text) = reply(n, &body);
            all.lock().push((head, body));
            let _ = write!(c, "HTTP/1.1 {status} x\r\n{more}Content-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len());
        }
    });
    (url, seen)
}

fn service(provider: Provider, url: String) -> Service {
    Service::at(provider, url, vec![None], "sk-test-0123456789".into(), Duration::from_millis(10), Duration::from_secs(20))
}

pub(crate) fn app(id: i64, name: &str) -> Asked {
    Asked { id, name: name.into(), description: format!("{name} tool"), company: "ACME".into(), file: r"C:\Users\somebody\x.exe".into(), ..Default::default() }
}

pub(crate) fn site(id: i64, name: &str) -> Asked {
    Asked { kind: ItemKind::Site, id, name: name.into(), ..Default::default() }
}

fn place(key: &str, category: i64, name: &str, about: &str) -> Place {
    Place { goal: Goal { key: key.into(), category }, name: name.into(), about: about.into() }
}

pub(crate) fn questions(items: Vec<Asked>) -> Questions {
    let apps = vec![place("dev", 0, "Development", "Development & data: Coding tools"), place("game", 0, "Games", "Games"), place("", 7, "Games", "")];
    Questions { items, apps, sites: vec![place("media", 0, "Video", "Video")], ..Default::default() }
}

/// The answer to a request: `chance` for the option `choice` of every question.
fn openai(body: &Value, choice: &str, chance: f64) -> String {
    let probabilities = json!([{ "value": choice, "probability": chance }]);
    let one = |q: &Value| json!({ "type": "choice", "name": q["name"], "choice": choice, "confidence": 0.5, "probabilities": probabilities });
    json!({ "model": "m", "answers": body["questions"].as_array().unwrap().iter().map(one).collect::<Vec<_>>() }).to_string()
}

fn no_file(_: &str) -> (String, String) {
    Default::default()
}

fn name(d: &str) -> Name {
    match d {
        "wiki.example.com" => Name::Local,
        "wiki.mycompany" => Name::Withheld,
        _ => Name::Public(d.into()),
    }
}

pub(crate) fn all(s: &Service, q: &Questions) -> (Result<(), AiError>, Vec<Decided>) {
    let got = Mutex::new(Vec::new());
    let r = ask_all(s, q, &AtomicBool::new(false), &name, &no_file, CHUNK, &|v| got.lock().extend(v));
    let mut v = got.into_inner();
    v.sort_by_key(|d| d.id);
    (r, v)
}

#[test]
fn asks_openai() {
    let (url, seen) = server(|_, b| (200, "", openai(b, "Games (2)", 0.913)));
    let q = questions((0..23).map(|i| app(i, &format!("p{i}"))).collect());
    let (r, v) = all(&service(Provider::OpenAi, url), &q);
    assert_eq!((r, v.len()), (Ok(()), 23));
    // The second category called Games is one of the user.
    assert_eq!(v[5], Decided { kind: ItemKind::App, id: 5, goal: Some(Goal { key: String::new(), category: 7 }), nothing: None, percent: 91, sure: true, what: None, by: By::Ai });
    let seen = seen.lock();
    assert_eq!(seen.len(), 3);
    assert!(seen[0].0.to_lowercase().contains("authorization: bearer sk-test-0123456789"));
    let data = |b: &Value| b["input"][0]["content"][1]["data"]["items"]["i0"].clone();
    let first = seen.iter().map(|s| &s.1).find(|b| data(b)["process"] == "p0").unwrap();
    assert_eq!(data(first), json!({ "type": "program", "process": "p0", "description": "p0 tool", "company": "ACME" }));
    let names: Vec<&str> = first["questions"][0]["choices"].as_array().unwrap().iter().map(|c| c["value"].as_str().unwrap()).collect();
    assert_eq!(names, ["Development", "Games", "Games (2)", NOWHERE, UNKNOWN]);
    assert!(!format!("{seen:?}").contains("somebody"), "a path is never sent");
}

#[test]
fn how_sure() {
    let (other, unknown) = (Some(Nothing::Other), Some(Nothing::Unknown));
    let cases = [
        ("Games", 0.7, None, true),
        ("Games", 0.69, None, false),
        ("Games", 0.29, unknown, false),
        (NOWHERE, 0.99, other, false),
        (UNKNOWN, 0.99, unknown, false),
    ];
    for (choice, chance, nothing, sure) in cases {
        let q = questions(vec![app(1, "a")]);
        let items = [&q.items[0]];
        let answer: Value = serde_json::from_str(&openai(&body(Provider::OpenAi, &items, &q), choice, chance)).unwrap();
        let v = answers(Provider::OpenAi, &items, &q, &answer).unwrap();
        assert_eq!((v[0].goal.is_none(), v[0].nothing, v[0].sure), (nothing.is_some(), nothing, sure), "{choice} {chance}");
    }
    let q = questions(vec![app(1, "a"), app(2, "b")]);
    let items: Vec<&Asked> = q.items.iter().collect();
    let refused = json!({ "answers": [{ "type": "refusal", "name": "i0" }, { "type": "choice", "name": "i1", "choice": "Games", "confidence": 0.8, "probabilities": [] }] });
    let v = answers(Provider::OpenAi, &items, &q, &refused).unwrap();
    assert_eq!((v[0].goal.is_none(), v[1].percent, v[1].sure), (true, 80, true));
    assert_eq!(answers(Provider::OpenAi, &items, &q, &json!({ "error": "x" })), None);
}

const CLEAR: &str = "clear in the first pass";

/// Nothing more can be found out: the most likely one, and it says how likely.
#[test]
fn the_last_time() {
    let one = |choice: &str, chance: f64, what: Option<&str>| {
        let q = Questions { last: true, ..questions(vec![Asked { what: what.filter(|w| *w != CLEAR).map(Into::into), clear: what == Some(CLEAR), ..app(1, "a") }]) };
        let items = [&q.items[0]];
        let b = body(Provider::OpenAi, &items, &q);
        assert_eq!(b["questions"][0]["choices"].as_array().unwrap().len(), 3, "it has to choose");
        let v = answers(Provider::OpenAi, &items, &q, &serde_json::from_str(&openai(&b, choice, chance)).unwrap()).unwrap().remove(0);
        (v.goal.is_some(), v.nothing, v.percent, v.by == By::Guess)
    };
    assert_eq!(one("Games", 0.2, Some("A game.")), (true, None, 20, false));
    assert_eq!((one("Games", 0.29, None).1, one("Games", 0.3, None)), (Some(Nothing::Unknown), (true, None, 30, true)), "not by chance");
    assert_eq!(one("Games", 0.9, None), (true, None, 90, true), "nobody knows what it is");
    assert_eq!(one("Games", 0.9, Some("A game.")), (true, None, 90, false));
    assert_eq!((one("Games", 0.1, None).1, one("Games", 0.1, Some("A game.")).1), (Some(Nothing::Unknown), Some(Nothing::Other)));
    assert_eq!((one("Games", 0.29, Some(CLEAR)).1, one("Games", 0.9, Some(CLEAR))), (Some(Nothing::Other), (true, None, 90, true)), "it was clear what it is");
    let jev = |chance: f64, what: Option<&str>| {
        let q = Questions { last: true, ..questions(vec![Asked { what: what.filter(|w| *w != CLEAR).map(Into::into), clear: what == Some(CLEAR), ..app(1, "a") }]) };
        assert!(body(Provider::Jev, &[&q.items[0]], &q)["questions"]["i0_known"].is_null());
        let answer = json!({ "answers": { "i0": { "type": "choice", "choice": "Games", "probabilities": { "Games": chance } } } });
        answers(Provider::Jev, &[&q.items[0]], &q, &answer).unwrap().remove(0).nothing
    };
    assert_eq!((jev(0.2, None), jev(0.2, Some(CLEAR))), (Some(Nothing::Unknown), Some(Nothing::Other)));
    assert_eq!((jev(0.1, Some("A game.")), jev(0.2, Some("A game."))), (Some(Nothing::Other), None));
}

#[test]
fn titles_of_pages_are_sent() {
    let a = Asked { pages: vec!["Season 5 - Qx films".into()], ..site(1, "qx7.example") };
    assert_eq!(facts(&a), json!({ "type": "website", "domain": "qx7.example", "pages": ["Season 5 - Qx films"] }));
    assert!(facts(&site(1, "qx7.example")).get("pages").is_none());
}

/// At last everything has a category: that of the library, or the one for the rest.
#[test]
fn nothing_is_left() {
    let goal = |key: &str| Goal { key: key.into(), category: 0 };
    let (guess, rest) = (goal("media"), goal("rest"));
    let none = |why| Decided { percent: 12, what: Some("w".into()), ..Decided::nothing(&app(1, "a"), why) };
    let v = none(Nothing::Unknown).or(None, &rest);
    assert_eq!((v.goal.as_ref(), v.by, v.nothing, v.percent, v.sure, v.what.as_deref()), (Some(&rest), By::Rest, Some(Nothing::Unknown), 0, false, Some("w")));
    let v = none(Nothing::Other).or(Some(&guess), &rest);
    assert_eq!((v.goal.as_ref(), v.by, v.sure), (Some(&guess), By::Library, false));
    let found = Decided { goal: Some(goal("dev")), nothing: None, percent: 40, ..none(Nothing::Other) };
    assert_eq!(found.clone().or(Some(&guess), &rest), found);
}

/// Too much at one time, told after it has worked on the answer: that is paid for.
#[test]
fn too_much_in_the_middle() {
    let asked = |once: bool| {
        let (url, seen) = server(|n, b| {
            if n > 0 {
                return (200, "", openai(b, "Games", 0.9));
            }
            std::thread::sleep(LATE);
            (503, "", "{}".into())
        });
        let s = service(Provider::OpenAi, url);
        let (q, s) = (many(1), if once { s.once() } else { s });
        let r = s.ask(&body(Provider::OpenAi, &[&q.items[0]], &q), &AtomicBool::new(false)).map(|_| ());
        let n = seen.lock().len();
        (r, n)
    };
    assert_eq!((asked(true), asked(false)), ((Err(AiError::Failed(503)), 1), (Ok(()), 2)));
}

#[test]
fn asks_jev() {
    let (url, seen) = server(|_, b| {
        let answer = |(id, x): (&String, &Value)| {
            let known = if id.starts_with("i1") { 0.1 } else { 0.95 };
            let choice = json!({ "type": "choice", "choice": "Development", "confidence": 0.7, "probabilities": { "Development": 0.9, "Games": 0.1 } });
            (id.clone(), if x["type"] == "noul" { json!({ "type": "noul", "noul": known }) } else { choice })
        };
        let a: Map<String, Value> = b["questions"].as_object().unwrap().iter().map(answer).collect();
        (200, "", json!({ "model": "m", "answers": a }).to_string())
    });
    let (r, v) = all(&service(Provider::Jev, url), &questions(vec![app(1, "a"), app(2, "xq17")]));
    assert_eq!(r, Ok(()));
    assert_eq!((v[0].goal.as_ref().unwrap().key.as_str(), v[0].percent, v[0].sure), ("dev", 90, true));
    assert_eq!((v[1].goal.clone(), v[1].nothing, v[1].sure), (None, Some(Nothing::Unknown), false), "nobody can say what it is");
    let b = &seen.lock()[0].1;
    assert_eq!((&b["model"], &b["questions"]["i0"]["criteria"]["Games (2)"]), (&json!("jev-1.16.0"), &Value::Null));
}

#[test]
fn the_local_network_is_not_sent() {
    let (url, seen) = server(|_, b| (200, "", openai(b, "Video", 0.9)));
    let (r, v) = all(&service(Provider::OpenAi, url), &questions(vec![site(1, "wiki.example.com"), site(2, "example.org")]));
    assert_eq!((r, v.iter().map(|d| d.nothing).collect::<Vec<_>>()), (Ok(()), vec![Some(Nothing::Unsent), None]));
    assert!(!format!("{seen:?}").contains("wiki.example.com"));
    for d in ["nas", "router.lan", "git.corp", "a.internal:8080", "192.168.1.5", "localhost:3000", ""] {
        assert_eq!(crate::webserver::name_for_others(d, &[]), Name::Local, "{d}");
    }
    // It goes where the addresses go.
    let (url, _) = server(|_, b| (200, "", openai(b, "Video", 0.9)));
    let dev = Goal { key: "dev".into(), category: 0 };
    let v = all(&service(Provider::OpenAi, url), &Questions { local: Some(dev.clone()), ..questions(vec![site(1, "wiki.example.com"), site(2, "wiki.mycompany")]) }).1;
    assert_eq!((v[0].goal.as_ref(), v[0].percent, v[0].sure, v[0].by), (Some(&dev), 100, true, By::Local));
    assert_eq!((v[1].goal.as_ref(), v[1].percent, v[1].sure, v[1].by), (Some(&dev), 0, false, By::Withheld), "nobody knows whether it is one");
    // Another name for the service than the one it has here.
    let q = questions(vec![Asked { told: Some("example.org".into()), ..site(1, "git.team.example.org:81") }]);
    assert!(!body(Provider::OpenAi, &[&q.items[0]], &q).to_string().contains("team"));
}

#[test]
fn when_it_goes_wrong() {
    let ask = |status: u16, text: &'static str| {
        let (url, seen) = server(move |_, _| (status, "", text.to_string()));
        let (r, v) = all(&service(Provider::OpenAi, url), &questions(vec![app(1, "a")]));
        assert!(v.is_empty());
        let n = seen.lock().len();
        (r.unwrap_err(), n)
    };
    assert_eq!(ask(401, "{}"), (AiError::Key, 1));
    assert_eq!(ask(403, r#"{"error":{"message":"Country, region, or territory not supported"}}"#), (AiError::Region, 1));
    assert_eq!(ask(403, "{}"), (AiError::Failed(403), 1));
    assert_eq!(ask(429, r#"{"error":{"code":"insufficient_quota"}}"#), (AiError::Quota, 1));
    assert_eq!(ask(429, r#"{"error":{"code":"credit_balance_exhausted"}}"#), (AiError::Quota, 1));
    assert_eq!(ask(429, r#"{"error":{"code":"project_spend_limit_exceeded"}}"#), (AiError::Quota, 1));
    assert_eq!(ask(429, r#"{"error":{"code":"rate_limit_exceeded"}}"#), (AiError::Busy, TRIES as usize));
    assert_eq!(ask(429, "{}"), (AiError::Busy, TRIES as usize));
    assert_eq!(ask(529, "{}"), (AiError::Busy, TRIES as usize));
    assert_eq!(ask(400, "{}"), (AiError::Failed(400), 1));
    assert_eq!(ask(200, "no json"), (AiError::Failed(200), 1));
    // Once is no reason to give up.
    let (url, _) = server(|n, b| if n == 0 { (429, "Retry-After: 0\r\n", String::new()) } else { (200, "", openai(b, "Games", 0.9)) });
    assert_eq!(all(&service(Provider::OpenAi, url), &questions(vec![app(1, "a")])).1.len(), 1);
    // Nobody is there.
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", l.local_addr().unwrap());
    drop(l);
    assert_eq!(all(&service(Provider::Jev, url), &questions(vec![app(1, "a")])).0, Err(AiError::Network));
    // Stopped: no answers, and nothing went wrong.
    let (url, seen) = server(|_, b| (200, "", openai(b, "Games", 0.9)));
    let r = ask_all(&service(Provider::OpenAi, url), &questions(vec![app(1, "a")]), &AtomicBool::new(true), &name, &no_file, CHUNK, &|_| panic!("no answer"));
    assert_eq!((r, seen.lock().len()), (Ok(()), 0));
}

/// Too many at one time is no reason to give up.
#[test]
fn when_it_gives_up() {
    let s = service(Provider::OpenAi, "http://127.0.0.1:9/".into());
    let parts: Vec<usize> = (0..60).collect();
    let work = |bad: usize, e: AiError| {
        let n = AtomicUsize::new(0);
        let r = each(&s, &parts, &AtomicBool::new(false), &|_| if n.fetch_add(1, Ordering::Relaxed) < bad { Err(e) } else { Ok(()) });
        (r, n.into_inner())
    };
    assert_eq!(work(10, AiError::Failed(429)), (Err(AiError::Failed(429)), 60));
    for (bad, e) in [(60, AiError::Failed(429)), (60, AiError::Failed(408)), (1, AiError::Quota)] {
        let (r, n) = work(bad, e);
        assert!(r == Err(e) && n < 60, "{e:?}: {n}");
    }
}

fn many(n: i64) -> Questions {
    questions((0..n).map(|i| app(i, &format!("p{i}."))).collect())
}

#[test]
fn everything_is_asked() {
    let (url, seen) = server(|_, b| (200, "", openai(b, "Games", 0.9)));
    let (r, v) = all(&service(Provider::OpenAi, url), &many(1203));
    assert_eq!((r, v.len(), seen.lock().len()), (Ok(()), 1203, 121));
    assert!(v.iter().enumerate().all(|(i, d)| d.id == i as i64 && d.sure));
}

/// "Too many requests" makes it slower, not shorter.
#[test]
fn too_many_requests() {
    let (url, _) = server(|n, b| if n % 3 == 1 { (429, "Retry-After: 0\r\n", String::new()) } else { (200, "", openai(b, "Games", 0.9)) });
    let s = service(Provider::OpenAi, url);
    let (r, v) = all(&s, &many(300));
    assert_eq!((r, v.len(), s.lanes.load(Ordering::Relaxed) < WORKERS), (Ok(()), 300, true));
}

/// What has no result is told, and the others have theirs.
#[test]
fn one_bad_request() {
    let (url, _) = server(|_, b| if b.to_string().contains("\"p15.\"") { (400, "", "{}".into()) } else { (200, "", openai(b, "Games", 0.9)) });
    let (r, v) = all(&service(Provider::OpenAi, url), &many(200));
    assert_eq!((r, v.len()), (Err(AiError::Failed(400)), 190));
    assert!(v.iter().all(|d| !(10..20).contains(&d.id)));
    // None of them has one: it ends soon.
    let (url, seen) = server(|_, _| (400, "", "{}".into()));
    assert_eq!(all(&service(Provider::OpenAi, url), &many(2000)), (Err(AiError::Failed(400)), Vec::new()));
    assert!(seen.lock().len() < 25);
}

/// One that has got no answer in time may have been worked on.
#[test]
fn a_late_answer() {
    let late = |once: bool| {
        let (url, seen) = server(|n, b| {
            if n > 0 {
                std::thread::sleep(Duration::from_millis(400));
            }
            (200, "", openai(b, "Games", 0.9))
        });
        let s = Service::at(Provider::OpenAi, url, vec![None, None], "sk-test-0123456789".into(), Duration::from_millis(10), Duration::from_millis(200));
        let s = if once { s.once() } else { s };
        let (q, stop) = (many(1), AtomicBool::new(false));
        let b = body(Provider::OpenAi, &[&q.items[0]], &q);
        assert!(s.ask(&b, &stop).is_ok());
        let r = s.ask(&b, &stop).map(|_| ());
        std::thread::sleep(Duration::from_millis(500));
        let n = seen.lock().len();
        (r, n)
    };
    assert_eq!(late(true), (Err(AiError::Failed(408)), 2));
    let (r, n) = late(false);
    assert!(r == Err(AiError::Network) && n > 2, "{r:?} {n}");
}

#[cfg(any(windows, target_os = "macos"))]
#[test]
fn the_keys() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir(d.path().join("Data")).unwrap();
    assert_eq!(status(d.path()), AiStatus { offers: &OFFERS, ..Default::default() });
    assert_eq!(super::service(d.path()).err(), Some(AiError::NoKey));
    // The first key is used, whatever it was entered for.
    save_key(d.path(), Provider::Jev, "  ts-secret-0123456789\n", false).unwrap();
    let text = std::fs::read_to_string(file(d.path())).unwrap();
    assert!(!text.contains("secret") && !text.contains(&to_hex(b"secret")), "{text}");
    let s = status(d.path());
    assert_eq!((s.provider, s.keys.get(&Provider::Jev).map(String::as_str)), (Provider::Jev, Some("6789")));
    assert_eq!(open_key(&read(d.path()), Provider::Jev).as_deref(), Some("ts-secret-0123456789"));
    save_key(d.path(), Provider::OpenAi, "sk-another-key-4321", false).unwrap();
    assert_eq!(status(d.path()).provider, Provider::Jev, "it was only for the look-up");
    save_key(d.path(), Provider::OpenAi, "sk-another-key-4321", true).unwrap();
    assert_eq!(status(d.path()).provider, Provider::OpenAi);
    set_provider(d.path(), Provider::Jev).unwrap();
    assert_eq!((status(d.path()).provider, status(d.path()).keys.len()), (Provider::Jev, 2));
    let model = Model { id: "gpt-6.3-astra".into(), ..Default::default() };
    save_model(d.path(), &model).unwrap();
    assert_eq!((status(d.path()).model, status(d.path()).keys.len()), (model, 2));
    remove_key(d.path(), Provider::Jev).unwrap();
    assert_eq!(status(d.path()).provider, Provider::OpenAi);
    save_key(d.path(), Provider::Jev, "ts-secret-0123456789", false).unwrap();
    assert_eq!(status(d.path()).provider, Provider::OpenAi, "it was used meanwhile");
    remove_key(d.path(), Provider::Jev).unwrap();
    // From another PC: as if there was none.
    std::fs::write(file(d.path()), r#"{"Provider":"openai","Keys":{"openai":"0102ff"}}"#).unwrap();
    assert!(status(d.path()).keys.is_empty());
    remove_key(d.path(), Provider::OpenAi).unwrap();
    assert!(!file(d.path()).exists());
    // A file that cannot be read now is left alone.
    std::fs::write(file(d.path()), "{").unwrap();
    save_model(d.path(), &Model { effort: "high".into(), ..Default::default() }).unwrap();
    assert_eq!(std::fs::read_to_string(file(d.path())).unwrap(), "{");
    assert!(save_key(d.path(), Provider::OpenAi, "not a key", true).is_err());
    assert_eq!(check(Provider::OpenAi, "short"), Err(AiError::Key));
}
