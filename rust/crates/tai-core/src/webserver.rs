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

/// One connected extension. Messages to it are queued in `outbox` and sent by its own thread between reads, so a
/// broadcast never waits for a blocked read (the tracker thread calls it).
struct Client {
    ws: Mutex<WebSocket<TcpStream>>,
    outbox: Mutex<Vec<String>>,
}

type Clients = Arc<Mutex<Vec<Arc<Client>>>>;

pub struct WebServer {
    stop: Arc<AtomicBool>,
    clients: Clients,
    handle: Option<JoinHandle<()>>,
    port: u16,
}

impl WebServer {
    /// Bind to localhost only (C# bound all interfaces; there is no reason to expose it).
    pub fn start(shared: Arc<Shared>) -> std::io::Result<Self> {
        Self::start_on(shared, PORT)
    }

    /// [`WebServer::start`] on another port (0 = any free port, see [`WebServer::port`]); for tests.
    pub fn start_on(shared: Arc<Shared>, port: u16) -> std::io::Result<Self> {
        let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port)))?;
        let port = listener.local_addr()?.port();
        listener.set_nonblocking(true)?;
        let stop = Arc::new(AtomicBool::new(false));
        let clients: Clients = Arc::default();
        let (s2, c2) = (stop.clone(), clients.clone());
        let handle = std::thread::Builder::new()
            .name("tai-websocket".into())
            .spawn(move || accept_loop(listener, shared, s2, c2))?;
        log::info!("websocket server listening on 127.0.0.1:{port}");
        Ok(Self { stop, clients, handle: Some(handle), port })
    }

    /// The bound port.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Queue `msg` (`sleep` / `wake`) for every connected extension; each client thread sends it within ~0.5 s,
    /// in order.
    pub fn broadcast(&self, msg: &str) {
        let list = self.clients.lock().clone();
        log::debug!("websocket broadcast {msg} to {} client(s)", list.len());
        for c in list {
            c.outbox.lock().push(msg.to_string());
        }
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
            log::info!("websocket server on port {} stopped ({} client(s) were connected)", self.port, self.clients.lock().len());
        }
    }

    /// Number of connected extensions.
    pub fn client_count(&self) -> usize {
        self.clients.lock().len()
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
        Ok(ws) => Arc::new(Client { ws: Mutex::new(ws), outbox: Mutex::new(Vec::new()) }),
        Err(e) => {
            log::debug!("websocket handshake: {}", crate::diag::clip(&e.to_string(), 200));
            return;
        }
    };
    let asleep;
    let count;
    {
        // Register and queue the current state under the list lock, so a broadcast cannot slip in between
        // (an extension connecting while the user is away starts asleep).
        let mut list = clients.lock();
        asleep = shared.is_web_asleep();
        if asleep {
            ws.outbox.lock().push("sleep".into());
        }
        list.push(ws.clone());
        count = list.len();
    }
    log::info!("browser extension connected ({count} connected){}", if asleep { ", sent sleep" } else { "" });
    let mut reason = "server stopped".to_string();
    while !stop.load(Ordering::SeqCst) {
        let out: Vec<String> = std::mem::take(&mut *ws.outbox.lock());
        if !out.is_empty() {
            let mut w = ws.ws.lock();
            if let Some(e) = out.into_iter().find_map(|m| w.send(Message::text(m)).err()) {
                reason = format!("send failed: {e}");
                break;
            }
        }
        let msg = ws.ws.lock().read();
        match msg {
            Ok(Message::Text(t)) => handle_text(&shared, t.as_str()),
            Ok(Message::Close(_)) => {
                reason = "closed by the browser".into();
                break;
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(e) => {
                reason = e.to_string();
                break;
            }
        }
    }
    let left = {
        let mut list = clients.lock();
        list.retain(|c| !Arc::ptr_eq(c, &ws));
        list.len()
    };
    log::info!("browser extension disconnected: {} ({left} connected)", crate::diag::clip(&reason, 160));
}

