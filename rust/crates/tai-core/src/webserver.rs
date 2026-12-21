//! WebSocket server for the browser extensions (`ws://127.0.0.1:8908/TaiWebSentry`).
//!
//! Protocol is unchanged from the C# version so existing Chrome/Edge/Firefox
//! extensions keep working:
//! - extension -> Tai: JSON `{Url, Title, Icon, Duration, ActiveTime}` or `ping`
//! - Tai -> extension: `sleep` / `wake`

use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use chrono::{DateTime, Local};
use parking_lot::Mutex;
use serde::Deserialize;
use tungstenite::{Message, WebSocket};

use crate::tracker::Shared;

pub const PORT: u16 = 8908;
pub const PATH: &str = "/TaiWebSentry";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct NotifyWeb {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub duration: i64,
    /// Unix seconds.
    #[serde(default)]
    pub active_time: i64,
}

type Clients = Arc<Mutex<Vec<Arc<Mutex<WebSocket<TcpStream>>>>>>;

pub struct WebServer {
    stop: Arc<AtomicBool>,
    clients: Clients,
    handle: Option<JoinHandle<()>>,
}

impl WebServer {
    /// Bind to localhost only (C# bound all interfaces; there is no reason to expose it).
    pub fn start(shared: Arc<Shared>) -> std::io::Result<Self> {
        let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], PORT)))?;
        listener.set_nonblocking(true)?;
        let stop = Arc::new(AtomicBool::new(false));
        let clients: Clients = Arc::default();
        let (s2, c2) = (stop.clone(), clients.clone());
        let handle = std::thread::Builder::new()
            .name("tai-websocket".into())
            .spawn(move || accept_loop(listener, shared, s2, c2))?;
        Ok(Self { stop, clients, handle: Some(handle) })
    }

    pub fn broadcast(&self, msg: &str) {
        let list = self.clients.lock().clone();
        for c in list {
            let _ = c.lock().send(Message::text(msg));
        }
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for WebServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn accept_loop(listener: TcpListener, shared: Arc<Shared>, stop: Arc<AtomicBool>, clients: Clients) {
    while !stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                let (shared, stop, clients) = (shared.clone(), stop.clone(), clients.clone());
                let _ = std::thread::Builder::new()
                    .name("tai-ws-client".into())
                    .spawn(move || handle_client(stream, shared, stop, clients));
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(200)),
            Err(e) => {
                log::warn!("websocket accept: {e}");
                std::thread::sleep(Duration::from_millis(500));
            }
        }
    }
}

fn handle_client(stream: TcpStream, shared: Arc<Shared>, stop: Arc<AtomicBool>, clients: Clients) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let ws = match tungstenite::accept_hdr(stream, |req: &tungstenite::handshake::server::Request, resp| {
        if req.uri().path() == PATH {
            Ok(resp)
        } else {
            let mut r = tungstenite::handshake::server::ErrorResponse::new(Some("not found".into()));
            *r.status_mut() = tungstenite::http::StatusCode::NOT_FOUND;
            Err(r)
        }
    }) {
        Ok(ws) => Arc::new(Mutex::new(ws)),
        Err(e) => {
            log::debug!("websocket handshake: {e}");
            return;
        }
    };
    clients.lock().push(ws.clone());
    while !stop.load(Ordering::SeqCst) {
        let msg = ws.lock().read();
        match msg {
            Ok(Message::Text(t)) => handle_text(&shared, t.as_str()),
            Ok(Message::Close(_)) => break,
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => break,
        }
    }
    clients.lock().retain(|c| !Arc::ptr_eq(c, &ws));
}

/// Handle one extension message.
pub fn handle_text(shared: &Shared, text: &str) {
    if text == "ping" {
        return;
    }
    let Ok(n) = serde_json::from_str::<NotifyWeb>(text) else {
        log::debug!("bad web message: {text}");
        return;
    };
    if n.duration <= 0 || shared.filter.read().is_url_ignored(&n.url) {
        return;
    }
    let start = DateTime::from_timestamp(n.active_time, 0)
        .map(|t| t.with_timezone(&Local).naive_local())
        .unwrap_or_else(|| Local::now().naive_local());
    if let Err(e) = shared.db.record_web_duration(&n.url, &n.title, n.duration, start) {
        log::error!("record web {}: {e:#}", n.url);
        return;
    }
    if !n.icon.is_empty() && n.icon.starts_with("http") {
        let (db, dir, url, icon) = (shared.db.clone(), shared.data_dir.join("WebFavicons"), n.url, n.icon);
        std::thread::spawn(move || {
            if let Some(path) = download_favicon(&icon, &url, &dir) {
                let _ = db.set_web_icon(&url, &path);
            }
        });
    }
}

/// Download a favicon once per site per month (C# naming: `<SiteName><yyyyMM>.ico`).
fn download_favicon(icon_url: &str, page_url: &str, dir: &std::path::Path) -> Option<String> {
    let name: String = format!("{}{}", crate::url::site_name(page_url), Local::now().format("%Y%m"))
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .collect();
    let file = dir.join(format!("{name}.ico"));
    let rel = format!("WebFavicons\\{name}.ico");
    if file.exists() {
        return Some(rel);
    }
    std::fs::create_dir_all(dir).ok()?;
    let url = icon_url.replace(".svg", ".png");
    let resp = ureq::get(&url).call().ok()?;
    let mut body = resp.into_body();
    let bytes = body.with_config().limit(1024 * 1024).read_to_vec().ok()?;
    if bytes.is_empty() {
        return None;
    }
    std::fs::write(&file, bytes).ok()?;
    Some(rel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::db::Db;

    #[test]
    fn parses_extension_message_and_records() {
        let db = Arc::new(Db::open_in_memory().unwrap());
        let shared = Shared::new(db.clone(), std::env::temp_dir(), Config::default());
        let ts = chrono::NaiveDate::from_ymd_opt(2026, 1, 5).unwrap().and_hms_opt(10, 0, 0).unwrap()
            .and_local_timezone(Local).unwrap().timestamp();
        handle_text(&shared, &format!(r#"{{"Url":"https://github.com/x","Title":"X","Icon":"","Duration":42,"ActiveTime":{ts}}}"#));
        handle_text(&shared, "ping");
        handle_text(&shared, r#"{"Url":"chrome://settings","Title":"","Icon":"","Duration":5,"ActiveTime":0}"#);
        let d = chrono::NaiveDate::from_ymd_opt(2026, 1, 5).unwrap();
        let (total, sites, _) = db.web_totals(d, d).unwrap();
        assert_eq!((total, sites), (42, 1));
    }

    /// End-to-end: real socket, real handshake, same message the extension sends.
    #[test]
    fn websocket_roundtrip() {
        let db = Arc::new(Db::open_in_memory().unwrap());
        let shared = Shared::new(db.clone(), std::env::temp_dir(), Config::default());
        let Ok(mut server) = WebServer::start(shared) else {
            eprintln!("port {PORT} busy, skipping");
            return;
        };
        let (mut ws, _) = tungstenite::connect(format!("ws://127.0.0.1:{PORT}{PATH}")).unwrap();
        let now = Local::now().timestamp();
        ws.send(Message::text(format!(r#"{{"Url":"https://docs.rs/a","Title":"A","Icon":"","Duration":7,"ActiveTime":{now}}}"#))).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        server.broadcast("sleep");
        let got = ws.read().unwrap();
        assert_eq!(got, Message::text("sleep"));
        let today = Local::now().date_naive();
        assert_eq!(db.web_totals(today, today).unwrap().0, 7);
        drop(ws);
        server.stop();
    }
}
