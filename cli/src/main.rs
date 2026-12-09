use std::collections::HashMap;
use std::process::ExitCode;

mod html;
mod icon;

use clap::{Parser, Subcommand};
use nomanga_core::extension::common::{HostRequest, HostResponse};
use nomanga_core::extension::info::ExtensionInfo;
use nomanga_core::extension::query::{ChapterRef, MangaRef, SearchQuery};
use nomanga_core::extension::repository::{INDEX_VERSION, RepositoryExtension, RepositoryIndex};
use nomanga_core::extension::source::SourceInfo;
use nomanga_host::ExtensionMetadata;
use nomanga_host::snapshot::ExtensionSnapshot;
use nomanga_host::transport::{CallLog, TransportShared};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

#[derive(Parser)]
#[command(name = "nomanga-cli", about = "Run and inspect nomanga extensions")]
struct Cli {
    #[arg(long, global = true)]
    wasm: Option<String>,
    #[arg(long, short, global = true)]
    source: Option<String>,
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Info,
    Homepage,
    Filters,
    Search {
        term: String,
        #[arg(long, default_value_t = 1)]
        page: u32,
    },
    Manga {
        manga_id: String,
    },
    Chapters {
        manga_id: String,
    },
    Pages {
        manga_id: String,
        chapter_id: String,
    },
    Section {
        section_id: String,
        #[arg(long, default_value_t = 1)]
        page: u32,
    },
    Icon {
        /// A URL, or a local file for sources that block hotlinking.
        source: String,
        #[arg(long)]
        out: String,
    },
    Index {
        wasm: Vec<String>,
        #[arg(long)]
        name: String,
        #[arg(long)]
        base_url: Option<String>,
        #[arg(long)]
        description: Option<String>,
        #[arg(long)]
        website: Option<String>,
        #[arg(long)]
        out: Option<String>,
        #[arg(long)]
        html: Option<String>,
    },
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    if let Command::Icon { source, out } = &cli.command {
        icon::build(source, out)?;
        return Ok(());
    }

    if let Command::Index {
        wasm,
        name,
        base_url,
        description,
        website,
        out,
        html,
    } = &cli.command
    {
        let index = build_index(wasm, name, base_url, description, website)?;

        if let Some(path) = html {
            std::fs::write(path, html::render(&index))?;
        }

        let rendered = to_value(&index, cli.json)?;
        match out {
            Some(path) => std::fs::write(path, format!("{rendered}\n"))?,
            None if html.is_none() => println!("{rendered}"),
            None => {}
        }
        return Ok(());
    }

    let wasm = cli.wasm.as_deref().ok_or("--wasm <path> is required")?;

    let snapshot = ExtensionSnapshot::build(std::path::Path::new(wasm))?;
    let meta = ExtensionMetadata::from_snapshot(&snapshot, wasm);

    if let Command::Info = cli.command {
        print_info(&meta);
        return Ok(());
    }

    let source = cli
        .source
        .as_deref()
        .ok_or("--source <id> is required for this command (try `info` to list sources)")?;

    // Scoped to the one source being run, the way the app builds it, so a
    // source cannot reach hosts only a sibling in the same extension declared.
    let declared = snapshot
        .source(source)
        .ok_or_else(|| format!("unknown source id: {source}"))?;
    let hosts = declared.info.hosts.clone();

    let transport = blocking_transport();
    let mut ext = meta.activate(hosts.clone(), HashMap::new(), transport.context(hosts))?;

    let value = match cli.command {
        Command::Info | Command::Index { .. } | Command::Icon { .. } => {
            unreachable!("handled above")
        }
        Command::Homepage => to_value(ext.homepage(source)?, cli.json)?,
        // Live rather than off the snapshot, which was taken with the network
        // denied and so misses any options a source fetches.
        Command::Filters => to_value(ext.filters(source)?, cli.json)?,
        Command::Search { term, page } => {
            let q = SearchQuery {
                term,
                page,
                filters: vec![],
            };
            to_value(ext.search(source, q)?, cli.json)?
        }
        Command::Manga { manga_id } => {
            to_value(ext.manga(source, MangaRef { manga_id })?, cli.json)?
        }
        Command::Chapters { manga_id } => {
            to_value(ext.chapters(source, MangaRef { manga_id })?, cli.json)?
        }
        Command::Pages {
            manga_id,
            chapter_id,
        } => to_value(
            ext.pages(
                source,
                ChapterRef {
                    manga_id,
                    chapter_id,
                },
            )?,
            cli.json,
        )?,
        Command::Section { section_id, page } => {
            use nomanga_core::extension::query::SectionRef;
            to_value(
                ext.section(source, SectionRef { section_id, page })?,
                cli.json,
            )?
        }
    };

