use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

pub const MAX_IMAGE_REDIRECTS: usize = 5;
pub const IMAGE_FETCH_TIMEOUT: Duration = Duration::from_secs(90);

#[derive(Debug)]
pub enum ImageFetchError {
    Blocked(String),
    Status(u16),
    Network(String),
    TooLarge(String),
    Timeout,
}

impl std::fmt::Display for ImageFetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Blocked(message) => write!(f, "refused to fetch: {message}"),
            Self::Status(status) => write!(f, "upstream returned HTTP {status}"),
            Self::Network(message) => write!(f, "network error: {message}"),
            Self::TooLarge(message) => write!(f, "{message}"),
            Self::Timeout => write!(f, "image fetch timed out"),
        }
    }
}

impl std::error::Error for ImageFetchError {}

pub fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_ipv4(v4),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => is_public_ipv4(v4),
            None => is_public_ipv6(v6),
        },
    }
}

fn is_public_ipv4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();

    !(ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_broadcast()
        || ip.is_documentation()
        || a == 0
        || (a == 100 && (b & 0xC0) == 64)
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (b & 0xFE) == 18)
        || a >= 240)
}

fn is_public_ipv6(ip: Ipv6Addr) -> bool {
    let segments = ip.segments();

    if segments[0] == 0x0064 && segments[1] == 0xFF9B && segments[2..6].iter().all(|s| *s == 0) {
        let [.., a, b, c, d] = ip.octets();
        return is_public_ipv4(Ipv4Addr::new(a, b, c, d));
    }

    let global_unicast = (segments[0] & 0xE000) == 0x2000;
    let documentation = segments[0] == 0x2001 && segments[1] == 0x0DB8;

    global_unicast && !documentation
}

pub async fn validate_public_url(url: &reqwest::Url) -> Result<(), String> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err(format!("scheme {} is not http(s)", url.scheme()));
    }

    let name = url
        .host_str()
        .filter(|host| !host.is_empty())
        .ok_or_else(|| "url has no host".to_owned())?;

    let literal = name.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = literal.parse::<IpAddr>() {
        return check_literal(ip);
    }

    if is_local_name(name) {
        return Err(format!("{name} is a local host"));
    }

    let port = url
        .port_or_known_default()
        .ok_or_else(|| "url has no port".to_owned())?;

    let addrs: Vec<_> = tokio::net::lookup_host((name, port))
        .await
        .map_err(|e| format!("could not resolve {name}: {e}"))?
        .collect();

    if addrs.is_empty() {
        return Err(format!("{name} resolved to no addresses"));
    }

    match addrs.iter().find(|addr| !is_public_ip(addr.ip())) {
        Some(addr) => Err(format!("{name} resolves to non-public {}", addr.ip())),
        None => Ok(()),
    }
}

fn is_local_name(host: &str) -> bool {
    let lowered = host.trim_end_matches('.').to_ascii_lowercase();
    lowered == "localhost" || lowered.ends_with(".localhost")
}

// `validate_public_url` checks a name before the request, but the connection
// resolves it again; pinning the check into the client's resolver means a
// record that flips to a private address in between is still refused.
async fn resolve_public_host(host: &str) -> Result<Vec<SocketAddr>, std::io::Error> {
    use std::io::{Error, ErrorKind};

    let literal = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = literal.parse::<IpAddr>() {
        return if is_public_ip(ip) {
            Ok(vec![SocketAddr::new(ip, 0)])
        } else {
            Err(Error::new(
                ErrorKind::PermissionDenied,
                format!("{ip} is not a public address"),
            ))
        };
    }

    if host.is_empty() || is_local_name(host) {
        return Err(Error::new(
            ErrorKind::PermissionDenied,
            format!("{host} is a local host"),
        ));
    }

    let addrs: Vec<SocketAddr> = tokio::net::lookup_host((host, 0)).await?.collect();

    if addrs.is_empty() {
        return Err(Error::new(
            ErrorKind::NotFound,
            format!("{host} resolved to no addresses"),
        ));
    }

    if let Some(addr) = addrs.iter().find(|addr| !is_public_ip(addr.ip())) {
        return Err(Error::new(
            ErrorKind::PermissionDenied,
            format!("{host} resolves to non-public {}", addr.ip()),
        ));
    }

    Ok(addrs)
}

struct PublicDnsResolver;

