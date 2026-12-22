//! URL helpers ported from the C# `UrlHelper`.

use std::collections::HashMap;
use std::sync::OnceLock;

use regex::Regex;

fn scheme_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"^((https|http|ftp|rtsp|mms)?://)").expect("regex"))
}

fn known_names() -> &'static HashMap<&'static str, &'static str> {
    static M: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    M.get_or_init(|| {
        HashMap::from([
            ("www.google.com", "Google"),
            ("github.com", "Github"),
            ("translate.google.com", "Google 翻译"),
            ("v2ex.com", "V2EX"),
            ("www.bilibili.com", "哔哩哔哩"),
        ])
    })
}

/// Host part of a URL without scheme or path, e.g. `https://a.b.com/x` -> `a.b.com`.
pub fn domain(url: &str) -> String {
    let rest = scheme_re().replace(url, "");
    rest.split('/').next().unwrap_or_default().to_string()
}

/// IP literal (v4, or bracketed v6) or `localhost`, with or without a port: such hosts have no name to derive.
pub fn is_address_host(domain: &str) -> bool {
    let d = domain.trim().to_ascii_lowercase();
    if d.starts_with('[') {
        return true;
    }
    let host = d.rsplit_once(':').filter(|(_, p)| p.bytes().all(|b| b.is_ascii_digit())).map_or(d.as_str(), |(h, _)| h);
    host == "localhost" || host.ends_with(".localhost") || host.parse::<std::net::Ipv4Addr>().is_ok()
}

/// Human-friendly site name, e.g. `www.github.com` -> `Github`, `docs.rs` -> `Docs`.
/// IP and `localhost` hosts keep the host with its port (`127.0.0.1:5173`), not "0 127" (issue #220).
pub fn site_name(url: &str) -> String {
    let d = domain(url);
    if let Some(n) = known_names().get(d.as_str()) {
        return (*n).to_string();
    }
    if is_address_host(&d) {
        return d;
    }
    let parts: Vec<&str> = d.split('.').collect();
    match parts.len() {
        2 => upper_first(parts[0]),
        n if n >= 3 => {
            if parts[0] == "www" {
                upper_first(parts[1])
            } else {
                format!("{} {}", upper_first(parts[1]), upper_first(parts[0]))
            }
        }
        _ => upper_first(&d),
    }
}

fn upper_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// True when the URL points at a site root (`https://a.com` or `https://a.com/`).
pub fn is_index_url(url: &str) -> bool {
    let rest = url.trim_start_matches("http://").trim_start_matches("https://");
    !rest.contains('/') || rest.ends_with('/')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domains_and_names() {
        assert_eq!(domain("https://www.github.com/a/b?c"), "www.github.com");
        assert_eq!(domain("github.com"), "github.com");
        assert_eq!(site_name("https://github.com/x"), "Github");
        assert_eq!(site_name("https://www.example.com"), "Example");
        assert_eq!(site_name("https://docs.example.com"), "Example Docs");
        assert_eq!(site_name("https://www.bilibili.com/video"), "哔哩哔哩");
        // #220: addresses keep the host and port
        assert_eq!(site_name("http://127.0.0.1:5173/x"), "127.0.0.1:5173");
        assert_eq!(site_name("http://124.221.7.201:8888/"), "124.221.7.201:8888");
        assert_eq!(site_name("http://202.115.174.6/a"), "202.115.174.6");
        assert_eq!(site_name("http://localhost:6374/"), "localhost:6374");
        assert_eq!(site_name("http://localhost/"), "localhost");
        assert_eq!(site_name("http://[::1]:8080/"), "[::1]:8080");
        assert_eq!(site_name("https://example.com:8443/"), "Example", "named hosts are unchanged");
        assert!(!is_address_host("1.2.3.com"));
        assert!(is_index_url("https://a.com/"));
        assert!(!is_index_url("https://a.com/x"));
    }
}
