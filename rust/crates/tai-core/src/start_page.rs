//! What a website says about itself: title and description of its start page, for 让 AI 判断 (`ai_run.rs`). Asked for is
//! only the start page, without cookies, and only of websites whose name may be told to others.

use std::io::Read;
use std::sync::OnceLock;
use std::time::Duration;

use regex::Regex;
use ureq::config::Config;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};

use crate::decide::{test_api, WHAT};
use crate::webserver::{is_local, name_for_others, Name};

/// So much of a page is read: its head is at the beginning.
const HEAD: u64 = 256 << 10;
const HOPS: usize = 5;

pub(crate) struct Pages {
    ways: Vec<Option<ureq::Proxy>>,
    agents: Vec<ureq::Agent>,
}

/// Only addresses outside: a website can have one of the local network as well, or have another one when it is looked up
/// once more.
#[derive(Debug)]
struct Outside {
    /// A test server is on this PC.
    test: bool,
}

impl Resolver for Outside {
    fn resolve(&self, uri: &ureq::http::Uri, config: &Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let all = DefaultResolver::default().resolve(uri, config, timeout)?;
        // The proxy itself can be on this PC.
        if self.test || config.proxy().is_some_and(|p| Some(p.host()) == uri.host()) {
            return Ok(all);
        }
        let mut out = self.empty();
        all.iter().filter(|a| !is_local(&[a.ip()])).for_each(|a| out.push(*a));
        if out.is_empty() { Err(ureq::Error::HostNotFound) } else { Ok(out) }
    }
}

impl Pages {
    pub(crate) fn new() -> Self {
        Self::by(crate::proxy::ways(), test_api().is_some())
    }

    fn by(ways: Vec<Option<ureq::Proxy>>, test: bool) -> Self {
        let agent = |way: &Option<ureq::Proxy>| {
            let b = ureq::Agent::config_builder()
                .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36 Edg/126.0")
                .timeout_connect(Some(Duration::from_secs(5)))
                .timeout_global(Some(Duration::from_secs(10)))
                .http_status_as_error(false)
                .max_redirects(0)
                .proxy(way.clone());
            ureq::Agent::with_parts(b.build(), DefaultConnector::default(), Outside { test })
        };
        Pages { agents: ways.iter().map(agent).collect(), ways }
    }

    /// None = it cannot be opened, or says nothing.
    pub(crate) fn about(&self, host: &str) -> Option<String> {
        if let Some(test) = test_api() {
            return self.read(&format!("{test}/page/{host}"), &|_| true).ok()?;
        }
        let may = |url: &str| {
            let Some((_, to)) = origin(url) else { return false };
            let usual = matches!(to.rsplit_once(':'), None | Some((_, "80" | "443")));
            (usual || to == host) && matches!(name_for_others(to, &self.ways), Name::Public(_))
        };
        self.read(&format!("https://{host}/"), &may).or_else(|_| self.read(&format!("http://{host}/"), &may)).ok()?
    }

    /// `may`: whether an address can be opened. A website can send us on into the local network. Err = there is no website at
    /// this address, but there can be one without https.
    fn read(&self, url: &str, may: &dyn Fn(&str) -> bool) -> Result<Option<String>, ()> {
        for agent in &self.agents {
            match page(agent, url, may) {
                // It takes long, and the same would come the other way.
                Err(ureq::Error::Timeout(_)) => return Ok(None),
                Err(_) => {}
                Ok(p) => return Ok(p),
            }
        }
        Err(())
    }
}

fn page(agent: &ureq::Agent, url: &str, may: &dyn Fn(&str) -> bool) -> Result<Option<String>, ureq::Error> {
    let mut url = url.to_string();
    for _ in 0..HOPS {
        if !may(&url) {
            return Ok(None);
        }
        let r = agent.get(&url).header("Accept", "text/html,*/*;q=0.5").header("Accept-Language", "zh-CN,zh;q=0.9,en;q=0.8").call()?;
        if r.status().is_redirection() {
            let to = r.headers().get("location").and_then(|l| join(&url, l.to_str().ok()?));
            let Some(to) = to else { return Ok(None) };
            url = to;
            continue;
        }
        let ok = r.status().is_success();
        let body = r.into_body();
        if !ok || body.mime_type().is_some_and(|m| !m.contains("html")) {
            return Ok(None);
        }
        let charset = body.charset().map(str::to_string);
        let mut bytes = Vec::new();
        // What there is of a page that breaks off is enough.
        let _ = body.into_with_config().limit(HEAD * 4).reader().take(HEAD).read_to_end(&mut bytes);
        return Ok(says(&text(&bytes, charset.as_deref())));
    }
    Ok(None)
}

/// `https://a.b/c` -> (`https:`, `a.b`).
fn origin(url: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = url.split_once("//")?;
    let host = rest.split(['/', '?', '#']).next()?;
    (matches!(scheme, "https:" | "http:") && !host.is_empty() && !host.contains('@')).then_some((scheme, host))
}