    println!("{value}");
    Ok(())
}

/// Builds a repository index from the extensions' own metadata rather than a
/// hand-written manifest, so the published `abi_version` and source list cannot
/// drift from the `.wasm` they describe. Without `base_url` each download URL
/// is just the file name, which the app resolves against wherever it fetched
/// the index — publish by dropping the index and the `.wasm` files in one
/// directory and serving it. Pass `base_url` only when the binaries live
/// somewhere else, such as a release asset.
fn build_index(
    wasm: &[String],
    name: &str,
    base_url: &Option<String>,
    description: &Option<String>,
    website: &Option<String>,
) -> Result<RepositoryIndex, Box<dyn std::error::Error>> {
    if wasm.is_empty() {
        return Err("at least one .wasm path is required".into());
    }

    let mut entries = Vec::with_capacity(wasm.len());

    for path in wasm {
        let meta = ExtensionMetadata::inspect(path)?;
        let file = std::path::Path::new(path)
            .file_name()
            .ok_or_else(|| format!("{path} has no file name"))?
            .to_string_lossy()
            .into_owned();

        entries.push(IndexEntry {
            file,
            extension: meta.extension.clone(),
            sources: meta.sources.clone(),
        });
    }

    validate_entries(&entries)?;

    let extensions = entries
        .into_iter()
        .map(|entry| RepositoryExtension {
            download_url: match base_url {
                Some(base) => format!("{}/{}", base.trim_end_matches('/'), entry.file),
                None => entry.file,
            },
            info: entry.extension,
            sources: entry.sources,
        })
        .collect();

    Ok(RepositoryIndex {
        index_version: INDEX_VERSION,
        name: name.to_owned(),
        description: description.clone(),
        website: website.clone(),
        extensions,
    })
}

struct IndexEntry {
    file: String,
    extension: ExtensionInfo,
    sources: Vec<SourceInfo>,
}

/// Refuses an index the app could not install whole. Extension ids become file
/// names and source ids key saved settings, so a clash in either means one
/// entry silently replaces another; a clash in file names means two binaries
/// would have to share one path in the published directory.
fn validate_entries(entries: &[IndexEntry]) -> Result<(), Box<dyn std::error::Error>> {
    let mut extension_ids = HashMap::new();
    let mut source_ids: HashMap<&str, &str> = HashMap::new();
    let mut files = HashMap::new();

    for entry in entries {
        let id = entry.extension.id.as_str();
        nomanga_host::registry::validate_extension_id(id)?;

        if let Some(other) = extension_ids.insert(id, entry.file.as_str()) {
            return Err(format!(
                "extension id {id} is declared by both {other} and {}",
                entry.file
            )
            .into());
        }

        if let Some(other) = files.insert(entry.file.as_str(), id) {
            return Err(format!("{} is the file name of both {other} and {id}", entry.file).into());
        }

        for source in &entry.sources {
            if source.id.is_empty() {
                return Err(format!("extension {id} declares a source with an empty id").into());
            }
            if let Some(owner) = source_ids.insert(source.id.as_str(), id) {
                return Err(format!(
                    "source id {} is declared by both {owner} and {id}",
                    source.id
                )
                .into());
            }
        }
    }

    Ok(())
}

fn to_value<T: serde::Serialize>(v: T, json: bool) -> Result<String, serde_json::Error> {
    if json {
        serde_json::to_string(&v)
    } else {
        serde_json::to_string_pretty(&v)
    }
}

