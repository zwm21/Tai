//! Tests of `chat.rs` against a server on this PC. No service is ever asked.

use std::time::Duration;

use super::*;
use crate::decide::tests::{all, app, questions, server, site, Seen};
use crate::decide::{check_own, own_models, By, Provider, Service};
use crate::extend::{describe, think, Model, Step, Unit};

/// What a model writes, in one piece.
fn said(content: &str) -> String {
    json!({ "choices": [{ "index": 0, "message": { "role": "assistant", "content": content }, "finish_reason": "stop" }] }).to_string()
}

const LIVE: &str = "Content-Type: text/event-stream\r\n";

/// The same bit by bit, with comments between.
fn told(parts: &[Value]) -> String {
    let one = |delta: &Value| format!(": keep-alive\n\ndata: {}\n\n", json!({ "choices": [{ "index": 0, "delta": delta, "finish_reason": null }] }));
    let end = json!({ "choices": [{ "index": 0, "delta": {}, "finish_reason": "stop" }] });
    format!("{}data: {end}\n\ndata: {}\n\ndata: [DONE]\n\n", parts.iter().map(one).collect::<String>(), json!({ "choices": [], "usage": { "total_tokens": 9 } }))
}

fn input(b: &Value) -> Value {
    serde_json::from_str(b["messages"][1]["content"].as_str().unwrap()).unwrap()
}

/// `choice` for every item.
fn decided(b: &Value, choice: &str, percent: Value) -> String {
    let one = |id: &String| json!({ "id": id, "choice": choice, "percent": percent });
    json!({ "answers": input(b)["items"].as_object().unwrap().keys().map(one).collect::<Vec<_>>() }).to_string()
}

fn service(url: String, form: Option<u8>) -> Service {
    let s = Service::at(Provider::Custom, url, vec![None], "own-key-0123456789".into(), Duration::from_millis(10), Duration::from_secs(20));
    s.once().with(Form::new("some-model", false, form))
}

fn bodies(seen: &Seen) -> Vec<Value> {
    seen.lock().iter().map(|s| s.1.clone()).collect()
}

#[test]
fn where_it_is() {
    let of = |typed: &str| addresses(typed).join(" ");
    for (typed, want) in [
        ("https://api.deepseek.com", "https://api.deepseek.com/v1/chat/completions https://api.deepseek.com/chat/completions"),
        (" https://api.moonshot.cn/v1/ ", "https://api.moonshot.cn/v1/chat/completions"),
        ("https://open.bigmodel.cn/api/paas/v4", "https://open.bigmodel.cn/api/paas/v4/chat/completions"),
        ("open.bigmodel.cn", "https://open.bigmodel.cn/api/paas/v4/chat/completions"),
        ("https://ark.cn-beijing.volces.com", "https://ark.cn-beijing.volces.com/api/v3/chat/completions"),
        ("https://dashscope.aliyuncs.com/compatible-mode/v1", "https://dashscope.aliyuncs.com/compatible-mode/v1/chat/completions"),
        ("https://generativelanguage.googleapis.com/v1beta/openai/", "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions"),
        ("https://x.example/openai/v1/chat/completions?api-version=2", "https://x.example/openai/v1/chat/completions?api-version=2"),
        ("https://x.example/v1/models", "https://x.example/v1/chat/completions"),
        ("localhost:11434", "http://localhost:11434/v1/chat/completions http://localhost:11434/chat/completions"),
        ("192.168.1.9:1234/v1", "http://192.168.1.9:1234/v1/chat/completions"),
        ("[::1]:1234/v1", "http://[::1]:1234/v1/chat/completions"),
        ("api.example.com/v1", "https://api.example.com/v1/chat/completions"),
        ("", ""),
        ("ftp://x.example", ""),
        ("not an address", ""),
    ] {
        assert_eq!(of(typed), want, "{typed}");
    }
    assert_eq!(models_at("https://x.example/v1/chat/completions?a=1"), "https://x.example/v1/models");
    assert!(["localhost", "nas", "10.0.0.2", "[::1]", "pc.local"].iter().all(|h| is_near(h)) && !is_near("api.example.com") && !is_near("8.8.8.8"));
    // A key goes only to where it was entered for.
    let own = Own { url: "https://api.example.com/v1".into(), model: "m".into(), endpoint: "x".into(), form: 0 };
    assert!(own.is_at("api.example.com") && !own.is_at("https://api.example.org/v1") && !own.is_at("https://api.example.com:81/v1") && !own.is_at(""));
}

