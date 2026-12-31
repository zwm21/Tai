//! The proxy set in Windows (设置 › 网络 › 代理), which ureq does not look at. Only a server that was typed in, no PAC
//! script.

/// The ways to go online, best first. One from the environment variables counts alone. The one set in Windows may be of
/// a program that does not run any more: then without it.
pub fn ways() -> Vec<Option<ureq::Proxy>> {
    let env = ureq::Proxy::try_from_env().filter(usable);
    match system() {
        Some(p) if env.is_none() => vec![Some(p), None],
        _ => vec![env],
    }
}

/// ureq is built without SOCKS: it would go around such a proxy of the environment, and panic with one that is given to it.
fn usable(p: &ureq::Proxy) -> bool {
    matches!(p.protocol(), ureq::ProxyProtocol::Http | ureq::ProxyProtocol::Https)
}

/// Whether the browser would ask `proxy` for this address: no exception, and no name of the local network.
pub fn is_for(proxy: &ureq::Proxy, url: &str) -> bool {
    let Ok(uri) = url.parse::<ureq::http::Uri>() else { return false };
    !proxy.is_no_proxy(&uri) && uri.host().is_some_and(|h| h.contains('.'))
}

/// None when none is switched on.
#[cfg(windows)]
fn system() -> Option<ureq::Proxy> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    let on = crate::autostart::reg_value(HKEY_CURRENT_USER, KEY, "ProxyEnable", RRF_RT_REG_DWORD).ok()??;
    if on.iter().all(|b| *b == 0) {
        return None;
    }
    let server = crate::autostart::user_text(KEY, "ProxyServer")?;
    with_exceptions(pick(&server)?, &crate::autostart::user_text(KEY, "ProxyOverride").unwrap_or_default())
}

#[cfg(target_os = "macos")]
fn system() -> Option<ureq::Proxy> {
    let (server, except) = crate::macos::system_proxy()?;
    with_exceptions(pick(&server)?, &except)
}

#[cfg(not(any(windows, target_os = "macos")))]
fn system() -> Option<ureq::Proxy> {
    None
}

/// `except` as Windows writes it: `*.corp.example;10.*;<local>`. This PC itself never goes through a proxy.
#[cfg_attr(not(windows), allow(dead_code))]
fn with_exceptions(server: &str, except: &str) -> Option<ureq::Proxy> {
    let p = ureq::Proxy::new(server).ok().filter(usable)?;
    let mut b = ureq::Proxy::builder(p.protocol()).host(p.host()).port(p.port());
    if let Some(name) = p.username() {
        b = b.username(name);
    }
    if let Some(word) = p.password() {
        b = b.password(word);
    }
    let own = ["localhost", "127.*", "[::1]"];
    let listed = except.split(';').map(str::trim).filter(|e| !e.is_empty() && !e.starts_with('<'));
    listed.chain(own).fold(b, |b, e| b.no_proxy(e)).build().ok()
}

/// The one for https in `host:port` or `http=host:port;https=host:port`. That of http does too: it is asked to CONNECT.
#[cfg_attr(not(windows), allow(dead_code))]
fn pick(server: &str) -> Option<&str> {
    let some = |s: &&str| !s.is_empty();
    if !server.contains('=') {
        return server.split(';').map(str::trim).find(some);
    }
    let of = |name: &str| {
        let mut all = server.split(';').filter_map(|p| p.split_once('='));
        all.find(|(n, _)| n.trim().eq_ignore_ascii_case(name)).map(|(_, v)| v.trim()).filter(some)
    };
    of("https").or_else(|| of("http"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_ways_to_write_it() {
        for (server, want) in [
            ("127.0.0.1:7890", Some("127.0.0.1:7890")),
            (" http://127.0.0.1:7890 ", Some("http://127.0.0.1:7890")),
            ("http=127.0.0.1:10809;https=127.0.0.1:10810;socks=127.0.0.1:10808", Some("127.0.0.1:10810")),
            ("HTTP=proxy:80", Some("proxy:80")),
            ("ftp=a:1; https = b:2", Some("b:2")),
            ("socks=127.0.0.1:10808", None),
            ("https=", None),
            ("", None),
        ] {
            assert_eq!(pick(server), want, "{server}");
        }
        for ok in ["127.0.0.1:7890", "http://127.0.0.1:7890", "localhost:7890"] {
            let p = ureq::Proxy::new(ok).unwrap();
            assert_eq!((p.protocol(), p.port()), (ureq::ProxyProtocol::Http, 7890), "{ok}");
        }
    }

    #[test]
    fn exceptions_go_without_the_proxy() {
        let p = with_exceptions("http://me:secret@127.0.0.1:7890", "*.corp.example; 10.*;wiki.example;<local>;").unwrap();
        assert_eq!((p.host(), p.port(), p.username(), p.password()), ("127.0.0.1", 7890, Some("me"), Some("secret")));
        for (url, want) in [
            ("https://github.com/favicon.ico", true),
            ("http://corp.example.org/a.png", true),
            ("https://git.corp.example/favicon.ico", false),
            ("http://10.1.2.3:8080/favicon.ico", false),
            ("https://Wiki.example/favicon.ico", false),
            ("http://localhost:5173/favicon.ico", false),
            ("http://127.0.0.1:5173/favicon.ico", false),
            ("http://[::1]:5173/favicon.ico", false),
            ("http://intranet/favicon.ico", false),
            ("no address", false),
        ] {
            assert_eq!(is_for(&p, url), want, "{url}");
        }
        assert!(is_for(&with_exceptions("127.0.0.1:7890", "").unwrap(), "https://github.com/"));
        for socks in ["socks5://127.0.0.1:1080", "socks://127.0.0.1:1080", pick("https=socks5h://127.0.0.1:1080").unwrap(), ""] {
            assert!(with_exceptions(socks, "").is_none(), "{socks}");
        }
    }
}