fn print_info(meta: &ExtensionMetadata) {
    let e = &meta.extension;
    println!("{} v{}  (abi {})", e.name, e.version, e.abi_version);
    println!(
        "by {}{}",
        e.author,
        e.website
            .as_deref()
            .map(|w| format!("  <{w}>"))
            .unwrap_or_default()
    );
    println!("\nsources ({}):", meta.sources.len());
    for s in &meta.sources {
        let nsfw = if s.nsfw { "  [nsfw]" } else { "" };
        println!("  {:<28} {}  ({}){}", s.id, s.name, s.language, nsfw);
    }
    println!("\ndeclared hosts:");
    for h in meta.all_hosts() {
        println!("  {h}");
    }
}

/// The CLI has no async runtime, so extension requests go out through a plain
/// blocking client rather than the app's reqwest bridge.
fn blocking_transport() -> TransportShared {
    let jar: Jar = Arc::new(std::sync::Mutex::new(Vec::new()));
    let fetch_jar = jar.clone();

    // Redirects are followed by hand in `fetch_following` so every hop can be
    // checked against the source's declared hosts; statuses come back as
    // responses, the same as the app's transport.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .build()
        .into();

    TransportShared {
        fetch: Arc::new(move |request: HostRequest, allowed_hosts: &[String]| {
            fetch_following(&agent, &fetch_jar, request, allowed_hosts)
        }),
        // The host has already held this cookie to the source's declared hosts.
        set_cookie: Arc::new(move |url, cookie| store_cookie(&jar, None, url, cookie)),
        random_hex: Arc::new(|bytes| {
            // No rand dependency here; the CLI only needs a nonce that differs
            // between runs, not an unpredictable one.
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or_default();
            (0..bytes)
                .map(|i| format!("{:02x}", (seed >> (i % 16 * 8)) as u8 ^ i as u8))
                .collect()
        }),
        log: Arc::new(CallLog::default()),
        recording: Arc::new(AtomicBool::new(false)),
    }
}

const MAX_REDIRECTS: usize = 10;

/// Dropped from a request whose redirect leaves the origin it was written for.
/// `host` goes too: carried over, it would name the old server to the new one.
const CREDENTIAL_HEADERS: &[&str] = &[
    "authorization",
    "cookie",
    "proxy-authorization",
    "x-api-key",
    "api-key",
    "x-auth-token",
    "host",
];

/// Sends `request`, following up to [`MAX_REDIRECTS`] redirects. Each hop must
/// stay inside `allowed_hosts`; credentials are dropped when a hop changes
/// origin, and 301/302 after a POST or 303 after anything but GET/HEAD turn the
/// follow-up into a bodiless GET.
fn fetch_following(
    agent: &ureq::Agent,
    jar: &Jar,
    mut request: HostRequest,
    allowed_hosts: &[String],
) -> HostResponse {
    let mut redirects = 0;

    loop {
        let mut builder = ureq::http::Request::builder()
            .method(request.method.as_str())
            .uri(&request.url);
        for (key, value) in &request.headers {
            builder = builder.header(key, value);
        }

        if !request
            .headers
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("cookie"))
            && let Some(header) = cookie_header(jar, &request.url)
        {
            builder = builder.header("Cookie", header);
        }

        let built = builder.body(request.body.clone().unwrap_or_default());
        let sent = match built {
            Ok(req) => agent.run(req),
            Err(e) => return transport_failure(&e.to_string()),
        };

        let mut response = match sent {
            Ok(response) => response,
            Err(e) => return transport_failure(&e.to_string()),
        };

        let status = response.status().as_u16();
        let headers: Vec<(String, String)> = response
            .headers()
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or_default().to_owned()))
            .collect();

        for (key, value) in &headers {
            if key.eq_ignore_ascii_case("set-cookie") {
                store_cookie(jar, Some(allowed_hosts), &request.url, value);
            }
        }

        let location = matches!(status, 301 | 302 | 303 | 307 | 308)
            .then(|| {
                headers
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("location"))
                    .map(|(_, v)| v.clone())
            })
            .flatten();

        let Some(location) = location else {
            return match response.body_mut().read_to_vec() {
                Ok(body) => HostResponse {
                    status,
                    headers,
                    body,
                    transport_error: None,
                },
                Err(e) => transport_failure(&e.to_string()),
            };
        };

        redirects += 1;
        if redirects > MAX_REDIRECTS {
            return transport_failure("too many redirects");
        }

        let Some(next) = resolve_location(&request.url, &location) else {
            return transport_failure(&format!("bad redirect location: {location}"));
        };

        if !nomanga_host::transport::is_host_allowed(allowed_hosts, &next) {
            return transport_failure(&format!(
                "redirect to {} is outside the source's allowed hosts",
                host_of(&next)
            ));
        }

        if origin_of(&request.url) != origin_of(&next) {
            request.headers.retain(|(key, _)| {
                !CREDENTIAL_HEADERS
                    .iter()
                    .any(|h| key.eq_ignore_ascii_case(h))
            });
        }
        if is_https(&request.url) && !is_https(&next) {
            request
                .headers
                .retain(|(key, _)| !key.eq_ignore_ascii_case("referer"));
        }

        let method = request.method.to_ascii_uppercase();
        let becomes_get = match status {
            301 | 302 => method == "POST",
            303 => method != "GET" && method != "HEAD",
            _ => false,
        };
        if becomes_get {
            request.method = "GET".to_owned();
            request.body = None;
            request.headers.retain(|(key, _)| {
                !key.eq_ignore_ascii_case("content-type")
                    && !key.eq_ignore_ascii_case("content-length")
            });
        }

        request.url = next;
    }
}

