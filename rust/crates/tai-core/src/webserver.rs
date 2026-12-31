//! WebSocket server for the browser extensions (`ws://127.0.0.1:8908/TaiWebSentry`).
//!
//! Protocol is unchanged from the C# version so existing Chrome/Edge/Firefox
//! extensions keep working:
//! - extension -> Tai: JSON `{Url, Title, Icon, Duration, ActiveTime}` or `ping`
//! - Tai -> extension: `sleep` / `wake`
//!
//! Web pages are turned away, see [`let_in`].

use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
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
    static CONNS: AtomicU64 = AtomicU64::new(1);
    let conn = CONNS.fetch_add(1, Ordering::Relaxed);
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
            Ok(Message::Text(t)) => handle_text(&shared, browser.as_deref(), conn, t.as_str()),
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
    #[cfg(target_os = "macos")]
    {
        let (ours, theirs) = (stream.local_addr().ok()?.port(), stream.peer_addr().ok()?.port());
        let key = crate::macos::local_peer(ours, theirs)?;
        (crate::web_insights::is_browser_process(&key) || crate::macos::registered_browsers().contains(&key)).then_some(key)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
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

/// Handle one message of the extension in `browser` ([`Page::browser`]) at the other end of `conn` ([`Page::conn`]).
pub fn handle_text(shared: &Shared, browser: Option<&str>, conn: u64, text: &str) {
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
    shared.add_page(Page { browser: browser.map(str::to_string), conn, url: n.url, title: n.title, icon: n.icon, start, seconds });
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

/// The bare host name of a site that others can know. Not of an address, this PC or a local network: nobody else has
/// their icons, and their names are nobody's business. By the name alone, see also [`is_inside`].
pub(crate) fn public_host(page_url: &str) -> Option<String> {
    const LOCAL: [&str; 14] = [
        "arpa", "corp", "example", "home", "internal", "intra", "intranet", "invalid", "lan", "local", "localdomain", "onion", "private", "test",
    ];
    let host = origin_of(page_url)?.parse::<ureq::http::Uri>().ok()?.host()?.trim_end_matches('.').to_ascii_lowercase();
    let (_, end) = host.rsplit_once('.')?;
    let router = host == "fritz.box" || host.ends_with(".fritz.box");
    (!crate::url::is_address_host(&host) && !LOCAL.contains(&end) && !router).then_some(host)
}

/// What a website may be called when somebody else is asked about it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Name {
    Public(String),
    /// One of this PC or of the local network.
    Local,
    /// It can be one of the local network: not named either.
    Withheld,
}

/// Stricter than [`is_inside`]: a name that is not found is one of a website that is gone, or of a company network while its
/// VPN is off. Of these only the main domain is told.
pub(crate) fn name_for_others(domain: &str, ways: &[Option<ureq::Proxy>]) -> Name {
    // `user:password@example.com`
    let domain = domain.rsplit('@').next().unwrap_or_default();
    match public_host(&format!("https://{domain}/")) {
        Some(host) => told_as(domain, &host, is_exception(&host, ways), &addresses),
        None => Name::Local,
    }
}

/// Endings of names anybody can have. One that is not here can be made up for a network at home or in a company.
#[rustfmt::skip]
const ENDS: &[&str] = &[
    "ac", "ae", "ai", "app", "ar", "art", "asia", "at", "au", "az", "ba", "bd", "be", "bg", "biz", "blog", "br", "by", "ca", "cc", "ch", "chat", "cl", "cloud", "club",
    "cn", "co", "com", "cool", "cy", "cz", "de", "design", "dev", "dk", "ec", "edu", "ee", "eg", "es", "eu", "fi", "fm", "fr", "fun", "games", "ge", "gg", "gov", "gr",
    "hk", "hr", "hu", "icu", "id", "ie", "il", "in", "info", "ink", "io", "ir", "is", "it", "jp", "ke", "kh", "kr", "kz", "la", "life", "link", "live", "lk", "lt", "ltd",
    "lu", "lv", "ma", "md", "me", "mk", "mm", "mn", "mo", "mobi", "moe", "mx", "my", "net", "news", "ng", "nl", "no", "np", "nu", "nz", "one", "online", "org", "page",
    "pe", "ph", "pk", "pl", "pro", "pt", "pub", "pw", "qa", "ren", "ro", "rs", "ru", "sa", "se", "sg", "sh", "shop", "si", "site", "sk", "so", "social", "space", "store",
    "su", "tech", "th", "tk", "tn", "to", "today", "top", "tr", "tv", "tw", "ua", "uk", "us", "uy", "uz", "ve", "vip", "vn", "wang", "website", "wiki", "win", "work",
    "world", "ws", "xin", "xyz", "za", "zone",
];

/// `except`: Windows has it as an exception from the proxy, so it can be one of the company.
fn told_as(domain: &str, host: &str, except: bool, find: &dyn Fn(&str) -> Vec<std::net::IpAddr>) -> Name {
    let ips = find(host);
    if !ips.is_empty() {
        return if is_local(&ips) { Name::Local } else { Name::Public(domain.to_string()) };
    }
    let main = crate::detail::main_domain(host);
    if main != host && is_local(&find(&main)) {
        return Name::Local;
    }
    let end = main.rsplit('.').next().unwrap_or_default();
    if except || !ENDS.contains(&end) { Name::Withheld } else { Name::Public(main) }
}

/// Whether a public looking name leads into the local network, or Windows has it as an exception from the proxy. One that
/// is not found counts as outside: behind a proxy that is normal.
fn is_inside(host: &str, ways: &[Option<ureq::Proxy>]) -> bool {
    is_exception(host, ways) || is_local(&addresses(host))
}

fn is_exception(host: &str, ways: &[Option<ureq::Proxy>]) -> bool {
    let uri = format!("https://{host}/").parse::<ureq::http::Uri>();
    uri.is_ok_and(|uri| ways.iter().flatten().any(|p| p.is_no_proxy(&uri)))
}

fn addresses(host: &str) -> Vec<std::net::IpAddr> {
    use std::net::ToSocketAddrs;
    (host, 443).to_socket_addrs().map(|a| a.map(|a| a.ip()).collect()).unwrap_or_default()
}

/// The addresses of one name. `fc00::` counts only without IPv4: proxy programs answer with made-up addresses for every name,
/// 198.18.x.x (not local here) and also those.
pub(crate) fn is_local(ips: &[std::net::IpAddr]) -> bool {
    use std::net::IpAddr::{V4, V6};
    let v4 = |ip: &std::net::IpAddr| match ip {
        V4(a) => Some(*a),
        V6(a) => a.to_ipv4_mapped(),
    };
    let shared = |a: std::net::Ipv4Addr| a.octets()[0] == 100 && a.octets()[1] & 0xc0 == 64;
    let has_v4 = ips.iter().any(|ip| v4(ip).is_some());
    ips.iter().any(|ip| match (v4(ip), ip) {
        (Some(a), _) => a.is_private() || a.is_loopback() || a.is_link_local() || a.is_unspecified() || shared(a),
        (None, V6(a)) => a.is_loopback() || a.is_unspecified() || a.segments()[0] & 0xffc0 == 0xfe80 || (!has_v4 && a.segments()[0] & 0xfe00 == 0xfc00),
        _ => false,
    })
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
    let ways = crate::proxy::ways();
    let bytes = fetch_icon(&favicon_candidates(icon_url, page_url), &ways).or_else(|site| match public_host(page_url) {
        Some(host) if !is_inside(&host, &ways) => from_duckduckgo(DUCKDUCKGO, &host, dir, &ways),
        _ => Err(site.why),
    })?;
    crate::icon_files::save(&file, &bytes).map_err(|e| format!("write: {e}"))?;
    Ok(rel)
}

const DUCKDUCKGO: &str = "https://icons.duckduckgo.com/ip3";

/// The icon of a site that does not give one itself, from DuckDuckGo's collection. It gets the name of the site only, and
/// is not asked again in the same month when it has none: `<host>.none` holds that month.
fn from_duckduckgo(at: &str, host: &str, dir: &std::path::Path, ways: &[Option<ureq::Proxy>]) -> Result<Vec<u8>, String> {
    let (none, month) = (dir.join(format!("{host}.none")), Local::now().format("%Y%m").to_string());
    if std::fs::read_to_string(&none).is_ok_and(|m| m == month) {
        return Err("no icon anywhere, asked this month".into());
    }
    fetch_icon(&[format!("{at}/{host}.ico")], ways).map_err(|e| {
        if e.has_none {
            let _ = std::fs::write(&none, month);
        }
        format!("duckduckgo: {}", e.why)
    })
}

/// Why there is no picture. `has_none`: the address asked last has said so itself.
#[derive(Debug, PartialEq)]
struct NoIcon {
    why: String,
    has_none: bool,
}

/// The first of `urls` that is a picture. A site that does not answer one of the `ways` is asked the next way: behind a
/// proxy many cannot be reached without it (#446), and a proxy may be switched on in Windows but not run. One that
/// answers none of them is not waited for again.
fn fetch_icon(urls: &[String], ways: &[Option<ureq::Proxy>]) -> Result<Vec<u8>, NoIcon> {
    // Some CDNs answer a bare HTTP-client user agent with 403; ask like a browser.
    let agent = |proxy| {
        let b = ureq::Agent::config_builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36 Edg/126.0")
            .timeout_global(Some(Duration::from_secs(20)))
            .proxy(proxy);
        ureq::Agent::new_with_config(b.build())
    };
    let ways: Vec<_> = ways.iter().map(|p| (agent(p.clone()), p)).collect();
    // `moved`: the site has sent us on, so it is there even if the other place is not.
    let ask = |agent: &ureq::Agent, url: &str, moved: &mut bool| {
        let get = || agent.get(url).header("Accept", "image/png,image/x-icon,image/*;q=0.8,*/*;q=0.5");
        let mut resp = get().config().max_redirects(0).build().call()?;
        if resp.status().is_redirection() {
            *moved = true;
            resp = get().call()?;
        }
        resp.into_body().with_config().limit(1024 * 1024).read_to_vec()
    };
    use ureq::Error::{ConnectProxyFailed, ConnectionFailed, HostNotFound, Io, Rustls, Timeout, Tls};
    let mut last = NoIcon { why: "no candidate icon URL".into(), has_none: false };
    let mut silent = Vec::new();
    for url in urls {
        let site = origin_of(url);
        if silent.contains(&site) {
            continue;
        }
        let (mut answered, mut moved) = (false, false);
        for (i, (agent, proxy)) in ways.iter().enumerate() {
            // The last way is for every address.
            if i + 1 < ways.len() && !proxy.as_ref().is_some_and(|p| crate::proxy::is_for(p, url)) {
                continue;
            }
            match ask(agent, url, &mut moved) {
                Ok(bytes) if is_supported_image(&bytes) => return Ok(bytes),
                Ok(_) => (answered, last) = (true, NoIcon { why: "response was not a supported image".into(), has_none: true }),
                // ureq errors carry no URL (status code, io, timeout, host not found ...); scrub anyway.
                Err(e) => {
                    last = NoIcon { why: crate::diag::scrub_urls(&e.to_string()), has_none: matches!(e, ureq::Error::StatusCode(404 | 410)) };
                    let no_line = matches!(e, HostNotFound | ConnectionFailed | ConnectProxyFailed(_) | Tls(_) | Rustls(_));
                    answered = !no_line && !matches!(e, Io(_) | Timeout(_));
                }
            }
            // The same would come the other way.
            if answered {
                break;
            }
        }
        if !answered && !moved {
            silent.push(site);
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::db::Db;

    /// Answers every connection with `reply`, after a `CONNECT` too; gives its port and the first lines it got.
    fn answers(reply: &'static [u8]) -> (u16, Arc<Mutex<Vec<String>>>) {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let (port, asked) = (l.local_addr().unwrap().port(), Arc::new(Mutex::new(Vec::new())));
        let seen = asked.clone();
        std::thread::spawn(move || {
            for mut c in l.incoming().flatten() {
                let mut head = || {
                    let (mut b, mut one) = (Vec::new(), [0]);
                    while !b.ends_with(b"\r\n\r\n") && c.read(&mut one).is_ok_and(|n| n == 1) {
                        b.push(one[0]);
                    }
                    let line = String::from_utf8_lossy(&b).lines().next().unwrap_or_default().to_string();
                    seen.lock().push(line.clone());
                    line
                };
                if head().starts_with("CONNECT") {
                    c.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
                    let mut b = [0; 4096];
                    let _ = c.read(&mut b);
                }
                let _ = c.write_all(reply);
            }
        });
        (port, asked)
    }

    /// #446: icons of sites that only a proxy reaches.
    #[test]
    fn icons_come_through_the_proxy_or_without_it() {
        const ICON: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nConnection: close\r\n\r\n\x89PNG\r\n\x1a\n";
        const NONE: &[u8] = b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let proxy = |port: u16| ureq::Proxy::new(&format!("127.0.0.1:{port}")).ok();
        let png = Ok(b"\x89PNG\r\n\x1a\n".to_vec());

        // a name that does not exist here: the proxy finds it
        let (through, asked) = answers(ICON);
        let far = ["http://site.invalid/favicon.ico".to_string()];
        assert_eq!(fetch_icon(&far, &[proxy(through), None]), png);
        assert_eq!(asked.lock()[0], "CONNECT site.invalid:80 HTTP/1.1");
        assert!(!fetch_icon(&far, &[None]).unwrap_err().has_none);

        // switched on but not running
        let dead = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let (site, asked) = answers(ICON);
        let near = [format!("http://127.0.0.1:{site}/favicon.ico")];
        assert_eq!(fetch_icon(&near, &[proxy(dead), None]), png);
        assert_eq!(*asked.lock(), ["GET /favicon.ico HTTP/1.1"]);

        // an exception does not reach the proxy
        let (through, asked) = answers(NONE);
        let except = ureq::Proxy::builder(ureq::ProxyProtocol::Http).host("127.0.0.1").port(through).no_proxy("127.*").build().ok();
        assert_eq!(fetch_icon(&near, &[except, None]), png);
        assert!(asked.lock().is_empty());

        // what the site has answered through the proxy stands
        let (site, direct) = answers(ICON);
        let gone = [format!("http://127.0.0.1:{site}/favicon.ico")];
        assert!(fetch_icon(&gone, &[proxy(through), None]).unwrap_err().has_none);
        assert_eq!((asked.lock().len(), direct.lock().len()), (1, 0));

        // a site that says nothing is asked once, then the next one
        let (mute, asked) = answers(b"");
        let mute = |f: &str| format!("http://127.0.0.1:{mute}/{f}");
        assert_eq!(fetch_icon(&[mute("a.ico"), mute("b.ico"), near[0].clone()], &[None]), png);
        assert_eq!(*asked.lock(), ["GET /a.ico HTTP/1.1"]);

        // one that sends us to a place that is not there may still have another icon itself
        let (moved, asked) = answers(b"HTTP/1.1 302 Found\r\nLocation: http://cdn.invalid/i.png\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        let moved = |f: &str| format!("http://127.0.0.1:{moved}/{f}");
        assert!(!fetch_icon(&[moved("a.ico"), moved("b.ico")], &[None]).unwrap_err().has_none);
        assert!(asked.lock().contains(&"GET /b.ico HTTP/1.1".to_string()));
    }

    #[test]
    fn duckduckgo_is_asked_once_a_month_for_what_it_does_not_have() {
        const NONE: &[u8] = b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        const BUSY: &[u8] = b"HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let dir = tempfile::tempdir().unwrap();
        let (port, asked) = answers(NONE);
        let ask = |port: u16, host: &str| from_duckduckgo(&format!("http://127.0.0.1:{port}/ip3"), host, dir.path(), &[None]);
        assert!(ask(port, "a.com").is_err() && ask(port, "a.com").is_err());
        assert_eq!(*asked.lock(), ["GET /ip3/a.com.ico HTTP/1.1"]);
        assert!(ask(port, "b.com").is_err());
        assert_eq!(asked.lock().len(), 2);
        // last month's answer does not count
        std::fs::write(dir.path().join("a.com.none"), "200001").unwrap();
        assert!(ask(port, "a.com").is_err());
        assert_eq!(asked.lock().len(), 3);
        // no answer about the icon
        let (port, asked) = answers(BUSY);
        assert!(ask(port, "c.com").is_err() && ask(port, "c.com").is_err());
        assert_eq!(asked.lock().len(), 2);
    }

    #[test]
    fn names_of_the_local_network_stay_here() {
        let local = |ips: &[&str]| is_local(&ips.iter().map(|ip| ip.parse().unwrap()).collect::<Vec<_>>());
        for ips in [&["10.1.2.3"][..], &["172.16.0.1"], &["192.168.1.1", "fd00::1"], &["127.0.0.1"], &["0.0.0.0"], &["169.254.1.1"], &["100.100.1.1"], &["::1"], &["fd12::1"], &["fe80::1"], &["::ffff:10.0.0.1"], &["20.205.243.166", "::1"], &["20.205.243.166", "fe80::1"]] {
            assert!(local(ips), "{ips:?}");
        }
        for ips in [&["20.205.243.166"][..], &["198.18.0.7"], &["198.18.0.7", "fc00::7"], &["2606:4700::1111"], &["100.128.0.1"], &["172.32.0.1"], &[]] {
            assert!(!local(ips), "{ips:?}");
        }
        assert!(is_inside("localhost", &[None]));
        assert!(!is_inside("site.invalid", &[None]));
        let except = ureq::Proxy::builder(ureq::ProxyProtocol::Http).host("127.0.0.1").port(1).no_proxy("*.mycompany.com").build().ok();
        assert!(is_inside("git.mycompany.com", &[except, None]));
        let ips = |name: &str| -> Vec<std::net::IpAddr> {
            let ip = [("site.com", "20.205.243.166"), ("vpn.site.com", "10.1.2.3"), ("inside.net", "10.1.2.3")].into_iter().find(|x| x.0 == name);
            ip.map(|x| x.1.parse().unwrap()).into_iter().collect()
        };
        let told = |name: &str, except| told_as(name, name.split(':').next().unwrap(), except, &ips);
        let public = |name: &str| Name::Public(name.into());
        assert_eq!((told("site.com:8080", false), told("site.com", true)), (public("site.com:8080"), public("site.com")));
        assert_eq!((told("vpn.site.com", false), told("vpn.site.com", true)), (Name::Local, Name::Local), "it leads into the local network");
        // Not found: gone, or only there with the VPN.
        assert_eq!(told("git.team.site.com:81", false), public("site.com"), "the name of the host stays here");
        assert_eq!((told("gone.org", false), told("www.gone.com.cn", false)), (public("gone.org"), public("gone.com.cn")));
        assert_eq!((told("wiki.inside.net", false), told("nas.myhome", false), told("git.team.site.com", true)), (Name::Local, Name::Withheld, Name::Withheld));
        assert_eq!(name_for_others("admin:secret@nas.lan", &[]), Name::Local);
        let told = name_for_others("admin:secret@site.invalid.example.org:81", &[]);
        assert!(!format!("{told:?}").contains("secret"), "{told:?}");
    }

    #[test]
    fn parses_extension_message_and_records() {
        let db = Arc::new(Db::open_in_memory().unwrap());
        let shared = Shared::new(db.clone(), std::env::temp_dir(), Config::default());
        let ts = chrono::NaiveDate::from_ymd_opt(2026, 1, 5).unwrap().and_hms_opt(10, 0, 0).unwrap()
            .and_local_timezone(Local).unwrap().timestamp();
        handle_text(&shared, None, 1, &format!(r#"{{"Url":"https://github.com/x","Title":"X","Icon":"","Duration":42,"ActiveTime":{ts}}}"#));
        handle_text(&shared, None, 1, "ping");
        handle_text(&shared, None, 1, r#"{"Url":"chrome://settings","Title":"","Icon":"","Duration":5,"ActiveTime":0}"#);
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
        handle_text(&shared, None, 1, &msg(start, 60));
        for secs in [i64::MAX, i64::MIN, ABSURD_SECS + 1, -1, 0] {
            handle_text(&shared, None, 1, &msg(start, secs));
        }
        for at in [i64::MAX, i64::MIN, 8_210_266_876_799, 253_402_300_800] {
            handle_text(&shared, None, 1, &msg(at, 60));
        }
        let later = day + chrono::Duration::hours(1);
        shared.write_settled_pages(later, later);
        assert_eq!(db.web_totals(day.date(), day.date()).unwrap().0, 60);
        // A page that was open for four days, sent by an old extension: its last two days.
        let days = |a: u64, b: u64| db.web_totals(day.date() - chrono::Days::new(a), day.date() - chrono::Days::new(b)).unwrap().0;
        handle_text(&shared, None, 1, &msg(start - 4 * 86400, 4 * 86400));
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
        handle_text(&shared, None, 1, &msg(now_ts + 5, 60)); // starts after the pause -> dropped
        handle_text(&shared, None, 1, &msg(now_ts - 600, 30)); // read before the pause, flushed while paused -> kept
        // (the 30 s record may cross midnight only if the test runs at 00:00; count it on both days)
        let kept = db.web_totals(today, today).unwrap().0 + db.web_totals(today.pred_opt().unwrap(), today.pred_opt().unwrap()).unwrap().0;
        assert_eq!(kept, 30);
        shared.set_paused(false);
        // away 10:05 .. 10:20
        shared.update_web_gate(ts(10, 10).0, Some(ts(10, 5).0), None);
        shared.update_web_gate(ts(10, 20).0, None, None);
        handle_text(&shared, None, 1, &msg(ts(10, 0).1, 1200)); // 10:00 + 20 min -> cut to 5 min
        handle_text(&shared, None, 1, &msg(ts(10, 7).1, 60)); // inside -> dropped
        handle_text(&shared, None, 1, &msg(ts(10, 30).1, 60)); // after -> kept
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
            super::handle_text(&shared, b, 1, &msg);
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

    /// Only the name of the site goes to DuckDuckGo, and no name of a local network.
    #[test]
    fn duckduckgo_gets_the_bare_name_of_public_sites() {
        for (page, host) in [
            ("https://www.example.com/a/b?q=secret#x", Some("www.example.com")),
            ("https://Example.com:8443/", Some("example.com")),
            ("https://example.com./inbox", Some("example.com")),
            ("https://me.too:secret@example.com/inbox", Some("example.com")),
            ("https://example.com?q=secret", Some("example.com")),
            ("http://xn--fsqu00a.xn--0zwm56d/", Some("xn--fsqu00a.xn--0zwm56d")),
            ("http://127.0.0.1:8908/x", None),
            ("http://[2001:db8::1]:80/x", None),
            ("http://localhost:3000/x", None),
            ("http://app.localhost/x", None),
            ("http://wiki/x", None),
            ("https://git.CORP/x", None),
            ("http://nas.local/x", None),
            ("http://router.home.arpa/x", None),
            ("http://myproject.test/x", None),
            ("http://fritz.box/", None),
            ("http://nas.fritz.box/", None),
            ("chrome://settings", None),
        ] {
            assert_eq!(public_host(page).as_deref(), host, "{page}");
        }
    }

    #[test]
    #[ignore = "needs the network"]
    fn duckduckgo_has_icons() {
        let dir = tempfile::tempdir().unwrap();
        let ask = |host: &str| from_duckduckgo(DUCKDUCKGO, host, dir.path(), &[None]);
        assert!(ask("github.com").is_ok());
        assert!(ask("no-such-site.example").unwrap_err().contains("404"));
        assert!(dir.path().join("no-such-site.example.none").exists());
        assert!(!is_inside("github.com", &[None]));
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
            handle_text(&shared, None, 1, r#"{"Url":"https://mail.example.com/inbox/secret?id=1","Title":"Secret mail","Icon":"","Duration":30,"ActiveTime":4102444800}"#);
            handle_text(&shared, None, 1, r#"{"Url":"https://mail.example.com/inbox/secret?id=1","Title":"T","Icon":"","Duration":0,"ActiveTime":1}"#);
            handle_text(&shared, None, 1, r#"not json https://mail.example.com/inbox/secret"#);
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
            handle_text(&shared, None, 1, &format!(r#"{{"Url":"https://github.com/x","Title":"X","Icon":"","Duration":42,"ActiveTime":{at}}}"#));
            handle_text(&shared, None, 1, &format!(r#"{{"Url":"https://reddit.com/r/secret","Title":"secret","Icon":"","Duration":30,"ActiveTime":{at}}}"#));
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
