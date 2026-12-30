//! A service of the user's own for 让 AI 判断: any that knows the chat completions of OpenAI, in the cloud, behind a relay or
//! on this PC (Ollama, LM Studio). It decides (`decide.rs`) and writes (`extend.rs`) with the one model the user has named.
//!
//! The requests are made for the Responses API. Here they are put into the older form, which all of them know, and the
//! answers back. Nothing is sent that some of them refuse: no temperature, no limit, no effort.

use std::io::{self, BufRead};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use ureq::http::Uri;

use crate::ai_live::{failed, Doing};
use crate::decide::AiError;

/// As it is kept in `ai.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Own {
    /// As it was typed.
    pub url: String,
    pub model: String,
    /// The address that has answered.
    pub(crate) endpoint: String,
    pub(crate) form: u8,
}

impl Own {
    pub(crate) fn is_there(&self) -> bool {
        !self.endpoint.is_empty() && !self.model.is_empty()
    }

    /// The key of one service is not for another one.
    pub(crate) fn is_at(&self, typed: &str) -> bool {
        let of = |url: &str| addresses(url).first().and_then(|a| a.parse::<Uri>().ok()?.authority().cloned());
        self.is_there() && of(&self.url).is_some_and(|a| Some(a) == of(typed))
    }
}

/// How a service is asked for JSON. They differ in what they know, and refuse what they do not.
#[derive(Debug)]
pub(crate) struct Form {
    pub model: String,
    /// On this PC or in its network. A model there has little room for a long request, and time for one at a time.
    pub near: bool,
    /// 0 = with a schema, 1 = any JSON, 2 = only the words of the request.
    form: AtomicU8,
    /// It is known to answer in this form: what it refuses is something else.
    good: AtomicBool,
}

impl Form {
    const LAST: u8 = 2;

    /// `form`: None = not known yet.
    pub fn new(model: &str, near: bool, form: Option<u8>) -> Self {
        Self { model: model.into(), near, form: AtomicU8::new(form.unwrap_or(0).min(Self::LAST)), good: AtomicBool::new(form.is_some()) }
    }

    pub fn now(&self) -> u8 {
        self.form.load(Ordering::Relaxed)
    }

    pub fn works(&self) {
        self.good.store(true, Ordering::Relaxed);
    }

    /// `form` was refused. False = it is not because of the form.
    pub fn plainer(&self, form: u8) -> bool {
        if self.good.load(Ordering::Relaxed) || form >= Self::LAST {
            return false;
        }
        // Another request can have found out the same.
        let _ = self.form.compare_exchange(form, form + 1, Ordering::Relaxed, Ordering::Relaxed);
        true
    }
}

// ------------------------------------------------------------------ the address

const PATH: &str = "/chat/completions";
/// Where they have it, when only the host was typed.
const HOSTS: [(&str, &str); 6] = [
    ("open.bigmodel.cn", "/api/paas/v4"),
    (".volces.com", "/api/v3"),
    (".aliyuncs.com", "/compatible-mode/v1"),
    ("openrouter.ai", "/api/v1"),
    ("generativelanguage.googleapis.com", "/v1beta/openai"),
    ("api.groq.com", "/openai/v1"),
];

/// On this PC or in its network.
pub(crate) fn is_near(host: &str) -> bool {
    let host = host.trim_matches(['[', ']']);
    host.parse().map_or_else(|_| !host.contains('.') || host.ends_with(".local") || host.ends_with(".localhost"), |ip| crate::webserver::is_local(&[ip]))
}

/// Where the requests can go, the likely one first. Typed is the base with or without its version, or all of it. Empty = it is
/// no address.
pub(crate) fn addresses(typed: &str) -> Vec<String> {
    let typed = typed.trim();
    let text = if typed.contains("://") {
        typed.to_string()
    } else {
        let host = typed.split('/').next().unwrap_or_default();
        let host = if host.starts_with('[') { host } else { host.split(':').next().unwrap_or_default() };
        format!("{}://{typed}", if is_near(host) { "http" } else { "https" })
    };
    let Some(uri) = text.parse::<Uri>().ok().filter(|u| matches!(u.scheme_str(), Some("http" | "https"))) else { return Vec::new() };
    let Some(host) = uri.host().filter(|h| !h.is_empty()) else { return Vec::new() };
    let whole = uri.path().trim_end_matches('/');
    if whole.ends_with(PATH) {
        return vec![text];
    }
    let path = whole.strip_suffix("/models").unwrap_or(whole);
    let base = format!("{}://{}{path}", uri.scheme_str().unwrap_or("https"), uri.authority().map_or(host, |a| a.as_str()));
    let is_version = |s: &str| s.strip_prefix('v').is_some_and(|s| s.starts_with(|c: char| c.is_ascii_digit()));
    if path.split('/').any(is_version) {
        return vec![format!("{base}{PATH}")];
    }
    let known = HOSTS.iter().find(|(h, _)| path.is_empty() && (host == *h || h.starts_with('.') && host.ends_with(h)));
    match known {
        Some((_, at)) => vec![format!("{base}{at}{PATH}")],
        None => vec![format!("{base}/v1{PATH}"), format!("{base}{PATH}")],
    }
}