/// Resolves a `Location` header against the URL that sent it, the way a
/// browser would. The fragment is dropped -- it never goes on the wire -- and
/// anything that does not land on an http(s) host is refused.
fn resolve_location(base: &str, location: &str) -> Option<String> {
    let location = location.trim();
    if location.is_empty() {
        return None;
    }

    let mut next = url::Url::parse(base).ok()?.join(location).ok()?;
    next.set_fragment(None);

    (matches!(next.scheme(), "http" | "https") && next.host_str().is_some()).then(|| next.into())
}

/// Scheme, lowercased host and effective port, for telling whether a redirect
/// leaves the origin its credentials were meant for.
fn origin_of(url: &str) -> Option<(String, String, u16)> {
    let url = url::Url::parse(url).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    Some((url.scheme().to_owned(), host, url.port_or_known_default()?))
}

fn is_https(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|u| u.scheme() == "https")
}

/// The bare host, for error messages: never the userinfo or the port.
fn host_of(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_else(|| "host".to_owned())
}

#[derive(Debug, Clone, PartialEq)]
struct StoredCookie {
    domain: String,
    host_only: bool,
    path: String,
    secure: bool,
    name: String,
    value: String,
}

impl StoredCookie {
    fn same_slot(&self, other: &StoredCookie) -> bool {
        self.domain == other.domain
            && self.host_only == other.host_only
            && self.path == other.path
            && self.name == other.name
    }
}

type Jar = Arc<std::sync::Mutex<Vec<StoredCookie>>>;

