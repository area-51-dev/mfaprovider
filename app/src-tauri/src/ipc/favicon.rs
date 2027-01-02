//! The opt-in favicon fetch (ADR-0057): one guarded request per press, desktop only.
//!
//! The website is text the entry carries, so every hop is checked: the scheme is http or
//! https with no login details in it, DNS is resolved here, only public addresses are
//! pinned into the client (a later re-resolution cannot move the request), redirects are
//! followed by hand with the same checks, and the answer must be a small image. The bytes
//! then go through the same pipeline an upload does, so what lands in the vault is a PNG
//! of at most 64×64 pixels either way.
//!
//! Phones carry no `INTERNET` permission, so the request does not compile there at all;
//! they receive icons through sync instead.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};

#[cfg(desktop)]
use std::net::SocketAddr;
#[cfg(desktop)]
use std::time::Duration;
#[cfg(desktop)]
use url::Url;

use crate::ipc::error::IpcError;

/// Fetches the website's favicon and returns the prepared PNG.
pub async fn fetch_icon(website: &str) -> Result<Vec<u8>, IpcError> {
    #[cfg(desktop)]
    {
        desktop_fetch(website).await
    }
    #[cfg(not(desktop))]
    {
        let _ = website;
        Err(IpcError::invalid_input(
            "icon fetching needs a desktop build",
        ))
    }
}

#[cfg(desktop)]
const MAX_REDIRECTS: usize = 3;
#[cfg(desktop)]
/// The most a fetched icon may be; the vault's own cap is smaller still.
const MAX_FETCH_BYTES: usize = 1024 * 1024;
#[cfg(desktop)]
const TOTAL_TIMEOUT: Duration = Duration::from_secs(20);
#[cfg(desktop)]
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
#[cfg(desktop)]
/// Names the app to the sites it asks; never a browser signature.
const USER_AGENT: &str = concat!("mfa-provider/", env!("CARGO_PKG_VERSION"));

#[cfg(desktop)]
async fn desktop_fetch(website: &str) -> Result<Vec<u8>, IpcError> {
    let mut url = parse_website(website)?;
    for _ in 0..=MAX_REDIRECTS {
        let mut response = get_pinned(&url).await?;
        if response.status().is_redirection() {
            url = next_url(&url, &mut response)?;
            continue;
        }
        check_is_image(&response)?;
        let bytes = read_capped(&mut response).await?;
        return Ok(mfa_formats::icon::prepare_icon(&bytes)?);
    }
    Err(IpcError::invalid_input("the site kept redirecting"))
}

/// The entry's website as a requestable address: http or https, with no login details in it.
#[cfg(desktop)]
fn parse_website(text: &str) -> Result<Url, IpcError> {
    let url =
        Url::parse(text).map_err(|_| IpcError::invalid_input("the website is not an address"))?;
    check_address(&url)?;
    Ok(url)
}