/// Where it lists its models.
pub(crate) fn models_at(endpoint: &str) -> String {
    let whole = endpoint.split('?').next().unwrap_or_default().trim_end_matches('/');
    format!("{}/models", whole.strip_suffix(PATH).unwrap_or(whole))
}

pub(crate) fn models_in(answer: &str) -> Option<Vec<String>> {
    let v: Value = serde_json::from_str(answer).ok()?;
    let list = v["data"].as_array().or_else(|| v.as_array())?;
    Some(list.iter().filter_map(|m| m["id"].as_str()).map(str::to_string).collect())
}

// ------------------------------------------------------------------ the request

/// The answer it is to look like, with nothing in it.
fn sample(schema: &Value) -> Value {
    match schema["type"].as_str() {
        Some("object") => schema["properties"].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), sample(v))).collect::<Map<_, _>>().into(),
        Some("array") => json!([sample(&schema["items"])]),
        Some("integer") => json!(0),
        _ => json!("..."),
    }
}

/// `body` as one for chat completions. Many of them want the word JSON and an example.
pub(crate) fn request(body: &Value, model: &str, form: u8) -> Value {
    let f = &body["text"]["format"];
    let task = format!("{}\n\nAnswer with JSON only, in this form:\n{}", body["instructions"].as_str().unwrap_or_default(), sample(&f["schema"]));
    let input = &body["input"][0]["content"][0]["text"];
    // Some think only when they may answer bit by bit, and others are cut off when nothing comes for a minute.
    let mut b = json!({ "model": model, "stream": true, "messages": [{ "role": "system", "content": task }, { "role": "user", "content": input }] });
    match form {
        0 => b["response_format"] = json!({ "type": "json_schema", "json_schema": { "name": f["name"], "strict": true, "schema": f["schema"] } }),
        1 => b["response_format"] = json!({ "type": "json_object" }),
        _ => {}
    }
    b
}

// ------------------------------------------------------------------ the answer

const THINK: (&str, &str) = ("<think>", "</think>");

/// Its thoughts, and what it answers. Some models put both into one text.
fn halves(text: &str) -> (&str, &str) {
    let t = text.trim_start();
    if t.len() < THINK.0.len() && THINK.0.starts_with(t) {
        return ("", "");
    }
    match t.strip_prefix(THINK.0) {
        None => ("", text),
        Some(t) => match t.split_once(THINK.1) {
            Some(both) => both,
            // The end can be on its way.
            None => (&t[..t.rfind('<').unwrap_or(t.len())], ""),
        },
    }
}

/// Text that grows: tells what is new.
fn more<'a>(told: &mut usize, now: &'a str) -> Option<&'a str> {
    let new = now.get(*told..).filter(|n| !n.is_empty())?;
    *told = now.len();
    Some(new)
}

/// Reads an answer that comes bit by bit. Returns the status and the text it would have had in one piece.
pub(crate) fn read(r: impl BufRead, on: &dyn Fn(Doing), go_on: &dyn Fn() -> bool) -> io::Result<(u16, String)> {
    let (mut text, mut end) = (String::new(), None);
    let (mut thought, mut said) = (0, 0);
    for line in r.lines() {
        let line = line?;
        if !go_on() {
            return Err(io::Error::other("stopped"));
        }
        // The others are comments that keep the connection open.
        let Some(data) = line.strip_prefix("data:").map(str::trim) else { continue };
        if data == "[DONE]" {
            end.get_or_insert(Value::Null);
            break;
        }
        let v: Value = serde_json::from_str(data).unwrap_or_default();
        if let Some(status) = error_in(&v) {
            return Ok((status, data.to_string()));
        }
        // The last one can have only what it has cost.
        let choice = &v["choices"][0];
        let delta = &choice["delta"];
        if let Some(t) = ["reasoning_content", "reasoning"].iter().find_map(|k| delta[*k].as_str()).filter(|t| !t.is_empty()) {
            on(Doing::Thought(t.into()));
        }
        text.push_str(&words(&delta["content"]));
        let (a, b) = halves(&text);
        if let Some(t) = more(&mut thought, a) {
            on(Doing::Thought(t.into()));
        }
        if let Some(t) = more(&mut said, b) {
            on(Doing::Text(t.into()));
        }
        if !choice["finish_reason"].is_null() {
            end = Some(choice["finish_reason"].clone());
        }
    }
    let Some(end) = end else { return Err(io::ErrorKind::UnexpectedEof.into()) };
    Ok((200, json!({ "choices": [{ "message": { "content": text }, "finish_reason": end }] }).to_string()))
}