/// Stores one `Set-Cookie` value under the rules of RFC 6265: `Domain` may only
/// widen to a parent of the host that sent it, `Path` defaults to the request's
/// directory, and a non-positive `Max-Age` deletes. With `allowed_hosts`, a
/// cookie that would cover a domain the source never declared is refused.
fn store_cookie(jar: &Jar, allowed_hosts: Option<&[String]>, url: &str, cookie: &str) {
    let Ok(parsed) = url::Url::parse(url) else {
        return;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return;
    }
    let Some(url_host) = parsed.host_str() else {
        return;
    };
    if let Some(hosts) = allowed_hosts
        && !nomanga_host::transport::is_cookie_allowed(hosts, url, cookie)
    {
        return;
    }

    let Some((name, value)) = cookie
        .split(';')
        .next()
        .and_then(|pair| pair.split_once('='))
    else {
        return;
    };
    let name = name.trim();
    if name.is_empty() {
        return;
    }

    let mut domain = None;
    let mut path = None;
    let mut secure = false;
    let mut expired = false;

    for attr in cookie.split(';').skip(1) {
        let (key, val) = attr.split_once('=').unwrap_or((attr, ""));
        let key = key.trim();
        let val = val.trim();

        if key.eq_ignore_ascii_case("domain") {
            let d = val.strip_prefix('.').unwrap_or(val);
            let is_url_host = d.eq_ignore_ascii_case(url_host);
            if d.is_empty() || (!is_url_host && !d.trim_end_matches('.').contains('.')) {
                return;
            }
            if !is_url_host
                && !url_host
                    .to_ascii_lowercase()
                    .ends_with(&format!(".{}", d.to_ascii_lowercase()))
            {
                return;
            }
            domain = Some(d.to_ascii_lowercase());
        } else if key.eq_ignore_ascii_case("path") {
            path = val.starts_with('/').then(|| val.to_owned());
        } else if attr.trim().eq_ignore_ascii_case("secure") {
            secure = true;
        } else if key.eq_ignore_ascii_case("max-age")
            && let Ok(age) = val.parse::<i64>()
        {
            expired = age <= 0;
        }
    }

    let host_only = domain.is_none();
    let stored = StoredCookie {
        domain: domain.unwrap_or_else(|| url_host.to_ascii_lowercase()),
        host_only,
        path: path.unwrap_or_else(|| default_path(parsed.path())),
        secure,
        name: name.to_owned(),
        value: value.trim().to_owned(),
    };

    let Ok(mut jar) = jar.lock() else { return };
    jar.retain(|c| !c.same_slot(&stored));
    if !expired {
        jar.push(stored);
    }
}

/// RFC 6265 §5.1.4: the request path up to, but not including, its last `/`.
fn default_path(request_path: &str) -> String {
    match request_path.rfind('/') {
        Some(0) | None => "/".to_owned(),
        Some(i) => request_path[..i].to_owned(),
    }
}

fn path_matches(request_path: &str, cookie_path: &str) -> bool {
    request_path == cookie_path
        || (request_path.starts_with(cookie_path)
            && (cookie_path.ends_with('/')
                || request_path.as_bytes().get(cookie_path.len()) == Some(&b'/')))
}

fn cookie_header(jar: &Jar, url: &str) -> Option<String> {
    let url = url::Url::parse(url).ok()?;
    let scheme = url.scheme();
    let host = url.host_str()?.to_ascii_lowercase();
    let req_path = url.path();
    let jar = jar.lock().ok()?;

    let header = jar
        .iter()
        .filter(|c| !c.secure || scheme == "https")
        .filter(|c| {
            if c.host_only {
                host == c.domain
            } else {
                host == c.domain || host.ends_with(&format!(".{}", c.domain))
            }
        })
        .filter(|c| path_matches(req_path, &c.path))
        .map(|c| format!("{}={}", c.name, c.value))
        .collect::<Vec<_>>()
        .join("; ");

    (!header.is_empty()).then_some(header)
}

fn transport_failure(message: &str) -> HostResponse {
    HostResponse {
        status: 0,
        headers: Vec::new(),
        body: Vec::new(),
        transport_error: Some(message.to_owned()),
    }
}

#[cfg(test)]
mod redirect_tests {
    use super::{host_of, origin_of, resolve_location};

    #[test]
    fn resolves_each_location_form() {
        let base = "https://a.test/series/1/chapter?page=2";
        assert_eq!(
            resolve_location(base, "https://b.test/x").as_deref(),
            Some("https://b.test/x")
        );
        assert_eq!(
            resolve_location(base, "//cdn.a.test/img").as_deref(),
            Some("https://cdn.a.test/img")
        );
        assert_eq!(
            resolve_location(base, "/login").as_deref(),
            Some("https://a.test/login")
        );
        assert_eq!(
            resolve_location(base, "?page=3").as_deref(),
            Some("https://a.test/series/1/chapter?page=3")
        );
        assert_eq!(
            resolve_location(base, "next").as_deref(),
            Some("https://a.test/series/1/next")
        );
        assert_eq!(
            resolve_location("https://a.test", "next").as_deref(),
            Some("https://a.test/next")
        );
    }