/// One address the app may ask: http or https, host present, no login details in it.
#[cfg(desktop)]
fn check_address(url: &Url) -> Result<(), IpcError> {
    match url.scheme() {
        "http" | "https" => {}
        _ => {
            return Err(IpcError::invalid_input(
                "the website is not an http or https address",
            ));
        }
    }
    if url.host_str().is_none() {
        return Err(IpcError::invalid_input("the website has no host"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(IpcError::invalid_input("the website carries login details"));
    }
    Ok(())
}

/// The address a redirect points at, checked like the first one.
#[cfg(desktop)]
fn next_url(from: &Url, response: &mut reqwest::Response) -> Result<Url, IpcError> {
    let location = response
        .headers()
        .get(reqwest::header::LOCATION)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| IpcError::invalid_input("the redirect has no address"))?;
    let next = from
        .join(location)
        .map_err(|_| IpcError::invalid_input("the redirect has no address"))?;
    check_address(&next)?;
    Ok(next)
}

/// A client that goes to `addrs` for `host` and nowhere else: no proxy, which would resolve the
/// name itself, and no redirect.
#[cfg(desktop)]
fn pinned_client(host: &str, addrs: &[std::net::SocketAddr]) -> Result<reqwest::Client, IpcError> {
    reqwest::Client::builder()
        .resolve_to_addrs(host, addrs)
        .no_proxy()
        .timeout(TOTAL_TIMEOUT)
        .connect_timeout(CONNECT_TIMEOUT)
        .user_agent(USER_AGENT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| IpcError::invalid_input("the request could not be made"))
}

/// Resolves the host here, keeps only the public answers and pins them into the client, so
/// the request cannot be pointed anywhere else later. Proxies are turned off, since a proxy
/// would resolve the name itself and the pinning would not hold.
#[cfg(desktop)]
async fn get_pinned(url: &Url) -> Result<reqwest::Response, IpcError> {
    let host = url
        .host_str()
        .ok_or_else(|| IpcError::invalid_input("the website has no host"))?;
    let port = url
        .port_or_known_default()
        .ok_or_else(|| IpcError::invalid_input("the website has no port"))?;
    let addrs = resolve_public(host, port).await?;
    let client = pinned_client(host, &addrs)?;
    client
        .get(url.clone())
        .send()
        .await
        .map_err(|_| IpcError::invalid_input("the website could not be reached"))
}

/// The standard resolver's answers for the host, kept only where they are public addresses.
/// The lookup blocks, so it runs off the async thread.
#[cfg(desktop)]
async fn resolve_public(host: &str, port: u16) -> Result<Vec<SocketAddr>, IpcError> {
    let host = host.to_owned();
    let looked_up = tokio::task::spawn_blocking(move || (host.as_str(), port).to_socket_addrs())
        .await
        .map_err(|_| IpcError::invalid_input("the website could not be reached"))?
        .map_err(|_| IpcError::invalid_input("the website could not be reached"))?;
    let public: Vec<SocketAddr> = looked_up
        .into_iter()
        .filter(|addr| is_public(addr.ip()))
        .collect();
    if public.is_empty() {
        return Err(IpcError::invalid_input(
            "the website is not at a public address",
        ));
    }
    Ok(public)
}

/// True for an address the app is willing to ask: not loopback, link-local, private,
/// multicast, unspecified, documentation, NAT64, or an IPv4-mapped stand-in for one.
fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => is_public_v6(v6),
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    if ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_broadcast()
        || ip.is_unspecified()
        || ip.is_documentation()
    {
        return false;
    }
    let octets = ip.octets();
    // 0.0.0.0/8 "this network", and 192.0.0.0/24 with 192.0.0.0/29 IETF transfers.
    if octets[0] == 0 || (octets[0] == 192 && octets[1] == 0) {
        return false;
    }
    // 100.64.0.0/10 carrier-grade NAT, shared address space.
    if octets[0] == 100 && octets[1] & 0xc0 == 0x40 {
        return false;
    }
    // 192.88.99.0/24 the deprecated 6to4 relay anycast, and 240.0.0.0/4 reserved.
    if (octets[0] == 192 && octets[1] == 88 && octets[2] == 99) || octets[0] & 0xf0 == 0xf0 {
        return false;
    }
    // 198.18.0.0/15 network benchmarking.
    octets[0] != 198 || !(18..=19).contains(&octets[1])
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    if ip.is_loopback() || ip.is_multicast() || ip.is_unspecified() {
        return false;
    }
    let segments = ip.segments();
    // fe80::/10 link-local and fc00::/7 unique-local.
    if segments[0] & 0xffc0 == 0xfe80 || segments[0] & 0xfe00 == 0xfc00 {
        return false;
    }
    // 2001:db8::/32 documentation.
    if segments[0] == 0x2001 && segments[1] == 0x0db8 {
        return false;
    }
    // 64:ff9b::/96 NAT64 and 64:ff9b:1::/48 local-use carry an IPv4 address inside.
    if segments[0] == 0x0064 && segments[1] == 0xff9b {
        return false;
    }
    // ::ffff:0:0/96 IPv4-mapped: judged as the IPv4 address inside.
    if segments[..5].iter().all(|&segment| segment == 0) && segments[5] == 0xffff {
        let mapped = Ipv4Addr::new(
            u8::try_from(segments[6] >> 8).unwrap_or(0),
            u8::try_from(segments[6] & 0xff).unwrap_or(0),
            u8::try_from(segments[7] >> 8).unwrap_or(0),
            u8::try_from(segments[7] & 0xff).unwrap_or(0),
        );
        return is_public_v4(mapped);
    }
    true
}

