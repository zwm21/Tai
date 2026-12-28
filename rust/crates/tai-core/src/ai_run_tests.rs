//! Tests of `ai_run.rs` against servers on this PC: one decides, one writes.

use serde_json::{json, Value};

use super::*;
use crate::decide::tests::{server, Seen};
use crate::decide::Provider;
use crate::rules::RuleKind;
use crate::sorter::{Goal, Place};

fn item(id: i64, kind: ItemKind, name: &str) -> Asked {
    Asked { id, kind, name: name.into(), ..Default::default() }
}

const APP: ItemKind = ItemKind::App;
const SITE: ItemKind = ItemKind::Site;

fn questions(items: Vec<Asked>) -> Questions {
    let place = |key: &str, name: &str| Place { goal: Goal { key: key.into(), category: 0 }, name: name.into(), about: String::new() };
    let places = vec![place("dev", "Development"), place("media", "Video")];
    Questions { items, apps: places.clone(), sites: places, local: Some(Goal { key: "dev".into(), category: 0 }), rest: Goal { key: "rest".into(), category: 0 }, last: false }
}

/// Decides by what it is told: `Development` for "code", `Video` for "film", `Laboratory` for "lab" once there is one.
fn decides(b: &Value) -> String {
    let items = &b["input"][0]["content"][1]["data"]["items"];
    let one = |q: &Value| {
        let facts = items[q["name"].as_str().unwrap()].to_string();
        let there = |name: &str| q["choices"].as_array().unwrap().iter().any(|c| c["value"] == name);
        let (choice, chance) = match () {
            _ if facts.contains("code") => ("Development", 0.9),
            _ if facts.contains("film") => ("Video", 0.8),
            _ if facts.contains("lab") && there("Laboratory") => ("Laboratory", 0.95),
            _ if facts.contains("lab") && there("none of these") => ("none of these", 0.9),
            _ if there("cannot be told") => ("cannot be told", 0.9),
            _ => ("Video", 0.2),
        };
        json!({ "type": "choice", "name": q["name"], "choice": choice, "probabilities": [{ "value": choice, "probability": chance }] })
    };
    json!({ "answers": b["questions"].as_array().unwrap().iter().map(one).collect::<Vec<_>>() }).to_string()
}

fn message(v: Value) -> String {
    json!({ "output": [{ "type": "message", "content": [{ "type": "output_text", "text": v.to_string() }] }] }).to_string()
}

fn describes(b: &Value) -> bool {
    b["text"]["format"]["name"] == "found"
}

fn names(b: &Value) -> Vec<String> {
    let input: Value = serde_json::from_str(b["input"][0]["content"][0]["text"].as_str().unwrap()).unwrap();
    let name = |x: &Value| x["process"].as_str().or(x["domain"].as_str()).unwrap().to_string();
    input["items"].as_object().unwrap().values().map(name).collect()
}

/// Knows "early", and nothing else.
fn writes(b: &Value) -> (u16, &'static str, String) {
    if !describes(b) {
        return (200, "", message(json!({ "categories": [{ "name": "Laboratory", "emoji": "", "about": "lab", "why": "w" }] })));
    }
    let what = |n: &String| if n.contains("early") { "A lab program." } else { "" };
    let items: Vec<Value> = names(b).iter().enumerate().map(|(i, n)| json!({ "id": format!("i{i}"), "what": what(n) })).collect();
    (200, "", message(json!({ "items": items })))
}

struct Went {
    result: Result<(), Wrong>,
    news: Vec<News>,
}

impl Went {
    /// The answer for each one: its category, and how likely.
    fn answers(&self) -> Vec<(i64, String, u8)> {
        let mut v: Vec<(i64, String, u8)> = Vec::new();
        for d in self.news.iter().filter_map(|n| if let News::Decided { items } = n { Some(items) } else { None }).flatten() {
            assert!(!v.iter().any(|x| x.0 == d.id), "one answer for each: {}", d.id);
            v.push((d.id, d.goal.as_ref().unwrap().key.clone(), d.percent));
        }
        v.sort();
        v
    }

    fn steps(&self) -> Vec<&Step> {
        self.news.iter().filter_map(|n| if let News::At(s) = n { Some(s) } else { None }).collect()
    }
}

fn service(url: String) -> Service {
    Service::at(Provider::OpenAi, url, vec![None], "sk-test-0123456789".into(), Duration::from_millis(10), Duration::from_secs(20))
}

fn go(decide: String, writer: Option<String>, q: Questions, known: &Known, stop: &AtomicBool) -> Went {
    go_on(decide, writer, q, known, stop, false)
}

