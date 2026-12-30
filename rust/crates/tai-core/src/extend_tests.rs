//! Tests of `extend.rs` against a server on this PC. OpenAI itself is never asked.

use std::collections::HashSet;

use super::*;
use crate::decide::tests::server;
use crate::decide::Provider;
use crate::sort_log::ItemKind;
use crate::sorter::{Goal, Place};

fn message(v: Value) -> String {
    let thought = json!({ "type": "reasoning", "summary": [] });
    json!({ "status": "completed", "output": [thought, { "type": "message", "content": [{ "type": "output_text", "text": v.to_string() }] }] }).to_string()
}

fn left() -> Questions {
    let item = |id: i64, kind, name: &str| Asked { id, kind, name: name.into(), file: r"C:\Users\somebody\x.exe".into(), ..Default::default() };
    let mut items: Vec<Asked> = (0..20).map(|i| item(i, ItemKind::App, &format!("tool{i}"))).collect();
    items.push(item(20, ItemKind::Site, "wiki.example.org"));
    items.push(item(21, ItemKind::Site, "example.org"));
    let place = Place { goal: Goal { key: "dev".into(), category: 0 }, name: "Development".into(), about: "Coding tools".into() };
    Questions { items, apps: vec![place.clone()], sites: vec![place], ..Default::default() }
}

/// A request that asks what they are, not the one that thinks.
fn describes(b: &Value) -> bool {
    b["text"]["format"]["name"] == "found"
}

type Went = (Vec<Idea>, Result<(), AiError>);

/// Asks what the first 18 are, and then it thinks.
fn go(url: String, q: &mut Questions, stop: &AtomicBool) -> (Went, Vec<Step>) {
    let s = Service::at(Provider::OpenAi, url, vec![None], "sk-test-0123456789".into(), Duration::from_millis(10), Duration::from_secs(20)).once();
    let (steps, kept) = (Mutex::new(Vec::new()), Mutex::new(Vec::new()));
    let on = |x: Step| steps.lock().push(x);
    let units: Vec<Unit> = q.items.iter().take(18).enumerate().map(|(i, a)| Unit { lead: a, all: vec![i] }).collect();
    let went = describe(&s, &Model::default(), &units, MANY, &AtomicUsize::new(0), stop, &|v| kept.lock().extend(v), &on);
    for (i, what) in kept.into_inner() {
        q.items[i].what = Some(what);
    }
    if went.is_err() {
        return ((Vec::new(), went), steps.into_inner());
    }
    let shares = [Share { kind: RuleKind::App, name: "Development".into(), percent: 61 }];
    let r = think(&s, &Model::default(), q, &shares, stop, &on);
    let went = r.as_ref().map(|_| ()).map_err(|e| *e);
    ((r.unwrap_or_default(), went), steps.into_inner())
}

/// Something about everything but `tool3`.
fn found(b: &Value) -> (u16, &'static str, String) {
    let items: Value = serde_json::from_str(b["input"][0]["content"][0]["text"].as_str().unwrap()).unwrap();
    let one = |(id, x): (&String, &Value)| json!({ "id": id, "what": if x["process"] == "tool3" { "" } else { "Measures things." } });
    (200, "", message(json!({ "items": items["items"].as_object().unwrap().iter().map(one).collect::<Vec<_>>() })))
}

fn known(q: &Questions) -> usize {
    q.items.iter().filter(|a| a.what.as_ref().is_some_and(|w| !w.is_empty())).count()
}