/// Where a redirect leads to.
fn join(from: &str, to: &str) -> Option<String> {
    let (scheme, host) = origin(from)?;
    let to = to.trim();
    if to.starts_with("//") {
        return Some(format!("{scheme}{to}"));
    }
    // An address can also be in the query: `/login?next=https://…`.
    if to.split_once("://").is_some_and(|x| x.0.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b))) {
        return origin(to).map(|_| to.to_string());
    }
    Some(format!("{scheme}//{host}/{}", to.trim_start_matches('/')))
}

/// The bytes as text. Pages in UTF-8 are recognized, whatever they say; the others say what they are.
fn text(bytes: &[u8], charset: Option<&str>) -> String {
    let broken = std::str::from_utf8(bytes).is_err_and(|e| e.valid_up_to() + 4 < bytes.len());
    if broken {
        let start = String::from_utf8_lossy(&bytes[..bytes.len().min(2048)]).to_lowercase();
        let own = start.split_once("charset=").map(|x| x.1.trim_start_matches(['"', '\'']).split(|c: char| !c.is_ascii_alphanumeric() && !"-_".contains(c)).next().unwrap_or_default().to_string());
        let page = match charset.map(str::to_lowercase).or(own).unwrap_or_default().as_str() {
            "gb2312" | "gbk" | "gb18030" => 54936,
            "big5" => 950,
            "shift_jis" | "shift-jis" | "sjis" => 932,
            "euc-jp" => 20932,
            "euc-kr" | "ks_c_5601-1987" => 949,
            "windows-1251" => 1251,
            "iso-8859-1" | "windows-1252" => 1252,
            _ => 0,
        };
        #[cfg(windows)]
        if page != 0 {
            return crate::win::decode(page, bytes);
        }
        let _ = page;
    }
    String::from_utf8_lossy(bytes).into_owned()
}

/// What pages are called that say nothing about the website: the beginning, and the whole name.
const NO_PAGE: [&str; 26] = [
    "just a moment", "attention required", "access denied", "forbidden", "not found", "error", "bad gateway", "service unavailable", "loading", "redirecting", "please wait",
    "verify", "captcha", "are you a robot", "robot check", "security check", "welcome to nginx", "index of", "iis windows", "apache2", "请稍候", "安全验证", "人机验证", "验证码", "出错",
    "页面不存在",
];
const NO_NAME: [&str; 12] = ["home", "index", "login", "log in", "sign in", "document", "untitled", "default page", "登录", "首页", "主页", "用户登录"];