impl reqwest::dns::Resolve for PublicDnsResolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let host = name.as_str().to_owned();
        Box::pin(async move {
            let addrs = resolve_public_host(&host).await?;
            Ok(Box::new(addrs.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

fn check_literal(ip: IpAddr) -> Result<(), String> {
    if is_public_ip(ip) {
        Ok(())
    } else {
        Err(format!("{ip} is not a public address"))
    }
}

pub async fn read_bounded(
    mut response: reqwest::Response,
    max_bytes: usize,
) -> Result<Vec<u8>, String> {
    let too_large = || format!("response is larger than the {max_bytes} byte limit");

    let declared = response.content_length();
    if declared.is_some_and(|len| len > max_bytes as u64) {
        return Err(too_large());
    }

    let mut body = Vec::with_capacity(declared.map_or(0, |len| len as usize));

    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        if body.len() + chunk.len() > max_bytes {
            return Err(too_large());
        }
        body.extend_from_slice(&chunk);
    }

    Ok(body)
}

pub fn no_redirect_client(jar: Arc<reqwest::cookie::Jar>) -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(nomanga_core::extension::common::USER_AGENT)
        .cookie_provider(jar)
        .redirect(reqwest::redirect::Policy::none())
        .dns_resolver(Arc::new(PublicDnsResolver))
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        .build()
        .expect("failed to build http client")
}

pub async fn get_public_image(
    client: &reqwest::Client,
    url: &str,
    referer: Option<&str>,
    max_bytes: usize,
) -> Result<(Vec<u8>, Option<String>), ImageFetchError> {
    tokio::time::timeout(
        IMAGE_FETCH_TIMEOUT,
        fetch_following(client, url, referer, max_bytes),
    )
    .await
    .unwrap_or(Err(ImageFetchError::Timeout))
}

async fn fetch_following(
    client: &reqwest::Client,
    url: &str,
    referer: Option<&str>,
    max_bytes: usize,
) -> Result<(Vec<u8>, Option<String>), ImageFetchError> {
    let mut current =
        reqwest::Url::parse(url).map_err(|e| ImageFetchError::Blocked(e.to_string()))?;
    let mut referer = referer.map(str::to_owned);
    let mut redirects = 0;

    loop {
        validate_public_url(&current)
            .await
            .map_err(ImageFetchError::Blocked)?;

        let mut request = client.get(current.clone());
        if let Some(referer) = &referer {
            request = request.header(reqwest::header::REFERER, referer);
        }

        let response = request
            .send()
            .await
            .map_err(|e| ImageFetchError::Network(e.to_string()))?;

        let status = response.status();

        if status.is_redirection() {
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or(ImageFetchError::Status(status.as_u16()))?;

            redirects += 1;
            if redirects > MAX_IMAGE_REDIRECTS {
                return Err(ImageFetchError::Blocked("too many redirects".to_owned()));
            }

            let next = current
                .join(location)
                .map_err(|e| ImageFetchError::Blocked(format!("bad redirect location: {e}")))?;

            if current.scheme() == "https" && next.scheme() == "http" {
                referer = None;
            }

            current = next;
            continue;
        }

        if !status.is_success() {
            return Err(ImageFetchError::Status(status.as_u16()));
        }

        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);

        let bytes = read_bounded(response, max_bytes)
            .await
            .map_err(ImageFetchError::TooLarge)?;

        return Ok((bytes, content_type));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn public(ip: &str) -> bool {
        is_public_ip(ip.parse().unwrap())
    }

    #[test]
    fn rejects_non_public_addresses() {
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "224.0.0.1",
            "192.0.2.1",
            "198.51.100.1",
            "203.0.113.1",
            "::",
            "::1",
            "fe80::1",
            "fc00::1",
            "fd12:3456::1",
            "2001:db8::1",
            "ff02::1",
            "::ffff:127.0.0.1",
            "::ffff:169.254.169.254",
            "::ffff:10.0.0.1",
            "64:ff9b::7f00:1",
        ] {
            assert!(!public(ip), "{ip} should not be public");
        }
    }

    #[test]
    fn accepts_public_addresses() {
        for ip in [
            "8.8.8.8",
            "1.1.1.1",
            "2606:4700:4700::1111",
            "::ffff:8.8.8.8",
            "64:ff9b::808:808",
        ] {
            assert!(public(ip), "{ip} should be public");
        }
    }

    #[tokio::test]
    async fn refuses_local_and_non_http_urls() {
        for url in [
            "http://localhost/a.png",
            "http://LOCALHOST./a.png",
            "http://cdn.localhost/a.png",
            "http://127.0.0.1:8080/a.png",
            "http://[::1]/a.png",
            "http://169.254.169.254/latest/meta-data",
            "file:///etc/passwd",
            "ftp://example.org/a.png",
        ] {
            let parsed = reqwest::Url::parse(url).unwrap();
            assert!(
                validate_public_url(&parsed).await.is_err(),
                "{url} should be refused"
            );
        }
    }

    #[tokio::test]
    async fn accepts_a_public_literal() {
        let parsed = reqwest::Url::parse("https://8.8.8.8/a.png").unwrap();
        assert!(validate_public_url(&parsed).await.is_ok());
    }

    #[tokio::test]
    async fn image_fetch_refuses_a_loopback_target_before_connecting() {
        let client = no_redirect_client(Arc::new(reqwest::cookie::Jar::default()));
        let err = get_public_image(&client, "http://127.0.0.1:9/a.png", None, 1024)
            .await
            .unwrap_err();

        assert!(matches!(err, ImageFetchError::Blocked(_)), "{err}");
    }

    #[tokio::test]
    async fn resolver_refuses_local_names_and_addresses() {
        for host in ["localhost", "cdn.localhost", "127.0.0.1", "::1", "[::1]"] {
            let err = resolve_public_host(host).await.unwrap_err();
            assert_eq!(
                err.kind(),
                std::io::ErrorKind::PermissionDenied,
                "{host} should be refused"
            );
        }
    }

    #[tokio::test]
    async fn resolver_accepts_a_public_literal() {
        let addrs = resolve_public_host("8.8.8.8").await.unwrap();
        assert_eq!(addrs, vec!["8.8.8.8:0".parse::<SocketAddr>().unwrap()]);
    }
}
