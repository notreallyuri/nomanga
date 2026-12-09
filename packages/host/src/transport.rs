use extism::{Function, PTR, UserData, convert::Json, host_fn};
use nomanga_core::extension::common::{HostCookie, HostRequest, HostResponse};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub const EXPORT: &str = "nomanga_fetch";
pub const EXPORT_SET_COOKIE: &str = "nomanga_set_cookie";
pub const EXPORT_RANDOM_HEX: &str = "nomanga_random_hex";

/// Performs one request for a source. The slice is the source's declared hosts:
/// the first URL has already been checked against it, but only the fetcher sees
/// redirects, so it has to put every hop through [`is_host_allowed`] itself.
pub type Fetcher = Arc<dyn Fn(HostRequest, &[String]) -> HostResponse + Send + Sync>;
pub type CookieWriter = Arc<dyn Fn(&str, &str) + Send + Sync>;
pub type RandomHex = Arc<dyn Fn(usize) -> String + Send + Sync>;

#[derive(Debug, Clone)]
pub struct CallRecord {
    pub source_id: String,
    pub method: String,
    pub url: String,
    pub status: Option<u16>,
    pub error: Option<String>,
    pub duration_ms: u64,
    pub request_headers: Vec<(String, String)>,
    pub response_headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub body_bytes: usize,
    pub at: chrono::DateTime<chrono::Utc>,
}

pub struct CallLog {
    entries: Mutex<std::collections::VecDeque<CallRecord>>,
    capacity: usize,
    body_limit: usize,
}

impl CallLog {
    pub fn new(capacity: usize, body_limit: usize) -> Self {
        Self {
            entries: Mutex::new(std::collections::VecDeque::with_capacity(capacity)),
            capacity,
            body_limit,
        }
    }

    pub fn body_limit(&self) -> usize {
        self.body_limit
    }

    pub fn push(&self, mut record: CallRecord) {
        if self.capacity == 0 {
            return;
        }

        // Truncating alone keeps the original allocation, so a log of clipped
        // bodies would still hold every full-size one.
        record.body.truncate(self.body_limit);
        record.body.shrink_to_fit();

        let Ok(mut entries) = self.entries.lock() else {
            return;
        };
        if entries.len() == self.capacity {
            entries.pop_front();
        }
        entries.push_back(record);
    }

    pub fn snapshot(&self) -> Vec<CallRecord> {
        self.entries
            .lock()
            .map(|e| e.iter().rev().cloned().collect())
            .unwrap_or_default()
    }

    pub fn clear(&self) {
        if let Ok(mut entries) = self.entries.lock() {
            entries.clear();
        }
    }
}

impl Default for CallLog {
    fn default() -> Self {
        Self::new(200, 256 * 1024)
    }
}

pub fn denied() -> TransportShared {
    TransportShared {
        fetch: Arc::new(|_, _| HostResponse {
            status: 0,
            headers: Vec::new(),
            body: Vec::new(),
            transport_error: Some("network is not available while inspecting".to_owned()),
        }),
        set_cookie: Arc::new(|_, _| {}),
        random_hex: Arc::new(|bytes| "0".repeat(bytes * 2)),
        log: Arc::new(CallLog::default()),
        recording: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    }
}

#[derive(Clone)]
pub struct TransportShared {
    pub fetch: Fetcher,
    pub set_cookie: CookieWriter,
    pub random_hex: RandomHex,
    pub log: Arc<CallLog>,
    pub recording: Arc<std::sync::atomic::AtomicBool>,
}

impl TransportShared {
    pub fn context(&self, allowed_hosts: Vec<String>) -> TransportContext {
        TransportContext {
            fetch: self.fetch.clone(),
            set_cookie: self.set_cookie.clone(),
            random_hex: self.random_hex.clone(),
            log: self.log.clone(),
            recording: self.recording.clone(),
            allowed_hosts,
            source_id: String::new(),
        }
    }
}

pub struct TransportContext {
    pub fetch: Fetcher,
    pub set_cookie: CookieWriter,
    pub random_hex: RandomHex,
    pub log: Arc<CallLog>,
    pub allowed_hosts: Vec<String>,
    pub source_id: String,
    pub recording: Arc<std::sync::atomic::AtomicBool>,
}

impl TransportContext {
    fn is_allowed(&self, url: &str) -> bool {
        is_host_allowed(&self.allowed_hosts, url)
    }
}