fn go_on(decide: String, writer: Option<String>, q: Questions, known: &Known, stop: &AtomicBool, thought: bool) -> Went {
    let (s, writer, news) = (service(decide), writer.map(|w| service(w).once()), Mutex::new(Vec::new()));
    let run = Run {
        s: &s,
        writer: writer.as_ref(),
        model: &Model::default(),
        thought,
        known,
        stop,
        about: &|_| Default::default(),
        name: &|d| if d.ends_with(".inside.org") { Name::Local } else { Name::Public(d.trim_start_matches("gone.").to_string()) },
        page: &|host| host.starts_with("page").then(|| "All about film".to_string()),
        on: &|n| news.lock().push(n),
        works: AtomicBool::new(false),
        parts: AtomicUsize::new(0),
        spent: Mutex::new(0.0),
        rest: AtomicUsize::new(0),
    };
    let dress = |ideas: Vec<Idea>| Ok(ideas.into_iter().map(|i| Idea { key: format!("ai:{}", i.name), ..i }).collect());
    let result = run.go(q, &[Share { kind: RuleKind::App, name: "Development".into(), percent: 61 }], &dress);
    Went { result, news: news.into_inner() }
}

fn some() -> Questions {
    questions(vec![
        item(1, APP, "code"),
        item(2, APP, "early"),
        item(3, SITE, "git.inside.org"),
        item(4, SITE, "page.example.org"),
        item(5, APP, "late"),
        item(6, APP, "xq17"),
        item(7, APP, "labtool"),
        item(8, SITE, "gone.early.org"),
        item(9, SITE, "early.org"),
        item(10, SITE, "nothing.org"),
    ])
}

fn asked(seen: &Seen) -> Vec<Vec<String>> {
    seen.lock().iter().filter(|s| describes(&s.1)).map(|s| names(&s.1)).collect()
}

#[test]
fn everything_in_one_run() {
    let (decide, decisions) = server(|_, b| (200, "", decides(b)));
    let (writer, seen) = server(|_, b| writes(b));
    let known = Known::default();
    let went = go(decide.clone(), Some(writer.clone()), some(), &known, &AtomicBool::new(false));
    assert_eq!(went.result, Ok(()));
    let lab = "ai:Laboratory";
    let want = [(1, "dev", 90), (2, lab, 95), (3, "dev", 100), (4, "media", 80), (5, "rest", 0), (6, "rest", 0), (7, lab, 95), (8, lab, 95), (9, lab, 95), (10, "rest", 0)];
    assert_eq!(went.answers(), want.map(|(id, k, p)| (id, k.to_string(), p)));
    // What it does, in this order.
    let mut order: Vec<&str> = went.steps().iter().filter_map(|s| Some(match s {
        Step::Decide { .. } => "decide",
        Step::Pages { .. } => "pages",
        Step::Describe { .. } => "describe",
        Step::Think => "think",
        _ => return None,
    })).collect();
    order.dedup();
    assert_eq!(order, ["decide", "pages", "decide", "describe", "think", "decide"]);
    // Two of them have one name for the service: that is one question.
    assert_eq!(asked(&seen), [vec!["early", "late", "xq17", "early.org", "nothing.org"]]);
    let all = format!("{:?}{:?}", seen.lock(), decisions.lock());
    assert!(!all.contains("inside.org") && !all.contains("gone."), "what stays here");
    let found: HashMap<i64, String> = went.news.iter().filter_map(|n| if let News::Found { found } = n { Some(found) } else { None }).flatten().map(|f| (f.1, f.2.clone())).collect();
    assert_eq!((found[&4].as_str(), found[&8].as_str(), found[&10].as_str(), found.len()), ("All about film", "A lab program.", "", 7));

    // Once more: nothing is paid for twice.
    let (n, before) = (seen.lock().len(), decisions.lock().len());
    let went = go(decide.clone(), Some(writer.clone()), some(), &known, &AtomicBool::new(false));
    assert_eq!((went.result, went.answers().len()), (Ok(()), 10));
    assert_eq!((asked(&seen).len(), seen.lock().len()), (1, n + 1), "it only thinks");
    assert!(decisions.lock().len() - before <= 3);
    // Another model can know something.
    known.missed.lock().clear();
    go(decide, Some(writer), some(), &known, &AtomicBool::new(false));
    assert_eq!(asked(&seen)[1..], [vec!["late", "xq17", "nothing.org"]]);
}