#[test]
fn it_decides() {
    let (url, seen) = server(|_, b| (200, LIVE, told(&[json!({ "role": "assistant", "content": "" }), json!({ "content": decided(b, "Games (2)", json!(91)) })])));
    let mut q = questions((0..23).map(|i| app(i, &format!("p{i}"))).collect());
    q.items.push(site(40, "example.org"));
    let (r, v) = all(&service(url, None), &q);
    assert_eq!((r, v.len()), (Ok(()), 24));
    assert_eq!((v[5].goal.as_ref().unwrap().category, v[5].percent, v[5].sure, v[5].by), (7, 91, true, By::Ai));
    assert_eq!(v[23].goal, None, "a category of the programs is none for a website");
    let seen = seen.lock();
    assert_eq!(seen.len(), 3);
    assert!(seen[0].0.to_lowercase().contains("authorization: bearer own-key-0123456789"));
    let b = seen.iter().map(|s| &s.1).find(|b| input(b)["items"]["i0"]["process"] == "p20").unwrap();
    assert_eq!((&b["model"], &b["stream"]), (&json!("some-model"), &json!(true)));
    assert_eq!(b.as_object().unwrap().keys().len(), 4, "only what all of them know: {b}");
    let choices = &b["response_format"]["json_schema"]["schema"]["properties"]["answers"]["items"]["properties"]["choice"]["enum"];
    assert_eq!(choices, &json!(["Development", "Games", "Games (2)", "Video", "none of these", "cannot be told"]));
    assert_eq!(input(b)["categories"]["websites"], json!([{ "name": "Video", "about": "Video" }]));
    assert!(b["messages"][0]["content"].as_str().unwrap().contains(r#"{"answers":[{"choice":"...","id":"...","percent":0}]}"#));
    assert!(!format!("{seen:?}").contains("somebody"), "a path is never sent");
}

/// Each in its own way: they do not keep to the form everywhere.
#[test]
fn answers_as_they_come() {
    let went = |write: fn(&Value) -> String| {
        let (url, _) = server(move |_, b| (200, "", said(&write(b))));
        let (r, v) = all(&service(url, Some(2)), &questions(vec![app(1, "a")]));
        r.map(|_| (v[0].goal.is_some(), v[0].percent))
    };
    assert_eq!(went(|b| format!("<think>Is it {{a game}}?</think>\nHere it is:\n```json\n{}\n```", decided(b, "Games", json!(80)))), Ok((true, 80)));
    assert_eq!(went(|b| decided(b, " games ", json!("75%"))), Ok((true, 75)));
    assert_eq!(went(|b| decided(b, "Games", json!(0.9))), Ok((true, 90)));
    assert_eq!(went(|_| r#"[{"id":"i0","choice":"Games","percent":70}]"#.into()), Ok((true, 70)), "only the list");
    assert_eq!(went(|_| r#"{"answers":{"i0":{"choice":"Games","percent":70}}}"#.into()), Ok((true, 70)));
    assert_eq!(went(|_| r#"{"answers":[{"id":"i0","choice":"Games"}]}"#.into()), Ok((true, 60)));
    assert_eq!(went(|b| decided(b, "cannot be told", json!(99))), Ok((false, 99)));
    assert_eq!(went(|_| "I cannot help with that.".into()), Err(AiError::Failed(200)));
    assert_eq!(went(|_| "  ".into()), Err(AiError::Failed(200)));
}

/// From the strict form to the plain one, once.
#[test]
fn the_form_it_knows() {
    let (url, seen) = server(|_, b| match b["response_format"]["type"].as_str() {
        Some(_) => (400, "", r#"{"error":{"message":"response_format is not supported"}}"#.into()),
        None => (200, LIVE, told(&[json!({ "content": decided(b, "Games", json!(90)) })])),
    });
    let s = service(url, None);
    assert_eq!(all(&s, &questions(vec![app(1, "a")])).0, Ok(()));
    assert_eq!(bodies(&seen).iter().map(|b| b["response_format"]["type"].as_str().unwrap_or("-").to_string()).collect::<Vec<_>>(), ["json_schema", "json_object", "-"]);
    assert_eq!(all(&s, &questions(vec![app(2, "b")])).0, Ok(()));
    assert_eq!(seen.lock().len(), 4, "it is known now");
    // It has worked before: then it is what was sent.
    let (url, seen) = server(|_, _| (400, "", r#"{"error":{"code":"data_inspection_failed"}}"#.into()));
    assert_eq!(all(&service(url, Some(0)), &questions(vec![app(1, "a")])).0, Err(AiError::Failed(400)));
    assert_eq!(seen.lock().len(), 1);
}

#[test]
fn what_goes_wrong() {
    let ask = |status: u16, text: &'static str| {
        let (url, seen) = server(move |_, _| (status, "", text.to_string()));
        let r = all(&service(url, Some(2)), &questions(vec![app(1, "a")])).0.unwrap_err();
        let n = seen.lock().len();
        (r, n)
    };
    assert_eq!(ask(401, r#"{"error":{"code":"401","message":"x"}}"#), (AiError::Key, 1));
    assert_eq!(ask(400, r#"[{"error":{"code":400,"message":"API key not valid."}}]"#), (AiError::Key, 1));
    assert_eq!(ask(402, r#"{"error":{"message":"Insufficient Balance"}}"#), (AiError::Quota, 1));
    assert_eq!(ask(429, r#"{"error":{"code":"1113","message":"x"}}"#), (AiError::Quota, 1));
    assert_eq!(ask(404, r#"{"error":{"message":"model 'x' not found"}}"#), (AiError::NoModel, 1));
    assert_eq!(ask(404, "404 page not found"), (AiError::Address, 1));
    assert_eq!(ask(200, "<!doctype html><html></html>"), (AiError::Address, 1));
    assert_eq!(ask(200, r#"{"data":"something else"}"#), (AiError::Address, 1));
    assert_eq!(ask(403, r#"{"error":{"message":"Your input was flagged by the model provider"}}"#), (AiError::Failed(403), 1));
    assert_eq!(ask(404, r#"{"error":{"message":"No endpoints found for a/b:free.","code":404}}"#), (AiError::Model, 1));
    assert_eq!(ask(503, r#"{"error":{"message":"当前分组 default 下对于模型 x 无可用渠道"}}"#), (AiError::Model, 1));
    // An error with status 200.
    assert_eq!(ask(200, r#"{"error":{"code":"insufficient_quota","message":"x"}}"#), (AiError::Quota, 1));
    assert_eq!(ask(200, r#"{"error":"model 'x' not found"}"#), (AiError::NoModel, 1));
    assert_eq!(ask(200, r#"{"error":{"code":429,"message":"slow down"}}"#).0, AiError::Busy);
    assert_eq!(ask(200, r#"{"choices":null,"base_resp":{"status_code":1008,"status_msg":"insufficient balance"}}"#), (AiError::Quota, 1));
    assert_eq!(ask(200, r#"{"base_resp":{"status_code":1002,"status_msg":"rate limit"}}"#).0, AiError::Busy);
    assert_eq!(ask(429, r#"{"error":{"message":"slow down"}}"#).0, AiError::Busy);
    // It breaks off in the middle, and it says why.
    let live = |text: &'static str| {
        let (url, _) = server(move |_, _| (200, LIVE, text.to_string()));
        all(&service(url, Some(2)), &questions(vec![app(1, "a")])).0.unwrap_err()
    };
    assert_eq!(live("data: {\"error\":{\"code\":402,\"message\":\"no credit\"}}\n\n"), AiError::Quota);
    assert_eq!(live("data: {\"error\":{\"code\":\"insufficient_quota\",\"message\":\"x\"}}\n\n"), AiError::Quota);
    assert_eq!(live("data: {\"choices\":[{\"delta\":{\"content\":\"{\"}}]}\n\n"), AiError::Network);
    // It has answered well before: then the address is right.
    let (url, _) = server(|n, b| (200, "", if n == 0 { said(&decided(b, "Games", json!(90))) } else { "{}".into() }));
    let s = service(url, Some(2));
    assert_eq!(all(&s, &questions(vec![app(1, "a")])).0, Ok(()));
    assert_eq!(all(&s, &questions(vec![app(2, "b")])).0, Err(AiError::Failed(200)));
}

/// Nothing listens there. With `localhost` Windows tries two addresses, and needs seconds for each.
#[test]
fn nothing_is_there() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    drop(l);
    assert_eq!(check_own(&format!("localhost:{port}"), "x", "").map(|_| ()), Err(AiError::Network));
}

#[test]
fn it_writes() {
    let ideas = json!({ "categories": [{ "name": "Laboratory", "emoji": "", "about": "Measuring", "why": "You measure a lot" }] }).to_string();
    let (url, seen) = server(move |_, b| {
        let Some(items) = input(b)["items"].as_object().cloned() else {
            let (a, z) = ideas.split_at(20);
            return (200, LIVE, told(&[json!({ "reasoning_content": "Many tools" }), json!({ "content": a }), json!({ "content": z })]));
        };
        let one = |id: &String| json!({ "id": id, "what": "Measures things." });
        (200, LIVE, told(&[json!({ "content": json!({ "items": items.keys().map(one).collect::<Vec<_>>() }).to_string() })]))
    });
    let (s, q, stop) = (service(url, None), questions(vec![app(1, "a"), app(2, "b")]), AtomicBool::new(false));
    let kept = parking_lot::Mutex::new(Vec::new());
    let units: Vec<Unit> = q.items.iter().enumerate().map(|(i, a)| Unit { lead: a, all: vec![i] }).collect();
    describe(&s, &Model::default(), &units, 12, &Default::default(), &stop, &|v| kept.lock().extend(v), &|_| {}).unwrap();
    assert_eq!(kept.into_inner(), [(0, "Measures things.".to_string()), (1, "Measures things.".to_string())]);
    let steps = parking_lot::Mutex::new(Vec::new());
    let found = think(&s, &Model::default(), &q, &[], &stop, &|x| steps.lock().push(x)).unwrap();
    assert_eq!((found.len(), found[0].name.as_str()), (1, "Laboratory"));
    let of = |which: fn(&Step) -> Option<&String>| steps.lock().iter().filter_map(which).cloned().collect::<String>();
    assert_eq!(of(|s| if let Step::Thought { text } = s { Some(text) } else { None }), "Many tools");
    assert!(of(|s| if let Step::Text { text } = s { Some(text) } else { None }).starts_with(r#"{"categories""#));
    assert!(bodies(&seen).iter().all(|b| b["model"] == "some-model"));
    assert_eq!(s.spent(), 0.0, "nobody knows its prices");
}

/// It has less room than was thought: then with the most used ones.
#[test]
fn with_less_at_one_time() {
    let left = |b: &Value| input(b)["left"].as_array().map_or(0, Vec::len);
    let (url, seen) = server(move |_, b| match left(b) {
        n if n > 100 => (400, "", r#"{"error":{"message":"This model's maximum context length is 8192 tokens"}}"#.into()),
        _ => (200, "", said(r#"{"categories":[]}"#)),
    });
    let q = questions((0..500).map(|i| app(i, &format!("p{i}"))).collect());
    assert_eq!(think(&service(url, Some(0)), &Model::default(), &q, &[], &AtomicBool::new(false), &|_| {}), Ok(Vec::new()));
    assert_eq!(bodies(&seen).iter().map(left).collect::<Vec<_>>(), [500, 300, 60]);
}

/// Thoughts in the same text as the answer.
#[test]
fn thoughts_between_marks() {
    let seen = std::cell::RefCell::new(Vec::new());
    let parts = ["<th", "ink>One", " two</", "think>", "{\"a\":", "1}"].map(|t| json!({ "content": t }));
    let (status, text) = read(told(&parts).as_bytes(), &|d| seen.borrow_mut().push(d), &|| true).unwrap();
    let (mut thought, mut said) = (String::new(), String::new());
    for d in seen.into_inner() {
        match d {
            Doing::Thought(t) => thought.push_str(&t),
            Doing::Text(t) => said.push_str(&t),
            _ => panic!("{d:?}"),
        }
    }
    assert_eq!((status, thought.as_str(), said.as_str()), (200, "One two", "{\"a\":1}"));
    assert_eq!(json_in(&words(&serde_json::from_str::<Value>(&text).unwrap()["choices"][0]["message"]["content"])), Some(json!({ "a": 1 })));
    assert!(read(told(&parts).as_bytes(), &|_| {}, &|| false).is_err(), "stopped");
}

/// What is typed is tried, and kept as it was found.
#[cfg(any(windows, target_os = "macos"))]
#[test]
fn it_is_kept() {
    use crate::decide::{own_key, remove_key, save_key, save_own, status};
    let (url, seen) = server(|_, b| match b["response_format"]["type"].as_str() {
        Some("json_schema") => (400, "", "{}".into()),
        _ if b["model"] != "good" => (404, "", r#"{"error":{"message":"model not found"}}"#.into()),
        _ => (200, "", said(&decided(b, "Games", json!(90)))),
    });
    let typed = url.trim_end_matches("/v1/x");
    let own = check_own(typed, " good ", "").unwrap();
    assert_eq!((own.endpoint.as_str(), own.form, own.model.as_str()), (format!("{typed}/v1/chat/completions").as_str(), 1, "good"));
    assert!(!seen.lock()[0].0.to_lowercase().contains("authorization"), "without a key");
    assert_eq!((check_own(typed, "bad", ""), check_own(typed, " ", ""), check_own("x y", "m", "")), (Err(AiError::NoModel), Err(AiError::NoModel), Err(AiError::Address)));

    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    std::fs::create_dir(root.join("Data")).unwrap();
    save_own(root, own.clone(), "", true).unwrap();
    let s = status(root);
    assert_eq!((s.provider, s.writer, s.keys.get(&Provider::Custom).map(String::as_str)), (Provider::Custom, Some(Provider::Custom), Some("")));
    assert_eq!(s.own.map(|o| (o.url, o.model)), Some((typed.to_string(), "good".to_string())));
    assert_eq!(crate::decide::service(root).unwrap().model(), Some("good"));
    // The key of this service, and only for this one.
    save_own(root, own, "own-key-0123456789", true).unwrap();
    assert_eq!(own_key(root, typed, " ").as_deref(), Ok("own-key-0123456789"));
    assert_eq!(own_key(root, "https://api.example.com", "").as_deref(), Ok(""));
    assert_eq!(own_key(root, typed, "another"), Ok("another".into()));
    assert!(!std::fs::read_to_string(root.join("Data/ai.json")).unwrap().contains("own-key"));
    // With another service for the decisions it can still write.
    save_key(root, Provider::Jev, "ts-secret-0123456789", true).unwrap();
    assert_eq!((status(root).provider, status(root).writer), (Provider::Jev, Some(Provider::Custom)));
    save_key(root, Provider::OpenAi, "sk-another-key-4321", false).unwrap();
    assert_eq!(status(root).writer, Some(Provider::OpenAi));
    remove_key(root, Provider::Custom).unwrap();
    assert_eq!((status(root).own, status(root).keys.len()), (None, 2));
}

#[test]
fn its_models() {
    let list = r#"{"object":"list","data":[{"id":"b"},{"id":"a","object":"model"}]}"#;
    assert_eq!(models_in(list), Some(vec!["b".to_string(), "a".to_string()]));
    assert_eq!((models_in("<html>"), models_in("{}")), (None, None));
    let ask = |path: &'static str, status: u16, text: &'static str| {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        std::thread::spawn(move || {
            use std::io::{Read, Write};
            for c in l.incoming() {
                let (mut c, mut head) = (c.unwrap(), [0; 2000]);
                let n = c.read(&mut head).unwrap();
                let ok = head[..n].starts_with(format!("GET {path}").as_bytes());
                let (status, text) = if ok { (status, text) } else { (404, "404 page not found") };
                let _ = write!(c, "HTTP/1.1 {status} x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len());
            }
        });
        own_models(&at.to_string(), "")
    };
    assert_eq!(ask("/v1/models", 200, list), Ok(vec!["b".into(), "a".into()]));
    assert_eq!(ask("/v1/models", 405, "{}"), Ok(vec![]), "it answers, but has no list");
    assert_eq!(ask("/", 404, r#"{"error":"Not Found","path":"/v1/models"}"#), Ok(vec![]));
    assert_eq!(ask("/models", 200, list), Ok(vec!["b".into(), "a".into()]));
    assert_eq!(ask("/v1/models", 401, "{}"), Err(AiError::NoKey));
    assert_eq!(ask("/", 200, "<html>"), Err(AiError::Address), "a website");
}