/// Whether `url` is http(s) and its host matches one of `allowed_hosts`.
/// Anything that does not parse is refused.
pub fn is_host_allowed(allowed_hosts: &[String], url: &str) -> bool {
    host_of(url).is_some_and(|host| {
        allowed_hosts
            .iter()
            .any(|pattern| matches_host(pattern, &host))
    })
}

// Parsed with the same crate reqwest uses, so the host that is checked is the
// host that gets connected to. Splitting by hand disagreed with it on input like
// `https://evil.com\@allowed.com/`, where the backslash ends the authority.
fn host_of(url: &str) -> Option<String> {
    let url = url::Url::parse(url).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    url.host_str().map(str::to_owned)
}

fn matches_host(pattern: &str, host: &str) -> bool {
    if pattern == "*" {
        return true;
    }
    match pattern.strip_prefix("*.") {
        // Otherwise the suffix is a bare dot, which any fully qualified host
        // (`evil.com.`) ends with.
        Some("") => false,
        Some(suffix) => {
            host.eq_ignore_ascii_case(suffix) || ends_with_ignore_case(host, &format!(".{suffix}"))
        }
        None => match pattern.strip_prefix('*') {
            Some(suffix) => ends_with_ignore_case(host, suffix),
            None => pattern.eq_ignore_ascii_case(host),
        },
    }
}

fn ends_with_ignore_case(host: &str, suffix: &str) -> bool {
    host.len()
        .checked_sub(suffix.len())
        .is_some_and(|at| host.as_bytes()[at..].eq_ignore_ascii_case(suffix.as_bytes()))
}

// A cookie's `Domain=` widens where it is sent, so checking the URL alone would
// let a source plant cookies on a parent domain it never declared. Every
// `Domain=` is checked, not just the one a given cookie jar would honour: jars
// differ on which duplicate wins.
pub fn is_cookie_allowed(allowed_hosts: &[String], url: &str, cookie: &str) -> bool {
    if !is_host_allowed(allowed_hosts, url) {
        return false;
    }
    let Some(url_host) = host_of(url) else {
        return false;
    };

    // The first segment is the cookie's own name and value, never an attribute.
    cookie
        .split(';')
        .skip(1)
        .filter_map(|attribute| {
            let (name, value) = attribute.split_once('=').unwrap_or((attribute, ""));
            name.trim()
                .eq_ignore_ascii_case("domain")
                .then(|| value.trim())
        })
        .all(|domain| is_cookie_domain_allowed(allowed_hosts, &url_host, domain))
}

fn is_cookie_domain_allowed(allowed_hosts: &[String], url_host: &str, domain: &str) -> bool {
    let domain = domain.strip_prefix('.').unwrap_or(domain);
    let is_url_host = url_host.eq_ignore_ascii_case(domain);

    // A single label is a whole TLD, unless it is the host itself (`localhost`).
    // The trailing dot of a fully qualified name does not make it two labels.
    if domain.is_empty() || (!is_url_host && !domain.trim_end_matches('.').contains('.')) {
        return false;
    }

    (is_url_host || ends_with_ignore_case(url_host, &format!(".{domain}")))
        && allowed_hosts
            .iter()
            .any(|pattern| matches_host(pattern, domain))
}

host_fn!(fetch_impl(user_data: TransportContext; req: Json<HostRequest>) -> Json<HostResponse> {
    let ctx = user_data.get()?;
    let ctx = ctx
        .lock()
        .map_err(|_| extism::Error::msg("transport context poisoned"))?;

    let Json(request) = req;

    if !ctx.is_allowed(&request.url) {
        return Ok(Json(HostResponse {
            status: 0,
            headers: Vec::new(),
            body: Vec::new(),
            transport_error: Some(format!(
                "{} is not in this source's declared hosts",
                host_of(&request.url).as_deref().unwrap_or("host")
            )),
        }));
    }

    let started = Instant::now();
    let request_headers = request.headers.clone();
    let url = request.url.clone();
    let method = request.method.clone();

    let response = (ctx.fetch)(request, &ctx.allowed_hosts);

    if ctx.recording.load(std::sync::atomic::Ordering::Relaxed) {
        // Clipped before copying, so recording a large image does not briefly
        // double it.
        let logged = response.body.len().min(ctx.log.body_limit());

        ctx.log.push(CallRecord {
            source_id: ctx.source_id.clone(),
            method,
            url,
            status: (response.transport_error.is_none()).then_some(response.status),
            error: response.transport_error.clone(),
            duration_ms: started.elapsed().as_millis() as u64,
            request_headers,
            response_headers: response.headers.clone(),
            body_bytes: response.body.len(),
            body: response.body[..logged].to_vec(),
            at: chrono::Utc::now(),
        });
    }

    Ok(Json(response))
});