/// Title and description out of the head of a page.
fn says(html: &str) -> Option<String> {
    static R: OnceLock<[Regex; 3]> = OnceLock::new();
    let [title, meta, attr] = R.get_or_init(|| {
        [r"(?is)<title[^>]*>(.*?)</title>", r"(?is)<meta\s[^>]*>", r#"(?is)\b(name|property|content)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+))"#].map(|r| Regex::new(r).expect("regex"))
    });
    let clean = |s: &str| plain(s).split_whitespace().collect::<Vec<_>>().join(" ");
    let mut found: Vec<(String, String)> = Vec::new();
    for tag in meta.find_iter(html) {
        let (mut name, mut content) = (String::new(), String::new());
        for a in attr.captures_iter(tag.as_str()) {
            let value = a.get(2).or(a.get(3)).or(a.get(4)).map_or("", |m| m.as_str());
            if a[1].eq_ignore_ascii_case("content") { content = clean(value) } else { name = value.to_lowercase() }
        }
        found.push((name, content));
    }
    let of = |names: &[&str]| names.iter().find_map(|n| found.iter().find(|f| f.0 == *n && !f.1.is_empty())).map(|f| f.1.clone());
    let title = title.captures(html).map(|c| clean(&c[1])).filter(|t| !t.is_empty()).or_else(|| of(&["og:title", "og:site_name"]));
    let about = of(&["description", "og:description"]);
    let title = title.filter(|t| {
        // 404 Not Found, 403 - Forbidden
        let l = t.to_lowercase();
        let l = l.trim_start_matches(|c: char| c.is_ascii_digit() || " -|:".contains(c));
        !NO_NAME.contains(&l) && !NO_PAGE.iter().any(|x| l.starts_with(x)) && !l.contains("domain is for sale") && !l.ends_with("is for sale")
    });
    let all: String = [title, about].into_iter().flatten().collect::<Vec<_>>().join(" — ").chars().take(WHAT).collect();
    (all.chars().count() > 3).then_some(all)
}

/// Without the entities of HTML.
fn plain(s: &str) -> String {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| Regex::new(r"&(#x[0-9a-fA-F]{1,6}|#[0-9]{1,7}|[a-z]{2,6});").expect("regex"));
    r.replace_all(s, |c: &regex::Captures| {
        let code = |n: u32| char::from_u32(n).map(String::from);
        let named = match &c[1] {
            "amp" => Some("&".into()),
            "lt" => Some("<".into()),
            "gt" => Some(">".into()),
            "quot" => Some("\"".into()),
            "apos" => Some("'".into()),
            "nbsp" => Some(" ".into()),
            x if x.starts_with("#x") => u32::from_str_radix(&x[2..], 16).ok().and_then(code),
            x if x.starts_with('#') => x[1..].parse().ok().and_then(code),
            _ => None,
        };
        named.unwrap_or_else(|| c[0].to_string())
    })
    .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_page_says() {
        let page = |head: &str| says(&format!("<!doctype html><html><head>{head}</head><body><p>hello</p></body></html>"));
        assert_eq!(page("<title>\n Lab &amp; Co&#39;s </title><META content='Measures things' name=description>").as_deref(), Some("Lab & Co's — Measures things"));
        assert_eq!(page(r#"<meta property="og:title" content="Lab"><meta property="og:description" content="Samples &quot;and&quot; more">"#).as_deref(), Some("Lab — Samples \"and\" more"));
        for none in ["", "<title></title>", "<title>Just a moment...</title>", "<title>403 Forbidden</title>", "<title>登录</title>", "<title>Home</title>", "<title>example.com is for sale</title>"] {
            assert_eq!(page(none), None, "{none}");
        }
        assert_eq!((page("<title>Login - Time sheets</title>").as_deref(), page("<title>12306</title>").as_deref()), (Some("Login - Time sheets"), Some("12306")));
        assert_eq!(page("<title>登录</title><meta name='description' content='企业的考勤系统'>").as_deref(), Some("企业的考勤系统"));
        assert_eq!(page("<title>Home improvement and garden ideas for everybody</title>").as_deref(), Some("Home improvement and garden ideas for everybody"));
        assert_eq!(page(&format!("<title>{}</title>", "长".repeat(900))).unwrap().chars().count(), WHAT);
    }

    #[test]
    fn where_it_leads() {
        assert_eq!(join("https://a.com/", "https://b.com/x").as_deref(), Some("https://b.com/x"));
        assert_eq!(join("https://a.com/", "//b.com/x").as_deref(), Some("https://b.com/x"));
        assert_eq!(join("http://a.com:81/q", "/zh/").as_deref(), Some("http://a.com:81/zh/"));
        assert_eq!(join("https://a.com/", "zh/").as_deref(), Some("https://a.com/zh/"));
        assert_eq!((join("https://a.com/", "file://c/x"), origin("https://me@a.com/")), (None, None));
        assert_eq!(join("https://a.com/", "/login?next=https://a.com/").as_deref(), Some("https://a.com/login?next=https://a.com/"));
    }

    #[cfg(windows)]
    #[test]
    fn pages_in_other_code_pages() {
        let gb = b"<meta charset=\"gb2312\"><title>\xd6\xd0\xb9\xfa\xbc\xc6\xc1\xbf</title>    ";
        assert_eq!(says(&text(gb, None)).as_deref(), Some("中国计量"));
        assert_eq!(says(&text(&gb[23..], Some("GBK"))).as_deref(), Some("中国计量"));
        assert_eq!(text("计量".as_bytes(), Some("gbk")), "计量", "it says something wrong");
    }

    /// Answers every request by its path.
    fn site(answer: fn(&str) -> (&'static str, String)) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            use std::io::Write;
            for mut c in l.incoming().flatten() {
                let (mut head, mut one) = (Vec::new(), [0]);
                while !head.ends_with(b"\r\n\r\n") && c.read(&mut one).is_ok_and(|n| n == 1) {
                    head.push(one[0]);
                }
                let head = String::from_utf8_lossy(&head).to_string();
                let (start, body) = answer(head.split(' ').nth(1).unwrap_or_default());
                let _ = write!(c, "HTTP/1.1 {start}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        at
    }

    #[test]
    fn a_page_is_read() {
        let at = site(|path| match path {
            "/" => ("302 Found\r\nLocation: /zh/", String::new()),
            "/zh/" => ("200 OK\r\nContent-Type: text/html", format!("<title>Lab tools</title>{}", " ".repeat(600_000))),
            "/inside" => ("302 Found\r\nLocation: http://192.168.1.1/", String::new()),
            "/round" => ("302 Found\r\nLocation: /round", String::new()),
            "/file" => ("200 OK\r\nContent-Type: application/zip", "<title>Lab tools</title>".into()),
            _ => ("403 Forbidden\r\nContent-Type: text/html", "<title>Lab tools</title>".into()),
        });
        let p = Pages::by(vec![None], true);
        let may = |url: &str| !url.contains("192.168.");
        let read = |path: &str| p.read(&format!("{at}{path}"), &may);
        assert_eq!(read("/"), Ok(Some("Lab tools".into())));
        for path in ["/inside", "/round", "/file", "/no"] {
            assert_eq!(read(path), Ok(None), "{path}");
        }
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        assert_eq!(p.read(&format!("http://{free}/"), &may), Err(()), "nobody is there");
        assert_eq!((p.about("192.168.1.1"), p.about("nas.lan")), (None, None));
        assert_eq!(Pages::by(vec![None], false).read(&at, &may), Err(()), "an address of this PC, whatever its name was before");
    }
}