/// The status an error would have had: some tell it in an answer with status 200.
pub(crate) fn error_in(v: &Value) -> Option<u16> {
    let (e, base) = (&v["error"], &v["base_resp"]);
    if !e.is_null() {
        let status = e["code"].as_u64().filter(|c| (400..600).contains(c));
        return Some(status.map_or_else(|| failed(e).0, |s| s as u16));
    }
    // MiniMax
    base["status_code"].as_i64().filter(|c| *c != 0)?;
    let why = base["status_msg"].as_str().unwrap_or_default().to_lowercase();
    Some(if why.contains("rate limit") { 429 } else { 400 })
}

/// A text, or a list of parts.
fn words(content: &Value) -> String {
    match content {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts.iter().filter_map(|p| p["text"].as_str()).collect(),
        _ => String::new(),
    }
}

/// The JSON somewhere in a text: some write a sentence before it, or put it between ```.
fn json_in(text: &str) -> Option<Value> {
    let text = text.rsplit_once(THINK.1).map_or(text, |t| t.1);
    let starts = text.char_indices().filter(|c| matches!(c.1, '{' | '[')).map(|c| c.0);
    let first = |i: usize| serde_json::Deserializer::from_str(&text[i..]).into_iter::<Value>().next()?.ok();
    starts.take(50).filter_map(first).find(|v| v.is_object() || v.as_array().is_some_and(|a| a.iter().any(Value::is_object)))
}

/// `answer` as one of the Responses API. `body`: the request it is for. None = it is no answer of such a service.
pub(crate) fn plain(answer: &str, body: &Value) -> Option<Value> {
    let v: Value = serde_json::from_str(answer).ok()?;
    let choice = v["choices"].as_array()?.first()?;
    let text = words(&choice["message"]["content"]);
    let refused = text.trim().is_empty() && choice["message"]["refusal"].is_string() || matches!(choice["finish_reason"].as_str(), Some("content_filter" | "sensitive"));
    let part = if refused {
        json!({ "type": "refusal" })
    } else {
        let v = json_in(&text).map(|v| match v {
            // Only the list, without its name.
            Value::Array(_) => {
                let name = body["text"]["format"]["schema"]["properties"].as_object().and_then(|p| p.keys().next().cloned());
                Value::Object(Map::from_iter([(name.unwrap_or_default(), v)]))
            }
            v => v,
        });
        json!({ "type": "output_text", "text": v.map(|v| v.to_string()).unwrap_or_default() })
    };
    Some(json!({ "output": [{ "type": "message", "content": [part] }] }))
}

/// How sure it says it is, 0 to 1. Not everybody writes a whole number of percent.
pub(crate) fn chance(percent: &Value) -> f64 {
    let text = percent.as_str().unwrap_or_default();
    let n = percent.as_f64().or_else(|| text.trim().trim_end_matches('%').trim().parse().ok());
    let is_part = (percent.is_f64() || text.contains('.')) && n.is_some_and(|n| n <= 1.0);
    n.map_or(0.6, |n| if is_part { n } else { n / 100.0 }).clamp(0.0, 1.0)
}

/// What an answer that is no good means, as far as these services agree. None = something else. `open`: there is no key.
pub(crate) fn wrong(status: u16, answer: &str, open: bool) -> Option<AiError> {
    let text = answer.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
    let no_money = has(&["insufficient_quota", "exceeded_current_quota", "insufficient balance", "insufficient_balance", "insufficient_user_quota", "arrearage", "accountoverdue", "\"1113\""]);
    // It is there, but not for this key.
    let not_theirs = has(&["no available channel", "无可用渠道", "no endpoints found", "no allowed providers"]);
    let no_model = has(&["model_not_found", "model not exist", "modelnotopen", "\"1211\"", "unknown model", "is not a valid model"])
        || text.contains("model") && has(&["does not exist", "not found"]);
    let no_key = has(&["api key", "api_key", "apikey"]);
    match status {
        200..=299 if text.trim_start().starts_with('<') => Some(AiError::Address),
        200..=299 => None,
        401 => Some(if open { AiError::NoKey } else { AiError::Key }),
        400 | 402 | 403 | 429 if no_money => Some(AiError::Quota),
        400 | 404 | 503 if not_theirs => Some(AiError::Model),
        400 | 404 | 503 if no_model => Some(AiError::NoModel),
        400 if no_key => Some(if open { AiError::NoKey } else { AiError::Key }),
        403 if has(&["country", "region"]) => Some(AiError::Region),
        // It is about what was sent.
        403 if has(&["moderation", "flagged", "sensitive"]) => None,
        403 if text.contains("model") => Some(AiError::Model),
        403 if open => Some(AiError::NoKey),
        403 if no_key || text.contains("token") => Some(AiError::Key),
        404 | 405 => Some(AiError::Address),
        _ => None,
    }
}

#[cfg(test)]
#[path = "chat_tests.rs"]
mod tests;