host_fn!(set_cookie_impl(user_data: TransportContext; req: Json<HostCookie>) -> Json<bool> {
    let ctx = user_data.get()?;
    let ctx = ctx
        .lock()
        .map_err(|_| extism::Error::msg("transport context poisoned"))?;

    let Json(cookie) = req;

    if !is_cookie_allowed(&ctx.allowed_hosts, &cookie.url, &cookie.cookie) {
        return Ok(Json(false));
    }

    (ctx.set_cookie)(&cookie.url, &cookie.cookie);
    Ok(Json(true))
});

host_fn!(random_hex_impl(user_data: TransportContext; bytes: u64) -> String {
    let ctx = user_data.get()?;
    let ctx = ctx
        .lock()
        .map_err(|_| extism::Error::msg("transport context poisoned"))?;

    Ok((ctx.random_hex)(bytes.clamp(1, 64) as usize))
});

pub fn functions(ctx: TransportContext) -> (Vec<Function>, UserData<TransportContext>) {
    let data = UserData::new(ctx);
    let functions = vec![
        Function::new(EXPORT, [PTR], [PTR], data.clone(), fetch_impl),
        Function::new(
            EXPORT_SET_COOKIE,
            [PTR],
            [PTR],
            data.clone(),
            set_cookie_impl,
        ),
        Function::new(
            EXPORT_RANDOM_HEX,
            [extism::ValType::I64],
            [PTR],
            data.clone(),
            random_hex_impl,
        ),
    ];
    (functions, data)
}

