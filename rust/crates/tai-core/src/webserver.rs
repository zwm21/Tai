//! WebSocket server for the browser extensions (`ws://127.0.0.1:8908/TaiWebSentry`).
//!
//! Protocol is unchanged from the C# version so existing Chrome/Edge/Firefox
//! extensions keep working:
//! - extension -> Tai: JSON `{Url, Title, Icon, Duration, ActiveTime}` or `ping`
//! - Tai -> extension: `sleep` / `wake`
//!
//! Web pages are turned away, see [`let_in`].

use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use chrono::{DateTime, Datelike, Local};
use parking_lot::Mutex;
use serde::Deserialize;
use tungstenite::handshake::server::{ErrorResponse, Request};
use tungstenite::http::StatusCode;
use tungstenite::{Message, WebSocket};

use crate::diag::{clip, scrub_urls, Throttle};
use crate::tracker::Shared;
use crate::web_gate::Page;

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

/// One running client thread, counted from before it starts (handshake included) until it is gone.
struct Live(Arc<AtomicUsize>);

impl Live {
    fn new(n: &Arc<AtomicUsize>) -> Self {
        n.fetch_add(1, Ordering::SeqCst);
        Self(n.clone())
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

pub struct WebServer {
    stop: Arc<AtomicBool>,
    clients: Clients,
    live: Arc<AtomicUsize>,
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
        let live = Arc::new(AtomicUsize::new(0));
        let (s2, c2, l2) = (stop.clone(), clients.clone(), live.clone());
        let handle = std::thread::Builder::new()
            .name("tai-websocket".into())
            .spawn(move || accept_loop(listener, shared, s2, c2, l2))?;
        log::info!("websocket server listening on 127.0.0.1:{port}");
        Ok(Self { stop, clients, live, handle: Some(handle), port })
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

    /// Stop, and wait until every client thread is gone, so nothing is recorded any more (before an import). They
    /// notice within half a second; false when one is still busy after `max`.
    pub fn stop_and_wait(&mut self, max: Duration) -> bool {
        self.stop();
        let t0 = Instant::now();
        while self.live.load(Ordering::SeqCst) > 0 {
            if t0.elapsed() > max {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        true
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

fn accept_loop(listener: TcpListener, shared: Arc<Shared>, stop: Arc<AtomicBool>, clients: Clients, live: Arc<AtomicUsize>) {
    while !stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                let (shared, stop, clients) = (shared.clone(), stop.clone(), clients.clone());
                let live = Live::new(&live);
                let _ = std::thread::Builder::new().name("tai-ws-client".into()).spawn(move || {
                    let _live = live;
                    handle_client(stream, shared, stop, clients)
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(200)),
            Err(e) => {
                log::warn!("websocket accept: {e}");
                std::thread::sleep(Duration::from_millis(500));
            }
        }
    }
}

/// Whether to accept this connection, or the status and the reason to refuse it.
///
/// A browser says in `Origin` who connects, and a page cannot change that: `chrome-extension://…`, `moz-extension://…`,
/// or the address of the page (`null` for a file or a sandboxed frame). Pages must not get in, they could send made-up
/// records. Programs on this PC send no `Origin`, they could write to the database as well.
fn let_in(req: &Request) -> Result<(), (StatusCode, String)> {
    if req.uri().path() != PATH {
        return Err((StatusCode::NOT_FOUND, "wrong path".into()));
    }
    // More than one is no browser.
    for origin in req.headers().get_all("origin") {
        let origin = String::from_utf8_lossy(origin.as_bytes());
        let scheme = origin.split_once("://").map_or("", |(s, _)| s);
        // Safari has `safari-web-extension`.
        if !scheme.to_ascii_lowercase().ends_with("-extension") {
            return Err((StatusCode::FORBIDDEN, format!("a web page, {}", clip(&scrub_urls(&origin), 100))));
        }
    }
    Ok(())
}

/// A page can try again and again: one line an hour for each, and for a few of them only.
fn log_refused(why: &str) {
    static LOG: Mutex<Option<Throttle>> = Mutex::new(None);
    if let Some(n) = LOG.lock().get_or_insert_with(|| Throttle::new(Duration::from_secs(3600), 5)).check(why, Instant::now()) {
        log::warn!("websocket connection refused: {why}{}", if n > 0 { format!(" ({n} more)") } else { String::new() });
    }
}

fn handle_client(stream: TcpStream, shared: Arc<Shared>, stop: Arc<AtomicBool>, clients: Clients) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let browser = browser_at(&stream);
    let ws = match tungstenite::accept_hdr(stream, |req: &Request, resp| {
        let_in(req).map(|()| resp).map_err(|(status, why)| {
            log_refused(&why);
            let mut r = ErrorResponse::new(None);
            *r.status_mut() = status;
            r
        })
    }) {
        Ok(ws) => Arc::new(Client { ws: Mutex::new(ws), outbox: Mutex::new(Vec::new()) }),
        Err(e) => {
            log::debug!("websocket handshake: {}", clip(&e.to_string(), 200));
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
    log::info!(
        "browser extension connected: {} ({count} connected){}",
        browser.as_deref().unwrap_or("unknown browser"),
        if asleep { ", sent sleep" } else { "" }
    );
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
            Ok(Message::Text(t)) => handle_text(&shared, browser.as_deref(), t.as_str()),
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
    log::info!("browser extension disconnected: {} ({left} connected)", clip(&reason, 160));
}

/// The browser at the other end, as a [`crate::filter::process_key`]. None when that is no browser we know (a security
/// program can stand in between).
fn browser_at(stream: &TcpStream) -> Option<String> {
    #[cfg(windows)]
    {
        let (ours, theirs) = (stream.local_addr().ok()?.port(), stream.peer_addr().ok()?.port());
        let key = crate::win::local_peer(ours, theirs)?;
        (crate::web_insights::is_browser_process(&key) || crate::win::registered_browsers().contains(&key)).then_some(key)
    }
    #[cfg(not(windows))]
    {
        let _ = stream;
        None
    }
}

/// Longest time one record can have. The extensions up to 0.1.2 send one for all the time a page was open: only its end
/// can count then, about the time before nothing is known any more (`KEEP_HOURS` in `web_gate.rs`).
const MAX_SECS: i64 = 48 * 3600;
/// No extension sends more than this, but any program on this PC can connect.
const ABSURD_SECS: i64 = 366 * 86400;

/// Handle one message of the extension in `browser` ([`Page::browser`]).
pub fn handle_text(shared: &Shared, browser: Option<&str>, text: &str) {
    if text == "ping" {
        return;
    }
    let Ok(n) = serde_json::from_str::<NotifyWeb>(text) else {
        // The text may hold a full URL: log only its size.
        log::debug!("web message dropped: not a record ({} bytes)", text.len());
        return;
    };
    if !(1..=ABSURD_SECS).contains(&n.duration) {
        log::debug!("web record {} dropped: duration {}", crate::url::domain(&n.url), n.duration);
        return;
    }
    {
        let f = shared.filter.read();
        if !f.should_track_url(&n.url) {
            let why = if f.is_url_ignored(&n.url) { "ignored" } else { "not on the white list" };
            log::debug!("web record {} dropped: {why}", crate::url::domain(&n.url));
            return;
        }
    }
    let start = DateTime::from_timestamp(n.active_time, 0)
        .filter(|t| (1970..=9999).contains(&t.year()))
        .map(|t| t.with_timezone(&Local).naive_local())
        .unwrap_or_else(|| Local::now().naive_local());
    let seconds = n.duration.min(MAX_SECS);
    let start = start + chrono::Duration::seconds(n.duration - seconds);
    // It counts once it is known that somebody was there (`web_gate.rs`).
    shared.add_page(Page { browser: browser.map(str::to_string), url: n.url, title: n.title, icon: n.icon, start, seconds });
}

/// An icon that could not be loaded is asked for again after this long.
const ICON_RETRY: Duration = Duration::from_secs(3600);

/// Get the icon of a page that was recorded, unless that failed lately.
/// The extension's icon may be empty or a `data:`/browser-internal URL; the
/// site's own `/favicon.ico` etc. are tried as a fallback (see
/// [`favicon_candidates`]), so those pages still get a logo.
pub(crate) fn want_icon(shared: &Shared, page_url: &str, icon: &str) {
    // One attempt per site per retry window, whatever icon URL was reported.
    let key = crate::url::domain(page_url);
    if key.is_empty() {
        return;
    }
    let tried = shared.icons_tried.clone();
    {
        let mut t = tried.lock();
        let now = Instant::now();
        t.retain(|_, at| now.duration_since(*at) < ICON_RETRY);
        if t.contains_key(&key) {
            return;
        }
        t.insert(key.clone(), now);
    }
    let (db, dir, url, icon) = (shared.db.clone(), shared.data_dir.join("WebFavicons"), page_url.to_string(), icon.to_string());
    std::thread::spawn(move || match download_favicon(&icon, &url, &dir) {
        Ok(path) => {
            // The file is there now: the next page of the site only gets its name.
            tried.lock().remove(&key);
            if let Err(e) = db.set_web_icon(&url, &path) {
                log::debug!("favicon {}: save: {e:#}", crate::url::domain(&url));
            }
        }
        Err(why) => log::debug!("favicon {} not downloaded: {why}", crate::url::domain(&url)),
    });
}

/// Candidate icon URLs, best first: the reported icon (a PNG variant first
/// when it is SVG, which is saved under an `.ico` name and served as
/// `image/x-icon`, so the webview would not render it), then the site's
/// conventional icon paths. Only http(s) URLs are kept.
fn favicon_candidates(icon_url: &str, page_url: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |u: &str| {
        if (u.starts_with("http://") || u.starts_with("https://")) && !out.iter().any(|x| x == u) {
            out.push(u.to_string());
        }
    };
    let (path, query) = match icon_url.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (icon_url, None),
    };
    if path.to_ascii_lowercase().ends_with(".svg") {
        let png = format!("{}.png", &path[..path.len() - 4]);
        add(&match query {
            Some(q) => format!("{png}?{q}"),
            None => png,
        });
    }
    add(icon_url);
    if let Some(origin) = origin_of(page_url) {
        for suffix in ["/favicon.ico", "/apple-touch-icon.png", "/favicon.png"] {
            add(&format!("{origin}{suffix}"));
        }
    }
    out
}

/// `https://example.com/a/b` -> `https://example.com`; None for non-http(s).
fn origin_of(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let authority = rest.split('/').next().filter(|a| !a.is_empty())?;
    Some(format!("{scheme}://{authority}"))
}

/// Bytes the webview can render as an `<img>` when served as `image/x-icon`:
/// PNG, JPEG, GIF, ICO, BMP, WebP, AVIF. SVG and HTML error/challenge pages are
/// not: saving those under an `.ico` name only poisons the cache.
fn is_supported_image(bytes: &[u8]) -> bool {
    image_ext(bytes).is_some()
}

/// The kind of picture, by its first bytes.
pub(crate) fn image_ext(bytes: &[u8]) -> Option<&'static str> {
    let at = |i: usize, s: &[u8]| bytes.get(i..i + s.len()) == Some(s);
    let kinds = [
        ("png", at(0, b"\x89PNG")),
        ("jpg", at(0, &[0xFF, 0xD8, 0xFF])),
        ("gif", at(0, b"GIF8")),
        ("ico", at(0, &[0, 0, 1, 0])),
        ("bmp", at(0, b"BM")),
        ("webp", at(0, b"RIFF") && at(8, b"WEBP")),
        ("avif", at(4, b"ftypavif") || at(4, b"ftypavis")),
    ];
    kinds.into_iter().find_map(|(ext, is)| is.then_some(ext))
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
        // A cached file only counts when it really is an image; an earlier
        // HTML/SVG body saved under this name must not block retries all month.
        match std::fs::read(&file) {
            Ok(bytes) if is_supported_image(&bytes) => return Ok(rel),
            _ => {
                let _ = std::fs::remove_file(&file);
            }
        }
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("create folder: {e}"))?;
    // Some CDNs answer a bare HTTP-client user agent with 403; ask like a browser.
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36 Edg/126.0")
            .timeout_global(Some(Duration::from_secs(20)))
            .build(),
    );
    // ureq errors carry no URL (status code, io, timeout, host not found ...); scrub anyway.
    let why = |e: ureq::Error| crate::diag::scrub_urls(&e.to_string());
    let mut last = "no candidate icon URL".to_string();
    for url in favicon_candidates(icon_url, page_url) {
        let bytes = agent
            .get(&url)
            .header("Accept", "image/png,image/x-icon,image/*;q=0.8,*/*;q=0.5")
            .call()
            .map_err(why)
            .and_then(|resp| resp.into_body().with_config().limit(1024 * 1024).read_to_vec().map_err(why));
        match bytes {
            Ok(bytes) if is_supported_image(&bytes) => {
                std::fs::write(&file, bytes).map_err(|e| format!("write: {e}"))?;
                return Ok(rel);
            }
            Ok(_) => last = "response was not a supported image".into(),
            Err(e) => last = e,
        }
    }
    Err(last)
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
        handle_text(&shared, None, &format!(r#"{{"Url":"https://github.com/x","Title":"X","Icon":"","Duration":42,"ActiveTime":{ts}}}"#));
        handle_text(&shared, None, "ping");
        handle_text(&shared, None, r#"{"Url":"chrome://settings","Title":"","Icon":"","Duration":5,"ActiveTime":0}"#);
        let d = chrono::NaiveDate::from_ymd_opt(2026, 1, 5).unwrap();
        let (total, sites, _) = db.web_totals(d, d).unwrap();
        assert_eq!((total, sites), (42, 1));
    }

    /// Any program on this PC can connect: what no extension sends must not cost the records of the others.
    #[test]
    fn absurd_numbers_are_dropped() {
        let db = Arc::new(Db::open_in_memory().unwrap());
        let shared = Shared::new(db.clone(), std::env::temp_dir(), Config::default());
        shared.hold_pages();
        let (day, start) = ts(10, 0);
        let msg = |at: i64, secs: i64| format!(r#"{{"Url":"https://github.com/x","Title":"X","Icon":"","Duration":{secs},"ActiveTime":{at}}}"#);
        handle_text(&shared, None, &msg(start, 60));
        for secs in [i64::MAX, i64::MIN, ABSURD_SECS + 1, -1, 0] {
            handle_text(&shared, None, &msg(start, secs));
        }
        for at in [i64::MAX, i64::MIN, 8_210_266_876_799, 253_402_300_800] {
            handle_text(&shared, None, &msg(at, 60));
        }
        let later = day + chrono::Duration::hours(1);
        shared.write_settled_pages(later, later);
        assert_eq!(db.web_totals(day.date(), day.date()).unwrap().0, 60);
        // A page that was open for four days, sent by an old extension: its last two days.
        let days = |a: u64, b: u64| db.web_totals(day.date() - chrono::Days::new(a), day.date() - chrono::Days::new(b)).unwrap().0;
        handle_text(&shared, None, &msg(start - 4 * 86400, 4 * 86400));
        shared.write_settled_pages(later, later);
        assert_eq!((days(9, 3), days(2, 0)), (0, MAX_SECS + 60));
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
        handle_text(&shared, None, &msg(now_ts + 5, 60)); // starts after the pause -> dropped
        handle_text(&shared, None, &msg(now_ts - 600, 30)); // read before the pause, flushed while paused -> kept
        // (the 30 s record may cross midnight only if the test runs at 00:00; count it on both days)
        let kept = db.web_totals(today, today).unwrap().0 + db.web_totals(today.pred_opt().unwrap(), today.pred_opt().unwrap()).unwrap().0;
        assert_eq!(kept, 30);
        shared.set_paused(false);
        // away 10:05 .. 10:20
        shared.update_web_gate(ts(10, 10).0, Some(ts(10, 5).0), None);
        shared.update_web_gate(ts(10, 20).0, None, None);
        handle_text(&shared, None, &msg(ts(10, 0).1, 1200)); // 10:00 + 20 min -> cut to 5 min
        handle_text(&shared, None, &msg(ts(10, 7).1, 60)); // inside -> dropped
        handle_text(&shared, None, &msg(ts(10, 30).1, 60)); // after -> kept
        assert_eq!(db.web_totals(d, d).unwrap().0, 360);
    }

    /// #326: the extensions up to 0.1.2 count a page that loads while the browser is in the background.
    #[test]
    fn a_page_in_the_background_does_not_count() {
        let db = Arc::new(Db::open_in_memory().unwrap());
        let shared = Shared::new(db.clone(), std::env::temp_dir(), Config::default());
        for i in 0..2100 {
            shared.saw_in_front(ts(9, 0).0 + chrono::Duration::seconds(i), if (30..2070).contains(&i) { "code" } else { "chrome" });
        }
        let msg = format!(r#"{{"Url":"https://github.com/x","Title":"X","Icon":"","Duration":2065,"ActiveTime":{}}}"#, ts(9, 0).1 + 35);
        let secs = |b: Option<&str>| {
            let before = db.web_totals(ts(9, 0).0.date(), ts(9, 0).0.date()).unwrap().0;
            super::handle_text(&shared, b, &msg);
            db.web_totals(ts(9, 0).0.date(), ts(9, 0).0.date()).unwrap().0 - before
        };
        assert_eq!(secs(Some("chrome")), 31);
        assert_eq!(secs(None), 2065);
    }

    /// A site whose icon cannot be loaded is not asked every minute.
    #[test]
    fn a_missing_icon_is_asked_for_once() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let icon = format!("http://{}/favicon.ico", l.local_addr().unwrap());
        let asked = Arc::new(AtomicUsize::new(0));
        let a2 = asked.clone();
        std::thread::spawn(move || {
            for c in l.incoming().flatten() {
                use std::io::{Read, Write};
                let mut c = c;
                let _ = c.read(&mut [0; 2048]);
                a2.fetch_add(1, Ordering::SeqCst);
                let _ = c.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            }
        });
        let dir = tempfile::tempdir().unwrap();
        let shared = Shared::new(Arc::new(Db::open_in_memory().unwrap()), dir.path().to_path_buf(), Config::default());
        // Page on the same local origin, so the domain fallbacks stay local:
        // one attempt asks favicon.ico + apple-touch-icon.png + favicon.png.
        let page = icon.replace("/favicon.ico", "/x");
        for _ in 0..5 {
            want_icon(&shared, &page, &icon);
            std::thread::sleep(Duration::from_millis(100));
        }
        assert_eq!(asked.load(Ordering::SeqCst), 3);
        // A data: icon for the same site is throttled by domain, not re-asked.
        want_icon(&shared, &page, "data:image/png;base64,xx");
        assert_eq!(shared.icons_tried.lock().len(), 1);
        assert_eq!(asked.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn favicon_candidates_fall_back_to_domain() {
        // Empty / data: / browser-internal icons still get domain candidates.
        for icon in ["", "data:image/png;base64,xx", "chrome-extension://abc/i.png"] {
            assert_eq!(
                favicon_candidates(icon, "https://muse.ai/chat/1"),
                vec![
                    "https://muse.ai/favicon.ico",
                    "https://muse.ai/apple-touch-icon.png",
                    "https://muse.ai/favicon.png",
                ],
                "icon={icon}"
            );
        }
        // SVG: PNG variant first, then the SVG itself, then domain paths.
        let c = favicon_candidates("https://example.com/icon.svg?v=2", "https://example.com/p");
        assert_eq!(c[0], "https://example.com/icon.png?v=2");
        assert_eq!(c[1], "https://example.com/icon.svg?v=2");
        assert!(c.contains(&"https://example.com/favicon.ico".to_string()));
        // A real icon keeps priority and is not duplicated by the fallback.
        let c = favicon_candidates("https://example.com/favicon.ico", "https://example.com/");
        assert_eq!(c[0], "https://example.com/favicon.ico");
        assert_eq!(c.len(), 3);
    }

    #[test]
    fn supported_image_sniffs_magic_bytes() {
        assert!(is_supported_image(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A]));
        assert!(is_supported_image(&[0x00, 0x00, 0x01, 0x00, 0x01, 0x00]));
        assert!(is_supported_image(b"RIFF\x00\x00\x00\x00WEBP"));
        assert!(is_supported_image(b"\x00\x00\x00\x20ftypavif"));
        assert!(!is_supported_image(b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>"));
        assert!(!is_supported_image(b"<!DOCTYPE html><html>challenge</html>"));
        assert!(!is_supported_image(b""));
    }

    /// SVG-only icon with no same-name PNG, an HTML answer and a poisoned
    /// cache file must all end with the domain's real favicon on disk.
    #[test]
    fn download_favicon_falls_back_and_replaces_bad_cache() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for c in l.incoming().flatten() {
                use std::io::{Read, Write};
                let mut c = c;
                let mut buf = [0u8; 4096];
                let n = c.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
                let (code, body): (&str, &[u8]) = match path.as_str() {
                    "/favicon.ico" => ("200 OK", &[0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0, 0]),
                    "/icon.svg" => ("200 OK", b"<svg></svg>"),
                    "/html.ico" => ("200 OK", b"<!DOCTYPE html><html>challenge</html>"),
                    _ => ("404 Not Found", b""),
                };
                let head = format!("HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = c.write_all(head.as_bytes());
                let _ = c.write_all(body);
            }
        });
        let dir = tempfile::tempdir().unwrap();
        let page = format!("{base}/chat/1");
        // SVG icon, /icon.png 404s: falls back to /favicon.ico.
        let rel = download_favicon(&format!("{base}/icon.svg"), &page, dir.path()).unwrap();
        let saved = std::fs::read(dir.path().join(rel.rsplit('\\').next().unwrap())).unwrap();
        assert!(is_supported_image(&saved));
        // Poison the cache with HTML: the next download replaces it.
        let file = dir.path().join(rel.rsplit('\\').next().unwrap());
        std::fs::write(&file, b"<!DOCTYPE html>").unwrap();
        let rel2 = download_favicon(&format!("{base}/html.ico"), &page, dir.path()).unwrap();
        assert_eq!(rel, rel2);
        assert!(is_supported_image(&std::fs::read(&file).unwrap()));
        // Empty icon: domain candidates alone are enough (valid cache now).
        assert!(download_favicon("", &page, dir.path()).is_ok());
    }

    /// Dropped records are logged with the domain only, never the full URL or title.
    #[test]
    fn dropped_records_log_domain_only() {
        let db = Arc::new(Db::open_in_memory().unwrap());
        let shared = Shared::new(db, std::env::temp_dir(), Config::default());
        shared.set_paused(true);
        let logs = crate::diag::testlog::capture(|| {
            // starts in 2100, after the pause: dropped
            handle_text(&shared, None, r#"{"Url":"https://mail.example.com/inbox/secret?id=1","Title":"Secret mail","Icon":"","Duration":30,"ActiveTime":4102444800}"#);
            handle_text(&shared, None, r#"{"Url":"https://mail.example.com/inbox/secret?id=1","Title":"T","Icon":"","Duration":0,"ActiveTime":1}"#);
            handle_text(&shared, None, r#"not json https://mail.example.com/inbox/secret"#);
        });
        assert_eq!(logs.len(), 3, "{logs:?}");
        assert!(logs[0].contains("mail.example.com") && logs[0].contains("dropped"));
        assert!(logs.iter().all(|l| !l.contains("secret") && !l.contains("Secret")), "{logs:?}");
    }

    #[test]
    fn only_websites_on_the_white_list_are_recorded() {
        let db = Arc::new(Db::open_in_memory().unwrap());
        let mut config = Config::default();
        config.behavior.is_url_white_list = true;
        config.behavior.url_white_list = vec!["github.com".into()];
        let shared = Shared::new(db.clone(), std::env::temp_dir(), config);
        let (day, at) = ts(10, 0);
        let logs = crate::diag::testlog::capture(|| {
            handle_text(&shared, None, &format!(r#"{{"Url":"https://github.com/x","Title":"X","Icon":"","Duration":42,"ActiveTime":{at}}}"#));
            handle_text(&shared, None, &format!(r#"{{"Url":"https://reddit.com/r/secret","Title":"secret","Icon":"","Duration":30,"ActiveTime":{at}}}"#));
        });
        let (total, sites, _) = db.web_totals(day.date(), day.date()).unwrap();
        assert_eq!((total, sites), (42, 1));
        assert!(logs.iter().any(|l| l.contains("reddit.com dropped: not on the white list")), "{logs:?}");
        assert!(logs.iter().all(|l| !l.contains("secret")), "{logs:?}");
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

    fn asks(path: &str, origins: &[&str]) -> Request {
        let mut r = tungstenite::http::Request::builder().uri(path);
        for o in origins {
            r = r.header("Origin", *o);
        }
        r.body(()).unwrap()
    }

    /// What the browsers sent, taken from real ones: Chrome and Edge 159, Firefox 130 and 162.
    #[test]
    fn only_extensions_and_programs_are_let_in() {
        for ok in ["chrome-extension://haindjpnimcbkeapbimdchehboaiefbh", "moz-extension://1ee6659d-0ff4-4c1c-b522-d8c33e8452ea", "safari-web-extension://A-1", "Chrome-Extension://a"] {
            assert_eq!(let_in(&asks(PATH, &[ok])), Ok(()), "{ok}");
        }
        assert_eq!(let_in(&asks(PATH, &[])), Ok(()), "a program");
        assert_eq!(let_in(&asks("/other", &[])).unwrap_err().0, StatusCode::NOT_FOUND);
        let pages = [
            "http://localhost:5173",
            "https://example.com",
            "null",
            "",
            "file://",
            "chrome-extension",
            "https://chrome-extension",
            "https://x.com/chrome-extension://a",
            "https://a-extension://b",
            "chrome-extension.example.com",
        ];
        for page in pages {
            assert_eq!(let_in(&asks(PATH, &[page])).unwrap_err().0, StatusCode::FORBIDDEN, "{page}");
        }
        for two in [["chrome-extension://a", "https://example.com"], ["https://example.com", "chrome-extension://a"]] {
            assert_eq!(let_in(&asks(PATH, &two)).unwrap_err().0, StatusCode::FORBIDDEN, "{two:?}");
        }
        // The log names the page, but nothing more of its address.
        assert_eq!(let_in(&asks(PATH, &["https://u:pw@example.com/secret?x=1"])).unwrap_err().1, "a web page, https://example.com/…");
        assert!(let_in(&asks(PATH, &[&format!("https://{}.com", "a".repeat(5000))])).unwrap_err().1.len() < 200);
    }

    /// A page is turned away before anything it says is read, the extension next to it goes on.
    #[test]
    fn a_web_page_cannot_connect() {
        use tungstenite::client::IntoClientRequest;
        let db = Arc::new(Db::open_in_memory().unwrap());
        let shared = Shared::new(db.clone(), std::env::temp_dir(), Config::default());
        let mut server = WebServer::start_on(shared, 0).unwrap();
        let connect = |origin: &str| {
            let mut r = format!("ws://127.0.0.1:{}{PATH}", server.port()).into_client_request().unwrap();
            r.headers_mut().insert("Origin", origin.parse().unwrap());
            tungstenite::connect(r)
        };
        let now = Local::now().timestamp();
        let msg = |secs: i64| Message::text(format!(r#"{{"Url":"https://docs.rs/a","Title":"A","Icon":"","Duration":{secs},"ActiveTime":{now}}}"#));
        let (mut ws, _) = connect("chrome-extension://haindjpnimcbkeapbimdchehboaiefbh").unwrap();
        for page in ["http://localhost:5173", "null"] {
            match connect(page) {
                Err(tungstenite::Error::Http(r)) => assert_eq!(r.status(), StatusCode::FORBIDDEN, "{page}"),
                other => panic!("{page}: {other:?}"),
            }
        }
        assert_eq!(server.client_count(), 1);
        ws.send(msg(7)).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let today = Local::now().date_naive();
        assert_eq!(db.web_totals(today, today).unwrap().0, 7);
        drop(ws);
        server.stop();
    }

    #[test]
    fn a_page_that_keeps_trying_does_not_fill_the_log() {
        let logs = crate::diag::testlog::capture(|| {
            for _ in 0..50 {
                log_refused("a web page, https://again.example");
            }
            for i in 0..50 {
                log_refused(&format!("a web page, https://{i}.example"));
            }
        });
        assert!((1..=5).contains(&logs.len()), "{logs:?}");
        assert!(logs[0].starts_with("WARN websocket connection refused: a web page, https://"), "{logs:?}");
    }

    /// An import must not lose records: once this returns, a client that keeps sending changes nothing any more.
    #[test]
    fn nothing_is_written_after_stop_and_wait() {
        let db = Arc::new(Db::open_in_memory().unwrap());
        let shared = Shared::new(db.clone(), std::env::temp_dir(), Config::default());
        let mut server = WebServer::start_on(shared, 0).unwrap();
        let (mut ws, _) = tungstenite::connect(format!("ws://127.0.0.1:{}{PATH}", server.port())).unwrap();
        let now = Local::now().timestamp();
        let sender = std::thread::spawn(move || {
            for i in 0..400 {
                let m = format!(r#"{{"Url":"https://docs.rs/{i}","Title":"A","Icon":"","Duration":1,"ActiveTime":{now}}}"#);
                if ws.send(Message::text(m)).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(3));
            }
        });
        std::thread::sleep(Duration::from_millis(300));
        assert!(server.stop_and_wait(Duration::from_secs(5)));
        let n = db.conn().total_changes();
        assert!(n > 0);
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(db.conn().total_changes(), n);
        sender.join().unwrap();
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
