//! What the address of a service tells: which server it is, whether that is on this network, and
//! where the calls to it go.

use std::net::IpAddr;

use reqwest::Url;

/// The path of a chat request, under the address of a service.
pub(crate) const CHAT: &str = "chat/completions";

/// Scheme, host and port: the server that connections are kept for and a key belongs to. None
/// for what is not a web address.
pub fn origin(address: &str) -> Option<String> {
    parse(address).map(|url| url.origin().ascii_serialization())
}

/// HTTPS, or plain HTTP to this computer or the local network, where users run their own models.
pub(crate) fn is_allowed(address: &str) -> bool {
    parse(address).is_some_and(|url| url.scheme() == "https") || is_on_this_network(address)
}

/// The address is this computer or the local network: text sent there stays with the user.
/// `isOnThisNetwork` in ui/main/state/online.ts goes by the same rule.
pub fn is_on_this_network(address: &str) -> bool {
    let Some(url) = parse(address) else { return false };
    let host = url.host_str().unwrap_or_default();
    match host.trim_start_matches('[').trim_end_matches(']').parse::<IpAddr>() {
        // 0.0.0.0 and [::] are how a server on this computer prints its own address.
        // 100.64.0.0/10 is where Tailscale puts the user's machines; the internet has none there.
        Ok(IpAddr::V4(ip)) => {
            ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || ip.is_unspecified()
                || matches!(ip.octets(), [100, 64..=127, ..])
        }
        Ok(IpAddr::V6(ip)) => {
            ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local() || ip.is_unspecified()
        }
        // A name without a dot, such as localhost or gpu-box, means something only on this
        // network: no site on the internet has one. Whoever runs the network decides which
        // machine answers to it, as with a .local name or a private address.
        Err(_) => !host.contains('.') || host.ends_with(".local"),
    }
}

/// Where the call `path`, such as "models", goes for the service at `base_url`. Some enter the
/// full address of the chat call instead: then the service is what that is under.
pub(crate) fn call(base_url: &str, path: &str) -> Option<Url> {
    let mut url = parse(base_url)?;
    let entered = url.path().trim_end_matches('/');
    let base = entered.strip_suffix(CHAT).unwrap_or(entered).trim_end_matches('/');
    let path = format!("{base}/{path}");
    // what follows a "?" stays: Azure wants its version there
    url.set_path(&path);
    url.set_fragment(None);
    Some(url)
}

fn parse(address: &str) -> Option<Url> {
    Url::parse(address.trim()).ok().filter(|url| matches!(url.scheme(), "http" | "https"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_keeps_scheme_host_and_port() {
        assert_eq!(origin("https://api.openai.com/v1/audio/transcriptions").as_deref(), Some("https://api.openai.com"));
        assert_eq!(origin(" http://localhost:11434/v1 ").as_deref(), Some("http://localhost:11434"));
        assert_eq!(origin("https://me:secret@Example.com:443/v1?key=1").as_deref(), Some("https://example.com"));
        assert_eq!(origin("not a url"), None);
        assert_eq!(origin("file:///etc/hosts"), None);
        assert_eq!(origin(""), None);
    }

    #[test]
    fn this_computer_and_the_local_network_are_not_online() {
        for local in [
            "http://localhost:11434/v1",
            "http://127.0.0.1:1234",
            "http://0.0.0.0:11434",
            "http://[::1]:8080",
            "http://[::]:8080",
            "http://10.0.0.5/v1",
            "http://172.31.0.1/v1",
            "http://192.168.1.20:8000/v1",
            "http://169.254.7.7/v1",
            "http://100.64.0.1/v1",
            "http://100.127.255.1/v1",
            "http://[fd12::1]/v1",
            "http://[fe80::1]/v1",
            "http://gpu-box.local:1234/v1",
            "http://gpu-box:11434",
        ] {
            assert!(is_on_this_network(local) && is_allowed(local), "{local}");
        }
        for online in [
            "http://example.com/v1",
            "http://8.8.8.8/v1",
            "http://0.0.0.1/v1",
            "http://100.63.0.1/v1",
            "http://100.128.0.1/v1",
            "http://172.32.0.1/v1",
            "http://[2001:db8::1]/v1",
            "http://localhost.example.com/v1",
            "http://gpu-box./v1",
            "ftp://localhost/v1",
            "localhost:11434",
            "",
        ] {
            assert!(!is_on_this_network(online) && !is_allowed(online), "{online}");
        }
        assert!(is_allowed("https://example.com/v1"));
    }

    #[test]
    fn calls_are_built_from_any_form_of_base_url() {
        let call = |base_url, path| super::call(base_url, path).unwrap().to_string();
        assert_eq!(call("https://example.com/v1/", CHAT), "https://example.com/v1/chat/completions");
        assert_eq!(call("https://example.com/v1/chat/completions", CHAT), "https://example.com/v1/chat/completions");
        assert_eq!(call("https://example.com/v1/chat/completions/", "models"), "https://example.com/v1/models");
        assert_eq!(call("https://api.deepseek.com", "models"), "https://api.deepseek.com/models");
        assert_eq!(
            call("https://example.com/v1?api-version=2#top", CHAT),
            "https://example.com/v1/chat/completions?api-version=2",
            "the path goes before the query"
        );
    }
}