    #[test]
    fn a_location_loses_its_fragment() {
        assert_eq!(
            resolve_location("https://a.test/x", "/y?z=1#frag").as_deref(),
            Some("https://a.test/y?z=1")
        );
        assert_eq!(
            resolve_location("https://a.test/x#old", "#new").as_deref(),
            Some("https://a.test/x")
        );
    }

    #[test]
    fn a_location_must_land_on_an_http_host() {
        let base = "https://a.test/x";
        for location in [
            "",
            "   ",
            "javascript:alert(1)",
            "data:text/html,x",
            "file:///etc/passwd",
            "ftp://a.test/x",
        ] {
            assert_eq!(resolve_location(base, location), None, "{location:?}");
        }
    }

    #[test]
    fn host_of_shows_only_the_host() {
        assert_eq!(host_of("https://user:pass@a.test:8443/x"), "a.test");
        assert_eq!(host_of("http://a.test/"), "a.test");
        assert_eq!(host_of("not a url"), "host");
    }

    #[test]
    fn origin_counts_the_default_port() {
        assert_eq!(
            origin_of("https://A.test/x"),
            origin_of("https://a.test:443/y")
        );
        assert_ne!(origin_of("https://a.test/"), origin_of("http://a.test/"));
        assert_ne!(origin_of("https://a.test/"), origin_of("https://b.a.test/"));
        assert_ne!(
            origin_of("https://a.test/"),
            origin_of("https://a.test:8443/")
        );
        assert_eq!(origin_of("ftp://a.test/"), None);
    }
}

#[cfg(test)]
mod cookie_tests {
    use super::{Jar, cookie_header, store_cookie};
    use std::sync::{Arc, Mutex};

    fn new_jar() -> Jar {
        Arc::new(Mutex::new(Vec::new()))
    }

    fn hosts(list: &[&str]) -> Vec<String> {
        list.iter().map(|h| (*h).to_owned()).collect()
    }

    #[test]
    fn a_cookie_without_domain_stays_on_its_host() {
        let jar = new_jar();
        store_cookie(&jar, None, "https://a.test/x", "k=v");

        assert_eq!(
            cookie_header(&jar, "https://a.test/").as_deref(),
            Some("k=v")
        );
        assert_eq!(cookie_header(&jar, "https://sub.a.test/"), None);
    }

    #[test]
    fn a_domain_cookie_reaches_subdomains() {
        let jar = new_jar();
        store_cookie(&jar, None, "https://www.a.test/", "k=v; Domain=.A.test");

        assert_eq!(
            cookie_header(&jar, "https://a.test/").as_deref(),
            Some("k=v")
        );
        assert_eq!(
            cookie_header(&jar, "https://cdn.a.test/").as_deref(),
            Some("k=v")
        );
        assert_eq!(cookie_header(&jar, "https://nota.test/"), None);
    }

    #[test]
    fn a_secure_cookie_is_https_only() {
        let jar = new_jar();
        store_cookie(&jar, None, "https://a.test/", "k=v; Secure");

        assert_eq!(
            cookie_header(&jar, "https://a.test/").as_deref(),
            Some("k=v")
        );
        assert_eq!(cookie_header(&jar, "http://a.test/"), None);
    }

    #[test]
    fn paths_match_on_segment_boundaries() {
        let jar = new_jar();
        store_cookie(&jar, None, "https://a.test/", "k=v; Path=/docs");

        assert_eq!(
            cookie_header(&jar, "https://a.test/docs").as_deref(),
            Some("k=v")
        );
        assert_eq!(
            cookie_header(&jar, "https://a.test/docs/x").as_deref(),
            Some("k=v")
        );
        assert_eq!(cookie_header(&jar, "https://a.test/docsx"), None);
        assert_eq!(cookie_header(&jar, "https://a.test/"), None);

        let defaulted = new_jar();
        store_cookie(&defaulted, None, "https://a.test/dir/page", "d=1");
        assert_eq!(
            cookie_header(&defaulted, "https://a.test/dir/other").as_deref(),
            Some("d=1")
        );
        assert_eq!(cookie_header(&defaulted, "https://a.test/elsewhere"), None);
    }