/// Only image content is taken, whatever the site claims to send.
#[cfg(desktop)]
fn check_is_image(response: &reqwest::Response) -> Result<(), IpcError> {
    let kind = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    if !kind.starts_with("image/") {
        return Err(IpcError::invalid_input("the site did not send an image"));
    }
    Ok(())
}

/// Reads the body with a running cap, so a lying length cannot make the app allocate.
#[cfg(desktop)]
async fn read_capped(response: &mut reqwest::Response) -> Result<Vec<u8>, IpcError> {
    let cap = u64::try_from(MAX_FETCH_BYTES).unwrap_or(u64::MAX);
    if response.content_length().is_some_and(|length| length > cap) {
        return Err(IpcError::invalid_input("the icon is too large"));
    }
    let mut out = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| IpcError::invalid_input("the website could not be reached"))?
    {
        out.extend_from_slice(&chunk);
        if out.len() > MAX_FETCH_BYTES {
            return Err(IpcError::invalid_input("the icon is too large"));
        }
    }
    if out.is_empty() {
        return Err(IpcError::invalid_input("the site sent an empty image"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_website_becomes_a_requestable_address() {
        #[cfg(desktop)]
        {
            let url = parse_website("https://example.com").unwrap();
            assert_eq!(url.host_str(), Some("example.com"));
            assert_eq!(url.port_or_known_default(), Some(443));
            assert!(parse_website("http://example.com/path?q=1").is_ok());
        }
    }

    #[test]
    fn anything_but_a_plain_http_address_is_refused() {
        #[cfg(desktop)]
        for text in [
            "ftp://example.com",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:image/png;base64,AAAA",
            "https://user:pass@example.com",
            "not an address",
            "",
        ] {
            assert!(parse_website(text).is_err(), "{text:?} should be refused");
        }
    }

    #[test]
    fn public_addresses_are_willing_and_the_rest_are_not() {
        for public in [
            "8.8.8.8",
            "1.1.1.1",
            "93.184.216.34",
            "2606:4700:1::1",
            "2a00:1450:4001::200e",
        ] {
            assert!(is_public(public.parse().unwrap()), "{public} is public");
        }
        for refused in [
            "127.0.0.1",
            "10.0.0.1",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "192.0.0.1",
            "192.0.2.1",
            "192.88.99.1",
            "198.18.0.1",
            "198.51.100.1",
            "203.0.113.1",
            "224.0.0.1",
            "240.0.0.1",
            "::1",
            "::",
            "fe80::1",
            "fc00::1",
            "fd12:3456::1",
            "ff02::1",
            "2001:db8::1",
            "64:ff9b::1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "::ffff:169.254.169.254",
        ] {
            assert!(
                !is_public(refused.parse().unwrap()),
                "{refused} must be refused"
            );
        }
        assert!(is_public("::ffff:8.8.8.8".parse().unwrap()));
    }

    #[cfg(desktop)]
    const PROXY_PROBE: &str = "MFA_PROXY_PROBE_PORT";

    /// Runs itself in a second process with a proxy variable set, as setting one in this process
    /// would affect every other test.
    #[cfg(desktop)]
    #[test]
    fn a_proxy_from_the_environment_is_not_used() {
        use std::io::{Read as _, Write as _};

        if let Ok(port) = std::env::var(PROXY_PROBE) {
            let addr = format!("127.0.0.1:{port}").parse().unwrap();
            let client = pinned_client("icons.invalid", &[addr]).unwrap();
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            let url = format!("http://icons.invalid:{port}/");
            runtime
                .block_on(async move { client.get(url).send().await })
                .unwrap();
            return;
        }
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let answering = std::thread::spawn(move || {
            let (mut stream, _) = server.accept().unwrap();
            let mut request = [0_u8; 1024];
            let _ = stream.read(&mut request).unwrap();
            stream
                .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n")
                .unwrap();
        });
        let name = std::thread::current().name().unwrap().to_owned();

        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &name])
            .env(PROXY_PROBE, port.to_string())
            // Nothing listens there, so a request through it fails.
            .env("HTTP_PROXY", "http://127.0.0.1:9")
            .env_remove("NO_PROXY")
            .status()
            .unwrap();

        assert!(status.success());
        answering.join().unwrap();
    }
}