pub fn set_source(data: &UserData<TransportContext>, source_id: &str) {
    if let Ok(ctx) = data.get()
        && let Ok(mut ctx) = ctx.lock()
    {
        ctx.source_id = source_id.to_owned();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_the_host_from_a_url() {
        assert_eq!(
            host_of("https://a.example.com/x?y=1").as_deref(),
            Some("a.example.com")
        );
        assert_eq!(
            host_of("http://example.com:8080/x").as_deref(),
            Some("example.com")
        );
        assert_eq!(host_of("not a url"), None);
        assert_eq!(host_of("https://"), None);
        assert_eq!(host_of("ftp://example.com/x"), None);
        assert_eq!(host_of("file:///etc/passwd"), None);
    }

    #[test]
    fn a_backslash_cannot_smuggle_in_another_host() {
        let url = r"https://evil.com\@allowed.com/";
        let allowed = vec!["allowed.com".to_owned()];

        assert_eq!(host_of(url).as_deref(), Some("evil.com"));
        assert!(!is_host_allowed(&allowed, url));
        assert!(!is_host_allowed(&allowed, "https://allowed.com@evil.com/"));
        assert!(is_host_allowed(&allowed, "https://user@allowed.com/"));
        assert!(!is_host_allowed(&["*".to_owned()], "file:///etc/passwd"));
    }

    #[test]
    fn wildcards_ignore_case() {
        let allowed = vec!["*.EXAMPLE.com".to_owned()];

        assert!(is_host_allowed(&allowed, "https://cdn.example.com/x"));
        assert!(is_host_allowed(&allowed, "https://CDN.Example.COM/x"));
        assert!(is_host_allowed(&allowed, "https://example.com/x"));
        assert!(!is_host_allowed(&allowed, "https://notexample.com/x"));
        assert!(matches_host("*Example.com", "cdn.example.com"));
    }

    #[test]
    fn honours_wildcards_the_way_extism_did() {
        assert!(matches_host("*", "anything.com"));
        assert!(matches_host("example.com", "example.com"));
        assert!(matches_host("*.example.com", "cdn.example.com"));
        assert!(matches_host("*.example.com", "example.com"));

        assert!(!matches_host("example.com", "evil.com"));
        assert!(!matches_host("*.example.com", "example.com.evil.com"));
        assert!(!matches_host("example.com", "notexample.com"));
    }

    #[test]
    fn drops_the_oldest_record_at_capacity() {
        let log = CallLog::new(2, 1024);
        for i in 0..3 {
            log.push(record(&format!("u{i}")));
        }

        let snap = log.snapshot();
        assert_eq!(snap.len(), 2);
        assert_eq!(snap[0].url, "u2");
        assert_eq!(snap[1].url, "u1");
    }

    #[test]
    fn truncates_oversized_bodies() {
        let log = CallLog::new(4, 8);
        let mut r = record("u");
        r.body = vec![b'x'; 100];
        r.body_bytes = 100;
        log.push(r);

        let stored = &log.snapshot()[0];
        assert_eq!(stored.body.len(), 8);
        assert_eq!(stored.body_bytes, 100, "the real size is still reported");
    }

    #[test]
    fn stored_bodies_give_back_their_spare_capacity() {
        let log = CallLog::new(4, 8);
        let mut r = record("u");
        r.body = vec![b'x'; 1024 * 1024];
        log.push(r);

        // Read in place: `snapshot` clones, and a clone is always tight.
        let entries = log.entries.lock().unwrap();
        assert_eq!(entries[0].body.len(), 8);
        assert!(
            entries[0].body.capacity() < 1024,
            "kept {} bytes for an 8 byte body",
            entries[0].body.capacity()
        );
    }

    #[test]
    fn a_log_without_capacity_stores_nothing() {
        let log = CallLog::new(0, 8);
        for _ in 0..3 {
            log.push(record("u"));
        }
        assert!(log.snapshot().is_empty());
    }

    #[test]
    fn an_empty_wildcard_suffix_matches_nothing() {
        assert!(!matches_host("*.", "evil.com."));
        assert!(!matches_host("*.", "evil.com"));
        assert!(!matches_host("*.", ""));
    }

    fn cookie_allowed(hosts: &[&str], url: &str, cookie: &str) -> bool {
        let hosts: Vec<String> = hosts.iter().map(|h| (*h).to_owned()).collect();
        is_cookie_allowed(&hosts, url, cookie)
    }

    #[test]
    fn a_cookie_can_only_cover_declared_domains() {
        let url = "https://sub1.example.com/x";

        for cookie in [
            "a=b",
            "a=b; Path=/; Secure",
            "a=b; Domain=sub1.example.com",
            "a=b; dOmAiN = .SUB1.example.com ; Path=/",
            "domain=value; Path=/",
        ] {
            assert!(
                cookie_allowed(&["sub1.example.com"], url, cookie),
                "rejected {cookie:?}"
            );
        }

        for cookie in [
            "a=b; Domain=example.com",
            "a=b; Domain=.example.com",
            "a=b;DOMAIN=example.com",
            "a=b; Domain=sub2.example.com",
            "a=b; Domain=..sub1.example.com",
            "a=b; Domain=com",
            "a=b; Domain=",
            "a=b; Domain=.",
            "a=b; Domain",
        ] {
            assert!(
                !cookie_allowed(&["sub1.example.com"], url, cookie),
                "accepted {cookie:?}"
            );
        }

        for hosts in [
            &["sub1.example.com", "example.com"][..],
            &["*.example.com"][..],
        ] {
            assert!(cookie_allowed(hosts, url, "a=b; Domain=.example.com"));
        }

        assert!(!cookie_allowed(&["example.com"], url, "a=b"));
    }

    #[test]
    fn a_declared_domain_still_has_to_cover_the_url() {
        let hosts = ["a.com", "b.com", "nota.com"];
        assert!(!cookie_allowed(
            &hosts,
            "https://a.com/",
            "x=y; Domain=b.com"
        ));
        assert!(!cookie_allowed(
            &hosts,
            "https://nota.com/",
            "x=y; Domain=a.com"
        ));
    }

    #[test]
    fn a_second_domain_attribute_cannot_slip_past_the_first() {
        let url = "https://sub1.example.com/";
        for cookie in [
            "a=b; Domain=sub1.example.com; Domain=example.com",
            "a=b; Domain=example.com; Domain=sub1.example.com",
            "a=b; Domain=sub1.example.com; Path=/; domain=.example.com",
        ] {
            assert!(
                !cookie_allowed(&["sub1.example.com"], url, cookie),
                "accepted {cookie:?}"
            );
        }
    }

    #[test]
    fn a_cookie_cannot_cover_a_whole_tld() {
        assert!(!cookie_allowed(&["*"], "https://a.com/", "x=y; Domain=com"));
        assert!(!cookie_allowed(
            &["*"],
            "https://a.com./",
            "x=y; Domain=com."
        ));
        assert!(cookie_allowed(
            &["localhost"],
            "http://localhost:8080/",
            "x=y; Domain=localhost"
        ));
    }

    fn record(url: &str) -> CallRecord {
        CallRecord {
            source_id: "src".into(),
            method: "GET".into(),
            url: url.into(),
            status: Some(200),
            error: None,
            duration_ms: 1,
            request_headers: Vec::new(),
            response_headers: Vec::new(),
            body: Vec::new(),
            body_bytes: 0,
            at: chrono::Utc::now(),
        }
    }
}
