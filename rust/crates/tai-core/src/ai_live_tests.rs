//! Tests of `ai_live.rs`: events as OpenAI documents them.

use super::*;

fn events(all: &[Value]) -> String {
    all.iter().map(|e| format!("event: {}\ndata: {e}\n\n", e["type"].as_str().unwrap())).collect()
}

fn go(text: &str) -> (io::Result<(u16, String)>, Vec<Doing>) {
    let seen = std::cell::RefCell::new(Vec::new());
    let r = read(text.as_bytes(), &|d| seen.borrow_mut().push(d), &|| true);
    (r, seen.into_inner())
}

#[test]
fn what_it_does() {
    let (r, seen) = go(&events(&[
        json!({ "type": "response.created", "response": { "status": "in_progress" } }),
        json!({ "type": "response.reasoning_summary_part.added", "summary_index": 0 }),
        json!({ "type": "response.reasoning_summary_text.delta", "delta": "Many tools" }),
        json!({ "type": "response.reasoning_summary_text.done", "text": "Many tools" }),
        json!({ "type": "response.reasoning_summary_part.added", "summary_index": 1 }),
        json!({ "type": "response.reasoning_summary_text.delta", "delta": " for a lab" }),
        json!({ "type": "response.output_item.added", "item": { "type": "message", "id": "m_1", "status": "in_progress" } }),
        json!({ "type": "response.output_text.delta", "delta": "{\"a\":" }),
        json!({ "type": "response.output_text.delta", "delta": "1}" }),
        json!({ "type": "response.completed", "response": { "status": "completed", "output": [] } }),
        json!({ "type": "response.output_text.delta", "delta": "after the end" }),
    ]));
    let (status, text) = r.unwrap();
    assert_eq!((status, serde_json::from_str::<Value>(&text).unwrap()), (200, json!({ "status": "completed", "output": [] })));
    let t = |s: &str| s.to_string();
    let want = [
        Doing::Thought(t("Many tools")),
        Doing::Said,
        Doing::Thought(t("\n\n")),
        Doing::Thought(t(" for a lab")),
        Doing::Text(t("{\"a\":")),
        Doing::Text(t("1}")),
    ];
    assert_eq!(seen, want, "each one once");
}

#[test]
fn how_it_can_end() {
    let end = |v: Value| go(&events(&[v])).0.map(|r| (r.0, r.1.contains("quota") || r.1.contains("incomplete")));
    assert_eq!(end(json!({ "type": "response.incomplete", "response": { "status": "incomplete" } })).unwrap(), (200, true));
    let failed = |code: &str| end(json!({ "type": "response.failed", "response": { "error": { "code": code, "message": "x" } } })).unwrap();
    assert_eq!([failed("server_error"), failed("insufficient_quota"), failed("rate_limit_exceeded"), failed("invalid_prompt"), failed("model_not_found")].map(|x| x.0), [500, 429, 429, 400, 404]);
    assert_eq!(end(json!({ "type": "error", "code": "insufficient_quota", "message": "x" })).unwrap(), (429, true));
    assert_eq!(end(json!({ "type": "error", "error": { "code": "insufficient_quota", "message": "x" } })).unwrap(), (429, true));
    assert_eq!([failed("server_is_overloaded"), failed("slow_down")].map(|x| x.0), [503, 503]);
    assert_eq!(end(json!({ "type": "error", "error": { "type": "server_error", "message": "x" } })).unwrap().0, 500);
    // The connection was lost in the middle.
    assert_eq!(end(json!({ "type": "response.created" })).unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
    assert!(go("").0.is_err() && go("data: no json\n\n").0.is_err());
}

#[test]
fn as_it_can_be_written() {
    // Windows line ends, a comment that keeps the connection open, data on two lines, no empty line at the end.
    let text = ": wait\r\n\r\ndata: {\"type\":\"response.output_text.delta\",\r\ndata: \"delta\":\"a\"}\r\n\r\nid: 7\r\ndata:{\"type\":\"response.completed\",\"response\":{\"x\":1}}";
    let (r, seen) = go(text);
    assert_eq!((r.unwrap(), seen), ((200, r#"{"x":1}"#.to_string()), vec![Doing::Text("a".into())]));
}

#[test]
fn stopped() {
    let text = events(&[json!({ "type": "response.output_text.delta", "delta": "a" }), json!({ "type": "response.completed", "response": {} })]);
    let n = std::cell::Cell::new(0);
    let r = read(text.as_bytes(), &|_| n.set(n.get() + 1), &|| n.get() == 0);
    assert_eq!((r.is_err(), n.get()), (true, 1));
}
