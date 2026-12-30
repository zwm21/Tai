//! What a model of OpenAI does while it works on an answer: with `"stream": true` it is told as server-sent events
//! (<https://developers.openai.com/api/reference/resources/responses/streaming-events>). `decide.rs` sends the request,
//! `extend.rs` shows it. Nothing of this goes into the log.

use std::io::{self, BufRead};

use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Doing {
    /// More of the summary of its thoughts.
    Thought(String),
    /// A part of the thoughts is complete.
    Said,
    /// More of its answer.
    Text(String),
    /// Too many requests: it goes on later.
    Wait,
    /// The same is asked once more: what there was of an answer does not count.
    Again,
    /// OpenAI shows the thoughts only to an organization that is verified.
    Closed,
}

pub(crate) struct Live<'a> {
    pub on: &'a dyn Fn(Doing),
    /// A stop ends the request at once. Without it the answer is waited for: it is paid for, and kept.
    pub quit: bool,
}

/// Reads the events until the answer is there. Returns the status and the text it would have had in one piece.
pub(crate) fn read(r: impl BufRead, on: &dyn Fn(Doing), go_on: &dyn Fn() -> bool) -> io::Result<(u16, String)> {
    let (mut data, mut parts) = (String::new(), 0);
    // The last event can end without an empty line.
    for line in r.lines().chain([Ok(String::new())]) {
        let line = line?;
        if !go_on() {
            return Err(io::Error::other("stopped"));
        }
        if let Some(more) = line.strip_prefix("data:") {
            data.push_str(more);
            continue;
        }
        if !line.is_empty() || data.is_empty() {
            continue;
        }
        let event: Value = serde_json::from_str(&std::mem::take(&mut data)).unwrap_or_default();
        let delta = || event["delta"].as_str().unwrap_or_default().to_string();
        match event["type"].as_str().unwrap_or_default() {
            "response.reasoning_summary_part.added" => {
                if parts > 0 {
                    on(Doing::Thought("\n\n".into()));
                }
                parts += 1;
            }
            "response.reasoning_summary_text.delta" => on(Doing::Thought(delta())),
            "response.reasoning_summary_text.done" => on(Doing::Said),
            "response.output_text.delta" => on(Doing::Text(delta())),
            "response.completed" | "response.incomplete" => return Ok((200, event["response"].to_string())),
            "response.failed" => return Ok(failed(&event["response"]["error"])),
            "error" => return Ok(failed(if event["error"].is_object() { &event["error"] } else { &event })),
            _ => {}
        }
    }
    Err(io::ErrorKind::UnexpectedEof.into())
}

/// What went wrong after the answer had begun, as the status it would have had before.
pub(crate) fn failed(e: &Value) -> (u16, String) {
    let code = e["code"].as_str().unwrap_or_default();
    let status = match code {
        "server_error" => 500,
        "" if e["type"] == "server_error" => 500,
        "model_not_found" => 404,
        _ if code == "slow_down" || code.contains("overloaded") => 503,
        _ if ["rate_limit", "quota", "credit", "spend_limit", "usage_limit"].iter().any(|c| code.contains(c)) => 429,
        _ => 400,
    };
    (status, json!({ "error": { "code": code, "message": e["message"] } }).to_string())
}

#[cfg(test)]
#[path = "ai_live_tests.rs"]
mod tests;