#[test]
fn describes_and_thinks() {
    let (url, seen) = server(|_, b| {
        if describes(b) {
            return found(b);
        }
        (200, "", message(json!({ "categories": [{ "name": "Laboratory", "emoji": "\u{1F9EA}", "about": "Measuring", "why": "You measure a lot" }] })))
    });
    let mut q = left();
    let ((ideas, went), steps) = go(url, &mut q, &AtomicBool::new(false));
    assert_eq!(went, Ok(()));
    assert_eq!((ideas.len(), ideas[0].name.as_str(), ideas[0].about.as_str()), (1, "Laboratory", "Measuring"));
    assert_eq!((&steps[0], &steps[steps.len() - 1]), (&Step::Describe { done: 0, all: 18 }, &Step::Think));
    assert!(steps.contains(&Step::Describe { done: 18, all: 18 }));
    assert_eq!((known(&q), q.items[3].what.as_deref(), &q.items[20].what), (17, Some(""), &None), "not known is another thing than not asked");
    let seen = seen.lock();
    assert_eq!(seen.len(), 3);
    for (_, b) in seen.iter() {
        assert_eq!((&b["store"], &b["text"]["format"]["strict"]), (&json!(false), &json!(true)));
        assert!(b["tools"].is_null() && b["max_tool_calls"].is_null(), "a search costs money for every call");
    }
    let think = seen.iter().map(|s| &s.1).find(|b| !describes(b)).unwrap().to_string();
    assert!(think.contains("Development: 61 %") && think.contains("Measures things."));
    assert!(!format!("{seen:?}").contains("somebody"), "no path");
}

/// Several with one name are one question. What it refuses is asked for again with fewer: it can be one of them.
#[test]
fn with_fewer() {
    let no = json!({ "output": [{ "type": "message", "content": [{ "type": "refusal", "refusal": "no" }] }] }).to_string();
    let (url, seen) = server(move |_, b| if b.to_string().contains("tool5") { (200, "", no.clone()) } else { found(b) });
    let s = Service::at(Provider::OpenAi, url, vec![None], "sk-test-0123456789".into(), Duration::from_millis(10), Duration::from_secs(20)).once();
    let q = left();
    let units: Vec<Unit> = q.items[..6].iter().enumerate().map(|(i, a)| Unit { lead: a, all: vec![i, i + 6] }).collect();
    let ask = |size: usize| {
        let (kept, steps) = (Mutex::new(Vec::new()), Mutex::new(Vec::new()));
        let r = describe(&s, &Model::default(), &units, size, &AtomicUsize::new(5), &AtomicBool::new(false), &|v| kept.lock().extend(v), &|x| steps.lock().push(x));
        assert!(steps.lock().contains(&Step::Describe { done: 12, all: 12 }));
        let mut kept = kept.into_inner();
        kept.sort();
        (r, kept)
    };
    assert_eq!(ask(MANY), (Ok(()), Vec::new()));
    let what = ["Measures things.", "Measures things.", "Measures things.", "", "", ""];
    assert_eq!(ask(FEWER), (Ok(()), what.iter().enumerate().map(|(i, w)| (i, w.to_string())).collect()), "by place in what was asked");
    assert_eq!(seen.lock().len(), 3);
}

/// What OpenAI has counted, at the prices of the model.
#[test]
fn what_it_costs() {
    let count = |v: String| {
        let mut v: Value = serde_json::from_str(&v).unwrap();
        v["usage"] = json!({ "input_tokens": 1_000_000, "output_tokens": 100_000 });
        v.to_string()
    };
    let (url, _) = server(move |_, b| match describes(b) {
        true => (200, "", count(found(b).2)),
        _ => told_live(&[], (200, "", count(ideas().2))),
    });
    let s = Service::at(Provider::OpenAi, url, vec![None], "sk-test-0123456789".into(), Duration::from_millis(10), Duration::from_secs(20)).once();
    let (q, model, stop) = (left(), Model { id: "gpt-6.1-terra".into(), ..Default::default() }, AtomicBool::new(false));
    describe(&s, &model, &[Unit { lead: &q.items[0], all: vec![0] }], MANY, &AtomicUsize::new(0), &stop, &|_| {}, &|_| {}).unwrap();
    assert!((s.spent() - 1.5).abs() < 1e-9, "{}", s.spent());
    think(&s, &model, &q, &[], &stop, &|_| {}).unwrap();
    assert!((s.spent() - 3.0).abs() < 1e-9, "also when it is told bit by bit: {}", s.spent());
    // For a decision only what goes in.
    s.ask(&json!({ "model": "gpt-6-luna", "text": { "format": { "name": "found" } }, "input": [{ "content": [{ "text": "{\"items\":{}}" }] }] }), &stop).unwrap();
    assert!((s.spent() - 3.1).abs() < 1e-9, "{}", s.spent());
}