/// Handle one extension message.
pub fn handle_text(shared: &Shared, text: &str) {
    if text == "ping" {
        return;
    }
    let Ok(n) = serde_json::from_str::<NotifyWeb>(text) else {
        // The text may hold a full URL: log only its size.
        log::debug!("web message dropped: not a record ({} bytes)", text.len());
        return;
    };
    if n.duration <= 0 {
        log::debug!("web record {} dropped: duration {}", crate::url::domain(&n.url), n.duration);
        return;
    }
    if shared.filter.read().is_url_ignored(&n.url) {
        log::debug!("web record {} dropped: ignored", crate::url::domain(&n.url));
        return;
    }
    let start = DateTime::from_timestamp(n.active_time, 0)
        .map(|t| t.with_timezone(&Local).naive_local())
        .unwrap_or_else(|| Local::now().naive_local());
    // Paused / away / locked / asleep (#326): drop what started inside such a stretch, cut what ran into one.
    let secs = shared.web_allowed_seconds(start, n.duration);
    if secs < n.duration {
        log::debug!("web record {}: dropped {} of {} s (paused / away)", crate::url::domain(&n.url), n.duration - secs, n.duration);
    }
    if secs <= 0 {
        return;
    }
    if let Err(e) = shared.db.record_web_duration(&n.url, &n.title, secs, start) {
        log::error!("record web {}: {}", crate::url::domain(&n.url), crate::diag::scrub_urls(&format!("{e:#}")));
        return;
    }
    if !n.icon.is_empty() && n.icon.starts_with("http") {
        let (db, dir, url, icon) = (shared.db.clone(), shared.data_dir.join("WebFavicons"), n.url, n.icon);
        std::thread::spawn(move || {
            match download_favicon(&icon, &url, &dir) {
                Ok(path) => {
                    if let Err(e) = db.set_web_icon(&url, &path) {
                        log::debug!("favicon {}: save: {e:#}", crate::url::domain(&url));
                    }
                }
                Err(why) => log::debug!("favicon {} not downloaded: {why}", crate::url::domain(&url)),
            }
        });
    }
}