    #[test]
    fn max_age_zero_deletes() {
        let jar = new_jar();
        store_cookie(&jar, None, "https://a.test/", "k=v");
        store_cookie(&jar, None, "https://a.test/", "k=gone; Max-Age=0");

        assert_eq!(cookie_header(&jar, "https://a.test/"), None);
        assert!(jar.lock().unwrap().is_empty());
    }

    #[test]
    fn a_cookie_cannot_be_set_for_another_domain() {
        let jar = new_jar();
        for cookie in [
            "k=v; Domain=other.test",
            "k=v; Domain=test",
            "k=v; Domain=",
            "k=v; Domain=sub.a.test",
            "=v",
        ] {
            store_cookie(&jar, None, "https://a.test/", cookie);
        }
        assert!(jar.lock().unwrap().is_empty());

        // A parent the source never declared is refused when the hosts are given.
        let declared = hosts(&["www.a.test"]);
        store_cookie(
            &jar,
            Some(&declared),
            "https://www.a.test/",
            "k=v; Domain=a.test",
        );
        assert!(jar.lock().unwrap().is_empty());
        store_cookie(&jar, Some(&declared), "https://evil.test/", "k=v");
        assert!(jar.lock().unwrap().is_empty());

        store_cookie(&jar, Some(&declared), "https://www.a.test/", "k=v");
        assert_eq!(jar.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_reset_replaces_the_same_cookie() {
        let jar = new_jar();
        store_cookie(&jar, None, "https://a.test/", "k=1");
        store_cookie(&jar, None, "https://a.test/", "k=2");

        assert_eq!(
            cookie_header(&jar, "https://a.test/").as_deref(),
            Some("k=2")
        );
    }
}

#[cfg(test)]
mod index_tests {
    use super::{IndexEntry, validate_entries};
    use nomanga_core::extension::info::ExtensionInfo;
    use nomanga_core::extension::source::SourceInfo;

    fn entry(file: &str, id: &str, sources: &[&str]) -> IndexEntry {
        IndexEntry {
            file: file.into(),
            extension: ExtensionInfo {
                id: id.into(),
                name: id.into(),
                version: "1.0.0".into(),
                abi_version: 1,
                author: "test".into(),
                website: None,
            },
            sources: sources
                .iter()
                .map(|s| SourceInfo {
                    id: (*s).into(),
                    name: (*s).into(),
                    version: "1.0".into(),
                    language: "en".into(),
                    base_url: "https://example.org".into(),
                    icon_url: None,
                    hosts: vec!["example.org".into()],
                    nsfw: false,
                    challenge: None,
                })
                .collect(),
        }
    }

    fn rejected(entries: &[IndexEntry]) -> String {
        validate_entries(entries)
            .expect_err("an invalid index was accepted")
            .to_string()
    }

    #[test]
    fn accepts_distinct_extensions() {
        validate_entries(&[
            entry("a.wasm", "a", &["a.en"]),
            entry("b.wasm", "b", &["b.en"]),
        ])
        .unwrap();
    }

    #[test]
    fn rejects_a_duplicate_extension_id() {
        let error = rejected(&[
            entry("a.wasm", "pack", &["x"]),
            entry("b.wasm", "pack", &["y"]),
        ]);
        assert!(error.contains("pack"), "{error}");
    }

    #[test]
    fn rejects_an_invalid_extension_id() {
        rejected(&[entry("a.wasm", "../escape", &["x"])]);
    }

    #[test]
    fn rejects_conflicting_source_ids() {
        let across = rejected(&[
            entry("a.wasm", "a", &["shared"]),
            entry("b.wasm", "b", &["shared"]),
        ]);
        assert!(across.contains("shared"), "{across}");

        let within = rejected(&[entry("a.wasm", "a", &["x", "x"])]);
        assert!(within.contains('x'), "{within}");

        rejected(&[entry("a.wasm", "a", &[""])]);
    }

    #[test]
    fn rejects_a_duplicate_file_name() {
        let error = rejected(&[
            entry("pack.wasm", "a", &["x"]),
            entry("pack.wasm", "b", &["y"]),
        ]);
        assert!(error.contains("pack.wasm"), "{error}");
    }
}
