use crate::services::ipc;

const SCHEME: &str = "srcimg";

pub fn source_image_url(source_id: &str, url: &str, cache: bool) -> String {
    if url.is_empty() {
        return String::new();
    }

    if !url.starts_with("http://") && !url.starts_with("https://") {
        return url.to_owned();
    }

    if source_id.is_empty() {
        return url.to_owned();
    }

    let cache = if cache { "&cache=1" } else { "" };

    format!(
        "{}?url={}{cache}",
        ipc::file_src(source_id, SCHEME),
        encode(url)
    )
}

fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'!'
            | b'~'
            | b'*'
            | b'\''
            | b'('
            | b')' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}