#[test]
fn when_nothing_comes_of_it() {
    // Nothing is missing.
    let (url, _) = server(|_, b| (200, "", message(if describes(b) { json!({ "items": [] }) } else { json!({ "categories": [] }) })));
    assert_eq!(go(url, &mut left(), &AtomicBool::new(false)).0, (Vec::new(), Ok(())));
    // A refusal, and an answer that was cut off.
    let refusal = json!({ "output": [{ "type": "message", "content": [{ "type": "refusal", "refusal": "no" }] }] });
    assert_eq!(text_of(&refusal), Err(AiError::Failed(200)));
    let cut = json!({ "status": "incomplete", "output": [{ "type": "message", "content": [{ "type": "output_text", "text": "{\"items\": [" }] }] });
    assert_eq!(text_of(&cut), Err(AiError::Failed(200)));
    let (url, seen) = server(|_, _| (401, "", "{}".into()));
    assert_eq!(go(url, &mut left(), &AtomicBool::new(false)).0, (Vec::new(), Err(AiError::Key)));
    assert!(seen.lock().len() <= 3);
}

/// It has been paid for.
#[test]
fn what_was_found_is_kept() {
    // Only the first request is answered, for the others there is no credit.
    let (url, _) = server(move |_, b| if b.to_string().contains("tool0") { found(b) } else { (429, "", r#"{"error":{"code":"insufficient_quota"}}"#.to_string()) });
    let mut q = left();
    assert_eq!(go(url, &mut q, &AtomicBool::new(false)).0, (Vec::new(), Err(AiError::Quota)));
    assert_eq!(known(&q), 11);
}

#[test]
fn the_chosen_model_is_asked() {
    let model = Model { id: "gpt-6.3-astra".into(), effort: "high".into() }.known();
    let q = left();
    let units = [Unit { lead: &q.items[0], all: vec![0] }];
    let of = |b: Value| (b["model"].as_str().unwrap().to_string(), b["reasoning"]["effort"].as_str().unwrap().to_string());
    assert_eq!(of(describe_body(&model.id, &units)), ("gpt-6.3-astra".into(), "low".into()));
    assert_eq!(of(think_body(&model, &q, &[], SEEN)), ("gpt-6.3-astra".into(), "high".into()));
}

#[test]
fn only_what_is_offered() {
    assert_eq!(Model::default().known(), Model::default(), "the usual one is offered");
    let terra = || Model { id: "gpt-6.1-terra".into(), effort: "low".into() };
    assert_eq!(terra().known(), terra());
    assert_eq!(Model { id: "gpt-9".into(), ..terra() }.known(), Model { effort: "low".into(), ..Default::default() });
    assert_eq!(Model { effort: "max".into(), ..terra() }.known(), Model { effort: "medium".into(), ..terra() });
    let part: Model = serde_json::from_str(r#"{"id":"gpt-6.1-terra"}"#).unwrap();
    assert_eq!(part.known(), Model { effort: "medium".into(), ..terra() });
}

const EVENTS: &str = "Content-Type: text/event-stream; charset=utf-8\r\n";

/// The same answer, told while it is worked on.
fn told_live(before: &[Value], (status, _, answer): (u16, &'static str, String)) -> (u16, &'static str, String) {
    let answer: Value = serde_json::from_str(&answer).unwrap();
    let text = answer["output"].as_array().unwrap().last().unwrap()["content"][0]["text"].as_str().unwrap().to_string();
    let (a, b) = text.split_at(text.len() / 2);
    let write = |t: &str| json!({ "type": "response.output_text.delta", "delta": t });
    let all = before.iter().cloned().chain([write(a), write(b), json!({ "type": "response.completed", "response": answer })]);
    (status, EVENTS, all.map(|e| format!("event: {}\ndata: {e}\n\n", e["type"].as_str().unwrap())).collect())
}

fn ideas() -> (u16, &'static str, String) {
    (200, "", message(json!({ "categories": [{ "name": "Laboratory", "emoji": "", "about": "", "why": "" }] })))
}

#[test]
fn it_can_be_watched() {
    let (url, seen) = server(|_, b| {
        if describes(b) {
            return told_live(&[], found(b));
        }
        told_live(&[json!({ "type": "response.reasoning_summary_text.delta", "delta": "Many tools." })], ideas())
    });
    let mut q = left();
    let ((new, went), steps) = go(url, &mut q, &AtomicBool::new(false));
    assert_eq!((new.len(), went, known(&q)), (1, Ok(()), 17));
    assert!(seen.lock().iter().all(|s| s.1["stream"] == true && s.1["reasoning"]["summary"].is_string() != describes(&s.1)));
    let mut asked = Vec::new();
    for part in 0..2 {
        let mine: Vec<&Step> = steps.iter().filter(|s| matches!(s, Step::Ask { part: p, .. } | Step::Write { part: p } | Step::Over { part: p } if *p == part)).collect();
        let Step::Ask { items, .. } = mine[0] else { panic!("{mine:?}") };
        assert_eq!(mine[1..], [&Step::Write { part }, &Step::Over { part }]);
        asked.extend(items.clone());
    }
    asked.sort_by_key(|x| x.1);
    assert_eq!(asked, (0..18).map(|i| (ItemKind::App, i)).collect::<Vec<_>>());
    let after = &steps[steps.iter().position(|s| *s == Step::Think).unwrap() + 1..];
    let (mut thought, mut text) = (String::new(), String::new());
    for s in after {
        match s {
            Step::Thought { text: t } => thought += t,
            Step::Text { text: t } => text += t,
            other => panic!("{other:?}"),
        }
    }
    assert_eq!((thought.as_str(), serde_json::from_str::<Value>(&text).unwrap()["categories"][0]["name"].as_str()), ("Many tools.", Some("Laboratory")));
}

/// An organization that is not verified: the same without the thoughts, or in one piece.
#[test]
fn an_account_that_may_not_watch() {
    let no = |param: &str, what: &str| (400, "", json!({ "error": { "message": format!("Your organization must be verified to {what}."), "param": param, "code": "unsupported_value" } }).to_string());
    let (url, seen) = server(move |_, b| match (describes(b), b["reasoning"]["summary"].is_string()) {
        (true, _) => found(b),
        (_, true) => no("reasoning.summary", "generate reasoning summaries"),
        _ => told_live(&[], ideas()),
    });
    let mut q = left();
    let ((new, went), steps) = go(url, &mut q, &AtomicBool::new(false));
    assert_eq!((new.len(), went, known(&q), seen.lock().len()), (1, Ok(()), 17, 4));
    assert_eq!(steps.iter().filter(|s| **s == Step::Closed).count(), 1);
    let (url, seen) = server(move |_, b| match (b["stream"] == true, describes(b)) {
        (true, _) => no("stream", "stream this model"),
        (_, true) => found(b),
        _ => ideas(),
    });
    let mut q = left();
    let ((new, went), steps) = go(url, &mut q, &AtomicBool::new(false));
    assert_eq!((new.len(), went, known(&q)), (1, Ok(()), 17));
    assert_eq!(steps.iter().filter(|s| **s == Step::Closed).count(), 1);
    let seen = seen.lock();
    assert!(seen.iter().filter(|s| !describes(&s.1)).all(|s| s.1["stream"].is_null() && s.1["reasoning"]["summary"].is_null()), "it is asked once, without both");
    // Something else is wrong with it: asked once.
    let (url, seen) = server(|_, b| if describes(b) { found(b) } else { (400, "", r#"{"error":{"message":"bad schema","param":"text"}}"#.into()) });
    assert_eq!((go(url, &mut left(), &AtomicBool::new(false)).0, seen.lock().len()), ((Vec::new(), Err(AiError::Failed(400))), 3));
}

/// It goes wrong after it has begun.
#[test]
fn a_failure_in_the_middle() {
    let fail = |code: &str| (200, EVENTS, format!("data: {}\n\n", json!({ "type": "response.failed", "response": { "error": { "code": code, "message": "x" } } })));
    let (url, _) = server(move |_, b| if describes(b) { found(b) } else { fail("insufficient_quota") });
    let mut q = left();
    assert_eq!((go(url, &mut q, &AtomicBool::new(false)).0, known(&q)), ((Vec::new(), Err(AiError::Quota)), 17));
    let (url, _) = server(move |_, b| if describes(b) { fail("invalid_prompt") } else { ideas() });
    let ((new, went), steps) = go(url, &mut left(), &AtomicBool::new(false));
    assert_eq!((new.len(), went), (0, Err(AiError::Failed(400))));
    let count = |f: fn(&Step) -> bool| steps.iter().filter(|s| f(s)).count();
    assert_eq!(count(|s| matches!(s, Step::Ask { .. })), count(|s| matches!(s, Step::Over { .. })), "none is left as if it were still asked");
}

/// The same is asked again: the words of the first answer are forgotten.
#[test]
fn it_begins_again() {
    let half = |t: &str| format!("data: {}\n\n", json!({ "type": "response.output_text.delta", "delta": t }));
    let fail = format!("data: {}\n\n", json!({ "type": "response.failed", "response": { "error": { "code": "server_error", "message": "x" } } }));
    let (first, again) = (Mutex::new(HashSet::new()), format!("{}{}{fail}", half("{\"categories\": [{\"name\": \"Wro"), half("ng\"")));
    let (url, _) = server(move |_, b| {
        if first.lock().insert(b.to_string()) {
            return (200, EVENTS, again.clone());
        }
        told_live(&[], if describes(b) { found(b) } else { ideas() })
    });
    let mut q = left();
    let ((new, went), steps) = go(url, &mut q, &AtomicBool::new(false));
    assert_eq!((new.len(), went, known(&q)), (1, Ok(()), 17));
    for part in 0..2 {
        let mine: Vec<&Step> = steps.iter().filter(|s| matches!(s, Step::Write { part: p } | Step::Again { part: p } if *p == part)).collect();
        assert_eq!(mine, [&Step::Write { part }, &Step::Again { part }, &Step::Write { part }]);
    }
    let last = steps.iter().rposition(|s| *s == Step::Think).unwrap();
    assert_eq!(steps.iter().filter(|s| **s == Step::Think).count(), 2);
    let text: String = steps[last..].iter().filter_map(|s| if let Step::Text { text } = s { Some(text.as_str()) } else { None }).collect();
    assert!(serde_json::from_str::<Value>(&text).is_ok(), "{text}");
}

/// The key may not use the model that thinks: what was said until then stays.
#[test]
fn a_model_that_is_not_allowed() {
    let no = || (404, "", r#"{"error":{"code":"model_not_found"}}"#.to_string());
    let (url, seen) = server(move |_, _| no());
    assert_eq!(go(url, &mut left(), &AtomicBool::new(false)).0, (Vec::new(), Err(AiError::Model)));
    assert!(seen.lock().iter().all(|s| describes(&s.1)), "it does not think after that");
    let (url, _) = server(move |_, b| if describes(b) { found(b) } else { no() });
    let mut q = left();
    assert_eq!((go(url, &mut q, &AtomicBool::new(false)).0, known(&q)), ((Vec::new(), Err(AiError::Model)), 17));
}