/// Download a favicon once per site per month (C# naming: `<SiteName><yyyyMM>.ico`). Err = why not (no URLs in it).
fn download_favicon(icon_url: &str, page_url: &str, dir: &std::path::Path) -> Result<String, String> {
    let name: String = format!("{}{}", crate::url::site_name(page_url), Local::now().format("%Y%m"))
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .collect();
    let file = dir.join(format!("{name}.ico"));
    let rel = format!("WebFavicons\\{name}.ico");
    if file.exists() {
        return Ok(rel);
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("create folder: {e}"))?;
    let url = icon_url.replace(".svg", ".png");
    // ureq errors carry no URL (status code, io, timeout, host not found ...); scrub anyway.
    let why = |e: ureq::Error| crate::diag::scrub_urls(&e.to_string());
    let resp = ureq::get(&url).call().map_err(why)?;
    let mut body = resp.into_body();
    let bytes = body.with_config().limit(1024 * 1024).read_to_vec().map_err(why)?;
    if bytes.is_empty() {
        return Err("empty body".into());
    }
    std::fs::write(&file, bytes).map_err(|e| format!("write: {e}"))?;
    Ok(rel)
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

    fn ts(h: u32, m: u32) -> (chrono::NaiveDateTime, i64) {
        let t = chrono::NaiveDate::from_ymd_opt(2026, 1, 5).unwrap().and_hms_opt(h, m, 0).unwrap();
        (t, t.and_local_timezone(Local).unwrap().timestamp())
    }

    /// #326: records that start after the pause are dropped, ones from before it are kept (cut at the pause);
    /// records inside an away stretch are dropped or cut.
    #[test]
    fn drops_records_while_paused_or_away() {
        let db = Arc::new(Db::open_in_memory().unwrap());
        let shared = Shared::new(db.clone(), std::env::temp_dir(), Config::default());
        let msg = |at: i64, secs: i64| format!(r#"{{"Url":"https://github.com/x","Title":"X","Icon":"","Duration":{secs},"ActiveTime":{at}}}"#);
        let d = chrono::NaiveDate::from_ymd_opt(2026, 1, 5).unwrap();
        let today = Local::now().date_naive();
        let now_ts = Local::now().timestamp();
        shared.set_paused(true);
        handle_text(&shared, &msg(now_ts + 5, 60)); // starts after the pause -> dropped
        handle_text(&shared, &msg(now_ts - 600, 30)); // read before the pause, flushed while paused -> kept
        // (the 30 s record may cross midnight only if the test runs at 00:00; count it on both days)
        let kept = db.web_totals(today, today).unwrap().0 + db.web_totals(today.pred_opt().unwrap(), today.pred_opt().unwrap()).unwrap().0;
        assert_eq!(kept, 30);
        shared.set_paused(false);
        // away 10:05 .. 10:20
        shared.update_web_gate(ts(10, 10).0, Some(ts(10, 5).0), None);
        shared.update_web_gate(ts(10, 20).0, None, None);
        handle_text(&shared, &msg(ts(10, 0).1, 1200)); // 10:00 + 20 min -> cut to 5 min
        handle_text(&shared, &msg(ts(10, 7).1, 60)); // inside -> dropped
        handle_text(&shared, &msg(ts(10, 30).1, 60)); // after -> kept
        assert_eq!(db.web_totals(d, d).unwrap().0, 360);
    }

    /// Dropped records are logged with the domain only, never the full URL or title.
    #[test]
    fn dropped_records_log_domain_only() {
        let db = Arc::new(Db::open_in_memory().unwrap());
        let shared = Shared::new(db, std::env::temp_dir(), Config::default());
        shared.set_paused(true);
        let logs = crate::diag::testlog::capture(|| {
            // starts in 2100, after the pause: dropped
            handle_text(&shared, r#"{"Url":"https://mail.example.com/inbox/secret?id=1","Title":"Secret mail","Icon":"","Duration":30,"ActiveTime":4102444800}"#);
            handle_text(&shared, r#"{"Url":"https://mail.example.com/inbox/secret?id=1","Title":"T","Icon":"","Duration":0,"ActiveTime":1}"#);
            handle_text(&shared, r#"not json https://mail.example.com/inbox/secret"#);
        });
        assert_eq!(logs.len(), 3, "{logs:?}");
        assert!(logs[0].contains("mail.example.com") && logs[0].contains("dropped"));
        assert!(logs.iter().all(|l| !l.contains("secret") && !l.contains("Secret")), "{logs:?}");
    }

    /// End-to-end: real socket, real handshake, same message the extension sends.
    #[test]
    fn websocket_roundtrip() {
        let db = Arc::new(Db::open_in_memory().unwrap());
        let shared = Shared::new(db.clone(), std::env::temp_dir(), Config::default());
        let mut server = WebServer::start_on(shared, 0).unwrap();
        let (mut ws, _) = tungstenite::connect(format!("ws://127.0.0.1:{}{PATH}", server.port())).unwrap();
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

    /// A client connecting while the user is away gets `sleep` right away.
    #[test]
    fn new_client_gets_current_sleep_state() {
        let db = Arc::new(Db::open_in_memory().unwrap());
        let shared = Shared::new(db, std::env::temp_dir(), Config::default());
        shared.set_paused(true);
        let mut server = WebServer::start_on(shared.clone(), 0).unwrap();
        let (mut ws, _) = tungstenite::connect(format!("ws://127.0.0.1:{}{PATH}", server.port())).unwrap();
        assert_eq!(ws.read().unwrap(), Message::text("sleep"));
        // and the later transitions arrive in order
        std::thread::sleep(Duration::from_millis(100));
        server.broadcast("wake");
        server.broadcast("sleep");
        assert_eq!(ws.read().unwrap(), Message::text("wake"));
        assert_eq!(ws.read().unwrap(), Message::text("sleep"));
        // a client connecting while counting gets nothing first: its first message is the next broadcast
        shared.set_paused(false);
        let (mut ws2, _) = tungstenite::connect(format!("ws://127.0.0.1:{}{PATH}", server.port())).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        server.broadcast("wake");
        assert_eq!(ws2.read().unwrap(), Message::text("wake"));
        drop((ws, ws2));
        server.stop();
    }
}
