
use crate::net::ImageFetchError;
use crate::AppState;
use nomanga_services::cache::image as image_cache;
use tauri::{
    http::{Request, Response, StatusCode},
    Manager, Runtime, UriSchemeContext, UriSchemeResponder,
};

pub const SCHEME: &str = "srcimg";

const MAX_IMAGE_BYTES: usize = 32 * 1024 * 1024;

const RASTER_TYPES: [&str; 7] = [
    "image/jpeg",
    "image/png",
    "image/webp",
    "image/gif",
    "image/avif",
    "image/bmp",
    "image/tiff",
];

pub fn handle<R: Runtime>(
    ctx: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    if ctx.webview_label() != "main" {
        responder.respond(error(StatusCode::FORBIDDEN));
        return;
    }

    let app = ctx.app_handle().clone();

    let Some((source_id, image_url, cacheable)) = parse_request(request.uri()) else {
        responder.respond(error(StatusCode::BAD_REQUEST));
        return;
    };

    // Only ever proxy http(s); without this the scheme would happily read
    // `file://` URLs back out of the host.
    if !(image_url.starts_with("https://") || image_url.starts_with("http://")) {
        responder.respond(error(StatusCode::BAD_REQUEST));
        return;
    }

    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();

        let referer = {
            let Ok(registry) = state.registry.read() else {
                responder.respond(error(StatusCode::INTERNAL_SERVER_ERROR));
                return;
            };
            match registry.source(&source_id) {
                Ok(handle) => crate::downloads::as_referer(handle.info.base_url),
                Err(_) => {
                    responder.respond(error(StatusCode::NOT_FOUND));
                    return;
                }
            }
        };

        let limit = state
            .settings
            .read()
            .ok()
            .and_then(|s| s.system.image_cache_limit.bytes())
            .filter(|_| cacheable);

        if limit.is_some() {
            if let Ok(Some((bytes, content_type))) =
                image_cache::read(&state.pool, &state.image_cache_dir, &image_url).await
            {
                if let Some(content_type) = raster_content_type(Some(&content_type), &bytes) {
                    responder.respond(image(bytes, content_type));
                    return;
                }
            }
        }

        let fetched = crate::net::get_public_image(
            &state.proxy_http,
            &image_url,
            (!referer.is_empty()).then_some(referer.as_str()),
            MAX_IMAGE_BYTES,
        )
        .await;

        let (bytes, declared) = match fetched {
            Ok(fetched) => fetched,
            // A non-2xx from the CDN is not an app error — pass the status
            // through so the reader's retry logic sees the real story.
            Err(ImageFetchError::Status(status)) => {
                responder.respond(error(
                    StatusCode::from_u16(status)
                        .ok()
                        .filter(|s| s.is_client_error() || s.is_server_error())
                        .unwrap_or(StatusCode::BAD_GATEWAY),
                ));
                return;
            }
            Err(ImageFetchError::Blocked(_)) => {
                responder.respond(error(StatusCode::FORBIDDEN));
                return;
            }
            Err(ImageFetchError::TooLarge(_)) => {
                responder.respond(error(StatusCode::PAYLOAD_TOO_LARGE));
                return;
            }
            Err(ImageFetchError::Timeout) => {
                responder.respond(error(StatusCode::GATEWAY_TIMEOUT));
                return;
            }
            Err(ImageFetchError::Network(_)) => {
                responder.respond(error(StatusCode::BAD_GATEWAY));
                return;
            }
        };

        let Some(content_type) = raster_content_type(declared.as_deref(), &bytes) else {
            responder.respond(error(StatusCode::UNSUPPORTED_MEDIA_TYPE));
            return;
        };

        let Some(max_bytes) = limit else {
            responder.respond(image(bytes, content_type));
            return;
        };

        responder.respond(image(bytes.clone(), content_type.clone()));

        // Persisting is deliberately after the response so a slow disk never
        // delays first paint.
        image_cache::write(
            &state.pool,
            &state.image_cache_dir,
            &image_url,
            &content_type,
            &bytes,
            max_bytes,
        )
        .await
        .ok();
    });
}

fn raster_content_type(declared: Option<&str>, bytes: &[u8]) -> Option<String> {
    let sniffed = crate::downloads::sniff_format(bytes).map(|format| match format {
        "jpg" => "image/jpeg".to_owned(),
        other => format!("image/{other}"),
    });
    if sniffed.is_some() {
        return sniffed;
    }

    let essence = declared?
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();

    let essence = match essence.as_str() {
        "image/jpg" | "image/pjpeg" => "image/jpeg".to_owned(),
        "image/x-ms-bmp" => "image/bmp".to_owned(),
        _ => essence,
    };

    RASTER_TYPES.contains(&essence.as_str()).then_some(essence)
}

fn image(bytes: Vec<u8>, content_type: String) -> Response<Vec<u8>> {
    Response::builder()
        .status(StatusCode::OK)
        .header("Content-Type", content_type)
        .header("X-Content-Type-Options", "nosniff")
        // Source images are content-addressed and effectively immutable, so let
        // the webview keep them.
        .header("Cache-Control", "public, max-age=86400")
        .body(bytes)
        .unwrap_or_else(|_| error(StatusCode::INTERNAL_SERVER_ERROR))
}

fn parse_request(uri: &tauri::http::Uri) -> Option<(String, String, bool)> {
    let parsed = tauri::Url::parse(&uri.to_string()).ok()?;

    let source_id = parsed
        .path_segments()
        .and_then(|mut segments| segments.next_back())
        .map(|s| percent_decode(s))
        .filter(|s| !s.is_empty())?;

    let image_url = parsed
        .query_pairs()
        .find(|(key, _)| key == "url")
        .map(|(_, value)| value.into_owned())
        .filter(|s| !s.is_empty())?;

    // Opt-in per call site: only covers are worth keeping on disk, and reader
    // pages would swamp the cache within a single chapter.
    let cacheable = parsed
        .query_pairs()
        .any(|(key, value)| key == "cache" && value == "1");

    Some((source_id, image_url, cacheable))
}

fn percent_decode(value: &str) -> String {
    percent_encoding::percent_decode_str(value)
        .decode_utf8_lossy()
        .into_owned()
}

fn error(status: StatusCode) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .body(Vec::new())
        .expect("static error response is always valid")
}

#[cfg(test)]
mod tests {
    use super::raster_content_type;

    const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];

    #[test]
    fn bytes_decide_over_a_misleading_header() {
        assert_eq!(
            raster_content_type(Some("text/html"), JPEG).as_deref(),
            Some("image/jpeg")
        );
        assert_eq!(
            raster_content_type(Some("application/octet-stream"), JPEG).as_deref(),
            Some("image/jpeg")
        );
    }

    #[test]
    fn an_allowlisted_header_is_normalised() {
        assert_eq!(
            raster_content_type(Some("Image/BMP; charset=binary"), b"BM\0\0").as_deref(),
            Some("image/bmp")
        );
        assert_eq!(
            raster_content_type(Some("image/jpg"), b"????").as_deref(),
            Some("image/jpeg")
        );
    }

    #[test]
    fn never_serves_markup_or_svg() {
        assert_eq!(raster_content_type(Some("text/html"), b"<html>"), None);
        assert_eq!(raster_content_type(Some("image/svg+xml"), b"<svg>"), None);
        assert_eq!(raster_content_type(None, b"<svg>"), None);
        assert_eq!(
            raster_content_type(Some("application/octet-stream"), b"\0\0"),
            None
        );
    }
}
