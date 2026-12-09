use nomanga_core::extension::common::{HostRequest, HostResponse};
use nomanga_host::transport::{is_host_allowed, CallLog, TransportShared};
use reqwest::cookie::CookieStore;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use std::time::Duration;

const MAX_REDIRECTS: usize = 10;
const MAX_RESPONSE_BYTES: usize = 32 * 1024 * 1024;
const PERFORM_TIMEOUT: Duration = Duration::from_secs(90);

const CROSS_ORIGIN_STRIPPED: [&str; 7] = [
    "authorization",
    "cookie",
    "proxy-authorization",
    "x-api-key",
    "api-key",
    "x-auth-token",
    "host",
];

type Job = (HostRequest, Vec<String>, mpsc::Sender<HostResponse>);

pub fn shared(_client: reqwest::Client, jar: Arc<reqwest::cookie::Jar>) -> TransportShared {
    let client = reqwest::Client::builder()
        .user_agent(nomanga_core::extension::common::USER_AGENT)
        .cookie_provider(jar.clone())
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        .build()
        .expect("failed to build extension http client");

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Job>();

    tauri::async_runtime::spawn(async move {
        while let Some((request, allowed_hosts, reply)) = rx.recv().await {
            let client = client.clone();
            tauri::async_runtime::spawn(async move {
                let response = tokio::time::timeout(
                    PERFORM_TIMEOUT,
                    perform(&client, request, &allowed_hosts),
                )
                .await
                .unwrap_or_else(|_| failed("request timed out"));
                let _ = reply.send(response);
            });
        }
    });

    TransportShared {
        fetch: Arc::new(move |request, allowed_hosts| {
            let (reply_tx, reply_rx) = mpsc::channel();

            match tx.send((request, allowed_hosts.to_vec(), reply_tx)) {
                Ok(()) => reply_rx.recv().unwrap_or_else(|_| failed("no reply")),
                Err(_) => failed("transport has shut down"),
            }
        }),
        set_cookie: Arc::new(move |url, cookie| {
            if let Ok(url) = url.parse::<reqwest::Url>() {
                jar.set_cookies(&mut std::iter::once(&header_value(cookie)), &url);
            }
        }),
        random_hex: Arc::new(|bytes| {
            let mut buf = vec![0u8; bytes];
            getrandom::fill(&mut buf).expect("no system entropy");
            buf.iter().map(|b| format!("{b:02x}")).collect()
        }),
        log: Arc::new(CallLog::default()),
        recording: Arc::new(AtomicBool::new(false)),
    }
}

fn header_value(cookie: &str) -> reqwest::header::HeaderValue {
    reqwest::header::HeaderValue::from_str(cookie)
        .unwrap_or_else(|_| reqwest::header::HeaderValue::from_static(""))
}

async fn perform(
    client: &reqwest::Client,
    mut request: HostRequest,
    allowed_hosts: &[String],
) -> HostResponse {
    let mut current = match reqwest::Url::parse(&request.url) {
        Ok(url) => url,
        Err(e) => return failed(&e.to_string()),
    };
    let mut redirects = 0;

    loop {
        let response = match send(client, &request, current.clone()).await {
            Ok(response) => response,
            Err(e) => return failed(&e),
        };

        let status = response.status().as_u16();
        if !matches!(status, 301 | 302 | 303 | 307 | 308) {
            return read(response).await;
        }

        let Some(location) = response
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
        else {
            return read(response).await;
        };

        redirects += 1;
        if redirects > MAX_REDIRECTS {
            return failed("too many redirects");
        }

        let next = match current.join(&location) {
            Ok(next) => next,
            Err(e) => return failed(&format!("bad redirect location: {e}")),
        };

        if !is_host_allowed(allowed_hosts, next.as_str()) {
            return failed(&format!(
                "redirect to {} is outside the source's allowed hosts",
                next.host_str().unwrap_or_default()
            ));
        }

        if !same_origin(&current, &next) {
            request.headers.retain(|(key, _)| {
                !CROSS_ORIGIN_STRIPPED
                    .iter()
                    .any(|stripped| key.eq_ignore_ascii_case(stripped))
            });
        }

        if current.scheme() == "https" && next.scheme() == "http" {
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

        request.url = next.to_string();
        current = next;
    }
}

async fn send(
    client: &reqwest::Client,
    request: &HostRequest,
    url: reqwest::Url,
) -> Result<reqwest::Response, String> {
    let method = reqwest::Method::from_bytes(request.method.trim().to_ascii_uppercase().as_bytes())
        .map_err(|_| format!("invalid HTTP method {:?}", request.method))?;
    let mut builder = client.request(method, url);

    for (key, value) in &request.headers {
        builder = builder.header(key, value);
    }
    if let Some(body) = &request.body {
        builder = builder.body(body.clone());
    }

    builder.send().await.map_err(|e| e.to_string())
}

async fn read(response: reqwest::Response) -> HostResponse {
    let status = response.status().as_u16();
    let headers = response
        .headers()
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or_default().to_owned()))
        .collect();

    match crate::net::read_bounded(response, MAX_RESPONSE_BYTES).await {
        Ok(body) => HostResponse {
            status,
            headers,
            body,
            transport_error: None,
        },
        Err(e) => failed(&e),
    }
}

fn same_origin(a: &reqwest::Url, b: &reqwest::Url) -> bool {
    a.scheme() == b.scheme()
        && a.host_str() == b.host_str()
        && a.port_or_known_default() == b.port_or_known_default()
}

fn failed(message: &str) -> HostResponse {
    HostResponse {
        status: 0,
        headers: Vec::new(),
        body: Vec::new(),
        transport_error: Some(message.to_owned()),
    }
}

pub fn set_recording(shared: &TransportShared, on: bool) {
    shared.recording.store(on, Ordering::Relaxed);

    // A full log is two hundred records each holding up to 256 KB of response
    // body, and nothing else ever drops them -- so leaving recording on for a
    // browse and turning it off again would otherwise cost tens of megabytes for
    // the rest of the session. Switching it off is the user saying they are done
    // with what was captured.
    if !on {
        shared.log.clear();
    }
}