/// Two websites that are gone have one name for the service, but each has its own titles.
#[test]
fn titles_stay_with_their_website() {
    let (decide, _) = server(|_, b| (200, "", decides(b)));
    let (writer, seen) = server(|_, b| writes(b));
    let titled = |id, name: &str, title: &str| Asked { pages: vec![title.into()], ..item(id, SITE, name) };
    let q = questions(vec![titled(1, "gone.xq.org", "First"), titled(2, "xq.org", "Second"), titled(3, "gone.gone.xq.org", "First")]);
    assert_eq!(go(decide, Some(writer), q, &Known::default(), &AtomicBool::new(false)).result, Ok(()));
    let body = seen.lock().iter().find(|s| describes(&s.1)).unwrap().1.clone();
    let input: Value = serde_json::from_str(body["input"][0]["content"][0]["text"].as_str().unwrap()).unwrap();
    let mut pages: Vec<String> = input["items"].as_object().unwrap().values().map(|i| i["pages"].to_string()).collect();
    pages.sort();
    assert_eq!(pages, [r#"["First"]"#, r#"["Second"]"#]);
}

/// Only a key of Jev: nobody writes, and everything has an answer all the same.
#[test]
fn without_a_writer() {
    let (decide, _) = server(|_, b| (200, "", decides(b)));
    let went = go(decide, None, some(), &Known::default(), &AtomicBool::new(false));
    assert_eq!((went.result, went.answers().len()), (Ok(()), 10));
    assert!(!went.steps().iter().any(|s| matches!(s, Step::Describe { .. } | Step::Think)));
}

/// What the library has thought of is better than the rest, and what a model finds is better than both.
#[test]
fn the_guess_of_the_library() {
    let (decide, seen) = server(|_, b| (200, "", decides(b)));
    let guess = |id: i64, name: &str| Asked { guess: Some(Goal { key: "media".into(), category: 0 }), ..item(id, APP, name) };
    let q = questions(vec![guess(1, "xq17"), item(2, APP, "xq18"), guess(3, "code"), guess(4, "labtool"), item(5, APP, "labtool2")]);
    let went = go(decide, None, q, &Known::default(), &AtomicBool::new(false));
    let v: Vec<Decided> = went.news.into_iter().filter_map(|n| if let News::Decided { items } = n { Some(items) } else { None }).flatten().collect();
    let of = |id: i64| v.iter().find(|d| d.id == id).map(|d| (d.goal.as_ref().unwrap().key.as_str(), d.by, d.nothing)).unwrap();
    assert_eq!((of(1), of(2)), (("media", By::Library, Some(Nothing::Unknown)), ("rest", By::Rest, Some(Nothing::Unknown))));
    assert_eq!((of(3), of(4).1, of(5)), (("dev", By::Ai, None), By::Library, ("rest", By::Rest, Some(Nothing::Other))));
    assert!(!format!("{:?}", seen.lock()).contains("rest"), "no model can choose it");
}

/// What is known by then is of use, and the rest can be asked again.
#[test]
fn the_credit_ends() {
    let (decide, _) = server(|_, b| (200, "", decides(b)));
    // "early" and 11 others are answered, then there is no credit.
    let (writer, _) = server(|_, b| if names(b).iter().any(|n| n == "early") { writes(b) } else { (429, "", r#"{"error":{"code":"insufficient_quota"}}"#.into()) });
    let known = Known::default();
    let q = || {
        let mut items = vec![item(1, APP, "early"), item(2, APP, "labtool"), item(3, APP, "film")];
        items.extend((10..30).map(|i| item(i, APP, &format!("xq{i}"))));
        questions(items)
    };
    let went = go(decide.clone(), Some(writer), q(), &known, &AtomicBool::new(false));
    assert_eq!(went.result, Err(Wrong { error: AiError::Quota, writer: true }));
    assert_eq!(went.answers().iter().map(|a| a.0).collect::<Vec<_>>(), [3], "those that are not clear stay open, and those that fit nowhere yet");
    // With credit again it goes on.
    let (writer, seen) = server(|_, b| writes(b));
    let rest = questions(q().items.into_iter().filter(|a| a.id != 3).collect());
    let went = go(decide, Some(writer), rest, &known, &AtomicBool::new(false));
    assert_eq!((went.result, went.answers().len()), (Ok(()), 22));
    assert_eq!(went.answers()[0].1, "ai:Laboratory");
    assert_eq!(asked(&seen).concat(), (21..30).map(|i| format!("xq{i}")).collect::<Vec<_>>(), "the others are paid for already");
}

#[test]
fn a_bad_answer_is_not_the_end() {
    // The service takes no request with "xq17".
    let bad = |b: &Value| b.to_string().contains("xq17");
    let (decide, _) = server(move |_, b| if bad(b) { (400, "", "{}".into()) } else { (200, "", decides(b)) });
    let (writer, _) = server(|_, b| writes(b));
    let mut q = some();
    q.items.extend((20..60).map(|i| item(i, APP, &format!("code{i}"))));
    let went = go(decide, Some(writer), q, &Known::default(), &AtomicBool::new(false));
    assert_eq!(went.result, Ok(()));
    let v = went.answers();
    assert_eq!(v.len(), 50);
    assert_eq!(v.iter().filter(|a| a.1 == "rest").map(|a| a.0).collect::<Vec<_>>(), [5, 6, 10], "all the others have a category of their own");
    // The key is wrong: that is the end. The local one needs none.
    let (decide, seen) = server(|_, _| (401, "", "{}".into()));
    let went = go(decide, None, some(), &Known::default(), &AtomicBool::new(false));
    assert_eq!((went.result, went.answers(), seen.lock().len()), (Err(own(AiError::Key)), vec![(3, "dev".to_string(), 100)], 1));
}

fn apps(name: &str, n: i64) -> Vec<Asked> {
    (100..100 + n).map(|i| item(i, APP, &format!("{name}{i}"))).collect()
}

/// Nobody was asked about what has no answer then: it is no reason to pay for more.
#[test]
fn the_service_breaks_down() {
    for good in [0, 2] {
        let (decide, _) = server(move |n, b| if n < good { (200, "", decides(b)) } else { (400, "", "{}".into()) });
        let (writer, seen) = server(|_, b| writes(b));
        let mut q = questions(apps("code", 100));
        q.items.insert(0, item(3, SITE, "git.inside.org"));
        let went = go(decide, Some(writer), q, &Known::default(), &AtomicBool::new(false));
        assert_eq!((went.result, seen.lock().len()), (Err(own(AiError::Failed(400))), 0));
        assert_eq!(went.answers().first(), Some(&(3, "dev".to_string(), 100)));
        assert_eq!(went.answers().len() > 1, good > 0, "what was answered stays");
    }
}

/// Also at the very end, with only a few left: they are not put to the rest because of it.
#[test]
fn the_service_breaks_down_at_the_end() {
    let went = |status: u16, good: usize, bad: &'static str, n: i64| {
        let (decide, _) = server(move |i, b| if i >= good && b.to_string().contains(bad) { (status, "", "{}".into()) } else { (200, "", decides(b)) });
        let went = go(decide, None, questions(apps("xq", n)), &Known::default(), &AtomicBool::new(false));
        (went.result, went.answers().into_iter().map(|a| a.1).collect::<Vec<_>>())
    };
    let done = |n: usize| (Ok(()), vec!["rest".to_string(); n]);
    assert_eq!(went(500, 1, "", 3), (Err(own(AiError::Failed(500))), Vec::new()));
    // It is one of them, or it does not take them: also when it is asked about alone, and when it is the only one there is.
    assert_eq!((went(500, 0, "xq101", 3), went(500, 0, "xq110", 11), went(500, 0, "xq100", 1)), (done(3), done(11), done(1)));
    assert_eq!((went(400, 1, "xq", 3), went(400, 0, "xq100", 1)), (done(3), done(1)));
}

/// What nobody was asked about gets no guess: it can go on.
#[test]
fn the_writer_breaks_down() {
    let (decide, _) = server(|_, b| (200, "", decides(b)));
    let (writer, seen) = server(|n, b| if n < 2 { writes(b) } else { (400, "", "{}".into()) });
    let known = Known::default();
    let q = || questions(apps("xq", 60));
    let went = go(decide.clone(), Some(writer), q(), &known, &AtomicBool::new(false));
    assert_eq!((went.result, went.answers()), (Err(Wrong { error: AiError::Failed(400), writer: true }), Vec::new()));
    assert!(!went.steps().contains(&&Step::Think) && seen.lock().len() < 30);
    let first: Vec<String> = asked(&seen)[..2].concat();
    let (writer, seen) = server(|_, b| writes(b));
    let went = go(decide, Some(writer), q(), &known, &AtomicBool::new(false));
    assert_eq!((went.result, went.answers().len()), (Ok(()), 60));
    let then = asked(&seen).concat();
    assert!(then.len() == 36 && !then.iter().any(|n| first.contains(n)), "nothing is paid for twice");
}

/// The model does not want to say anything about a few, or there is no answer: the others are done all the same.
#[test]
fn a_few_without_an_answer() {
    let refusal = || json!({ "output": [{ "type": "message", "content": [{ "type": "refusal", "refusal": "no" }] }] }).to_string();
    for (status, thinks) in [(200, true), (400, true), (200, false)] {
        let (decide, _) = server(|_, b| (200, "", decides(b)));
        let (writer, seen) = server(move |_, b| if describes(b) || !thinks { (status, "", refusal()) } else { writes(b) });
        let went = go(decide, Some(writer), some(), &Known::default(), &AtomicBool::new(false));
        assert_eq!((went.result, went.answers().len()), (Ok(()), 10), "{status} {thinks}");
        assert_eq!(went.answers()[6].1, if thinks { "ai:Laboratory" } else { "rest" });
        assert_eq!(went.news.iter().any(|n| matches!(n, News::Ideas { .. })), thinks);
        assert!(seen.lock().len() <= 6);
    }
    // Also when it refuses many.
    let (decide, _) = server(|_, b| (200, "", decides(b)));
    let (writer, _) = server(move |_, b| if describes(b) { (200, "", refusal()) } else { writes(b) });
    let went = go(decide, Some(writer), questions(apps("xq", 60)), &Known::default(), &AtomicBool::new(false));
    assert_eq!((went.result, went.answers().len()), (Ok(()), 60));
}

/// One of them makes its request fail, and there is only this one: the others are asked for again without it.
#[test]
fn one_that_cannot_be_asked() {
    for n in [9, 12, 24] {
        let (decide, _) = server(|_, b| (200, "", decides(b)));
        let (writer, seen) = server(|_, b| if describes(b) && names(b).iter().any(|n| n == "early103" || n == "early115") { (400, "", "{}".into()) } else { writes(b) });
        let went = go(decide, Some(writer), questions(apps("early", n)), &Known::default(), &AtomicBool::new(false));
        assert_eq!((went.result, went.answers().len()), (Ok(()), n as usize));
        let known = went.answers().iter().filter(|a| a.1 == "ai:Laboratory").count();
        assert_eq!(known, n as usize - if n > 12 { 8 } else { 4 }, "{:?}", asked(&seen));
    }
}

/// A refusal is an answer: the same is not paid for twice.
#[test]
fn a_refusal_is_paid_for_once() {
    let refusal = json!({ "output": [{ "type": "message", "content": [{ "type": "refusal", "refusal": "no" }] }] }).to_string();
    let (decide, _) = server(|_, b| (200, "", decides(b)));
    let (writer, seen) = server(move |_, b| if describes(b) { (200, "", refusal.clone()) } else { writes(b) });
    let went = go(decide, Some(writer), questions(apps("xq", 3)), &Known::default(), &AtomicBool::new(false));
    assert_eq!((went.result, went.answers().len(), asked(&seen).len()), (Ok(()), 3, 1));
}

/// What the model has said is used, although it broke off.
#[test]
fn what_it_said_is_used() {
    let (decide, _) = server(|_, b| (200, "", decides(b)));
    let film = |b: &Value| (200, "", message(json!({ "items": (0..names(b).len()).map(|i| json!({ "id": format!("i{i}"), "what": "Plays a film." })).collect::<Vec<_>>() })));
    let (writer, _) = server(move |_, b| if names(b).iter().any(|n| n == "xq100") { film(b) } else { (429, "", r#"{"error":{"code":"insufficient_quota"}}"#.into()) });
    let went = go(decide, Some(writer), questions(apps("xq", 40)), &Known::default(), &AtomicBool::new(false));
    assert_eq!(went.result, Err(Wrong { error: AiError::Quota, writer: true }));
    assert_eq!(went.answers().iter().map(|a| a.1.as_str()).collect::<Vec<_>>(), ["media"; 12]);
}

/// It goes on with a run that was stopped in the last part.
#[test]
fn it_thinks_only_once() {
    let (decide, _) = server(|_, b| (200, "", decides(b)));
    let (writer, seen) = server(|_, b| writes(b));
    let went = go_on(decide, Some(writer), some(), &Known::default(), &AtomicBool::new(false), true);
    assert_eq!((went.result, went.answers().len()), (Ok(()), 10));
    assert!(seen.lock().iter().all(|s| describes(&s.1)));
}

#[test]
fn a_stop() {
    let stop = std::sync::Arc::new(AtomicBool::new(false));
    let end = stop.clone();
    let (decide, _) = server(|_, b| (200, "", decides(b)));
    let (writer, seen) = server(move |_, b| {
        end.store(true, Ordering::Relaxed);
        writes(b)
    });
    let known = Known::default();
    let went = go(decide, Some(writer), some(), &known, &stop);
    assert_eq!((went.result, seen.lock().len()), (Ok(()), 1));
    assert_eq!(known.text(&item(2, APP, "early")).as_deref(), Some("A lab program."), "it is paid for");
}
